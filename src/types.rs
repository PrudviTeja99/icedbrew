use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PackageKind {
    Formula,
    Cask,
}

impl PackageKind {
    pub fn label(self) -> &'static str {
        match self {
            PackageKind::Formula => "CLI Tool",
            PackageKind::Cask => "GUI App",
        }
    }

    pub fn detail_label(self) -> &'static str {
        match self {
            PackageKind::Formula => "CLI Tool (Formula)",
            PackageKind::Cask => "GUI App (Cask)",
        }
    }

    pub fn brew_flag(self) -> &'static str {
        match self {
            PackageKind::Formula => "--formula",
            PackageKind::Cask => "--cask",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewMode {
    List,
    Grid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinuxArchFilter {
    Auto,
    X86_64,
    Arm64,
    AllLinux,
}

impl LinuxArchFilter {
    pub fn label(self) -> &'static str {
        match self {
            LinuxArchFilter::Auto => "Auto (Host Arch)",
            LinuxArchFilter::X86_64 => "x86_64_linux",
            LinuxArchFilter::Arm64 => "arm64_linux",
            LinuxArchFilter::AllLinux => "All Linux",
        }
    }

    pub fn matches(self, arches: &[String]) -> bool {
        if arches.is_empty() {
            return false;
        }
        match self {
            LinuxArchFilter::AllLinux => true,
            LinuxArchFilter::X86_64 => arches.iter().any(|a| a == "x86_64_linux" || a == "all"),
            LinuxArchFilter::Arm64 => arches.iter().any(|a| a == "arm64_linux" || a == "all"),
            LinuxArchFilter::Auto => {
                if cfg!(target_arch = "aarch64") {
                    arches.iter().any(|a| a == "arm64_linux" || a == "all")
                } else {
                    arches.iter().any(|a| a == "x86_64_linux" || a == "all")
                }
            }
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct BrewEnvironment {
    pub installed: bool,
    pub version: Option<String>,
    pub prefix: Option<String>,
    pub path_used: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Package {
    pub name: String,
    pub full_name: String,
    pub display_name: String,
    pub kind: PackageKind,
    pub installed_version: Option<String>,
    pub stable_version: Option<String>,
    pub description: Option<String>,
    pub homepage: Option<String>,
    pub source_url: Option<String>,
    pub upstream_url: Option<String>,
    pub license: Option<String>,
    pub tap: String,
    pub outdated: bool,
    pub pinned: bool,
    pub installed_on_request: bool,
    pub installed_as_dependency: bool,
    pub deprecated: bool,
    pub disabled: bool,
    pub linux_arches: Vec<String>,
    pub dependencies: Vec<String>,
    pub conflicts_with: Vec<String>,
}

impl Package {
    pub fn is_custom_tap(&self) -> bool {
        self.tap != "homebrew/core" && self.tap != "homebrew/cask"
    }

    pub fn install_target(&self) -> String {
        if self.is_custom_tap() {
            self.full_name.clone()
        } else {
            self.name.clone()
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SidebarTab {
    Dashboard,
    Discover,
    Library,
    Updates,
    Activity,
    Settings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KindFilter {
    All,
    Formulae,
    Casks,
}

impl KindFilter {
    pub fn label(self) -> &'static str {
        match self {
            KindFilter::Casks => "Graphical Apps",
            KindFilter::Formulae => "Terminal Tools",
            KindFilter::All => "All",
        }
    }

    pub fn matches(self, kind: PackageKind) -> bool {
        match self {
            KindFilter::All => true,
            KindFilter::Formulae => kind == PackageKind::Formula,
            KindFilter::Casks => kind == PackageKind::Cask,
        }
    }
}

#[derive(Debug, Clone)]
pub struct JobOutput {
    pub id: u64,
    pub command: String,
    pub lines: Vec<String>,
    pub running: bool,
    pub exit_code: Option<i32>,
    pub started_at: String,
    pub progress: f32,
    pub stage: String,
}

impl JobOutput {
    pub fn update_progress_from_line(&mut self, line: &str) {
        let lower = line.to_lowercase();
        let trimmed = line.trim();
        if lower.contains("==> fetching") {
            self.progress = self.progress.max(0.18);
            self.stage = trimmed.trim_start_matches("==>").trim().to_string();
        } else if lower.contains("==> downloading") {
            self.progress = self.progress.max(0.35);
            self.stage = trimmed.trim_start_matches("==>").trim().to_string();
        } else if lower.contains("==> verifying") || lower.contains("==> checking") {
            self.progress = self.progress.max(0.55);
            self.stage = trimmed.trim_start_matches("==>").trim().to_string();
        } else if lower.contains("==> pouring")
            || lower.contains("==> installing")
            || lower.contains("==> moving")
            || lower.contains("==> extracting")
        {
            self.progress = self.progress.max(0.72);
            self.stage = trimmed.trim_start_matches("==>").trim().to_string();
        } else if lower.contains("==> linking")
            || lower.contains("==> caveats")
            || lower.contains("==> running")
        {
            self.progress = self.progress.max(0.90);
            self.stage = trimmed.trim_start_matches("==>").trim().to_string();
        } else if line.contains("🍺") || lower.contains("was successfully installed") {
            self.progress = 1.0;
            self.stage = "Installed".to_string();
        } else if trimmed.ends_with('%') {
            if let Some(pct_str) = trimmed.split_whitespace().last() {
                if let Ok(pct) = pct_str.trim_end_matches('%').parse::<f32>() {
                    let mapped = 0.35 + (pct.clamp(0.0, 100.0) / 100.0) * 0.25;
                    self.progress = self.progress.max(mapped);
                }
            }
        }
    }
}

/// Returns a relevance tier (`0` = exact name match, `4` = description/tap match)
/// or `None` if any whitespace-separated token in `query` fails to match.
pub fn search_score(pkg: &Package, query: &str) -> Option<u8> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return Some(0);
    }

    let name = pkg.name.to_lowercase();
    let display = pkg.display_name.to_lowercase();
    let full = pkg.full_name.to_lowercase();
    let tap = pkg.tap.to_lowercase();
    let desc = pkg
        .description
        .as_deref()
        .unwrap_or("")
        .to_lowercase();

    let tokens: Vec<&str> = q.split_whitespace().collect();
    let all_tokens_match = tokens.iter().all(|tok| {
        name.contains(tok)
            || display.contains(tok)
            || full.contains(tok)
            || tap.contains(tok)
            || desc.contains(tok)
    });
    if !all_tokens_match {
        return None;
    }

    if name == q || display == q || full == q {
        Some(0)
    } else if name.starts_with(&q) || display.starts_with(&q) {
        Some(1)
    } else if name.contains(&q) || display.contains(&q) || full.contains(&q) {
        Some(2)
    } else if tokens
        .iter()
        .all(|tok| name.contains(tok) || display.contains(tok) || full.contains(tok))
    {
        Some(3)
    } else {
        Some(4)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_pkg(name: &str, display_name: &str, desc: &str) -> Package {
        Package {
            name: name.to_string(),
            full_name: name.to_string(),
            display_name: display_name.to_string(),
            kind: PackageKind::Formula,
            installed_version: None,
            stable_version: None,
            description: Some(desc.to_string()),
            homepage: None,
            source_url: None,
            upstream_url: None,
            license: None,
            tap: "homebrew/core".to_string(),
            outdated: false,
            pinned: false,
            installed_on_request: false,
            installed_as_dependency: false,
            deprecated: false,
            disabled: false,
            linux_arches: vec!["x86_64_linux".to_string()],
            dependencies: Vec::new(),
            conflicts_with: Vec::new(),
        }
    }

    #[test]
    fn exact_match_outranks_description_match() {
        let openjdk = mk_pkg("openjdk", "openjdk", "Development kit for the Java programming language");
        let openjdk17 = mk_pkg("openjdk@17", "openjdk@17", "Development kit for the Java programming language");
        let corretto = mk_pkg("corretto", "AWS Corretto JDK", "OpenJDK distribution from Amazon");

        let s_exact = search_score(&openjdk, "openjdk").unwrap();
        let s_prefix = search_score(&openjdk17, "openjdk").unwrap();
        let s_desc = search_score(&corretto, "openjdk").unwrap();
        assert!(s_exact < s_prefix);
        assert!(s_prefix < s_desc);
    }

    #[test]
    fn multi_token_search_matches_across_fields() {
        let corretto = mk_pkg("corretto", "AWS Corretto JDK", "OpenJDK distribution from Amazon");
        assert!(search_score(&corretto, "aws amazon").is_some());
        assert!(search_score(&corretto, "aws nonexistent").is_none());
    }
}
