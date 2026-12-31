mod activity;
mod components;
mod dashboard;
mod discover;
mod library;
mod settings;
mod sidebar;
mod state;
pub mod theme;

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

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
pub(super) const BREW_INSTALL_CMD: &str =
    "/bin/bash -c \"$(curl -fsSL https://raw.githubusercontent.com/Homebrew/install/HEAD/install.sh)\"";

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

    pub(super) fn matches(self, pkg: &Package) -> bool {
        match self {
            LibraryScope::All => true,
            LibraryScope::Requested => pkg.installed_on_request,
            LibraryScope::Dependencies => pkg.installed_as_dependency,
        }
    }
}

impl std::fmt::Display for LibraryScope {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.label())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LibraryStatusFilter {
    All,
    Outdated,
    Pinned,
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
    TapFilterChanged(String),
    LibrarySearchChanged(String),
    LibraryKindFilterChanged(KindFilter),
    LibraryScopeChanged(LibraryScope),
    LibraryStatusFilterChanged(LibraryStatusFilter),
    ViewModeChanged(ViewMode),
    ToggleHideDeprecated(bool),
    ToggleAutoRefreshCatalog(bool),
    ToggleDarkMode(bool),
    ShowMoreDiscover,
    SelectPackage(String, PackageKind),
    CloseDetail,
    ToggleSelectMode,
    ToggleBatchSelect(String, PackageKind),
    ClearBatchSelection,
    RequestBatchRemove,
    CancelBatchRemove,
    ToggleBatchRemoveZap(bool),
    ConfirmBatchRemove,
    BatchInstallSelected,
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
    CancelJob(u64),
    ClearCompletedJobs,
    CopyJobLog(u64),
    ClearCopiedJob(u64),
    CopyInstallCommand,
    ClearInstallCommandCopied,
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum DiscoverEntry {
    CustomTap(usize),
    Catalog(usize),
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
    tap_filter: Option<String>,
    library_search_query: String,
    library_kind_filter: KindFilter,
    library_scope: LibraryScope,
    library_status_filter: LibraryStatusFilter,
    view_mode: ViewMode,
    hide_deprecated: bool,
    auto_refresh_catalog: bool,
    discover_limit: usize,
    discover_cache: Vec<DiscoverEntry>,
    discover_counts: (usize, usize, usize),
    selected_package: Option<(String, PackageKind)>,
    select_mode: bool,
    batch_selected: HashSet<(String, PackageKind)>,
    confirm_batch_remove: bool,
    batch_remove_zap: bool,
    confirm_uninstall: Option<(String, PackageKind)>,
    uninstall_zap: bool,
    jobs: Vec<JobOutput>,
    job_cancels: HashMap<u64, tokio::sync::watch::Sender<bool>>,
    next_job_id: u64,
    copied_job_id: Option<u64>,
    install_cmd_copied: bool,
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
            tap_filter: None,
            library_search_query: String::new(),
            library_kind_filter: KindFilter::Casks,
            library_scope: LibraryScope::All,
            library_status_filter: LibraryStatusFilter::All,
            view_mode: ViewMode::Grid,
            hide_deprecated: cfg.hide_deprecated,
            auto_refresh_catalog: cfg.auto_refresh_catalog,
            discover_limit: PAGE_SIZE,
            discover_cache: Vec::new(),
            discover_counts: (0, 0, 0),
            selected_package: None,
            select_mode: false,
            batch_selected: HashSet::new(),
            confirm_batch_remove: false,
            batch_remove_zap: false,
            confirm_uninstall: None,
            uninstall_zap: false,
            jobs: Vec::new(),
            job_cancels: HashMap::new(),
            next_job_id: 1,
            copied_job_id: None,
            install_cmd_copied: false,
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
                        job.push_line(line);
                    }
                    Task::none()
                }
                StreamEvent::Finished(job_id, code) => {
                    self.job_cancels.remove(&job_id);
                    if let Some(job) = self.jobs.iter_mut().find(|j| j.id == job_id) {
                        job.running = false;
                        job.exit_code = Some(code);
                        job.progress = 1.0;
                        job.stage = if code == 0 {
                            "Completed".to_string()
                        } else if code == 130 {
                            "Cancelled".to_string()
                        } else {
                            format!("Failed (exit {code})")
                        };
                    }
                    self.status_banner = Some(if code == 0 {
                        format!("Job #{job_id} completed")
                    } else if code == 130 {
                        format!("Job #{job_id} cancelled")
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
                        self.rebuild_discover_cache();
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
                        self.rebuild_discover_cache();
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
                    self.rebuild_discover_cache();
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
                self.confirm_batch_remove = false;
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
                self.rebuild_discover_cache();
                self.prefetch_visible_discover_icons()
            }
            Message::KindFilterChanged(kf) => {
                self.kind_filter = kf;
                self.discover_limit = PAGE_SIZE;
                self.rebuild_discover_cache();
                self.prefetch_visible_discover_icons()
            }
            Message::ArchFilterChanged(af) => {
                self.arch_filter = af;
                self.discover_limit = PAGE_SIZE;
                self.rebuild_discover_cache();
                self.save_config();
                self.prefetch_visible_discover_icons()
            }
            Message::TapFilterChanged(tap) => {
                self.tap_filter = if tap == "All Taps" {
                    None
                } else {
                    Some(tap)
                };
                self.discover_limit = PAGE_SIZE;
                self.rebuild_discover_cache();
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
            Message::LibraryStatusFilterChanged(sf) => {
                self.library_status_filter = sf;
                Task::none()
            }
            Message::ViewModeChanged(vm) => {
                self.view_mode = vm;
                Task::none()
            }
            Message::ToggleHideDeprecated(v) => {
                self.hide_deprecated = v;
                self.discover_limit = PAGE_SIZE;
                self.rebuild_discover_cache();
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
            Message::ToggleSelectMode => {
                self.select_mode = !self.select_mode;
                self.confirm_batch_remove = false;
                self.batch_remove_zap = false;
                if !self.select_mode {
                    self.batch_selected.clear();
                }
                Task::none()
            }
            Message::ToggleBatchSelect(target, kind) => {
                let key = (target, kind);
                if !self.batch_selected.remove(&key) {
                    self.batch_selected.insert(key);
                }
                self.confirm_batch_remove = false;
                Task::none()
            }
            Message::ClearBatchSelection => {
                self.batch_selected.clear();
                self.confirm_batch_remove = false;
                self.batch_remove_zap = false;
                Task::none()
            }
            Message::RequestBatchRemove => {
                if self.batch_remove_targets().is_empty() {
                    return Task::none();
                }
                self.confirm_batch_remove = true;
                self.batch_remove_zap = false;
                Task::none()
            }
            Message::CancelBatchRemove => {
                self.confirm_batch_remove = false;
                self.batch_remove_zap = false;
                Task::none()
            }
            Message::ToggleBatchRemoveZap(v) => {
                self.batch_remove_zap = v;
                Task::none()
            }
            Message::ConfirmBatchRemove => {
                let zap = self.batch_remove_zap;
                self.confirm_batch_remove = false;
                self.batch_remove_zap = false;
                let (mut formulae, mut casks) = (Vec::new(), Vec::new());
                for (target, kind) in self.batch_remove_targets() {
                    if self.is_target_busy(&target, kind) {
                        continue;
                    }
                    self.batch_selected.remove(&(target.clone(), kind));
                    match kind {
                        PackageKind::Formula => formulae.push(target),
                        PackageKind::Cask => casks.push(target),
                    }
                }
                formulae.sort();
                casks.sort();
                let mut cmds = Vec::new();
                if !formulae.is_empty() {
                    let mut args = vec!["uninstall".to_string(), "--formula".to_string()];
                    args.extend(formulae);
                    cmds.push(args);
                }
                if !casks.is_empty() {
                    let mut args = vec!["uninstall".to_string(), "--cask".to_string()];
                    if zap {
                        args.push("--zap".to_string());
                    }
                    args.extend(casks);
                    cmds.push(args);
                }
                if cmds.is_empty() {
                    return Task::none();
                }
                if self.batch_selected.is_empty() {
                    self.select_mode = false;
                }
                self.spawn_brew_sequence(cmds)
            }
            Message::BatchInstallSelected => {
                let (mut formulae, mut casks) = (Vec::new(), Vec::new());
                for (target, kind) in self.batch_install_targets() {
                    if self.is_target_busy(&target, kind) {
                        continue;
                    }
                    self.batch_selected.remove(&(target.clone(), kind));
                    match kind {
                        PackageKind::Formula => formulae.push(target),
                        PackageKind::Cask => casks.push(target),
                    }
                }
                formulae.sort();
                casks.sort();
                let mut cmds = Vec::new();
                if !formulae.is_empty() {
                    let mut args = vec!["install".to_string(), "--formula".to_string()];
                    args.extend(formulae);
                    cmds.push(args);
                }
                if !casks.is_empty() {
                    let mut args = vec!["install".to_string(), "--cask".to_string()];
                    args.extend(casks);
                    cmds.push(args);
                }
                if cmds.is_empty() {
                    return Task::none();
                }
                if self.batch_selected.is_empty() {
                    self.select_mode = false;
                }
                self.spawn_brew_sequence(cmds)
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
                        self.rebuild_discover_cache();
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
            Message::CancelJob(job_id) => {
                if let Some(cancel_tx) = self.job_cancels.remove(&job_id) {
                    let _ = cancel_tx.send(true);
                }
                if let Some(job) = self.jobs.iter_mut().find(|j| j.id == job_id && j.running) {
                    job.stage = "Cancelling...".to_string();
                }
                self.status_banner = Some(format!("Cancelling job #{job_id}..."));
                Task::none()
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
                let log_text = job.cached_log.clone();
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
            Message::CopyInstallCommand => {
                self.install_cmd_copied = true;
                self.status_banner =
                    Some("Copied Homebrew install command to clipboard".to_string());
                Task::batch([
                    iced::clipboard::write(BREW_INSTALL_CMD.to_string()),
                    Task::perform(
                        async {
                            tokio::time::sleep(std::time::Duration::from_secs(2)).await;
                        },
                        |_| Message::ClearInstallCommandCopied,
                    ),
                ])
            }
            Message::ClearInstallCommandCopied => {
                self.install_cmd_copied = false;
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
                            updater::download_and_replace_appimage(asset_url, target, info.sha256),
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
                    self.uninstall_zap = false;
                } else if self.confirm_batch_remove {
                    self.confirm_batch_remove = false;
                    self.batch_remove_zap = false;
                } else if self.select_mode || !self.batch_selected.is_empty() {
                    self.select_mode = false;
                    self.batch_selected.clear();
                } else if self.tab == SidebarTab::Library && !self.library_search_query.is_empty()
                {
                    self.library_search_query.clear();
                } else if !self.search_query.is_empty() {
                    self.search_query.clear();
                    self.discover_limit = PAGE_SIZE;
                    self.rebuild_discover_cache();
                }
                Task::none()
            }
        }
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
        "install" => {
            if parts.get(2).copied() != Some(flag) {
                return None;
            }
            let mut targets = parts[3..].iter().copied().filter(|a| !a.starts_with('-'));
            if targets.any(|t| target_matches(t, name, full_name)) {
                Some(PackageJobAction::Installing)
            } else {
                None
            }
        }
        "reinstall" => match parts.as_slice() {
            ["brew", "reinstall", f, target]
                if *f == flag && target_matches(target, name, full_name) =>
            {
                Some(PackageJobAction::Reinstalling)
            }
            _ => None,
        },
        "uninstall" => {
            if parts.get(2).copied() != Some(flag) {
                return None;
            }
            let mut targets = parts[3..].iter().copied().filter(|a| !a.starts_with('-'));
            if targets.any(|t| target_matches(t, name, full_name)) {
                Some(PackageJobAction::Uninstalling)
            } else {
                None
            }
        }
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
            truncated_lines: 0,
            cached_log: String::new(),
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

    fn mk_pkg(name: &str, full_name: &str, kind: PackageKind, tap: &str) -> Package {
        Package {
            name: name.to_string(),
            full_name: full_name.to_string(),
            display_name: name.to_string(),
            kind,
            installed_version: None,
            stable_version: Some("1.0.0".to_string()),
            description: Some("desc".to_string()),
            homepage: None,
            source_url: None,
            upstream_url: None,
            license: None,
            tap: tap.to_string(),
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

    fn make_test_app() -> BrewLinuxApp {
        let (tx, _rx) = mpsc::unbounded_channel();
        BrewLinuxApp {
            tab: SidebarTab::Dashboard,
            dark_mode: true,
            env: BrewEnvironment {
                installed: true,
                version: Some("Homebrew 4.5.0".to_string()),
                prefix: Some("/home/linuxbrew/.linuxbrew".to_string()),
                path_used: Some("/fake/bin/brew".to_string()),
            },
            custom_brew_path: String::new(),
            catalog: None,
            catalog_loading: false,
            catalog_error: None,
            installed: Vec::new(),
            installed_loading: false,
            installed_error: None,
            search_query: String::new(),
            kind_filter: KindFilter::Casks,
            arch_filter: LinuxArchFilter::Auto,
            tap_filter: None,
            library_search_query: String::new(),
            library_kind_filter: KindFilter::Casks,
            library_scope: LibraryScope::All,
            library_status_filter: LibraryStatusFilter::All,
            view_mode: ViewMode::Grid,
            hide_deprecated: true,
            auto_refresh_catalog: true,
            discover_limit: PAGE_SIZE,
            discover_cache: Vec::new(),
            discover_counts: (0, 0, 0),
            selected_package: None,
            select_mode: false,
            batch_selected: HashSet::new(),
            confirm_batch_remove: false,
            batch_remove_zap: false,
            confirm_uninstall: None,
            uninstall_zap: false,
            jobs: Vec::new(),
            job_cancels: HashMap::new(),
            next_job_id: 1,
            copied_job_id: None,
            install_cmd_copied: false,
            job_expanded_overrides: HashMap::new(),
            stream_tx: Some(tx),
            status_banner: None,
            available_update: None,
            checking_update: false,
            updating_app: false,
            update_ready_to_restart: false,
            update_status: None,
            appimage_path: None,
            taps: Vec::new(),
            custom_tap_packages: Vec::new(),
            untrusted_taps: HashSet::new(),
            tap_input: String::new(),
            cleanup_preview: None,
            icon_cache: HashMap::new(),
            icon_inflight: HashSet::new(),
        }
    }

    #[test]
    fn library_scope_display_and_matching() {
        assert_eq!(LibraryScope::All.to_string(), "All Installed");
        assert_eq!(LibraryScope::Requested.to_string(), "Requested");
        assert_eq!(LibraryScope::Dependencies.to_string(), "Dependencies");

        let mut req = mk_pkg("git", "git", PackageKind::Formula, "homebrew/core");
        req.installed_on_request = true;
        let mut dep = mk_pkg("zlib", "zlib", PackageKind::Formula, "homebrew/core");
        dep.installed_as_dependency = true;

        assert!(LibraryScope::All.matches(&req));
        assert!(LibraryScope::All.matches(&dep));
        assert!(LibraryScope::Requested.matches(&req));
        assert!(!LibraryScope::Requested.matches(&dep));
        assert!(!LibraryScope::Dependencies.matches(&req));
        assert!(LibraryScope::Dependencies.matches(&dep));

        assert_eq!(KindFilter::Casks.to_string(), "Graphical Apps");
        assert_eq!(LinuxArchFilter::X86_64.to_string(), "x86_64_linux");
    }

    #[test]
    fn job_matcher_handles_pin_unpin_chained_and_empty_target_upgrades() {
        let pin = fake_job("brew pin --formula node", true);
        assert_eq!(
            match_target_job(&pin, "node", "node", PackageKind::Formula, false),
            Some(PackageJobAction::Pinning)
        );
        let unpin = fake_job("brew unpin --formula node", true);
        assert_eq!(
            match_target_job(&unpin, "node", "node", PackageKind::Formula, false),
            Some(PackageJobAction::Pinning)
        );

        let chained = fake_job("brew update && brew upgrade --greedy-auto-updates", true);
        assert_eq!(
            match_target_job(&chained, "firefox", "firefox", PackageKind::Cask, true),
            Some(PackageJobAction::Upgrading)
        );
        assert_eq!(
            match_target_job(&chained, "firefox", "firefox", PackageKind::Cask, false),
            None
        );

        let formula_only = fake_job("brew upgrade --formula", true);
        assert_eq!(
            match_target_job(&formula_only, "git", "git", PackageKind::Formula, true),
            Some(PackageJobAction::Upgrading)
        );
        assert_eq!(
            match_target_job(&formula_only, "vlc", "vlc", PackageKind::Cask, true),
            None
        );

        let cask_only = fake_job("brew upgrade --cask --greedy-auto-updates", true);
        assert_eq!(
            match_target_job(&cask_only, "vlc", "vlc", PackageKind::Cask, true),
            Some(PackageJobAction::Upgrading)
        );
        assert_eq!(
            match_target_job(&cask_only, "git", "git", PackageKind::Formula, true),
            None
        );

        assert_eq!(
            match_single_command("echo hi", "git", "git", PackageKind::Formula, true),
            None
        );
        assert_eq!(PackageJobAction::Installing.label(), "Installing...");
        assert_eq!(PackageJobAction::Reinstalling.label(), "Reinstalling...");
        assert_eq!(PackageJobAction::Upgrading.label(), "Upgrading...");
        assert_eq!(PackageJobAction::Uninstalling.label(), "Uninstalling...");
        assert_eq!(PackageJobAction::Pinning.label(), "Updating...");
    }

    #[test]
    fn app_title_theme_and_filter_navigation_messages() {
        let mut app = make_test_app();
        assert!(app.title().contains(updater::CURRENT_VERSION));
        assert_eq!(app.theme(), Theme::Dark);
        app.dark_mode = false;
        assert_eq!(app.theme(), Theme::Light);

        let _ = app.update(Message::SelectTab(SidebarTab::Discover));
        assert_eq!(app.tab, SidebarTab::Discover);

        let _ = app.update(Message::ShowMoreDiscover);
        assert_eq!(app.discover_limit, PAGE_SIZE * 2);

        let _ = app.update(Message::SearchChanged("firefox".to_string()));
        assert_eq!(app.search_query, "firefox");
        assert_eq!(app.discover_limit, PAGE_SIZE);

        let _ = app.update(Message::KindFilterChanged(KindFilter::Formulae));
        assert_eq!(app.kind_filter, KindFilter::Formulae);

        let _ = app.update(Message::TapFilterChanged("owner/tools".to_string()));
        assert_eq!(app.tap_filter.as_deref(), Some("owner/tools"));
        let _ = app.update(Message::TapFilterChanged("All Taps".to_string()));
        assert!(app.tap_filter.is_none());

        let _ = app.update(Message::LibrarySearchChanged("ripgrep".to_string()));
        assert_eq!(app.library_search_query, "ripgrep");
        let _ = app.update(Message::LibraryKindFilterChanged(KindFilter::All));
        assert_eq!(app.library_kind_filter, KindFilter::All);
        let _ = app.update(Message::LibraryScopeChanged(LibraryScope::Requested));
        assert_eq!(app.library_scope, LibraryScope::Requested);
        let _ = app.update(Message::ViewModeChanged(ViewMode::Grid));
        assert_eq!(app.view_mode, ViewMode::Grid);
    }

    #[test]
    fn escape_closes_detail_then_clears_active_search() {
        let mut app = make_test_app();
        app.tab = SidebarTab::Library;
        app.search_query = "vlc".to_string();
        app.library_search_query = "git".to_string();
        app.selected_package = Some(("git".to_string(), PackageKind::Formula));
        app.confirm_uninstall = Some(("git".to_string(), PackageKind::Formula));
        app.uninstall_zap = true;
        app.discover_limit = PAGE_SIZE * 3;

        let _ = app.update(Message::EscapePressed);
        assert!(app.selected_package.is_none());
        assert!(app.confirm_uninstall.is_none());
        assert!(!app.uninstall_zap);
        assert_eq!(app.library_search_query, "git");
        assert_eq!(app.search_query, "vlc");

        let _ = app.update(Message::EscapePressed);
        assert!(app.library_search_query.is_empty());
        assert_eq!(app.search_query, "vlc");

        let _ = app.update(Message::EscapePressed);
        assert!(app.search_query.is_empty());
        assert_eq!(app.discover_limit, PAGE_SIZE);
    }

    #[test]
    fn package_actions_spawn_expected_commands_and_deduplicate_busy_targets() {
        let mut app = make_test_app();

        // Install + duplicate ignored while running
        let _ = app.update(Message::InstallPackage("ripgrep".into(), PackageKind::Formula));
        assert_eq!(app.jobs.len(), 1);
        assert_eq!(app.jobs[0].command, "brew install --formula ripgrep");
        let _ = app.update(Message::InstallPackage("ripgrep".into(), PackageKind::Formula));
        assert_eq!(app.jobs.len(), 1);

        // Request uninstall -> toggle zap -> cancel resets state
        let _ = app.update(Message::RequestUninstall("firefox".into(), PackageKind::Cask));
        assert_eq!(
            app.confirm_uninstall,
            Some(("firefox".into(), PackageKind::Cask))
        );
        let _ = app.update(Message::ToggleUninstallZap(true));
        assert!(app.uninstall_zap);
        let _ = app.update(Message::CancelUninstall);
        assert!(app.confirm_uninstall.is_none());
        assert!(!app.uninstall_zap);

        // Confirmed cask uninstall with --zap
        let _ = app.update(Message::RequestUninstall("firefox".into(), PackageKind::Cask));
        let _ = app.update(Message::ToggleUninstallZap(true));
        let _ = app.update(Message::UninstallPackage("firefox".into(), PackageKind::Cask));
        assert_eq!(app.jobs[0].command, "brew uninstall --cask --zap firefox");
        assert!(!app.uninstall_zap);

        // Formula ignores --zap even if flag is true
        let _ = app.update(Message::ToggleUninstallZap(true));
        let _ = app.update(Message::UninstallPackage("jq".into(), PackageKind::Formula));
        assert_eq!(app.jobs[0].command, "brew uninstall --formula jq");

        // Reinstall, upgrade, pin/unpin
        let _ = app.update(Message::ReinstallPackage("fd".into(), PackageKind::Formula));
        assert_eq!(app.jobs[0].command, "brew reinstall --formula fd");
        let _ = app.update(Message::UpgradePackage("bat".into(), PackageKind::Formula));
        assert_eq!(app.jobs[0].command, "brew upgrade --formula bat");
        let _ = app.update(Message::PinPackage("node".into(), PackageKind::Formula, true));
        assert_eq!(app.jobs[0].command, "brew pin --formula node");
        let _ = app.update(Message::PinPackage("go".into(), PackageKind::Formula, false));
        assert_eq!(app.jobs[0].command, "brew unpin --formula go");

        // Doctor, cleanup clears preview, taps ignore blank input
        app.cleanup_preview = Some("50MB".into());
        let _ = app.update(Message::RunCleanup);
        assert!(app.cleanup_preview.is_none());
        assert_eq!(app.jobs[0].command, "brew cleanup");

        let _ = app.update(Message::RunDoctor);
        assert_eq!(app.jobs[0].command, "brew doctor");

        let _ = app.update(Message::TapInputChanged("   ".into()));
        let count_before = app.jobs.len();
        let _ = app.update(Message::AddTap);
        assert_eq!(app.jobs.len(), count_before);

        let _ = app.update(Message::TapInputChanged("  owner/tools  ".into()));
        let _ = app.update(Message::AddTap);
        assert!(app.tap_input.is_empty());
        assert_eq!(app.jobs[0].command, "brew tap owner/tools");

        let _ = app.update(Message::TrustTap("owner/tools".into()));
        assert_eq!(app.jobs[0].command, "brew trust owner/tools");
        let _ = app.update(Message::RemoveTap("owner/tools".into()));
        assert_eq!(app.jobs[0].command, "brew untap owner/tools");
    }

    #[test]
    fn upgrade_all_handles_partial_busy_and_pinned_packages() {
        let mut app = make_test_app();
        let mut node = mk_pkg("node", "node", PackageKind::Formula, "homebrew/core");
        node.outdated = true;
        let mut git = mk_pkg("git", "git", PackageKind::Formula, "homebrew/core");
        git.outdated = true;
        let mut pinned = mk_pkg("openssl@3", "openssl@3", PackageKind::Formula, "homebrew/core");
        pinned.outdated = true;
        pinned.pinned = true;
        app.installed = vec![node, git, pinned];

        // Start upgrading node individually so only git remains
        let _ = app.update(Message::UpgradePackage("node".into(), PackageKind::Formula));
        assert_eq!(app.upgrade_all_counts(), (1, 1));

        let _ = app.update(Message::RunUpgradeAll);
        assert_eq!(
            app.jobs[0].command,
            "brew update && brew upgrade --formula git"
        );

        // No remaining non-busy outdated packages -> no-op
        let count_before = app.jobs.len();
        let _ = app.update(Message::RunUpgradeAll);
        assert_eq!(app.jobs.len(), count_before);

        // Fresh app with no busy outdated packages runs full upgrade-all
        let mut clean_app = make_test_app();
        let _ = clean_app.update(Message::RunUpgradeAll);
        assert_eq!(
            clean_app.jobs[0].command,
            "brew update && brew upgrade --greedy-auto-updates"
        );
        // Duplicate upgrade-all is ignored while running
        let _ = clean_app.update(Message::RunUpgradeAll);
        assert_eq!(clean_app.jobs.len(), 1);
    }

    #[test]
    fn stream_events_clear_completed_jobs_and_activity_helpers() {
        let mut app = make_test_app();
        let _ = app.update(Message::RunBrewUpdate);
        let first_id = app.jobs[0].id;
        // Duplicate brew update while running is ignored
        let _ = app.update(Message::RunBrewUpdate);
        assert_eq!(app.jobs.len(), 1);

        let _ = app.update(Message::StreamTick(StreamEvent::Line(
            first_id,
            "==> Fetching updates".into(),
        )));
        assert!(app.jobs[0].lines.iter().any(|l| l == "==> Fetching updates"));
        assert!((app.jobs[0].progress - 0.18).abs() < 1e-6);

        let (label, _, _) = app.job_status_badge(&app.jobs[0]);
        assert_eq!(label, "Running...");

        let _ = app.update(Message::StreamTick(StreamEvent::Finished(first_id, 0)));
        assert!(!app.jobs[0].running);
        assert_eq!(app.jobs[0].exit_code, Some(0));
        assert_eq!(app.jobs[0].stage, "Completed");
        let (label, _, _) = app.job_status_badge(&app.jobs[0]);
        assert_eq!(label, "Success");

        // Spawn a second job that stays running
        let _ = app.update(Message::RunDoctor);
        let second_id = app.jobs[0].id;
        assert!(app.is_job_expanded(0, &app.jobs[0])); // index 0 expanded
        assert!(!app.is_job_expanded(1, &app.jobs[1])); // completed non-first collapsed

        let _ = app.update(Message::OpenActivityJob(first_id));
        assert_eq!(app.tab, SidebarTab::Activity);
        assert!(app.is_job_expanded(1, &app.jobs[1])); // overridden to expanded

        app.copied_job_id = Some(first_id);
        let _ = app.update(Message::ClearCompletedJobs);
        assert_eq!(app.jobs.len(), 1);
        assert_eq!(app.jobs[0].id, second_id);
        assert!(!app.job_expanded_overrides.contains_key(&first_id));
        assert!(app.copied_job_id.is_none());

        app.jobs[0].running = false;
        app.jobs[0].exit_code = Some(2);
        let (label, _, _) = app.job_status_badge(&app.jobs[0]);
        assert_eq!(label, "Exit 2");
        assert!(app.is_job_expanded(1, &app.jobs[0])); // failed job expanded by default
    }

    #[test]
    fn resolve_selected_merges_catalog_metadata_without_overwriting_installed() {
        let mut app = make_test_app();
        let mut inst = mk_pkg("ripgrep", "ripgrep", PackageKind::Formula, "homebrew/core");
        inst.installed_version = Some("14.0.0".into());
        inst.homepage = Some("https://installed-override.example".into());
        inst.linux_arches = vec!["installed".into()];
        app.installed = vec![inst];

        let mut cat_pkg = mk_pkg("ripgrep", "ripgrep", PackageKind::Formula, "homebrew/core");
        cat_pkg.license = Some("MIT".into());
        cat_pkg.source_url = Some("https://github.com/Homebrew/homebrew-core/blob/HEAD/Formula/r/ripgrep.rb".into());
        cat_pkg.upstream_url = Some("https://example.com/rg.tar.gz".into());
        cat_pkg.homepage = Some("https://catalog.example".into());
        cat_pkg.linux_arches = vec!["x86_64_linux".into(), "arm64_linux".into()];

        app.catalog = Some(LinuxCatalog {
            packages: vec![cat_pkg],
            total_upstream_formulae: 1,
            total_upstream_casks: 0,
            linux_formula_count: 1,
            linux_cask_count: 0,
            as_of: chrono::Utc::now().to_rfc3339(),
            source_label: "test".into(),
        });

        app.selected_package = Some(("ripgrep".into(), PackageKind::Formula));
        let merged = app.resolve_selected().expect("should resolve selected");
        assert_eq!(merged.installed_version.as_deref(), Some("14.0.0"));
        assert_eq!(merged.homepage.as_deref(), Some("https://installed-override.example"));
        assert_eq!(merged.license.as_deref(), Some("MIT"));
        assert_eq!(merged.upstream_url.as_deref(), Some("https://example.com/rg.tar.gz"));
        assert_eq!(merged.linux_arches, vec!["x86_64_linux", "arm64_linux"]);

        assert!(app.installed_map().contains_key(&(
            "homebrew/core".into(),
            "ripgrep".into(),
            PackageKind::Formula
        )));
        assert!(!app.installed_map().contains_key(&(
            "owner/tools".into(),
            "ripgrep".into(),
            PackageKind::Formula
        )));

        // Custom-tap package selected by full_name (as Discover does) still merges installed state
        let mut custom_inst = mk_pkg(
            "mytool",
            "owner/tools/mytool",
            PackageKind::Formula,
            "owner/tools",
        );
        custom_inst.installed_version = Some("0.9.0".into());
        app.installed.push(custom_inst);
        let custom_cat = mk_pkg(
            "mytool",
            "owner/tools/mytool",
            PackageKind::Formula,
            "owner/tools",
        );
        app.custom_tap_packages.push(custom_cat);
        app.selected_package = Some(("owner/tools/mytool".into(), PackageKind::Formula));
        let custom_merged = app.resolve_selected().expect("should resolve custom tap");
        assert_eq!(custom_merged.installed_version.as_deref(), Some("0.9.0"));
        assert!(app.installed_map().contains_key(&(
            "owner/tools".into(),
            "mytool".into(),
            PackageKind::Formula
        )));
    }

    #[test]
    fn update_check_and_apply_messages_update_app_status() {
        let mut app = make_test_app();
        let info = UpdateInfo {
            version: "9.9.9".into(),
            release_url: "https://github.com/PrudviTeja99/icedbrew/releases/tag/9.9.9".into(),
            asset_url: Some("https://example.com/app.AppImage".into()),
            sha256: None,
        };

        let _ = app.update(Message::UpdateCheckResult(Ok(Some(info))));
        assert!(!app.checking_update);
        assert_eq!(app.available_update.as_ref().unwrap().version, "9.9.9");
        assert_eq!(app.update_status.as_deref(), Some("Update available: 9.9.9"));

        let _ = app.update(Message::AppUpdateApplied(Ok(())));
        assert!(app.update_ready_to_restart);

        let _ = app.update(Message::AppUpdateApplied(Err("disk full".into())));
        assert_eq!(app.update_status.as_deref(), Some("Update failed: disk full"));

        let _ = app.update(Message::UpdateCheckResult(Ok(None)));
        assert!(app.available_update.is_none());
        assert!(app.update_status.as_deref().unwrap().contains("Up to date"));

        let _ = app.update(Message::UpdateCheckResult(Err("network down".into())));
        assert_eq!(app.update_status.as_deref(), Some("network down"));
    }

    #[test]
    fn discover_cache_counts_and_sorting_respect_all_active_filters() {
        let mut app = make_test_app();
        app.arch_filter = LinuxArchFilter::AllLinux;
        app.hide_deprecated = true;
        app.kind_filter = KindFilter::All;

        let mut x86_cask = mk_pkg("zed", "zed", PackageKind::Cask, "homebrew/cask");
        x86_cask.linux_arches = vec!["x86_64_linux".into()];

        let mut arm_cask = mk_pkg("armapp", "armapp", PackageKind::Cask, "homebrew/cask");
        arm_cask.linux_arches = vec!["arm64_linux".into()];

        let mut dep_formula = mk_pkg("oldtool", "oldtool", PackageKind::Formula, "homebrew/core");
        dep_formula.deprecated = true;
        dep_formula.linux_arches = vec!["x86_64_linux".into()];

        let mut x86_formula = mk_pkg("ripgrep", "ripgrep", PackageKind::Formula, "homebrew/core");
        x86_formula.linux_arches = vec!["x86_64_linux".into()];

        let cat = LinuxCatalog {
            packages: vec![x86_cask, arm_cask, dep_formula, x86_formula],
            total_upstream_formulae: 2,
            total_upstream_casks: 2,
            linux_formula_count: 2,
            linux_cask_count: 2,
            as_of: chrono::Utc::now().to_rfc3339(),
            source_label: "test".into(),
        };

        let _ = app.update(Message::CatalogLoaded(Ok(cat)));
        // hide_deprecated=true excludes oldtool
        assert_eq!(app.discover_counts, (3, 1, 2));
        assert_eq!(app.discover_cache.len(), 3);

        // Switching to x86_64 excludes armapp
        app.arch_filter = LinuxArchFilter::X86_64;
        app.rebuild_discover_cache();
        assert_eq!(app.discover_counts, (2, 1, 1));
        assert_eq!(app.discover_cache.len(), 2);

        // Showing deprecated brings oldtool back
        app.hide_deprecated = false;
        app.rebuild_discover_cache();
        assert_eq!(app.discover_counts, (3, 2, 1));

        // Searching narrows both counts and cached results
        let _ = app.update(Message::SearchChanged("rip".into()));
        assert_eq!(app.discover_counts, (1, 1, 0));
        assert_eq!(app.discover_cache.len(), 1);

        // Kind filter changes cached list while tab counts still show per-kind totals
        let _ = app.update(Message::KindFilterChanged(KindFilter::Casks));
        assert_eq!(app.discover_counts, (1, 1, 0));
        assert!(app.discover_cache.is_empty());

        // Escape clears search and rebuilds cache
        let _ = app.update(Message::EscapePressed);
        assert!(app.search_query.is_empty());
        assert_eq!(app.discover_counts, (3, 2, 1));
        assert_eq!(app.discover_cache.len(), 1);
    }

    #[test]
    fn data_loading_and_icon_messages_update_app_state() {
        let mut app = make_test_app();
        app.arch_filter = LinuxArchFilter::AllLinux;
        app.catalog_loading = true;
        app.installed_loading = true;

        // CatalogLoaded error
        let _ = app.update(Message::CatalogLoaded(Err("bad gzip".into())));
        assert!(!app.catalog_loading);
        assert_eq!(app.catalog_error.as_deref(), Some("bad gzip"));

        // CatalogRefreshed success & error
        let cat = LinuxCatalog {
            packages: vec![mk_pkg("vlc", "vlc", PackageKind::Cask, "homebrew/cask")],
            total_upstream_formulae: 0,
            total_upstream_casks: 1,
            linux_formula_count: 0,
            linux_cask_count: 1,
            as_of: chrono::Utc::now().to_rfc3339(),
            source_label: "User Refreshed".into(),
        };
        let _ = app.update(Message::CatalogRefreshed(Ok(cat.clone())));
        assert!(app.catalog_error.is_none());
        assert!(app.status_banner.as_deref().unwrap().contains("refreshed"));
        assert_eq!(app.discover_counts, (1, 0, 1));

        let _ = app.update(Message::CatalogRefreshed(Err("offline".into())));
        assert_eq!(app.catalog_error.as_deref(), Some("offline"));
        assert!(app.status_banner.as_deref().unwrap().contains("offline"));

        // CatalogAutoRefreshed
        let _ = app.update(Message::CatalogAutoRefreshed(Ok(cat)));
        assert_eq!(app.status_banner.as_deref(), Some("Catalog auto-refreshed"));

        // InstalledLoaded success & error
        let _ = app.update(Message::InstalledLoaded(Ok(vec![mk_pkg(
            "git",
            "git",
            PackageKind::Formula,
            "homebrew/core",
        )])));
        assert!(!app.installed_loading);
        assert!(app.installed_error.is_none());
        assert_eq!(app.installed.len(), 1);

        let _ = app.update(Message::InstalledLoaded(Err("brew failed".into())));
        assert_eq!(app.installed_error.as_deref(), Some("brew failed"));

        // TapsLoaded & CustomTapPackagesLoaded
        let _ = app.update(Message::TapsLoaded(Ok(vec!["owner/tools".into()])));
        assert_eq!(app.taps, vec!["owner/tools"]);

        let mut untrusted = HashSet::new();
        untrusted.insert("owner/tools".to_string());
        let _ = app.update(Message::CustomTapPackagesLoaded(Ok(CustomTapResult {
            packages: vec![mk_pkg(
                "mycask",
                "owner/tools/mycask",
                PackageKind::Cask,
                "owner/tools",
            )],
            untrusted_taps: untrusted,
        })));
        assert!(app.untrusted_taps.contains("owner/tools"));
        assert_eq!(app.discover_counts, (2, 0, 2));

        let _ = app.update(Message::CustomTapPackagesLoaded(Err("tap error".into())));
        assert!(app.status_banner.as_deref().unwrap().contains("tap error"));

        // CleanupPreviewLoaded
        let _ = app.update(Message::CleanupPreviewLoaded(Ok("12MB".into())));
        assert_eq!(app.cleanup_preview.as_deref(), Some("12MB"));
        let _ = app.update(Message::CleanupPreviewLoaded(Err("err".into())));
        assert_eq!(app.cleanup_preview.as_deref(), Some("err"));

        // IconFetched & IconsPreloaded
        let icon = DecodedIcon {
            name: "vlc".into(),
            kind: PackageKind::Cask,
            width: 1,
            height: 1,
            rgba: vec![255, 0, 0, 255],
        };
        app.icon_inflight.insert(("vlc".into(), PackageKind::Cask));
        let _ = app.update(Message::IconFetched(Ok(icon)));
        assert!(!app.icon_inflight.contains(&("vlc".into(), PackageKind::Cask)));
        assert!(app.icon_cache.contains_key(&("vlc".into(), PackageKind::Cask)));

        let preloaded = DecodedIcon {
            name: "git".into(),
            kind: PackageKind::Formula,
            width: 1,
            height: 1,
            rgba: vec![0, 255, 0, 255],
        };
        let _ = app.update(Message::IconsPreloaded(vec![preloaded]));
        assert!(app
            .icon_cache
            .contains_key(&("git".into(), PackageKind::Formula)));
    }

    #[test]
    fn cancel_job_signals_watch_and_handles_exit_130() {
        let mut app = make_test_app();
        let _ = app.update(Message::RunDoctor);
        let id = app.jobs[0].id;
        assert!(app.job_cancels.contains_key(&id));

        let _ = app.update(Message::CancelJob(id));
        assert!(!app.job_cancels.contains_key(&id));
        assert_eq!(app.jobs[0].stage, "Cancelling...");
        assert!(app.status_banner.as_deref().unwrap().contains("Cancelling"));

        let _ = app.update(Message::StreamTick(StreamEvent::Finished(id, 130)));
        assert!(!app.jobs[0].running);
        assert_eq!(app.jobs[0].exit_code, Some(130));
        assert_eq!(app.jobs[0].stage, "Cancelled");
        assert!(app.status_banner.as_deref().unwrap().contains("cancelled"));
    }

    #[test]
    fn copy_install_command_toggles_copied_flag() {
        let mut app = make_test_app();
        assert!(!app.install_cmd_copied);
        let _ = app.update(Message::CopyInstallCommand);
        assert!(app.install_cmd_copied);
        let _ = app.update(Message::ClearInstallCommandCopied);
        assert!(!app.install_cmd_copied);
    }

    #[test]
    fn reverse_dependencies_finds_and_sorts_installed_dependents() {
        let mut app = make_test_app();
        let lib = mk_pkg("openssl@3", "openssl@3", PackageKind::Formula, "homebrew/core");

        let mut zeta = mk_pkg("zeta", "zeta", PackageKind::Formula, "homebrew/core");
        zeta.dependencies = vec!["openssl@3".into()];
        let mut alpha = mk_pkg("alpha", "alpha", PackageKind::Formula, "homebrew/core");
        alpha.dependencies = vec!["openssl@3".into()];
        let unrelated = mk_pkg("jq", "jq", PackageKind::Formula, "homebrew/core");

        app.installed = vec![lib.clone(), zeta, alpha, unrelated];
        let rev = app.reverse_dependencies(&lib);
        let names: Vec<&str> = rev.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, vec!["alpha", "zeta"]);
    }

    #[test]
    fn batch_selection_remove_install_and_escape_flow() {
        let mut app = make_test_app();
        let git = mk_pkg("git", "git", PackageKind::Formula, "homebrew/core");
        let firefox = mk_pkg("firefox", "firefox", PackageKind::Cask, "homebrew/cask");
        app.installed = vec![git, firefox];

        let _ = app.update(Message::ToggleSelectMode);
        assert!(app.select_mode);

        // Select two installed packages + one uninstalled package
        let _ = app.update(Message::ToggleBatchSelect("git".into(), PackageKind::Formula));
        let _ = app.update(Message::ToggleBatchSelect("firefox".into(), PackageKind::Cask));
        let _ = app.update(Message::ToggleBatchSelect("ripgrep".into(), PackageKind::Formula));
        assert_eq!(app.batch_selected.len(), 3);
        assert_eq!(app.batch_remove_targets().len(), 2);
        assert_eq!(app.batch_install_targets().len(), 1);

        // Request remove -> toggle zap -> escape cancels confirmation first
        let _ = app.update(Message::RequestBatchRemove);
        assert!(app.confirm_batch_remove);
        let _ = app.update(Message::ToggleBatchRemoveZap(true));
        assert!(app.batch_remove_zap);
        let _ = app.update(Message::EscapePressed);
        assert!(!app.confirm_batch_remove);
        assert!(!app.batch_remove_zap);
        assert!(app.select_mode);
        assert_eq!(app.batch_selected.len(), 3);

        // Confirm batch remove runs grouped uninstall commands with --zap on casks
        let _ = app.update(Message::RequestBatchRemove);
        let _ = app.update(Message::ToggleBatchRemoveZap(true));
        let _ = app.update(Message::ConfirmBatchRemove);
        assert_eq!(
            app.jobs[0].command,
            "brew uninstall --formula git && brew uninstall --cask --zap firefox"
        );
        assert_eq!(app.batch_selected.len(), 1); // ripgrep remains

        // Multi-target job matcher matches both installed targets while running
        assert_eq!(
            match_target_job(&app.jobs[0], "git", "git", PackageKind::Formula, false),
            Some(PackageJobAction::Uninstalling)
        );
        assert_eq!(
            match_target_job(&app.jobs[0], "firefox", "firefox", PackageKind::Cask, false),
            Some(PackageJobAction::Uninstalling)
        );

        // Batch install runs install for remaining uninstalled selection and exits select mode
        let _ = app.update(Message::BatchInstallSelected);
        assert_eq!(app.jobs[0].command, "brew install --formula ripgrep");
        assert!(app.batch_selected.is_empty());
        assert!(!app.select_mode);

        // ToggleSelectMode off clears selection
        let _ = app.update(Message::ToggleSelectMode);
        let _ = app.update(Message::ToggleBatchSelect("git".into(), PackageKind::Formula));
        let _ = app.update(Message::ToggleSelectMode);
        assert!(!app.select_mode);
        assert!(app.batch_selected.is_empty());

        // Multi-target install matcher
        let multi_inst = fake_job("brew install --formula fd jq ripgrep", true);
        assert_eq!(
            match_target_job(&multi_inst, "jq", "jq", PackageKind::Formula, false),
            Some(PackageJobAction::Installing)
        );
        assert_eq!(
            match_target_job(&multi_inst, "bat", "bat", PackageKind::Formula, false),
            None
        );
    }
}
