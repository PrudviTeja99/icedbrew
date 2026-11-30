pub mod theme;

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use chrono::Local;
use iced::futures::SinkExt;
use iced::keyboard;
use iced::widget::{
    button, checkbox, column, container, horizontal_rule, horizontal_space, image, pick_list, row,
    scrollable, svg, text, text_input, vertical_space, Column, Row,
};
use iced::{Alignment, Color, Element, Font, Length, Padding, Subscription, Task, Theme};
use tokio::sync::mpsc;

use crate::brew::{self, CustomTapResult, StreamEvent};
use crate::catalog::{self, LinuxCatalog};
use crate::config::AppConfig;
use crate::icons::{self, DecodedIcon};
use crate::types::{
    BrewEnvironment, JobOutput, KindFilter, LinuxArchFilter, Package, PackageKind, SidebarTab,
};
use crate::updater::{self, UpdateInfo};

const PAGE_SIZE: usize = 100;
const LOGO_SVG: &[u8] = include_bytes!("../../packaging/icedbrew.svg");
const SEARCH_INPUT_ID: &str = "icedbrew-search-input";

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
    BrowseLinuxCasks,
    SearchChanged(String),
    KindFilterChanged(KindFilter),
    ArchFilterChanged(LinuxArchFilter),
    LibraryScopeChanged(LibraryScope),
    ToggleHideDeprecated(bool),
    ToggleGreedyUpgrade(bool),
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
    CustomBrewPathChanged(String),
    ApplyCustomBrewPath,
    CheckForUpdate,
    UpdateCheckResult(Result<Option<UpdateInfo>, String>),
    ApplyAppUpdate,
    AppUpdateApplied(Result<(), String>),
    RestartApp,
    OpenUrl(String),
    IconFetched(Result<DecodedIcon, String>),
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
    library_scope: LibraryScope,
    hide_deprecated: bool,
    greedy_upgrade: bool,
    auto_refresh_catalog: bool,
    discover_limit: usize,
    selected_package: Option<(String, PackageKind)>,
    confirm_uninstall: Option<(String, PackageKind)>,
    uninstall_zap: bool,
    jobs: Vec<JobOutput>,
    next_job_id: u64,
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
            kind_filter: KindFilter::All,
            arch_filter: cfg.parsed_arch_filter(),
            library_scope: LibraryScope::All,
            hide_deprecated: cfg.hide_deprecated,
            greedy_upgrade: cfg.greedy_upgrade,
            auto_refresh_catalog: cfg.auto_refresh_catalog,
            discover_limit: PAGE_SIZE,
            selected_package: None,
            confirm_uninstall: None,
            uninstall_zap: false,
            jobs: Vec::new(),
            next_job_id: 1,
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

        (app, Task::batch([load_cat, probe, check_upd]))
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
                        self.catalog = Some(cat);
                        return self.prefetch_cask_icons();
                    }
                    Err(e) => {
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
                    }
                    Err(e) => {
                        self.installed_error = Some(e);
                    }
                }
                Task::none()
            }
            Message::SelectTab(tab) => {
                self.tab = tab;
                Task::none()
            }
            Message::BrowseLinuxCasks => {
                self.tab = SidebarTab::Discover;
                self.kind_filter = KindFilter::Casks;
                self.discover_limit = PAGE_SIZE;
                Task::none()
            }
            Message::SearchChanged(q) => {
                self.search_query = q;
                self.discover_limit = PAGE_SIZE;
                Task::none()
            }
            Message::KindFilterChanged(kf) => {
                self.kind_filter = kf;
                self.discover_limit = PAGE_SIZE;
                Task::none()
            }
            Message::ArchFilterChanged(af) => {
                self.arch_filter = af;
                self.discover_limit = PAGE_SIZE;
                self.save_config();
                Task::none()
            }
            Message::LibraryScopeChanged(scope) => {
                self.library_scope = scope;
                Task::none()
            }
            Message::ToggleHideDeprecated(v) => {
                self.hide_deprecated = v;
                self.save_config();
                Task::none()
            }
            Message::ToggleGreedyUpgrade(v) => {
                self.greedy_upgrade = v;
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
                Task::none()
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
                self.spawn_brew_job(vec![
                    "install".to_string(),
                    kind.brew_flag().to_string(),
                    name,
                ])
            }
            Message::ReinstallPackage(name, kind) => {
                self.spawn_brew_job(vec![
                    "reinstall".to_string(),
                    kind.brew_flag().to_string(),
                    name,
                ])
            }
            Message::RequestUninstall(name, kind) => {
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
                self.spawn_brew_job(vec![
                    "upgrade".to_string(),
                    kind.brew_flag().to_string(),
                    name,
                ])
            }
            Message::PinPackage(name, kind, pin) => {
                let verb = if pin { "pin" } else { "unpin" };
                self.spawn_brew_job(vec![
                    verb.to_string(),
                    kind.brew_flag().to_string(),
                    name,
                ])
            }
            Message::RunBrewUpdate => self.spawn_brew_job(vec!["update".to_string()]),
            Message::RunUpgradeAll => {
                let mut args = vec!["upgrade".to_string()];
                if self.greedy_upgrade {
                    args.push("--greedy".to_string());
                }
                self.spawn_brew_job(args)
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
            greedy_upgrade: self.greedy_upgrade,
            auto_refresh_catalog: self.auto_refresh_catalog,
            custom_brew_path: self.custom_brew_path.clone(),
        };
        cfg.set_arch_filter(self.arch_filter);
        cfg.save();
    }

    fn prefetch_cask_icons(&mut self) -> Task<Message> {
        let Some(cat) = &self.catalog else {
            return Task::none();
        };
        let mut tasks = Vec::new();
        for pkg in cat
            .packages
            .iter()
            .filter(|p| p.kind == PackageKind::Cask && !p.deprecated && !p.disabled)
            .take(8)
        {
            let key = (pkg.name.clone(), pkg.kind);
            if self.icon_cache.contains_key(&key) || self.icon_inflight.contains(&key) {
                continue;
            }
            if let Some(hp) = pkg.homepage.clone() {
                self.icon_inflight.insert(key);
                let name = pkg.name.clone();
                let kind = pkg.kind;
                tasks.push(Task::perform(
                    icons::fetch_and_cache_icon(name, kind, hp),
                    Message::IconFetched,
                ));
            }
        }
        Task::batch(tasks)
    }

    fn prefetch_custom_tap_icons(&mut self) -> Task<Message> {
        let mut tasks = Vec::new();
        for pkg in self.custom_tap_packages.iter().take(24) {
            let key = (pkg.name.clone(), pkg.kind);
            if self.icon_cache.contains_key(&key) || self.icon_inflight.contains(&key) {
                continue;
            }
            if let Some(hp) = pkg.homepage.clone() {
                self.icon_inflight.insert(key);
                let name = pkg.name.clone();
                let kind = pkg.kind;
                tasks.push(Task::perform(
                    icons::fetch_and_cache_icon(name, kind, hp),
                    Message::IconFetched,
                ));
            }
        }
        Task::batch(tasks)
    }

    fn fetch_icon_for_package(&mut self, name: String, kind: PackageKind) -> Task<Message> {
        let key = (name.clone(), kind);
        if self.icon_cache.contains_key(&key) || self.icon_inflight.contains(&key) {
            return Task::none();
        }
        let homepage = self
            .resolve_selected()
            .and_then(|p| p.homepage)
            .or_else(|| {
                self.catalog.as_ref().and_then(|cat| {
                    cat.packages
                        .iter()
                        .find(|p| p.name == name && p.kind == kind)
                        .and_then(|p| p.homepage.clone())
                })
            });

        let Some(hp) = homepage else {
            return Task::none();
        };
        self.icon_inflight.insert(key);
        Task::perform(
            icons::fetch_and_cache_icon(name, kind, hp),
            Message::IconFetched,
        )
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

        let cmd_str = format!("brew {}", args.join(" "));
        self.jobs.insert(
            0,
            JobOutput {
                id: job_id,
                command: cmd_str.clone(),
                lines: vec![format!("$ {cmd_str}")],
                running: true,
                exit_code: None,
                started_at: Local::now().format("%H:%M:%S").to_string(),
                progress: 0.08,
                stage: "Starting...".to_string(),
            },
        );
        self.status_banner = Some(format!("Running: {cmd_str}"));
        self.tab = SidebarTab::Activity;

        Task::perform(
            async move {
                brew::run_brew_job(job_id, path, args, tx).await;
            },
            |_| Message::SelectTab(SidebarTab::Activity),
        )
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

    fn view_sidebar(&self) -> Element<'_, Message> {
        let dark = self.dark_mode;
        let c = theme::colors(dark);
        let outdated_count = self.installed.iter().filter(|p| p.outdated).count();
        let running_count = self.jobs.iter().filter(|j| j.running).count();

        let brand = row![
            svg(svg::Handle::from_memory(LOGO_SVG))
                .width(34)
                .height(34),
            column![
                row![
                    text("IcedBrew").size(18).color(c.text_primary),
                    container(
                        text(format!("v{}", updater::CURRENT_VERSION))
                            .size(10)
                            .color(c.text_muted)
                    )
                    .padding([2, 6])
                    .style(theme::badge_style(c.bg_card_hover)),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
                text(if self.env.installed {
                    "● Linuxbrew Ready"
                } else {
                    "● Brew Not Found"
                })
                .size(11)
                .color(if self.env.installed {
                    c.success
                } else {
                    c.danger
                }),
            ]
            .spacing(2),
        ]
        .spacing(10)
        .align_y(Alignment::Center);

        let nav_btn = |tab: SidebarTab, label: &'static str, badge: Option<(String, Color, Color)>| {
            let active = self.tab == tab;
            let mut r = row![text(label).size(14)].align_y(Alignment::Center);
            r = r.push(horizontal_space());
            if let Some((b_text, b_fg, b_bg)) = badge {
                r = r.push(
                    container(text(b_text).size(11).color(b_fg))
                        .padding([2, 7])
                        .style(theme::badge_style(b_bg)),
                );
            }
            button(r)
                .width(Length::Fill)
                .padding([9, 12])
                .style(theme::nav_button_style(dark, active))
                .on_press(Message::SelectTab(tab))
        };

        let updates_badge = if outdated_count > 0 {
            Some((outdated_count.to_string(), c.warning, c.warning_soft))
        } else {
            None
        };

        let activity_badge = if running_count > 0 {
            Some((format!("{running_count} live"), c.accent, c.accent_soft))
        } else {
            None
        };

        let library_badge = Some((
            self.installed.len().to_string(),
            c.text_muted,
            c.bg_card_hover,
        ));

        let mut col = Column::new()
            .spacing(6)
            .padding(16)
            .width(Length::Fixed(236.0))
            .push(brand)
            .push(horizontal_rule(1))
            .push(nav_btn(SidebarTab::Dashboard, "Dashboard", None))
            .push(nav_btn(SidebarTab::Discover, "Discover", None))
            .push(nav_btn(SidebarTab::Library, "Library", library_badge))
            .push(nav_btn(SidebarTab::Updates, "Updates", updates_badge))
            .push(nav_btn(SidebarTab::Activity, "Activity", activity_badge))
            .push(nav_btn(SidebarTab::Settings, "Settings", None))
            .push(vertical_space());

        if let Some(info) = &self.available_update {
            let mut upd_col = column![
                text(format!("Update {} ready", info.version))
                    .size(12)
                    .color(c.success),
            ]
            .spacing(6);

            if self.update_ready_to_restart {
                upd_col = upd_col.push(
                    button(text("Restart to Update").size(12))
                        .style(theme::accent_button_style(dark))
                        .width(Length::Fill)
                        .on_press(Message::RestartApp),
                );
            } else if self.updating_app {
                upd_col = upd_col.push(text("Downloading...").size(11).color(c.text_muted));
            } else {
                if self.appimage_path.is_some() && info.asset_url.is_some() {
                    upd_col = upd_col.push(
                        button(text("Update AppImage").size(12))
                            .style(theme::accent_button_style(dark))
                            .width(Length::Fill)
                            .on_press(Message::ApplyAppUpdate),
                    );
                }
                upd_col = upd_col.push(
                    button(text("View Release").size(12))
                        .style(theme::secondary_button_style(dark))
                        .width(Length::Fill)
                        .on_press(Message::OpenUrl(info.release_url.clone())),
                );
            }

            col = col.push(
                container(upd_col)
                    .padding(10)
                    .width(Length::Fill)
                    .style(theme::card_style(dark)),
            );
        }

        if let Some(running_job) = self.jobs.iter().find(|j| j.running) {
            col = col.push(
                container(
                    column![
                        text("Running Task").size(11).color(c.accent),
                        text(&running_job.command).size(11).color(c.text_primary),
                        self.view_progress_bar(running_job.progress, 6.0),
                        text(&running_job.stage).size(10).color(c.text_muted),
                        button(text("View Console →").size(11))
                            .style(theme::secondary_button_style(dark))
                            .width(Length::Fill)
                            .on_press(Message::SelectTab(SidebarTab::Activity)),
                    ]
                    .spacing(6),
                )
                .padding(10)
                .width(Length::Fill)
                .style(theme::card_style(dark)),
            );
        }

        if let Some(banner) = &self.status_banner {
            col = col.push(
                container(text(banner).size(11).color(c.text_muted))
                    .padding(10)
                    .width(Length::Fill)
                    .style(theme::card_style(dark)),
            );
        }

        container(col)
            .height(Length::Fill)
            .style(theme::sidebar_style(dark))
            .into()
    }

    fn view_dashboard(&self) -> Element<'_, Message> {
        let dark = self.dark_mode;
        let c = theme::colors(dark);

        let installed_formulae = self
            .installed
            .iter()
            .filter(|p| p.kind == PackageKind::Formula)
            .count();
        let installed_casks = self
            .installed
            .iter()
            .filter(|p| p.kind == PackageKind::Cask)
            .count();
        let outdated_count = self.installed.iter().filter(|p| p.outdated).count();

        let (linux_f, linux_c, total_f, total_c) = if let Some(cat) = &self.catalog {
            (
                cat.linux_formula_count,
                cat.linux_cask_count,
                cat.total_upstream_formulae,
                cat.total_upstream_casks,
            )
        } else {
            (0, 0, 0, 0)
        };

        let stat_card = |title: &'static str, value: String, subtitle: String, accent: Color| {
            container(
                column![
                    row![
                        text(title).size(12).color(c.text_muted),
                        horizontal_space(),
                        container(text(" ").size(8))
                            .width(8)
                            .height(8)
                            .style(theme::badge_style(accent)),
                    ]
                    .align_y(Alignment::Center),
                    text(value).size(28).color(c.text_primary),
                    text(subtitle).size(11).color(c.text_muted),
                ]
                .spacing(6),
            )
            .padding(16)
            .width(Length::Fill)
            .style(theme::card_style(dark))
        };

        let header = row![
            column![
                text("Dashboard").size(26).color(c.text_primary),
                text("Manage Linux-compatible Homebrew formulae and casks")
                    .size(13)
                    .color(c.text_muted),
            ]
            .spacing(4),
            horizontal_space(),
            row![
                button(text("Update Brew").size(13))
                    .style(theme::secondary_button_style(dark))
                    .padding([8, 14])
                    .on_press(Message::RunBrewUpdate),
                button(text("Upgrade All").size(13))
                    .style(theme::accent_button_style(dark))
                    .padding([8, 14])
                    .on_press(Message::RunUpgradeAll),
                button(text("Doctor").size(13))
                    .style(theme::secondary_button_style(dark))
                    .padding([8, 14])
                    .on_press(Message::RunDoctor),
                button(text("Cleanup").size(13))
                    .style(theme::secondary_button_style(dark))
                    .padding([8, 14])
                    .on_press(Message::RunCleanup),
                button(text("Export Brewfile").size(13))
                    .style(theme::secondary_button_style(dark))
                    .padding([8, 14])
                    .on_press(Message::ExportBrewfile),
            ]
            .spacing(8),
        ]
        .align_y(Alignment::Center);

        let stats_row = row![
            stat_card(
                "Installed Formulae",
                installed_formulae.to_string(),
                "CLI packages".into(),
                c.formula,
            ),
            stat_card(
                "Installed Casks",
                installed_casks.to_string(),
                "Linux casks".into(),
                c.cask,
            ),
            stat_card(
                "Updates Ready",
                outdated_count.to_string(),
                if outdated_count > 0 {
                    "Click Updates tab".into()
                } else {
                    "Everything current".into()
                },
                if outdated_count > 0 {
                    c.warning
                } else {
                    c.success
                },
            ),
            stat_card(
                "Linux Catalog",
                format!("{}", linux_f + linux_c),
                format!(
                    "{linux_f}/{total_f} formulae • {linux_c}/{total_c} casks"
                ),
                c.accent,
            ),
        ]
        .spacing(14);

        // Linux Casks Spotlight
        let mut cask_cards = Column::new().spacing(8);
        if let Some(cat) = &self.catalog {
            let installed_keys: HashSet<(String, PackageKind)> = self
                .installed
                .iter()
                .map(|p| (p.name.clone(), p.kind))
                .collect();

            let linux_casks: Vec<&Package> = cat
                .packages
                .iter()
                .filter(|p| p.kind == PackageKind::Cask && !p.deprecated && !p.disabled)
                .take(8)
                .collect();

            for pkg in linux_casks {
                let is_inst = installed_keys.contains(&(pkg.name.clone(), pkg.kind));
                cask_cards = cask_cards.push(self.view_package_row(pkg, is_inst));
            }
        }

        let env_card = container(
            column![
                text("Homebrew Environment").size(15).color(c.text_primary),
                row![
                    column![
                        text("Version").size(11).color(c.text_muted),
                        text(self.env.version.as_deref().unwrap_or("Not detected"))
                            .size(13)
                            .color(c.text_primary),
                    ]
                    .spacing(2)
                    .width(Length::Fill),
                    column![
                        text("Prefix").size(11).color(c.text_muted),
                        text(self.env.prefix.as_deref().unwrap_or("-"))
                            .size(13)
                            .color(c.text_primary),
                    ]
                    .spacing(2)
                    .width(Length::Fill),
                    column![
                        text("Binary Path").size(11).color(c.text_muted),
                        text(self.env.path_used.as_deref().unwrap_or("Not found"))
                            .size(13)
                            .color(c.text_primary),
                    ]
                    .spacing(2)
                    .width(Length::Fill),
                ]
                .spacing(16),
            ]
            .spacing(10),
        )
        .padding(16)
        .width(Length::Fill)
        .style(theme::card_style(dark));

        let mut dash_col = column![
            header,
            stats_row,
            env_card,
        ]
        .spacing(18);

        if !self.env.installed {
            dash_col = dash_col.push(
                container(
                    column![
                        text("Linuxbrew Not Detected").size(16).color(c.warning),
                        text("You can browse the offline Linux catalog, but installing or updating packages requires Homebrew on Linux.")
                            .size(13)
                            .color(c.text_muted),
                        container(
                            text("/bin/bash -c \"$(curl -fsSL https://raw.githubusercontent.com/Homebrew/install/HEAD/install.sh)\"")
                                .size(12)
                                .font(Font::MONOSPACE)
                                .color(Color::from_rgba(226.0 / 255.0, 232.0 / 255.0, 240.0 / 255.0, 1.0))
                        )
                        .padding(10)
                        .width(Length::Fill)
                        .style(theme::terminal_style(dark)),
                        button(text("Open brew.sh").size(12))
                            .style(theme::accent_button_style(dark))
                            .padding([7, 14])
                            .on_press(Message::OpenUrl("https://brew.sh".to_string())),
                    ]
                    .spacing(10),
                )
                .padding(16)
                .width(Length::Fill)
                .style(theme::card_style(dark)),
            );
        }

        dash_col = dash_col
            .push(
                row![
                    text("Linux Casks Spotlight").size(17).color(c.text_primary),
                    horizontal_space(),
                    button(text("Browse All Casks →").size(12))
                        .style(theme::secondary_button_style(dark))
                        .padding([6, 12])
                        .on_press(Message::BrowseLinuxCasks)
                ]
                .align_y(Alignment::Center),
            )
            .push(cask_cards)
            .padding(Padding {
                top: 0.0,
                right: 12.0,
                bottom: 8.0,
                left: 0.0,
            });

        scrollable(dash_col)
            .direction(theme::thin_scrollbar())
            .style(theme::scrollbar_style(dark))
            .into()
    }

    fn view_discover(&self) -> Element<'_, Message> {
        let dark = self.dark_mode;
        let c = theme::colors(dark);

        let (all_cnt, f_cnt, c_cnt) = if let Some(cat) = &self.catalog {
            (
                cat.linux_formula_count + cat.linux_cask_count,
                cat.linux_formula_count,
                cat.linux_cask_count,
            )
        } else {
            (0, 0, 0)
        };

        let kind_tabs = row![
            button(text(format!("All ({all_cnt})")).size(12))
                .padding([6, 12])
                .style(theme::pill_tab_style(dark, self.kind_filter == KindFilter::All))
                .on_press(Message::KindFilterChanged(KindFilter::All)),
            button(text(format!("Formulae ({f_cnt})")).size(12))
                .padding([6, 12])
                .style(theme::pill_tab_style(
                    dark,
                    self.kind_filter == KindFilter::Formulae
                ))
                .on_press(Message::KindFilterChanged(KindFilter::Formulae)),
            button(text(format!("Casks ({c_cnt})")).size(12))
                .padding([6, 12])
                .style(theme::pill_tab_style(dark, self.kind_filter == KindFilter::Casks))
                .on_press(Message::KindFilterChanged(KindFilter::Casks)),
        ]
        .spacing(6);

        let mut header = column![
            row![
                column![
                    text("Discover Linux Packages").size(26).color(c.text_primary),
                    text("Only formulae with Linux bottles and Linux-compatible casks are shown")
                        .size(12)
                        .color(c.text_muted),
                ]
                .spacing(3),
                horizontal_space(),
                button(text("Refresh Catalog").size(13))
                    .style(theme::secondary_button_style(dark))
                    .padding([8, 14])
                    .on_press(Message::RefreshCatalog),
            ]
            .align_y(Alignment::Center),
            {
                let mut search_row = row![
                    text_input("Search Linux formulae & casks...", &self.search_query)
                        .id(text_input::Id::new(SEARCH_INPUT_ID))
                        .on_input(Message::SearchChanged)
                        .style(theme::text_input_style(dark))
                        .padding(10)
                        .width(Length::Fill),
                ]
                .spacing(8)
                .align_y(Alignment::Center);
                if !self.search_query.is_empty() {
                    search_row = search_row.push(
                        button(text("Clear").size(12))
                            .style(theme::secondary_button_style(dark))
                            .padding([10, 12])
                            .on_press(Message::SearchChanged(String::new())),
                    );
                }
                search_row.push(
                    pick_list(
                        [
                            LinuxArchFilter::Auto,
                            LinuxArchFilter::X86_64,
                            LinuxArchFilter::Arm64,
                            LinuxArchFilter::AllLinux,
                        ],
                        Some(self.arch_filter),
                        Message::ArchFilterChanged,
                    )
                    .style(theme::pick_list_style(dark))
                    .menu_style(theme::menu_style(dark))
                    .padding(10),
                )
            },
            row![
                kind_tabs,
                horizontal_space(),
                checkbox("Hide deprecated/disabled", self.hide_deprecated)
                    .style(theme::checkbox_style(dark))
                    .on_toggle(Message::ToggleHideDeprecated),
            ]
            .align_y(Alignment::Center),
        ]
        .spacing(12);

        if self.catalog_loading {
            return header
                .push(text("Loading Linux catalog...").size(15).color(c.text_muted))
                .into();
        }
        if let Some(err) = &self.catalog_error {
            return header
                .push(text(format!("Catalog error: {err}")).color(c.danger))
                .into();
        }
        let Some(cat) = &self.catalog else {
            return header.into();
        };

        let q = self.search_query.trim().to_lowercase();
        let installed_keys: HashSet<(String, PackageKind)> = self
            .installed
            .iter()
            .map(|p| (p.name.clone(), p.kind))
            .collect();

        let filtered: Vec<&Package> = self
            .custom_tap_packages
            .iter()
            .chain(cat.packages.iter())
            .filter(|p| self.kind_filter.matches(p.kind))
            .filter(|p| self.arch_filter.matches(&p.linux_arches))
            .filter(|p| !self.hide_deprecated || (!p.deprecated && !p.disabled))
            .filter(|p| {
                if q.is_empty() {
                    true
                } else {
                    p.name.to_lowercase().contains(&q)
                        || p.full_name.to_lowercase().contains(&q)
                        || p.display_name.to_lowercase().contains(&q)
                        || p.tap.to_lowercase().contains(&q)
                        || p.description
                            .as_deref()
                            .map(|d| d.to_lowercase().contains(&q))
                            .unwrap_or(false)
                }
            })
            .collect();

        let total_matches = filtered.len();
        let custom_note = if self.custom_tap_packages.is_empty() {
            String::new()
        } else {
            format!(" (includes {} from custom taps)", self.custom_tap_packages.len())
        };
        header = header.push(
            text(format!(
                "Showing {} of {} matching Linux packages{custom_note}",
                total_matches.min(self.discover_limit),
                total_matches
            ))
            .size(12)
            .color(c.text_muted),
        );

        if !self.untrusted_taps.is_empty() {
            let mut trust_list = Column::new().spacing(6);
            let mut sorted_taps: Vec<&String> = self.untrusted_taps.iter().collect();
            sorted_taps.sort();
            for tap in sorted_taps {
                trust_list = trust_list.push(
                    row![
                        text(format!(
                            "Tap '{tap}' is untrusted by Homebrew for casks. Trust it to load full info & install:"
                        ))
                        .size(12)
                        .color(c.warning)
                        .width(Length::Fill),
                        button(text(format!("Trust {tap}")).size(12))
                            .style(theme::accent_button_style(dark))
                            .padding([6, 12])
                            .on_press(Message::TrustTap(tap.clone())),
                    ]
                    .spacing(10)
                    .align_y(Alignment::Center),
                );
            }
            header = header.push(
                container(trust_list)
                    .padding(12)
                    .width(Length::Fill)
                    .style(theme::card_style(dark)),
            );
        }

        let mut list_col = Column::new().spacing(8);
        for pkg in filtered.iter().take(self.discover_limit) {
            let is_inst = installed_keys.contains(&(pkg.name.clone(), pkg.kind));
            list_col = list_col.push(self.view_package_row(pkg, is_inst));
        }

        if total_matches > self.discover_limit {
            list_col = list_col.push(
                button(text(format!(
                    "Load more (+{} remaining)",
                    total_matches - self.discover_limit
                )))
                .style(theme::secondary_button_style(dark))
                .padding([10, 16])
                .on_press(Message::ShowMoreDiscover),
            );
        }

        column![
            header,
            scrollable(list_col.padding(Padding {
                top: 0.0,
                right: 12.0,
                bottom: 8.0,
                left: 0.0,
            }))
            .direction(theme::thin_scrollbar())
            .style(theme::scrollbar_style(dark))
            .height(Length::Fill)
        ]
        .spacing(12)
        .into()
    }

    fn view_library(&self) -> Element<'_, Message> {
        let dark = self.dark_mode;
        let c = theme::colors(dark);
        let q = self.search_query.trim().to_lowercase();

        let filtered: Vec<&Package> = self
            .installed
            .iter()
            .filter(|p| self.kind_filter.matches(p.kind))
            .filter(|p| match self.library_scope {
                LibraryScope::All => true,
                LibraryScope::Requested => p.installed_on_request,
                LibraryScope::Dependencies => p.installed_as_dependency,
            })
            .filter(|p| {
                if q.is_empty() {
                    true
                } else {
                    p.name.to_lowercase().contains(&q)
                        || p.description
                            .as_deref()
                            .map(|d| d.to_lowercase().contains(&q))
                            .unwrap_or(false)
                }
            })
            .collect();

        let scope_tabs = row![
            button(text(LibraryScope::All.label()).size(12))
                .padding([6, 12])
                .style(theme::pill_tab_style(
                    dark,
                    self.library_scope == LibraryScope::All
                ))
                .on_press(Message::LibraryScopeChanged(LibraryScope::All)),
            button(text(LibraryScope::Requested.label()).size(12))
                .padding([6, 12])
                .style(theme::pill_tab_style(
                    dark,
                    self.library_scope == LibraryScope::Requested
                ))
                .on_press(Message::LibraryScopeChanged(LibraryScope::Requested)),
            button(text(LibraryScope::Dependencies.label()).size(12))
                .padding([6, 12])
                .style(theme::pill_tab_style(
                    dark,
                    self.library_scope == LibraryScope::Dependencies
                ))
                .on_press(Message::LibraryScopeChanged(LibraryScope::Dependencies)),
        ]
        .spacing(6);

        let header = column![
            row![
                column![
                    text("Installed Library").size(26).color(c.text_primary),
                    text(format!("{} packages installed locally", self.installed.len()))
                        .size(12)
                        .color(c.text_muted),
                ]
                .spacing(3),
                horizontal_space(),
                button(text("Refresh").size(13))
                    .style(theme::secondary_button_style(dark))
                    .padding([8, 14])
                    .on_press(Message::RefreshInstalled),
            ]
            .align_y(Alignment::Center),
            {
                let mut search_row = row![
                    text_input("Filter installed packages...", &self.search_query)
                        .id(text_input::Id::new(SEARCH_INPUT_ID))
                        .on_input(Message::SearchChanged)
                        .style(theme::text_input_style(dark))
                        .padding(10)
                        .width(Length::Fill),
                ]
                .spacing(8)
                .align_y(Alignment::Center);
                if !self.search_query.is_empty() {
                    search_row = search_row.push(
                        button(text("Clear").size(12))
                            .style(theme::secondary_button_style(dark))
                            .padding([10, 12])
                            .on_press(Message::SearchChanged(String::new())),
                    );
                }
                search_row.push(
                    pick_list(
                        [KindFilter::All, KindFilter::Formulae, KindFilter::Casks],
                        Some(self.kind_filter),
                        Message::KindFilterChanged,
                    )
                    .style(theme::pick_list_style(dark))
                    .menu_style(theme::menu_style(dark))
                    .padding(10),
                )
            },
            scope_tabs,
        ]
        .spacing(12);

        if self.installed_loading {
            return column![
                header,
                text("Querying `brew info --json=v2 --installed`...")
                    .size(14)
                    .color(c.text_muted)
            ]
            .spacing(12)
            .into();
        }
        if let Some(err) = &self.installed_error {
            return column![header, text(format!("Error: {err}")).color(c.danger)]
                .spacing(12)
                .into();
        }

        let mut list_col = Column::new().spacing(8);
        if filtered.is_empty() {
            list_col = list_col.push(
                container(text("No installed packages match this filter.").color(c.text_muted))
                    .padding(20)
                    .width(Length::Fill)
                    .style(theme::card_style(dark)),
            );
        } else {
            for pkg in filtered {
                list_col = list_col.push(self.view_package_row(pkg, true));
            }
        }

        column![
            header,
            scrollable(list_col.padding(Padding {
                top: 0.0,
                right: 12.0,
                bottom: 8.0,
                left: 0.0,
            }))
            .direction(theme::thin_scrollbar())
            .style(theme::scrollbar_style(dark))
            .height(Length::Fill)
        ]
        .spacing(12)
        .into()
    }

    fn view_updates(&self) -> Element<'_, Message> {
        let dark = self.dark_mode;
        let c = theme::colors(dark);
        let outdated: Vec<&Package> = self.installed.iter().filter(|p| p.outdated).collect();

        let header = row![
            column![
                text(format!("Available Updates ({})", outdated.len()))
                    .size(26)
                    .color(c.text_primary),
                text("Upgrade outdated formulae and casks")
                    .size(12)
                    .color(c.text_muted),
            ]
            .spacing(3),
            horizontal_space(),
            checkbox("Greedy (casks)", self.greedy_upgrade)
                .style(theme::checkbox_style(dark))
                .on_toggle(Message::ToggleGreedyUpgrade),
            button(text("Check Updates").size(13))
                .style(theme::secondary_button_style(dark))
                .padding([8, 14])
                .on_press(Message::RunBrewUpdate),
            button(text("Upgrade All").size(13))
                .style(theme::accent_button_style(dark))
                .padding([8, 14])
                .on_press(Message::RunUpgradeAll),
        ]
        .spacing(10)
        .align_y(Alignment::Center);

        let mut list_col = Column::new().spacing(8);
        if outdated.is_empty() {
            list_col = list_col.push(
                container(
                    text("All installed packages are up to date!")
                        .size(15)
                        .color(c.success),
                )
                .padding(20)
                .width(Length::Fill)
                .style(theme::card_style(dark)),
            );
        } else {
            for pkg in outdated {
                list_col = list_col.push(
                    container(
                        row![
                            column![
                                text(&pkg.display_name).size(15).color(c.text_primary),
                                text(format!(
                                    "{}  →  {}",
                                    pkg.installed_version.as_deref().unwrap_or("?"),
                                    pkg.stable_version.as_deref().unwrap_or("latest")
                                ))
                                .size(12)
                                .color(c.warning),
                            ]
                            .spacing(4)
                            .width(Length::Fill),
                            button(text("Upgrade").size(12))
                                .style(theme::accent_button_style(dark))
                                .padding([6, 14])
                                .on_press(Message::UpgradePackage(pkg.name.clone(), pkg.kind)),
                        ]
                        .align_y(Alignment::Center),
                    )
                    .padding(14)
                    .style(theme::card_style(dark)),
                );
            }
        }

        column![
            header,
            scrollable(list_col)
                .direction(theme::thin_scrollbar())
                .style(theme::scrollbar_style(dark))
                .height(Length::Fill)
        ]
        .spacing(14)
        .into()
    }

    fn view_activity(&self) -> Element<'_, Message> {
        let dark = self.dark_mode;
        let c = theme::colors(dark);

        let header = row![
            column![
                text("Activity Console").size(26).color(c.text_primary),
                text("Live streaming output from Homebrew commands")
                    .size(12)
                    .color(c.text_muted),
            ]
            .spacing(3),
            horizontal_space(),
            button(text("Clear Completed").size(12))
                .style(theme::secondary_button_style(dark))
                .padding([7, 12])
                .on_press(Message::ClearCompletedJobs),
        ]
        .align_y(Alignment::Center);

        let mut col = Column::new().spacing(12);

        if self.jobs.is_empty() {
            col = col.push(
                container(
                    text("No brew jobs run yet in this session.")
                        .size(14)
                        .color(c.text_muted),
                )
                .padding(20)
                .width(Length::Fill)
                .style(theme::card_style(dark)),
            );
        } else {
            for job in &self.jobs {
                let (status_str, s_fg, s_bg) = if job.running {
                    ("Running...".to_string(), c.accent, c.accent_soft)
                } else if job.exit_code == Some(0) {
                    ("Success".to_string(), c.success, c.success_soft)
                } else {
                    (
                        format!("Exit {}", job.exit_code.unwrap_or(-1)),
                        c.danger,
                        c.danger_soft,
                    )
                };
                let log_text = job.lines.join("\n");
                col = col.push(
                    container(
                        column![
                            row![
                                text(format!("#{}  {}", job.id, job.command))
                                    .size(14)
                                    .font(Font::MONOSPACE)
                                    .color(c.text_primary),
                                horizontal_space(),
                                text(&job.started_at).size(12).color(c.text_muted),
                                container(text(status_str).size(11).color(s_fg))
                                    .padding([2, 8])
                                    .style(theme::badge_style(s_bg)),
                            ]
                            .spacing(8)
                            .align_y(Alignment::Center),
                            row![
                                container(self.view_progress_bar(job.progress, 8.0))
                                    .width(Length::Fill),
                                text(&job.stage).size(11).color(c.text_muted),
                            ]
                            .spacing(10)
                            .align_y(Alignment::Center),
                            container(
                                text(log_text)
                                    .size(12)
                                    .font(Font::MONOSPACE)
                                    .color(theme::rgb8(226, 232, 240))
                            )
                            .padding(12)
                            .width(Length::Fill)
                            .style(theme::terminal_style(dark)),
                        ]
                        .spacing(10),
                    )
                    .padding(14)
                    .width(Length::Fill)
                    .style(theme::card_style(dark)),
                );
            }
        }

        column![
            header,
            scrollable(col)
                .direction(theme::thin_scrollbar())
                .style(theme::scrollbar_style(dark))
                .height(Length::Fill)
        ]
        .spacing(14)
        .into()
    }

    fn view_settings(&self) -> Element<'_, Message> {
        let dark = self.dark_mode;
        let c = theme::colors(dark);

        let catalog_info = if let Some(cat) = &self.catalog {
            format!(
                "Source: {} | Snapshot: {} | {} Linux formulae, {} Linux casks",
                cat.source_label, cat.as_of, cat.linux_formula_count, cat.linux_cask_count
            )
        } else {
            "Catalog not loaded".to_string()
        };

        let appimage_mode = if let Some(p) = &self.appimage_path {
            format!("AppImage (writable): {}", p.display())
        } else if std::env::var_os("APPIMAGE").is_some() {
            "AppImage (read-only location — use View Release or Gear Lever)".to_string()
        } else {
            "Native binary (in-place AppImage update disabled)".to_string()
        };

        let mut upd_actions = Row::new().spacing(10);
        if self.checking_update {
            upd_actions = upd_actions.push(text("Checking...").size(13).color(c.text_muted));
        } else {
            upd_actions = upd_actions.push(
                button(text("Check for Updates").size(13))
                    .style(theme::secondary_button_style(dark))
                    .padding([8, 14])
                    .on_press(Message::CheckForUpdate),
            );
        }
        if self.update_ready_to_restart {
            upd_actions = upd_actions.push(
                button(text("Restart to Update").size(13))
                    .style(theme::accent_button_style(dark))
                    .padding([8, 14])
                    .on_press(Message::RestartApp),
            );
        } else if let Some(info) = &self.available_update {
            if !self.updating_app && self.appimage_path.is_some() && info.asset_url.is_some() {
                upd_actions = upd_actions.push(
                    button(text(format!("Update to {}", info.version)).size(13))
                        .style(theme::accent_button_style(dark))
                        .padding([8, 14])
                        .on_press(Message::ApplyAppUpdate),
                );
            }
            upd_actions = upd_actions.push(
                button(text("View Release").size(13))
                    .style(theme::secondary_button_style(dark))
                    .padding([8, 14])
                    .on_press(Message::OpenUrl(info.release_url.clone())),
            );
        }

        scrollable(
            column![
                text("Settings").size(26).color(c.text_primary),
                container(
                    column![
                        text("App Updates").size(16).color(c.text_primary),
                        text(format!("Current version: {}", updater::CURRENT_VERSION))
                            .size(13)
                            .color(c.text_primary),
                        text(appimage_mode).size(12).color(c.text_muted),
                        text(
                            self.update_status
                                .as_deref()
                                .unwrap_or("Checks GitHub Releases for newer X.X.X versions")
                        )
                        .size(12)
                        .color(c.text_muted),
                        upd_actions,
                    ]
                    .spacing(8)
                )
                .padding(16)
                .width(Length::Fill)
                .style(theme::card_style(dark)),
                container(
                    column![
                        text("Appearance").size(16).color(c.text_primary),
                        checkbox("Dark Mode", self.dark_mode)
                            .style(theme::checkbox_style(dark))
                            .on_toggle(Message::ToggleDarkMode),
                    ]
                    .spacing(8)
                )
                .padding(16)
                .width(Length::Fill)
                .style(theme::card_style(dark)),
                container(
                    column![
                        text("Linux Catalog").size(16).color(c.text_primary),
                        text(catalog_info).size(13).color(c.text_muted),
                        checkbox(
                            "Auto-refresh catalog on startup if older than 24h",
                            self.auto_refresh_catalog
                        )
                        .style(theme::checkbox_style(dark))
                        .on_toggle(Message::ToggleAutoRefreshCatalog),
                        button(text("Refresh Catalog from formulae.brew.sh").size(13))
                            .style(theme::secondary_button_style(dark))
                            .padding([8, 14])
                            .on_press(Message::RefreshCatalog),
                    ]
                    .spacing(8)
                )
                .padding(16)
                .width(Length::Fill)
                .style(theme::card_style(dark)),
                container(
                    column![
                        text("Maintenance & Taps").size(16).color(c.text_primary),
                        row![
                            button(text("Preview Cleanup Space").size(12))
                                .style(theme::secondary_button_style(dark))
                                .padding([7, 12])
                                .on_press(Message::CheckCleanupPreview),
                            button(text("Run Cleanup").size(12))
                                .style(theme::secondary_button_style(dark))
                                .padding([7, 12])
                                .on_press(Message::RunCleanup),
                            button(text("Export ~/Brewfile").size(12))
                                .style(theme::secondary_button_style(dark))
                                .padding([7, 12])
                                .on_press(Message::ExportBrewfile),
                        ]
                        .spacing(8),
                        text(
                            self.cleanup_preview
                                .as_deref()
                                .unwrap_or("Click Preview Cleanup Space to check reclaimable cache size")
                        )
                        .size(12)
                        .color(c.text_muted),
                        horizontal_rule(1),
                        text(format!("Active Taps ({})", self.taps.len()))
                            .size(14)
                            .color(c.text_primary),
                        row![
                            text_input("user/repo (e.g. homebrew/cask-fonts)", &self.tap_input)
                                .on_input(Message::TapInputChanged)
                                .style(theme::text_input_style(dark))
                                .padding(8)
                                .width(Length::Fill),
                            button(text("Add Tap").size(12))
                                .style(theme::accent_button_style(dark))
                                .padding([8, 14])
                                .on_press(Message::AddTap),
                        ]
                        .spacing(8),
                        {
                            let mut taps_col = Column::new().spacing(6);
                            for tap in &self.taps {
                                let is_untrusted = self.untrusted_taps.contains(tap);
                                let mut tap_row = row![
                                    text(tap.clone()).size(12).color(c.text_primary).width(Length::Fill),
                                ]
                                .spacing(6)
                                .align_y(Alignment::Center);
                                if is_untrusted {
                                    tap_row = tap_row.push(
                                        container(text("Untrusted").size(10).color(c.warning))
                                            .padding([2, 6])
                                            .style(theme::badge_style(c.warning_soft)),
                                    );
                                    tap_row = tap_row.push(
                                        button(text("Trust").size(11))
                                            .style(theme::accent_button_style(dark))
                                            .padding([4, 10])
                                            .on_press(Message::TrustTap(tap.clone())),
                                    );
                                }
                                tap_row = tap_row.push(
                                    button(text("Untap").size(11))
                                        .style(theme::secondary_button_style(dark))
                                        .padding([4, 10])
                                        .on_press(Message::RemoveTap(tap.clone())),
                                );
                                taps_col = taps_col.push(tap_row);
                            }
                            taps_col
                        },
                    ]
                    .spacing(10)
                )
                .padding(16)
                .width(Length::Fill)
                .style(theme::card_style(dark)),
                container(
                    column![
                        text("Custom Brew Binary Path (Optional)")
                            .size(16)
                            .color(c.text_primary),
                        row![
                            text_input("/home/linuxbrew/.linuxbrew/bin/brew", &self.custom_brew_path)
                                .on_input(Message::CustomBrewPathChanged)
                                .style(theme::text_input_style(dark))
                                .padding(10)
                                .width(Length::Fill),
                            button(text("Apply").size(13))
                                .style(theme::accent_button_style(dark))
                                .padding([10, 16])
                                .on_press(Message::ApplyCustomBrewPath),
                        ]
                        .spacing(10),
                    ]
                    .spacing(8)
                )
                .padding(16)
                .width(Length::Fill)
                .style(theme::card_style(dark)),
            ]
            .spacing(14),
        )
        .direction(theme::thin_scrollbar())
        .style(theme::scrollbar_style(dark))
        .into()
    }

    fn view_package_row<'a>(&self, pkg: &'a Package, is_installed: bool) -> Element<'a, Message> {
        let dark = self.dark_mode;
        let c = theme::colors(dark);

        let is_selected = self
            .selected_package
            .as_ref()
            .map(|(n, k)| n == &pkg.name && k == &pkg.kind)
            .unwrap_or(false);

        let (glyph, kind_fg, kind_bg) = if pkg.kind == PackageKind::Cask {
            ("C", c.cask, c.cask_soft)
        } else {
            ("F", c.formula, c.formula_soft)
        };

        let icon_box: Element<'a, Message> =
            if let Some(handle) = self.icon_cache.get(&(pkg.name.clone(), pkg.kind)) {
                container(image(handle.clone()).width(28).height(28))
                    .width(34)
                    .height(34)
                    .align_x(Alignment::Center)
                    .align_y(Alignment::Center)
                    .style(theme::badge_style(kind_bg))
                    .into()
            } else {
                container(text(glyph).size(14).color(kind_fg))
                    .width(34)
                    .height(34)
                    .align_x(Alignment::Center)
                    .align_y(Alignment::Center)
                    .style(theme::badge_style(kind_bg))
                    .into()
            };

        let is_custom_tap = pkg.tap != "homebrew/core" && pkg.tap != "homebrew/cask";
        let mut badges = row![
            container(text(pkg.kind.label()).size(11).color(kind_fg))
                .padding([2, 7])
                .style(theme::badge_style(kind_bg)),
            container(text(&pkg.tap).size(11).color(if is_custom_tap {
                c.accent
            } else {
                c.text_muted
            }))
            .padding([2, 7])
            .style(theme::badge_style(if is_custom_tap {
                c.accent_soft
            } else {
                c.bg_card_hover
            })),
        ]
        .spacing(6);

        if is_installed {
            badges = badges.push(
                container(text("Installed").size(11).color(c.success))
                    .padding([2, 7])
                    .style(theme::badge_style(c.success_soft)),
            );
        }
        if pkg.outdated {
            badges = badges.push(
                container(text("Outdated").size(11).color(c.warning))
                    .padding([2, 7])
                    .style(theme::badge_style(c.warning_soft)),
            );
        }
        if pkg.pinned {
            badges = badges.push(
                container(text("Pinned").size(11).color(c.text_muted))
                    .padding([2, 7])
                    .style(theme::badge_style(c.bg_card_hover)),
            );
        }
        if pkg.deprecated || pkg.disabled {
            badges = badges.push(
                container(
                    text(if pkg.disabled {
                        "Disabled"
                    } else {
                        "Deprecated"
                    })
                    .size(11)
                    .color(c.danger),
                )
                .padding([2, 7])
                .style(theme::badge_style(c.danger_soft)),
            );
        }

        let desc = pkg.description.as_deref().unwrap_or("");
        let version = pkg
            .installed_version
            .as_deref()
            .or(pkg.stable_version.as_deref())
            .unwrap_or("");

        let mut right_col = row![
            container(text(version).size(11).color(c.text_muted))
                .padding([3, 8])
                .style(theme::badge_style(c.bg_card_hover)),
        ]
        .spacing(8)
        .align_y(Alignment::Center);

        if pkg.outdated {
            right_col = right_col.push(
                button(text("Upgrade").size(11))
                    .style(theme::accent_button_style(dark))
                    .padding([5, 10])
                    .on_press(Message::UpgradePackage(pkg.name.clone(), pkg.kind)),
            );
        } else if !is_installed {
            let install_target = if pkg.tap != "homebrew/core" && pkg.tap != "homebrew/cask" {
                pkg.full_name.clone()
            } else {
                pkg.name.clone()
            };
            right_col = right_col.push(
                button(text("Install").size(11))
                    .style(theme::secondary_button_style(dark))
                    .padding([5, 10])
                    .on_press(Message::InstallPackage(install_target, pkg.kind)),
            );
        }

        let content = row![
            icon_box,
            column![
                row![text(&pkg.display_name).size(15).color(c.text_primary), badges]
                    .spacing(8)
                    .align_y(Alignment::Center),
                text(desc).size(12).color(c.text_muted),
            ]
            .spacing(4)
            .width(Length::Fill),
            right_col,
        ]
        .align_y(Alignment::Center)
        .spacing(12);

        button(
            container(content)
                .padding([12, 14])
                .width(Length::Fill)
                .style(theme::row_card_style(dark, is_selected)),
        )
        .padding(0)
        .width(Length::Fill)
        .style(button::text)
        .on_press(Message::SelectPackage(pkg.full_name.clone(), pkg.kind))
        .into()
    }

    fn view_detail_pane(&self, pkg: Package) -> Element<'_, Message> {
        let dark = self.dark_mode;
        let c = theme::colors(dark);

        let installed = self
            .installed_map()
            .get(&(pkg.name.clone(), pkg.kind))
            .copied();

        let is_installed = installed.is_some();
        let is_outdated = installed.map(|p| p.outdated).unwrap_or(false);
        let is_pinned = installed.map(|p| p.pinned).unwrap_or(false);

        let confirming_uninstall = self
            .confirm_uninstall
            .as_ref()
            .map(|(n, k)| n == &pkg.name && k == &pkg.kind)
            .unwrap_or(false);

        let mut actions = Row::new().spacing(8);
        let mut uninstall_confirm_card: Option<Element<'_, Message>> = None;
        if is_installed {
            if confirming_uninstall {
                let mut confirm_col = column![
                    text(format!("Uninstall {}?", pkg.display_name))
                        .size(13)
                        .color(c.danger),
                ]
                .spacing(8);
                if pkg.kind == PackageKind::Cask {
                    confirm_col = confirm_col.push(
                        checkbox("Include --zap (remove leftover files)", self.uninstall_zap)
                            .style(theme::checkbox_style(dark))
                            .on_toggle(Message::ToggleUninstallZap),
                    );
                }
                confirm_col = confirm_col.push(
                    row![
                        button(text("Confirm Uninstall").size(12))
                            .style(button::danger)
                            .padding([7, 12])
                            .on_press(Message::UninstallPackage(pkg.name.clone(), pkg.kind)),
                        button(text("Cancel").size(12))
                            .style(theme::secondary_button_style(dark))
                            .padding([7, 12])
                            .on_press(Message::CancelUninstall),
                    ]
                    .spacing(8),
                );
                uninstall_confirm_card = Some(
                    container(confirm_col)
                        .padding(12)
                        .width(Length::Fill)
                        .style(theme::card_style(dark))
                        .into(),
                );
            } else {
                if is_outdated {
                    actions = actions.push(
                        button(text("Upgrade").size(13))
                            .style(theme::accent_button_style(dark))
                            .padding([8, 14])
                            .on_press(Message::UpgradePackage(pkg.name.clone(), pkg.kind)),
                    );
                }
                if pkg.kind == PackageKind::Formula {
                    actions = actions.push(
                        button(text(if is_pinned { "Unpin" } else { "Pin" }).size(13))
                            .style(theme::secondary_button_style(dark))
                            .padding([8, 14])
                            .on_press(Message::PinPackage(
                                pkg.name.clone(),
                                pkg.kind,
                                !is_pinned,
                            )),
                    );
                }
                let target_name = if pkg.tap != "homebrew/core" && pkg.tap != "homebrew/cask" {
                    pkg.full_name.clone()
                } else {
                    pkg.name.clone()
                };
                actions = actions.push(
                    button(text("Reinstall").size(13))
                        .style(theme::secondary_button_style(dark))
                        .padding([8, 14])
                        .on_press(Message::ReinstallPackage(target_name, pkg.kind)),
                );
                actions = actions.push(
                    button(text("Uninstall").size(13))
                        .style(button::danger)
                        .padding([8, 14])
                        .on_press(Message::RequestUninstall(pkg.name.clone(), pkg.kind)),
                );
            }
        } else if pkg.kind == PackageKind::Cask && self.untrusted_taps.contains(&pkg.tap) {
            actions = actions.push(
                button(text(format!("Trust {} to Install", pkg.tap)).size(13))
                    .style(theme::accent_button_style(dark))
                    .padding([8, 14])
                    .on_press(Message::TrustTap(pkg.tap.clone())),
            );
        } else {
            let install_target = if pkg.tap != "homebrew/core" && pkg.tap != "homebrew/cask" {
                pkg.full_name.clone()
            } else {
                pkg.name.clone()
            };
            actions = actions.push(
                button(text("Install").size(13))
                    .style(theme::accent_button_style(dark))
                    .padding([8, 14])
                    .on_press(Message::InstallPackage(install_target, pkg.kind)),
            );
        }

        let is_official_tap = pkg.tap == "homebrew/core" || pkg.tap == "homebrew/cask";
        let brew_web_url = match pkg.kind {
            PackageKind::Formula => format!("https://formulae.brew.sh/formula/{}", pkg.name),
            PackageKind::Cask => format!("https://formulae.brew.sh/cask/{}", pkg.name),
        };

        let mut links_row = Row::new().spacing(6);
        if let Some(hp) = &pkg.homepage {
            links_row = links_row.push(
                button(text("Homepage ↗").size(11))
                    .style(theme::secondary_button_style(dark))
                    .padding([5, 10])
                    .on_press(Message::OpenUrl(hp.clone())),
            );
        }
        if let Some(src) = &pkg.source_url {
            links_row = links_row.push(
                button(text("Brew Source (.rb) ↗").size(11))
                    .style(theme::secondary_button_style(dark))
                    .padding([5, 10])
                    .on_press(Message::OpenUrl(src.clone())),
            );
        }
        if is_official_tap {
            links_row = links_row.push(
                button(text("formulae.brew.sh ↗").size(11))
                    .style(theme::secondary_button_style(dark))
                    .padding([5, 10])
                    .on_press(Message::OpenUrl(brew_web_url)),
            );
        }

        let (kind_fg, kind_bg) = if pkg.kind == PackageKind::Cask {
            (c.cask, c.cask_soft)
        } else {
            (c.formula, c.formula_soft)
        };

        let mut arch_row = Row::new().spacing(6);
        if pkg.linux_arches.is_empty() {
            arch_row = arch_row.push(
                container(text("local").size(11).color(c.text_muted))
                    .padding([2, 7])
                    .style(theme::badge_style(c.bg_card_hover)),
            );
        } else {
            for a in &pkg.linux_arches {
                arch_row = arch_row.push(
                    container(text(a.clone()).size(11).color(c.formula))
                        .padding([2, 7])
                        .style(theme::badge_style(c.formula_soft)),
                );
            }
        }

        let detail_icon: Element<'_, Message> =
            if let Some(handle) = self.icon_cache.get(&(pkg.name.clone(), pkg.kind)) {
                container(image(handle.clone()).width(34).height(34))
                    .width(42)
                    .height(42)
                    .align_x(Alignment::Center)
                    .align_y(Alignment::Center)
                    .style(theme::badge_style(kind_bg))
                    .into()
            } else {
                let glyph = if pkg.kind == PackageKind::Cask { "C" } else { "F" };
                container(text(glyph).size(18).color(kind_fg))
                    .width(42)
                    .height(42)
                    .align_x(Alignment::Center)
                    .align_y(Alignment::Center)
                    .style(theme::badge_style(kind_bg))
                    .into()
            };

        let mut col = Column::new()
            .spacing(12)
            .push(
                row![
                    detail_icon,
                    column![
                        text(pkg.display_name.clone()).size(20).color(c.text_primary),
                        row![
                            container(text(pkg.kind.label()).size(11).color(kind_fg))
                                .padding([2, 7])
                                .style(theme::badge_style(kind_bg)),
                            text(pkg.tap.clone()).size(12).color(c.text_muted),
                        ]
                        .spacing(8)
                        .align_y(Alignment::Center),
                    ]
                    .spacing(4)
                    .width(Length::Fill),
                    button(
                        text("Close")
                            .size(12)
                            .wrapping(text::Wrapping::None)
                    )
                    .style(theme::secondary_button_style(dark))
                    .padding([5, 10])
                    .on_press(Message::CloseDetail),
                ]
                .spacing(10)
                .align_y(Alignment::Start),
            )
            .push(actions);
        if let Some(confirm_card) = uninstall_confirm_card {
            col = col.push(confirm_card);
        }
        col = col
            .push(links_row)
            .push(horizontal_rule(1));

        if let Some(active_job) = self.jobs.iter().find(|j| {
            j.running && (j.command.contains(&pkg.name) || j.command.contains(&pkg.full_name))
        }) {
            col = col.push(
                container(
                    column![
                        text(&active_job.stage).size(12).color(c.accent),
                        self.view_progress_bar(active_job.progress, 7.0),
                    ]
                    .spacing(6),
                )
                .padding(10)
                .width(Length::Fill)
                .style(theme::card_style(dark)),
            );
        }

        if let Some(desc) = &pkg.description {
            col = col.push(text(desc.clone()).size(13).color(c.text_primary));
        }

        let license_label = match (&pkg.license, pkg.kind) {
            (Some(lic), _) => lic.clone(),
            (None, PackageKind::Cask) => "Not tracked (Cask)".to_string(),
            (None, PackageKind::Formula) => "-".to_string(),
        };

        let mut meta_col = column![
            row![
                text("Stable").size(12).color(c.text_muted).width(Length::Fill),
                text(pkg.stable_version.clone().unwrap_or_else(|| "-".to_string()))
                    .size(12)
                    .color(c.text_primary),
            ],
            row![
                text("Installed")
                    .size(12)
                    .color(c.text_muted)
                    .width(Length::Fill),
                text(
                    pkg.installed_version
                        .clone()
                        .unwrap_or_else(|| "No".to_string())
                )
                .size(12)
                .color(c.text_primary),
            ],
            row![
                text("License").size(12).color(c.text_muted).width(Length::Fill),
                text(license_label).size(12).color(c.text_primary),
            ],
            column![
                text("Linux Targets").size(12).color(c.text_muted),
                arch_row,
            ]
            .spacing(4),
        ]
        .spacing(8);

        if let Some(upstream) = &pkg.upstream_url {
            meta_col = meta_col.push(
                column![
                    text("Upstream Source / Download").size(12).color(c.text_muted),
                    button(text(upstream.clone()).size(11).color(c.formula))
                        .style(theme::secondary_button_style(dark))
                        .padding([5, 8])
                        .width(Length::Fill)
                        .on_press(Message::OpenUrl(upstream.clone())),
                ]
                .spacing(4),
            );
        }

        col = col.push(
            container(meta_col)
                .padding(12)
                .width(Length::Fill)
                .style(theme::card_style(dark)),
        );

        if !pkg.dependencies.is_empty() {
            let mut dep_col = Column::new().spacing(6);
            dep_col = dep_col.push(
                text(format!("Dependencies ({})", pkg.dependencies.len()))
                    .size(13)
                    .color(c.text_primary),
            );
            for dep in &pkg.dependencies {
                dep_col = dep_col.push(
                    button(text(dep.clone()).size(12))
                        .style(theme::secondary_button_style(dark))
                        .padding([4, 10])
                        .width(Length::Fill)
                        .on_press(Message::SelectPackage(dep.clone(), PackageKind::Formula)),
                );
            }
            col = col.push(dep_col);
        }

        if !pkg.conflicts_with.is_empty() {
            col = col.push(
                container(
                    column![
                        text("Conflicts With").size(12).color(c.danger),
                        text(pkg.conflicts_with.join(", "))
                            .size(12)
                            .color(c.text_muted),
                    ]
                    .spacing(4),
                )
                .padding(10)
                .width(Length::Fill)
                .style(theme::card_style(dark)),
            );
        }

        container(
            scrollable(col.padding(Padding {
                top: 0.0,
                right: 10.0,
                bottom: 8.0,
                left: 0.0,
            }))
            .direction(theme::thin_scrollbar())
            .style(theme::scrollbar_style(dark)),
        )
        .width(Length::Fixed(376.0))
        .height(Length::Fill)
        .padding(Padding {
            top: 20.0,
            right: 22.0,
            bottom: 20.0,
            left: 18.0,
        })
        .style(theme::sidebar_style(dark))
        .into()
    }

    fn view_progress_bar(&self, progress: f32, height: f32) -> Element<'_, Message> {
        let c = theme::colors(self.dark_mode);
        let pct = (progress.clamp(0.0, 1.0) * 100.0).round() as u16;
        let inner: Element<'_, Message> = if pct == 0 {
            container(text("").size(1))
                .width(Length::Fill)
                .height(height)
                .into()
        } else if pct >= 100 {
            container(text("").size(1))
                .width(Length::Fill)
                .height(height)
                .style(theme::badge_style(c.accent))
                .into()
        } else {
            row![
                container(text("").size(1))
                    .width(Length::FillPortion(pct))
                    .height(height)
                    .style(theme::badge_style(c.accent)),
                container(text("").size(1))
                    .width(Length::FillPortion(100 - pct))
                    .height(height),
            ]
            .into()
        };

        container(inner)
            .width(Length::Fill)
            .height(height)
            .style(theme::badge_style(c.bg_card_hover))
            .into()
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
