use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PackageKind {
    Formula,
    Cask,
}

impl PackageKind {
    pub fn label(self) -> &'static str {
        match self {
            PackageKind::Formula => "Formula",
            PackageKind::Cask => "Cask",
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
    pub fn is_installed(&self) -> bool {
        self.installed_version.is_some()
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
            KindFilter::All => "All",
            KindFilter::Formulae => "Formulae",
            KindFilter::Casks => "Casks",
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
