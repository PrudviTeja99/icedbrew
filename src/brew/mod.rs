use std::path::{Path, PathBuf};
use std::process::Stdio;

use serde::Deserialize;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;
use tokio::sync::mpsc;

use crate::types::{BrewEnvironment, Package, PackageKind};

pub fn resolve_brew_path(custom_path: Option<&str>) -> Option<PathBuf> {
    if let Some(custom) = custom_path.map(str::trim).filter(|s| !s.is_empty()) {
        let p = PathBuf::from(custom);
        if p.is_file() {
            return Some(p);
        }
    }

    let linux_shared = PathBuf::from("/home/linuxbrew/.linuxbrew/bin/brew");
    if linux_shared.is_file() {
        return Some(linux_shared);
    }

    if let Some(home) = dirs::home_dir() {
        let linux_user = home.join(".linuxbrew").join("bin").join("brew");
        if linux_user.is_file() {
            return Some(linux_user);
        }
    }

    if let Ok(path_var) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path_var) {
            let candidate = dir.join("brew");
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }

    None
}

/// Build a `brew` command with:
/// - `current_dir("/")` so Homebrew never aborts on an unreadable GUI cwd
/// - `HOMEBREW_NO_ANALYTICS=1`
/// - Linuxbrew PATH prepended
/// - `LD_LIBRARY_PATH` sanitized when running inside an AppImage so host
///   binaries (`brew`, `ruby`, `git`, `curl`) don't load bundled AppImage libs.
pub fn brew_command(brew_path: &Path) -> Command {
    let mut cmd = Command::new(brew_path);
    cmd.current_dir("/");
    cmd.env("HOMEBREW_NO_ANALYTICS", "1");

    // Sanitize LD_LIBRARY_PATH if launched from an AppImage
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

    let mut path_parts: Vec<String> = vec![
        "/home/linuxbrew/.linuxbrew/bin".to_string(),
        "/home/linuxbrew/.linuxbrew/sbin".to_string(),
    ];
    if let Some(home) = dirs::home_dir() {
        path_parts.push(home.join(".linuxbrew/bin").to_string_lossy().into_owned());
        path_parts.push(home.join(".linuxbrew/sbin").to_string_lossy().into_owned());
    }
    if let Ok(existing) = std::env::var("PATH") {
        if !existing.is_empty() {
            path_parts.push(existing);
        }
    }
    cmd.env("PATH", path_parts.join(":"));
    cmd
}

pub async fn probe_environment(custom_path: Option<String>) -> BrewEnvironment {
    let Some(path) = resolve_brew_path(custom_path.as_deref()) else {
        return BrewEnvironment::default();
    };

    let path_str = path.to_string_lossy().into_owned();

    let version_out = brew_command(&path).arg("--version").output().await;
    let version = version_out.ok().and_then(|o| {
        if o.status.success() {
            String::from_utf8_lossy(&o.stdout)
                .lines()
                .next()
                .map(|s| s.trim().to_string())
        } else {
            None
        }
    });

    let prefix_out = brew_command(&path).arg("--prefix").output().await;
    let prefix = prefix_out.ok().and_then(|o| {
        if o.status.success() {
            Some(String::from_utf8_lossy(&o.stdout).trim().to_string())
        } else {
            None
        }
    });

    BrewEnvironment {
        installed: version.is_some(),
        version,
        prefix,
        path_used: Some(path_str),
    }
}

