use std::collections::HashMap;
use std::io::Read;
use std::path::PathBuf;

use chrono::Utc;
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use flate2::Compression;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::types::{Package, PackageKind};

const BUNDLED_FORMULA_GZ: &[u8] = include_bytes!("../../data/catalog/formula.json.gz");
const BUNDLED_CASK_GZ: &[u8] = include_bytes!("../../data/catalog/cask.json.gz");
const BUNDLED_MANIFEST: &str = include_str!("../../data/catalog/manifest.json");

const FORMULA_API_URL: &str = "https://formulae.brew.sh/api/formula.json";
const CASK_API_URL: &str = "https://formulae.brew.sh/api/cask.json";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CatalogManifest {
    pub as_of: String,
    pub formula_count: usize,
    pub cask_count: usize,
    #[serde(default)]
    pub source: String,
}

#[derive(Debug, Clone)]
pub struct LinuxCatalog {
    pub packages: Vec<Package>,
    pub total_upstream_formulae: usize,
    pub total_upstream_casks: usize,
    pub linux_formula_count: usize,
    pub linux_cask_count: usize,
    pub as_of: String,
    pub source_label: String,
}

impl LinuxCatalog {
    pub fn is_stale(&self) -> bool {
        let Ok(dt) = chrono::DateTime::parse_from_rfc3339(&self.as_of) else {
            return true;
        };
        Utc::now()
            .signed_duration_since(dt.with_timezone(&Utc))
            .num_hours()
            >= 24
    }

    pub fn load() -> Result<Self, String> {
        if let Some(dir) = user_catalog_dir() {
            let f_path = dir.join("formula.json.gz");
            let c_path = dir.join("cask.json.gz");
            let m_path = dir.join("manifest.json");
            if f_path.is_file() && c_path.is_file() && m_path.is_file() {
                if let (Ok(f_bytes), Ok(c_bytes), Ok(m_str)) = (
                    std::fs::read(&f_path),
                    std::fs::read(&c_path),
                    std::fs::read_to_string(&m_path),
                ) {
                    if let Ok(cat) = Self::from_gz_bytes(&f_bytes, &c_bytes, &m_str, "User Refreshed") {
                        return Ok(cat);
                    }
                }
            }
        }

        Self::from_gz_bytes(
            BUNDLED_FORMULA_GZ,
            BUNDLED_CASK_GZ,
            BUNDLED_MANIFEST,
            "Bundled Snapshot",
        )
    }

