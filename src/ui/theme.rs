use iced::overlay::menu;
use iced::widget::{button, checkbox, container, pick_list, scrollable, text_input};
use iced::{Border, Color, Shadow, Theme, Vector};

pub fn rgb8(r: u8, g: u8, b: u8) -> Color {
    Color::from_rgba(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, 1.0)
}

fn rgba8(r: u8, g: u8, b: u8, a: f32) -> Color {
    Color::from_rgba(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, a)
}

#[derive(Clone, Copy)]
pub struct AppColors {
    pub bg_canvas: Color,
    pub bg_sidebar: Color,
    pub bg_card: Color,
    pub bg_card_hover: Color,
    pub bg_terminal: Color,
    pub border: Color,
    pub text_primary: Color,
    pub text_muted: Color,
    pub accent: Color,
    pub accent_soft: Color,
    pub success: Color,
    pub success_soft: Color,
    pub warning: Color,
    pub warning_soft: Color,
    pub danger: Color,
    pub danger_soft: Color,
    pub formula: Color,
    pub formula_soft: Color,
    pub cask: Color,
    pub cask_soft: Color,
}

pub fn colors(dark: bool) -> AppColors {
    if dark {
        AppColors {
            bg_canvas: rgb8(15, 19, 26),
            bg_sidebar: rgb8(20, 25, 35),
            bg_card: rgb8(26, 32, 44),
            bg_card_hover: rgb8(33, 41, 56),
            bg_terminal: rgb8(11, 14, 20),
            border: rgb8(42, 51, 68),
            text_primary: rgb8(237, 242, 247),
            text_muted: rgb8(148, 163, 184),
            accent: rgb8(245, 158, 11),
            accent_soft: rgba8(245, 158, 11, 0.16),
            success: rgb8(16, 185, 129),
            success_soft: rgba8(16, 185, 129, 0.16),
            warning: rgb8(251, 191, 36),
            warning_soft: rgba8(251, 191, 36, 0.16),
            danger: rgb8(239, 68, 68),
            danger_soft: rgba8(239, 68, 68, 0.16),
            formula: rgb8(56, 189, 248),
            formula_soft: rgba8(56, 189, 248, 0.16),
            cask: rgb8(167, 139, 250),
            cask_soft: rgba8(167, 139, 250, 0.18),
        }
    } else {
        AppColors {
            bg_canvas: rgb8(244, 246, 250),
            bg_sidebar: rgb8(255, 255, 255),
            bg_card: rgb8(255, 255, 255),
            bg_card_hover: rgb8(248, 250, 252),
            bg_terminal: rgb8(17, 24, 39),
            border: rgb8(226, 232, 240),
            text_primary: rgb8(15, 23, 42),
            text_muted: rgb8(100, 116, 139),
            accent: rgb8(217, 119, 6),
            accent_soft: rgba8(245, 158, 11, 0.15),
            success: rgb8(5, 150, 105),
            success_soft: rgba8(16, 185, 129, 0.14),
            warning: rgb8(217, 119, 6),
            warning_soft: rgba8(245, 158, 11, 0.14),
            danger: rgb8(220, 38, 38),
            danger_soft: rgba8(239, 68, 68, 0.14),
            formula: rgb8(2, 132, 199),
            formula_soft: rgba8(56, 189, 248, 0.15),
            cask: rgb8(124, 58, 237),
            cask_soft: rgba8(139, 92, 246, 0.15),
        }
    }
}

pub fn canvas_style(dark: bool) -> impl Fn(&Theme) -> container::Style {
    let c = colors(dark);
    move |_| container::Style {
        background: Some(c.bg_canvas.into()),
        text_color: Some(c.text_primary),
        ..Default::default()
    }
}

pub fn sidebar_style(dark: bool) -> impl Fn(&Theme) -> container::Style {
    let c = colors(dark);
    move |_| container::Style {
        background: Some(c.bg_sidebar.into()),
        border: Border {
            color: c.border,
            width: 1.0,
            radius: 0.0.into(),
        },
        ..Default::default()
    }
}

pub fn card_style(dark: bool) -> impl Fn(&Theme) -> container::Style {
    let c = colors(dark);
    move |_| container::Style {
        background: Some(c.bg_card.into()),
        border: Border {
            color: c.border,
            width: 1.0,
            radius: 10.0.into(),
        },
        shadow: Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, if dark { 0.2 } else { 0.05 }),
            offset: Vector::new(0.0, 2.0),
            blur_radius: 6.0,
        },
        ..Default::default()
    }
}

pub fn terminal_style(dark: bool) -> impl Fn(&Theme) -> container::Style {
    let c = colors(dark);
    move |_| container::Style {
        background: Some(c.bg_terminal.into()),
        text_color: Some(rgb8(226, 232, 240)),
        border: Border {
            color: c.border,
            width: 1.0,
            radius: 8.0.into(),
        },
        ..Default::default()
    }
}

pub fn badge_style(bg: Color) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(bg.into()),
        border: Border {
            radius: 999.0.into(),
            ..Default::default()
        },
        ..Default::default()
    }
}

