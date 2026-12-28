use std::collections::HashMap;
use std::path::PathBuf;

use chrono::Local;
use iced::Task;

use crate::brew;
use crate::config::AppConfig;
use crate::icons;
use crate::types::{JobOutput, Package, PackageKind};

use super::{
    is_upgrade_all_job, match_package_job, match_target_job, BrewLinuxApp, Message,
    PackageJobAction,
};

impl BrewLinuxApp {
    pub(super) fn save_config(&self) {
        let mut cfg = AppConfig {
            dark_mode: self.dark_mode,
            arch_filter: String::new(),
            hide_deprecated: self.hide_deprecated,
            auto_refresh_catalog: self.auto_refresh_catalog,
            custom_brew_path: self.custom_brew_path.clone(),
        };
        cfg.set_arch_filter(self.arch_filter);
        cfg.save();
    }

    pub(super) fn spawn_icon_fetch(
        &mut self,
        name: String,
        kind: PackageKind,
        homepage: Option<String>,
    ) -> Option<Task<Message>> {
        if kind != PackageKind::Cask && homepage.is_none() {
            return None;
        }
        let key = (name.clone(), kind);
        if self.icon_cache.contains_key(&key) || self.icon_inflight.contains(&key) {
            return None;
        }
        self.icon_inflight.insert(key);
        Some(Task::perform(
            icons::fetch_and_cache_icon(name, kind, homepage),
            Message::IconFetched,
        ))
    }

    pub(super) fn prefetch_installed_icons(&mut self) -> Task<Message> {
        let candidates: Vec<(String, PackageKind, Option<String>)> = self
            .installed
            .iter()
            .take(48)
            .map(|p| (p.name.clone(), p.kind, p.homepage.clone()))
            .collect();
        let mut tasks = Vec::new();
        for (name, kind, hp) in candidates {
            if let Some(t) = self.spawn_icon_fetch(name, kind, hp) {
                tasks.push(t);
            }
        }
        Task::batch(tasks)
    }

    pub(super) fn prefetch_cask_icons(&mut self) -> Task<Message> {
        let mut candidates: Vec<(String, PackageKind, Option<String>)> = self
            .installed
            .iter()
            .take(48)
            .map(|p| (p.name.clone(), p.kind, p.homepage.clone()))
            .collect();

        if let Some(cat) = &self.catalog {
            candidates.extend(
                cat.packages
                    .iter()
                    .filter(|p| p.kind == PackageKind::Cask && !p.deprecated && !p.disabled)
                    .take(48)
                    .map(|p| (p.name.clone(), p.kind, p.homepage.clone())),
            );
        }

        let mut tasks = Vec::new();
        for (name, kind, hp) in candidates {
            if let Some(t) = self.spawn_icon_fetch(name, kind, hp) {
                tasks.push(t);
            }
        }
        Task::batch(tasks)
    }

    pub(super) fn prefetch_visible_discover_icons(&mut self) -> Task<Message> {
        let Some(cat) = &self.catalog else {
            return Task::none();
        };
        let q = self.search_query.trim();
        let mut scored: Vec<(u8, &Package)> = self
            .custom_tap_packages
            .iter()
            .chain(cat.packages.iter())
            .filter(|p| self.tap_filter.as_deref().is_none_or(|t| p.tap == t))
            .filter(|p| self.kind_filter.matches(p.kind))
            .filter(|p| self.arch_filter.matches(&p.linux_arches))
            .filter(|p| !self.hide_deprecated || (!p.deprecated && !p.disabled))
            .filter_map(|p| crate::types::search_score(p, q).map(|s| (s, p)))
            .collect();
        scored.sort_by(|(sa, a), (sb, b)| {
            sa.cmp(sb)
                .then_with(|| a.display_name.to_lowercase().cmp(&b.display_name.to_lowercase()))
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
                .then_with(|| a.tap.cmp(&b.tap))
        });
        let candidates: Vec<(String, PackageKind, Option<String>)> = scored
            .into_iter()
            .take(36)
            .map(|(_, pkg)| (pkg.name.clone(), pkg.kind, pkg.homepage.clone()))
            .collect();
        let mut tasks = Vec::new();
        for (name, kind, hp) in candidates {
            if let Some(t) = self.spawn_icon_fetch(name, kind, hp) {
                tasks.push(t);
                if tasks.len() >= 24 {
                    break;
                }
            }
        }
        Task::batch(tasks)
    }

    pub(super) fn prefetch_custom_tap_icons(&mut self) -> Task<Message> {
        let candidates: Vec<(String, PackageKind, Option<String>)> = self
            .custom_tap_packages
            .iter()
            .map(|p| (p.name.clone(), p.kind, p.homepage.clone()))
            .collect();
        let mut tasks = Vec::new();
        for (name, kind, hp) in candidates {
            if let Some(t) = self.spawn_icon_fetch(name, kind, hp) {
                tasks.push(t);
            }
        }
        Task::batch(tasks)
    }

    pub(super) fn fetch_icon_for_package(&mut self, name: String, kind: PackageKind) -> Task<Message> {
        let selected = self.resolve_selected();
        let token = selected
            .as_ref()
            .map(|p| p.name.clone())
            .unwrap_or_else(|| name.rsplit('/').next().unwrap_or(&name).to_string());
        let homepage = selected.and_then(|p| p.homepage).or_else(|| {
            self.catalog.as_ref().and_then(|cat| {
                cat.packages
                    .iter()
                    .find(|p| p.name == token && p.kind == kind)
                    .and_then(|p| p.homepage.clone())
            })
        });

        self.spawn_icon_fetch(token, kind, homepage)
            .unwrap_or_else(Task::none)
    }

