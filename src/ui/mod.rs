pub mod theme;

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use chrono::Local;
use iced::futures::SinkExt;
use iced::widget::{
    button, checkbox, column, container, horizontal_rule, horizontal_space, pick_list, row,
    scrollable, text, text_input, Column, Row,
};
use iced::{Alignment, Color, Element, Length, Subscription, Task, Theme};
use tokio::sync::mpsc;

use crate::brew::{self, StreamEvent};
use crate::catalog::{self, LinuxCatalog};
use crate::types::{
    BrewEnvironment, JobOutput, KindFilter, LinuxArchFilter, Package, PackageKind, SidebarTab,
};
use crate::updater::{self, UpdateInfo};

const PAGE_SIZE: usize = 100;

#[derive(Debug, Clone)]
pub enum Message {
    CatalogLoaded(Result<LinuxCatalog, String>),
    CatalogRefreshed(Result<LinuxCatalog, String>),
    EnvProbed(BrewEnvironment),
    InstalledLoaded(Result<Vec<Package>, String>),
    SelectTab(SidebarTab),
    SearchChanged(String),
    KindFilterChanged(KindFilter),
    ArchFilterChanged(LinuxArchFilter),
    ToggleHideDeprecated(bool),
    ToggleGreedyUpgrade(bool),
    ToggleDarkMode(bool),
    ShowMoreDiscover,
    SelectPackage(String, PackageKind),
    CloseDetail,
    InstallPackage(String, PackageKind),
    UninstallPackage(String, PackageKind),
    UpgradePackage(String, PackageKind),
    PinPackage(String, PackageKind, bool),
    RunBrewUpdate,
    RunUpgradeAll,
    RunDoctor,
    RunCleanup,
    RefreshInstalled,
    RefreshCatalog,
    CustomBrewPathChanged(String),
    ApplyCustomBrewPath,
    CheckForUpdate,
    UpdateCheckResult(Result<Option<UpdateInfo>, String>),
    ApplyAppUpdate,
    AppUpdateApplied(Result<(), String>),
    RestartApp,
    OpenUrl(String),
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
    hide_deprecated: bool,
    greedy_upgrade: bool,
    discover_limit: usize,
    selected_package: Option<(String, PackageKind)>,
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
}

impl BrewLinuxApp {
    pub fn boot() -> (Self, Task<Message>) {
        let app = Self {
            tab: SidebarTab::Dashboard,
            dark_mode: true,
            env: BrewEnvironment::default(),
            custom_brew_path: String::new(),
            catalog: None,
            catalog_loading: true,
            catalog_error: None,
            installed: Vec::new(),
            installed_loading: true,
            installed_error: None,
            search_query: String::new(),
            kind_filter: KindFilter::All,
            arch_filter: LinuxArchFilter::Auto,
            hide_deprecated: true,
            greedy_upgrade: false,
            discover_limit: PAGE_SIZE,
            selected_package: None,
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
        };

        let load_cat = Task::perform(
            async { tokio::task::spawn_blocking(LinuxCatalog::load).await.unwrap_or_else(|e| Err(e.to_string())) },
            Message::CatalogLoaded,
        );
        let probe = Task::perform(brew::probe_environment(None), Message::EnvProbed);
        let check_upd = Task::perform(updater::check_for_update(), Message::UpdateCheckResult);

        (app, Task::batch([load_cat, probe, check_upd]))
    }

    pub fn title(&self) -> String {
        "IcedBrew — Linux Homebrew Formulae & Casks".to_string()
    }

    pub fn theme(&self) -> Theme {
        if self.dark_mode {
            Theme::Dark
        } else {
            Theme::Light
        }
    }

