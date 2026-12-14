mod activity;
mod components;
mod dashboard;
mod discover;
mod library;
mod settings;
mod sidebar;
pub mod theme;

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use chrono::Local;
use iced::futures::SinkExt;
use iced::keyboard;
use iced::widget::{container, image, text_input, Row};
use iced::{Element, Length, Padding, Subscription, Task, Theme};
use tokio::sync::mpsc;

use crate::brew::{self, CustomTapResult, StreamEvent};
use crate::catalog::{self, LinuxCatalog};
use crate::config::AppConfig;
use crate::icons::{self, DecodedIcon};
use crate::types::{
    BrewEnvironment, JobOutput, KindFilter, LinuxArchFilter, Package, PackageKind, SidebarTab,
    ViewMode,
};
use crate::updater::{self, UpdateInfo};

const PAGE_SIZE: usize = 100;
pub(super) const LOGO_SVG: &[u8] = include_bytes!("../../packaging/icedbrew.svg");
pub(super) const SEARCH_INPUT_ID: &str = "icedbrew-search-input";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LibraryScope {
    All,
    Requested,
    Dependencies,
}

impl LibraryScope {
    fn label(self) -> &'static str {
        match self {
            LibraryScope::All => "All Installed",
            LibraryScope::Requested => "Requested",
            LibraryScope::Dependencies => "Dependencies",
        }
    }
}

#[derive(Debug, Clone)]
pub enum Message {
    CatalogLoaded(Result<LinuxCatalog, String>),
    CatalogRefreshed(Result<LinuxCatalog, String>),
    CatalogAutoRefreshed(Result<LinuxCatalog, String>),
    EnvProbed(BrewEnvironment),
    InstalledLoaded(Result<Vec<Package>, String>),
    SelectTab(SidebarTab),
    SearchChanged(String),
    KindFilterChanged(KindFilter),
    ArchFilterChanged(LinuxArchFilter),
    LibrarySearchChanged(String),
    LibraryKindFilterChanged(KindFilter),
    LibraryScopeChanged(LibraryScope),
    ViewModeChanged(ViewMode),
    ToggleHideDeprecated(bool),
    ToggleAutoRefreshCatalog(bool),
    ToggleDarkMode(bool),
    ShowMoreDiscover,
    SelectPackage(String, PackageKind),
    CloseDetail,
    InstallPackage(String, PackageKind),
    ReinstallPackage(String, PackageKind),
    RequestUninstall(String, PackageKind),
    CancelUninstall,
    ToggleUninstallZap(bool),
    UninstallPackage(String, PackageKind),
    UpgradePackage(String, PackageKind),
    PinPackage(String, PackageKind, bool),
    RunBrewUpdate,
    RunUpgradeAll,
    RunDoctor,
    RunCleanup,
    CheckCleanupPreview,
    CleanupPreviewLoaded(Result<String, String>),
    ExportBrewfile,
    TapsLoaded(Result<Vec<String>, String>),
    CustomTapPackagesLoaded(Result<CustomTapResult, String>),
    TapInputChanged(String),
    AddTap,
    TrustTap(String),
    RemoveTap(String),
    RefreshInstalled,
    RefreshCatalog,
    ClearCompletedJobs,
    CopyJobLog(u64),
    ClearCopiedJob(u64),
    ToggleJobExpanded(u64, bool),
    OpenActivityJob(u64),
    CustomBrewPathChanged(String),
    ApplyCustomBrewPath,
    CheckForUpdate,
    UpdateCheckResult(Result<Option<UpdateInfo>, String>),
    ApplyAppUpdate,
    AppUpdateApplied(Result<(), String>),
    RestartApp,
    OpenUrl(String),
    IconFetched(Result<DecodedIcon, String>),
    IconsPreloaded(Vec<DecodedIcon>),
    FocusSearch,
    EscapePressed,
    StreamTick(StreamEvent),
    StreamReady(mpsc::UnboundedSender<StreamEvent>),
}

