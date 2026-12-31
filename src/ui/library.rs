use iced::widget::{
    button, column, container, horizontal_space, pick_list, row, scrollable, text, text_input,
    Column,
};
use iced::{Alignment, Element, Length, Padding};

use crate::types::{search_score, KindFilter, Package, PackageKind};

use super::{theme, BrewLinuxApp, LibraryScope, LibraryStatusFilter, Message, SEARCH_INPUT_ID};

impl BrewLinuxApp {
    pub(super) fn view_library(&self) -> Element<'_, Message> {
        let dark = self.dark_mode;
        let c = theme::colors(dark);
        let q = self.library_search_query.trim();

        let scoped: Vec<&Package> = self
            .installed
            .iter()
            .filter(|p| self.library_scope.matches(p))
            .collect();

        let c_cnt = scoped
            .iter()
            .filter(|p| p.kind == PackageKind::Cask)
            .count();
        let f_cnt = scoped
            .iter()
            .filter(|p| p.kind == PackageKind::Formula)
            .count();
        let all_cnt = c_cnt + f_cnt;

        let outdated_cnt = scoped.iter().filter(|p| p.outdated && !p.pinned).count();
        let pinned_cnt = scoped.iter().filter(|p| p.pinned).count();
        let total_outdated = self
            .installed
            .iter()
            .filter(|p| p.outdated && !p.pinned)
            .count();

        let mut scored: Vec<(u8, &Package)> = scoped
            .into_iter()
            .filter(|p| self.library_kind_filter.matches(p.kind))
            .filter(|p| match self.library_status_filter {
                LibraryStatusFilter::All => true,
                LibraryStatusFilter::Outdated => p.outdated && !p.pinned,
                LibraryStatusFilter::Pinned => p.pinned,
            })
            .filter_map(|p| search_score(p, q).map(|score| (score, p)))
            .collect();

        if !q.is_empty() {
            scored.sort_by(|(sa, a), (sb, b)| {
                sa.cmp(sb)
                    .then_with(|| a.display_name.to_lowercase().cmp(&b.display_name.to_lowercase()))
                    .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
            });
        } else {
            // Mirror CachyOS Installed view: updates and GUI apps with icons appear first.
            scored.sort_by(|(_, a), (_, b)| {
                let a_upd = a.outdated && !a.pinned;
                let b_upd = b.outdated && !b.pinned;
                let a_cask = a.kind == PackageKind::Cask;
                let b_cask = b.kind == PackageKind::Cask;
                let a_icon = self.icon_cache.contains_key(&(a.name.clone(), a.kind));
                let b_icon = self.icon_cache.contains_key(&(b.name.clone(), b.kind));
                b_upd
                    .cmp(&a_upd)
                    .then_with(|| b_cask.cmp(&a_cask))
                    .then_with(|| b_icon.cmp(&a_icon))
                    .then_with(|| a.display_name.to_lowercase().cmp(&b.display_name.to_lowercase()))
                    .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
            });
        }
        let filtered: Vec<&Package> = scored.into_iter().map(|(_, p)| p).collect();
        let shown_cnt = filtered.len();

        let subtitle = if total_outdated > 0 {
            format!(
                "{} packages managed locally • {total_outdated} update{} available",
                self.installed.len(),
                if total_outdated == 1 { "" } else { "s" }
            )
        } else {
            format!("{} packages managed locally", self.installed.len())
        };

        let mut filter_chips = row![
            button(text(format!("Graphical Apps ({c_cnt})")).size(12))
                .padding([6, 13])
                .style(theme::pill_tab_style(
                    dark,
                    self.library_kind_filter == KindFilter::Casks
                ))
                .on_press(Message::LibraryKindFilterChanged(KindFilter::Casks)),
            button(text(format!("Terminal Tools ({f_cnt})")).size(12))
                .padding([6, 13])
                .style(theme::pill_tab_style(
                    dark,
                    self.library_kind_filter == KindFilter::Formulae
                ))
                .on_press(Message::LibraryKindFilterChanged(KindFilter::Formulae)),
            button(text(format!("All ({all_cnt})")).size(12))
                .padding([6, 13])
                .style(theme::pill_tab_style(
                    dark,
                    self.library_kind_filter == KindFilter::All
                ))
                .on_press(Message::LibraryKindFilterChanged(KindFilter::All)),
        ]
        .spacing(6)
        .align_y(Alignment::Center);

        if outdated_cnt > 0 || self.library_status_filter == LibraryStatusFilter::Outdated {
            let active = self.library_status_filter == LibraryStatusFilter::Outdated;
            let next = if active {
                LibraryStatusFilter::All
            } else {
                LibraryStatusFilter::Outdated
            };
            filter_chips = filter_chips.push(
                button(text(format!("Updates ({outdated_cnt})")).size(12))
                    .padding([6, 13])
                    .style(theme::soft_pill_button_style(
                        dark,
                        active,
                        c.warning,
                        c.warning_soft,
                    ))
                    .on_press(Message::LibraryStatusFilterChanged(next)),
            );
        }

        if pinned_cnt > 0 || self.library_status_filter == LibraryStatusFilter::Pinned {
            let active = self.library_status_filter == LibraryStatusFilter::Pinned;
            let next = if active {
                LibraryStatusFilter::All
            } else {
                LibraryStatusFilter::Pinned
            };
            filter_chips = filter_chips.push(
                button(text(format!("Pinned ({pinned_cnt})")).size(12))
                    .padding([6, 13])
                    .style(theme::pill_tab_style(dark, active))
                    .on_press(Message::LibraryStatusFilterChanged(next)),
            );
        }

        let header = column![
            row![
                column![
                    text("Installed").size(26).color(c.text_primary),
                    text(subtitle).size(12).color(c.text_muted),
                ]
                .spacing(3),
                horizontal_space(),
                row![
                    text(format!("{shown_cnt} shown")).size(12).color(c.text_muted),
                    self.view_select_mode_button(),
                    self.view_mode_toggle(),
                    button(text("Refresh").size(12))
                        .style(theme::pill_tab_style(dark, false))
                        .padding([6, 14])
                        .on_press(Message::RefreshInstalled),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
            {
                let mut search_row = row![
                    text_input("Filter installed apps & tools...", &self.library_search_query)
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
                            .style(theme::pill_tab_style(dark, false))
                            .padding([8, 14])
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
            filter_chips,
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
                container(
                    column![
                        text("No installed packages match this filter.")
                            .size(14)
                            .color(c.text_primary),
                        text("Try switching category tabs, scope, or clearing the search query.")
                            .size(12)
                            .color(c.text_muted),
                    ]
                    .spacing(4),
                )
                .padding(24)
                .width(Length::Fill)
                .style(theme::card_style(dark)),
            )
        } else {
            let items: Vec<(&Package, bool)> = filtered.into_iter().map(|p| (p, true)).collect();
            self.view_package_collection(items)
        };

        let mut root = column![
            header,
            scrollable(list_col.padding(Padding {
                top: 2.0,
                right: 12.0,
                bottom: 8.0,
                left: 0.0,
            }))
            .direction(theme::thin_scrollbar())
            .style(theme::scrollbar_style(dark))
            .height(Length::Fill)
        ]
        .spacing(12);

        if let Some(bar) = self.view_selection_bar() {
            root = root.push(bar);
        }

        root.into()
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
                            self.view_package_icon(pkg, 40.0, 16.0),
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
                    .padding([12, 14])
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
