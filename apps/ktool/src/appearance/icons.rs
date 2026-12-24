use std::sync::OnceLock;

use iced::widget::{container, image, row, svg, text};
use iced::{Alignment, Color, ContentFit, Element, Length, Radians, Theme};

const APP_LOGO_PNG: &[u8] = include_bytes!(
    "../../../../package/linux/icons/hicolor/128x128/apps/io.github.nkalam.kTool.png"
);

/// Cached handle for the kTool squircle app icon.
pub fn app_logo_el<'a, M: 'a>(size: f32) -> Element<'a, M> {
    static HANDLE: OnceLock<image::Handle> = OnceLock::new();
    let handle = HANDLE.get_or_init(|| image::Handle::from_bytes(APP_LOGO_PNG));
    image(handle.clone())
        .width(size)
        .height(size)
        .content_fit(ContentFit::Contain)
        .into()
}

/// Crisp 24×24 stroke vector icons (Lucide-compatible geometry, MIT License).
/// Using explicit white stroke lets `iced::widget::svg::Style { color }` tint
/// every icon dynamically for both Light and Dark themes and hover states.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[allow(dead_code)]
pub enum Icon {
    Download,
    Upload,
    Store,
    Grid,
    Wrench,
    Settings,
    Sliders,
    Shield,
    ShieldCheck,
    Key,
    Globe,
    Terminal,
    Info,
    Search,
    Refresh,
    Plus,
    Minus,
    Trash,
    Edit,
    Check,
    CheckCircle,
    AlertTriangle,
    X,
    ChevronLeft,
    ChevronRight,
    ChevronDown,
    ExternalLink,
    Folder,
    Package,
    Smartphone,
    Copy,
    Sun,
    Moon,
    Monitor,
    User,
    Link,
    Sparkles,
    Lock,
    Star,
    Clock,
    Loader,
    Share,
    Layers,
    Eye,
    EyeOff,
    MessageSquare,
    Phone,
}