    pub(super) fn is_job_expanded(&self, idx: usize, job: &JobOutput) -> bool {
        self.job_expanded_overrides
            .get(&job.id)
            .copied()
            .unwrap_or_else(|| idx == 0 || job.running || job.exit_code != Some(0))
    }

    pub(super) fn is_checking_updates(&self) -> bool {
        self.jobs
            .iter()
            .any(|j| j.running && j.command == "brew update")
    }

    pub(super) fn is_upgrading_all(&self) -> bool {
        self.jobs.iter().any(is_upgrade_all_job)
    }

    pub(super) fn upgrade_all_counts(&self) -> (usize, usize) {
        let mut busy = 0;
        let mut remaining = 0;
        for pkg in self.installed.iter().filter(|p| p.outdated && !p.pinned) {
            if self.package_busy_action(pkg).is_some() {
                busy += 1;
            } else {
                remaining += 1;
            }
        }
        (busy, remaining)
    }

    pub(super) fn package_matching_job(&self, pkg: &Package) -> Option<(&JobOutput, PackageJobAction)> {
        self.jobs
            .iter()
            .find_map(|job| match_package_job(job, pkg).map(|action| (job, action)))
    }

    pub(super) fn package_busy_action(&self, pkg: &Package) -> Option<PackageJobAction> {
        self.package_matching_job(pkg).map(|(_, action)| action)
    }

    pub(super) fn is_target_busy(&self, name: &str, kind: PackageKind) -> bool {
        let short = name.rsplit('/').next().unwrap_or(name);
        let full = self
            .installed
            .iter()
            .find(|p| p.kind == kind && (p.name == short || p.full_name == name))
            .map(|p| p.full_name.as_str())
            .unwrap_or(name);
        let outdated = self
            .installed
            .iter()
            .find(|p| p.kind == kind && (p.name == short || p.full_name == name))
            .map(|p| p.outdated && !p.pinned)
            .unwrap_or(false);
        self.jobs
            .iter()
            .any(|job| match_target_job(job, short, full, kind, outdated).is_some())
    }

    pub(super) fn refresh_installed_task(&mut self) -> Task<Message> {
        let Some(path) = self.env.path_used.as_ref().map(PathBuf::from) else {
            self.installed_loading = false;
            return Task::none();
        };
        self.installed_loading = true;
        let inst = Task::perform(brew::fetch_installed(path.clone()), Message::InstalledLoaded);
        let taps = Task::perform(brew::fetch_taps(path.clone()), Message::TapsLoaded);
        let custom = Task::perform(
            brew::fetch_custom_tap_packages(path),
            Message::CustomTapPackagesLoaded,
        );
        Task::batch([inst, taps, custom])
    }

    pub(super) fn spawn_brew_job(&mut self, args: Vec<String>) -> Task<Message> {
        self.spawn_brew_sequence(vec![args])
    }

    pub(super) fn spawn_brew_sequence(&mut self, commands: Vec<Vec<String>>) -> Task<Message> {
        if commands.is_empty() {
            return Task::none();
        }
        let Some(path) = self.env.path_used.as_ref().map(PathBuf::from) else {
            self.status_banner = Some("Homebrew not found on this system.".to_string());
            return Task::none();
        };
        let Some(tx) = self.stream_tx.clone() else {
            self.status_banner = Some("Job stream not ready yet.".to_string());
            return Task::none();
        };

        let job_id = self.next_job_id;
        self.next_job_id += 1;

        let cmd_str = commands
            .iter()
            .map(|args| format!("brew {}", args.join(" ")))
            .collect::<Vec<_>>()
            .join(" && ");
        let first_line = format!("$ brew {}", commands[0].join(" "));
        self.jobs.insert(
            0,
            JobOutput {
                id: job_id,
                command: cmd_str.clone(),
                lines: vec![first_line],
                running: true,
                exit_code: None,
                started_at: Local::now().format("%H:%M:%S").to_string(),
                progress: 0.08,
                stage: "Starting...".to_string(),
            },
        );
        self.status_banner = Some(format!("Running: {cmd_str}"));

        Task::future(async move {
            brew::run_brew_sequence(job_id, path, commands, tx).await;
        })
        .discard()
    }

    pub(super) fn installed_map(&self) -> HashMap<(String, PackageKind), &Package> {
        let mut map = HashMap::new();
        for pkg in &self.installed {
            map.insert((pkg.name.clone(), pkg.kind), pkg);
        }
        map
    }

    pub(super) fn resolve_selected(&self) -> Option<Package> {
        let (name, kind) = self.selected_package.as_ref()?;
        let cat_pkg = self
            .custom_tap_packages
            .iter()
            .find(|p| (&p.full_name == name || &p.name == name) && &p.kind == kind)
            .or_else(|| {
                self.catalog.as_ref().and_then(|cat| {
                    cat.packages
                        .iter()
                        .find(|p| (&p.full_name == name || &p.name == name) && &p.kind == kind)
                })
            });

        if let Some(inst) = self
            .installed
            .iter()
            .find(|p| (&p.full_name == name || &p.name == name) && &p.kind == kind)
        {
            let mut merged = inst.clone();
            if let Some(cat) = cat_pkg {
                if merged.license.is_none() {
                    merged.license = cat.license.clone();
                }
                if merged.source_url.is_none() {
                    merged.source_url = cat.source_url.clone();
                }
                if merged.upstream_url.is_none() {
                    merged.upstream_url = cat.upstream_url.clone();
                }
                if merged.homepage.is_none() {
                    merged.homepage = cat.homepage.clone();
                }
                if !cat.linux_arches.is_empty() {
                    merged.linux_arches = cat.linux_arches.clone();
                }
            }
            return Some(merged);
        }

        cat_pkg.cloned()
    }
}
