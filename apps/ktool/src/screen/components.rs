use iced::Length::Fill;
use iced::widget::{button, column, container, opaque, row, rule, scrollable, text, tooltip};
use iced::{Alignment, Element, Length, Theme};
use rust_i18n::t;

use crate::appearance;

/// A screen page: a header row (title left, actions right) with an optional
/// subtitle, then the body. The body scrolls vertically inside a column capped
/// at [`appearance::CONTENT_MAX_WIDTH`] and centered. Never pass a Fill-height
/// child as `body`: a scrollable offers unlimited height, so Fill would collapse.
fn page_header<'a, M: 'a>(
    title: String,
    subtitle: Option<String>,
    actions: Vec<Element<'a, M>>,
) -> Element<'a, M> {
    let mut title_col = column![
        text(title)
            .font(appearance::bold_font())
            .size(appearance::FONT_TITLE)
    ]
    .spacing(appearance::SPACE_XS);

    if let Some(subtitle) = subtitle {
        title_col = title_col.push(text(subtitle).size(appearance::FONT_CAPTION).style(
            |theme: &Theme| text::Style {
                color: Some(appearance::muted_text(theme)),
            },
        ));
    }

    row![
        title_col.width(Fill),
        row(actions)
            .spacing(appearance::SPACE_S)
            .align_y(Alignment::Center)
            .wrap(),
    ]
    .spacing(appearance::SPACE_M)
    .width(Fill)
    .align_y(Alignment::Center)
    .into()
}

pub fn page<'a, M: 'a>(
    title: String,
    subtitle: Option<String>,
    actions: Vec<Element<'a, M>>,
    body: Element<'a, M>,
) -> Element<'a, M> {
    page_with_max(title, subtitle, actions, body, appearance::CONTENT_MAX_WIDTH)
}

pub fn page_with_max<'a, M: 'a>(
    title: String,
    subtitle: Option<String>,
    actions: Vec<Element<'a, M>>,
    body: Element<'a, M>,
    max_width: f32,
) -> Element<'a, M> {
    let header = page_header(title, subtitle, actions);

    // Two nested containers: the outer fills the scrollable viewport and centers
    // its child; the inner is capped at `max_width`, so wide windows keep
    // the content column centered instead of left-aligned. The right padding
    // keeps the floating scrollbar off the content.
    let content = container(
        container(
            column![header, body]
                .width(Fill)
                .spacing(appearance::SPACE_L),
        )
        .width(Fill)
        .max_width(max_width)
        .padding(iced::Padding {
            right: appearance::SCROLLBAR_GUTTER,
            ..iced::Padding::new(appearance::SPACE_XL)
        }),
    )
    .center_x(Fill);

    scrollable(content)
        .direction(appearance::thin_scrollbar())
        .style(appearance::s_scrollable)
        .width(Fill)
        .height(Fill)
        .into()
}

/// A page whose body is a single empty state, centered on both axes in the space
/// under the header. Not scrollable: a scrollable cannot center vertically.
pub fn page_empty<'a, M: 'a>(
    title: String,
    subtitle: Option<String>,
    empty: Element<'a, M>,
) -> Element<'a, M> {
    column![
        page_header(title, subtitle, Vec::new()),
        container(empty).center(Fill),
    ]
    .spacing(appearance::SPACE_L)
    .padding(appearance::SPACE_XL)
    .into()
}