pub async fn fetch_installed(brew_path: PathBuf) -> Result<Vec<Package>, String> {
    let output = brew_command(&brew_path)
        .args(["info", "--json=v2", "--installed"])
        .output()
        .await
        .map_err(|e| format!("Failed to spawn brew: {e}"))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("brew info failed: {}", stderr.trim()));
    }

    let mut packages = parse_installed_json(&output.stdout)?;
    let mut outdated_cmd = brew_command(&brew_path);
    outdated_cmd
        .env("HOMEBREW_NO_AUTO_UPDATE", "1")
        .args(["outdated", "--greedy-auto-updates", "--json"]);
    if let Ok(outdated_out) = outdated_cmd.output().await {
        if outdated_out.status.success() {
            if let Ok(outdated_set) = parse_outdated_json(&outdated_out.stdout) {
                for pkg in &mut packages {
                    if outdated_set.contains(&(pkg.name.clone(), pkg.kind))
                        || outdated_set.contains(&(pkg.full_name.clone(), pkg.kind))
                    {
                        pkg.outdated = true;
                    }
                }
            }
        }
    }
    Ok(packages)
}

fn parse_outdated_json(
    bytes: &[u8],
) -> Result<std::collections::HashSet<(String, PackageKind)>, String> {
    let parsed: BrewOutdatedJson = serde_json::from_slice(bytes)
        .map_err(|e| format!("Failed to parse brew outdated JSON: {e}"))?;
    let mut set = std::collections::HashSet::new();
    for f in parsed.formulae {
        set.insert((f.name, PackageKind::Formula));
    }
    for c in parsed.casks {
        set.insert((c.name, PackageKind::Cask));
    }
    Ok(set)
}

fn parse_installed_json(bytes: &[u8]) -> Result<Vec<Package>, String> {
    let parsed: BrewInfoV2 =
        serde_json::from_slice(bytes).map_err(|e| format!("Failed to parse brew info JSON: {e}"))?;

    let mut packages = Vec::new();

    for f in parsed.formulae {
        let installed_entry = f.installed.first();
        let installed_version = installed_entry.map(|i| i.version.clone());
        let installed_on_request = installed_entry
            .and_then(|i| i.installed_on_request)
            .unwrap_or(false);
        let installed_as_dependency = installed_entry
            .and_then(|i| i.installed_as_dependency)
            .unwrap_or_else(|| installed_entry.is_some() && !installed_on_request);

        packages.push(Package {
            display_name: f.name.clone(),
            name: f.name,
            full_name: f.full_name,
            kind: PackageKind::Formula,
            installed_version,
            stable_version: f.versions.and_then(|v| v.stable),
            description: f.desc,
            homepage: f.homepage,
            source_url: None,
            upstream_url: None,
            license: f.license,
            tap: f.tap,
            outdated: f.outdated,
            pinned: f.pinned,
            installed_on_request,
            installed_as_dependency,
            deprecated: f.deprecated,
            disabled: f.disabled,
            linux_arches: vec!["installed".to_string()],
            dependencies: f.dependencies,
            conflicts_with: f.conflicts_with,
        });
    }

    for c in parsed.casks {
        let display_name = c.name.first().cloned().unwrap_or_else(|| c.token.clone());
        packages.push(Package {
            name: c.token.clone(),
            full_name: c.token,
            display_name,
            kind: PackageKind::Cask,
            installed_version: c.installed,
            stable_version: c.version,
            description: c.desc,
            homepage: c.homepage,
            source_url: None,
            upstream_url: None,
            license: None,
            tap: c.tap,
            outdated: c.outdated,
            pinned: false,
            installed_on_request: true,
            installed_as_dependency: false,
            deprecated: c.deprecated,
            disabled: c.disabled,
            linux_arches: vec!["installed".to_string()],
            dependencies: Vec::new(),
            conflicts_with: Vec::new(),
        });
    }

    packages.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    Ok(packages)
}

pub async fn fetch_taps(brew_path: PathBuf) -> Result<Vec<String>, String> {
    let output = brew_command(&brew_path)
        .arg("tap")
        .output()
        .await
        .map_err(|e| format!("Failed to run brew tap: {e}"))?;

    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
    }

    let taps = String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect();
    Ok(taps)
}

#[derive(Debug, Clone)]
pub struct CustomTapResult {
    pub packages: Vec<Package>,
    pub untrusted_taps: std::collections::HashSet<String>,
}

