use std::sync::{Arc, Mutex, mpsc};

use iced::widget::{button, column, container, row, scrollable, stack, text};
use iced::{Alignment, Center, Element, Length::Fill, Task, Theme};
use rust_i18n::t;

use super::components;
use crate::appearance::{self, Icon, RingState};
use crate::screen::install_error;
use crate::subscriptions::{InstallEvent, InstallOutcome, InstallStep};

pub type ProgressReceiver = Arc<Mutex<mpsc::Receiver<InstallEvent>>>;

#[derive(Debug, Clone)]
pub struct ProgressContext {
    pub app_name: String,
    pub device_name: Option<String>,
    pub export: bool,
    pub apple_id_signing: bool,
    /// False only for "keep original signature" mode.
    pub re_signs: bool,
    pub auto_refresh: bool,
}

#[derive(Debug, Clone)]
pub enum Message {
    Event(InstallEvent),
    Back,
    Retry,
    SignInAgain,
    InstallAnother,
    Done,
    ViewApps,
    CopyError,
    ShowInFolder,
    InstallationFinished,
    ExportCancelled,
}

pub struct ProgressScreen {
    ctx: ProgressContext,
    current_step: Option<InstallStep>,
    completed: Vec<InstallStep>,
    percent: i32,
    result: Option<Result<InstallOutcome, String>>,
    pub is_installing: bool,
    pub progress_rx: Option<ProgressReceiver>,
}

impl ProgressScreen {
    pub fn new(ctx: ProgressContext) -> Self {
        Self {
            ctx,
            current_step: None,
            completed: Vec::new(),
            percent: 0,
            result: None,
            is_installing: false,
            progress_rx: None,
        }
    }

    pub fn app_name(&self) -> &str {
        &self.ctx.app_name
    }

    pub fn percent(&self) -> i32 {
        self.percent
    }