    pub fn subscription(&self) -> Subscription<Message> {
        Subscription::run(stream_worker)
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
                        job.lines.push(line);
                    }
                    Task::none()
                }
                StreamEvent::Finished(job_id, code) => {
                    if let Some(job) = self.jobs.iter_mut().find(|j| j.id == job_id) {
                        job.running = false;
                        job.exit_code = Some(code);
                    }
                    self.status_banner = Some(if code == 0 {
                        format!("Job #{job_id} completed successfully.")
                    } else {
                        format!("Job #{job_id} exited with code {code}.")
                    });
                    self.refresh_installed_task()
                }
            },
            Message::CatalogLoaded(res) | Message::CatalogRefreshed(res) => {
                self.catalog_loading = false;
                match res {
                    Ok(cat) => {
                        self.catalog_error = None;
                        self.catalog = Some(cat);
                    }
                    Err(e) => {
                        self.catalog_error = Some(e);
                    }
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
                Task::none()
            }
            Message::ToggleHideDeprecated(v) => {
                self.hide_deprecated = v;
                Task::none()
            }
            Message::ToggleGreedyUpgrade(v) => {
                self.greedy_upgrade = v;
                Task::none()
            }
            Message::ToggleDarkMode(v) => {
                self.dark_mode = v;
                Task::none()
            }
            Message::ShowMoreDiscover => {
                self.discover_limit += PAGE_SIZE;
                Task::none()
            }
            Message::SelectPackage(name, kind) => {
                self.selected_package = Some((name, kind));
                Task::none()
            }
            Message::CloseDetail => {
                self.selected_package = None;
                Task::none()
            }
            Message::InstallPackage(name, kind) => {
                self.spawn_brew_job(vec![
                    "install".to_string(),
                    kind.brew_flag().to_string(),
                    name,
                ])
            }
            Message::UninstallPackage(name, kind) => {
                self.spawn_brew_job(vec![
                    "uninstall".to_string(),
                    kind.brew_flag().to_string(),
                    name,
                ])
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
            Message::RunCleanup => self.spawn_brew_job(vec!["cleanup".to_string()]),
            Message::RefreshInstalled => self.refresh_installed_task(),
            Message::RefreshCatalog => {
                self.catalog_loading = true;
                self.status_banner = Some("Refreshing Linux catalog from formulae.brew.sh...".to_string());
                Task::perform(catalog::refresh_catalog_from_network(), Message::CatalogRefreshed)
            }
            Message::CustomBrewPathChanged(p) => {
                self.custom_brew_path = p;
                Task::none()
            }
            Message::ApplyCustomBrewPath => {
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
                        self.update_status = Some(format!(
                            "Up to date ({})",
                            updater::CURRENT_VERSION
                        ));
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
        }
    }

    fn refresh_installed_task(&mut self) -> Task<Message> {
        let Some(path) = self.env.path_used.as_ref().map(PathBuf::from) else {
            self.installed_loading = false;
            return Task::none();
        };
        self.installed_loading = true;
        Task::perform(brew::fetch_installed(path), Message::InstalledLoaded)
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
        if let Some(inst) = self
            .installed
            .iter()
            .find(|p| &p.name == name && &p.kind == kind)
        {
            return Some(inst.clone());
        }
        if let Some(cat) = &self.catalog {
            if let Some(pkg) = cat
                .packages
                .iter()
                .find(|p| &p.name == name && &p.kind == kind)
            {
                return Some(pkg.clone());
            }
        }
        None
    }

    pub fn view(&self) -> Element<'_, Message> {
        let sidebar = self.view_sidebar();
        let main_content = match self.tab {
            SidebarTab::Dashboard => self.view_dashboard(),
            SidebarTab::Discover => self.view_discover(),
            SidebarTab::Library => self.view_library(),
            SidebarTab::Updates => self.view_updates(),
            SidebarTab::Activity => self.view_activity(),
            SidebarTab::Settings => self.view_settings(),
        };

        let mut body_row = Row::new()
            .push(sidebar)
            .push(container(main_content).width(Length::Fill).height(Length::Fill).padding(20));

        if let Some(pkg) = self.resolve_selected() {
            body_row = body_row.push(self.view_detail_pane(pkg));
        }

        body_row.height(Length::Fill).into()
    }

    fn view_sidebar(&self) -> Element<'_, Message> {
        let outdated_count = self.installed.iter().filter(|p| p.outdated).count();
        let running_count = self.jobs.iter().filter(|j| j.running).count();

        let nav_btn = |tab: SidebarTab, label: String| {
            let active = self.tab == tab;
            button(text(label).size(14))
                .width(Length::Fill)
                .padding([8, 12])
                .style(if active {
                    button::primary
                } else {
                    button::text
                })
                .on_press(Message::SelectTab(tab))
        };

        let mut col = Column::new()
            .spacing(6)
            .padding(14)
            .width(Length::Fixed(210.0))
            .push(text("IcedBrew").size(20))
            .push(
                text(if self.env.installed {
                    "Linuxbrew Ready"
                } else {
                    "Brew Not Found"
                })
                .size(12)
                .color(if self.env.installed {
                    Color::from_rgb(0.3, 0.85, 0.5)
                } else {
                    Color::from_rgb(0.95, 0.45, 0.45)
                }),
            )
            .push(horizontal_rule(1))
            .push(nav_btn(SidebarTab::Dashboard, "Dashboard".into()))
            .push(nav_btn(SidebarTab::Discover, "Discover (Linux)".into()))
            .push(nav_btn(
                SidebarTab::Library,
                format!("Library ({})", self.installed.len()),
            ))
            .push(nav_btn(
                SidebarTab::Updates,
                if outdated_count > 0 {
                    format!("Updates ({outdated_count})")
                } else {
                    "Updates".into()
                },
            ))
            .push(nav_btn(
                SidebarTab::Activity,
                if running_count > 0 {
                    format!("Activity ({running_count} running)")
                } else {
                    "Activity".into()
                },
            ))
            .push(nav_btn(SidebarTab::Settings, "Settings".into()))
            .push(iced::widget::vertical_space());

        if let Some(info) = &self.available_update {
            let mut upd_col = column![
                text(format!("Update available: {}", info.version))
                    .size(12)
                    .color(Color::from_rgb(0.3, 0.85, 0.5)),
            ]
            .spacing(6);

            if self.update_ready_to_restart {
                upd_col = upd_col.push(
                    button(text("Restart to Update").size(12))
                        .style(button::primary)
                        .width(Length::Fill)
                        .on_press(Message::RestartApp),
                );
            } else if self.updating_app {
                upd_col = upd_col.push(text("Downloading update...").size(11));
            } else {
                if self.appimage_path.is_some() && info.asset_url.is_some() {
                    upd_col = upd_col.push(
                        button(text("Update AppImage").size(12))
                            .style(button::primary)
                            .width(Length::Fill)
                            .on_press(Message::ApplyAppUpdate),
                    );
                }
                upd_col = upd_col.push(
                    button(text("View Release").size(12))
                        .style(button::secondary)
                        .width(Length::Fill)
                        .on_press(Message::OpenUrl(info.release_url.clone())),
                );
            }

            col = col.push(container(upd_col).padding(8).style(theme::card_style));
        }

        if let Some(banner) = &self.status_banner {
            col = col.push(
                container(text(banner).size(11))
                    .padding(8)
                    .style(theme::card_style),
            );
        }

        container(col)
            .height(Length::Fill)
            .style(theme::sidebar_style)
            .into()
    }

    fn view_dashboard(&self) -> Element<'_, Message> {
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

        let stat_card = |title: &'static str, value: String, subtitle: String| {
            container(
                column![
                    text(title).size(13),
                    text(value).size(26),
                    text(subtitle).size(11),
                ]
                .spacing(4),
            )
            .padding(16)
            .width(Length::Fill)
            .style(theme::card_style)
        };

        let env_card = container(
            column![
                text("Homebrew Environment").size(16),
                text(format!(
                    "Version: {}",
                    self.env.version.as_deref().unwrap_or("Not detected")
                ))
                .size(13),
                text(format!(
                    "Prefix: {}",
                    self.env.prefix.as_deref().unwrap_or("-")
                ))
                .size(13),
                text(format!(
                    "Binary: {}",
                    self.env.path_used.as_deref().unwrap_or("Not found")
                ))
                .size(13),
            ]
            .spacing(6),
        )
        .padding(16)
        .width(Length::Fill)
        .style(theme::card_style);

        let actions_row = row![
            button("Update Homebrew").on_press(Message::RunBrewUpdate),
            button("Upgrade All").on_press(Message::RunUpgradeAll),
            button("Brew Doctor").on_press(Message::RunDoctor),
            button("Cleanup Cache").on_press(Message::RunCleanup),
            button("Refresh Installed").on_press(Message::RefreshInstalled),
        ]
        .spacing(10);

        scrollable(
            column![
                text("Dashboard").size(24),
                row![
                    stat_card(
                        "Installed Formulae",
                        installed_formulae.to_string(),
                        "Local CLI packages".into()
                    ),
                    stat_card(
                        "Installed Casks",
                        installed_casks.to_string(),
                        "Local Linux casks".into()
                    ),
                    stat_card(
                        "Outdated",
                        outdated_count.to_string(),
                        "Ready to upgrade".into()
                    ),
                ]
                .spacing(12),
                row![
                    stat_card(
                        "Linux Formulae Catalog",
                        linux_f.to_string(),
                        format!("Filtered from {total_f} total")
                    ),
                    stat_card(
                        "Linux Casks Catalog",
                        linux_c.to_string(),
                        format!("Filtered from {total_c} total")
                    ),
                ]
                .spacing(12),
                env_card,
                text("Quick Actions").size(16),
                actions_row,
            ]
            .spacing(16),
        )
        .into()
    }

    fn view_discover(&self) -> Element<'_, Message> {
        let mut header = column![
            row![
                text("Discover Linux Packages").size(24),
                horizontal_space(),
                button("Refresh Catalog").on_press(Message::RefreshCatalog),
            ]
            .align_y(Alignment::Center),
            row![
                text_input("Search Linux formulae & casks...", &self.search_query)
                    .on_input(Message::SearchChanged)
                    .width(Length::Fill),
                pick_list(
                    [KindFilter::All, KindFilter::Formulae, KindFilter::Casks],
                    Some(self.kind_filter),
                    Message::KindFilterChanged,
                ),
                pick_list(
                    [
                        LinuxArchFilter::Auto,
                        LinuxArchFilter::X86_64,
                        LinuxArchFilter::Arm64,
                        LinuxArchFilter::AllLinux,
                    ],
                    Some(self.arch_filter),
                    Message::ArchFilterChanged,
                ),
                checkbox("Hide deprecated", self.hide_deprecated)
                    .on_toggle(Message::ToggleHideDeprecated),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        ]
        .spacing(12);

        if self.catalog_loading {
            return header.push(text("Loading Linux catalog...").size(15)).into();
        }
        if let Some(err) = &self.catalog_error {
            return header
                .push(text(format!("Catalog error: {err}")).color(Color::from_rgb(0.95, 0.4, 0.4)))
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

        let filtered: Vec<&Package> = cat
            .packages
            .iter()
            .filter(|p| self.kind_filter.matches(p.kind))
            .filter(|p| self.arch_filter.matches(&p.linux_arches))
            .filter(|p| !self.hide_deprecated || (!p.deprecated && !p.disabled))
            .filter(|p| {
                if q.is_empty() {
                    true
                } else {
                    p.name.to_lowercase().contains(&q)
                        || p.display_name.to_lowercase().contains(&q)
                        || p.description
                            .as_deref()
                            .map(|d| d.to_lowercase().contains(&q))
                            .unwrap_or(false)
                }
            })
            .collect();

        let total_matches = filtered.len();
        header = header.push(
            text(format!(
                "Showing {} of {} Linux-compatible packages",
                total_matches.min(self.discover_limit),
                total_matches
            ))
            .size(12),
        );

        let mut list_col = Column::new().spacing(6);
        for pkg in filtered.iter().take(self.discover_limit) {
            let is_inst = installed_keys.contains(&(pkg.name.clone(), pkg.kind));
            list_col = list_col.push(self.view_package_row(pkg, is_inst));
        }

        if total_matches > self.discover_limit {
            list_col = list_col.push(
                button(text(format!(
                    "Show more (+{} remaining)",
                    total_matches - self.discover_limit
                )))
                .on_press(Message::ShowMoreDiscover),
            );
        }

        column![header, scrollable(list_col).height(Length::Fill)]
            .spacing(12)
            .into()
    }

    fn view_library(&self) -> Element<'_, Message> {
        let q = self.search_query.trim().to_lowercase();
        let filtered: Vec<&Package> = self
            .installed
            .iter()
            .filter(|p| self.kind_filter.matches(p.kind))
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

        let header = column![
            row![
                text("Installed Library").size(24),
                horizontal_space(),
                button("Refresh").on_press(Message::RefreshInstalled),
            ]
            .align_y(Alignment::Center),
            row![
                text_input("Filter installed packages...", &self.search_query)
                    .on_input(Message::SearchChanged)
                    .width(Length::Fill),
                pick_list(
                    [KindFilter::All, KindFilter::Formulae, KindFilter::Casks],
                    Some(self.kind_filter),
                    Message::KindFilterChanged,
                ),
            ]
            .spacing(10),
        ]
        .spacing(12);

        if self.installed_loading {
            return column![header, text("Querying `brew info --json=v2 --installed`...")]
                .spacing(12)
                .into();
        }
        if let Some(err) = &self.installed_error {
            return column![
                header,
                text(format!("Error: {err}")).color(Color::from_rgb(0.95, 0.4, 0.4))
            ]
            .spacing(12)
            .into();
        }

        let mut list_col = Column::new().spacing(6);
        for pkg in filtered {
            list_col = list_col.push(self.view_package_row(pkg, true));
        }

        column![header, scrollable(list_col).height(Length::Fill)]
            .spacing(12)
            .into()
    }

    fn view_updates(&self) -> Element<'_, Message> {
        let outdated: Vec<&Package> = self.installed.iter().filter(|p| p.outdated).collect();

        let header = row![
            text(format!("Available Updates ({})", outdated.len())).size(24),
            horizontal_space(),
            checkbox("Greedy (casks)", self.greedy_upgrade)
                .on_toggle(Message::ToggleGreedyUpgrade),
            button("Check Updates (brew update)").on_press(Message::RunBrewUpdate),
            button("Upgrade All").on_press(Message::RunUpgradeAll),
        ]
        .spacing(10)
        .align_y(Alignment::Center);

        let mut list_col = Column::new().spacing(8);
        if outdated.is_empty() {
            list_col = list_col.push(text("All installed packages are up to date!").size(15));
        } else {
            for pkg in outdated {
                list_col = list_col.push(
                    container(
                        row![
                            column![
                                text(&pkg.display_name).size(15),
                                text(format!(
                                    "{} -> {}",
                                    pkg.installed_version.as_deref().unwrap_or("?"),
                                    pkg.stable_version.as_deref().unwrap_or("latest")
                                ))
                                .size(12),
                            ]
                            .spacing(2)
                            .width(Length::Fill),
                            button("Upgrade").on_press(Message::UpgradePackage(
                                pkg.name.clone(),
                                pkg.kind
                            )),
                        ]
                        .align_y(Alignment::Center),
                    )
                    .padding(12)
                    .style(theme::card_style),
                );
            }
        }

        column![header, scrollable(list_col).height(Length::Fill)]
            .spacing(14)
            .into()
    }

    fn view_activity(&self) -> Element<'_, Message> {
        let header = text("Activity & Live Brew Output").size(24);
        let mut col = Column::new().spacing(12);

        if self.jobs.is_empty() {
            col = col.push(text("No brew jobs run yet in this session.").size(14));
        } else {
            for job in &self.jobs {
                let status_str = if job.running {
                    "Running...".to_string()
                } else {
                    format!("Exit {}", job.exit_code.unwrap_or(-1))
                };
                let log_text = job.lines.join("\n");
                col = col.push(
                    container(
                        column![
                            row![
                                text(format!("#{}  {}", job.id, job.command)).size(14),
                                horizontal_space(),
                                text(format!("{} • {}", job.started_at, status_str)).size(12),
                            ],
                            horizontal_rule(1),
                            text(log_text).size(12),
                        ]
                        .spacing(8),
                    )
                    .padding(12)
                    .width(Length::Fill)
                    .style(theme::card_style),
                );
            }
        }

        column![header, scrollable(col).height(Length::Fill)]
            .spacing(12)
            .into()
    }

    fn view_settings(&self) -> Element<'_, Message> {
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
            upd_actions = upd_actions.push(text("Checking...").size(13));
        } else {
            upd_actions = upd_actions
                .push(button("Check for Updates").on_press(Message::CheckForUpdate));
        }
        if self.update_ready_to_restart {
            upd_actions = upd_actions.push(
                button("Restart to Update")
                    .style(button::primary)
                    .on_press(Message::RestartApp),
            );
        } else if let Some(info) = &self.available_update {
            if !self.updating_app && self.appimage_path.is_some() && info.asset_url.is_some() {
                upd_actions = upd_actions.push(
                    button(text(format!("Update to {}", info.version)))
                        .style(button::primary)
                        .on_press(Message::ApplyAppUpdate),
                );
            }
            upd_actions = upd_actions.push(
                button("View Release").on_press(Message::OpenUrl(info.release_url.clone())),
            );
        }

        scrollable(
            column![
                text("Settings").size(24),
                container(
                    column![
                        text("App Updates").size(16),
                        text(format!("Current version: {}", updater::CURRENT_VERSION)).size(13),
                        text(appimage_mode).size(12),
                        text(
                            self.update_status
                                .as_deref()
                                .unwrap_or("Checks GitHub Releases for newer X.X.X versions")
                        )
                        .size(12),
                        upd_actions,
                    ]
                    .spacing(8)
                )
                .padding(14)
                .width(Length::Fill)
                .style(theme::card_style),
                container(
                    column![
                        text("Appearance").size(16),
                        checkbox("Dark Mode", self.dark_mode).on_toggle(Message::ToggleDarkMode),
                    ]
                    .spacing(8)
                )
                .padding(14)
                .width(Length::Fill)
                .style(theme::card_style),
                container(
                    column![
                        text("Linux Catalog").size(16),
                        text(catalog_info).size(13),
                        button("Refresh Catalog from formulae.brew.sh")
                            .on_press(Message::RefreshCatalog),
                    ]
                    .spacing(8)
                )
                .padding(14)
                .width(Length::Fill)
                .style(theme::card_style),
                container(
                    column![
                        text("Custom Brew Binary Path (Optional)").size(16),
                        row![
                            text_input("/home/linuxbrew/.linuxbrew/bin/brew", &self.custom_brew_path)
                                .on_input(Message::CustomBrewPathChanged)
                                .width(Length::Fill),
                            button("Apply").on_press(Message::ApplyCustomBrewPath),
                        ]
                        .spacing(10),
                    ]
                    .spacing(8)
                )
                .padding(14)
                .width(Length::Fill)
                .style(theme::card_style),
            ]
            .spacing(14),
        )
        .into()
    }

    fn view_package_row<'a>(&self, pkg: &'a Package, is_installed: bool) -> Element<'a, Message> {
        let is_selected = self
            .selected_package
            .as_ref()
            .map(|(n, k)| n == &pkg.name && k == &pkg.kind)
            .unwrap_or(false);

        let kind_badge = container(text(pkg.kind.label()).size(11))
            .padding([2, 6])
            .style(theme::badge_style(if pkg.kind == PackageKind::Cask {
                Color::from_rgba(0.55, 0.35, 0.9, 0.25)
            } else {
                Color::from_rgba(0.25, 0.6, 0.95, 0.25)
            }));

        let mut badges = row![kind_badge].spacing(6);

        if is_installed {
            badges = badges.push(
                container(text("Installed").size(11))
                    .padding([2, 6])
                    .style(theme::badge_style(Color::from_rgba(0.2, 0.75, 0.45, 0.25))),
            );
        }
        if pkg.outdated {
            badges = badges.push(
                container(text("Outdated").size(11))
                    .padding([2, 6])
                    .style(theme::badge_style(Color::from_rgba(0.95, 0.65, 0.2, 0.25))),
            );
        }
        if pkg.pinned {
            badges = badges.push(
                container(text("Pinned").size(11))
                    .padding([2, 6])
                    .style(theme::badge_style(Color::from_rgba(0.6, 0.6, 0.6, 0.25))),
            );
        }

        let desc = pkg.description.as_deref().unwrap_or("");
        let version = pkg
            .installed_version
            .as_deref()
            .or(pkg.stable_version.as_deref())
            .unwrap_or("");

        let content = row![
            column![
                row![text(&pkg.display_name).size(15), badges]
                    .spacing(8)
                    .align_y(Alignment::Center),
                text(desc).size(12),
            ]
            .spacing(4)
            .width(Length::Fill),
            text(version).size(12),
        ]
        .align_y(Alignment::Center)
        .spacing(12);

        button(
            container(content)
                .padding([10, 12])
                .width(Length::Fill)
                .style(if is_selected {
                    theme::selected_row_style
                } else {
                    theme::row_style
                }),
        )
        .padding(0)
        .width(Length::Fill)
        .style(button::text)
        .on_press(Message::SelectPackage(pkg.name.clone(), pkg.kind))
        .into()
    }

    fn view_detail_pane(&self, pkg: Package) -> Element<'_, Message> {
        let installed = self
            .installed_map()
            .get(&(pkg.name.clone(), pkg.kind))
            .copied();

        let is_installed = installed.is_some();
        let is_outdated = installed.map(|p| p.outdated).unwrap_or(false);
        let is_pinned = installed.map(|p| p.pinned).unwrap_or(false);

        let mut actions = Row::new().spacing(8);
        if is_installed {
            if is_outdated {
                actions = actions.push(
                    button("Upgrade")
                        .style(button::primary)
                        .on_press(Message::UpgradePackage(pkg.name.clone(), pkg.kind)),
                );
            }
            if pkg.kind == PackageKind::Formula {
                actions = actions.push(
                    button(if is_pinned { "Unpin" } else { "Pin" }).on_press(
                        Message::PinPackage(pkg.name.clone(), pkg.kind, !is_pinned),
                    ),
                );
            }
            actions = actions.push(
                button("Uninstall")
                    .style(button::danger)
                    .on_press(Message::UninstallPackage(pkg.name.clone(), pkg.kind)),
            );
        } else {
            actions = actions.push(
                button("Install")
                    .style(button::primary)
                    .on_press(Message::InstallPackage(pkg.name.clone(), pkg.kind)),
            );
        }

        let mut col = Column::new()
            .spacing(10)
            .push(
                row![
                    text(pkg.display_name.clone()).size(20),
                    horizontal_space(),
                    button("Close").style(button::text).on_press(Message::CloseDetail),
                ]
                .align_y(Alignment::Center),
            )
            .push(text(format!("{} • {}", pkg.kind.label(), pkg.tap)).size(12))
            .push(actions)
            .push(horizontal_rule(1));

        if let Some(desc) = &pkg.description {
            col = col.push(text(desc.clone()).size(13));
        }

        col = col
            .push(
                text(format!(
                    "Stable version: {}",
                    pkg.stable_version.as_deref().unwrap_or("-")
                ))
                .size(12),
            )
            .push(
                text(format!(
                    "Linux targets: {}",
                    if pkg.linux_arches.is_empty() {
                        "local".to_string()
                    } else {
                        pkg.linux_arches.join(", ")
                    }
                ))
                .size(12),
            );

        if let Some(lic) = &pkg.license {
            col = col.push(text(format!("License: {lic}")).size(12));
        }
        if let Some(hp) = &pkg.homepage {
            col = col.push(text(format!("Homepage: {hp}")).size(12));
        }
        if !pkg.dependencies.is_empty() {
            col = col.push(
                text(format!("Dependencies: {}", pkg.dependencies.join(", "))).size(12),
            );
        }
        if !pkg.conflicts_with.is_empty() {
            col = col.push(
                text(format!("Conflicts: {}", pkg.conflicts_with.join(", "))).size(12),
            );
        }

        container(scrollable(col))
            .width(Length::Fixed(340.0))
            .height(Length::Fill)
            .padding(16)
            .style(theme::sidebar_style)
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
