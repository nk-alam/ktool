use iced::widget::pick_list;
use iced::{Background, Border, Theme};

use super::{THEME_CORNER_RADIUS, border_color, muted_text, raised};

/// Secondary pick list style
pub fn s_pick_list(theme: &Theme, status: pick_list::Status) -> pick_list::Style {
    let palette = theme.palette();
    let stroke = border_color(theme);

    match status {
        pick_list::Status::Active => pick_list::Style {
            text_color: palette.text,
            placeholder_color: muted_text(theme),
            handle_color: muted_text(theme),
            background: Background::Color(raised(theme, 0.04)),
            border: Border {
                color: stroke,
                width: 1.0,
                radius: THEME_CORNER_RADIUS.into(),
            },
        },
        pick_list::Status::Hovered => pick_list::Style {
            text_color: palette.text,
            placeholder_color: muted_text(theme),
            handle_color: palette.text,
            background: Background::Color(raised(theme, 0.09)),
            border: Border {
                color: palette.text.scale_alpha(0.22),
                width: 1.0,
                radius: THEME_CORNER_RADIUS.into(),
            },
        },
        pick_list::Status::Opened { .. } => pick_list::Style {
            text_color: palette.text,
            placeholder_color: muted_text(theme),
            handle_color: palette.primary,
            background: Background::Color(raised(theme, 0.07)),
            border: Border {
                color: palette.primary.scale_alpha(0.65),
                width: 1.0,
                radius: THEME_CORNER_RADIUS.into(),
            },
        },
    }
}