    pub fn start_installation(&mut self, rx: ProgressReceiver) {
        self.is_installing = true;
        self.percent = 0;
        self.current_step = None;
        self.completed.clear();
        self.result = None;
        self.progress_rx = Some(rx);
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Event(event) => match event {
                InstallEvent::Step(step, percent) => {
                    match self.current_step {
                        Some(current) if current == step => {}
                        Some(current) => {
                            self.completed.push(current);
                            self.current_step = Some(step);
                        }
                        None => {
                            self.current_step = Some(step);
                        }
                    }
                    self.percent = percent;
                    Task::none()
                }
                InstallEvent::Done(outcome) => {
                    if let Some(step) = self.current_step.take() {
                        self.completed.push(step);
                    }
                    self.percent = 100;
                    self.is_installing = false;
                    self.progress_rx = None;
                    let cancelled = matches!(outcome, InstallOutcome::ExportCancelled);
                    self.result = Some(Ok(outcome));
                    if cancelled {
                        Task::done(Message::ExportCancelled)
                    } else {
                        Task::done(Message::InstallationFinished)
                    }
                }
                InstallEvent::Failed(err) => {
                    self.result = Some(Err(err));
                    self.is_installing = false;
                    self.progress_rx = None;
                    Task::none()
                }
            },
            Message::CopyError => {
                if let Some(Err(err)) = &self.result {
                    return iced::clipboard::write(err.clone());
                }
                Task::none()
            }
            Message::ShowInFolder => {
                if let Some(Ok(InstallOutcome::Exported(path))) = &self.result
                    && let Some(parent) = path.parent() {
                        let parent = parent.to_path_buf();
                        std::thread::spawn(move || {
                            let _ = open::that(parent);
                        });
                    }
                Task::none()
            }
            // Navigation messages are handled by the root.
            Message::Back
            | Message::Retry
            | Message::SignInAgain
            | Message::InstallAnother
            | Message::ViewApps
            | Message::Done
            | Message::InstallationFinished
            | Message::ExportCancelled => Task::none(),
        }
    }

    pub fn view(&self, spin_angle: f32) -> Element<'_, Message> {
        match &self.result {
            Some(Ok(outcome)) => self.view_success(outcome),
            Some(Err(err)) => self.view_failure(err),
            None => self.view_running(spin_angle),
        }
    }

    fn view_running(&self, spin_angle: f32) -> Element<'_, Message> {
        let title = if self.ctx.export {
            format!("Exporting {}", self.ctx.app_name)
        } else {
            let device = self.ctx.device_name.clone().unwrap_or_default();
            format!("Installing {}", self.ctx.app_name)
                + if device.is_empty() { "" } else { " → " }
                + &device
        };

        let frac = (self.percent as f32 / 100.0).clamp(0.0, 1.0);
        let ring = stack![
            appearance::progress_ring(116.0, 6.0, RingState::Progress(frac), spin_angle),
            container(
                text(format!("{}%", self.percent.clamp(0, 100)))
                    .font(appearance::bold_font())
                    .size(22.0),
            )
            .width(116.0)
            .height(116.0)
            .center(116.0),
        ];

        let mut content = column![
            center_x(ring),
            center_x(
                text(title)
                    .font(appearance::bold_font())
                    .size(appearance::THEME_FONT_SIZE_HEADING),
            ),
            center_x(components::card(self.view_step_list(spin_angle))),
        ]
        .spacing(appearance::SPACE_L);

        if !self.ctx.export {
            content = content.push(center_x(hint_text("Keep device connected and unlocked")));
        }

        container(container(content).max_width(480.0).width(Fill))
            .width(Fill)
            .height(Fill)
            .padding(appearance::SPACE_XL)
            .center(Fill)
            .into()
    }

    fn view_failure<'a>(&'a self, err: &'a str) -> Element<'a, Message> {
        let kind = install_error::classify(err);
        let (title, hint) = install_error::title_and_hint(kind);

        let ring = appearance::progress_ring(88.0, 5.0, RingState::Failed, 0.0);

        // The raw error is selectable and copyable; it wraps inside the card.
        let error_card = components::card(
            column![
                text(title)
                    .font(appearance::bold_font())
                    .size(appearance::FONT_SUBHEAD)
                    .style(|theme: &Theme| text::Style {
                        color: Some(appearance::danger_text(theme)),
                    }),
                text(hint)
                    .size(appearance::FONT_CAPTION)
                    .style(|theme: &Theme| text::Style {
                        color: Some(appearance::muted_text(theme)),
                    }),
                components::divider(),
                components::copyable_error(err.to_string(), appearance::FONT_CAPTION),
            ]
            .spacing(appearance::SPACE_S)
            .width(Fill)
            .into(),
        );

        let retry_futile = matches!(
            kind,
            install_error::InstallErrorKind::IdentityInvalidOrRevoked
                | install_error::InstallErrorKind::ProfileMismatch
                | install_error::InstallErrorKind::InvalidEntitlements
        );

        let mut buttons = row![
            button(appearance::icon_label(
                Icon::Copy,
                "Copy Error",
                14.0,
            ))
            .on_press(Message::CopyError)
            .style(appearance::s_button),
            button(appearance::icon_label(
                Icon::ChevronLeft,
                t!("back").to_string(),
                14.0,
            ))
            .on_press(Message::Back)
            .style(if retry_futile {
                appearance::p_button
            } else {
                appearance::s_button
            }),
            button(appearance::icon_label_light(
                Icon::Refresh,
                t!("progress_retry").to_string(),
                14.0,
            ))
            .on_press(Message::Retry)
            .style(if retry_futile {
                appearance::s_button
            } else {
                appearance::p_button
            }),
        ]
        .spacing(appearance::SPACE_S)
        .align_y(Alignment::Center);

        if kind == install_error::InstallErrorKind::SessionExpired {
            buttons = buttons.push(
                button(text(t!("progress_sign_in_again")))
                    .on_press(Message::SignInAgain)
                    .style(appearance::p_button),
            );
        }

        let buttons = buttons.wrap();

        scrollable(
            container(
                container(
                    column![
                        center_x(ring),
                        center_x(self.view_step_list(0.0)),
                        error_card,
                        center_x(buttons),
                    ]
                    .spacing(appearance::SPACE_L),
                )
                .width(Fill)
                .max_width(640.0)
                .padding(appearance::SPACE_XL),
            )
            .center_x(Fill),
        )
        .direction(appearance::thin_scrollbar())
        .style(appearance::s_scrollable)
        .width(Fill)
        .height(Fill)
        .into()
    }

    fn view_success<'a>(&'a self, outcome: &'a InstallOutcome) -> Element<'a, Message> {
        let ring = appearance::progress_ring(96.0, 5.5, RingState::Success, 0.0);

        match outcome {
            InstallOutcome::Installed => {
                let device = self.ctx.device_name.clone().unwrap_or_default();
                let title = text(if device.is_empty() {
                    format!("{} installed", self.ctx.app_name)
                } else {
                    format!("{} installed on {device}", self.ctx.app_name)
                })
                .font(appearance::bold_font())
                .size(appearance::THEME_FONT_SIZE_HEADING);

                let mut card_content = column![center_x(ring), center_x(title)].spacing(appearance::SPACE_S);

                if self.ctx.apple_id_signing {
                    card_content = card_content
                        .push(center_x(hint_text("First launch: Settings › General › VPN & Device Management › Trust")))
                        .push(center_x(if self.ctx.auto_refresh {
                            hint_text("Auto-refresh active (7-day expiry).")
                        } else {
                            hint_text("Free Apple ID apps expire after 7 days.")
                        }));
                }

                let mut buttons = row![
                    button(appearance::icon_label_light(
                        Icon::Plus,
                        "Install Another",
                        14.0,
                    ))
                    .on_press(Message::InstallAnother)
                    .style(appearance::p_button),
                ]
                .spacing(appearance::SPACE_S)
                .align_y(Alignment::Center);
                if self.ctx.apple_id_signing && self.ctx.auto_refresh {
                    buttons = buttons.push(
                        button(text(t!("progress_view_in_my_apps")))
                            .on_press(Message::ViewApps)
                            .style(appearance::s_button),
                    );
                }
                let buttons = buttons.push(
                    button(text(t!("progress_done")))
                        .on_press(Message::Done)
                        .style(appearance::s_button),
                );

                container(
                    container(
                        column![components::card(card_content.into()), center_x(buttons)]
                            .spacing(appearance::SPACE_L),
                    )
                    .max_width(520.0)
                    .width(Fill),
                )
                .width(Fill)
                .height(Fill)
                .padding(appearance::SPACE_XL)
                .center(Fill)
                .into()
            }
            InstallOutcome::Exported(path) => {
                let file_name = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("package.ipa");
                let title = text(format!("Saved {file_name}"))
                    .font(appearance::bold_font())
                    .size(appearance::THEME_FONT_SIZE_HEADING);

                let path_text = text(path.to_string_lossy().to_string())
                    .font(appearance::mono_font())
                    .size(appearance::FONT_CAPTION)
                    .style(|theme: &Theme| text::Style {
                        color: Some(appearance::muted_text(theme)),
                    });

                let buttons = row![
                    button(appearance::icon_label(
                        Icon::Folder,
                        t!("progress_show_in_folder").to_string(),
                        14.0,
                    ))
                    .on_press(Message::ShowInFolder)
                    .style(appearance::s_button),
                    button(appearance::icon_label_light(
                        Icon::Plus,
                        "Install Another",
                        14.0,
                    ))
                    .on_press(Message::InstallAnother)
                    .style(appearance::p_button),
                    button(text(t!("progress_done")))
                        .on_press(Message::Done)
                        .style(appearance::s_button),
                ]
                .spacing(appearance::SPACE_S)
                .align_y(Alignment::Center)
                .wrap();

                container(
                    container(
                        column![
                            components::card(
                                column![center_x(ring), center_x(title), center_x(path_text)]
                                    .spacing(appearance::SPACE_S)
                                    .into(),
                            ),
                            center_x(buttons),
                        ]
                        .spacing(appearance::SPACE_L),
                    )
                    .max_width(520.0)
                    .width(Fill),
                )
                .width(Fill)
                .height(Fill)
                .padding(appearance::SPACE_XL)
                .center(Fill)
                .into()
            }
            InstallOutcome::ExportCancelled => column![text("")].into(),
        }
    }

    fn view_step_list(&self, spin_angle: f32) -> Element<'_, Message> {
        let steps = step_list(&self.ctx);
        let has_error = matches!(&self.result, Some(Err(_)));

        let mut rows: Vec<Element<'_, Message>> = Vec::new();
        for step in steps {
            let completed = self.completed.contains(&step);
            let current = self.current_step == Some(step);

            let marker: Element<'_, Message> = if completed {
                appearance::svg_icon_themed(Icon::CheckCircle, 15.0, |theme: &Theme| {
                    theme.palette().success
                })
                .into()
            } else if current {
                if has_error {
                    appearance::svg_icon_themed(Icon::X, 15.0, appearance::danger_text).into()
                } else {
                    appearance::svg_icon_spin(
                        Icon::Loader,
                        15.0,
                        spin_angle,
                        appearance::primary_text,
                    )
                    .into()
                }
            } else {
                container(
                    container(text(""))
                        .width(6.0)
                        .height(6.0)
                        .style(|theme: &Theme| container::Style {
                            background: Some(iced::Background::Color(
                                theme.palette().text.scale_alpha(0.22),
                            )),
                            border: iced::Border {
                                radius: 999.0.into(),
                                ..Default::default()
                            },
                            ..Default::default()
                        }),
                )
                .width(15.0)
                .height(15.0)
                .center(15.0)
                .into()
            };

            let label = if current && !has_error {
                text(step_label(step))
                    .font(appearance::bold_font())
                    .size(appearance::FONT_CAPTION)
                    .style(|theme: &Theme| text::Style {
                        color: Some(appearance::primary_text(theme)),
                    })
            } else if completed {
                text(step_label(step)).size(appearance::FONT_CAPTION)
            } else {
                text(step_label(step))
                    .size(appearance::FONT_CAPTION)
                    .style(|theme: &Theme| text::Style {
                        color: Some(appearance::muted_text(theme)),
                    })
            };

            rows.push(
                row![marker, label]
                    .spacing(appearance::SPACE_S)
                    .align_y(Alignment::Center)
                    .into(),
            );
        }

        column(rows).spacing(appearance::SPACE_S).into()
    }
}