    fn from_gz_bytes(
        formula_gz: &[u8],
        cask_gz: &[u8],
        manifest_str: &str,
        source_label: &str,
    ) -> Result<Self, String> {
        let manifest: CatalogManifest = serde_json::from_str(manifest_str)
            .unwrap_or(CatalogManifest {
                as_of: "unknown".to_string(),
                formula_count: 0,
                cask_count: 0,
                source: source_label.to_string(),
            });

        let formula_raw = gunzip_bytes(formula_gz)?;
        let cask_raw = gunzip_bytes(cask_gz)?;

        let raw_formulae: Vec<RawFormula> =
            serde_json::from_slice(&formula_raw).map_err(|e| format!("Formula JSON parse: {e}"))?;
        let raw_casks: Vec<RawCask> =
            serde_json::from_slice(&cask_raw).map_err(|e| format!("Cask JSON parse: {e}"))?;

        let total_upstream_formulae = raw_formulae.len();
        let total_upstream_casks = raw_casks.len();

        let mut packages = Vec::new();
        let mut linux_formula_count = 0usize;
        let mut linux_cask_count = 0usize;

        for f in raw_formulae {
            let linux_arches = extract_formula_linux_arches(&f.bottle);
            if linux_arches.is_empty() {
                continue;
            }
            linux_formula_count += 1;
            let source_url = build_brew_github_url(&f.tap, f.ruby_source_path.as_deref());
            let upstream_url = f.urls.and_then(|u| u.stable).and_then(|s| s.url);
            packages.push(Package {
                display_name: f.name.clone(),
                name: f.name,
                full_name: f.full_name,
                kind: PackageKind::Formula,
                installed_version: None,
                stable_version: f.versions.and_then(|v| v.stable),
                description: f.desc,
                homepage: f.homepage,
                source_url,
                upstream_url,
                license: extract_license(f.license),
                tap: f.tap,
                outdated: false,
                pinned: false,
                installed_on_request: false,
                installed_as_dependency: false,
                deprecated: f.deprecated,
                disabled: f.disabled,
                linux_arches,
                dependencies: f.dependencies,
                conflicts_with: f.conflicts_with,
            });
        }

        for c in raw_casks {
            let linux_arches = extract_cask_linux_arches(&c.variations, c.depends_on.as_ref());
            if linux_arches.is_empty() {
                continue;
            }
            linux_cask_count += 1;
            let display_name = c
                .name
                .first()
                .cloned()
                .unwrap_or_else(|| c.token.clone());
            let deps = c
                .depends_on
                .and_then(|d| d.formula)
                .unwrap_or_default();
            let source_url = build_brew_github_url(&c.tap, c.ruby_source_path.as_deref());
            let upstream_url = extract_cask_linux_url(&c.variations).or(c.url);
            let deprecated =
                extract_cask_linux_flag(&c.variations, &linux_arches, "deprecated", c.deprecated);
            let disabled =
                extract_cask_linux_flag(&c.variations, &linux_arches, "disabled", c.disabled);
            packages.push(Package {
                name: c.token.clone(),
                full_name: c.token,
                display_name,
                kind: PackageKind::Cask,
                installed_version: None,
                stable_version: c.version,
                description: c.desc,
                homepage: c.homepage,
                source_url,
                upstream_url,
                license: None,
                tap: c.tap,
                outdated: false,
                pinned: false,
                installed_on_request: false,
                installed_as_dependency: false,
                deprecated,
                disabled,
                linux_arches,
                dependencies: deps,
                conflicts_with: Vec::new(),
            });
        }

        packages.sort_by_key(|a| a.name.to_lowercase());

        Ok(Self {
            packages,
            total_upstream_formulae,
            total_upstream_casks,
            linux_formula_count,
            linux_cask_count,
            as_of: manifest.as_of,
            source_label: source_label.to_string(),
        })
    }
}

pub async fn refresh_catalog_from_network() -> Result<LinuxCatalog, String> {
    refresh_catalog_from_urls(FORMULA_API_URL, CASK_API_URL, user_catalog_dir()).await
}

async fn refresh_catalog_from_urls(
    formula_url: &str,
    cask_url: &str,
    target_dir: Option<PathBuf>,
) -> Result<LinuxCatalog, String> {
    let client = reqwest::Client::builder()
        .user_agent("icedbrew/0.1")
        .timeout(std::time::Duration::from_secs(60))
        .build()
        .map_err(|e| format!("HTTP client error: {e}"))?;

    let f_bytes = client
        .get(formula_url)
        .send()
        .await
        .map_err(|e| format!("Failed to fetch formula.json: {e}"))?
        .error_for_status()
        .map_err(|e| format!("formula.json HTTP error: {e}"))?
        .bytes()
        .await
        .map_err(|e| format!("Failed reading formula.json: {e}"))?;

    let c_bytes = client
        .get(cask_url)
        .send()
        .await
        .map_err(|e| format!("Failed to fetch cask.json: {e}"))?
        .error_for_status()
        .map_err(|e| format!("cask.json HTTP error: {e}"))?
        .bytes()
        .await
        .map_err(|e| format!("Failed reading cask.json: {e}"))?;

    let f_gz = gzip_bytes(&f_bytes)?;
    let c_gz = gzip_bytes(&c_bytes)?;

    let manifest = CatalogManifest {
        as_of: Utc::now().to_rfc3339(),
        formula_count: 0,
        cask_count: 0,
        source: "User Refreshed".to_string(),
    };
    let manifest_str =
        serde_json::to_string_pretty(&manifest).map_err(|e| format!("Manifest JSON: {e}"))?;

    if let Some(dir) = target_dir {
        std::fs::create_dir_all(&dir).map_err(|e| format!("Create catalog dir: {e}"))?;
        std::fs::write(dir.join("formula.json.gz"), &f_gz)
            .map_err(|e| format!("Write formula.json.gz: {e}"))?;
        std::fs::write(dir.join("cask.json.gz"), &c_gz)
            .map_err(|e| format!("Write cask.json.gz: {e}"))?;
        std::fs::write(dir.join("manifest.json"), &manifest_str)
            .map_err(|e| format!("Write manifest.json: {e}"))?;
    }

    LinuxCatalog::from_gz_bytes(&f_gz, &c_gz, &manifest_str, "User Refreshed")
}

