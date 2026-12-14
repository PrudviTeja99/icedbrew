use std::collections::HashSet;

use iced::widget::{
    button, checkbox, column, container, horizontal_space, pick_list, row, scrollable, text,
    text_input, Column,
};
use iced::{Alignment, Element, Length, Padding};

use crate::types::{search_score, KindFilter, LinuxArchFilter, Package, PackageKind};

use super::{theme, BrewLinuxApp, Message, SEARCH_INPUT_ID};

impl BrewLinuxApp {
    pub(super) fn view_discover(&self) -> Element<'_, Message> {
        let dark = self.dark_mode;
        let c = theme::colors(dark);

        let active_tap = self.tap_filter.as_deref();
        let (all_cnt, f_cnt, c_cnt) = if let Some(cat) = &self.catalog {
            let mut f = 0usize;
            let mut c_count = 0usize;
            for p in self
                .custom_tap_packages
                .iter()
                .chain(cat.packages.iter())
                .filter(|p| active_tap.is_none_or(|t| p.tap == t))
            {
                match p.kind {
                    PackageKind::Formula => f += 1,
                    PackageKind::Cask => c_count += 1,
                }
            }
            (f + c_count, f, c_count)
        } else {
            (0, 0, 0)
        };

        let mut unique_taps: Vec<String> = self
            .taps
            .iter()
            .chain(self.custom_tap_packages.iter().map(|p| &p.tap))
            .cloned()
            .collect();
        unique_taps.push("homebrew/cask".to_string());
        unique_taps.push("homebrew/core".to_string());
        unique_taps.sort();
        unique_taps.dedup();
        let mut tap_options = Vec::with_capacity(1 + unique_taps.len());
        tap_options.push("All Taps".to_string());
        tap_options.extend(unique_taps);
        let selected_tap = self
            .tap_filter
            .as_ref()
            .filter(|t| tap_options.contains(t))
            .cloned()
            .unwrap_or_else(|| "All Taps".to_string());

        let kind_tabs = row![
            button(text(format!("Graphical Apps ({c_cnt})")).size(12))
                .padding([6, 12])
                .style(theme::pill_tab_style(dark, self.kind_filter == KindFilter::Casks))
                .on_press(Message::KindFilterChanged(KindFilter::Casks)),
            button(text(format!("Terminal Tools ({f_cnt})")).size(12))
                .padding([6, 12])
                .style(theme::pill_tab_style(
                    dark,
                    self.kind_filter == KindFilter::Formulae
                ))
                .on_press(Message::KindFilterChanged(KindFilter::Formulae)),
            button(text(format!("All ({all_cnt})")).size(12))
                .padding([6, 12])
                .style(theme::pill_tab_style(dark, self.kind_filter == KindFilter::All))
                .on_press(Message::KindFilterChanged(KindFilter::All)),
        ]
        .spacing(6);

        let mut header = column![
            row![
                column![
                    text("Discover Linux Packages").size(26).color(c.text_primary),
                    text("Browse desktop apps (Casks) and terminal tools (Formulae) compatible with Linux")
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
                search_row = search_row.push(
                    pick_list(
                        tap_options,
                        Some(selected_tap),
                        Message::TapFilterChanged,
                    )
                    .style(theme::pick_list_style(dark))
                    .menu_style(theme::menu_style(dark))
                    .padding(10),
                );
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
                self.view_mode_toggle(),
            ]
            .spacing(12)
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

        let q = self.search_query.trim();
        let installed_keys: HashSet<(String, PackageKind)> = self
            .installed
            .iter()
            .map(|p| (p.name.clone(), p.kind))
            .collect();

        let mut scored: Vec<(u8, &Package)> = self
            .custom_tap_packages
            .iter()
            .chain(cat.packages.iter())
            .filter(|p| active_tap.is_none_or(|t| p.tap == t))
            .filter(|p| self.kind_filter.matches(p.kind))
            .filter(|p| self.arch_filter.matches(&p.linux_arches))
            .filter(|p| !self.hide_deprecated || (!p.deprecated && !p.disabled))
            .filter_map(|p| search_score(p, q).map(|score| (score, p)))
            .collect();

        scored.sort_by(|(sa, a), (sb, b)| {
            sa.cmp(sb)
                .then_with(|| a.display_name.to_lowercase().cmp(&b.display_name.to_lowercase()))
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
                .then_with(|| a.tap.cmp(&b.tap))
        });
        let filtered: Vec<&Package> = scored.into_iter().map(|(_, p)| p).collect();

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

        let items: Vec<(&Package, bool)> = filtered
            .iter()
            .take(self.discover_limit)
            .map(|pkg| (*pkg, installed_keys.contains(&(pkg.name.clone(), pkg.kind))))
            .collect();
        let mut list_col = self.view_package_collection(items);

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
}
