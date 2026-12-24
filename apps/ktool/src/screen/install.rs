use std::time::{Duration, Instant};

use iced::animation::Easing;
use iced::widget::{button, column, container, mouse_area, row, stack, text};
use iced::{Alignment, Animation, Center, Element, Fill, Length, Task, Theme, mouse};
use ktool_utils::Package;
use rust_i18n::t;

use super::components;
use crate::appearance::{self, Icon, RingState};

#[derive(Debug, Clone)]
pub enum Message {
    FilesHovered,
    FilesHoveredLeft,
    PointerHover(bool),
    FilesDropped(Vec<std::path::PathBuf>),
    OpenFileDialog,
    FilesSelected(Vec<std::path::PathBuf>),
    PackagesLoaded(Vec<Package>, Vec<String>),
    /// Several apps, or files that could not be read next to those that could.
    NavigateToQueue(Vec<Package>, Vec<String>),
    NavigateToInstaller(ktool_utils::Package),
    DismissError,
    /// Handled by the root.
    OpenSources,
}

#[derive(Debug, Clone)]
pub struct GeneralScreen {
    pub is_hovering: bool,
    pub pointer_over: bool,
    hover_anim: Animation<bool>,
    pub error: Option<String>,
    pub loading: bool,
    /// Files dropped while others are being read.
    pending: Vec<std::path::PathBuf>,
    pub loaded: Vec<Package>,
    errors: Vec<String>,
}

impl Default for GeneralScreen {
    fn default() -> Self {
        Self {
            is_hovering: false,
            pointer_over: false,
            hover_anim: Animation::new(false)
                .duration(Duration::from_millis(220))
                .easing(Easing::EaseOutCubic),
            error: None,
            loading: false,
            pending: Vec::new(),
            loaded: Vec::new(),
            errors: Vec::new(),
        }
    }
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

