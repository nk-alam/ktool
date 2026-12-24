use iced::{Color, Theme, color};

mod button;
pub(crate) mod canvas_widgets;
mod fonts;
pub(crate) mod icons;
mod picklist;

pub(crate) use button::{card_button, d_button, ghost_button, link_button, p_button, s_button};
#[allow(unused_imports)]
pub(crate) use canvas_widgets::{RingState, drop_zone_backdrop, live_dot, progress_ring, step_dots};
pub(crate) use fonts::load_fonts;
#[allow(unused_imports)]
pub(crate) use icons::{
    Icon, app_logo_el, icon_badge, icon_label, icon_label_light, svg_icon, svg_icon_color,
    svg_icon_spin, svg_icon_themed,
};
pub(crate) use picklist::s_pick_list;

pub(crate) const THEME_CORNER_RADIUS: f32 = 8.0;
pub(crate) const THEME_FONT_SIZE: f32 = 14.0;
pub(crate) const THEME_FONT_SIZE_SMALL: f32 = 12.0;
pub(crate) const THEME_FONT_SIZE_HEADING: f32 = 18.0;
pub(crate) const THEME_PADDING: f32 = 10.0;
/// Right-hand space kept free inside scrollables so the floating scrollbar never covers content.
pub(crate) const SCROLLBAR_GUTTER: f32 = 12.0;
/// Width of the scroller thumb, inset by `SCROLLBAR_MARGIN` on each side.
const SCROLLBAR_WIDTH: f32 = 6.0;
const SCROLLBAR_MARGIN: f32 = 2.0;

// Spacing scale (redesign plan section 1).
pub(crate) const SPACE_XS: f32 = 4.0;
pub(crate) const SPACE_S: f32 = 8.0;
pub(crate) const SPACE_M: f32 = 12.0;
pub(crate) const SPACE_L: f32 = 16.0;
pub(crate) const SPACE_XL: f32 = 24.0;

// Corner radii.
#[allow(dead_code)]
pub(crate) const RADIUS_S: f32 = 6.0;
pub(crate) const RADIUS_M: f32 = 8.0;
pub(crate) const RADIUS_L: f32 = 12.0;

// Type scale.
pub(crate) const FONT_CAPTION: f32 = 12.0;
pub(crate) const FONT_BODY: f32 = 14.0;
pub(crate) const FONT_SUBHEAD: f32 = 16.0;
pub(crate) const FONT_TITLE: f32 = 22.0;

pub(crate) const SIDEBAR_WIDTH: f32 = 216.0;
pub(crate) const SIDEBAR_WIDTH_COMPACT: f32 = 176.0;
pub(crate) const CONTENT_MAX_WIDTH: f32 = 920.0;
pub(crate) const CONTENT_MAX_WIDTH_WIDE: f32 = 1120.0;

/// Responsive layout tier derived from current window width.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LayoutMode {
    Compact,
    Regular,
    Wide,
}

impl LayoutMode {
    pub(crate) fn from_width(width: f32) -> Self {
        if width < 900.0 {
            Self::Compact
        } else if width >= 1240.0 {
            Self::Wide
        } else {
            Self::Regular
        }
    }

    pub(crate) fn sidebar_width(self) -> f32 {
        match self {
            Self::Compact => SIDEBAR_WIDTH_COMPACT,
            Self::Regular => SIDEBAR_WIDTH,
            Self::Wide => 232.0,
        }
    }

    pub(crate) fn content_max_width(self) -> f32 {
        match self {
            Self::Wide => CONTENT_MAX_WIDTH_WIDE,
            _ => CONTENT_MAX_WIDTH,
        }
    }

    pub(crate) fn grid_columns(self) -> usize {
        match self {
            Self::Compact => 1,
            Self::Regular => 2,
            Self::Wide => 3,
        }
    }
}

/// Smooth sine wave pulse factor between `0.35` and `1.0` for live status indicators.
pub(crate) fn pulse_alpha(phase_rad: f32) -> f32 {
    0.35 + 0.65 * (0.5 + 0.5 * phase_rad.sin())
}

