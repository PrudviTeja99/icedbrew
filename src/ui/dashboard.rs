use std::collections::HashSet;

use iced::widget::{
    button, column, container, horizontal_space, row, scrollable, text, Column,
};
use iced::{Alignment, Color, Element, Font, Length, Padding};

use crate::types::{Package, PackageKind};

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
                format!("{linux_f}/{total_f} formulae • {linux_c}/{total_c} casks"),
                c.accent,
            ),
        ]
        .spacing(14);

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