pub fn icon_tile_style(bg: Color) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(bg.into()),
        border: Border {
            radius: 12.0.into(),
            ..Default::default()
        },
        ..Default::default()
    }
}

pub fn selection_bar_style(
    dark: bool,
    for_removal: bool,
) -> impl Fn(&Theme) -> container::Style {
    let c = colors(dark);
    move |_| container::Style {
        background: Some(c.bg_card.into()),
        border: Border {
            color: if for_removal { c.danger } else { c.accent },
            width: 1.5,
            radius: 14.0.into(),
        },
        shadow: Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, if dark { 0.35 } else { 0.12 }),
            offset: Vector::new(0.0, 4.0),
            blur_radius: 14.0,
        },
        ..Default::default()
    }
}

pub fn select_circle_style(
    dark: bool,
    checked: bool,
    for_removal: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    let c = colors(dark);
    let ink = if for_removal { c.danger } else { c.accent };
    move |_, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let bg = if checked {
            ink
        } else if hovered {
            if for_removal {
                c.danger_soft
            } else {
                c.accent_soft
            }
        } else {
            c.bg_card
        };
        let border_color = if checked || hovered { ink } else { c.text_muted };
        let text_color = if checked {
            if for_removal {
                rgb8(255, 255, 255)
            } else {
                rgb8(17, 24, 39)
            }
        } else {
            border_color
        };
        button::Style {
            background: Some(bg.into()),
            text_color,
            border: Border {
                color: border_color,
                width: if checked { 0.0 } else { 1.5 },
                radius: 999.0.into(),
            },
            ..Default::default()
        }
    }
}

pub fn row_card_button_style(
    dark: bool,
    selected: bool,
    batch_selected: bool,
    for_removal: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    let c = colors(dark);
    let batch_ink = if for_removal { c.danger } else { c.accent };
    let batch_bg = if for_removal {
        c.danger_soft
    } else {
        c.accent_soft
    };
    move |_, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let bg = if batch_selected {
            batch_bg
        } else if selected || hovered {
            c.bg_card_hover
        } else {
            c.bg_card
        };
        let border_color = if batch_selected {
            batch_ink
        } else if selected || hovered {
            c.accent
        } else {
            c.border
        };
        let border_width = if batch_selected || selected {
            1.5
        } else {
            1.0
        };
        button::Style {
            background: Some(bg.into()),
            text_color: c.text_primary,
            border: Border {
                color: border_color,
                width: border_width,
                radius: 12.0.into(),
            },
            shadow: Shadow {
                color: Color::from_rgba(0.0, 0.0, 0.0, if dark { 0.16 } else { 0.04 }),
                offset: Vector::new(0.0, 2.0),
                blur_radius: 6.0,
            },
        }
    }
}

pub fn nav_button_style(dark: bool, active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    let c = colors(dark);
    move |_, status| {
        let bg = if active {
            c.accent_soft
        } else if matches!(status, button::Status::Hovered) {
            c.bg_card_hover
        } else {
            Color::TRANSPARENT
        };
        let text_color = if active { c.accent } else { c.text_primary };
        button::Style {
            background: Some(bg.into()),
            text_color,
            border: Border {
                color: if active { c.accent } else { Color::TRANSPARENT },
                width: if active { 1.0 } else { 0.0 },
                radius: 8.0.into(),
            },
            ..Default::default()
        }
    }
}

pub fn pill_tab_style(dark: bool, active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    let c = colors(dark);
    move |_, status| {
        let bg = if active {
            c.accent
        } else if matches!(status, button::Status::Hovered) {
            c.bg_card_hover
        } else {
            c.bg_card
        };
        let text_color = if active {
            rgb8(17, 24, 39)
        } else {
            c.text_primary
        };
        button::Style {
            background: Some(bg.into()),
            text_color,
            border: Border {
                color: if active { c.accent } else { c.border },
                width: 1.0,
                radius: 999.0.into(),
            },
            ..Default::default()
        }
    }
}

pub fn soft_pill_button_style(
    dark: bool,
    active: bool,
    tint: Color,
    tint_soft: Color,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    let c = colors(dark);
    move |_, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let (bg, border_color, text_color) = if active {
            (tint, tint, rgb8(17, 24, 39))
        } else if hovered {
            (tint_soft, tint, tint)
        } else {
            (c.bg_card, c.border, c.text_primary)
        };
        button::Style {
            background: Some(bg.into()),
            text_color,
            border: Border {
                color: border_color,
                width: 1.0,
                radius: 999.0.into(),
            },
            ..Default::default()
        }
    }
}

pub fn danger_pill_button_style(dark: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    let c = colors(dark);
    move |_, status| {
        let (bg, text_color) = match status {
            button::Status::Hovered => (rgb8(220, 38, 38), rgb8(255, 255, 255)),
            button::Status::Disabled => (c.danger_soft, c.danger),
            _ => (c.danger, rgb8(255, 255, 255)),
        };
        button::Style {
            background: Some(bg.into()),
            text_color,
            border: Border {
                radius: 999.0.into(),
                ..Default::default()
            },
            ..Default::default()
        }
    }
}