pub struct BrewLinuxApp {
    tab: SidebarTab,
    dark_mode: bool,
    env: BrewEnvironment,
    custom_brew_path: String,
    catalog: Option<LinuxCatalog>,
    catalog_loading: bool,
    catalog_error: Option<String>,
    installed: Vec<Package>,
    installed_loading: bool,
    installed_error: Option<String>,
    search_query: String,
    kind_filter: KindFilter,
    arch_filter: LinuxArchFilter,
    library_search_query: String,
    library_kind_filter: KindFilter,
    library_scope: LibraryScope,
    view_mode: ViewMode,
    hide_deprecated: bool,
    auto_refresh_catalog: bool,
    discover_limit: usize,
    selected_package: Option<(String, PackageKind)>,
    confirm_uninstall: Option<(String, PackageKind)>,
    uninstall_zap: bool,
    jobs: Vec<JobOutput>,
    next_job_id: u64,
    copied_job_id: Option<u64>,
    job_expanded_overrides: HashMap<u64, bool>,
    stream_tx: Option<mpsc::UnboundedSender<StreamEvent>>,
    status_banner: Option<String>,
    available_update: Option<UpdateInfo>,
    checking_update: bool,
    updating_app: bool,
    update_ready_to_restart: bool,
    update_status: Option<String>,
    appimage_path: Option<PathBuf>,
    taps: Vec<String>,
    custom_tap_packages: Vec<Package>,
    untrusted_taps: HashSet<String>,
    tap_input: String,
    cleanup_preview: Option<String>,
    icon_cache: HashMap<(String, PackageKind), image::Handle>,
    icon_inflight: HashSet<(String, PackageKind)>,
}

impl BrewLinuxApp {
    pub fn boot() -> (Self, Task<Message>) {
        let cfg = AppConfig::load();
        let custom_path = cfg.custom_brew_path.clone();
        let app = Self {
            tab: SidebarTab::Dashboard,
            dark_mode: cfg.dark_mode,
            env: BrewEnvironment::default(),
            custom_brew_path: cfg.custom_brew_path.clone(),
            catalog: None,
            catalog_loading: true,
            catalog_error: None,
            installed: Vec::new(),
            installed_loading: true,
            installed_error: None,
            search_query: String::new(),
            kind_filter: KindFilter::Casks,
            arch_filter: cfg.parsed_arch_filter(),
            library_search_query: String::new(),
            library_kind_filter: KindFilter::All,
            library_scope: LibraryScope::All,
            view_mode: ViewMode::List,
            hide_deprecated: cfg.hide_deprecated,
            auto_refresh_catalog: cfg.auto_refresh_catalog,
            discover_limit: PAGE_SIZE,
            selected_package: None,
            confirm_uninstall: None,
            uninstall_zap: false,
            jobs: Vec::new(),
            next_job_id: 1,
            copied_job_id: None,
            job_expanded_overrides: HashMap::new(),
            stream_tx: None,
            status_banner: None,
            available_update: None,
            checking_update: true,
            updating_app: false,
            update_ready_to_restart: false,
            update_status: None,
            appimage_path: updater::appimage_writable_path(),
            taps: Vec::new(),
            custom_tap_packages: Vec::new(),
            untrusted_taps: HashSet::new(),
            tap_input: String::new(),
            cleanup_preview: None,
            icon_cache: HashMap::new(),
            icon_inflight: HashSet::new(),
        };

        let load_cat = Task::perform(
            async {
                tokio::task::spawn_blocking(LinuxCatalog::load)
                    .await
                    .unwrap_or_else(|e| Err(e.to_string()))
            },
            Message::CatalogLoaded,
        );
        let probe_arg = if custom_path.trim().is_empty() {
            None
        } else {
            Some(custom_path)
        };
        let probe = Task::perform(brew::probe_environment(probe_arg), Message::EnvProbed);
        let check_upd = Task::perform(updater::check_for_update(), Message::UpdateCheckResult);
        let preload_icons = Task::perform(
            async {
                tokio::task::spawn_blocking(icons::load_all_cached_icons)
                    .await
                    .unwrap_or_default()
            },
            Message::IconsPreloaded,
        );

        (app, Task::batch([load_cat, probe, check_upd, preload_icons]))
    }

    pub fn title(&self) -> String {
        format!(
            "IcedBrew {} — Linux Homebrew Manager",
            updater::CURRENT_VERSION
        )
    }

    pub fn theme(&self) -> Theme {
        if self.dark_mode {
            Theme::Dark
        } else {
            Theme::Light
        }
    }