/// A surface card: card background, 1px border, RADIUS_L corners, L padding.
#[allow(dead_code)] // used by screens restyled in later phases
pub fn card<'a, M: 'a>(content: Element<'a, M>) -> Element<'a, M> {
    container(content)
        .width(Fill)
        .padding(appearance::SPACE_L)
        .style(|theme: &Theme| container::Style {
            background: Some(iced::Background::Color(appearance::surface_card(theme))),
            border: iced::Border {
                width: 1.0,
                color: appearance::border_color(theme),
                radius: appearance::RADIUS_L.into(),
            },
            ..Default::default()
        })
        .into()
}

/// A muted caption title above its content (callers wrap the content in [`card`]).
#[allow(dead_code)] // used by screens restyled in later phases
pub fn section<'a, M: 'a>(title: String, content: Element<'a, M>) -> Element<'a, M> {
    column![
        text(title)
            .size(appearance::FONT_CAPTION)
            .style(|theme: &Theme| text::Style {
                color: Some(appearance::muted_text(theme)),
            }),
        content,
    ]
    .spacing(appearance::SPACE_S)
    .into()
}

/// A row inside a card: optional leading element, title, optional subtitle and
/// optional trailing element pushed to the right edge. Single-line rows are
/// 48px tall; rows with a subtitle grow to fit (iced 0.14 has no min-height).
#[allow(dead_code)] // used by screens restyled in later phases
pub fn list_row<'a, M: 'a>(
    leading: Option<Element<'a, M>>,
    title: String,
    subtitle: Option<String>,
    trailing: Option<Element<'a, M>>,
) -> Element<'a, M> {
    list_row_widget(
        leading,
        text(title).size(appearance::FONT_BODY).into(),
        subtitle,
        trailing,
    )
}

/// [`list_row`] variant whose title is a custom widget (e.g. `sensitive_text`).
pub fn list_row_widget<'a, M: 'a>(
    leading: Option<Element<'a, M>>,
    title: Element<'a, M>,
    subtitle: Option<String>,
    trailing: Option<Element<'a, M>>,
) -> Element<'a, M> {
    let has_subtitle = subtitle.is_some();

    let mut title_col = column![title].spacing(appearance::SPACE_XS);
    if let Some(subtitle) = subtitle {
        title_col = title_col.push(text(subtitle).size(appearance::FONT_CAPTION).style(
            |theme: &Theme| text::Style {
                color: Some(appearance::muted_text(theme)),
            },
        ));
    }

    let mut children: Vec<Element<'a, M>> = Vec::new();
    if let Some(leading) = leading {
        children.push(leading);
    }
    // Fill makes iced size the trailing control first, so long subtitles wrap
    // instead of squeezing the control into one word per line.
    children.push(title_col.width(Fill).into());
    if let Some(trailing) = trailing {
        children.push(trailing);
    }

    let height = if has_subtitle {
        Length::Shrink
    } else {
        Length::Fixed(48.0)
    };

    let pad = if has_subtitle {
        iced::Padding::ZERO.vertical(appearance::SPACE_XS)
    } else {
        iced::Padding::ZERO
    };

    container(
        row(children)
            .spacing(appearance::SPACE_M)
            .align_y(Alignment::Center),
    )
    .width(Fill)
    .height(height)
    .padding(pad)
    .align_y(Alignment::Center)
    .into()
}

/// A list of rows with balanced vertical spacing and a thin divider between each pair.
pub fn list<'a, M: 'a>(rows: Vec<Element<'a, M>>) -> Element<'a, M> {
    let mut col = iced::widget::Column::new().spacing(appearance::SPACE_S);
    for (index, row) in rows.into_iter().enumerate() {
        if index > 0 {
            col = col.push(divider());
        }
        col = col.push(row);
    }
    col.into()
}

pub fn divider<'a, M: 'a>() -> Element<'a, M> {
    rule::horizontal(1)
        .style(|theme: &Theme| rule::Style {
            color: appearance::border_color(theme),
            radius: 0.0.into(),
            fill_mode: rule::FillMode::Full,
            snap: true,
        })
        .into()
}

/// Reusable collapsible disclosure card header with crisp SVG chevron icon.
pub fn collapsible<'a, M: Clone + 'a>(
    expanded: bool,
    title: String,
    subtitle: Option<String>,
    on_toggle: M,
    body: Element<'a, M>,
) -> Element<'a, M> {
    let chevron = if expanded {
        appearance::Icon::ChevronDown
    } else {
        appearance::Icon::ChevronRight
    };
    let mut label = column![
        text(title)
            .font(appearance::bold_font())
            .size(appearance::FONT_BODY),
    ]
    .spacing(2)
    .width(Fill);
    if let Some(sub) = subtitle {
        label = label.push(
            text(sub)
                .size(appearance::FONT_CAPTION)
                .style(|theme: &Theme| text::Style {
                    color: Some(appearance::muted_text(theme)),
                }),
        );
    }
    let header = button(
        row![
            appearance::svg_icon_themed(chevron, 16.0, appearance::muted_text),
            label,
        ]
        .spacing(appearance::SPACE_S)
        .align_y(Alignment::Center),
    )
    .on_press(on_toggle)
    .width(Fill)
    .padding([appearance::SPACE_S, appearance::SPACE_M])
    .style(appearance::s_button);
    if expanded {
        column![header, body].spacing(appearance::SPACE_M).into()
    } else {
        header.into()
    }
}

