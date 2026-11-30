use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::types::LinuxArchFilter;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub dark_mode: bool,
    pub arch_filter: String,
    pub hide_deprecated: bool,
    pub greedy_upgrade: bool,
    pub auto_refresh_catalog: bool,
    pub custom_brew_path: String,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            dark_mode: true,
            arch_filter: "auto".to_string(),
            hide_deprecated: true,
            greedy_upgrade: false,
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