impl Icon {
    fn body(self) -> &'static str {
        match self {
            Icon::Download => {
                r#"<path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><polyline points="7 10 12 15 17 10"/><line x1="12" y1="15" x2="12" y2="3"/>"#
            }
            Icon::Upload => {
                r#"<path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><polyline points="17 8 12 3 7 8"/><line x1="12" y1="3" x2="12" y2="15"/>"#
            }
            Icon::Store => {
                r#"<path d="M2 7 4.41 2.9A2 2 0 0 1 6.13 2h11.74a2 2 0 0 1 1.72.9L22 7"/><path d="M2 7h20v1a3 3 0 0 1-6 0 3 3 0 0 1-6 0 3 3 0 0 1-6 0V7"/><path d="M4 11v9a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-9"/><path d="M10 22v-5a2 2 0 0 1 4 0v5"/>"#
            }
            Icon::Grid => {
                r#"<rect x="3" y="3" width="7" height="7" rx="1.5"/><rect x="14" y="3" width="7" height="7" rx="1.5"/><rect x="14" y="14" width="7" height="7" rx="1.5"/><rect x="3" y="14" width="7" height="7" rx="1.5"/>"#
            }
            Icon::Wrench => {
                r#"<path d="M14.7 6.3a1 1 0 0 0 0 1.4l1.6 1.6a1 1 0 0 0 1.4 0l3.77-3.77a6 6 0 0 1-7.94 7.94l-6.91 6.91a2.12 2.12 0 0 1-3-3l6.91-6.91a6 6 0 0 1 7.94-7.94l-3.76 3.76z"/>"#
            }
            Icon::Settings => {
                r#"<circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 1 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 1 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 1 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9a1.65 1.65 0 0 0 1.51 1H21a2 2 0 1 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z"/>"#
            }
            Icon::Sliders => {
                r#"<line x1="4" y1="21" x2="4" y2="14"/><line x1="4" y1="10" x2="4" y2="3"/><line x1="12" y1="21" x2="12" y2="12"/><line x1="12" y1="8" x2="12" y2="3"/><line x1="20" y1="21" x2="20" y2="16"/><line x1="20" y1="12" x2="20" y2="3"/><line x1="1" y1="14" x2="7" y2="14"/><line x1="9" y1="8" x2="15" y2="8"/><line x1="17" y1="16" x2="23" y2="16"/>"#
            }
            Icon::Shield => r#"<path d="M12 22s8-4 8-10V5l-8-3-8 3v7c0 6 8 10 8 10z"/>"#,
            Icon::ShieldCheck => {
                r#"<path d="M12 22s8-4 8-10V5l-8-3-8 3v7c0 6 8 10 8 10z"/><path d="m9 12 2 2 4-4"/>"#
            }
            Icon::Key => {
                r#"<circle cx="7.5" cy="15.5" r="5.5"/><path d="m21 2-9.6 9.6"/><path d="m15.5 7.5 3 3L22 7l-3-3"/>"#
            }
            Icon::Globe => {
                r#"<circle cx="12" cy="12" r="10"/><line x1="2" y1="12" x2="22" y2="12"/><path d="M12 2a15.3 15.3 0 0 1 4 10 15.3 15.3 0 0 1-4 10 15.3 15.3 0 0 1-4-10 15.3 15.3 0 0 1 4-10z"/>"#
            }
            Icon::Terminal => {
                r#"<polyline points="4 17 10 11 4 5"/><line x1="12" y1="19" x2="20" y2="19"/>"#
            }
            Icon::Info => {
                r#"<circle cx="12" cy="12" r="10"/><line x1="12" y1="16" x2="12" y2="12"/><line x1="12" y1="8" x2="12.01" y2="8"/>"#
            }
            Icon::Search => {
                r#"<circle cx="11" cy="11" r="8"/><line x1="21" y1="21" x2="16.65" y2="16.65"/>"#
            }
            Icon::Refresh => {
                r#"<path d="M21 12a9 9 0 1 1-2.64-6.36L21 8"/><polyline points="21 3 21 8 16 8"/>"#
            }
            Icon::Plus => {
                r#"<line x1="12" y1="5" x2="12" y2="19"/><line x1="5" y1="12" x2="19" y2="12"/>"#
            }
            Icon::Minus => r#"<line x1="5" y1="12" x2="19" y2="12"/>"#,
            Icon::Trash => {
                r#"<polyline points="3 6 5 6 21 6"/><path d="M19 6l-1 14a2 2 0 0 1-2 2H8a2 2 0 0 1-2-2L5 6"/><path d="M10 11v6"/><path d="M14 11v6"/><path d="M9 6V4a1 1 0 0 1 1-1h4a1 1 0 0 1 1 1v2"/>"#
            }
            Icon::Edit => {
                r#"<path d="M12 20h9"/><path d="M16.5 3.5a2.12 2.12 0 0 1 3 3L7 19l-4 1 1-4 12.5-12.5z"/>"#
            }
            Icon::Check => r#"<polyline points="20 6 9 17 4 12"/>"#,
            Icon::CheckCircle => {
                r#"<path d="M22 11.08V12a10 10 0 1 1-5.93-9.14"/><polyline points="22 4 12 14.01 9 11.01"/>"#
            }
            Icon::AlertTriangle => {
                r#"<path d="M10.29 3.86 1.82 18a2 2 0 0 0 1.71 3h16.94a2 2 0 0 0 1.71-3L13.71 3.86a2 2 0 0 0-3.42 0z"/><line x1="12" y1="9" x2="12" y2="13"/><line x1="12" y1="17" x2="12.01" y2="17"/>"#
            }
            Icon::X => {
                r#"<line x1="18" y1="6" x2="6" y2="18"/><line x1="6" y1="6" x2="18" y2="18"/>"#
            }
            Icon::ChevronLeft => r#"<polyline points="15 18 9 12 15 6"/>"#,
            Icon::ChevronRight => r#"<polyline points="9 18 15 12 9 6"/>"#,
            Icon::ChevronDown => r#"<polyline points="6 9 12 15 18 9"/>"#,
            Icon::ExternalLink => {
                r#"<path d="M18 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h6"/><polyline points="15 3 21 3 21 9"/><line x1="10" y1="14" x2="21" y2="3"/>"#
            }
            Icon::Folder => {
                r#"<path d="M22 19a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h5l2 3h9a2 2 0 0 1 2 2z"/>"#
            }
            Icon::Package => {
                r#"<line x1="16.5" y1="9.4" x2="7.5" y2="4.21"/><path d="M21 16V8a2 2 0 0 0-1-1.73l-7-4a2 2 0 0 0-2 0l-7 4A2 2 0 0 0 3 8v8a2 2 0 0 0 1 1.73l7 4a2 2 0 0 0 2 0l7-4A2 2 0 0 0 21 16z"/><polyline points="3.27 6.96 12 12.01 20.73 6.96"/><line x1="12" y1="22.08" x2="12" y2="12"/>"#
            }
            Icon::Smartphone => {
                r#"<rect x="5" y="2" width="14" height="20" rx="2" ry="2"/><line x1="12" y1="18" x2="12.01" y2="18"/>"#
            }
            Icon::Copy => {
                r#"<rect x="9" y="9" width="13" height="13" rx="2" ry="2"/><path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1"/>"#
            }
            Icon::Sun => {
                r#"<circle cx="12" cy="12" r="5"/><line x1="12" y1="1" x2="12" y2="3"/><line x1="12" y1="21" x2="12" y2="23"/><line x1="4.22" y1="4.22" x2="5.64" y2="5.64"/><line x1="18.36" y1="18.36" x2="19.78" y2="19.78"/><line x1="1" y1="12" x2="3" y2="12"/><line x1="21" y1="12" x2="23" y2="12"/><line x1="4.22" y1="19.78" x2="5.64" y2="18.36"/><line x1="18.36" y1="5.64" x2="19.78" y2="4.22"/>"#
            }
            Icon::Moon => {
                r#"<path d="M21 12.79A9 9 0 1 1 11.21 3 7 7 0 0 0 21 12.79z"/>"#
            }
            Icon::Monitor => {
                r#"<rect x="2" y="3" width="20" height="14" rx="2" ry="2"/><line x1="8" y1="21" x2="16" y2="21"/><line x1="12" y1="17" x2="12" y2="21"/>"#
            }
            Icon::User => {
                r#"<path d="M20 21v-2a4 4 0 0 0-4-4H8a4 4 0 0 0-4 4v2"/><circle cx="12" cy="7" r="4"/>"#
            }
            Icon::Link => {
                r#"<path d="M10 13a5 5 0 0 0 7.54.54l3-3a5 5 0 0 0-7.07-7.07l-1.72 1.71"/><path d="M14 11a5 5 0 0 0-7.54-.54l-3 3a5 5 0 0 0 7.07 7.07l1.71-1.71"/>"#
            }
            Icon::Sparkles => {
                r#"<path d="m12 3-1.9 5.8a2 2 0 0 1-1.3 1.3L3 12l5.8 1.9a2 2 0 0 1 1.3 1.3L12 21l1.9-5.8a2 2 0 0 1 1.3-1.3L21 12l-5.8-1.9a2 2 0 0 1-1.3-1.3Z"/>"#
            }
            Icon::Lock => {
                r#"<rect x="3" y="11" width="18" height="11" rx="2" ry="2"/><path d="M7 11V7a5 5 0 0 1 10 0v4"/>"#
            }
            Icon::Star => {
                r#"<polygon points="12 2 15.09 8.26 22 9.27 17 14.14 18.18 21.02 12 17.77 5.82 21.02 7 14.14 2 9.27 8.91 8.26 12 2"/>"#
            }
            Icon::Clock => {
                r#"<circle cx="12" cy="12" r="10"/><polyline points="12 6 12 12 16 14"/>"#
            }
            Icon::Loader => {
                r#"<path d="M21 12a9 9 0 1 1-6.219-8.56"/>"#
            }
            Icon::Share => {
                r#"<circle cx="18" cy="5" r="3"/><circle cx="6" cy="12" r="3"/><circle cx="18" cy="19" r="3"/><line x1="8.59" y1="13.51" x2="15.42" y2="17.49"/><line x1="15.41" y1="6.51" x2="8.59" y2="10.49"/>"#
            }
            Icon::Layers => {
                r#"<polygon points="12 2 2 7 12 12 22 7 12 2"/><polyline points="2 17 12 22 22 17"/><polyline points="2 12 12 17 22 12"/>"#
            }
            Icon::Eye => {
                r#"<path d="M2 12s3-7 10-7 10 7 10 7-3 7-10 7-10-7-10-7Z"/><circle cx="12" cy="12" r="3"/>"#
            }
            Icon::EyeOff => {
                r#"<path d="M9.88 9.88a3 3 0 1 0 4.24 4.24"/><path d="M10.73 5.08A10.43 10.43 0 0 1 12 5c7 0 10 7 10 7a13.16 13.16 0 0 1-1.67 2.68"/><path d="M6.61 6.61A13.526 13.526 0 0 0 2 12s3 7 10 7a9.74 9.74 0 0 0 5.39-1.61"/><line x1="2" y1="2" x2="22" y2="22"/>"#
            }
            Icon::MessageSquare => {
                r#"<path d="M21 15a2 2 0 0 1-2 2H7l-4 4V5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2z"/>"#
            }
            Icon::Phone => {
                r#"<path d="M22 16.92v3a2 2 0 0 1-2.18 2 19.79 19.79 0 0 1-8.63-3.07 19.5 19.5 0 0 1-6-6 19.79 19.79 0 0 1-3.07-8.67A2 2 0 0 1 4.11 2h3a2 2 0 0 1 2 1.72 12.84 12.84 0 0 0 .7 2.81 2 2 0 0 1-.45 2.11L8.09 9.91a16 16 0 0 0 6 6l1.27-1.27a2 2 0 0 1 2.11-.45 12.84 12.84 0 0 0 2.81.7A2 2 0 0 1 22 16.92z"/>"#
            }
        }
    }

    pub fn handle(self) -> svg::Handle {
        let markup = format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">{}</svg>"##,
            self.body()
        );
        svg::Handle::from_memory(markup.into_bytes())
    }
}