/// Smoothly pulsing live status indicator dot.
pub fn pulse_dot<'a, M: 'a>(
    size: f32,
    phase_rad: f32,
    color_fn: impl Fn(&Theme) -> iced::Color + 'static,
) -> Element<'a, M> {
    let alpha = appearance::pulse_alpha(phase_rad);
    container(text(""))
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .style(move |theme: &Theme| container::Style {
            background: Some(iced::Background::Color(color_fn(theme).scale_alpha(alpha))),
            border: iced::Border {
                radius: 999.0.into(),
                ..Default::default()
            },
            ..Default::default()
        })
        .into()
}

/// Shared inline status feedback text (success or WCAG-safe error).
pub fn status_note<'a, M: 'a>(is_err: bool, message: String) -> Element<'a, M> {
    if is_err {
        copyable_error(message, appearance::FONT_CAPTION)
    } else {
        text(message)
            .size(appearance::FONT_CAPTION)
            .style(|theme: &Theme| text::Style {
                color: Some(theme.palette().success),
            })
            .into()
    }
}

/// Shared real-time browser loopback authentication card used in both Onboarding and the root modal.
#[allow(clippy::too_many_arguments)]
pub fn browser_auth_card<'a, M: Clone + 'a>(
    connected: bool,
    status_text: &str,
    stage: Option<(usize, usize)>,
    url: Option<&str>,
    error: Option<&str>,
    elapsed: String,
    pulse_tick: u64,
    on_cancel: M,
    on_reopen: M,
) -> Element<'a, M> {
    let spin_angle = (pulse_tick as f32) * 0.45;

    let badge: Element<'a, M> = if connected {
        status_pill(StatusKind::Ok, "Live · Browser connected".to_string())
    } else {
        container(
            row![
                appearance::svg_icon_spin(
                    appearance::Icon::Loader,
                    13.0,
                    spin_angle,
                    appearance::primary_text,
                ),
                text("Waiting for browser")
                    .size(appearance::FONT_CAPTION)
                    .style(|t: &Theme| text::Style {
                        color: Some(appearance::primary_text(t)),
                    }),
            ]
            .spacing(appearance::SPACE_XS)
            .align_y(Alignment::Center),
        )
        .padding(
            iced::Padding::ZERO
                .vertical(appearance::SPACE_XS)
                .horizontal(appearance::SPACE_S),
        )
        .style(|theme: &Theme| container::Style {
            background: Some(iced::Background::Color(
                appearance::primary_text(theme).scale_alpha(0.15),
            )),
            border: iced::Border {
                radius: appearance::RADIUS_L.into(),
                ..Default::default()
            },
            ..Default::default()
        })
        .into()
    };

    let heading_row = row![
        appearance::app_logo_el(32.0),
        column![
            badge,
            text(if connected {
                "Finish signing in in your browser"
            } else {
                "Opening your browser…"
            })
            .font(appearance::bold_font())
            .size(appearance::FONT_SUBHEAD),
        ]
        .spacing(appearance::SPACE_XS),
    ]
    .spacing(appearance::SPACE_M)
    .align_y(Alignment::Center);

    let stage_prefix = stage
        .map(|(s, t)| format!("Step {s}/{t} · "))
        .unwrap_or_default();

    let status_row = row![
        if connected {
            appearance::live_dot(10.0, (pulse_tick as f32) * 0.45, true)
        } else {
            appearance::svg_icon_spin(
                appearance::Icon::Loader,
                14.0,
                spin_angle,
                appearance::primary_text,
            )
            .into()
        },
        text(format!("{stage_prefix}{status_text}"))
            .size(appearance::FONT_BODY)
            .width(Fill)
            .style(|t: &Theme| text::Style {
                color: Some(appearance::muted_text(t)),
            }),
        text(elapsed)
            .size(appearance::FONT_CAPTION)
            .font(appearance::mono_font())
            .style(|t: &Theme| text::Style {
                color: Some(appearance::muted_text(t)),
            }),
    ]
    .spacing(appearance::SPACE_S)
    .align_y(Alignment::Center);

    let mut content = column![heading_row, status_row].spacing(appearance::SPACE_M);

    if let Some(url) = url {
        content = content.push(
            container(
                super::selectable_text::selectable_text(url.to_string())
                    .mono()
                    .size(appearance::FONT_CAPTION),
            )
            .padding(appearance::SPACE_S)
            .width(Fill)
            .style(|t: &Theme| container::Style {
                background: Some(iced::Background::Color(appearance::surface_card(t))),
                border: iced::Border {
                    width: 1.0,
                    color: appearance::border_color(t),
                    radius: appearance::RADIUS_M.into(),
                },
                ..Default::default()
            }),
        );
    }

    if let Some(err) = error {
        content = content.push(copyable_error(err.to_string(), appearance::FONT_BODY));
    }

    let actions = row![
        button(text("Cancel"))
            .on_press(on_cancel)
            .style(appearance::s_button),
        container(text("")).width(Fill),
        button(text("Open browser again"))
            .on_press_maybe(url.is_some().then_some(on_reopen))
            .style(appearance::p_button),
    ]
    .spacing(appearance::SPACE_S)
    .align_y(Alignment::Center);

    content.push(actions).into()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusKind {
    Ok,
    Warning,
    Danger,
    Neutral,
    Info,
}