fn user_catalog_dir() -> Option<PathBuf> {
    dirs::data_local_dir().map(|d| d.join("icedbrew").join("catalog"))
}

fn gunzip_bytes(input: &[u8]) -> Result<Vec<u8>, String> {
    let mut decoder = GzDecoder::new(input);
    let mut out = Vec::new();
    decoder
        .read_to_end(&mut out)
        .map_err(|e| format!("Gzip decode failed: {e}"))?;
    Ok(out)
}

fn gzip_bytes(input: &[u8]) -> Result<Vec<u8>, String> {
    use std::io::Write;
    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    encoder
        .write_all(input)
        .map_err(|e| format!("Gzip encode failed: {e}"))?;
    encoder
        .finish()
        .map_err(|e| format!("Gzip finish failed: {e}"))
}

fn extract_formula_linux_arches(bottle: &Option<RawBottle>) -> Vec<String> {
    let Some(bottle) = bottle else {
        return Vec::new();
    };
    let Some(stable) = &bottle.stable else {
        return Vec::new();
    };
    let mut arches = Vec::new();
    for key in stable.files.keys() {
        if key == "x86_64_linux" || key == "arm64_linux" || key == "all" {
            arches.push(key.clone());
        }
    }
    arches.sort();
    arches
}

fn extract_cask_linux_arches(
    variations: &Option<HashMap<String, Value>>,
    top_depends_on: Option<&RawCaskDependsOn>,
) -> Vec<String> {
    let Some(vars) = variations else {
        return Vec::new();
    };
    let top_has_macos = top_depends_on.is_some_and(|d| d.macos.is_some());
    let mut arches = Vec::new();
    for (key, val) in vars {
        if !key.contains("linux") {
            continue;
        }
        let var_has_macos = match val.get("depends_on") {
            Some(dep) => dep.get("macos").is_some(),
            None => top_has_macos,
        };
        if !var_has_macos {
            arches.push(key.clone());
        }
    }
    arches.sort();
    arches
}

fn build_brew_github_url(tap: &str, ruby_source_path: Option<&str>) -> Option<String> {
    let rel = ruby_source_path?.trim_start_matches('/');
    let repo = match tap {
        "homebrew/core" => "Homebrew/homebrew-core",
        "homebrew/cask" => "Homebrew/homebrew-cask",
        _ => return None,
    };
    Some(format!("https://github.com/{repo}/blob/HEAD/{rel}"))
}

fn extract_cask_linux_flag(
    variations: &Option<HashMap<String, Value>>,
    linux_arches: &[String],
    field: &str,
    top_default: bool,
) -> bool {
    let Some(vars) = variations.as_ref() else {
        return top_default;
    };
    let preferred = if cfg!(target_arch = "aarch64") {
        "arm64_linux"
    } else {
        "x86_64_linux"
    };
    if linux_arches.iter().any(|a| a == preferred) {
        if let Some(flag) = vars
            .get(preferred)
            .and_then(|v| v.get(field))
            .and_then(|b| b.as_bool())
        {
            return flag;
        }
    }
    for arch in linux_arches {
        if let Some(flag) = vars
            .get(arch)
            .and_then(|v| v.get(field))
            .and_then(|b| b.as_bool())
        {
            return flag;
        }
    }
    top_default
}

fn extract_cask_linux_url(variations: &Option<HashMap<String, Value>>) -> Option<String> {
    let vars = variations.as_ref()?;
    for key in ["x86_64_linux", "arm64_linux"] {
        if let Some(url) = vars.get(key).and_then(|v| v.get("url")).and_then(|u| u.as_str()) {
            return Some(url.to_string());
        }
    }
    None
}