    pub fn subscription(&self) -> Subscription<Message> {
        let keys = keyboard::on_key_press(|key, modifiers| match key {
            keyboard::Key::Named(keyboard::key::Named::Escape) => Some(Message::EscapePressed),
            keyboard::Key::Character(ref c)
                if modifiers.command() && c.eq_ignore_ascii_case("f") =>
            {
                Some(Message::FocusSearch)
            }
            _ => None,
        });
        Subscription::batch([Subscription::run(stream_worker), keys])
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::StreamReady(tx) => {
                self.stream_tx = Some(tx);
                Task::none()
            }
            Message::StreamTick(ev) => match ev {
                StreamEvent::Line(job_id, line) => {
                    if let Some(job) = self.jobs.iter_mut().find(|j| j.id == job_id) {
                        job.update_progress_from_line(&line);
                        job.lines.push(line);
                    }
                    Task::none()
                }
                StreamEvent::Finished(job_id, code) => {
                    if let Some(job) = self.jobs.iter_mut().find(|j| j.id == job_id) {
                        job.running = false;
                        job.exit_code = Some(code);
                        job.progress = 1.0;
                        job.stage = if code == 0 {
                            "Completed".to_string()
                        } else {
                            format!("Failed (exit {code})")
                        };
                    }
                    self.status_banner = Some(if code == 0 {
                        format!("Job #{job_id} completed")
                    } else {
                        format!("Job #{job_id} failed (exit {code})")
                    });
                    self.refresh_installed_task()
                }
            },
            Message::CatalogLoaded(res) => {
                self.catalog_loading = false;
                match res {
                    Ok(cat) => {
                        self.catalog_error = None;
                        let stale = cat.is_stale();
                        self.catalog = Some(cat);
                        let icon_task = self.prefetch_cask_icons();
                        if self.auto_refresh_catalog && stale {
                            let refresh_task = Task::perform(
                                catalog::refresh_catalog_from_network(),
                                Message::CatalogAutoRefreshed,
                            );
                            return Task::batch([icon_task, refresh_task]);
                        }
                        return icon_task;
                    }
                    Err(e) => {
                        self.catalog_error = Some(e);
                    }
                }
                Task::none()
            }
            Message::CatalogRefreshed(res) => {
                self.catalog_loading = false;
                match res {
                    Ok(cat) => {
                        self.catalog_error = None;
                        self.status_banner = Some(format!(
                            "Catalog refreshed ({} formulae, {} casks)",
                            cat.linux_formula_count, cat.linux_cask_count
                        ));
                        self.catalog = Some(cat);
                        return self.prefetch_cask_icons();
                    }
                    Err(e) => {
                        self.status_banner = Some(format!("Catalog refresh failed: {e}"));
                        self.catalog_error = Some(e);
                    }
                }
                Task::none()
            }
            Message::CatalogAutoRefreshed(res) => {
                if let Ok(cat) = res {
                    self.catalog = Some(cat);
                    self.status_banner = Some("Catalog auto-refreshed".to_string());
                    return self.prefetch_cask_icons();
                }
                Task::none()
            }
            Message::EnvProbed(env) => {
                self.env = env;
                self.refresh_installed_task()
            }
            Message::InstalledLoaded(res) => {
                self.installed_loading = false;
                match res {
                    Ok(pkgs) => {
                        self.installed_error = None;
                        self.installed = pkgs;
                        return self.prefetch_installed_icons();
                    }
                    Err(e) => {
                        self.installed_error = Some(e);
                    }
                }
                Task::none()
            }
            Message::SelectTab(tab) => {
                self.tab = tab;
                if tab == SidebarTab::Discover {
                    return self.prefetch_visible_discover_icons();
                } else if tab == SidebarTab::Library {
                    return self.prefetch_installed_icons();
                }
                Task::none()
            }
            Message::SearchChanged(q) => {
                self.search_query = q;
                self.discover_limit = PAGE_SIZE;
                self.prefetch_visible_discover_icons()
            }
            Message::KindFilterChanged(kf) => {
                self.kind_filter = kf;
                self.discover_limit = PAGE_SIZE;
                self.prefetch_visible_discover_icons()
            }
            Message::ArchFilterChanged(af) => {
                self.arch_filter = af;
                self.discover_limit = PAGE_SIZE;
                self.save_config();
                self.prefetch_visible_discover_icons()
            }
            Message::LibrarySearchChanged(q) => {
                self.library_search_query = q;
                Task::none()
            }
            Message::LibraryKindFilterChanged(kf) => {
                self.library_kind_filter = kf;
                Task::none()
            }
            Message::LibraryScopeChanged(scope) => {
                self.library_scope = scope;
                Task::none()
            }
            Message::ViewModeChanged(vm) => {
                self.view_mode = vm;
                Task::none()
            }
            Message::ToggleHideDeprecated(v) => {
                self.hide_deprecated = v;
                self.save_config();
                Task::none()
            }
            Message::ToggleAutoRefreshCatalog(v) => {
                self.auto_refresh_catalog = v;
                self.save_config();
                Task::none()
            }
            Message::ToggleDarkMode(v) => {
                self.dark_mode = v;
                self.save_config();
                Task::none()
            }
            Message::ShowMoreDiscover => {
                self.discover_limit += PAGE_SIZE;
                self.prefetch_visible_discover_icons()
            }
            Message::SelectPackage(name, kind) => {
                self.selected_package = Some((name.clone(), kind));
                self.confirm_uninstall = None;
                self.uninstall_zap = false;
                self.fetch_icon_for_package(name, kind)
            }
            Message::CloseDetail => {
                self.selected_package = None;
                self.confirm_uninstall = None;
                self.uninstall_zap = false;
                Task::none()
            }
            Message::InstallPackage(name, kind) => {
                if self.is_target_busy(&name, kind) {
                    return Task::none();
                }
                self.spawn_brew_job(vec![
                    "install".to_string(),
                    kind.brew_flag().to_string(),
                    name,
                ])
            }
            Message::ReinstallPackage(name, kind) => {
                if self.is_target_busy(&name, kind) {
                    return Task::none();
                }
                self.spawn_brew_job(vec![
                    "reinstall".to_string(),
                    kind.brew_flag().to_string(),
                    name,
                ])
            }
            Message::RequestUninstall(name, kind) => {
                if self.is_target_busy(&name, kind) {
                    return Task::none();
                }
                self.confirm_uninstall = Some((name, kind));
                self.uninstall_zap = false;
                Task::none()
            }
            Message::CancelUninstall => {
                self.confirm_uninstall = None;
                self.uninstall_zap = false;
                Task::none()
            }
            Message::ToggleUninstallZap(v) => {
                self.uninstall_zap = v;
                Task::none()
            }
            Message::UninstallPackage(name, kind) => {
                let zap = self.uninstall_zap;
                self.confirm_uninstall = None;
                self.uninstall_zap = false;
                if self.is_target_busy(&name, kind) {
                    return Task::none();
                }
                let mut args = vec![
                    "uninstall".to_string(),
                    kind.brew_flag().to_string(),
                ];
                if zap && kind == PackageKind::Cask {
                    args.push("--zap".to_string());
                }
                args.push(name);
                self.spawn_brew_job(args)
            }
            Message::UpgradePackage(name, kind) => {
                if self.is_target_busy(&name, kind) {
                    return Task::none();
                }
                self.spawn_brew_job(vec![
                    "upgrade".to_string(),
                    kind.brew_flag().to_string(),
                    name,
                ])
            }
            Message::PinPackage(name, kind, pin) => {
                if self.is_target_busy(&name, kind) {
                    return Task::none();
                }
                let verb = if pin { "pin" } else { "unpin" };
                self.spawn_brew_job(vec![
                    verb.to_string(),
                    kind.brew_flag().to_string(),
                    name,
                ])
            }
            Message::RunBrewUpdate => {
                if self.is_checking_updates() {
                    return Task::none();
                }
                self.spawn_brew_job(vec!["update".to_string()])
            }
            Message::RunUpgradeAll => {
                if self.is_upgrading_all() {
                    return Task::none();
                }
                let outdated: Vec<&Package> = self
                    .installed
                    .iter()
                    .filter(|p| p.outdated && !p.pinned)
                    .collect();
                let any_busy = outdated.iter().any(|p| self.package_busy_action(p).is_some());
                let update_step = vec!["update".to_string()];
                if !any_busy {
                    let args = vec![
                        "upgrade".to_string(),
                        "--greedy-auto-updates".to_string(),
                    ];
                    return self.spawn_brew_sequence(vec![update_step, args]);
                }
                let remaining: Vec<&Package> = outdated
                    .into_iter()
                    .filter(|p| self.package_busy_action(p).is_none())
                    .collect();
                if remaining.is_empty() {
                    return Task::none();
                }
                let all_formulae = remaining.iter().all(|p| p.kind == PackageKind::Formula);
                let all_casks = remaining.iter().all(|p| p.kind == PackageKind::Cask);
                let mut args = vec!["upgrade".to_string()];
                if all_formulae {
                    args.push("--formula".to_string());
                } else if all_casks {
                    args.push("--cask".to_string());
                    args.push("--greedy-auto-updates".to_string());
                } else {
                    args.push("--greedy-auto-updates".to_string());
                }
                for pkg in remaining {
                    args.push(pkg.full_name.clone());
                }
                self.spawn_brew_sequence(vec![update_step, args])
            }
            Message::RunDoctor => self.spawn_brew_job(vec!["doctor".to_string()]),
            Message::RunCleanup => {
                self.cleanup_preview = None;
                self.spawn_brew_job(vec!["cleanup".to_string()])
            }
            Message::CheckCleanupPreview => {
                let Some(path) = self.env.path_used.as_ref().map(PathBuf::from) else {
                    return Task::none();
                };
                self.cleanup_preview = Some("Checking reclaimable space...".to_string());
                Task::perform(brew::cleanup_dry_run(path), Message::CleanupPreviewLoaded)
            }
            Message::CleanupPreviewLoaded(res) => {
                self.cleanup_preview = Some(match res {
                    Ok(s) => s,
                    Err(e) => e,
                });
                Task::none()
            }
            Message::ExportBrewfile => {
                let target = dirs::home_dir()
                    .map(|h| h.join("Brewfile"))
                    .unwrap_or_else(|| PathBuf::from("Brewfile"));
                self.spawn_brew_job(vec![
                    "bundle".to_string(),
                    "dump".to_string(),
                    "--force".to_string(),
                    format!("--file={}", target.display()),
                ])
            }
            Message::TapsLoaded(res) => {
                if let Ok(taps) = res {
                    self.taps = taps;
                }
                Task::none()
            }
            Message::CustomTapPackagesLoaded(res) => {
                match res {
                    Ok(data) => {
                        self.custom_tap_packages = data.packages;
                        self.untrusted_taps = data.untrusted_taps;
                        return self.prefetch_custom_tap_icons();
                    }
                    Err(e) => {
                        self.status_banner = Some(format!("Tap load error: {e}"));
                    }
                }
                Task::none()
            }
            Message::TapInputChanged(val) => {
                self.tap_input = val;
                Task::none()
            }
            Message::AddTap => {
                let tap = self.tap_input.trim().to_string();
                if tap.is_empty() {
                    return Task::none();
                }
                self.tap_input.clear();
                self.spawn_brew_job(vec!["tap".to_string(), tap])
            }
            Message::TrustTap(tap) => self.spawn_brew_job(vec!["trust".to_string(), tap]),
            Message::RemoveTap(tap) => self.spawn_brew_job(vec!["untap".to_string(), tap]),
            Message::RefreshInstalled => self.refresh_installed_task(),
            Message::RefreshCatalog => {
                self.catalog_loading = true;
                self.status_banner =
                    Some("Refreshing catalog from formulae.brew.sh...".to_string());
                Task::perform(
                    catalog::refresh_catalog_from_network(),
                    Message::CatalogRefreshed,
                )
            }
            Message::ClearCompletedJobs => {
                self.jobs.retain(|j| j.running);
                self.job_expanded_overrides
                    .retain(|id, _| self.jobs.iter().any(|j| j.id == *id));
                if let Some(id) = self.copied_job_id {
                    if !self.jobs.iter().any(|j| j.id == id) {
                        self.copied_job_id = None;
                    }
                }
                Task::none()
            }
            Message::CopyJobLog(job_id) => {
                let Some(job) = self.jobs.iter().find(|j| j.id == job_id) else {
                    return Task::none();
                };
                let log_text = job.lines.join("\n");
                self.copied_job_id = Some(job_id);
                self.status_banner = Some(format!("Copied job #{job_id} output to clipboard"));
                Task::batch([
                    iced::clipboard::write(log_text),
                    Task::perform(
                        async {
                            tokio::time::sleep(std::time::Duration::from_secs(2)).await;
                        },
                        move |_| Message::ClearCopiedJob(job_id),
                    ),
                ])
            }
            Message::ClearCopiedJob(job_id) => {
                if self.copied_job_id == Some(job_id) {
                    self.copied_job_id = None;
                }
                Task::none()
            }
            Message::ToggleJobExpanded(job_id, expanded) => {
                self.job_expanded_overrides.insert(job_id, expanded);
                Task::none()
            }
            Message::OpenActivityJob(job_id) => {
                self.job_expanded_overrides.insert(job_id, true);
                self.tab = SidebarTab::Activity;
                Task::none()
            }
            Message::CustomBrewPathChanged(p) => {
                self.custom_brew_path = p;
                Task::none()
            }
            Message::ApplyCustomBrewPath => {
                self.save_config();
                let custom = if self.custom_brew_path.trim().is_empty() {
                    None
                } else {
                    Some(self.custom_brew_path.clone())
                };
                Task::perform(brew::probe_environment(custom), Message::EnvProbed)
            }
            Message::CheckForUpdate => {
                self.checking_update = true;
                self.update_status = Some("Checking GitHub Releases...".to_string());
                Task::perform(updater::check_for_update(), Message::UpdateCheckResult)
            }
            Message::UpdateCheckResult(res) => {
                self.checking_update = false;
                match res {
                    Ok(Some(info)) => {
                        self.update_status = Some(format!("Update available: {}", info.version));
                        self.available_update = Some(info);
                    }
                    Ok(None) => {
                        self.available_update = None;
                        self.update_status =
                            Some(format!("Up to date ({})", updater::CURRENT_VERSION));
                    }
                    Err(e) => {
                        self.update_status = Some(e);
                    }
                }
                Task::none()
            }
            Message::ApplyAppUpdate => {
                if let (Some(info), Some(target)) =
                    (self.available_update.clone(), self.appimage_path.clone())
                {
                    if let Some(asset_url) = info.asset_url {
                        self.updating_app = true;
                        self.update_status = Some(format!("Downloading {}...", info.version));
                        return Task::perform(
                            updater::download_and_replace_appimage(asset_url, target),
                            Message::AppUpdateApplied,
                        );
                    }
                }
                Task::none()
            }
            Message::AppUpdateApplied(res) => {
                self.updating_app = false;
                match res {
                    Ok(()) => {
                        self.update_ready_to_restart = true;
                        self.update_status =
                            Some("Update downloaded! Restart to apply.".to_string());
                    }
                    Err(e) => {
                        self.update_status = Some(format!("Update failed: {e}"));
                    }
                }
                Task::none()
            }
            Message::RestartApp => {
                if let Some(target) = &self.appimage_path {
                    if let Err(e) = updater::restart_appimage(target) {
                        self.update_status = Some(e);
                    }
                }
                Task::none()
            }
            Message::OpenUrl(url) => {
                updater::open_url(&url);
                Task::none()
            }
            Message::IconFetched(res) => {
                if let Ok(icon) = res {
                    self.icon_inflight.remove(&(icon.name.clone(), icon.kind));
                    self.icon_cache.insert(
                        (icon.name, icon.kind),
                        image::Handle::from_rgba(icon.width, icon.height, icon.rgba),
                    );
                }
                Task::none()
            }
            Message::IconsPreloaded(icons) => {
                for icon in icons {
                    self.icon_cache
                        .entry((icon.name, icon.kind))
                        .or_insert_with(|| {
                            image::Handle::from_rgba(icon.width, icon.height, icon.rgba)
                        });
                }
                Task::none()
            }
            Message::FocusSearch => {
                if self.tab != SidebarTab::Discover && self.tab != SidebarTab::Library {
                    self.tab = SidebarTab::Discover;
                }
                text_input::focus(text_input::Id::new(SEARCH_INPUT_ID))
            }
            Message::EscapePressed => {
                if self.selected_package.is_some() {
                    self.selected_package = None;
                    self.confirm_uninstall = None;
                } else if self.tab == SidebarTab::Library && !self.library_search_query.is_empty()
                {
                    self.library_search_query.clear();
                } else if !self.search_query.is_empty() {
                    self.search_query.clear();
                    self.discover_limit = PAGE_SIZE;
                }
                Task::none()
            }
        }
    }

    fn save_config(&self) {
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

    fn spawn_icon_fetch(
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

    fn prefetch_installed_icons(&mut self) -> Task<Message> {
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

    fn prefetch_cask_icons(&mut self) -> Task<Message> {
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

    fn prefetch_visible_discover_icons(&mut self) -> Task<Message> {
        let Some(cat) = &self.catalog else {
            return Task::none();
        };
        let q = self.search_query.trim();
        let mut scored: Vec<(u8, &Package)> = self
            .custom_tap_packages
            .iter()
            .chain(cat.packages.iter())
            .filter(|p| self.kind_filter.matches(p.kind))
            .filter(|p| self.arch_filter.matches(&p.linux_arches))
            .filter(|p| !self.hide_deprecated || (!p.deprecated && !p.disabled))
            .filter_map(|p| crate::types::search_score(p, q).map(|s| (s, p)))
            .collect();
        if !q.is_empty() {
            scored.sort_by(|(sa, a), (sb, b)| {
                sa.cmp(sb)
                    .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
            });
        }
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

    fn prefetch_custom_tap_icons(&mut self) -> Task<Message> {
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

    fn fetch_icon_for_package(&mut self, name: String, kind: PackageKind) -> Task<Message> {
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

    fn is_target_busy(&self, name: &str, kind: PackageKind) -> bool {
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

    fn refresh_installed_task(&mut self) -> Task<Message> {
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

    fn spawn_brew_job(&mut self, args: Vec<String>) -> Task<Message> {
        self.spawn_brew_sequence(vec![args])
    }

    fn spawn_brew_sequence(&mut self, commands: Vec<Vec<String>>) -> Task<Message> {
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

    fn installed_map(&self) -> HashMap<(String, PackageKind), &Package> {
        let mut map = HashMap::new();
        for pkg in &self.installed {
            map.insert((pkg.name.clone(), pkg.kind), pkg);
        }
        map
    }

    fn resolve_selected(&self) -> Option<Package> {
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
            .find(|p| &p.name == name && &p.kind == kind)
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

    pub fn view(&self) -> Element<'_, Message> {
        let dark = self.dark_mode;
        let sidebar = self.view_sidebar();
        let main_content = match self.tab {
            SidebarTab::Dashboard => self.view_dashboard(),
            SidebarTab::Discover => self.view_discover(),
            SidebarTab::Library => self.view_library(),
            SidebarTab::Updates => self.view_updates(),
            SidebarTab::Activity => self.view_activity(),
            SidebarTab::Settings => self.view_settings(),
        };

        let mut body_row = Row::new().push(sidebar).push(
            container(main_content)
                .width(Length::Fill)
                .height(Length::Fill)
                .padding(Padding {
                    top: 24.0,
                    right: 28.0,
                    bottom: 24.0,
                    left: 24.0,
                })
                .style(theme::canvas_style(dark)),
        );

        if let Some(pkg) = self.resolve_selected() {
            body_row = body_row.push(self.view_detail_pane(pkg));
        }

        body_row.height(Length::Fill).into()
    }

}

impl std::fmt::Display for KindFilter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.label())
    }
}

impl std::fmt::Display for LinuxArchFilter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.label())
    }
}

fn stream_worker() -> impl iced::futures::Stream<Item = Message> {
    iced::stream::channel(128, |mut output| async move {
        let (tx, mut rx) = mpsc::unbounded_channel::<StreamEvent>();
        let _ = output.send(Message::StreamReady(tx)).await;
        while let Some(ev) = rx.recv().await {
            let _ = output.send(Message::StreamTick(ev)).await;
        }
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PackageJobAction {
    Installing,
    Reinstalling,
    Upgrading,
    Uninstalling,
    Pinning,
}

impl PackageJobAction {
    pub fn label(self) -> &'static str {
        match self {
            PackageJobAction::Installing => "Installing...",
            PackageJobAction::Reinstalling => "Reinstalling...",
            PackageJobAction::Upgrading => "Upgrading...",
            PackageJobAction::Uninstalling => "Uninstalling...",
            PackageJobAction::Pinning => "Updating...",
        }
    }
}

fn is_upgrade_all_job(job: &JobOutput) -> bool {
    job.running
        && job.command.split(" && ").any(|sub| {
            matches!(
                sub,
                "brew upgrade" | "brew upgrade --greedy" | "brew upgrade --greedy-auto-updates"
            )
        })
}

fn target_matches(token: &str, name: &str, full_name: &str) -> bool {
    token == name || token == full_name || token.rsplit('/').next().unwrap_or(token) == name
}

fn match_package_job(job: &JobOutput, pkg: &Package) -> Option<PackageJobAction> {
    match_target_job(
        job,
        &pkg.name,
        &pkg.full_name,
        pkg.kind,
        pkg.outdated && !pkg.pinned,
    )
}

fn match_target_job(
    job: &JobOutput,
    name: &str,
    full_name: &str,
    kind: PackageKind,
    outdated_unpinned: bool,
) -> Option<PackageJobAction> {
    if !job.running {
        return None;
    }
    job.command
        .split(" && ")
        .find_map(|sub| match_single_command(sub, name, full_name, kind, outdated_unpinned))
}

fn match_single_command(
    command: &str,
    name: &str,
    full_name: &str,
    kind: PackageKind,
    outdated_unpinned: bool,
) -> Option<PackageJobAction> {
    let parts: Vec<&str> = command.split_whitespace().collect();
    if parts.first().copied() != Some("brew") {
        return None;
    }
    let cmd = *parts.get(1)?;
    let flag = kind.brew_flag();
    match cmd {
        "install" => match parts.as_slice() {
            ["brew", "install", f, target]
                if *f == flag && target_matches(target, name, full_name) =>
            {
                Some(PackageJobAction::Installing)
            }
            _ => None,
        },
        "reinstall" => match parts.as_slice() {
            ["brew", "reinstall", f, target]
                if *f == flag && target_matches(target, name, full_name) =>
            {
                Some(PackageJobAction::Reinstalling)
            }
            _ => None,
        },
        "uninstall" => match parts.as_slice() {
            ["brew", "uninstall", f, target]
                if *f == flag && target_matches(target, name, full_name) =>
            {
                Some(PackageJobAction::Uninstalling)
            }
            ["brew", "uninstall", f, "--zap", target]
                if *f == flag && target_matches(target, name, full_name) =>
            {
                Some(PackageJobAction::Uninstalling)
            }
            _ => None,
        },
        "pin" | "unpin" => match parts.as_slice() {
            ["brew", "pin" | "unpin", f, target]
                if *f == flag && target_matches(target, name, full_name) =>
            {
                Some(PackageJobAction::Pinning)
            }
            _ => None,
        },
        "upgrade" => {
            let rest = &parts[2..];
            let has_formula_flag = rest.iter().any(|a| *a == "--formula" || *a == "--formulae");
            let has_cask_flag = rest.iter().any(|a| *a == "--cask" || *a == "--casks");
            let targets: Vec<&str> = rest
                .iter()
                .copied()
                .filter(|a| !a.starts_with('-'))
                .collect();
            if targets.is_empty() {
                if !outdated_unpinned {
                    return None;
                }
                if (has_formula_flag && kind != PackageKind::Formula)
                    || (has_cask_flag && kind != PackageKind::Cask)
                {
                    return None;
                }
                return Some(PackageJobAction::Upgrading);
            }
            if (has_formula_flag && kind != PackageKind::Formula)
                || (has_cask_flag && kind != PackageKind::Cask)
            {
                return None;
            }
            if targets
                .iter()
                .any(|t| target_matches(t, name, full_name))
            {
                Some(PackageJobAction::Upgrading)
            } else {
                None
            }
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake_job(command: &str, running: bool) -> JobOutput {
        JobOutput {
            id: 1,
            command: command.to_string(),
            lines: Vec::new(),
            running,
            exit_code: None,
            started_at: "00:00:00".to_string(),
            progress: 0.0,
            stage: String::new(),
        }
    }

    #[test]
    fn upgrade_all_matches_running_upgrade_all_commands() {
        assert!(is_upgrade_all_job(&fake_job("brew upgrade", true)));
        assert!(is_upgrade_all_job(&fake_job("brew upgrade --greedy", true)));
        assert!(is_upgrade_all_job(&fake_job(
            "brew update && brew upgrade --greedy-auto-updates",
            true
        )));
        assert!(is_upgrade_all_job(&fake_job(
            "brew update && brew upgrade --greedy",
            true
        )));
        assert!(!is_upgrade_all_job(&fake_job("brew upgrade", false)));
        assert!(!is_upgrade_all_job(&fake_job(
            "brew upgrade --cask firefox",
            true
        )));
    }

    #[test]
    fn target_job_matches_install_reinstall_uninstall_and_upgrade() {
        let upg = fake_job("brew upgrade --formula node", true);
        assert_eq!(
            match_target_job(&upg, "node", "node", PackageKind::Formula, true),
            Some(PackageJobAction::Upgrading)
        );
        assert_eq!(
            match_target_job(&upg, "node@22", "node@22", PackageKind::Formula, true),
            None
        );
        assert_eq!(
            match_target_job(&upg, "node", "node", PackageKind::Cask, true),
            None
        );

        let inst = fake_job("brew install --cask prudviteja99/tools/telegram-desktop", true);
        assert_eq!(
            match_target_job(
                &inst,
                "telegram-desktop",
                "prudviteja99/tools/telegram-desktop",
                PackageKind::Cask,
                false
            ),
            Some(PackageJobAction::Installing)
        );

        let reinst = fake_job("brew reinstall --formula git", true);
        assert_eq!(
            match_target_job(&reinst, "git", "git", PackageKind::Formula, false),
            Some(PackageJobAction::Reinstalling)
        );

        let uninst = fake_job("brew uninstall --cask --zap podman-desktop", true);
        assert_eq!(
            match_target_job(
                &uninst,
                "podman-desktop",
                "prudviteja99/tools/podman-desktop",
                PackageKind::Cask,
                false
            ),
            Some(PackageJobAction::Uninstalling)
        );

        let multi = fake_job("brew upgrade --greedy git vlc", true);
        assert_eq!(
            match_target_job(&multi, "vlc", "vlc", PackageKind::Cask, true),
            Some(PackageJobAction::Upgrading)
        );
        assert_eq!(
            match_target_job(&multi, "firefox", "firefox", PackageKind::Cask, true),
            None
        );

        let finished = fake_job("brew upgrade --formula node", false);
        assert_eq!(
            match_target_job(&finished, "node", "node", PackageKind::Formula, true),
            None
        );
    }
}