    pub fn is_animating(&self, now: Instant) -> bool {
        self.loading || self.is_hovering || self.hover_anim.is_animating(now)
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        let now = Instant::now();
        match message {
            Message::FilesHovered => {
                self.is_hovering = true;
                self.hover_anim.go_mut(true, now);
                self.error = None;
                Task::none()
            }
            Message::FilesHoveredLeft => {
                self.is_hovering = false;
                self.hover_anim.go_mut(self.pointer_over, now);
                Task::none()
            }
            Message::PointerHover(over) => {
                self.pointer_over = over;
                if !self.is_hovering {
                    self.hover_anim.go_mut(over, now);
                }
                Task::none()
            }
            Message::DismissError => {
                self.error = None;
                Task::none()
            }
            Message::OpenFileDialog => Task::perform(pick_packages(), Message::FilesSelected),
            Message::FilesSelected(paths) => self.load(paths),
            Message::FilesDropped(paths) => {
                self.is_hovering = false;
                self.hover_anim.go_mut(false, now);
                let (packages, others): (Vec<_>, Vec<_>) = paths.into_iter().partition(|path| {
                    path.extension().is_some_and(|e| {
                        e.eq_ignore_ascii_case("ipa") || e.eq_ignore_ascii_case("tipa")
                    })
                });
                let unsupported: Vec<String> = others
                    .iter()
                    .map(|path| {
                        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("file");
                        t!("home_unsupported_file", name = name).to_string()
                    })
                    .collect();

                if packages.is_empty() {
                    if !unsupported.is_empty() {
                        self.error = Some(unsupported.join("\n"));
                    }
                    return Task::none();
                }

                // Preserve unsupported-file notices when mixed with valid packages.
                self.errors.extend(unsupported);
                self.load(packages)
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
            Message::OpenSources => Task::none(),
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
        now: Instant,
        layout: appearance::LayoutMode,
        window_height: f32,
        phase: f32,
    ) -> Element<'_, Message> {
        let hover_t = self.hover_anim.interpolate(0.0, 1.0, now);
        let zone_height = (window_height - 150.0).clamp(300.0, 440.0);
        let zone_max_width = match layout {
            appearance::LayoutMode::Compact => 520.0,
            appearance::LayoutMode::Regular => 620.0,
            appearance::LayoutMode::Wide => 680.0,
        };

        let hero_visual: Element<'_, Message> = if self.loading {
            appearance::progress_ring(68.0, 4.0, RingState::Progress(0.0), phase * 2.4)
        } else {
            let icon_lift = hover_t * 3.0;
            container(appearance::app_logo_el(64.0))
                .padding(iced::Padding {
                    bottom: icon_lift,
                    top: (3.0 - icon_lift).max(0.0),
                    ..iced::Padding::ZERO
                })
                .into()
        };

        let headline = if self.loading {
            "Opening package…"
        } else if self.is_hovering {
            "Release to open"
        } else {
            "Drop .ipa or .tipa"
        };

        let subtitle = if self.loading {
            "Reading bundle metadata"
        } else if self.is_hovering {
            "Drop multiple files to queue"
        } else {
            "Sign and install to iOS"
        };

        let ctas = row![
            button(appearance::icon_label_light(
                Icon::Upload,
                "Choose File",
                15.0,
            ))
            .padding([11.0, 22.0])
            .on_press_maybe((!self.loading).then_some(Message::OpenFileDialog))
            .style(appearance::p_button),
            button(appearance::icon_label(Icon::Store, "Apps Store", 15.0))
                .padding([11.0, 20.0])
                .on_press_maybe((!self.loading).then_some(Message::OpenSources))
                .style(appearance::s_button),
        ]
        .spacing(appearance::SPACE_M)
        .align_y(Center)
        .wrap();

        let shortcut_hint = row![
            components::kbd_badge(format!("{} O", appearance::mod_key_label())),
            text("or drop multiple files")
                .size(appearance::FONT_CAPTION)
                .style(|theme: &Theme| text::Style {
                    color: Some(appearance::muted_text(theme).scale_alpha(0.75)),
                }),
        ]
        .spacing(appearance::SPACE_S)
        .align_y(Center);

        let foreground = container(
            column![
                hero_visual,
                column![
                    text(headline)
                        .font(appearance::bold_font())
                        .size(24.0)
                        .align_x(Center),
                    text(subtitle)
                        .size(appearance::FONT_BODY)
                        .align_x(Center)
                        .style(|theme: &Theme| text::Style {
                            color: Some(appearance::muted_text(theme)),
                        }),
                ]
                .spacing(6)
                .align_x(Center),
                container(ctas).padding(iced::Padding {
                    top: appearance::SPACE_S,
                    ..iced::Padding::ZERO
                }),
                container(shortcut_hint).padding(iced::Padding {
                    top: appearance::SPACE_XS,
                    ..iced::Padding::ZERO
                }),
            ]
            .spacing(appearance::SPACE_M)
            .align_x(Center)
            .padding(appearance::SPACE_XL),
        )
        .width(Fill)
        .height(Fill)
        .center(Fill);

        let backdrop = appearance::drop_zone_backdrop(hover_t, phase, self.loading, 20.0);
        let drop_zone = mouse_area(
            container(stack![backdrop, foreground])
                .width(Fill)
                .height(Length::Fixed(zone_height))
                .max_width(zone_max_width),
        )
        .on_enter(Message::PointerHover(true))
        .on_exit(Message::PointerHover(false))
        .interaction(mouse::Interaction::Pointer);

        let mut stack_col = column![drop_zone]
            .spacing(appearance::SPACE_M)
            .align_x(Center)
            .width(Fill)
            .max_width(zone_max_width);

        if let Some(err) = &self.error {
            stack_col = stack_col.push(
                container(
                    row![
                        appearance::svg_icon_themed(
                            Icon::AlertTriangle,
                            15.0,
                            appearance::danger_text,
                        ),
                        container(components::copyable_error(
                            err.clone(),
                            appearance::FONT_CAPTION,
                        ))
                        .width(Fill),
                        button(appearance::svg_icon_themed(
                            Icon::X,
                            14.0,
                            appearance::muted_text,
                        ))
                        .padding(4)
                        .on_press(Message::DismissError)
                        .style(appearance::ghost_button),
                    ]
                    .spacing(appearance::SPACE_S)
                    .align_y(Alignment::Center),
                )
                .width(Fill)
                .padding([appearance::SPACE_S, appearance::SPACE_M])
                .style(|theme: &Theme| container::Style {
                    background: Some(iced::Background::Color(
                        appearance::danger_text(theme).scale_alpha(0.08),
                    )),
                    border: iced::Border {
                        width: 1.0,
                        color: appearance::danger_text(theme).scale_alpha(0.32),
                        radius: appearance::RADIUS_M.into(),
                    },
                    ..Default::default()
                }),
            );
        }

        container(stack_col)
            .width(Fill)
            .height(Fill)
            .padding(appearance::SPACE_XL)
            .center(Fill)
            .into()
    }
}