impl StatusKind {
    fn color(self, theme: &Theme) -> iced::Color {
        let palette = theme.palette();
        match self {
            StatusKind::Ok => palette.success,
            StatusKind::Warning => palette.warning,
            StatusKind::Danger => appearance::danger_text(theme),
            StatusKind::Neutral => palette.text,
            StatusKind::Info => appearance::primary_text(theme),
        }
    }
}

/// A small rounded pill: tinted background at 15% with coloured caption text.
pub fn status_pill<'a, M: 'a>(kind: StatusKind, label: String) -> Element<'a, M> {
    container(
        text(label)
            .size(appearance::FONT_CAPTION)
            .style(move |theme: &Theme| text::Style {
                color: Some(kind.color(theme)),
            }),
    )
    .padding(
        iced::Padding::ZERO
            .vertical(appearance::SPACE_XS)
            .horizontal(appearance::SPACE_S),
    )
    .style(move |theme: &Theme| container::Style {
        background: Some(iced::Background::Color(kind.color(theme).scale_alpha(0.15))),
        border: iced::Border {
            radius: appearance::RADIUS_L.into(),
            ..Default::default()
        },
        ..Default::default()
    })
    .into()
}

/// A centered empty-state block: crisp vector icon badge, title, muted body, optional action.
pub fn empty_state<'a, M: 'a>(
    icon: appearance::Icon,
    title: String,
    body: String,
    action: Option<Element<'a, M>>,
) -> Element<'a, M> {
    let mut col = column![
        appearance::icon_badge(icon, 56.0, 26.0, appearance::primary_text),
        text(title)
            .font(appearance::bold_font())
            .size(appearance::FONT_SUBHEAD),
        text(body)
            .size(appearance::FONT_BODY)
            .style(|theme: &Theme| text::Style {
                color: Some(appearance::muted_text(theme)),
            }),
    ]
    .spacing(appearance::SPACE_M)
    .align_x(Alignment::Center);

    if let Some(action) = action {
        col = col.push(action);
    }

    container(col)
        .width(Fill)
        .align_x(iced::alignment::Horizontal::Center)
        .padding(appearance::SPACE_XL)
        .into()
}

/// A sidebar navigation entry, 36px tall with RADIUS_M corners, crisp SVG icon,
/// subtle left accent bar when selected, and optional hover shortcut tooltip.
#[allow(dead_code)]
pub fn nav_item<'a, M: Clone + 'a>(
    icon: appearance::Icon,
    label: String,
    selected: bool,
    badge: Option<String>,
    msg: Option<M>,
) -> Element<'a, M> {
    nav_item_with_hint(icon, label, selected, badge, None, msg)
}

