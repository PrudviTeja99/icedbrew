use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

use serde::Deserialize;

pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
const RELEASES_LATEST_URL: &str =
    "https://api.github.com/repos/PrudviTeja99/icedbrew/releases/latest";

#[derive(Debug, Clone)]
pub struct UpdateInfo {
    pub version: String,
    pub release_url: String,
    pub asset_url: Option<String>,
    pub sha256: Option<String>,
}

#[derive(Deserialize)]
struct GitHubRelease {
    tag_name: String,
    html_url: String,
    #[serde(default)]
    assets: Vec<GitHubAsset>,
}

#[derive(Deserialize)]
struct GitHubAsset {
    name: String,
    browser_download_url: String,
    #[serde(default)]
    digest: Option<String>,
}

pub fn parse_sha256_digest(digest: Option<&str>) -> Option<String> {
    let raw = digest?.trim();
    let hex = raw
        .strip_prefix("sha256:")
        .or_else(|| raw.strip_prefix("SHA256:"))
        .unwrap_or(raw);
    if hex.len() == 64 && hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        Some(hex.to_ascii_lowercase())
    } else {
        None
    }
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    let digest = ring::digest::digest(&ring::digest::SHA256, bytes);
    let mut out = String::with_capacity(64);
    for b in digest.as_ref() {
        out.push_str(&format!("{b:02x}"));
    }
    out
}

pub fn is_safe_http_url(url: &str) -> bool {
    let trimmed = url.trim();
    if trimmed.is_empty() || trimmed.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return false;
    }
    let lower = trimmed.to_ascii_lowercase();
    lower.starts_with("https://") || lower.starts_with("http://")
}

pub fn parse_semver(v: &str) -> Option<(u64, u64, u64)> {
    let clean = v.trim().strip_prefix('v').unwrap_or(v.trim());
    let mut parts = clean.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next()?.parse::<u64>().ok()?;
    let patch = parts.next()?.parse::<u64>().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some((major, minor, patch))
}

pub fn is_newer(latest: &str, current: &str) -> bool {
    match (parse_semver(latest), parse_semver(current)) {
        (Some(l), Some(c)) => l > c,
        _ => false,
    }
}

/// Returns the `$APPIMAGE` path if currently running from an AppImage whose
/// parent directory is writable (safe for in-place replacement without
/// breaking Gear Lever or desktop shortcuts).
pub fn appimage_writable_path() -> Option<PathBuf> {
    let path = PathBuf::from(std::env::var_os("APPIMAGE")?);
    if !path.is_file() {
        return None;
    }
    let parent = path.parent()?;
    let probe = parent.join(".icedbrew-write-probe");
    if std::fs::write(&probe, b"").is_ok() {
        let _ = std::fs::remove_file(&probe);
        Some(path)
    } else {
        None
    }
}

pub async fn check_for_update() -> Result<Option<UpdateInfo>, String> {
    check_for_update_from(RELEASES_LATEST_URL).await
}

async fn check_for_update_from(url: &str) -> Result<Option<UpdateInfo>, String> {
    let client = reqwest::Client::builder()
        .user_agent(format!("icedbrew/{CURRENT_VERSION}"))
        .timeout(std::time::Duration::from_secs(15))
        .build()
        .map_err(|e| format!("HTTP client error: {e}"))?;

    let resp = client
        .get(url)
        .send()
        .await
        .map_err(|e| format!("Update check failed: {e}"))?;

    if resp.status() == reqwest::StatusCode::NOT_FOUND {
        // No releases published yet.
        return Ok(None);
    }

    let release: GitHubRelease = resp
        .error_for_status()
        .map_err(|e| format!("GitHub API error: {e}"))?
        .json()
        .await
        .map_err(|e| format!("Invalid release JSON: {e}"))?;

    if !is_newer(&release.tag_name, CURRENT_VERSION) {
        return Ok(None);
    }

    let arch_tag = if cfg!(target_arch = "aarch64") {
        "aarch64"
    } else {
        "x86_64"
    };

    let selected_asset = release
        .assets
        .iter()
        .find(|a| a.name.ends_with(".AppImage") && a.name.contains(arch_tag))
        .or_else(|| release.assets.iter().find(|a| a.name.ends_with(".AppImage")));

    let asset_url = selected_asset.map(|a| a.browser_download_url.clone());
    let sha256 = selected_asset.and_then(|a| parse_sha256_digest(a.digest.as_deref()));

    Ok(Some(UpdateInfo {
        version: release.tag_name,
        release_url: release.html_url,
        asset_url,
        sha256,
    }))
}

