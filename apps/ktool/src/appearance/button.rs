use iced::widget::button;
use iced::{Background, Border, Color, Shadow, Theme};

use super::{THEME_CORNER_RADIUS, border_color, darken, lighten, raised};

/// Primary button style
pub fn p_button(theme: &Theme, status: button::Status) -> button::Style {
    let palette = theme.palette();
    let fg = Color::WHITE;
    let base_grad = |top: Color, bottom: Color| {
        Background::Gradient(iced::Gradient::Linear(
            iced::gradient::Linear::new(iced::Radians(std::f32::consts::PI))
                .add_stop(0.0, top)
                .add_stop(1.0, bottom),
        ))
    };

    match status {
        button::Status::Active => button::Style {
            background: Some(base_grad(lighten(palette.primary, 0.05), palette.primary)),
            text_color: fg,
            border: Border {
                color: lighten(palette.primary, 0.14).scale_alpha(0.45),
                width: 1.0,
                radius: THEME_CORNER_RADIUS.into(),
            },
            shadow: Shadow {
                color: palette.primary.scale_alpha(0.24),
                offset: iced::Vector::new(0.0, 2.0),
                blur_radius: 8.0,
            },
            snap: false,
        },
        button::Status::Hovered => button::Style {
            background: Some(base_grad(
                lighten(palette.primary, 0.12),
                lighten(palette.primary, 0.04),
            )),
            text_color: fg,
            border: Border {
                color: lighten(palette.primary, 0.22).scale_alpha(0.65),
                width: 1.0,
                radius: THEME_CORNER_RADIUS.into(),
            },
            shadow: Shadow {
                color: palette.primary.scale_alpha(0.38),
                offset: iced::Vector::new(0.0, 3.0),
                blur_radius: 14.0,
            },
            snap: false,
        },
        button::Status::Pressed => button::Style {
            background: Some(Background::Color(darken(palette.primary, 0.07))),
            text_color: fg,
            border: Border {
                color: Color::TRANSPARENT,
                width: 1.0,
                radius: THEME_CORNER_RADIUS.into(),
            },
            shadow: Shadow::default(),
            snap: false,
        },
        button::Status::Disabled => button::Style {
            background: Some(Background::Color(palette.primary.scale_alpha(0.32))),
            text_color: fg.scale_alpha(0.6),
            border: Border {
                color: Color::TRANSPARENT,
                width: 1.0,
                radius: THEME_CORNER_RADIUS.into(),
            },
            shadow: Shadow::default(),
            snap: false,
        },
    }
}

/// Danger button style
pub fn d_button(theme: &Theme, status: button::Status) -> button::Style {
    let palette = theme.palette();
    let fg = Color::WHITE;

    match status {
        button::Status::Active => button::Style {
            background: Some(Background::Color(palette.danger)),
            text_color: fg,
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: THEME_CORNER_RADIUS.into(),
            },
            shadow: Shadow::default(),
            snap: false,
        },
        button::Status::Hovered => button::Style {
            background: Some(Background::Color(lighten(palette.danger, 0.09))),
            text_color: fg,
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: THEME_CORNER_RADIUS.into(),
            },
            shadow: Shadow::default(),
            snap: false,
        },
        button::Status::Pressed => button::Style {
            background: Some(Background::Color(darken(palette.danger, 0.08))),
            text_color: fg,
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: THEME_CORNER_RADIUS.into(),
            },
            shadow: Shadow::default(),
            snap: false,
        },
        button::Status::Disabled => button::Style {
            background: Some(Background::Color(palette.danger.scale_alpha(0.35))),
            text_color: fg.scale_alpha(0.65),
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: THEME_CORNER_RADIUS.into(),
            },
            shadow: Shadow::default(),
            snap: false,
        },
    }
}

/// Secondary button style
pub fn s_button(theme: &Theme, status: button::Status) -> button::Style {
    let palette = theme.palette();
    let stroke = border_color(theme);

    match status {
        button::Status::Active => button::Style {
            background: Some(Background::Color(raised(theme, 0.04))),
            text_color: palette.text,
            border: Border {
                color: stroke,
                width: 1.0,
                radius: THEME_CORNER_RADIUS.into(),
            },
            shadow: Shadow::default(),
            snap: false,
        },
        button::Status::Hovered => button::Style {
            background: Some(Background::Color(raised(theme, 0.09))),
            text_color: palette.text,
            border: Border {
                color: palette.text.scale_alpha(0.22),
                width: 1.0,
                radius: THEME_CORNER_RADIUS.into(),
            },
            shadow: Shadow::default(),
            snap: false,
        },
        button::Status::Pressed => button::Style {
            background: Some(Background::Color(raised(theme, 0.02))),
            text_color: palette.text,
            border: Border {
                color: stroke,
                width: 1.0,
                radius: THEME_CORNER_RADIUS.into(),
            },
            shadow: Shadow::default(),
            snap: false,
        },
        button::Status::Disabled => button::Style {
            background: Some(Background::Color(raised(theme, 0.03))),
            text_color: palette.text.scale_alpha(0.45),
            border: Border {
                color: palette.text.scale_alpha(0.06),
                width: 1.0,
                radius: THEME_CORNER_RADIUS.into(),
            },
            shadow: Shadow::default(),
            snap: false,
        },
    }
}

/// Accessible underlined-style text link button using WCAG-safe `primary_text`.
pub fn link_button(theme: &Theme, status: button::Status) -> button::Style {
    let base = super::primary_text(theme);
    button::Style {
        background: None,
        text_color: match status {
            button::Status::Hovered => base.scale_alpha(0.75),
            button::Status::Disabled => super::muted_text(theme),
            _ => base,
        },
        border: Border::default(),
        shadow: Shadow::default(),
        snap: false,
    }
}

/// Interactive elevated card button with subtle accent border highlight on hover.
pub fn card_button(theme: &Theme, status: button::Status) -> button::Style {
    let palette = theme.palette();
    let (bg, border_col) = match status {
        button::Status::Hovered => (
            super::raised(theme, 0.06),
            super::primary_text(theme).scale_alpha(0.55),
        ),
        button::Status::Pressed => (
            super::raised(theme, 0.02),
            super::primary_text(theme).scale_alpha(0.8),
        ),
        button::Status::Disabled => (super::surface_card(theme), super::border_color(theme)),
        button::Status::Active => (super::surface_card(theme), super::border_color(theme)),
    };
    button::Style {
        background: Some(Background::Color(bg)),
        text_color: palette.text,
        border: Border {
            color: border_col,
            width: 1.0,
            radius: super::RADIUS_L.into(),
        },
        shadow: if matches!(status, button::Status::Hovered) {
            Shadow {
                color: palette.primary.scale_alpha(0.14),
                offset: iced::Vector::new(0.0, 2.0),
                blur_radius: 10.0,
            }
        } else {
            Shadow::default()
        },
        snap: false,
    }
}

/// Subtle ghost icon/toolbar button (transparent until hovered).
pub fn ghost_button(theme: &Theme, status: button::Status) -> button::Style {
    let palette = theme.palette();
    let bg = match status {
        button::Status::Hovered => palette.text.scale_alpha(0.08),
        button::Status::Pressed => palette.text.scale_alpha(0.14),
        _ => Color::TRANSPARENT,
    };
    button::Style {
        background: Some(Background::Color(bg)),
        text_color: match status {
            button::Status::Disabled => super::muted_text(theme),
            _ => palette.text,
        },
        border: Border {
            radius: super::RADIUS_M.into(),
            ..Default::default()
        },
        shadow: Shadow::default(),
        snap: false,
    }
}
