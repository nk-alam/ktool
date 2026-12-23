use iced::widget::{button, column, container, row, text};
use iced::{Alignment, Center, Element, Fill, Length, Task, Theme};
use ktool_utils::Package;
use rust_i18n::t;

use super::components;
use crate::appearance::{self, Icon};

const GITHUB_URL: &str = "https://github.com/nk-alam/ktool";

#[derive(Debug, Clone)]
pub enum Message {
    FilesHovered,
    FilesHoveredLeft,
    FilesDropped(Vec<std::path::PathBuf>),
    OpenFileDialog,
    FilesSelected(Vec<std::path::PathBuf>),
    PackagesLoaded(Vec<Package>, Vec<String>),
    /// Several apps, or files that could not be read next to those that could.
    NavigateToQueue(Vec<Package>, Vec<String>),
    NavigateToInstaller(ktool_utils::Package),
    #[allow(dead_code)]
    NavigateToUtilities,
    OpenGitHub,
    /// Handled by the root.
    OpenSources,
    /// Handled by the root.
    OpenSigning,
    /// Handled by the root.
    OpenDevices,
}

#[derive(Debug, Clone, Default)]
pub struct GeneralScreen {
    pub is_hovering: bool,
    pub error: Option<String>,
    pub loading: bool,
    /// Files dropped while others are being read.
    pending: Vec<std::path::PathBuf>,
    pub loaded: Vec<Package>,
    errors: Vec<String>,
}

pub async fn pick_package() -> Option<std::path::PathBuf> {
    rfd::AsyncFileDialog::new()
        .add_filter(t!("ipa"), &["ipa", "tipa"])
        .set_title(t!("select_ipa"))
        .pick_file()
        .await
        .map(|file| file.path().to_path_buf())
}

pub async fn pick_packages() -> Vec<std::path::PathBuf> {
    rfd::AsyncFileDialog::new()
        .add_filter(t!("ipa"), &["ipa", "tipa"])
        .set_title(t!("select_ipa"))
        .pick_files()
        .await
        .unwrap_or_default()
        .iter()
        .map(|file| file.path().to_path_buf())
        .collect()
}

/// Reads packages on another thread: copying a large IPA would freeze the window.
/// `done` gets the packages and one message per unreadable file.
pub fn load_packages<M: Send + 'static>(
    paths: Vec<std::path::PathBuf>,
    done: fn(Vec<Package>, Vec<String>) -> M,
) -> Task<M> {
    crate::subscriptions::run_in_background(
        move || async move {
            let mut packages = Vec::new();
            let mut errors = Vec::new();
            for path in paths {
                let name = path.file_name().unwrap_or_default().to_string_lossy();
                match Package::new(path.clone()) {
                    Ok(package) => packages.push(package),
                    Err(e) => errors.push(
                        t!("home_invalid_file", reason = format!("{name}: {e}")).to_string(),
                    ),
                }
            }
            Ok((packages, errors))
        },
        move |result| match result {
            Ok((packages, errors)) => done(packages, errors),
            Err(e) => done(Vec::new(), vec![e]),
        },
    )
}

