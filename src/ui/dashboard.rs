use iced::widget::{
    button, column, container, horizontal_rule, horizontal_space, row, scrollable, text, Column,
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
        let outdated_pkgs: Vec<&Package> = self
            .installed
            .iter()
            .filter(|p| p.outdated && !p.pinned)
            .collect();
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
            self.view_update_actions(),
        ]
        .align_y(Alignment::Center);

        let stats_row = row![
            stat_card(
                "Installed CLI Tools",
                installed_formulae.to_string(),
                "Terminal programs".into(),
                c.formula,
            ),
            stat_card(
                "Installed GUI Apps",
                installed_casks.to_string(),
                "Graphical apps".into(),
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
                        text("Click Check for Updates above to refresh tap metadata.")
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
                                self.view_upgrade_action(pkg, 11.0, [5, 10]),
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
                        text("Actions like Upgrade All, Install, Health Check, and Clear Cache appear here.")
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
                        button(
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
                        )
                        .padding(0)
                        .width(Length::Fill)
                        .style(button::text)
                        .on_press(Message::OpenActivityJob(job.id)),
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
                horizontal_rule(1),
                row![
                    self.view_maintenance_actions(12.0, [6, 11]),
                    horizontal_space(),
                    text(
                        self.cleanup_preview
                            .as_deref()
                            .unwrap_or("Saves backup to ~/Brewfile")
                    )
                    .size(11)
                    .color(c.text_muted),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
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
                            text(super::BREW_INSTALL_CMD)
                                .size(12)
                                .font(Font::MONOSPACE)
                                .color(Color::from_rgba(226.0 / 255.0, 232.0 / 255.0, 240.0 / 255.0, 1.0))
                        )
                        .padding(10)
                        .width(Length::Fill)
                        .style(theme::terminal_style(dark)),
                        row![
                            button(text("Open brew.sh").size(12))
                                .style(theme::accent_button_style(dark))
                                .padding([7, 14])
                                .on_press(Message::OpenUrl("https://brew.sh".to_string())),
                            button(
                                text(if self.install_cmd_copied {
                                    "Copied!"
                                } else {
                                    "Copy Command"
                                })
                                .size(12)
                                .color(if self.install_cmd_copied {
                                    c.success
                                } else {
                                    c.text_primary
                                })
                            )
                            .style(theme::secondary_button_style(dark))
                            .padding([7, 14])
                            .on_press(Message::CopyInstallCommand),
                        ]
                        .spacing(8),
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
