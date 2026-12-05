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

        packages.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));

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
    let client = reqwest::Client::builder()
        .user_agent("icedbrew/0.1")
        .timeout(std::time::Duration::from_secs(60))
        .build()
        .map_err(|e| format!("HTTP client error: {e}"))?;

    let f_bytes = client
        .get(FORMULA_API_URL)
        .send()
        .await
        .map_err(|e| format!("Failed to fetch formula.json: {e}"))?
        .error_for_status()
        .map_err(|e| format!("formula.json HTTP error: {e}"))?
        .bytes()
        .await
        .map_err(|e| format!("Failed reading formula.json: {e}"))?;

    let c_bytes = client
        .get(CASK_API_URL)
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

    if let Some(dir) = user_catalog_dir() {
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
