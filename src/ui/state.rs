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
        let candidates: Vec<(String, PackageKind, Option<String>)> = self
            .discover_cache
            .iter()
            .filter_map(|entry| match entry {
                super::DiscoverEntry::CustomTap(i) => self.custom_tap_packages.get(*i),
                super::DiscoverEntry::Catalog(i) => cat.packages.get(*i),
            })
            .take(36)
            .map(|pkg| (pkg.name.clone(), pkg.kind, pkg.homepage.clone()))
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

    pub(super) fn rebuild_discover_cache(&mut self) {
        let Some(cat) = &self.catalog else {
            self.discover_cache.clear();
            self.discover_counts = (0, 0, 0);
            return;
        };
        let active_tap = self.tap_filter.as_deref();
        let q = self.search_query.trim();

        let mut f_cnt = 0usize;
        let mut c_cnt = 0usize;
        let mut scored: Vec<(u8, String, String, &str, super::DiscoverEntry)> = Vec::new();

        let all_iter = self
            .custom_tap_packages
            .iter()
            .enumerate()
            .map(|(i, p)| (super::DiscoverEntry::CustomTap(i), p))
            .chain(
                cat.packages
                    .iter()
                    .enumerate()
                    .map(|(i, p)| (super::DiscoverEntry::Catalog(i), p)),
            );

        for (entry, pkg) in all_iter {
            if !active_tap.is_none_or(|t| pkg.tap == t) {
                continue;
            }
            if !self.arch_filter.matches(&pkg.linux_arches) {
                continue;
            }
            if self.hide_deprecated && (pkg.deprecated || pkg.disabled) {
                continue;
            }
            let Some(score) = crate::types::search_score(pkg, q) else {
                continue;
            };
            match pkg.kind {
                PackageKind::Formula => f_cnt += 1,
                PackageKind::Cask => c_cnt += 1,
            }
            if self.kind_filter.matches(pkg.kind) {
                scored.push((
                    score,
                    pkg.display_name.to_lowercase(),
                    pkg.name.to_lowercase(),
                    pkg.tap.as_str(),
                    entry,
                ));
            }
        }

        scored.sort_by(|a, b| {
            a.0.cmp(&b.0)
                .then_with(|| a.1.cmp(&b.1))
                .then_with(|| a.2.cmp(&b.2))
                .then_with(|| a.3.cmp(b.3))
        });

        self.discover_counts = (f_cnt + c_cnt, f_cnt, c_cnt);
        self.discover_cache = scored.into_iter().map(|(_, _, _, _, e)| e).collect();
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

    pub(super) fn is_batch_selected(&self, pkg: &Package) -> bool {
        self.batch_selected
            .contains(&(pkg.install_target(), pkg.kind))
    }

    pub(super) fn is_installed_target(&self, target: &str, kind: PackageKind) -> bool {
        self.installed
            .iter()
            .any(|p| p.kind == kind && (p.install_target() == target || p.full_name == target))
    }

    pub(super) fn batch_remove_targets(&self) -> Vec<(String, PackageKind)> {
        let mut out: Vec<(String, PackageKind)> = self
            .batch_selected
            .iter()
            .filter(|(target, kind)| self.is_installed_target(target, *kind))
            .cloned()
            .collect();
        out.sort();
        out
    }

    pub(super) fn batch_install_targets(&self) -> Vec<(String, PackageKind)> {
        let mut out: Vec<(String, PackageKind)> = self
            .batch_selected
            .iter()
            .filter(|(target, kind)| !self.is_installed_target(target, *kind))
            .cloned()
            .collect();
        out.sort();
        out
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

        let (cancel_tx, cancel_rx) = tokio::sync::watch::channel(false);
        self.job_cancels.insert(job_id, cancel_tx);

        let cmd_str = commands
            .iter()
            .map(|args| format!("brew {}", args.join(" ")))
            .collect::<Vec<_>>()
            .join(" && ");
        let first_line = format!("$ brew {}", commands[0].join(" "));
        self.jobs.insert(
            0,
            JobOutput::new(
                job_id,
                cmd_str.clone(),
                first_line,
                Local::now().format("%H:%M:%S").to_string(),
            ),
        );
        self.status_banner = Some(format!("Running: {cmd_str}"));

        Task::future(async move {
            brew::run_brew_sequence(job_id, path, commands, tx, cancel_rx).await;
        })
        .discard()
    }

    pub(super) fn installed_map(&self) -> HashMap<(String, String, PackageKind), &Package> {
        let mut map = HashMap::new();
        for pkg in &self.installed {
            map.insert((pkg.tap.clone(), pkg.name.clone(), pkg.kind), pkg);
        }
        map
    }

    pub(super) fn reverse_dependencies(&self, pkg: &Package) -> Vec<&Package> {
        let mut parents: Vec<&Package> = self
            .installed
            .iter()
            .filter(|cand| {
                !(cand.tap == pkg.tap && cand.name == pkg.name && cand.kind == pkg.kind)
                    && cand
                        .dependencies
                        .iter()
                        .any(|d| d == &pkg.name || d == &pkg.full_name)
            })
            .collect();
        parents.sort_by_key(|p| p.display_name.to_lowercase());
        parents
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
