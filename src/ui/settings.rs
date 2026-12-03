use iced::widget::{
    button, checkbox, column, container, horizontal_rule, row, scrollable, text, text_input,
    Column, Row,
};
use iced::{Alignment, Element, Length};

use crate::updater;

use super::{theme, BrewLinuxApp, Message};

impl BrewLinuxApp {
    pub(super) fn view_settings(&self) -> Element<'_, Message> {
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
                        text("System Maintenance & Taps").size(16).color(c.text_primary),
                        row![
                            button(text("Health Check").size(12))
                                .style(theme::secondary_button_style(dark))
                                .padding([7, 12])
                                .on_press(Message::RunDoctor),
                            button(text("Check Cache Size").size(12))
                                .style(theme::secondary_button_style(dark))
                                .padding([7, 12])
                                .on_press(Message::CheckCleanupPreview),
                            button(text("Clear Cache").size(12))
                                .style(theme::secondary_button_style(dark))
                                .padding([7, 12])
                                .on_press(Message::RunCleanup),
                            button(text("Backup Package List").size(12))
                                .style(theme::secondary_button_style(dark))
                                .padding([7, 12])
                                .on_press(Message::ExportBrewfile),
                        ]
                        .spacing(8),
                        text(
                            self.cleanup_preview
                                .as_deref()
                                .unwrap_or("Health Check diagnoses Homebrew issues • Clear Cache frees old downloads • Backup saves ~/Brewfile")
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
        .direction(theme::hidden_scrollbar())
        .style(theme::scrollbar_style(dark))
        .into()
    }
}
