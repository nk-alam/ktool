use iced::widget::button;
use iced::{Background, Border, Color, Shadow, Theme};

use super::{THEME_CORNER_RADIUS, border_color, darken, lighten, raised};

/// Primary button style
pub fn p_button(theme: &Theme, status: button::Status) -> button::Style {
    let palette = theme.palette();
    let fg = Color::WHITE;

    match status {
        button::Status::Active => button::Style {
            background: Some(Background::Color(palette.primary)),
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
            background: Some(Background::Color(lighten(palette.primary, 0.09))),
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
            background: Some(Background::Color(darken(palette.primary, 0.08))),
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
            background: Some(Background::Color(palette.primary.scale_alpha(0.35))),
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