pub fn accent_button_style(dark: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    let c = colors(dark);
    move |_, status| {
        let (bg, text_color) = match status {
            button::Status::Hovered => (rgb8(217, 119, 6), rgb8(17, 24, 39)),
            button::Status::Disabled => (c.accent_soft, c.accent),
            _ => (c.accent, rgb8(17, 24, 39)),
        };
        button::Style {
            background: Some(bg.into()),
            text_color,
            border: Border {
                radius: 8.0.into(),
                ..Default::default()
            },
            ..Default::default()
        }
    }
}

pub fn secondary_button_style(dark: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    let c = colors(dark);
    move |_, status| {
        let (bg, border_color, text_color) = match status {
            button::Status::Hovered => (
                if dark {
                    rgb8(46, 56, 76)
                } else {
                    rgb8(226, 232, 240)
                },
                c.text_muted,
                c.text_primary,
            ),
            button::Status::Disabled => (
                if dark {
                    rgb8(26, 32, 46)
                } else {
                    rgb8(248, 250, 252)
                },
                c.border,
                c.text_muted,
            ),
            _ => (
                if dark {
                    rgb8(34, 42, 58)
                } else {
                    rgb8(241, 245, 249)
                },
                c.border,
                c.text_primary,
            ),
        };
        button::Style {
            background: Some(bg.into()),
            text_color,
            border: Border {
                color: border_color,
                width: 1.0,
                radius: 8.0.into(),
            },
            ..Default::default()
        }
    }
}

pub fn thin_scrollbar() -> scrollable::Direction {
    scrollable::Direction::Vertical(
        scrollable::Scrollbar::new()
            .width(6)
            .scroller_width(6)
            .margin(2),
    )
}

pub fn hidden_scrollbar() -> scrollable::Direction {
    scrollable::Direction::Vertical(
        scrollable::Scrollbar::new()
            .width(0)
            .scroller_width(0)
            .margin(0),
    )
}

pub fn scrollbar_style(dark: bool) -> impl Fn(&Theme, scrollable::Status) -> scrollable::Style {
    let c = colors(dark);
    move |_, status| {
        let scroller_color = if matches!(status, scrollable::Status::Active) {
            c.border
        } else {
            c.text_muted
        };
        let rail = scrollable::Rail {
            background: None,
            border: Border::default(),
            scroller: scrollable::Scroller {
                color: scroller_color,
                border: Border {
                    radius: 4.0.into(),
                    ..Default::default()
                },
            },
        };
        scrollable::Style {
            container: container::Style::default(),
            vertical_rail: rail,
            horizontal_rail: rail,
            gap: None,
        }
    }
}

pub fn text_input_style(dark: bool) -> impl Fn(&Theme, text_input::Status) -> text_input::Style {
    let c = colors(dark);
    move |_, status| {
        let border_color = match status {
            text_input::Status::Focused => c.accent,
            text_input::Status::Hovered => c.text_muted,
            _ => c.border,
        };
        text_input::Style {
            background: (if dark { c.bg_canvas } else { rgb8(248, 250, 252) }).into(),
            border: Border {
                color: border_color,
                width: 1.0,
                radius: 8.0.into(),
            },
            icon: c.text_muted,
            placeholder: c.text_muted,
            value: c.text_primary,
            selection: c.accent_soft,
        }
    }
}

pub fn pick_list_style(dark: bool) -> impl Fn(&Theme, pick_list::Status) -> pick_list::Style {
    let c = colors(dark);
    move |_, status| {
        let border_color = match status {
            pick_list::Status::Opened => c.accent,
            pick_list::Status::Hovered => c.text_muted,
            _ => c.border,
        };
        pick_list::Style {
            text_color: c.text_primary,
            placeholder_color: c.text_muted,
            handle_color: c.text_muted,
            background: c.bg_card.into(),
            border: Border {
                color: border_color,
                width: 1.0,
                radius: 8.0.into(),
            },
        }
    }
}

pub fn menu_style(dark: bool) -> impl Fn(&Theme) -> menu::Style {
    let c = colors(dark);
    move |_| menu::Style {
        background: c.bg_card.into(),
        border: Border {
            color: c.border,
            width: 1.0,
            radius: 8.0.into(),
        },
        text_color: c.text_primary,
        selected_text_color: rgb8(17, 24, 39),
        selected_background: c.accent.into(),
    }
}

pub fn checkbox_style(dark: bool) -> impl Fn(&Theme, checkbox::Status) -> checkbox::Style {
    let c = colors(dark);
    move |_, status| {
        let (is_checked, hovered) = match status {
            checkbox::Status::Active { is_checked } => (is_checked, false),
            checkbox::Status::Hovered { is_checked } => (is_checked, true),
            checkbox::Status::Disabled { is_checked } => (is_checked, false),
        };
        checkbox::Style {
            background: if is_checked { c.accent } else { c.bg_card }.into(),
            icon_color: rgb8(17, 24, 39),
            border: Border {
                color: if is_checked {
                    c.accent
                } else if hovered {
                    c.text_muted
                } else {
                    c.border
                },
                width: 1.0,
                radius: 5.0.into(),
            },
            text_color: Some(c.text_primary),
        }
    }
}