/// Centers `content` horizontally within a full-width container.
fn center_x<'a, M: 'a>(content: impl Into<Element<'a, M>>) -> Element<'a, M> {
    container(content.into()).width(Fill).align_x(Center).into()
}

/// Small muted hint line used inside the result cards.
fn hint_text<'a, M: 'a>(content: impl Into<String>) -> Element<'a, M> {
    text(content.into())
        .size(appearance::FONT_CAPTION)
        .style(|theme: &Theme| text::Style {
            color: Some(appearance::muted_text(theme)),
        })
        .into()
}

fn step_list(ctx: &ProgressContext) -> Vec<InstallStep> {
    let mut steps = vec![InstallStep::Prepare];
    if ctx.apple_id_signing {
        steps.push(InstallStep::VerifyAccount);
        steps.push(InstallStep::RegisterDevice);
    }
    steps.push(InstallStep::Extract);
    if ctx.re_signs {
        steps.push(InstallStep::Sign);
    }
    if ctx.export {
        steps.push(InstallStep::Export);
    } else {
        steps.push(InstallStep::Send);
        steps.push(InstallStep::Install);
        if ctx.auto_refresh && ctx.apple_id_signing {
            steps.push(InstallStep::SaveForRefresh);
        }
    }
    steps
}

fn step_label(step: InstallStep) -> String {
    match step {
        InstallStep::Prepare => t!("progress_step_preparing").to_string(),
        InstallStep::VerifyAccount => t!("progress_step_account").to_string(),
        InstallStep::RegisterDevice => t!("progress_step_device").to_string(),
        InstallStep::Extract => t!("progress_step_extracting").to_string(),
        InstallStep::Sign => t!("progress_step_signing").to_string(),
        InstallStep::Send => t!("progress_step_sending").to_string(),
        InstallStep::Install => t!("progress_step_installing").to_string(),
        InstallStep::Export => t!("progress_step_exporting").to_string(),
        InstallStep::SaveForRefresh => t!("progress_step_saving").to_string(),
    }
}