fn extract_license(v: Option<Value>) -> Option<String> {
    fn first_str(val: &Value) -> Option<String> {
        match val {
            Value::String(s) if !s.trim().is_empty() => Some(s.clone()),
            Value::Array(arr) => arr.iter().find_map(first_str),
            Value::Object(map) => map.values().find_map(first_str),
            _ => None,
        }
    }
    v.as_ref().and_then(first_str)
}

#[derive(Deserialize)]
struct RawFormula {
    name: String,
    full_name: String,
    desc: Option<String>,
    homepage: Option<String>,
    license: Option<Value>,
    #[serde(default)]
    deprecated: bool,
    #[serde(default)]
    disabled: bool,
    #[serde(default)]
    dependencies: Vec<String>,
    #[serde(default)]
    conflicts_with: Vec<String>,
    versions: Option<RawVersions>,
    urls: Option<RawUrls>,
    ruby_source_path: Option<String>,
    tap: String,
    bottle: Option<RawBottle>,
}

#[derive(Deserialize)]
struct RawUrls {
    stable: Option<RawStableUrl>,
}

#[derive(Deserialize)]
struct RawStableUrl {
    url: Option<String>,
}

#[derive(Deserialize)]
struct RawVersions {
    stable: Option<String>,
}

#[derive(Deserialize)]
struct RawBottle {
    stable: Option<RawBottleStable>,
}

#[derive(Deserialize)]
struct RawBottleStable {
    #[serde(default)]
    files: HashMap<String, Value>,
}

#[derive(Deserialize)]
struct RawCask {
    token: String,
    #[serde(default)]
    name: Vec<String>,
    desc: Option<String>,
    homepage: Option<String>,
    #[serde(default)]
    deprecated: bool,
    #[serde(default)]
    disabled: bool,
    version: Option<String>,
    url: Option<String>,
    ruby_source_path: Option<String>,
    tap: String,
    variations: Option<HashMap<String, Value>>,
    depends_on: Option<RawCaskDependsOn>,
}

#[derive(Deserialize)]
struct RawCaskDependsOn {
    formula: Option<Vec<String>>,
    macos: Option<Value>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Duration;
    use serde_json::json;

    #[test]
    fn is_stale_checks_24h_threshold_and_invalid_timestamps() {
        let make_cat = |as_of: &str| LinuxCatalog {
            packages: Vec::new(),
            total_upstream_formulae: 0,
            total_upstream_casks: 0,
            linux_formula_count: 0,
            linux_cask_count: 0,
            as_of: as_of.to_string(),
            source_label: "test".to_string(),
        };

        let fresh = (Utc::now() - Duration::hours(2)).to_rfc3339();
        assert!(!make_cat(&fresh).is_stale());

        let exact_24h = (Utc::now() - Duration::hours(24)).to_rfc3339();
        assert!(make_cat(&exact_24h).is_stale());

        let old = (Utc::now() - Duration::hours(48)).to_rfc3339();
        assert!(make_cat(&old).is_stale());

        assert!(make_cat("unknown").is_stale());
        assert!(make_cat("not-a-date").is_stale());
    }

    #[test]
    fn gzip_and_gunzip_round_trip_and_reject_corrupt_data() {
        let data = br#"[{"name":"ripgrep"}]"#;
        let gz = gzip_bytes(data).expect("gzip encode");
        assert_eq!(gunzip_bytes(&gz).expect("gzip decode"), data);

        let empty_gz = gzip_bytes(b"").expect("gzip empty");
        assert!(gunzip_bytes(&empty_gz).expect("gunzip empty").is_empty());

        assert!(gunzip_bytes(b"not gzip").is_err());
    }

    #[test]
    fn extract_formula_linux_arches_filters_and_sorts() {
        assert!(extract_formula_linux_arches(&None).is_empty());
        assert!(extract_formula_linux_arches(&Some(RawBottle { stable: None })).is_empty());

        let mut files = HashMap::new();
        files.insert("arm64_sonoma".to_string(), json!({}));
        files.insert("ventura".to_string(), json!({}));
        let mac_only = Some(RawBottle {
            stable: Some(RawBottleStable { files }),
        });
        assert!(extract_formula_linux_arches(&mac_only).is_empty());

        let mut files = HashMap::new();
        files.insert("x86_64_linux".to_string(), json!({}));
        files.insert("arm64_linux".to_string(), json!({}));
        files.insert("all".to_string(), json!({}));
        files.insert("arm64_sonoma".to_string(), json!({}));
        let mixed = Some(RawBottle {
            stable: Some(RawBottleStable { files }),
        });
        assert_eq!(
            extract_formula_linux_arches(&mixed),
            vec!["all", "arm64_linux", "x86_64_linux"]
        );
    }