pub fn nav_item_with_hint<'a, M: Clone + 'a>(
    icon: appearance::Icon,
    label: String,
    selected: bool,
    badge: Option<String>,
    hint: Option<String>,
    msg: Option<M>,
) -> Element<'a, M> {
    let icon_color = if selected {
        appearance::primary_text
    } else {
        appearance::muted_text
    };

    let indicator: Element<'a, M> = container(text(""))
        .width(Length::Fixed(3.0))
        .height(Length::Fixed(if selected { 16.0 } else { 0.0 }))
        .style(move |theme: &Theme| container::Style {
            background: Some(iced::Background::Color(if selected {
                appearance::primary_text(theme)
            } else {
                iced::Color::TRANSPARENT
            })),
            border: iced::Border {
                radius: 999.0.into(),
                ..Default::default()
            },
            ..Default::default()
        })
        .into();

    let label_el = if selected {
        text(label)
            .font(appearance::bold_font())
            .size(appearance::FONT_BODY)
    } else {
        text(label).size(appearance::FONT_BODY)
    };

    let mut content = row![
        indicator,
        appearance::svg_icon_themed(icon, 16.0, icon_color),
        label_el,
        container(text("")).width(Fill),
    ]
    .spacing(appearance::SPACE_S)
    .align_y(Alignment::Center)
    .width(Fill)
    .height(Fill);

    if let Some(badge_label) = badge {
        content = content.push(
            container(
                text(badge_label)
                    .size(11.0)
                    .font(appearance::bold_font())
                    .style(|_theme: &Theme| text::Style {
                        color: Some(iced::Color::WHITE),
                    }),
            )
            .padding(iced::Padding::ZERO.vertical(2.0).horizontal(6.0))
            .style(|theme: &Theme| container::Style {
                background: Some(iced::Background::Color(theme.palette().primary)),
                border: iced::Border {
                    radius: 999.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            }),
        );
    }

    let btn = button(content)
        .width(Fill)
        .height(36.0)
        .padding(iced::Padding {
            top: 0.0,
            right: appearance::SPACE_S + 2.0,
            bottom: 0.0,
            left: appearance::SPACE_XS,
        })
        .on_press_maybe(msg)
        .style(move |theme: &Theme, status: button::Status| {
            let palette = theme.palette();
            let (background, text_color, border_color) = match status {
                button::Status::Disabled => (
                    iced::Color::TRANSPARENT,
                    appearance::muted_text(theme),
                    iced::Color::TRANSPARENT,
                ),
                _ if selected => (
                    palette.primary.scale_alpha(0.14),
                    appearance::primary_text(theme),
                    appearance::primary_text(theme).scale_alpha(0.18),
                ),
                button::Status::Hovered | button::Status::Pressed => (
                    palette.text.scale_alpha(0.06),
                    palette.text,
                    iced::Color::TRANSPARENT,
                ),
                button::Status::Active => (
                    iced::Color::TRANSPARENT,
                    palette.text.scale_alpha(0.88),
                    iced::Color::TRANSPARENT,
                ),
            };
            button::Style {
                background: Some(iced::Background::Color(background)),
                text_color,
                border: iced::Border {
                    width: 1.0,
                    color: border_color,
                    radius: appearance::RADIUS_M.into(),
                },
                ..Default::default()
            }
        });

    if let Some(hint) = hint {
        let tip = container(
            text(hint)
                .font(appearance::mono_font())
                .size(11.0)
                .style(|theme: &Theme| text::Style {
                    color: Some(theme.palette().text),
                }),
        )
        .padding([4, 8])
        .style(|theme: &Theme| container::Style {
            background: Some(iced::Background::Color(appearance::surface_sidebar(theme))),
            border: iced::Border {
                width: 1.0,
                color: appearance::border_color(theme),
                radius: appearance::RADIUS_S.into(),
            },
            shadow: appearance::modal_shadow(theme),
            ..Default::default()
        });
        tooltip(btn, tip, tooltip::Position::Right)
            .gap(10.0)
            .delay(std::time::Duration::from_millis(450))
            .into()
    } else {
        btn.into()
    }
}

/// Compact keyboard shortcut badge (e.g., `Ctrl+O` or `⌘O`).
pub fn kbd_badge<'a, M: 'a>(label: impl Into<String>) -> Element<'a, M> {
    container(
        text(label.into())
            .font(appearance::mono_font())
            .size(11.0)
            .style(|theme: &Theme| text::Style {
                color: Some(appearance::muted_text(theme)),
            }),
    )
    .padding([2, 6])
    .style(|t: &Theme| container::Style {
        background: Some(iced::Background::Color(appearance::raised(t, 0.05))),
        border: iced::Border {
            width: 1.0,
            color: appearance::border_color(t),
            radius: 5.0.into(),
        },
        ..Default::default()
    })
    .into()
}

