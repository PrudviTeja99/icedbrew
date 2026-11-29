use iced::widget::{button, container};
use iced::{Border, Color, Shadow, Theme, Vector};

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
            bg_canvas: Color::from_rgb8(15, 19, 26),
            bg_sidebar: Color::from_rgb8(20, 25, 35),
            bg_card: Color::from_rgb8(26, 32, 44),
            bg_card_hover: Color::from_rgb8(33, 41, 56),
            bg_terminal: Color::from_rgb8(11, 14, 20),
            border: Color::from_rgb8(42, 51, 68),
            text_primary: Color::from_rgb8(237, 242, 247),
            text_muted: Color::from_rgb8(148, 163, 184),
            accent: Color::from_rgb8(245, 158, 11),
            accent_soft: Color::from_rgba8(245, 158, 11, 0.16),
            success: Color::from_rgb8(16, 185, 129),
            success_soft: Color::from_rgba8(16, 185, 129, 0.16),
            warning: Color::from_rgb8(251, 191, 36),
            warning_soft: Color::from_rgba8(251, 191, 36, 0.16),
            danger: Color::from_rgb8(239, 68, 68),
            danger_soft: Color::from_rgba8(239, 68, 68, 0.16),
            formula: Color::from_rgb8(56, 189, 248),
            formula_soft: Color::from_rgba8(56, 189, 248, 0.16),
            cask: Color::from_rgb8(167, 139, 250),
            cask_soft: Color::from_rgba8(167, 139, 250, 0.18),
        }
    } else {
        AppColors {
            bg_canvas: Color::from_rgb8(244, 246, 250),
            bg_sidebar: Color::from_rgb8(255, 255, 255),
            bg_card: Color::from_rgb8(255, 255, 255),
            bg_card_hover: Color::from_rgb8(248, 250, 252),
            bg_terminal: Color::from_rgb8(17, 24, 39),
            border: Color::from_rgb8(226, 232, 240),
            text_primary: Color::from_rgb8(15, 23, 42),
            text_muted: Color::from_rgb8(100, 116, 139),
            accent: Color::from_rgb8(217, 119, 6),
            accent_soft: Color::from_rgba8(245, 158, 11, 0.15),
            success: Color::from_rgb8(5, 150, 105),
            success_soft: Color::from_rgba8(16, 185, 129, 0.14),
            warning: Color::from_rgb8(217, 119, 6),
            warning_soft: Color::from_rgba8(245, 158, 11, 0.14),
            danger: Color::from_rgb8(220, 38, 38),
            danger_soft: Color::from_rgba8(239, 68, 68, 0.14),
            formula: Color::from_rgb8(2, 132, 199),
            formula_soft: Color::from_rgba8(56, 189, 248, 0.15),
            cask: Color::from_rgb8(124, 58, 237),
            cask_soft: Color::from_rgba8(139, 92, 246, 0.15),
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
        text_color: Some(Color::from_rgb8(226, 232, 240)),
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
            radius: 6.0.into(),
            ..Default::default()
        },
        ..Default::default()
    }
}

pub fn row_card_style(dark: bool, selected: bool) -> impl Fn(&Theme) -> container::Style {
    let c = colors(dark);
    move |_| container::Style {
        background: Some(if selected { c.bg_card_hover } else { c.bg_card }.into()),
        border: Border {
            color: if selected { c.accent } else { c.border },
            width: if selected { 1.5 } else { 1.0 },
            radius: 10.0.into(),
        },
        ..Default::default()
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
            Color::from_rgb8(17, 24, 39)
        } else {
            c.text_primary
        };
        button::Style {
            background: Some(bg.into()),
            text_color,
            border: Border {
                color: if active { c.accent } else { c.border },
                width: 1.0,
                radius: 8.0.into(),
            },
            ..Default::default()
        }
    }
}

pub fn accent_button_style(dark: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    let c = colors(dark);
    move |_, status| {
        let bg = match status {
            button::Status::Hovered => Color::from_rgb8(217, 119, 6),
            _ => c.accent,
        };
        button::Style {
            background: Some(bg.into()),
            text_color: Color::from_rgb8(17, 24, 39),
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
        let bg = match status {
            button::Status::Hovered => c.bg_card_hover,
            _ => c.bg_card,
        };
        button::Style {
            background: Some(bg.into()),
            text_color: c.text_primary,
            border: Border {
                color: c.border,
                width: 1.0,
                radius: 8.0.into(),
            },
            ..Default::default()
        }
    }
}