pub async fn fetch_custom_tap_packages(brew_path: PathBuf) -> Result<CustomTapResult, String> {
    let output = brew_command(&brew_path)
        .args(["tap-info", "--json", "--installed"])
        .output()
        .await
        .map_err(|e| format!("Failed to run brew tap-info: {e}"))?;

    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
    }

    let tap_infos: Vec<TapInfoJson> = serde_json::from_slice(&output.stdout)
        .map_err(|e| format!("Failed to parse tap-info JSON: {e}"))?;

    let mut formula_entries: Vec<(String, String, Option<String>)> = Vec::new();
    let mut cask_taps: Vec<(String, Vec<String>, Option<String>)> = Vec::new();

    for t in tap_infos {
        if t.name == "homebrew/core" || t.name == "homebrew/cask" {
            continue;
        }
        for f in t.formula_names {
            formula_entries.push((f, t.name.clone(), t.path.clone()));
        }
        if !t.cask_tokens.is_empty() {
            cask_taps.push((t.name, t.cask_tokens, t.path));
        }
    }

    if formula_entries.is_empty() && cask_taps.is_empty() {
        return Ok(CustomTapResult {
            packages: Vec::new(),
            untrusted_taps: std::collections::HashSet::new(),
        });
    }

    let mut packages = Vec::new();
    let mut untrusted_taps = std::collections::HashSet::new();

    if !formula_entries.is_empty() {
        let mut args = vec![
            "info".to_string(),
            "--json=v2".to_string(),
            "--formula".to_string(),
        ];
        args.extend(formula_entries.iter().map(|(n, _, _)| n.clone()));
        let mut parsed_names = std::collections::HashSet::new();

        if let Ok(out) = brew_command(&brew_path).args(&args).output().await {
            if let Ok(val) = serde_json::from_slice::<serde_json::Value>(&out.stdout) {
                if let Some(arr) = val.get("formulae").and_then(|v| v.as_array()) {
                    for item in arr {
                        if let Some(pkg) = parse_custom_formula_value(item) {
                            parsed_names.insert(pkg.full_name.clone());
                            parsed_names.insert(pkg.name.clone());
                            packages.push(pkg);
                        }
                    }
                }
            }
        }

        for (full, tap, tap_path) in formula_entries {
            let short = full.rsplit('/').next().unwrap_or(&full).to_string();
            if !parsed_names.contains(&full) && !parsed_names.contains(&short) {
                let rb = tap_path
                    .as_deref()
                    .and_then(|p| parse_rb_metadata(p, PackageKind::Formula, &short))
                    .unwrap_or_default();
                packages.push(Package {
                    display_name: rb.display_name.unwrap_or_else(|| short.clone()),
                    name: short,
                    full_name: full,
                    kind: PackageKind::Formula,
                    installed_version: None,
                    stable_version: rb.version,
                    description: rb.desc,
                    homepage: rb.homepage.or_else(|| tap_repo_url(&tap)),
                    source_url: tap_file_url(&tap, rb.rel_path.as_deref()),
                    upstream_url: rb.url,
                    license: rb.license,
                    tap,
                    outdated: false,
                    pinned: false,
                    installed_on_request: false,
                    installed_as_dependency: false,
                    deprecated: false,
                    disabled: false,
                    linux_arches: vec!["x86_64_linux".to_string(), "arm64_linux".to_string()],
                    dependencies: Vec::new(),
                    conflicts_with: Vec::new(),
                });
            }
        }
    }

    for (tap, tokens, tap_path) in cask_taps {
        let mut args = vec![
            "info".to_string(),
            "--json=v2".to_string(),
            "--cask".to_string(),
        ];
        args.extend(tokens.iter().cloned());
        let mut parsed_tokens = std::collections::HashSet::new();

        if let Ok(out) = brew_command(&brew_path).args(&args).output().await {
            let stderr = String::from_utf8_lossy(&out.stderr);
            if stderr.contains("untrusted tap") {
                untrusted_taps.insert(tap.clone());
            }
            if let Ok(val) = serde_json::from_slice::<serde_json::Value>(&out.stdout) {
                if let Some(arr) = val.get("casks").and_then(|v| v.as_array()) {
                    for item in arr {
                        if let Some(pkg) = parse_custom_cask_value(item) {
                            parsed_tokens.insert(pkg.full_name.clone());
                            parsed_tokens.insert(pkg.name.clone());
                            packages.push(pkg);
                        }
                    }
                }
            }
        }

        for full in tokens {
            let short = full.rsplit('/').next().unwrap_or(&full).to_string();
            if !parsed_tokens.contains(&full) && !parsed_tokens.contains(&short) {
                let rb = tap_path
                    .as_deref()
                    .and_then(|p| parse_rb_metadata(p, PackageKind::Cask, &short))
                    .unwrap_or_default();
                packages.push(Package {
                    display_name: rb.display_name.unwrap_or_else(|| short.clone()),
                    name: short,
                    full_name: full,
                    kind: PackageKind::Cask,
                    installed_version: None,
                    stable_version: rb.version,
                    description: rb.desc,
                    homepage: rb.homepage.or_else(|| tap_repo_url(&tap)),
                    source_url: tap_file_url(&tap, rb.rel_path.as_deref()),
                    upstream_url: rb.url,
                    license: None,
                    tap: tap.clone(),
                    outdated: false,
                    pinned: false,
                    installed_on_request: false,
                    installed_as_dependency: false,
                    deprecated: false,
                    disabled: false,
                    linux_arches: vec!["x86_64_linux".to_string(), "arm64_linux".to_string()],
                    dependencies: Vec::new(),
                    conflicts_with: Vec::new(),
                });
            }
        }
    }

    packages.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    Ok(CustomTapResult {
        packages,
        untrusted_taps,
    })
}