/// Full-size container with a semi-transparent backdrop centering a card.
pub fn modal<'a, M: 'a>(content: Element<'a, M>) -> Element<'a, M> {
    let card = modal_card(content);
    // `opaque` makes the backdrop swallow clicks so the UI behind the dialog stays inert.
    opaque(
        container(card)
            .width(Fill)
            .height(Fill)
            .center(Fill)
            .padding(appearance::SPACE_L)
            .style(|_theme: &Theme| container::Style {
                background: Some(iced::Background::Color(iced::Color {
                    r: 0.0,
                    g: 0.0,
                    b: 0.0,
                    a: 0.56,
                })),
                ..Default::default()
            }),
    )
}

/// Modal whose backdrop closes on click.
pub fn modal_dismissable<'a, M: Clone + 'a>(
    content: Element<'a, M>,
    on_dismiss: M,
) -> Element<'a, M> {
    let card = modal_card(content);
    // Clickable backdrop behind an opaque card so clicking inside the card never closes it.
    iced::widget::stack![
        iced::widget::mouse_area(
            container(text(""))
                .width(Fill)
                .height(Fill)
                .style(|_theme: &Theme| container::Style {
                    background: Some(iced::Background::Color(iced::Color {
                        r: 0.0,
                        g: 0.0,
                        b: 0.0,
                        a: 0.56,
                    })),
                    ..Default::default()
                }),
        )
        .on_press(on_dismiss),
        container(opaque(card))
            .width(Fill)
            .height(Fill)
            .center(Fill)
            .padding(appearance::SPACE_L),
    ]
    .into()
}

fn modal_card<'a, M: 'a>(content: Element<'a, M>) -> Element<'a, M> {
    // iced's scrollbar floats over the content; keep a gutter so it never covers buttons.
    let content = container(content).padding(iced::Padding {
        right: appearance::SCROLLBAR_GUTTER,
        ..iced::Padding::ZERO
    });
    container(
        scrollable(content)
            .direction(appearance::thin_scrollbar())
            .style(appearance::s_scrollable)
            .height(iced::Length::Shrink),
    )
    .padding(appearance::SPACE_L)
    .max_width(480.0)
    .style(|theme: &Theme| container::Style {
        background: Some(iced::Background::Color(appearance::surface_card(theme))),
        border: iced::Border {
            width: 1.0,
            color: appearance::border_color(theme),
            radius: 16.0.into(),
        },
        shadow: appearance::modal_shadow(theme),
        ..Default::default()
    })
    .into()
}

/// A confirmation dialog built on [`modal`].
pub fn confirm_dialog<'a, M: Clone + 'a>(
    title: String,
    body: String,
    confirm_label: String,
    on_cancel: M,
    on_confirm: M,
    destructive: bool,
) -> Element<'a, M> {
    let title_text = text(title)
        .font(appearance::bold_font())
        .size(appearance::FONT_SUBHEAD);

    let body_text = text(body);

    let confirm_button = if destructive {
        button(text(confirm_label))
            .on_press(on_confirm)
            .style(appearance::d_button)
    } else {
        button(text(confirm_label))
            .on_press(on_confirm)
            .style(appearance::p_button)
    };

    let actions = row![
        container(text("")).width(Fill),
        button(text(t!("cancel")))
            .on_press(on_cancel)
            .style(appearance::s_button),
        confirm_button,
    ]
    .spacing(appearance::SPACE_M)
    .align_y(Alignment::Center);

    let content = iced::widget::Column::new()
        .push(title_text)
        .push(body_text)
        .push(actions)
        .spacing(appearance::SPACE_M);

    modal(content.into())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)]
pub enum BannerKind {
    Success,
    Info,
    Error,
}

#[derive(Debug, Clone)]
pub struct Banner {
    pub kind: BannerKind,
    pub text: String,
}

#[allow(dead_code)]
impl Banner {
    pub fn success(text: impl Into<String>) -> Self {
        Self {
            kind: BannerKind::Success,
            text: text.into(),
        }
    }

