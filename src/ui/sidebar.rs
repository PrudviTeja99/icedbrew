use iced::widget::{
    button, column, container, horizontal_rule, horizontal_space, row, svg, text, vertical_space,
    Column,
};
use iced::{Alignment, Color, Element, Length};

use crate::types::SidebarTab;
use crate::updater;

use super::{theme, BrewLinuxApp, Message, LOGO_SVG};

impl BrewLinuxApp {
    pub(super) fn view_sidebar(&self) -> Element<'_, Message> {
        let dark = self.dark_mode;
        let c = theme::colors(dark);
        let outdated_count = self
            .installed
            .iter()
            .filter(|p| p.outdated && !p.pinned)
            .count();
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
}
