use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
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

pub const MAX_JOB_LINES: usize = 2000;

#[derive(Debug, Clone)]
pub struct JobOutput {
    pub id: u64,
    pub command: String,
    pub lines: Vec<String>,
    pub truncated_lines: usize,
    pub cached_log: String,
    pub running: bool,
    pub exit_code: Option<i32>,
    pub started_at: String,
    pub progress: f32,
    pub stage: String,
}

impl JobOutput {
    pub fn new(id: u64, command: String, first_line: String, started_at: String) -> Self {
        Self {
            id,
            command,
            cached_log: first_line.clone(),
            lines: vec![first_line],
            truncated_lines: 0,
            running: true,
            exit_code: None,
            started_at,
            progress: 0.08,
            stage: "Starting...".to_string(),
        }
    }

    pub fn push_line(&mut self, line: String) {
        self.update_progress_from_line(&line);
        if !self.cached_log.is_empty() || !self.lines.is_empty() {
            self.cached_log.push('\n');
        }
        self.cached_log.push_str(&line);
        self.lines.push(line);

        if self.lines.len() > MAX_JOB_LINES {
            let overflow = self.lines.len() - MAX_JOB_LINES;
            self.lines.drain(..overflow);
            self.truncated_lines += overflow;
            self.cached_log = self.lines.join("\n");
        }
    }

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

    #[test]
    fn package_kind_labels_and_brew_flags() {
        assert_eq!(PackageKind::Formula.label(), "CLI Tool");
        assert_eq!(PackageKind::Cask.label(), "GUI App");
        assert_eq!(PackageKind::Formula.detail_label(), "CLI Tool (Formula)");
        assert_eq!(PackageKind::Cask.detail_label(), "GUI App (Cask)");
        assert_eq!(PackageKind::Formula.brew_flag(), "--formula");
        assert_eq!(PackageKind::Cask.brew_flag(), "--cask");
    }

    #[test]
    fn linux_arch_filter_matches_expected_architectures() {
        let empty: Vec<String> = vec![];
        let x86 = vec!["x86_64_linux".to_string()];
        let arm = vec!["arm64_linux".to_string()];
        let all = vec!["all".to_string()];
        let other = vec!["arm64_sonoma".to_string()];

        assert!(!LinuxArchFilter::AllLinux.matches(&empty));
        assert!(LinuxArchFilter::AllLinux.matches(&x86));
        assert!(LinuxArchFilter::AllLinux.matches(&arm));
        assert!(LinuxArchFilter::AllLinux.matches(&all));

        assert!(LinuxArchFilter::X86_64.matches(&x86));
        assert!(LinuxArchFilter::X86_64.matches(&all));
        assert!(!LinuxArchFilter::X86_64.matches(&arm));
        assert!(!LinuxArchFilter::X86_64.matches(&other));

        assert!(LinuxArchFilter::Arm64.matches(&arm));
        assert!(LinuxArchFilter::Arm64.matches(&all));
        assert!(!LinuxArchFilter::Arm64.matches(&x86));
        assert!(!LinuxArchFilter::Arm64.matches(&other));

        if cfg!(target_arch = "aarch64") {
            assert!(LinuxArchFilter::Auto.matches(&arm));
            assert!(!LinuxArchFilter::Auto.matches(&x86));
        } else {
            assert!(LinuxArchFilter::Auto.matches(&x86));
            assert!(!LinuxArchFilter::Auto.matches(&arm));
        }
        assert!(LinuxArchFilter::Auto.matches(&all));
        assert!(!LinuxArchFilter::Auto.matches(&empty));

        assert_eq!(LinuxArchFilter::Auto.label(), "Auto (Host Arch)");
        assert_eq!(LinuxArchFilter::X86_64.label(), "x86_64_linux");
        assert_eq!(LinuxArchFilter::Arm64.label(), "arm64_linux");
        assert_eq!(LinuxArchFilter::AllLinux.label(), "All Linux");
    }

    #[test]
    fn package_custom_tap_and_install_target() {
        let mut core = mk_pkg("ripgrep", "ripgrep", "Fast search");
        assert!(!core.is_custom_tap());
        assert_eq!(core.install_target(), "ripgrep");

        core.tap = "homebrew/cask".to_string();
        core.full_name = "firefox".to_string();
        assert!(!core.is_custom_tap());
        assert_eq!(core.install_target(), "ripgrep");

        let mut custom = mk_pkg("icedbrew", "IcedBrew", "Homebrew GUI");
        custom.tap = "prudviteja99/tools".to_string();
        custom.full_name = "prudviteja99/tools/icedbrew".to_string();
        assert!(custom.is_custom_tap());
        assert_eq!(custom.install_target(), "prudviteja99/tools/icedbrew");
    }

    #[test]
    fn kind_filter_labels_and_matching() {
        assert_eq!(KindFilter::Casks.label(), "Graphical Apps");
        assert_eq!(KindFilter::Formulae.label(), "Terminal Tools");
        assert_eq!(KindFilter::All.label(), "All");

        assert!(KindFilter::All.matches(PackageKind::Formula));
        assert!(KindFilter::All.matches(PackageKind::Cask));
        assert!(KindFilter::Formulae.matches(PackageKind::Formula));
        assert!(!KindFilter::Formulae.matches(PackageKind::Cask));
        assert!(KindFilter::Casks.matches(PackageKind::Cask));
        assert!(!KindFilter::Casks.matches(PackageKind::Formula));
    }