pub async fn download_and_replace_appimage(
    asset_url: String,
    target_path: PathBuf,
    expected_sha256: Option<String>,
) -> Result<(), String> {
    let parent = target_path
        .parent()
        .filter(|p| !p.as_os_str().is_empty() || target_path.file_name().is_some())
        .ok_or_else(|| "Invalid AppImage path".to_string())?;
    let write_dir = if parent.as_os_str().is_empty() {
        std::path::Path::new(".")
    } else {
        parent
    };

    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let tmp_path = write_dir.join(format!(
        ".icedbrew-update-{}-{nonce}.tmp",
        std::process::id()
    ));

    let client = reqwest::Client::builder()
        .user_agent(format!("icedbrew/{CURRENT_VERSION}"))
        .timeout(std::time::Duration::from_secs(120))
        .build()
        .map_err(|e| format!("HTTP client error: {e}"))?;

    let resp = client
        .get(&asset_url)
        .send()
        .await
        .map_err(|e| format!("Download failed: {e}"))?
        .error_for_status()
        .map_err(|e| format!("Download HTTP error: {e}"))?;

    let expected_len = resp.content_length();
    let bytes = resp
        .bytes()
        .await
        .map_err(|e| format!("Failed reading download: {e}"))?;

    if let Some(len) = expected_len {
        if bytes.len() as u64 != len {
            return Err(format!(
                "Incomplete download: expected {len} bytes, got {}",
                bytes.len()
            ));
        }
    }

    if bytes.len() < 4 || !bytes.starts_with(b"\x7fELF") {
        return Err("Downloaded file is not a valid AppImage/ELF executable".to_string());
    }

    if let Some(expected) = expected_sha256.as_deref() {
        let actual = sha256_hex(&bytes);
        if !actual.eq_ignore_ascii_case(expected) {
            return Err(format!(
                "SHA-256 verification failed: expected {expected}, got {actual}"
            ));
        }
    }

    if let Err(e) = std::fs::write(&tmp_path, &bytes) {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(format!("Write temp file failed: {e}"));
    }
    if let Err(e) = std::fs::set_permissions(&tmp_path, std::fs::Permissions::from_mode(0o755)) {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(format!("chmod failed: {e}"));
    }
    if let Err(e) = std::fs::rename(&tmp_path, &target_path) {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(format!("Replace AppImage failed: {e}"));
    }

    Ok(())
}

pub fn restart_appimage(target_path: &PathBuf) -> Result<(), String> {
    let mut cmd = std::process::Command::new(target_path);
    if let Some(orig) = std::env::var_os("APPIMAGE_ORIG_LD_LIBRARY_PATH") {
        if orig.is_empty() {
            cmd.env_remove("LD_LIBRARY_PATH");
        } else {
            cmd.env("LD_LIBRARY_PATH", orig);
        }
    }
    cmd.spawn()
        .map_err(|e| format!("Failed to relaunch AppImage: {e}"))?;
    std::process::exit(0);
}

