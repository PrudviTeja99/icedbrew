use std::path::PathBuf;
use std::sync::OnceLock;

use tokio::sync::Semaphore;

use crate::types::PackageKind;

const MAX_ICON_BYTES: usize = 256 * 1024;

static HTTP_CLIENT: OnceLock<Option<reqwest::Client>> = OnceLock::new();
static ICON_SEMAPHORE: OnceLock<Semaphore> = OnceLock::new();

fn client() -> Option<&'static reqwest::Client> {
    HTTP_CLIENT
        .get_or_init(|| {
            reqwest::Client::builder()
                .user_agent("icedbrew/0.1")
                .timeout(std::time::Duration::from_secs(4))
                .build()
                .ok()
        })
        .as_ref()
}

fn semaphore() -> &'static Semaphore {
    ICON_SEMAPHORE.get_or_init(|| Semaphore::new(3))
}

pub fn cached_icon_path(name: &str, kind: PackageKind) -> Option<PathBuf> {
    let base = dirs::cache_dir()?.join("icedbrew").join("icons");
    let safe_name: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let prefix = match kind {
        PackageKind::Formula => "formula",
        PackageKind::Cask => "cask",
    };
    Some(base.join(format!("{prefix}_{safe_name}.img")))
}

pub fn load_cached_icon(name: &str, kind: PackageKind) -> Option<Vec<u8>> {
    let path = cached_icon_path(name, kind)?;
    let bytes = std::fs::read(path).ok()?;
    if is_supported_raster(&bytes) {
        Some(bytes)
    } else {
        None
    }
}

pub async fn fetch_and_cache_icon(
    name: String,
    kind: PackageKind,
    homepage: String,
) -> Result<(String, PackageKind, Vec<u8>), String> {
    if let Some(bytes) = load_cached_icon(&name, kind) {
        return Ok((name, kind, bytes));
    }

    let _permit = semaphore()
        .acquire()
        .await
        .map_err(|_| "Semaphore closed".to_string())?;

    let (origin, host) = parse_origin_and_host(&homepage)
        .ok_or_else(|| "Invalid homepage URL".to_string())?;

    let client = client().ok_or_else(|| "HTTP client unavailable".to_string())?;

    let candidates = [
        format!("{origin}/apple-touch-icon.png"),
        format!("{origin}/favicon-32x32.png"),
        format!("https://www.google.com/s2/favicons?domain={host}&sz=64"),
    ];

    for url in candidates {
        let Ok(resp) = client.get(&url).send().await else {
            continue;
        };
        if !resp.status().is_success() {
            continue;
        }
        let Ok(bytes) = resp.bytes().await else {
            continue;
        };
        if bytes.len() < 64 || bytes.len() > MAX_ICON_BYTES {
            continue;
        }
        if !is_supported_raster(&bytes) {
            continue;
        }

        if let Some(path) = cached_icon_path(&name, kind) {
            if let Some(parent) = path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let _ = std::fs::write(path, &bytes);
        }
        return Ok((name, kind, bytes.to_vec()));
    }

    Err("No icon found".to_string())
}

fn parse_origin_and_host(url: &str) -> Option<(String, String)> {
    let rest = if let Some(s) = url.strip_prefix("https://") {
        ("https", s)
    } else if let Some(s) = url.strip_prefix("http://") {
        ("http", s)
    } else {
        return None;
    };
    let authority = rest.1.split('/').next()?.trim();
    if authority.is_empty() {
        return None;
    }
    let host = authority.split(':').next()?.trim().to_string();
    if host.is_empty() {
        return None;
    }
    Some((format!("{}://{}", rest.0, authority), host))
}

fn is_supported_raster(bytes: &[u8]) -> bool {
    if bytes.len() < 12 {
        return false;
    }
    // PNG
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        return true;
    }
    // JPEG
    if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        return true;
    }
    // WebP
    if bytes.starts_with(b"RIFF") && &bytes[8..12] == b"WEBP" {
        return true;
    }
    false
}