pub(crate) fn p_font() -> iced::Font {
    iced::Font {
        family: iced::font::Family::Name("Inter"),
        weight: iced::font::Weight::Normal,
        stretch: iced::font::Stretch::Normal,
        style: iced::font::Style::Normal,
    }
}

pub(crate) fn mono_font() -> iced::Font {
    iced::Font {
        family: iced::font::Family::Name("Hack"),
        weight: iced::font::Weight::Normal,
        stretch: iced::font::Stretch::Normal,
        style: iced::font::Style::Normal,
    }
}

pub(crate) fn bold_font() -> iced::Font {
    iced::Font {
        family: iced::font::Family::Name("Inter"),
        weight: iced::font::Weight::Semibold,
        stretch: iced::font::Stretch::Normal,
        style: iced::font::Style::Normal,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum ThemePreference {
    #[default]
    System,
    Dark,
    Light,
}

impl std::fmt::Display for ThemePreference {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::System => write!(f, "System"),
            Self::Dark => write!(f, "Dark"),
            Self::Light => write!(f, "Light"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum AppTheme {
    #[default]
    Dark,
    Light,
}

impl AppTheme {
    /// Dark unless the system asks for light: some Linux desktops report no preference.
    pub(crate) fn from_mode(mode: iced::theme::Mode) -> Self {
        match mode {
            iced::theme::Mode::Light => Self::Light,
            _ => Self::Dark,
        }
    }

    pub(crate) fn resolve(pref: ThemePreference, system_mode: iced::theme::Mode) -> Self {
        match pref {
            ThemePreference::System => Self::from_mode(system_mode),
            ThemePreference::Dark => Self::Dark,
            ThemePreference::Light => Self::Light,
        }
    }

    pub(crate) fn to_iced_theme(self) -> Theme {
        match self {
            Self::Dark => Self::dark(),
            Self::Light => Self::light(),
        }
    }

    fn light() -> Theme {
        Theme::custom(
            "kTool Light".to_string(),
            iced::theme::Palette {
                // Clean slate light theme with accessible royal blue accents.
                background: color!(0xf8fafc),
                text: color!(0x0f172a),
                primary: color!(0x1d4ed8),
                success: color!(0x047857),
                danger: color!(0xb91c1c),
                warning: color!(0x92400e),
            },
        )
    }

    fn dark() -> Theme {
        Theme::custom(
            "kTool Dark".to_string(),
            iced::theme::Palette {
                // Refined obsidian-slate dark palette with crisp royal blue accents.
                background: color!(0x090e1a),
                text: color!(0xf1f5f9),
                primary: color!(0x2563eb),
                success: color!(0x10b981),
                danger: color!(0xdc2626),
                warning: color!(0xf59e0b),
            },
        )
    }
}

/// Accessible primary text colour (brightened on dark backgrounds for WCAG AA >= 4.5:1).
pub(crate) fn primary_text(theme: &Theme) -> Color {
    if theme.extended_palette().is_dark {
        color!(0x60a5fa)
    } else {
        theme.palette().primary
    }
}

/// Accessible danger text colour (brightened on dark backgrounds for WCAG AA >= 4.5:1).
pub(crate) fn danger_text(theme: &Theme) -> Color {
    if theme.extended_palette().is_dark {
        color!(0xf87171)
    } else {
        theme.palette().danger
    }
}

/// Styled single-line text input matching kTool's slate palette and hairline borders.
pub(crate) fn s_text_input(
    theme: &Theme,
    status: iced::widget::text_input::Status,
) -> iced::widget::text_input::Style {
    use iced::widget::text_input;
    let palette = theme.palette();
    let stroke = match status {
        text_input::Status::Focused { .. } => primary_text(theme),
        text_input::Status::Hovered => theme.palette().text.scale_alpha(0.24),
        _ => border_color(theme),
    };
    text_input::Style {
        background: iced::Background::Color(raised(theme, 0.03)),
        border: iced::Border {
            radius: RADIUS_M.into(),
            width: if matches!(status, text_input::Status::Focused { .. }) {
                1.5
            } else {
                1.0
            },
            color: stroke,
        },
        icon: muted_text(theme),
        placeholder: palette.text.scale_alpha(0.45),
        value: palette.text,
        selection: palette.primary.scale_alpha(0.35),
    }
}

/// Sleek rounded progress bar matching kTool's palette.
pub(crate) fn s_progress_bar(theme: &Theme) -> iced::widget::progress_bar::Style {
    iced::widget::progress_bar::Style {
        background: iced::Background::Color(theme.palette().text.scale_alpha(0.10)),
        bar: iced::Background::Color(primary_text(theme)),
        border: iced::Border {
            radius: 999.0.into(),
            width: 0.0,
            color: Color::TRANSPARENT,
        },
    }
}

/// Modern pill toggle switch styled to match kTool's slate palette.
pub(crate) fn s_toggler(
    theme: &Theme,
    status: iced::widget::toggler::Status,
) -> iced::widget::toggler::Style {
    use iced::widget::toggler;
    let palette = theme.palette();
    let (bg, bg_border, fg) = match status {
        toggler::Status::Active { is_toggled: true } => (
            palette.primary,
            palette.primary,
            Color::WHITE,
        ),
        toggler::Status::Hovered { is_toggled: true } => (
            lighten(palette.primary, 0.08),
            lighten(palette.primary, 0.08),
            Color::WHITE,
        ),
        toggler::Status::Hovered { is_toggled: false } => (
            raised(theme, 0.14),
            palette.text.scale_alpha(0.26),
            palette.text.scale_alpha(0.92),
        ),
        toggler::Status::Disabled { is_toggled: true } => (
            palette.primary.scale_alpha(0.35),
            Color::TRANSPARENT,
            Color::WHITE.scale_alpha(0.65),
        ),
        toggler::Status::Disabled { is_toggled: false } => (
            raised(theme, 0.05),
            border_color(theme),
            palette.text.scale_alpha(0.35),
        ),
        toggler::Status::Active { is_toggled: false } => (
            raised(theme, 0.09),
            border_color(theme),
            palette.text.scale_alpha(0.82),
        ),
    };
    toggler::Style {
        background: bg.into(),
        background_border_width: 1.0,
        background_border_color: bg_border,
        foreground: fg.into(),
        foreground_border_width: 0.0,
        foreground_border_color: Color::TRANSPARENT,
        text_color: Some(palette.text),
        border_radius: None,
        padding_ratio: 0.15,
    }
}

/// Platform-aware modifier shortcut label (`⌘` on macOS, `Ctrl` elsewhere).
pub(crate) fn mod_key_label() -> &'static str {
    if cfg!(target_os = "macos") {
        "⌘"
    } else {
        "Ctrl"
    }
}

/// Subtle elevation shadow for floating surfaces (cards, popovers, modals).
pub(crate) fn modal_shadow(theme: &Theme) -> iced::Shadow {
    let alpha = if theme.extended_palette().is_dark {
        0.55
    } else {
        0.18
    };
    iced::Shadow {
        color: Color::BLACK.scale_alpha(alpha),
        offset: iced::Vector::new(0.0, 12.0),
        blur_radius: 36.0,
    }
}


pub(crate) fn lighten(color: Color, amount: f32) -> Color {
    Color {
        r: (color.r + amount).min(1.0),
        g: (color.g + amount).min(1.0),
        b: (color.b + amount).min(1.0),
        a: color.a,
    }
}

pub(crate) fn darken(color: Color, amount: f32) -> Color {
    Color {
        r: (color.r - amount).max(0.0),
        g: (color.g - amount).max(0.0),
        b: (color.b - amount).max(0.0),
        a: color.a,
    }
}

/// Background of a secondary control: a step away from the page, towards white on a dark
/// theme and towards black on a light one.
pub(crate) fn raised(theme: &Theme, amount: f32) -> Color {
    let background = theme.palette().background;
    if theme.extended_palette().is_dark {
        lighten(background, amount)
    } else {
        darken(background, amount)
    }
}

/// Linear mix of `a` towards `b` by `amount` (0..=1), keeping `a`'s alpha.
fn mix(a: Color, b: Color, amount: f32) -> Color {
    Color {
        r: a.r + (b.r - a.r) * amount,
        g: a.g + (b.g - a.g) * amount,
        b: a.b + (b.b - a.b) * amount,
        a: a.a,
    }
}

/// Card surface: background mixed towards the text colour by 3%.
pub(crate) fn surface_card(theme: &Theme) -> Color {
    mix(theme.palette().background, theme.palette().text, 0.03)
}

/// Sidebar surface: background mixed towards the text colour by 6%.
pub(crate) fn surface_sidebar(theme: &Theme) -> Color {
    mix(theme.palette().background, theme.palette().text, 0.06)
}

/// Hairline border colour: text at 10% alpha.
pub(crate) fn border_color(theme: &Theme) -> Color {
    theme.palette().text.scale_alpha(0.10)
}

/// Muted caption text: text at 65% alpha.
pub(crate) fn muted_text(theme: &Theme) -> Color {
    theme.palette().text.scale_alpha(0.65)
}

/// Thin vertical scrollbar shared by every scrollable.
pub(crate) fn thin_scrollbar() -> iced::widget::scrollable::Direction {
    iced::widget::scrollable::Direction::Vertical(
        iced::widget::scrollable::Scrollbar::new()
            .width(SCROLLBAR_WIDTH)
            .scroller_width(SCROLLBAR_WIDTH)
            .margin(SCROLLBAR_MARGIN),
    )
}

/// Faint scroller on no rail; it only gets stronger while hovered or dragged.
pub(crate) fn s_scrollable(
    theme: &Theme,
    status: iced::widget::scrollable::Status,
) -> iced::widget::scrollable::Style {
    use iced::widget::scrollable::{Rail, Scroller, Status};

    let alpha = match status {
        Status::Dragged {
            is_vertical_scrollbar_dragged: true,
            ..
        } => 0.40,
        Status::Hovered {
            is_vertical_scrollbar_hovered: true,
            ..
        } => 0.28,
        _ => 0.14,
    };
    let rail = Rail {
        background: None,
        border: iced::Border::default(),
        scroller: Scroller {
            background: theme.palette().text.scale_alpha(alpha).into(),
            border: iced::border::rounded(SCROLLBAR_WIDTH / 2.0),
        },
    };

    iced::widget::scrollable::Style {
        vertical_rail: rail,
        horizontal_rail: rail,
        ..iced::widget::scrollable::default(theme, status)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn contrast(a: Color, b: Color) -> f32 {
        let (a, b) = (a.relative_luminance(), b.relative_luminance());
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn light_theme_colours_are_readable_on_cards() {
        let theme = AppTheme::Light.to_iced_theme();
        let palette = theme.palette();
        for color in [
            palette.text,
            primary_text(&theme),
            palette.success,
            danger_text(&theme),
            palette.warning,
        ] {
            let ratio = contrast(color, surface_card(&theme));
            assert!(ratio >= 4.5, "{color:?} has a contrast of {ratio}");
        }
    }

    #[test]
    fn dark_theme_text_colours_are_readable_on_cards() {
        let theme = AppTheme::Dark.to_iced_theme();
        let palette = theme.palette();
        for color in [
            palette.text,
            primary_text(&theme),
            palette.success,
            danger_text(&theme),
            palette.warning,
            muted_text(&theme),
        ] {
            let ratio = contrast(color, surface_card(&theme));
            assert!(ratio >= 4.5, "dark {color:?} has a contrast of {ratio}");
        }
    }
}