    #[test]
    fn extract_cask_linux_arches_respects_macos_depends_on_inheritance_and_override() {
        assert!(extract_cask_linux_arches(&None, None).is_empty());

        let mut vars = HashMap::new();
        vars.insert("arm64_sonoma".to_string(), json!({}));
        assert!(extract_cask_linux_arches(&Some(vars), None).is_empty());

        // Top-level macos dependency excludes linux variations unless overridden without macos
        let top_macos = RawCaskDependsOn {
            formula: None,
            macos: Some(json!({ ">=": ["12"] })),
        };
        let mut vars = HashMap::new();
        vars.insert("x86_64_linux".to_string(), json!({}));
        vars.insert(
            "arm64_linux".to_string(),
            json!({ "depends_on": { "formula": ["libfoo"] } }),
        );
        assert_eq!(
            extract_cask_linux_arches(&Some(vars), Some(&top_macos)),
            vec!["arm64_linux"]
        );

        // Variation-level macos dependency excludes that variation even without top-level macos
        let mut vars = HashMap::new();
        vars.insert(
            "x86_64_linux".to_string(),
            json!({ "depends_on": { "macos": { ">=": ["13"] } } }),
        );
        vars.insert("arm64_linux".to_string(), json!({}));
        assert_eq!(
            extract_cask_linux_arches(&Some(vars), None),
            vec!["arm64_linux"]
        );
    }

    #[test]
    fn extract_cask_linux_flag_prefers_host_arch_then_other_linux_then_default() {
        assert!(extract_cask_linux_flag(&None, &[], "deprecated", true));
        assert!(!extract_cask_linux_flag(&None, &[], "deprecated", false));

        let preferred = if cfg!(target_arch = "aarch64") {
            "arm64_linux"
        } else {
            "x86_64_linux"
        };
        let other = if cfg!(target_arch = "aarch64") {
            "x86_64_linux"
        } else {
            "arm64_linux"
        };

        let mut vars = HashMap::new();
        vars.insert(preferred.to_string(), json!({ "deprecated": false }));
        vars.insert(other.to_string(), json!({ "deprecated": true }));
        let arches = vec!["arm64_linux".to_string(), "x86_64_linux".to_string()];
        assert!(!extract_cask_linux_flag(&Some(vars.clone()), &arches, "deprecated", true));

        // When preferred lacks the field, fall back to the other Linux arch
        vars.insert(preferred.to_string(), json!({}));
        assert!(extract_cask_linux_flag(&Some(vars), &arches, "deprecated", false));

        // When neither variation has the field, fall back to top-level default
        let mut vars_empty = HashMap::new();
        vars_empty.insert(preferred.to_string(), json!({}));
        assert!(extract_cask_linux_flag(&Some(vars_empty), &arches, "disabled", true));
    }

    #[test]
    fn extract_cask_linux_url_and_brew_github_url_and_license() {
        let mut vars = HashMap::new();
        vars.insert(
            "arm64_linux".to_string(),
            json!({ "url": "https://example.com/arm64.tar.gz" }),
        );
        assert_eq!(
            extract_cask_linux_url(&Some(vars.clone())),
            Some("https://example.com/arm64.tar.gz".to_string())
        );
        vars.insert(
            "x86_64_linux".to_string(),
            json!({ "url": "https://example.com/x86.tar.gz" }),
        );
        assert_eq!(
            extract_cask_linux_url(&Some(vars)),
            Some("https://example.com/x86.tar.gz".to_string())
        );
        assert_eq!(extract_cask_linux_url(&None), None);

        assert_eq!(
            build_brew_github_url("homebrew/core", Some("/Formula/r/ripgrep.rb")),
            Some("https://github.com/Homebrew/homebrew-core/blob/HEAD/Formula/r/ripgrep.rb".to_string())
        );
        assert_eq!(
            build_brew_github_url("homebrew/cask", Some("Casks/f/firefox.rb")),
            Some("https://github.com/Homebrew/homebrew-cask/blob/HEAD/Casks/f/firefox.rb".to_string())
        );
        assert_eq!(build_brew_github_url("custom/tap", Some("Formula/x.rb")), None);
        assert_eq!(build_brew_github_url("homebrew/core", None), None);

        assert_eq!(extract_license(Some(json!("MIT"))), Some("MIT".to_string()));
        assert_eq!(extract_license(Some(json!("   "))), None);
        assert_eq!(
            extract_license(Some(json!(["Apache-2.0", "MIT"]))),
            Some("Apache-2.0".to_string())
        );
        assert_eq!(
            extract_license(Some(json!({ "any_of": ["BSD-3-Clause", "GPL-2.0"] }))),
            Some("BSD-3-Clause".to_string())
        );
        assert_eq!(extract_license(Some(json!(null))), None);
        assert_eq!(extract_license(None), None);
    }