/// Crisp vector icon tinted automatically with the active theme's text color.
pub fn svg_icon<'a>(icon: Icon, size: f32) -> svg::Svg<'a, Theme> {
    svg(icon.handle())
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .content_fit(ContentFit::Contain)
        .style(|theme: &Theme, _status| svg::Style {
            color: Some(theme.palette().text),
        })
}

/// Crisp vector icon tinted with a fixed color.
pub fn svg_icon_color<'a>(icon: Icon, size: f32, color: Color) -> svg::Svg<'a, Theme> {
    svg(icon.handle())
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .content_fit(ContentFit::Contain)
        .style(move |_theme: &Theme, _status| svg::Style { color: Some(color) })
}

/// Crisp vector icon tinted dynamically using a theme callback.
pub fn svg_icon_themed<'a>(
    icon: Icon,
    size: f32,
    color_fn: impl Fn(&Theme) -> Color + 'static,
) -> svg::Svg<'a, Theme> {
    svg(icon.handle())
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .content_fit(ContentFit::Contain)
        .style(move |theme: &Theme, _status| svg::Style {
            color: Some(color_fn(theme)),
        })
}

/// Animated rotating vector icon (for refresh buttons, spinners, live steps).
pub fn svg_icon_spin<'a>(
    icon: Icon,
    size: f32,
    angle_rad: f32,
    color_fn: impl Fn(&Theme) -> Color + 'static,
) -> svg::Svg<'a, Theme> {
    svg(icon.handle())
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .rotation(Radians(angle_rad))
        .content_fit(ContentFit::Contain)
        .style(move |theme: &Theme, _status| svg::Style {
            color: Some(color_fn(theme)),
        })
}

