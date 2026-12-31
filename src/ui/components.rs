use iced::widget::{
    button, checkbox, column, container, horizontal_rule, horizontal_space, image, row, scrollable,
    text, Column, Row,
};
use iced::{Alignment, Element, Length, Padding};

use crate::types::{Package, PackageKind, ViewMode};

use super::{theme, BrewLinuxApp, Message, PackageJobAction};

impl BrewLinuxApp {
    fn view_busy_badge<'a>(
        &self,
        action: PackageJobAction,
        font_size: f32,
        pad: [u16; 2],
    ) -> Element<'a, Message> {
        let c = theme::colors(self.dark_mode);
        let (fg, bg) = if action == PackageJobAction::Uninstalling {
            (c.danger, c.danger_soft)
        } else {
            (c.accent, c.accent_soft)
        };
        container(text(action.label()).size(font_size).color(fg))
            .padding(pad)
            .style(theme::badge_style(bg))
            .into()
    }

    pub(super) fn view_upgrade_action<'a>(
        &self,
        pkg: &Package,
        font_size: f32,
        pad: [u16; 2],
    ) -> Element<'a, Message> {
        let dark = self.dark_mode;
        let c = theme::colors(dark);
        if let Some(action) = self.package_busy_action(pkg) {
            self.view_busy_badge(action, font_size, pad)
        } else if pkg.pinned {
            container(text("Pinned").size(font_size).color(c.text_muted))
                .padding(pad)
                .style(theme::badge_style(c.bg_card_hover))
                .into()
        } else {
            button(text("Upgrade").size(font_size))
                .style(theme::accent_button_style(dark))
                .padding(pad)
                .on_press(Message::UpgradePackage(pkg.install_target(), pkg.kind))
                .into()
        }
    }

    pub(super) fn view_update_actions<'a>(&self) -> Element<'a, Message> {
        let dark = self.dark_mode;
        let checking = self.is_checking_updates();
        let mut check_btn = button(
            text(if checking {
                "Checking..."
            } else {
                "Check for Updates"
            })
            .size(13),
        )
        .style(theme::secondary_button_style(dark))
        .padding([8, 14]);
        if !checking {
            check_btn = check_btn.on_press(Message::RunBrewUpdate);
        }

        let mut actions = row![check_btn].spacing(10).align_y(Alignment::Center);
        let has_outdated = self.installed.iter().any(|p| p.outdated && !p.pinned);
        if has_outdated || self.is_upgrading_all() {
            actions = actions.push(self.view_upgrade_all_button([8, 14]));
        }
        actions.into()
    }

    pub(super) fn view_upgrade_all_button<'a>(&self, pad: [u16; 2]) -> Element<'a, Message> {
        let dark = self.dark_mode;
        let (busy_count, remaining) = self.upgrade_all_counts();
        if self.is_upgrading_all() || (busy_count > 0 && remaining == 0) {
            button(text("Upgrading...").size(13))
                .style(theme::accent_button_style(dark))
                .padding(pad)
                .into()
        } else if busy_count > 0 && remaining > 0 {
            button(text(format!("Upgrade Rest ({remaining})")).size(13))
                .style(theme::accent_button_style(dark))
                .padding(pad)
                .on_press(Message::RunUpgradeAll)
                .into()
        } else {
            button(text("Upgrade All").size(13))
                .style(theme::accent_button_style(dark))
                .padding(pad)
                .on_press(Message::RunUpgradeAll)
                .into()
        }
    }

    fn view_row_card_action<'a>(
        &self,
        pkg: &Package,
        is_installed: bool,
        pad: [u16; 2],
    ) -> Option<Element<'a, Message>> {
        let dark = self.dark_mode;
        if let Some(action) = self.package_busy_action(pkg) {
            Some(self.view_busy_badge(action, 11.0, pad))
        } else if pkg.outdated {
            Some(self.view_upgrade_action(pkg, 11.0, pad))
        } else if !is_installed {
            let install_target = pkg.install_target();
            Some(
                button(text("Install").size(11))
                    .style(theme::secondary_button_style(dark))
                    .padding(pad)
                    .on_press(Message::InstallPackage(install_target, pkg.kind))
                    .into(),
            )
        } else {
            None
        }
    }

    pub(super) fn view_maintenance_actions<'a>(
        &self,
        font_size: f32,
        pad: [u16; 2],
    ) -> Element<'a, Message> {
        let dark = self.dark_mode;
        row![
            button(text("Health Check").size(font_size))
                .style(theme::secondary_button_style(dark))
                .padding(pad)
                .on_press(Message::RunDoctor),
            button(text("Check Cache Size").size(font_size))
                .style(theme::secondary_button_style(dark))
                .padding(pad)
                .on_press(Message::CheckCleanupPreview),
            button(text("Clear Cache").size(font_size))
                .style(theme::secondary_button_style(dark))
                .padding(pad)
                .on_press(Message::RunCleanup),
            button(text("Backup Package List").size(font_size))
                .style(theme::secondary_button_style(dark))
                .padding(pad)
                .on_press(Message::ExportBrewfile),
        ]
        .spacing(8)
        .into()
    }

    fn source_badge_label(pkg: &Package) -> &str {
        match pkg.tap.as_str() {
            "homebrew/core" => "core",
            "homebrew/cask" => "cask",
            other => other,
        }
    }

    fn view_select_toggle<'a>(
        &self,
        pkg: &Package,
        is_installed: bool,
        batch_selected: bool,
    ) -> Element<'a, Message> {
        let glyph = if !batch_selected {
            ""
        } else if is_installed {
            "×"
        } else {
            "✓"
        };
        button(
            container(text(glyph).size(12))
                .width(Length::Fill)
                .height(Length::Fill)
                .align_x(Alignment::Center)
                .align_y(Alignment::Center),
        )
        .width(Length::Fixed(24.0))
        .height(Length::Fixed(24.0))
        .padding(0)
        .style(theme::select_circle_style(
            self.dark_mode,
            batch_selected,
            is_installed,
        ))
        .on_press(Message::ToggleBatchSelect(pkg.install_target(), pkg.kind))
        .into()
    }

    fn view_package_badges<'a>(
        &self,
        pkg: &'a Package,
        is_installed: bool,
        batch_selected: bool,
        font_size: f32,
        pad: [u16; 2],
    ) -> Row<'a, Message> {
        let c = theme::colors(self.dark_mode);
        let (kind_fg, kind_bg) = if pkg.kind == PackageKind::Cask {
            (c.cask, c.cask_soft)
        } else {
            (c.formula, c.formula_soft)
        };
        let is_custom_tap = pkg.is_custom_tap();
        let mut badges = row![
            container(text(pkg.kind.label()).size(font_size).color(kind_fg))
                .padding(pad)
                .style(theme::badge_style(kind_bg)),
            container(
                text(Self::source_badge_label(pkg))
                    .size(font_size)
                    .color(if is_custom_tap {
                        c.accent
                    } else {
                        c.text_muted
                    })
            )
            .padding(pad)
            .style(theme::badge_style(if is_custom_tap {
                c.accent_soft
            } else {
                c.bg_card_hover
            })),
        ]
        .spacing(5);

        if batch_selected {
            let (label, fg, bg) = if is_installed {
                ("Will remove", c.danger, c.danger_soft)
            } else {
                ("Will install", c.accent, c.accent_soft)
            };
            badges = badges.push(
                container(text(label).size(font_size).color(fg))
                    .padding(pad)
                    .style(theme::badge_style(bg)),
            );
        } else if pkg.outdated && !pkg.pinned {
            badges = badges.push(
                container(text("Update available").size(font_size).color(c.warning))
                    .padding(pad)
                    .style(theme::badge_style(c.warning_soft)),
            );
        } else if is_installed {
            badges = badges.push(
                container(text("Installed").size(font_size).color(c.success))
                    .padding(pad)
                    .style(theme::badge_style(c.success_soft)),
            );
        }

        if pkg.pinned {
            badges = badges.push(
                container(text("Pinned").size(font_size).color(c.text_muted))
                    .padding(pad)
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
                    .size(font_size)
                    .color(c.danger),
                )
                .padding(pad)
                .style(theme::badge_style(c.danger_soft)),
            );
        }

        badges
    }

    pub(super) fn view_package_row<'a>(
        &self,
        pkg: &'a Package,
        is_installed: bool,
    ) -> Element<'a, Message> {
        let dark = self.dark_mode;
        let c = theme::colors(dark);

        let is_selected = self
            .selected_package
            .as_ref()
            .map(|(n, k)| {
                k == &pkg.kind && (n == &pkg.full_name || (!pkg.is_custom_tap() && n == &pkg.name))
            })
            .unwrap_or(false);
        let batch_selected = self.is_batch_selected(pkg);
        let show_select = self.select_mode || !self.batch_selected.is_empty();

        let icon_box = self.view_package_icon(pkg, 40.0, 16.0);
        let badges = self.view_package_badges(pkg, is_installed, batch_selected, 10.5, [2, 8]);

        let desc = pkg.description.as_deref().unwrap_or("");
        let version = pkg
            .installed_version
            .as_deref()
            .or(pkg.stable_version.as_deref())
            .unwrap_or("");

        let mut right_col = Row::new().spacing(8).align_y(Alignment::Center);
        if !version.is_empty() && !batch_selected {
            right_col = right_col.push(
                container(text(version).size(11).color(c.text_muted))
                    .padding([3, 9])
                    .style(theme::badge_style(c.bg_card_hover)),
            );
        }
        if !show_select {
            if let Some(action_el) = self.view_row_card_action(pkg, is_installed, [5, 11]) {
                right_col = right_col.push(action_el);
            }
        }
        if show_select {
            right_col = right_col.push(self.view_select_toggle(pkg, is_installed, batch_selected));
        }

        let content = row![
            icon_box,
            column![
                row![
                    text(&pkg.display_name).size(14.5).color(c.text_primary),
                    badges,
                ]
                .spacing(8)
                .align_y(Alignment::Center),
                container(text(desc).size(12).color(c.text_muted))
                    .height(Length::Fixed(17.0))
                    .clip(true),
            ]
            .spacing(3)
            .width(Length::Fill),
            right_col,
        ]
        .align_y(Alignment::Center)
        .spacing(12);

        let on_press_msg = if self.select_mode {
            Message::ToggleBatchSelect(pkg.install_target(), pkg.kind)
        } else {
            Message::SelectPackage(pkg.full_name.clone(), pkg.kind)
        };

        button(content)
            .padding([10, 14])
            .width(Length::Fill)
            .style(theme::row_card_button_style(
                dark,
                is_selected,
                batch_selected,
                is_installed,
            ))
            .on_press(on_press_msg)
            .into()
    }

    pub(super) fn view_package_icon<'a>(
        &self,
        pkg: &Package,
        size: f32,
        glyph_size: f32,
    ) -> Element<'a, Message> {
        let dark = self.dark_mode;
        let c = theme::colors(dark);
        let (glyph, kind_fg, kind_bg) = if pkg.kind == PackageKind::Cask {
            ("C", c.cask, c.cask_soft)
        } else {
            ("F", c.formula, c.formula_soft)
        };

        if let Some(handle) = self.icon_cache.get(&(pkg.name.clone(), pkg.kind)) {
            container(
                image(handle.clone())
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .content_fit(iced::ContentFit::Contain),
            )
            .width(size)
            .height(size)
            .align_x(Alignment::Center)
            .align_y(Alignment::Center)
            .into()
        } else {
            container(text(glyph).size(glyph_size).color(kind_fg))
                .width(size)
                .height(size)
                .align_x(Alignment::Center)
                .align_y(Alignment::Center)
                .style(theme::icon_tile_style(kind_bg))
                .into()
        }
    }

    pub(super) fn view_mode_toggle(&self) -> Element<'_, Message> {
        let dark = self.dark_mode;
        row![
            button(text("Grid").size(12))
                .padding([6, 12])
                .style(theme::pill_tab_style(dark, self.view_mode == ViewMode::Grid))
                .on_press(Message::ViewModeChanged(ViewMode::Grid)),
            button(text("List").size(12))
                .padding([6, 12])
                .style(theme::pill_tab_style(dark, self.view_mode == ViewMode::List))
                .on_press(Message::ViewModeChanged(ViewMode::List)),
        ]
        .spacing(4)
        .into()
    }

    pub(super) fn view_select_mode_button(&self) -> Element<'_, Message> {
        let active = self.select_mode || !self.batch_selected.is_empty();
        let label = if active { "Done" } else { "Select" };
        button(text(label).size(12))
            .padding([6, 14])
            .style(theme::pill_tab_style(self.dark_mode, active))
            .on_press(Message::ToggleSelectMode)
            .into()
    }

    pub(super) fn view_package_card<'a>(
        &self,
        pkg: &'a Package,
        is_installed: bool,
    ) -> Element<'a, Message> {
        let dark = self.dark_mode;
        let c = theme::colors(dark);

        let is_selected = self
            .selected_package
            .as_ref()
            .map(|(n, k)| {
                k == &pkg.kind && (n == &pkg.full_name || (!pkg.is_custom_tap() && n == &pkg.name))
            })
            .unwrap_or(false);
        let batch_selected = self.is_batch_selected(pkg);
        let show_select = self.select_mode || !self.batch_selected.is_empty();

        // Prominent 52px icon on the left, matching CachyOS AppCard layout.
        let icon_box = self.view_package_icon(pkg, 52.0, 21.0);
        let badges = self.view_package_badges(pkg, is_installed, batch_selected, 10.0, [2, 8]);

        let desc = pkg.description.as_deref().unwrap_or("");
        let version = pkg
            .installed_version
            .as_deref()
            .or(pkg.stable_version.as_deref())
            .unwrap_or("");

        let mut title_row = row![
            container(text(&pkg.display_name).size(15).color(c.text_primary))
                .width(Length::Fill)
                .clip(true),
        ]
        .spacing(8)
        .align_y(Alignment::Center);

        if show_select {
            title_row = title_row.push(self.view_select_toggle(pkg, is_installed, batch_selected));
        } else if !version.is_empty() {
            title_row = title_row.push(
                container(text(version).size(10.5).color(c.text_muted))
                    .padding([2, 8])
                    .style(theme::badge_style(c.bg_card_hover)),
            );
        }

        let mut footer_row = row![badges, horizontal_space()]
            .spacing(6)
            .align_y(Alignment::Center);

        if !show_select {
            if let Some(action_el) = self.view_row_card_action(pkg, is_installed, [4, 10]) {
                footer_row = footer_row.push(action_el);
            }
        }

        let text_col = column![
            title_row,
            container(text(desc).size(12).color(c.text_muted))
                .height(Length::Fixed(34.0))
                .clip(true),
            footer_row,
        ]
        .spacing(5)
        .width(Length::Fill);

        let content = row![icon_box, text_col]
            .spacing(14)
            .align_y(Alignment::Center)
            .height(Length::Fill);

        let on_press_msg = if self.select_mode {
            Message::ToggleBatchSelect(pkg.install_target(), pkg.kind)
        } else {
            Message::SelectPackage(pkg.full_name.clone(), pkg.kind)
        };

        button(content)
            .padding([12, 14])
            .width(Length::FillPortion(1))
            .height(Length::Fixed(116.0))
            .style(theme::row_card_button_style(
                dark,
                is_selected,
                batch_selected,
                is_installed,
            ))
            .on_press(on_press_msg)
            .into()
    }

    pub(super) fn view_package_collection<'a>(
        &self,
        items: Vec<(&'a Package, bool)>,
    ) -> Column<'a, Message> {
        match self.view_mode {
            ViewMode::List => {
                let mut col = Column::new().spacing(8);
                for (pkg, is_inst) in items {
                    col = col.push(self.view_package_row(pkg, is_inst));
                }
                col
            }
            ViewMode::Grid => {
                let cols = if self.selected_package.is_some() { 1 } else { 2 };
                let mut grid = Column::new().spacing(12);
                for chunk in items.chunks(cols) {
                    let mut row_items = Row::new().spacing(12);
                    for (pkg, is_inst) in chunk {
                        row_items = row_items.push(self.view_package_card(pkg, *is_inst));
                    }
                    for _ in chunk.len()..cols {
                        row_items =
                            row_items.push(horizontal_space().width(Length::FillPortion(1)));
                    }
                    grid = grid.push(row_items);
                }
                grid
            }
        }
    }

    pub(super) fn view_selection_bar(&self) -> Option<Element<'_, Message>> {
        if self.batch_selected.is_empty() {
            return None;
        }
        let dark = self.dark_mode;
        let c = theme::colors(dark);
        let remove_targets = self.batch_remove_targets();
        let install_targets = self.batch_install_targets();
        let remove_cnt = remove_targets.len();
        let install_cnt = install_targets.len();
        let total = remove_cnt + install_cnt;
        if total == 0 {
            return None;
        }
        let for_removal_only = remove_cnt > 0 && install_cnt == 0;
        let has_remove_cask = remove_targets.iter().any(|(_, k)| *k == PackageKind::Cask);

        let mut names: Vec<String> = remove_targets
            .iter()
            .chain(install_targets.iter())
            .map(|(t, _)| t.rsplit('/').next().unwrap_or(t).to_string())
            .collect();
        let extra = names.len().saturating_sub(5);
        names.truncate(5);
        let summary_names = if extra > 0 {
            format!("{}, +{extra} more", names.join(", "))
        } else {
            names.join(", ")
        };

        let mut actions = Row::new().spacing(8).align_y(Alignment::Center);
        if self.confirm_batch_remove && remove_cnt > 0 {
            if has_remove_cask {
                actions = actions.push(
                    checkbox("Include --zap for casks", self.batch_remove_zap)
                        .size(16)
                        .style(theme::checkbox_style(dark))
                        .on_toggle(Message::ToggleBatchRemoveZap),
                );
            }
            actions = actions.push(
                button(text("Cancel").size(12))
                    .padding([7, 14])
                    .style(theme::pill_tab_style(dark, false))
                    .on_press(Message::CancelBatchRemove),
            );
            actions = actions.push(
                button(text(format!("Confirm Remove ({remove_cnt})")).size(12))
                    .padding([7, 16])
                    .style(theme::danger_pill_button_style(dark))
                    .on_press(Message::ConfirmBatchRemove),
            );
        } else {
            actions = actions.push(
                button(text("Clear").size(12))
                    .padding([7, 14])
                    .style(theme::pill_tab_style(dark, false))
                    .on_press(Message::ClearBatchSelection),
            );
            if remove_cnt > 0 {
                let label = if install_cnt > 0 {
                    format!("Remove ({remove_cnt})")
                } else if remove_cnt == 1 {
                    "Remove 1 package".to_string()
                } else {
                    format!("Remove {remove_cnt} packages")
                };
                actions = actions.push(
                    button(text(label).size(12))
                        .padding([7, 16])
                        .style(theme::danger_pill_button_style(dark))
                        .on_press(Message::RequestBatchRemove),
                );
            }
            if install_cnt > 0 {
                let label = if remove_cnt > 0 {
                    format!("Install ({install_cnt})")
                } else if install_cnt == 1 {
                    "Install 1 package".to_string()
                } else {
                    format!("Install {install_cnt} packages")
                };
                actions = actions.push(
                    button(text(label).size(12))
                        .padding([7, 16])
                        .style(theme::pill_tab_style(dark, true))
                        .on_press(Message::BatchInstallSelected),
                );
            }
        }

        let heading = if self.confirm_batch_remove {
            format!("Remove {remove_cnt} selected package(s)?")
        } else if total == 1 {
            "1 package selected".to_string()
        } else {
            format!("{total} packages selected")
        };

        let bar = container(
            row![
                column![
                    text(heading).size(14).color(if self.confirm_batch_remove {
                        c.danger
                    } else {
                        c.text_primary
                    }),
                    container(text(summary_names).size(11.5).color(c.text_muted)).clip(true),
                ]
                .spacing(2)
                .width(Length::Fill),
                actions,
            ]
            .spacing(12)
            .align_y(Alignment::Center),
        )
        .padding([12, 18])
        .width(Length::Fill)
        .style(theme::selection_bar_style(dark, for_removal_only || self.confirm_batch_remove));

        Some(bar.into())
    }

    pub(super) fn view_detail_pane(&self, pkg: Package) -> Element<'_, Message> {
        let dark = self.dark_mode;
        let c = theme::colors(dark);

        let installed = self
            .installed_map()
            .get(&(pkg.tap.clone(), pkg.name.clone(), pkg.kind))
            .copied();

        let is_installed = installed.is_some();
        let is_outdated = installed.map(|p| p.outdated).unwrap_or(false);
        let is_pinned = installed.map(|p| p.pinned).unwrap_or(false);

        let target_name = pkg.install_target();
        let confirming_uninstall = self
            .confirm_uninstall
            .as_ref()
            .map(|(n, k)| n == &target_name && k == &pkg.kind)
            .unwrap_or(false);

        let mut actions = Row::new().spacing(8);
        let mut uninstall_confirm_card: Option<Element<'_, Message>> = None;
        let busy = self.package_busy_action(&pkg);
        if is_installed {
            if confirming_uninstall && busy.is_none() {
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
                            .on_press(Message::UninstallPackage(target_name.clone(), pkg.kind)),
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
                    let upgrade_label = if busy == Some(PackageJobAction::Upgrading) {
                        "Upgrading..."
                    } else {
                        "Upgrade"
                    };
                    let mut btn = button(text(upgrade_label).size(13))
                        .style(theme::accent_button_style(dark))
                        .padding([8, 14]);
                    if busy.is_none() {
                        btn = btn.on_press(Message::UpgradePackage(target_name.clone(), pkg.kind));
                    }
                    actions = actions.push(btn);
                }
                if pkg.kind == PackageKind::Formula {
                    let pin_label = if busy == Some(PackageJobAction::Pinning) {
                        "Updating..."
                    } else if is_pinned {
                        "Unpin"
                    } else {
                        "Pin"
                    };
                    let mut btn = button(text(pin_label).size(13))
                        .style(theme::secondary_button_style(dark))
                        .padding([8, 14]);
                    if busy.is_none() {
                        btn = btn.on_press(Message::PinPackage(
                            target_name.clone(),
                            pkg.kind,
                            !is_pinned,
                        ));
                    }
                    actions = actions.push(btn);
                }
                let reinstall_label = if busy == Some(PackageJobAction::Reinstalling) {
                    "Reinstalling..."
                } else {
                    "Reinstall"
                };
                let mut reinstall_btn = button(text(reinstall_label).size(13))
                    .style(theme::secondary_button_style(dark))
                    .padding([8, 14]);
                if busy.is_none() {
                    reinstall_btn = reinstall_btn
                        .on_press(Message::ReinstallPackage(target_name.clone(), pkg.kind));
                }
                actions = actions.push(reinstall_btn);

                let uninstall_label = if busy == Some(PackageJobAction::Uninstalling) {
                    "Uninstalling..."
                } else {
                    "Uninstall"
                };
                let mut uninstall_btn = button(text(uninstall_label).size(13))
                    .style(button::danger)
                    .padding([8, 14]);
                if busy.is_none() {
                    uninstall_btn =
                        uninstall_btn.on_press(Message::RequestUninstall(target_name, pkg.kind));
                }
                actions = actions.push(uninstall_btn);
            }
        } else if pkg.kind == PackageKind::Cask && self.untrusted_taps.contains(&pkg.tap) {
            actions = actions.push(
                button(text(format!("Trust {} to Install", pkg.tap)).size(13))
                    .style(theme::accent_button_style(dark))
                    .padding([8, 14])
                    .on_press(Message::TrustTap(pkg.tap.clone())),
            );
        } else {
            let install_target = pkg.install_target();
            let install_label = if busy == Some(PackageJobAction::Installing) {
                "Installing..."
            } else {
                "Install"
            };
            let mut install_btn = button(text(install_label).size(13))
                .style(theme::accent_button_style(dark))
                .padding([8, 14]);
            if busy.is_none() {
                install_btn =
                    install_btn.on_press(Message::InstallPackage(install_target, pkg.kind));
            }
            actions = actions.push(install_btn);
        }

        let is_official_tap = !pkg.is_custom_tap();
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

        let detail_icon = self.view_package_icon(&pkg, 42.0, 18.0);

        let is_dep = installed
            .map(|p| p.installed_as_dependency)
            .unwrap_or(false);
        let mut status_badges = row![
            container(text(pkg.kind.detail_label()).size(11).color(kind_fg))
                .padding([2, 7])
                .style(theme::badge_style(kind_bg)),
            text(pkg.tap.clone()).size(12).color(c.text_muted),
        ]
        .spacing(6)
        .align_y(Alignment::Center);
        if pkg.disabled {
            status_badges = status_badges.push(
                container(text("Disabled").size(10).color(c.danger))
                    .padding([2, 6])
                    .style(theme::badge_style(c.danger_soft)),
            );
        } else if pkg.deprecated {
            status_badges = status_badges.push(
                container(text("Deprecated").size(10).color(c.warning))
                    .padding([2, 6])
                    .style(theme::badge_style(c.warning_soft)),
            );
        }
        if is_outdated {
            status_badges = status_badges.push(
                container(text("Outdated").size(10).color(c.warning))
                    .padding([2, 6])
                    .style(theme::badge_style(c.warning_soft)),
            );
        }
        if is_pinned {
            status_badges = status_badges.push(
                container(text("Pinned").size(10).color(c.text_muted))
                    .padding([2, 6])
                    .style(theme::badge_style(c.bg_card_hover)),
            );
        }
        if is_dep {
            status_badges = status_badges.push(
                container(text("Dependency").size(10).color(c.text_muted))
                    .padding([2, 6])
                    .style(theme::badge_style(c.bg_card_hover)),
            );
        }

        let mut col = Column::new()
            .spacing(12)
            .push(
                row![
                    detail_icon,
                    column![
                        text(pkg.display_name.clone()).size(20).color(c.text_primary),
                        status_badges,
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
        if pkg.disabled || pkg.deprecated {
            let (msg, fg, bg) = if pkg.disabled {
                (
                    "This package is marked disabled by Homebrew and may fail to install.",
                    c.danger,
                    c.danger_soft,
                )
            } else {
                (
                    "This package is deprecated upstream and may be removed in the future.",
                    c.warning,
                    c.warning_soft,
                )
            };
            col = col.push(
                container(text(msg).size(12).color(fg))
                    .padding(10)
                    .width(Length::Fill)
                    .style(theme::badge_style(bg)),
            );
        }
        if let Some(confirm_card) = uninstall_confirm_card {
            col = col.push(confirm_card);
        }
        col = col.push(links_row).push(horizontal_rule(1));

        if let Some((active_job, _)) = self.package_matching_job(&pkg) {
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

        let required_by = self.reverse_dependencies(&pkg);
        if !required_by.is_empty() {
            let mut rev_col = Column::new().spacing(6);
            rev_col = rev_col.push(
                text(format!("Required By ({})", required_by.len()))
                    .size(13)
                    .color(c.text_primary),
            );
            for parent in required_by {
                rev_col = rev_col.push(
                    button(text(parent.display_name.clone()).size(12))
                        .style(theme::secondary_button_style(dark))
                        .padding([4, 10])
                        .width(Length::Fill)
                        .on_press(Message::SelectPackage(
                            parent.full_name.clone(),
                            parent.kind,
                        )),
                );
            }
            col = col.push(rev_col);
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

    pub(super) fn view_progress_bar(&self, progress: f32, height: f32) -> Element<'_, Message> {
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
