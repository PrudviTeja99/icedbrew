use std::io::Cursor;
use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::{Duration, SystemTime};

use tokio::sync::Semaphore;

use crate::types::PackageKind;

const MAX_ICON_BYTES: usize = 4 * 1024 * 1024;
const MISS_TTL: Duration = Duration::from_secs(24 * 60 * 60);
const CASKFLOW_ICON_BASE: &str = "https://cdn.jsdelivr.net/gh/alielsokary/CaskFlow@icons";

static HTTP_CLIENT: OnceLock<Option<reqwest::Client>> = OnceLock::new();
static ICON_SEMAPHORE: OnceLock<Semaphore> = OnceLock::new();

#[derive(Debug, Clone)]
pub struct DecodedIcon {
    pub name: String,
    pub kind: PackageKind,
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

fn client() -> Option<&'static reqwest::Client> {
    HTTP_CLIENT
        .get_or_init(|| {
            reqwest::Client::builder()
                .user_agent("icedbrew/0.1")
                .timeout(Duration::from_secs(8))
                .build()
                .ok()
        })
        .as_ref()
}

fn semaphore() -> &'static Semaphore {
    ICON_SEMAPHORE.get_or_init(|| Semaphore::new(6))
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
    Some(base.join(format!("{prefix}_{safe_name}.png")))
}

pub fn load_all_cached_icons() -> Vec<DecodedIcon> {
    let Some(base) = dirs::cache_dir().map(|d| d.join("icedbrew").join("icons")) else {
        return Vec::new();
    };
    let Ok(entries) = std::fs::read_dir(&base) else {
        return Vec::new();
    };
    let mut icons = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("png") {
            continue;
        }
        let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        let (kind, name) = if let Some(n) = stem.strip_prefix("cask_") {
            (PackageKind::Cask, n.to_string())
        } else if let Some(n) = stem.strip_prefix("formula_") {
            (PackageKind::Formula, n.to_string())
        } else {
            continue;
        };
        if let Ok(bytes) = std::fs::read(&path) {
            if let Some((width, height, rgba, _)) = decode_and_resize(&bytes) {
                icons.push(DecodedIcon {
                    name,
                    kind,
                    width,
                    height,
                    rgba,
                });
            }
        }
    }
    icons
}

fn miss_marker_path(icon_path: &std::path::Path) -> PathBuf {
    icon_path.with_extension("miss")
}

fn is_recent_miss(icon_path: &std::path::Path) -> bool {
    let miss_path = miss_marker_path(icon_path);
    let Ok(meta) = std::fs::metadata(&miss_path) else {
        return false;
    };
    let Ok(modified) = meta.modified() else {
        return false;
    };
    SystemTime::now()
        .duration_since(modified)
        .map(|age| age < MISS_TTL)
        .unwrap_or(false)
}

fn decode_and_resize(bytes: &[u8]) -> Option<(u32, u32, Vec<u8>, Vec<u8>)> {
    let img = image::load_from_memory(bytes).ok()?;
    let thumb = if img.width() > 64 || img.height() > 64 {
        img.thumbnail(64, 64)
    } else {
        img
    };
    let rgba = thumb.to_rgba8();
    let (w, h) = rgba.dimensions();
    if w == 0 || h == 0 {
        return None;
    }
    let mut png_bytes = Vec::new();
    let mut cursor = Cursor::new(&mut png_bytes);
    let _ = image::DynamicImage::ImageRgba8(rgba.clone()).write_to(&mut cursor, image::ImageFormat::Png);
    Some((w, h, rgba.into_raw(), png_bytes))
}

pub fn build_candidate_urls(name: &str, kind: PackageKind, homepage: Option<&str>) -> Vec<String> {
    let mut urls = Vec::new();
    let token = name.rsplit('/').next().unwrap_or(name).trim();

    if kind == PackageKind::Cask && !token.is_empty() {
        urls.push(format!("{CASKFLOW_ICON_BASE}/{token}.png"));
        if let Some((base, _)) = token.split_once('@') {
            if !base.is_empty() {
                urls.push(format!("{CASKFLOW_ICON_BASE}/{base}.png"));
            }
        }
    }

    if let Some(hp) = homepage.map(str::trim).filter(|s| !s.is_empty()) {
        if let Some((origin, host)) = parse_origin_and_host(hp) {
            urls.push(format!("{origin}/apple-touch-icon.png"));
            urls.push(format!("{origin}/favicon-32x32.png"));
            urls.push(format!("https://www.google.com/s2/favicons?domain={host}&sz=64"));
        }
    }

    urls
}

pub async fn fetch_and_cache_icon(
    name: String,
    kind: PackageKind,
    homepage: Option<String>,
) -> Result<DecodedIcon, String> {
    let cache_path = cached_icon_path(&name, kind);
    if let Some(path) = &cache_path {
        if let Ok(bytes) = std::fs::read(path) {
            if let Some((width, height, rgba, _)) = decode_and_resize(&bytes) {
                return Ok(DecodedIcon {
                    name,
                    kind,
                    width,
                    height,
                    rgba,
                });
            }
            let _ = std::fs::remove_file(path);
        }
        if is_recent_miss(path) {
            return Err("Cached miss".to_string());
        }
    }

    let candidates = build_candidate_urls(&name, kind, homepage.as_deref());
    if candidates.is_empty() {
        return Err("No candidate icon URLs".to_string());
    }

    let _permit = semaphore()
        .acquire()
        .await
        .map_err(|_| "Semaphore closed".to_string())?;

    let client = client().ok_or_else(|| "HTTP client unavailable".to_string())?;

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
        let Some((width, height, rgba, png_bytes)) = decode_and_resize(&bytes) else {
            continue;
        };

        if let Some(path) = &cache_path {
            if let Some(parent) = path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let to_write = if png_bytes.is_empty() {
                bytes.as_ref()
            } else {
                png_bytes.as_slice()
            };
            let _ = std::fs::write(path, to_write);
            let _ = std::fs::remove_file(miss_marker_path(path));
        }

        return Ok(DecodedIcon {
            name,
            kind,
            width,
            height,
            rgba,
        });
    }

    if let Some(path) = &cache_path {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::write(miss_marker_path(path), b"");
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cask_prefers_caskflow_before_homepage_fallbacks() {
        let urls = build_candidate_urls(
            "prudviteja99/tools/firefox",
            PackageKind::Cask,
            Some("https://www.mozilla.org/firefox/"),
        );
        assert_eq!(
            urls[0],
            "https://cdn.jsdelivr.net/gh/alielsokary/CaskFlow@icons/firefox.png"
        );
        assert!(urls.contains(&"https://www.mozilla.org/apple-touch-icon.png".to_string()));
    }

    #[test]
    fn versioned_cask_includes_base_token_fallback() {
        let urls = build_candidate_urls("1password@beta", PackageKind::Cask, None);
        assert_eq!(
            urls,
            vec![
                "https://cdn.jsdelivr.net/gh/alielsokary/CaskFlow@icons/1password@beta.png",
                "https://cdn.jsdelivr.net/gh/alielsokary/CaskFlow@icons/1password.png",
            ]
        );
    }
}
