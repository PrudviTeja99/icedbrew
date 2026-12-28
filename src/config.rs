use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::types::LinuxArchFilter;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub dark_mode: bool,
    pub arch_filter: String,
    pub hide_deprecated: bool,
    pub auto_refresh_catalog: bool,
    pub custom_brew_path: String,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            dark_mode: true,
            arch_filter: "auto".to_string(),
            hide_deprecated: true,
            auto_refresh_catalog: true,
            custom_brew_path: String::new(),
        }
    }
}

impl AppConfig {
    pub fn load() -> Self {
        let Some(path) = config_path() else {
            return Self::default();
        };
        let Ok(raw) = std::fs::read_to_string(path) else {
            return Self::default();
        };
        serde_json::from_str(&raw).unwrap_or_default()
    }

    pub fn save(&self) {
        let Some(path) = config_path() else {
            return;
        };
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(path, json);
        }
    }

    pub fn parsed_arch_filter(&self) -> LinuxArchFilter {
        match self.arch_filter.as_str() {
            "x86_64" => LinuxArchFilter::X86_64,
            "arm64" => LinuxArchFilter::Arm64,
            "all" => LinuxArchFilter::AllLinux,
            _ => LinuxArchFilter::Auto,
        }
    }

    pub fn set_arch_filter(&mut self, filter: LinuxArchFilter) {
        self.arch_filter = match filter {
            LinuxArchFilter::Auto => "auto",
            LinuxArchFilter::X86_64 => "x86_64",
            LinuxArchFilter::Arm64 => "arm64",
            LinuxArchFilter::AllLinux => "all",
        }
        .to_string();
    }
}

fn config_path() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("icedbrew").join("config.json"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_values_are_expected() {
        let cfg = AppConfig::default();
        assert!(cfg.dark_mode);
        assert_eq!(cfg.arch_filter, "auto");
        assert!(cfg.hide_deprecated);
        assert!(cfg.auto_refresh_catalog);
        assert!(cfg.custom_brew_path.is_empty());
        assert_eq!(cfg.parsed_arch_filter(), LinuxArchFilter::Auto);
    }

    #[test]
    fn arch_filter_round_trips_and_unknown_falls_back_to_auto() {
        let mut cfg = AppConfig::default();
        for (expected_str, filter) in [
            ("auto", LinuxArchFilter::Auto),
            ("x86_64", LinuxArchFilter::X86_64),
            ("arm64", LinuxArchFilter::Arm64),
            ("all", LinuxArchFilter::AllLinux),
        ] {
            cfg.set_arch_filter(filter);
            assert_eq!(cfg.arch_filter, expected_str);
            assert_eq!(cfg.parsed_arch_filter(), filter);
        }

        cfg.arch_filter = "riscv64".to_string();
        assert_eq!(cfg.parsed_arch_filter(), LinuxArchFilter::Auto);
    }

    #[test]
    fn serde_round_trip_and_partial_json_defaults() {
        let cfg = AppConfig {
            dark_mode: false,
            arch_filter: "arm64".to_string(),
            hide_deprecated: false,
            auto_refresh_catalog: false,
            custom_brew_path: "/opt/brew/bin/brew".to_string(),
        };
        let json = serde_json::to_string(&cfg).expect("serialize config");
        let parsed: AppConfig = serde_json::from_str(&json).expect("deserialize config");
        assert!(!parsed.dark_mode);
        assert_eq!(parsed.arch_filter, "arm64");
        assert!(!parsed.hide_deprecated);
        assert!(!parsed.auto_refresh_catalog);
        assert_eq!(parsed.custom_brew_path, "/opt/brew/bin/brew");

        let partial: AppConfig =
            serde_json::from_str(r#"{"dark_mode": false}"#).expect("partial json should work");
        assert!(!partial.dark_mode);
        assert_eq!(partial.arch_filter, "auto");
        assert!(partial.hide_deprecated);
        assert!(partial.auto_refresh_catalog);
        assert!(partial.custom_brew_path.is_empty());
    }
}