impl GeneralScreen {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::FilesHovered => {
                self.is_hovering = true;
                self.error = None;
                Task::none()
            }
            Message::FilesHoveredLeft => {
                self.is_hovering = false;
                Task::none()
            }
            Message::OpenFileDialog => Task::perform(pick_packages(), Message::FilesSelected),
            Message::FilesSelected(paths) => self.load(paths),
            Message::FilesDropped(paths) => {
                self.is_hovering = false;
                let (packages, others): (Vec<_>, Vec<_>) = paths.into_iter().partition(|path| {
                    path.extension().is_some_and(|e| {
                        e.eq_ignore_ascii_case("ipa") || e.eq_ignore_ascii_case("tipa")
                    })
                });
                let task = self.load(packages);
                if let Some(path) = others.first() {
                    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("file");
                    self.error = Some(t!("home_unsupported_file", name = name).to_string());
                }
                task
            }
            Message::PackagesLoaded(packages, errors) => {
                self.loading = false;
                self.loaded.extend(packages);
                self.errors.extend(errors);
                if !self.pending.is_empty() {
                    let pending = std::mem::take(&mut self.pending);
                    return self.load(pending);
                }

                let mut packages = std::mem::take(&mut self.loaded);
                let errors = std::mem::take(&mut self.errors);
                match (packages.len(), errors.is_empty()) {
                    (0, _) => {
                        self.error = (!errors.is_empty()).then(|| errors.join("\n"));
                        Task::none()
                    }
                    (1, true) => Task::done(Message::NavigateToInstaller(packages.remove(0))),
                    _ => Task::done(Message::NavigateToQueue(packages, errors)),
                }
            }
            Message::OpenGitHub => {
                let _ = open::that(GITHUB_URL);
                Task::none()
            }
            _ => Task::none(),
        }
    }

    fn load(&mut self, paths: Vec<std::path::PathBuf>) -> Task<Message> {
        if self.loading {
            self.pending.extend(paths);
            return Task::none();
        }
        if paths.is_empty() {
            return Task::none();
        }
        self.loading = true;
        self.error = None;
        load_packages(paths, Message::PackagesLoaded)
    }

    pub fn view(
        &self,
        device_name: Option<String>,
        layout: appearance::LayoutMode,
        pulse_phase: f32,
        spin_angle: f32,
    ) -> Element<'_, Message> {
        let is_hovering = self.is_hovering;
        let has_device = device_name.is_some();

        let drop_zone_style = move |theme: &Theme| {
            let palette = theme.palette();
            container::Style {
                background: Some(iced::Background::Color(if is_hovering {
                    palette.primary.scale_alpha(0.10)
                } else {
                    appearance::surface_card(theme)
                })),
                border: iced::Border {
                    width: if is_hovering { 2.0 } else { 1.5 },
                    color: if is_hovering {
                        appearance::primary_text(theme)
                    } else {
                        appearance::border_color(theme)
                    },
                    radius: 16.0.into(),
                },
                shadow: if is_hovering {
                    iced::Shadow {
                        color: palette.primary.scale_alpha(0.22),
                        offset: iced::Vector::new(0.0, 4.0),
                        blur_radius: 18.0,
                    }
                } else {
                    iced::Shadow::default()
                },
                ..Default::default()
            }
        };

        let hero_visual: Element<'_, Message> = if self.loading {
            container(appearance::svg_icon_spin(
                Icon::Loader,
                40.0,
                spin_angle,
                appearance::primary_text,
            ))
            .width(Length::Fixed(72.0))
            .height(Length::Fixed(72.0))
            .center(Length::Fixed(72.0))
            .style(|theme: &Theme| container::Style {
                background: Some(iced::Background::Color(
                    appearance::primary_text(theme).scale_alpha(0.12),
                )),
                border: iced::Border {
                    radius: 20.0.into(),
                    width: 1.0,
                    color: appearance::primary_text(theme).scale_alpha(0.28),
                },
                ..Default::default()
            })
            .into()
        } else {
            appearance::app_logo_el(72.0)
        };

        let headline = if self.loading {
            t!("utilities_loading").to_string()
        } else if is_hovering {
            t!("home_drop_release").to_string()
        } else {
            "Drop an .ipa or .tipa to install".to_string()
        };

        let ctas = row![
            button(appearance::icon_label_light(
                Icon::Upload,
                t!("import_ipa").to_string(),
                15.0,
            ))
            .padding([appearance::SPACE_S + 2.0, appearance::SPACE_L])
            .on_press_maybe((!self.loading).then_some(Message::OpenFileDialog))
            .style(appearance::p_button),
            button(appearance::icon_label(
                Icon::Store,
                "Browse Apps Store",
                15.0,
            ))
            .padding([appearance::SPACE_S + 2.0, appearance::SPACE_L])
            .on_press_maybe((!self.loading).then_some(Message::OpenSources))
            .style(appearance::s_button),
        ]
        .spacing(appearance::SPACE_M)
        .align_y(Center)
        .wrap();

        let drop_zone = container(
            column![
                hero_visual,
                text(headline)
                    .font(appearance::bold_font())
                    .size(appearance::FONT_TITLE)
                    .align_x(Center),
                text("Sign with .p12 certificates, App Store Connect API, Ad-Hoc, or Apple ID — no login required.")
                    .size(appearance::FONT_CAPTION)
                    .align_x(Center)
                    .style(|theme: &Theme| text::Style {
                        color: Some(appearance::muted_text(theme)),
                    }),
                ctas,
            ]
            .spacing(appearance::SPACE_M)
            .align_x(Center)
            .padding(iced::Padding {
                top: appearance::SPACE_XL,
                bottom: appearance::SPACE_XL,
                left: appearance::SPACE_L,
                right: appearance::SPACE_L,
            }),
        )
        .width(Fill)
        .max_width(layout.content_max_width())
        .center_x(Fill)
        .style(drop_zone_style);

        let quick_actions: Element<'_, Message> = if matches!(layout, appearance::LayoutMode::Compact)
        {
            column![
                quick_card(
                    Icon::Store,
                    "Apps Store",
                    "Fetch IPAs from dynamic HTTPS repos",
                    Message::OpenSources,
                ),
                quick_card(
                    Icon::ShieldCheck,
                    "Signing & Certs",
                    "Manage .p12, CSR, .p8, or Apple ID",
                    Message::OpenSigning,
                ),
                quick_card(
                    Icon::Wrench,
                    "Device Tools",
                    "Pair, inspect logs & manage apps",
                    Message::OpenDevices,
                ),
            ]
            .spacing(appearance::SPACE_S)
            .into()
        } else {
            row![
                quick_card(
                    Icon::Store,
                    "Apps Store",
                    "Fetch IPAs from dynamic HTTPS repos",
                    Message::OpenSources,
                ),
                quick_card(
                    Icon::ShieldCheck,
                    "Signing & Certs",
                    "Manage .p12, CSR, .p8, or Apple ID",
                    Message::OpenSigning,
                ),
                quick_card(
                    Icon::Wrench,
                    "Device Tools",
                    "Pair, inspect logs & manage apps",
                    Message::OpenDevices,
                ),
            ]
            .spacing(appearance::SPACE_M)
            .width(Fill)
            .into()
        };

        let status_dot: Element<'_, Message> = if has_device {
            components::pulse_dot(8.0, pulse_phase, |t: &Theme| t.palette().success)
        } else {
            components::pulse_dot(8.0, 0.0, appearance::muted_text)
        };
        let readiness_text = match device_name {
            Some(name) => t!("home_ready", device = name).to_string(),
            None => t!("home_no_device").to_string(),
        };

        let footer = row![
            container(
                row![
                    status_dot,
                    text(readiness_text)
                        .size(appearance::FONT_CAPTION)
                        .style(|theme: &Theme| text::Style {
                            color: Some(appearance::muted_text(theme)),
                        }),
                ]
                .spacing(appearance::SPACE_S)
                .align_y(Center),
            )
            .padding([appearance::SPACE_XS, appearance::SPACE_M])
            .style(|theme: &Theme| container::Style {
                background: Some(iced::Background::Color(appearance::surface_card(theme))),
                border: iced::Border {
                    width: 1.0,
                    color: appearance::border_color(theme),
                    radius: 999.0.into(),
                },
                ..Default::default()
            }),
            container(text("")).width(Fill),
            button(
                row![
                    appearance::svg_icon_themed(Icon::Star, 13.0, appearance::muted_text),
                    text(t!("star_us"))
                        .size(appearance::FONT_CAPTION)
                        .style(|theme: &Theme| text::Style {
                            color: Some(appearance::muted_text(theme)),
                        }),
                ]
                .spacing(appearance::SPACE_XS)
                .align_y(Center),
            )
            .padding([appearance::SPACE_XS, appearance::SPACE_S])
            .on_press(Message::OpenGitHub)
            .style(appearance::ghost_button),
        ]
        .width(Fill)
        .align_y(Alignment::Center)
        .wrap();

        let mut stack = column![drop_zone, quick_actions].spacing(appearance::SPACE_M);
        if let Some(err) = &self.error {
            stack = stack.push(components::card(components::copyable_error(
                err.clone(),
                appearance::FONT_CAPTION,
            )));
        }
        stack = stack.push(footer);

        container(
            iced::widget::scrollable(
                container(stack.width(Fill).max_width(layout.content_max_width()))
                    .center_x(Fill)
                    .padding(iced::Padding {
                        right: appearance::SCROLLBAR_GUTTER,
                        ..iced::Padding::new(appearance::SPACE_XL)
                    }),
            )
            .direction(appearance::thin_scrollbar())
            .style(appearance::s_scrollable)
            .width(Fill)
            .height(Fill),
        )
        .width(Fill)
        .height(Fill)
        .center_y(Fill)
        .into()
    }
}

fn quick_card<'a>(
    icon: Icon,
    title: &'static str,
    subtitle: &'static str,
    msg: Message,
) -> Element<'a, Message> {
    button(
        row![
            appearance::icon_badge(icon, 36.0, 18.0, appearance::primary_text),
            column![
                text(title)
                    .font(appearance::bold_font())
                    .size(appearance::FONT_BODY),
                text(subtitle)
                    .size(appearance::FONT_CAPTION)
                    .style(|theme: &Theme| text::Style {
                        color: Some(appearance::muted_text(theme)),
                    }),
            ]
            .spacing(2)
            .width(Fill),
            appearance::svg_icon_themed(Icon::ChevronRight, 14.0, appearance::muted_text),
        ]
        .spacing(appearance::SPACE_M)
        .align_y(Center),
    )
    .width(Fill)
    .padding(appearance::SPACE_M)
    .on_press(msg)
    .style(appearance::card_button)
    .into()
}