fn parse_custom_formula_value(v: &serde_json::Value) -> Option<Package> {
    let name = v.get("name")?.as_str()?.to_string();
    let full_name = v
        .get("full_name")
        .and_then(|x| x.as_str())
        .unwrap_or(&name)
        .to_string();
    let tap = v
        .get("tap")
        .and_then(|x| x.as_str())
        .unwrap_or("custom")
        .to_string();
    let license = v
        .get("license")
        .and_then(|l| l.as_str().map(str::to_string));
    let deps = v
        .get("dependencies")
        .and_then(|d| d.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|x| x.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    let ruby_source_path = v.get("ruby_source_path").and_then(|x| x.as_str());
    Some(Package {
        display_name: name.clone(),
        name,
        full_name,
        kind: PackageKind::Formula,
        installed_version: None,
        stable_version: v
            .get("versions")
            .and_then(|x| x.get("stable"))
            .and_then(|x| x.as_str())
            .map(str::to_string),
        description: v.get("desc").and_then(|x| x.as_str()).map(str::to_string),
        homepage: v
            .get("homepage")
            .and_then(|x| x.as_str())
            .map(str::to_string),
        source_url: tap_file_url(&tap, ruby_source_path),
        upstream_url: None,
        license,
        tap,
        outdated: false,
        pinned: false,
        installed_on_request: false,
        installed_as_dependency: false,
        deprecated: v.get("deprecated").and_then(|x| x.as_bool()).unwrap_or(false),
        disabled: v.get("disabled").and_then(|x| x.as_bool()).unwrap_or(false),
        linux_arches: vec!["x86_64_linux".to_string(), "arm64_linux".to_string()],
        dependencies: deps,
        conflicts_with: Vec::new(),
    })
}

fn parse_custom_cask_value(v: &serde_json::Value) -> Option<Package> {
    let token = v.get("token")?.as_str()?.to_string();
    let full_name = v
        .get("full_token")
        .and_then(|x| x.as_str())
        .unwrap_or(&token)
        .to_string();
    let display_name = v
        .get("name")
        .and_then(|x| x.as_array())
        .and_then(|a| a.first())
        .and_then(|x| x.as_str())
        .unwrap_or(&token)
        .to_string();
    let tap = v
        .get("tap")
        .and_then(|x| x.as_str())
        .unwrap_or("custom")
        .to_string();
    let ruby_source_path = v.get("ruby_source_path").and_then(|x| x.as_str());
    Some(Package {
        name: token,
        full_name,
        display_name,
        kind: PackageKind::Cask,
        installed_version: None,
        stable_version: v.get("version").and_then(|x| x.as_str()).map(str::to_string),
        description: v.get("desc").and_then(|x| x.as_str()).map(str::to_string),
        homepage: v
            .get("homepage")
            .and_then(|x| x.as_str())
            .map(str::to_string),
        source_url: tap_file_url(&tap, ruby_source_path),
        upstream_url: v.get("url").and_then(|x| x.as_str()).map(str::to_string),
        license: None,
        tap,
        outdated: false,
        pinned: false,
        installed_on_request: false,
        installed_as_dependency: false,
        deprecated: v.get("deprecated").and_then(|x| x.as_bool()).unwrap_or(false),
        disabled: v.get("disabled").and_then(|x| x.as_bool()).unwrap_or(false),
        linux_arches: vec!["x86_64_linux".to_string(), "arm64_linux".to_string()],
        dependencies: Vec::new(),
        conflicts_with: Vec::new(),
    })
}

#[derive(Default)]
struct RbMetadata {
    rel_path: Option<String>,
    display_name: Option<String>,
    desc: Option<String>,
    homepage: Option<String>,
    version: Option<String>,
    url: Option<String>,
    license: Option<String>,
}

fn parse_rb_metadata(tap_path: &str, kind: PackageKind, short_name: &str) -> Option<RbMetadata> {
    let base = Path::new(tap_path);
    let first_char = short_name.chars().next().unwrap_or('a').to_string();
    let rel_candidates = match kind {
        PackageKind::Formula => vec![
            format!("Formula/{short_name}.rb"),
            format!("Formula/{first_char}/{short_name}.rb"),
            format!("{short_name}.rb"),
        ],
        PackageKind::Cask => vec![
            format!("Casks/{short_name}.rb"),
            format!("Casks/{first_char}/{short_name}.rb"),
        ],
    };

    let (rel_path, content) = rel_candidates
        .into_iter()
        .find_map(|rel| {
            std::fs::read_to_string(base.join(&rel))
                .ok()
                .map(|c| (rel, c))
        })?;

    let mut meta = RbMetadata {
        rel_path: Some(rel_path),
        ..Default::default()
    };
    for line in content.lines() {
        let trimmed = line.trim();
        if meta.display_name.is_none() {
            if let Some(val) = extract_rb_string_arg(trimmed, "name") {
                meta.display_name = Some(val);
            }
        }
        if meta.desc.is_none() {
            if let Some(val) = extract_rb_string_arg(trimmed, "desc") {
                meta.desc = Some(val);
            }
        }
        if meta.homepage.is_none() {
            if let Some(val) = extract_rb_string_arg(trimmed, "homepage") {
                meta.homepage = Some(val);
            }
        }
        if meta.version.is_none() {
            if let Some(val) = extract_rb_string_arg(trimmed, "version") {
                meta.version = Some(val);
            }
        }
        if meta.url.is_none() {
            if let Some(val) = extract_rb_string_arg(trimmed, "url") {
                meta.url = Some(val);
            }
        }
        if meta.license.is_none() {
            if let Some(val) = extract_rb_string_arg(trimmed, "license") {
                meta.license = Some(val);
            }
        }
    }

    if let (Some(url), Some(ver)) = (&meta.url, &meta.version) {
        meta.url = Some(url.replace("#{version}", ver));
    }

    Some(meta)
}

fn extract_rb_string_arg(line: &str, key: &str) -> Option<String> {
    let rest = line.strip_prefix(key)?;
    if !rest.starts_with(char::is_whitespace) {
        return None;
    }
    let rest = rest.trim_start();
    let quote = rest.chars().next()?;
    if quote != '"' && quote != '\'' {
        return None;
    }
    let inner = &rest[1..];
    let end = inner.find(quote)?;
    Some(inner[..end].to_string())
}

fn tap_file_url(tap: &str, rel_path: Option<&str>) -> Option<String> {
    let repo_url = tap_repo_url(tap)?;
    if let Some(rel) = rel_path.map(|s| s.trim_start_matches('/')).filter(|s| !s.is_empty()) {
        Some(format!("{repo_url}/blob/HEAD/{rel}"))
    } else {
        Some(repo_url)
    }
}

fn tap_repo_url(tap: &str) -> Option<String> {
    let mut parts = tap.split('/');
    let user = parts.next()?;
    let repo = parts.next()?;
    if parts.next().is_some() {
        return None;
    }
    let full_repo = if repo.starts_with("homebrew-") {
        repo.to_string()
    } else {
        format!("homebrew-{repo}")
    };
    Some(format!("https://github.com/{user}/{full_repo}"))
}

pub async fn cleanup_dry_run(brew_path: PathBuf) -> Result<String, String> {
    let output = brew_command(&brew_path)
        .args(["cleanup", "-n"])
        .output()
        .await
        .map_err(|e| format!("Failed to run brew cleanup -n: {e}"))?;

    let stdout = String::from_utf8_lossy(&output.stdout);
    let summary = stdout
        .lines()
        .rev()
        .find(|l| !l.trim().is_empty())
        .map(|l| l.trim().to_string())
        .unwrap_or_else(|| "Nothing to clean up".to_string());
    Ok(summary)
}

#[derive(Debug, Clone)]
pub enum StreamEvent {
    Line(u64, String),
    Finished(u64, i32),
}

pub async fn run_brew_sequence(
    job_id: u64,
    brew_path: PathBuf,
    commands: Vec<Vec<String>>,
    tx: mpsc::UnboundedSender<StreamEvent>,
) {
    let mut last_code = 0;
    for (idx, args) in commands.into_iter().enumerate() {
        if idx > 0 {
            let _ = tx.send(StreamEvent::Line(
                job_id,
                format!("\n$ brew {}", args.join(" ")),
            ));
        }

        let mut cmd = brew_command(&brew_path);
        cmd.args(&args)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        let mut child = match cmd.spawn() {
            Ok(c) => c,
            Err(e) => {
                let _ = tx.send(StreamEvent::Line(job_id, format!("ERROR spawning brew: {e}")));
                let _ = tx.send(StreamEvent::Finished(job_id, -1));
                return;
            }
        };

        let stdout = child.stdout.take();
        let stderr = child.stderr.take();

        let tx_out = tx.clone();
        let out_handle = tokio::spawn(async move {
            if let Some(out) = stdout {
                let mut lines = BufReader::new(out).lines();
                while let Ok(Some(line)) = lines.next_line().await {
                    let _ = tx_out.send(StreamEvent::Line(job_id, line));
                }
            }
        });

        let tx_err = tx.clone();
        let err_handle = tokio::spawn(async move {
            if let Some(err) = stderr {
                let mut lines = BufReader::new(err).lines();
                while let Ok(Some(line)) = lines.next_line().await {
                    let _ = tx_err.send(StreamEvent::Line(job_id, line));
                }
            }
        });

        let status = child.wait().await;
        let _ = out_handle.await;
        let _ = err_handle.await;

        last_code = status.ok().and_then(|s| s.code()).unwrap_or(-1);
        if last_code != 0 {
            let _ = tx.send(StreamEvent::Finished(job_id, last_code));
            return;
        }
    }

    let _ = tx.send(StreamEvent::Finished(job_id, last_code));
}

#[derive(Deserialize)]
struct TapInfoJson {
    name: String,
    path: Option<String>,
    #[serde(default)]
    formula_names: Vec<String>,
    #[serde(default)]
    cask_tokens: Vec<String>,
}

#[derive(Deserialize)]
struct BrewInfoV2 {
    #[serde(default)]
    formulae: Vec<InstalledFormula>,
    #[serde(default)]
    casks: Vec<InstalledCask>,
}

#[derive(Deserialize)]
struct InstalledFormula {
    name: String,
    full_name: String,
    desc: Option<String>,
    homepage: Option<String>,
    license: Option<String>,
    tap: String,
    #[serde(default)]
    outdated: bool,
    #[serde(default)]
    pinned: bool,
    #[serde(default)]
    deprecated: bool,
    #[serde(default)]
    disabled: bool,
    #[serde(default)]
    dependencies: Vec<String>,
    #[serde(default)]
    conflicts_with: Vec<String>,
    versions: Option<FormulaVersions>,
    #[serde(default)]
    installed: Vec<FormulaInstalledEntry>,
}

#[derive(Deserialize)]
struct FormulaVersions {
    stable: Option<String>,
}

#[derive(Deserialize)]
struct FormulaInstalledEntry {
    version: String,
    installed_on_request: Option<bool>,
    installed_as_dependency: Option<bool>,
}

#[derive(Deserialize)]
struct InstalledCask {
    token: String,
    #[serde(default)]
    name: Vec<String>,
    desc: Option<String>,
    homepage: Option<String>,
    tap: String,
    version: Option<String>,
    installed: Option<String>,
    #[serde(default)]
    outdated: bool,
    #[serde(default)]
    deprecated: bool,
    #[serde(default)]
    disabled: bool,
}

#[derive(Deserialize)]
struct BrewOutdatedJson {
    #[serde(default)]
    formulae: Vec<OutdatedEntry>,
    #[serde(default)]
    casks: Vec<OutdatedEntry>,
}

#[derive(Deserialize)]
struct OutdatedEntry {
    #[serde(alias = "token")]
    name: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_outdated_marks_auto_update_casks_outdated() {
        let json = br#"{
            "formulae": [{ "name": "node" }],
            "casks": [{ "name": "telegram-desktop" }]
        }"#;
        let set = parse_outdated_json(json).expect("valid brew outdated json");
        assert!(set.contains(&("node".to_string(), PackageKind::Formula)));
        assert!(set.contains(&("telegram-desktop".to_string(), PackageKind::Cask)));
    }

    #[test]
    fn parse_installed_marks_non_requested_formulae_as_dependencies() {
        let json = br#"{
            "formulae": [
                {
                    "name": "node",
                    "full_name": "node",
                    "tap": "homebrew/core",
                    "versions": { "stable": "22.0.0" },
                    "installed": [{ "version": "22.0.0", "installed_on_request": true }]
                },
                {
                    "name": "abseil",
                    "full_name": "abseil",
                    "tap": "homebrew/core",
                    "versions": { "stable": "20260817.0" },
                    "installed": [{ "version": "20260817.0", "installed_on_request": false }]
                }
            ],
            "casks": [
                {
                    "token": "podman-desktop",
                    "name": ["Podman Desktop"],
                    "tap": "prudviteja99/tools",
                    "version": "1.31.0",
                    "installed": "1.31.0"
                }
            ]
        }"#;

        let pkgs = parse_installed_json(json).expect("valid brew info json");
        let node = pkgs.iter().find(|p| p.name == "node").unwrap();
        assert!(node.installed_on_request);
        assert!(!node.installed_as_dependency);

        let abseil = pkgs.iter().find(|p| p.name == "abseil").unwrap();
        assert!(!abseil.installed_on_request);
        assert!(abseil.installed_as_dependency);

        let cask = pkgs.iter().find(|p| p.name == "podman-desktop").unwrap();
        assert!(cask.installed_on_request);
        assert!(!cask.installed_as_dependency);
    }
}