/// Crisp icon + label row inside buttons/headers.
pub fn icon_label<'a, M: 'a>(icon: Icon, label: impl Into<String>, size: f32) -> Element<'a, M> {
    row![
        svg_icon(icon, size),
        text(label.into()).size(super::FONT_BODY),
    ]
    .spacing(super::SPACE_S)
    .align_y(Alignment::Center)
    .into()
}

/// Crisp icon + label row tinted white (for primary/danger solid buttons).
pub fn icon_label_light<'a, M: 'a>(
    icon: Icon,
    label: impl Into<String>,
    size: f32,
) -> Element<'a, M> {
    row![
        svg_icon_color(icon, size, Color::WHITE),
        text(label.into())
            .size(super::FONT_BODY)
            .style(|_t: &Theme| text::Style {
                color: Some(Color::WHITE),
            }),
    ]
    .spacing(super::SPACE_S)
    .align_y(Alignment::Center)
    .into()
}

/// Rounded icon badge tile (e.g., for cards, app rows, quick actions).
pub fn icon_badge<'a, M: 'a>(
    icon: Icon,
    box_size: f32,
    icon_size: f32,
    color_fn: impl Fn(&Theme) -> Color + Copy + 'static,
) -> Element<'a, M> {
    container(svg_icon_themed(icon, icon_size, color_fn))
        .width(Length::Fixed(box_size))
        .height(Length::Fixed(box_size))
        .center(Length::Fixed(box_size))
        .style(move |theme: &Theme| container::Style {
            background: Some(iced::Background::Color(color_fn(theme).scale_alpha(0.14))),
            border: iced::Border {
                radius: super::RADIUS_M.into(),
                width: 1.0,
                color: color_fn(theme).scale_alpha(0.22),
            },
            ..Default::default()
        })
        .into()
}