    #[test]
    fn from_gz_bytes_filters_sorts_and_handles_errors() {
        let formulae = json!([
            {
                "name": "zeta",
                "full_name": "zeta",
                "desc": "Linux formula",
                "homepage": "https://example.com/zeta",
                "license": "MIT",
                "dependencies": ["openssl@3"],
                "conflicts_with": ["zeta-old"],
                "versions": { "stable": "1.0.0" },
                "urls": { "stable": { "url": "https://example.com/zeta-1.0.tar.gz" } },
                "ruby_source_path": "Formula/z/zeta.rb",
                "tap": "homebrew/core",
                "bottle": { "stable": { "files": { "x86_64_linux": {} } } }
            },
            {
                "name": "mac-only-tool",
                "full_name": "mac-only-tool",
                "tap": "homebrew/core",
                "bottle": { "stable": { "files": { "arm64_sonoma": {} } } }
            }
        ]);
        let casks = json!([
            {
                "token": "alpha-app",
                "name": [],
                "desc": "Linux cask",
                "homepage": "https://example.com/alpha",
                "deprecated": true,
                "version": "2.3.4",
                "url": "https://example.com/mac.dmg",
                "ruby_source_path": "Casks/a/alpha-app.rb",
                "tap": "homebrew/cask",
                "depends_on": { "formula": ["gtk4"] },
                "variations": {
                    "x86_64_linux": {
                        "url": "https://example.com/linux.tar.gz",
                        "deprecated": false
                    },
                    "arm64_linux": {
                        "deprecated": false
                    }
                }
            },
            {
                "token": "mac-only-app",
                "name": ["Mac App"],
                "tap": "homebrew/cask",
                "variations": { "sonoma": {} }
            }
        ]);

        let f_gz = gzip_bytes(&serde_json::to_vec(&formulae).unwrap()).unwrap();
        let c_gz = gzip_bytes(&serde_json::to_vec(&casks).unwrap()).unwrap();
        let cat = LinuxCatalog::from_gz_bytes(&f_gz, &c_gz, "invalid manifest", "Test Source")
            .expect("valid catalog");

        assert_eq!(cat.source_label, "Test Source");
        assert_eq!(cat.as_of, "unknown");
        assert_eq!(cat.total_upstream_formulae, 2);
        assert_eq!(cat.total_upstream_casks, 2);
        assert_eq!(cat.linux_formula_count, 1);
        assert_eq!(cat.linux_cask_count, 1);
        assert_eq!(cat.packages.len(), 2);

        // Sorted case-insensitively: alpha-app before zeta
        let cask = &cat.packages[0];
        assert_eq!(cask.name, "alpha-app");
        assert_eq!(cask.display_name, "alpha-app"); // fallback to token
        assert_eq!(cask.kind, PackageKind::Cask);
        assert!(!cask.deprecated); // overridden by Linux variation
        assert_eq!(
            cask.upstream_url.as_deref(),
            Some("https://example.com/linux.tar.gz")
        );
        assert_eq!(cask.dependencies, vec!["gtk4"]);
        assert_eq!(
            cask.source_url.as_deref(),
            Some("https://github.com/Homebrew/homebrew-cask/blob/HEAD/Casks/a/alpha-app.rb")
        );

        let formula = &cat.packages[1];
        assert_eq!(formula.name, "zeta");
        assert_eq!(formula.kind, PackageKind::Formula);
        assert_eq!(formula.stable_version.as_deref(), Some("1.0.0"));
        assert_eq!(formula.license.as_deref(), Some("MIT"));
        assert_eq!(formula.dependencies, vec!["openssl@3"]);
        assert_eq!(formula.conflicts_with, vec!["zeta-old"]);
        assert_eq!(
            formula.upstream_url.as_deref(),
            Some("https://example.com/zeta-1.0.tar.gz")
        );

        let bad_gz = gzip_bytes(b"not json").unwrap();
        assert!(LinuxCatalog::from_gz_bytes(&bad_gz, &c_gz, "{}", "t").is_err());
        assert!(LinuxCatalog::from_gz_bytes(&f_gz, &bad_gz, "{}", "t").is_err());
        assert!(LinuxCatalog::from_gz_bytes(b"corrupt", &c_gz, "{}", "t").is_err());
    }

