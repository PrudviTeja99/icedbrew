use iced::widget::{
    button, column, container, horizontal_space, pick_list, row, scrollable, text, text_input,
    Column,
};
use iced::{Alignment, Element, Length, Padding};

use crate::types::{search_score, KindFilter, Package, PackageKind};

use super::{theme, BrewLinuxApp, LibraryScope, Message, SEARCH_INPUT_ID};

impl BrewLinuxApp {
    pub(super) fn view_library(&self) -> Element<'_, Message> {
        let dark = self.dark_mode;
        let c = theme::colors(dark);
        let q = self.library_search_query.trim();

        let c_cnt = self
            .installed
            .iter()
            .filter(|p| self.library_scope.matches(p) && p.kind == PackageKind::Cask)
            .count();
        let f_cnt = self
            .installed
            .iter()
            .filter(|p| self.library_scope.matches(p) && p.kind == PackageKind::Formula)
            .count();
        let all_cnt = c_cnt + f_cnt;

        let mut scored: Vec<(u8, &Package)> = self
            .installed
            .iter()
            .filter(|p| self.library_kind_filter.matches(p.kind))
            .filter(|p| self.library_scope.matches(p))
            .filter_map(|p| search_score(p, q).map(|score| (score, p)))
            .collect();

        if !q.is_empty() {
            scored.sort_by(|(sa, a), (sb, b)| {
                sa.cmp(sb)
                    .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
            });
        }
        let filtered: Vec<&Package> = scored.into_iter().map(|(_, p)| p).collect();

        let kind_tabs = row![
            button(text(format!("Graphical Apps ({c_cnt})")).size(12))
                .padding([6, 12])
                .style(theme::pill_tab_style(
                    dark,
                    self.library_kind_filter == KindFilter::Casks
                ))
                .on_press(Message::LibraryKindFilterChanged(KindFilter::Casks)),
            button(text(format!("Terminal Tools ({f_cnt})")).size(12))
                .padding([6, 12])
                .style(theme::pill_tab_style(
                    dark,
                    self.library_kind_filter == KindFilter::Formulae
                ))
                .on_press(Message::LibraryKindFilterChanged(KindFilter::Formulae)),
            button(text(format!("All ({all_cnt})")).size(12))
                .padding([6, 12])
                .style(theme::pill_tab_style(
                    dark,
                    self.library_kind_filter == KindFilter::All
                ))
                .on_press(Message::LibraryKindFilterChanged(KindFilter::All)),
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
                    text_input("Filter installed packages...", &self.library_search_query)
                        .id(text_input::Id::new(SEARCH_INPUT_ID))
                        .on_input(Message::LibrarySearchChanged)
                        .style(theme::text_input_style(dark))
                        .padding(10)
                        .width(Length::Fill),
                ]
                .spacing(8)
                .align_y(Alignment::Center);
                if !self.library_search_query.is_empty() {
                    search_row = search_row.push(
                        button(text("Clear").size(12))
                            .style(theme::secondary_button_style(dark))
                            .padding([10, 12])
                            .on_press(Message::LibrarySearchChanged(String::new())),
                    );
                }
                search_row.push(
                    pick_list(
                        [
                            LibraryScope::All,
                            LibraryScope::Requested,
                            LibraryScope::Dependencies,
                        ],
                        Some(self.library_scope),
                        Message::LibraryScopeChanged,
                    )
                    .style(theme::pick_list_style(dark))
                    .menu_style(theme::menu_style(dark))
                    .padding(10),
                )
            },
            row![
                kind_tabs,
                horizontal_space(),
                self.view_mode_toggle(),
            ]
            .align_y(Alignment::Center),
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

        let list_col = if filtered.is_empty() {
            Column::new().spacing(8).push(
                container(text("No installed packages match this filter.").color(c.text_muted))
                    .padding(20)
                    .width(Length::Fill)
                    .style(theme::card_style(dark)),
            )
        } else {
            let items: Vec<(&Package, bool)> = filtered.into_iter().map(|p| (p, true)).collect();
            self.view_package_collection(items)
        };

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

    pub(super) fn view_updates(&self) -> Element<'_, Message> {
        let dark = self.dark_mode;
        let c = theme::colors(dark);
        let mut outdated: Vec<&Package> = self.installed.iter().filter(|p| p.outdated).collect();
        outdated.sort_by_key(|p| p.pinned);
        let actionable_count = outdated.iter().filter(|p| !p.pinned).count();
        let pinned_count = outdated.len() - actionable_count;

        let subtitle = if pinned_count > 0 {
            format!("Upgrade outdated terminal tools and graphical apps • {pinned_count} pinned")
        } else {
            "Upgrade outdated terminal tools and graphical apps".to_string()
        };

        let header = row![
            column![
                text(format!("Available Updates ({actionable_count})"))
                    .size(26)
                    .color(c.text_primary),
                text(subtitle).size(12).color(c.text_muted),
            ]
            .spacing(3),
            horizontal_space(),
            self.view_update_actions(),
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
                let version_color = if pkg.pinned { c.text_muted } else { c.warning };
                let version_text = if pkg.pinned {
                    format!(
                        "{}  →  {} (pinned)",
                        pkg.installed_version.as_deref().unwrap_or("?"),
                        pkg.stable_version.as_deref().unwrap_or("latest")
                    )
                } else {
                    format!(
                        "{}  →  {}",
                        pkg.installed_version.as_deref().unwrap_or("?"),
                        pkg.stable_version.as_deref().unwrap_or("latest")
                    )
                };
                list_col = list_col.push(
                    container(
                        row![
                            self.view_package_icon(pkg, 34.0, 14.0),
                            column![
                                text(&pkg.display_name).size(15).color(c.text_primary),
                                text(version_text).size(12).color(version_color),
                            ]
                            .spacing(4)
                            .width(Length::Fill),
                            self.view_upgrade_action(pkg, 12.0, [6, 14]),
                        ]
                        .spacing(12)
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
}