pub fn open_url(url: &str) {
    if !is_safe_http_url(url) {
        return;
    }
    let mut cmd = std::process::Command::new("xdg-open");
    cmd.arg(url.trim());
    if std::env::var_os("APPIMAGE").is_some() {
        if let Some(orig) = std::env::var_os("APPIMAGE_ORIG_LD_LIBRARY_PATH") {
            if orig.is_empty() {
                cmd.env_remove("LD_LIBRARY_PATH");
            } else {
                cmd.env("LD_LIBRARY_PATH", orig);
            }
        } else {
            cmd.env_remove("LD_LIBRARY_PATH");
        }
    }
    let _ = cmd.spawn();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_semver_handles_valid_and_invalid_strings() {
        assert_eq!(parse_semver("0.1.43"), Some((0, 1, 43)));
        assert_eq!(parse_semver("v1.2.3"), Some((1, 2, 3)));
        assert_eq!(parse_semver("  v10.20.30  "), Some((10, 20, 30)));

        assert_eq!(parse_semver(""), None);
        assert_eq!(parse_semver("1.2"), None);
        assert_eq!(parse_semver("1.2.3.4"), None);
        assert_eq!(parse_semver("1.2.x"), None);
        assert_eq!(parse_semver("v1.2.3-beta.1"), None);
        assert_eq!(parse_semver("-1.0.0"), None);
    }

    #[test]
    fn is_newer_compares_versions_accurately() {
        assert!(is_newer("0.1.44", "0.1.43"));
        assert!(is_newer("v0.2.0", "0.1.99"));
        assert!(is_newer("1.0.0", "v0.9.9"));

        assert!(!is_newer("0.1.43", "0.1.43"));
        assert!(!is_newer("v0.1.43", "0.1.43"));
        assert!(!is_newer("0.1.42", "0.1.43"));
        assert!(!is_newer("invalid", "0.1.43"));
        assert!(!is_newer("0.2.0", "invalid"));
    }

    #[test]
    fn current_version_is_valid_semver() {
        assert!(parse_semver(CURRENT_VERSION).is_some());
    }

    #[test]
    fn download_and_replace_rejects_rootless_path() {
        let rt = tokio::runtime::Runtime::new().expect("tokio runtime");
        let err = rt
            .block_on(download_and_replace_appimage(
                "https://example.invalid/app.AppImage".to_string(),
                PathBuf::from(""),
                None,
            ))
            .expect_err("empty target path has no parent directory");
        assert!(err.contains("Invalid AppImage path"));
    }

    #[test]
    fn url_safety_and_sha256_digest_parsing() {
        assert!(is_safe_http_url("https://brew.sh"));
        assert!(is_safe_http_url("http://example.com/path"));
        assert!(is_safe_http_url("  HTTPS://EXAMPLE.COM/  "));
        assert!(!is_safe_http_url("file:///etc/passwd"));
        assert!(!is_safe_http_url("javascript:alert(1)"));
        assert!(!is_safe_http_url("https://example.com/\nfoo"));
        assert!(!is_safe_http_url(""));

        let valid_hex = "a".repeat(64);
        assert_eq!(
            parse_sha256_digest(Some(&format!("sha256:{}", valid_hex.to_uppercase()))),
            Some(valid_hex.clone())
        );
        assert_eq!(
            parse_sha256_digest(Some(&valid_hex)),
            Some(valid_hex)
        );
        assert_eq!(parse_sha256_digest(Some("sha256:tooshort")), None);
        assert_eq!(parse_sha256_digest(Some(&"z".repeat(64))), None);
        assert_eq!(parse_sha256_digest(None), None);
    }

    fn spawn_single_response(status: &str, content_type: &str, body: Vec<u8>) -> String {
        use std::io::{Read, Write};
        use std::net::TcpListener;

        let listener = TcpListener::bind("127.0.0.1:0").expect("bind mock server");
        let addr = listener.local_addr().unwrap();
        let status = status.to_string();
        let content_type = content_type.to_string();
        std::thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut buf = [0u8; 2048];
                let _ = stream.read(&mut buf);
                let header = format!(
                    "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(header.as_bytes());
                let _ = stream.write_all(&body);
            }
        });
        format!("http://{addr}/")
    }

    #[test]
    fn check_for_update_from_handles_newer_same_404_and_invalid_json() {
        let rt = tokio::runtime::Runtime::new().expect("tokio runtime");
        let arch = if cfg!(target_arch = "aarch64") {
            "aarch64"
        } else {
            "x86_64"
        };
        let digest_hex = "b".repeat(64);

        let newer_json = format!(
            r#"{{
                "tag_name": "99.0.0",
                "html_url": "https://example.com/releases/99.0.0",
                "assets": [
                    {{ "name": "icedbrew-99.0.0-other.AppImage", "browser_download_url": "https://example.com/other.AppImage" }},
                    {{ "name": "icedbrew-99.0.0-{arch}.AppImage", "browser_download_url": "https://example.com/{arch}.AppImage", "digest": "sha256:{digest_hex}" }}
                ]
            }}"#
        );
        let url = spawn_single_response("200 OK", "application/json", newer_json.into_bytes());
        let info = rt
            .block_on(check_for_update_from(&url))
            .expect("ok")
            .expect("should find update");
        assert_eq!(info.version, "99.0.0");
        assert_eq!(
            info.asset_url.as_deref(),
            Some(format!("https://example.com/{arch}.AppImage").as_str())
        );
        assert_eq!(info.sha256.as_deref(), Some(digest_hex.as_str()));

        let same_json = format!(
            r#"{{ "tag_name": "{CURRENT_VERSION}", "html_url": "https://example.com", "assets": [] }}"#
        );
        let url = spawn_single_response("200 OK", "application/json", same_json.into_bytes());
        assert!(rt.block_on(check_for_update_from(&url)).unwrap().is_none());

        let url = spawn_single_response("404 Not Found", "text/plain", b"none".to_vec());
        assert!(rt.block_on(check_for_update_from(&url)).unwrap().is_none());

        let url = spawn_single_response("200 OK", "application/json", b"not json".to_vec());
        assert!(rt.block_on(check_for_update_from(&url)).is_err());
    }

    #[test]
    fn download_and_replace_validates_elf_sha256_and_replaces_atomically() {
        let rt = tokio::runtime::Runtime::new().expect("tokio runtime");
        let dir = std::env::temp_dir().join(format!("icedbrew_upd_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create temp dir");
        let target = dir.join("icedbrew.AppImage");
        std::fs::write(&target, b"original-binary").expect("write original");

        // Non-ELF payload must be rejected without modifying target
        let bad_url = spawn_single_response("200 OK", "application/octet-stream", b"<html>err</html>".to_vec());
        let err = rt
            .block_on(download_and_replace_appimage(bad_url, target.clone(), None))
            .expect_err("non-ELF should fail");
        assert!(err.contains("ELF"));
        assert_eq!(std::fs::read(&target).unwrap(), b"original-binary");

        // HTTP 500 must fail without modifying target
        let err_url = spawn_single_response("500 Internal Server Error", "text/plain", b"fail".to_vec());
        assert!(rt
            .block_on(download_and_replace_appimage(err_url, target.clone(), None))
            .is_err());
        assert_eq!(std::fs::read(&target).unwrap(), b"original-binary");

        // SHA-256 mismatch must fail without modifying target
        let elf_bytes = b"\x7fELF-fake-appimage-payload".to_vec();
        let mismatch_url = spawn_single_response("200 OK", "application/octet-stream", elf_bytes.clone());
        let err = rt
            .block_on(download_and_replace_appimage(
                mismatch_url,
                target.clone(),
                Some("0".repeat(64)),
            ))
            .expect_err("wrong sha256 should fail");
        assert!(err.contains("SHA-256"));
        assert_eq!(std::fs::read(&target).unwrap(), b"original-binary");

        // Valid ELF + matching SHA-256 replaces target and sets executable permissions
        let good_sha = sha256_hex(&elf_bytes);
        let ok_url = spawn_single_response("200 OK", "application/octet-stream", elf_bytes.clone());
        rt.block_on(download_and_replace_appimage(
            ok_url,
            target.clone(),
            Some(good_sha),
        ))
        .expect("valid ELF download should succeed");
        assert_eq!(std::fs::read(&target).unwrap(), elf_bytes);
        let mode = std::fs::metadata(&target).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o755);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