    #[test]
    fn bundled_snapshot_loads_valid_sorted_linux_catalog() {
        let cat = LinuxCatalog::from_gz_bytes(
            BUNDLED_FORMULA_GZ,
            BUNDLED_CASK_GZ,
            BUNDLED_MANIFEST,
            "Bundled Snapshot",
        )
        .expect("bundled catalog snapshot should decode cleanly");

        assert!(cat.linux_formula_count > 0);
        assert!(cat.linux_cask_count > 0);
        assert_eq!(
            cat.packages.len(),
            cat.linux_formula_count + cat.linux_cask_count
        );
        assert!(cat
            .packages
            .windows(2)
            .all(|w| w[0].name.to_lowercase() <= w[1].name.to_lowercase()));
        assert!(cat.packages.iter().all(|p| !p.linux_arches.is_empty()));
        assert_ne!(cat.as_of, "unknown");
    }

    fn spawn_json_server(status: &str, body: Vec<u8>) -> String {
        use std::io::{Read, Write};
        use std::net::TcpListener;

        let listener = TcpListener::bind("127.0.0.1:0").expect("bind mock server");
        let addr = listener.local_addr().unwrap();
        let status = status.to_string();
        std::thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut buf = [0u8; 2048];
                let _ = stream.read(&mut buf);
                let header = format!(
                    "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(header.as_bytes());
                let _ = stream.write_all(&body);
            }
        });
        format!("http://{addr}/")
    }

    #[test]
    fn refresh_catalog_from_urls_downloads_caches_and_handles_http_errors() {
        let rt = tokio::runtime::Runtime::new().expect("tokio runtime");
        let dir = std::env::temp_dir().join(format!("icedbrew_cat_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);

        let f_body = serde_json::to_vec(&json!([
            {
                "name": "rg",
                "full_name": "rg",
                "tap": "homebrew/core",
                "bottle": { "stable": { "files": { "x86_64_linux": {} } } }
            }
        ]))
        .unwrap();
        let c_body = serde_json::to_vec(&json!([
            {
                "token": "app",
                "name": ["App"],
                "tap": "homebrew/cask",
                "variations": { "x86_64_linux": {} }
            }
        ]))
        .unwrap();

        let f_url = spawn_json_server("200 OK", f_body);
        let c_url = spawn_json_server("200 OK", c_body);

        let cat = rt
            .block_on(refresh_catalog_from_urls(&f_url, &c_url, Some(dir.clone())))
            .expect("refresh should succeed");
        assert_eq!(cat.source_label, "User Refreshed");
        assert_eq!(cat.linux_formula_count, 1);
        assert_eq!(cat.linux_cask_count, 1);
        assert!(dir.join("formula.json.gz").is_file());
        assert!(dir.join("cask.json.gz").is_file());
        assert!(dir.join("manifest.json").is_file());

        let err_url = spawn_json_server("503 Service Unavailable", b"down".to_vec());
        assert!(rt
            .block_on(refresh_catalog_from_urls(&err_url, &err_url, Some(dir.clone())))
            .is_err());

        let _ = std::fs::remove_dir_all(&dir);
    }
}