    #[test]
    fn job_progress_tracks_stages_percentages_and_is_monotonic() {
        let mut job = JobOutput {
            id: 1,
            command: "brew install --formula ripgrep".to_string(),
            lines: Vec::new(),
            truncated_lines: 0,
            cached_log: String::new(),
            running: true,
            exit_code: None,
            started_at: "12:00:00".to_string(),
            progress: 0.0,
            stage: "Starting...".to_string(),
        };

        job.update_progress_from_line("==> Fetching ripgrep");
        assert!((job.progress - 0.18).abs() < 1e-6);
        assert_eq!(job.stage, "Fetching ripgrep");

        job.update_progress_from_line("==> Downloading https://example.com/rg.tar.gz");
        assert!((job.progress - 0.35).abs() < 1e-6);
        assert_eq!(job.stage, "Downloading https://example.com/rg.tar.gz");

        job.update_progress_from_line("###### 50.0%");
        assert!((job.progress - 0.475).abs() < 1e-6);

        job.update_progress_from_line("###### 150%");
        assert!((job.progress - 0.60).abs() < 1e-6);

        // Earlier stage line must not regress progress
        job.update_progress_from_line("==> Fetching dep");
        assert!((job.progress - 0.60).abs() < 1e-6);

        job.update_progress_from_line("==> Verifying checksum");
        assert!((job.progress - 0.60).abs() < 1e-6);
        assert_eq!(job.stage, "Verifying checksum");

        job.update_progress_from_line("==> Pouring ripgrep.tar.gz");
        assert!((job.progress - 0.72).abs() < 1e-6);
        assert_eq!(job.stage, "Pouring ripgrep.tar.gz");

        job.update_progress_from_line("==> Caveats");
        assert!((job.progress - 0.90).abs() < 1e-6);
        assert_eq!(job.stage, "Caveats");

        job.update_progress_from_line("🍺  ripgrep was successfully installed!");
        assert!((job.progress - 1.0).abs() < 1e-6);
        assert_eq!(job.stage, "Installed");

        let mut cask_job = JobOutput {
            id: 2,
            command: "brew install --cask app".to_string(),
            lines: Vec::new(),
            truncated_lines: 0,
            cached_log: String::new(),
            running: true,
            exit_code: None,
            started_at: "12:00:00".to_string(),
            progress: 0.0,
            stage: String::new(),
        };
        cask_job.update_progress_from_line("==> Moving App to Applications");
        assert!((cask_job.progress - 0.72).abs() < 1e-6);
        cask_job.update_progress_from_line("==> Checking quarantine");
        assert!((cask_job.progress - 0.72).abs() < 1e-6);
        cask_job.update_progress_from_line("app was successfully installed!");
        assert!((cask_job.progress - 1.0).abs() < 1e-6);
        assert_eq!(cask_job.stage, "Installed");
    }

    #[test]
    fn job_output_caps_lines_and_maintains_cached_log() {
        let mut job = JobOutput::new(1, "brew upgrade".into(), "$ brew upgrade".into(), "00:00:00".into());
        for i in 0..(MAX_JOB_LINES + 5) {
            job.push_line(format!("line {i}"));
        }
        assert_eq!(job.lines.len(), MAX_JOB_LINES);
        assert_eq!(job.truncated_lines, 6);
        assert_eq!(job.lines.first().map(String::as_str), Some("line 5"));
        assert_eq!(
            job.lines.last().map(String::as_str),
            Some(format!("line {}", MAX_JOB_LINES + 4).as_str())
        );
        assert_eq!(job.cached_log, job.lines.join("\n"));
    }

    #[test]
    fn search_score_covers_all_relevance_tiers_and_edge_cases() {
        let mut pkg = mk_pkg("vscode", "Visual Studio Code", "Code editor");
        pkg.full_name = "custom/tap/vscode".to_string();
        pkg.tap = "custom/tap".to_string();

        assert_eq!(search_score(&pkg, ""), Some(0));
        assert_eq!(search_score(&pkg, "   "), Some(0));
        assert_eq!(search_score(&pkg, "VSCODE"), Some(0));
        assert_eq!(search_score(&pkg, "visual studio code"), Some(0));
        assert_eq!(search_score(&pkg, "custom/tap/vscode"), Some(0));
        assert_eq!(search_score(&pkg, "visual"), Some(1));
        assert_eq!(search_score(&pkg, "studio"), Some(2));
        assert_eq!(search_score(&pkg, "visual code"), Some(3));
        assert_eq!(search_score(&pkg, "custom editor"), Some(4));
        assert_eq!(search_score(&pkg, "missing"), None);

        let mut no_desc = mk_pkg("fd", "fd", "");
        no_desc.description = None;
        assert_eq!(search_score(&no_desc, "fd"), Some(0));
        assert_eq!(search_score(&no_desc, "finder"), None);
    }
}