    pub fn info(text: impl Into<String>) -> Self {
        Self {
            kind: BannerKind::Info,
            text: text.into(),
        }
    }

    pub fn error(text: impl Into<String>) -> Self {
        Self {
            kind: BannerKind::Error,
            text: text.into(),
        }
    }
}

/// A full-width inline toast banner with crisp SVG icon, soft tint, and dismiss button.
pub fn banner_view<'a, M: Clone + 'a>(banner: &'a Banner, on_dismiss: M) -> Element<'a, M> {
    let (icon, kind): (appearance::Icon, fn(&Theme) -> iced::Color) = match banner.kind {
        BannerKind::Success => (appearance::Icon::CheckCircle, |theme| theme.palette().success),
        BannerKind::Info => (appearance::Icon::Info, appearance::primary_text),
        BannerKind::Error => (appearance::Icon::AlertTriangle, appearance::danger_text),
    };

    let container_style = move |theme: &Theme| container::Style {
        background: Some(iced::Background::Color(kind(theme).scale_alpha(0.09))),
        border: iced::Border {
            width: 1.0,
            color: kind(theme).scale_alpha(0.32),
            radius: appearance::RADIUS_M.into(),
        },
        ..Default::default()
    };

    let dismiss = button(appearance::svg_icon_themed(
        appearance::Icon::X,
        14.0,
        appearance::muted_text,
    ))
    .on_press(on_dismiss)
    .style(appearance::ghost_button)
    .padding(5);

    let content = row![
        appearance::svg_icon_themed(icon, 16.0, kind),
        container(super::selectable_text::selectable_text(banner.text.clone()).size(appearance::FONT_CAPTION)).width(Fill),
        dismiss,
    ]
    .spacing(appearance::SPACE_S + 2.0)
    .align_y(Alignment::Center);

    container(content)
        .width(Fill)
        .padding([appearance::SPACE_S, appearance::SPACE_M])
        .style(container_style)
        .into()
}

/// Red error text the user can select and copy, like text in a browser.
pub fn copyable_error<'a, M: 'a>(message: String, size: f32) -> Element<'a, M> {
    super::selectable_text::selectable_text(message)
        .size(size)
        .danger()
        .into()
}

/// A subtle info icon with a styled hover tooltip explaining `text`.
pub fn help<'a, M: 'a>(text_content: String) -> Element<'a, M> {
    let icon = appearance::svg_icon_themed(appearance::Icon::Info, 13.0, appearance::muted_text);

    let tooltip_content = container(
        text(text_content)
            .size(appearance::FONT_CAPTION)
            .style(|theme: &Theme| text::Style {
                color: Some(theme.palette().text),
            }),
    )
    .padding([appearance::SPACE_S, appearance::SPACE_M])
    .max_width(260.0)
    .style(|theme: &Theme| container::Style {
        background: Some(iced::Background::Color(appearance::surface_sidebar(theme))),
        border: iced::Border {
            width: 1.0,
            color: appearance::border_color(theme),
            radius: appearance::RADIUS_M.into(),
        },
        shadow: appearance::modal_shadow(theme),
        ..Default::default()
    });

    tooltip(icon, tooltip_content, tooltip::Position::Top)
        .gap(6.0)
        .delay(std::time::Duration::from_millis(160))
        .into()
}

/// A labeled field: label on top, control in the middle, optional helper text below.
pub fn field<'a, M: 'a>(
    label: String,
    helper: Option<String>,
    control: Element<'a, M>,
) -> Element<'a, M> {
    let mut col = iced::widget::Column::new()
        .push(text(label).size(appearance::FONT_CAPTION))
        .push(control)
        .spacing(appearance::SPACE_XS);

    if let Some(helper_text) = helper {
        col = col.push(
            text(helper_text)
                .size(appearance::FONT_CAPTION)
                .style(|theme: &Theme| text::Style {
                    color: Some(appearance::muted_text(theme)),
                }),
        );
    }

    col.into()
}

/// A bold section title.
#[allow(dead_code)]
pub fn section_title<'a, M: 'a>(title: String) -> Element<'a, M> {
    text(title)
        .font(appearance::bold_font())
        .size(appearance::FONT_SUBHEAD)
        .into()
}
