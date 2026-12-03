use iced::widget::{
    button, column, container, horizontal_space, row, scrollable, text, Column,
};
use iced::{Alignment, Color, Element, Font, Length, Padding};

use crate::types::{Package, PackageKind, SidebarTab};

use super::{theme, BrewLinuxApp, Message};

impl BrewLinuxApp {
    pub(super) fn view_dashboard(&self) -> Element<'_, Message> {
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
        let outdated_pkgs: Vec<&Package> = self.installed.iter().filter(|p| p.outdated).collect();
        let outdated_count = outdated_pkgs.len();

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
                format!("{linux_f}/{total_f} formulae • {linux_c}/{total_c} casks"),
                c.accent,
            ),
        ]
        .spacing(14);

        let updates_card = {
            let mut body = Column::new().spacing(8);
            if self.installed_loading {
                body = body.push(
                    text("Checking installed packages...")
                        .size(13)
                        .color(c.text_muted),
                );
            } else if outdated_pkgs.is_empty() {
                body = body
                    .push(
                        text("All installed packages are up to date.")
                            .size(13)
                            .color(c.success),
                    )
                    .push(
                        text("Use Update Brew above to refresh tap metadata.")
                            .size(12)
                            .color(c.text_muted),
                    );
            } else {
                for pkg in outdated_pkgs.iter().take(5) {
                    let version_delta = format!(
                        "{} → {}",
                        pkg.installed_version.as_deref().unwrap_or("?"),
                        pkg.stable_version.as_deref().unwrap_or("latest")
                    );
                    body = body.push(
                        container(
                            row![
                                self.view_package_icon(pkg, 26.0, 11.0),
                                column![
                                    text(&pkg.display_name).size(13).color(c.text_primary),
                                    text(version_delta).size(11).color(c.warning),
                                ]
                                .spacing(2)
                                .width(Length::Fill),
                                button(text("Upgrade").size(11))
                                    .style(theme::accent_button_style(dark))
                                    .padding([5, 10])
                                    .on_press(Message::UpgradePackage(pkg.name.clone(), pkg.kind)),
                            ]
                            .spacing(10)
                            .align_y(Alignment::Center),
                        )
                        .padding(10)
                        .width(Length::Fill)
                        .style(theme::card_style(dark)),
                    );
                }
                if outdated_count > 5 {
                    body = body.push(
                        text(format!("+{} more available in Updates", outdated_count - 5))
                            .size(11)
                            .color(c.text_muted),
                    );
                }
            }

            container(
                column![
                    row![
                        text(format!("Updates Ready ({outdated_count})"))
                            .size(15)
                            .color(c.text_primary),
                        horizontal_space(),
                        button(text("View All →").size(11))
                            .style(theme::secondary_button_style(dark))
                            .padding([5, 10])
                            .on_press(Message::SelectTab(SidebarTab::Updates)),
                    ]
                    .align_y(Alignment::Center),
                    body,
                ]
                .spacing(12),
            )
            .padding(16)
            .width(Length::Fill)
            .style(theme::card_style(dark))
        };

        let activity_card = {
            let mut body = Column::new().spacing(8);
            if self.jobs.is_empty() {
                body = body
                    .push(
                        text("No brew jobs run yet in this session.")
                            .size(13)
                            .color(c.text_muted),
                    )
                    .push(
                        text("Commands like Update Brew, Install, Upgrade, and Cleanup appear here.")
                            .size(12)
                            .color(c.text_muted),
                    );
            } else {
                for job in self.jobs.iter().take(5) {
                    let (status_str, s_fg, s_bg) = self.job_status_badge(job);
                    let subtitle = if job.running && !job.stage.is_empty() {
                        format!("{} • {}", job.started_at, job.stage)
                    } else {
                        job.started_at.clone()
                    };
                    body = body.push(
                        container(
                            row![
                                column![
                                    text(format!("#{}  {}", job.id, job.command))
                                        .size(12)
                                        .font(Font::MONOSPACE)
                                        .color(c.text_primary),
                                    text(subtitle).size(11).color(c.text_muted),
                                ]
                                .spacing(2)
                                .width(Length::Fill),
                                container(text(status_str).size(11).color(s_fg))
                                    .padding([2, 8])
                                    .style(theme::badge_style(s_bg)),
                            ]
                            .spacing(8)
                            .align_y(Alignment::Center),
                        )
                        .padding(10)
                        .width(Length::Fill)
                        .style(theme::card_style(dark)),
                    );
                }
            }

            container(
                column![
                    row![
                        text("Recent Activity").size(15).color(c.text_primary),
                        horizontal_space(),
                        button(text("Console →").size(11))
                            .style(theme::secondary_button_style(dark))
                            .padding([5, 10])
                            .on_press(Message::SelectTab(SidebarTab::Activity)),
                    ]
                    .align_y(Alignment::Center),
                    body,
                ]
                .spacing(12),
            )
            .padding(16)
            .width(Length::Fill)
            .style(theme::card_style(dark))
        };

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

        let mut dash_col = column![header, stats_row, env_card].spacing(18);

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
            .push(row![updates_card, activity_card].spacing(14))
            .padding(Padding {
                top: 0.0,
                right: 0.0,
                bottom: 8.0,
                left: 0.0,
            });

        scrollable(dash_col)
            .direction(theme::hidden_scrollbar())
            .style(theme::scrollbar_style(dark))
            .into()
    }
}
