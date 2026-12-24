use iced::futures::SinkExt;
use iced::widget::{button, column, container, row, text, text_input};
use iced::{Alignment, Element, Fill, Task, Theme};
use ktool_core::auth::{LoginStage, TwoFactorAction, TwoFactorMethod, TwoFactorRequest};
use ktool_core::auth::Account;
use ktool_store::GsaAccount;
use rust_i18n::t;
use std::sync::mpsc as std_mpsc;

use crate::appearance;
use crate::screen::components;
use crate::screen::login_error;
use crate::screen::selectable_text;

#[derive(Debug, Clone)]
pub enum Message {
    EmailChanged(String),
    PasswordChanged(String),
    LoginSubmit,
    LoginCancel,
    LoginSuccess(GsaAccount),
    LoginFailed(String),
    StageUpdate(LoginStage),
    TwoFactorCodeChanged(String),
    TwoFactorSubmit,
    TwoFactorCancel,
    SendCodeViaSms(u32),
    SendCodeViaVoice(u32),
    ResendDeviceCode,
    OpenDynamicLink(String),
    RequestTwoFactor {
        method: TwoFactorMethod,
        phones: Vec<(u32, String, String)>,
        active_phone_id: Option<u32>,
        /// Apple rejected the last code; stay on the code screen and say so.
        code_rejected: bool,
        status_message: Option<String>,
        delivery_error: Option<String>,
        cant_use_phone_url: Option<String>,
    },
    ToggleShowPassword(bool),
    RetryLogin,
    ToggleDetails,
    OpenLink(&'static str),
    ResetAnisette,
    OpenBrowserAuth,
    Tick,
}

pub struct LoginForm {
    email: String,
    password: String,
    two_factor_code: String,
    login_error: Option<String>,
    two_factor_error: Option<String>,
    failure: Option<String>,
    show_details: bool,
    /// Set when the user backs out of 2FA, so the resulting failure isn't shown as an error.
    cancelled: bool,
    is_logging_in: bool,
    show_two_factor: bool,
    current_stage: Option<LoginStage>,
    started_at: Option<std::time::Instant>,
    pulse_tick: u64,
    two_factor_method: TwoFactorMethod,
    active_phone_id: Option<u32>,
    two_factor_status: Option<String>,
    two_factor_delivery_error: Option<String>,
    cant_use_phone_url: Option<String>,
    trusted_phones: Vec<(u32, String, String)>,
    two_factor_tx: Option<std_mpsc::Sender<Result<TwoFactorAction, String>>>,
    show_password: bool,
}

impl LoginForm {
    pub fn new() -> Self {
        Self {
            email: String::new(),
            password: String::new(),
            two_factor_code: String::new(),
            login_error: None,
            two_factor_error: None,
            failure: None,
            show_details: false,
            cancelled: false,
            is_logging_in: false,
            show_two_factor: false,
            current_stage: None,
            started_at: None,
            pulse_tick: 0,
            two_factor_method: TwoFactorMethod::Device,
            active_phone_id: None,
            two_factor_status: None,
            two_factor_delivery_error: None,
            cant_use_phone_url: None,
            trusted_phones: Vec::new(),
            two_factor_tx: None,
            show_password: false,
        }
    }

    pub fn is_logging_in(&self) -> bool {
        self.is_logging_in
    }

    /// True while an attempt started from this form is in flight or waiting for a 2FA code.
    pub fn is_awaiting_result(&self) -> bool {
        self.is_logging_in || self.show_two_factor
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::EmailChanged(email) => {
                self.email = email;
                Task::none()
            }
            Message::PasswordChanged(password) => {
                self.password = password;
                Task::none()
            }
            Message::ToggleShowPassword(checked) => {
                self.show_password = checked;
                Task::none()
            }
            Message::LoginSubmit => self.start_login(),
            Message::RetryLogin => {
                self.show_two_factor = false;
                self.failure = None;
                self.show_details = false;
                self.start_login()
            }
            Message::RequestTwoFactor {
                method,
                phones,
                active_phone_id,
                code_rejected,
                status_message,
                delivery_error,
                cant_use_phone_url,
            } => {
                self.show_two_factor = true;
                self.is_logging_in = false;
                self.two_factor_method = method;
                self.active_phone_id = active_phone_id;
                self.trusted_phones = phones;
                self.two_factor_status = status_message;
                self.two_factor_delivery_error = delivery_error;
                if cant_use_phone_url.is_some() {
                    self.cant_use_phone_url = cant_use_phone_url;
                }
                self.two_factor_code.clear();
                self.login_error = None;
                self.two_factor_error =
                    code_rejected.then(|| t!("login_error_code_rejected").to_string());
                self.failure = None;
                Task::none()
            }
            Message::LoginCancel => {
                self.two_factor_tx = None;
                Task::none()
            }
            Message::LoginSuccess(_account) => {
                self.login_error = None;
                self.two_factor_error = None;
                self.failure = None;
                self.current_stage = None;
                self.started_at = None;
                self.password.clear();
                self.two_factor_tx = None;
                Task::none()
            }
            Message::StageUpdate(stage) => {
                if self.started_at.is_none() {
                    self.started_at = Some(std::time::Instant::now());
                }
                self.current_stage = Some(stage);
                Task::none()
            }
            Message::Tick => {
                self.pulse_tick = self.pulse_tick.wrapping_add(1);
                Task::none()
            }
            Message::OpenBrowserAuth => Task::none(),
            Message::LoginFailed(error) => {
                self.is_logging_in = false;
                self.current_stage = None;
                self.started_at = None;
                self.two_factor_tx = None;
                if std::mem::take(&mut self.cancelled) {
                    self.show_two_factor = false;
                    self.two_factor_code.clear();
                    self.two_factor_error = None;
                    return Task::none();
                }
                let kind = login_error::classify(&error);
                if kind == login_error::LoginErrorKind::WrongCode && self.show_two_factor {
                    // Stay on the 2FA screen, show the card there.
                    self.failure = Some(error);
                    self.show_details = false;
                    self.login_error = None;
                    self.two_factor_error = None;
                } else {
                    // Return to the credentials view so the card + Try again make sense.
                    self.show_two_factor = false;
                    self.two_factor_code.clear();
                    self.failure = Some(error);
                    self.show_details = false;
                    self.login_error = None;
                    self.two_factor_error = None;
                }
                Task::none()
            }
            Message::TwoFactorCodeChanged(code) => {
                self.two_factor_code = code;
                self.two_factor_error = None;
                Task::none()
            }
            Message::TwoFactorSubmit => {
                let code = self.two_factor_code.trim().to_string();
                if code.is_empty() {
                    self.two_factor_error = Some(t!("login_error_code_required").to_string());
                    return Task::none();
                }

                // The attempt is over once it failed; only the card's Try again can restart it.
                let Some(tx) = &self.two_factor_tx else {
                    return Task::none();
                };
                let _ = tx.send(Ok(TwoFactorAction::SubmitCode(code)));
                self.is_logging_in = true;
                self.current_stage = Some(LoginStage::VerifyingCode);
                self.started_at = Some(std::time::Instant::now());
                Task::none()
            }
            Message::SendCodeViaSms(phone_id) => {
                if let Some(tx) = &self.two_factor_tx {
                    let _ = tx.send(Ok(TwoFactorAction::SendSms(phone_id)));
                }
                self.two_factor_error = None;
                self.two_factor_delivery_error = None;
                self.two_factor_status = Some("Requesting SMS verification code...".to_string());
                self.current_stage = Some(LoginStage::SendingTwoFactor(TwoFactorMethod::Sms));
                self.started_at = Some(std::time::Instant::now());
                self.is_logging_in = true;
                Task::none()
            }
            Message::SendCodeViaVoice(phone_id) => {
                if let Some(tx) = &self.two_factor_tx {
                    let _ = tx.send(Ok(TwoFactorAction::SendVoice(phone_id)));
                }
                self.two_factor_error = None;
                self.two_factor_delivery_error = None;
                self.two_factor_status = Some("Requesting phone call from Apple...".to_string());
                self.current_stage = Some(LoginStage::SendingTwoFactor(TwoFactorMethod::Voice));
                self.started_at = Some(std::time::Instant::now());
                self.is_logging_in = true;
                Task::none()
            }
            Message::ResendDeviceCode => {
                if let Some(tx) = &self.two_factor_tx {
                    let _ = tx.send(Ok(TwoFactorAction::ResendDevice));
                }
                self.two_factor_error = None;
                self.two_factor_delivery_error = None;
                self.two_factor_status =
                    Some("Sending prompt to your trusted devices...".to_string());
                self.current_stage = Some(LoginStage::SendingTwoFactor(TwoFactorMethod::Device));
                self.started_at = Some(std::time::Instant::now());
                self.is_logging_in = true;
                Task::none()
            }
            Message::OpenDynamicLink(url) => {
                let _ = open::that(url);
                Task::none()
            }
            Message::TwoFactorCancel => {
                if let Some(tx) = self.two_factor_tx.take() {
                    let _ = tx.send(Err(t!("login_error_cancelled").to_string()));
                    self.cancelled = true;
                }
                self.show_two_factor = false;
                self.two_factor_code.clear();
                self.failure = None;
                Task::none()
            }
            Message::ToggleDetails => {
                self.show_details = !self.show_details;
                Task::none()
            }
            Message::OpenLink(url) => {
                let _ = open::that(url);
                Task::none()
            }
            Message::ResetAnisette => {
                // No-op in the form; parents handle it (onboarding -> root confirm dialog,
                // settings sheet -> root confirm dialog).
                Task::none()
            }
        }
    }

    fn start_login(&mut self) -> Task<Message> {
        if self.email.trim().is_empty() || self.password.is_empty() {
            self.login_error = Some(t!("login_error_credentials").to_string());
            return Task::none();
        }

        self.is_logging_in = true;
        self.show_two_factor = false;
        self.cancelled = false;
        self.login_error = None;
        self.two_factor_error = None;
        self.failure = None;
        self.show_details = false;
        self.started_at = Some(std::time::Instant::now());
        self.current_stage = Some(LoginStage::ConnectingAnisette(
            crate::defaults::get_anisette_v3_url(),
        ));
        let email = self.email.trim().to_string();
        let password = self.password.clone();

        let (tx, rx) = std_mpsc::channel::<Result<TwoFactorAction, String>>();
        self.two_factor_tx = Some(tx);

        Task::run(Self::perform_login(email, password, rx), |msg| msg)
    }

    /// `cancel_label` adds a secondary button in the footer (Cancel in the sheet, Back in onboarding).
    pub fn view(&self, cancel_label: Option<String>) -> Element<'_, Message> {
        let body: Element<'_, Message> = if self.show_two_factor {
            self.view_two_factor()
        } else {
            self.view_login()
        };

        let mut footer = row![]
            .spacing(appearance::SPACE_S)
            .align_y(Alignment::Center);

        if let Some(cancel_label) = cancel_label {
            let cancel_msg = if self.show_two_factor {
                Message::TwoFactorCancel
            } else {
                Message::LoginCancel
            };
            footer = footer.push(
                button(
                    row![
                        appearance::svg_icon_themed(
                            appearance::Icon::ChevronLeft,
                            13.0,
                            appearance::muted_text,
                        ),
                        text(cancel_label).size(appearance::FONT_CAPTION),
                    ]
                    .spacing(appearance::SPACE_XS)
                    .align_y(Alignment::Center),
                )
                .on_press(cancel_msg)
                .padding([appearance::SPACE_XS + 2.0, appearance::SPACE_S])
                .style(appearance::ghost_button),
            );
        }

        footer = footer.push(container(text("")).width(Fill));

        if !self.show_two_factor && !self.is_logging_in {
            footer = footer.push(
                button(
                    row![
                        appearance::svg_icon_themed(
                            appearance::Icon::Globe,
                            12.0,
                            appearance::primary_text,
                        ),
                        text("Use Browser Instead \u{2197}").size(appearance::FONT_CAPTION),
                    ]
                    .spacing(appearance::SPACE_XS)
                    .align_y(Alignment::Center),
                )
                .on_press(Message::OpenBrowserAuth)
                .padding(0)
                .style(appearance::link_button),
            );
        }

        container(column![body, footer].spacing(appearance::SPACE_M)).into()
    }

    fn view_login(&self) -> Element<'_, Message> {
        let header = column![
            container(appearance::app_logo_el(44.0))
                .width(Fill)
                .center_x(Fill),
            text("Sign in with Apple ID")
                .font(appearance::bold_font())
                .size(appearance::FONT_TITLE)
                .width(Fill)
                .align_x(iced::alignment::Horizontal::Center),
            row![
                appearance::svg_icon_themed(
                    appearance::Icon::Lock,
                    12.0,
                    appearance::muted_text,
                ),
                text("Credentials sent directly to Apple.")
                    .size(appearance::FONT_CAPTION)
                    .style(|theme: &Theme| text::Style {
                        color: Some(appearance::muted_text(theme)),
                    }),
            ]
            .spacing(appearance::SPACE_XS)
            .align_y(Alignment::Center),
        ]
        .spacing(appearance::SPACE_XS)
        .align_x(Alignment::Center);

        let email_input = text_input("name@example.com", &self.email)
            .on_input(Message::EmailChanged)
            .style(appearance::s_text_input)
            .padding([appearance::SPACE_S + 2.0, appearance::SPACE_M])
            .width(Fill);

        let password_placeholder = t!("login_password_placeholder").to_string();
        let mut password_input = text_input(&password_placeholder, &self.password)
            .on_input(Message::PasswordChanged)
            .secure(!self.show_password)
            .style(appearance::s_text_input)
            .padding([appearance::SPACE_S + 2.0, appearance::SPACE_M])
            .width(Fill);
        if !self.is_logging_in {
            password_input = password_input.on_submit(Message::LoginSubmit);
        }

        let eye_icon = if self.show_password {
            appearance::Icon::EyeOff
        } else {
            appearance::Icon::Eye
        };
        let eye_toggle = button(appearance::svg_icon_themed(
            eye_icon,
            16.0,
            appearance::muted_text,
        ))
        .on_press(Message::ToggleShowPassword(!self.show_password))
        .padding([appearance::SPACE_S + 2.0, appearance::SPACE_S + 4.0])
        .style(appearance::s_button);

        let email_field = components::field("Apple ID".to_string(), None, email_input.into());

        let mut password_field_content = column![
            row![password_input, eye_toggle]
                .spacing(appearance::SPACE_XS)
                .align_y(Alignment::Center),
        ]
        .spacing(appearance::SPACE_XS);

        if let Some(error) = &self.login_error {
            password_field_content = password_field_content.push(components::copyable_error(
                error.clone(),
                appearance::FONT_CAPTION,
            ));
        }

        let password_field = components::field(
            "Password".to_string(),
            None,
            password_field_content.into(),
        );

        let submit_content: Element<'_, Message> = if self.is_logging_in {
            row![
                appearance::svg_icon_spin(
                    appearance::Icon::Loader,
                    15.0,
                    (self.pulse_tick as f32) * 0.65,
                    |_| iced::Color::WHITE,
                ),
                text(t!("login_loading"))
                    .font(appearance::bold_font())
                    .style(|_| text::Style {
                        color: Some(iced::Color::WHITE),
                    }),
            ]
            .spacing(appearance::SPACE_S)
            .align_y(Alignment::Center)
            .into()
        } else {
            text("Sign In")
                .font(appearance::bold_font())
                .style(|_| text::Style {
                    color: Some(iced::Color::WHITE),
                })
                .into()
        };

        let submit_btn = button(
            container(submit_content)
                .width(Fill)
                .align_x(iced::alignment::Horizontal::Center),
        )
        .on_press_maybe(if self.is_logging_in {
            None
        } else {
            Some(Message::LoginSubmit)
        })
        .padding([appearance::SPACE_S + 3.0, appearance::SPACE_L])
        .width(Fill)
        .style(appearance::p_button);

        let mut content = column![header, email_field, password_field, submit_btn]
            .spacing(appearance::SPACE_M);

        if let Some(stage) = &self.current_stage {
            content = content.push(view_stage_timeline(stage, self.started_at, self.pulse_tick));
        }

        if let Some(raw) = &self.failure {
            content = content.push(self.view_failure(raw));
        }

        content.into()
    }

    fn view_two_factor(&self) -> Element<'_, Message> {
        let active_phone_label = self
            .active_phone_id
            .and_then(|id| self.trusted_phones.iter().find(|(pid, _, _)| *pid == id))
            .or_else(|| self.trusted_phones.first())
            .map(|(_, dial, last_two)| {
                if !dial.is_empty() {
                    dial.as_str()
                } else {
                    last_two.as_str()
                }
            });

        let (method_icon, description) = match self.two_factor_method {
            TwoFactorMethod::Device => (
                appearance::Icon::Smartphone,
                "Enter the 6-digit code shown on your trusted Apple device.".to_string(),
            ),
            TwoFactorMethod::Sms => (
                appearance::Icon::MessageSquare,
                if let Some(masked) = active_phone_label {
                    format!("Enter the 6-digit code texted to {masked}.")
                } else {
                    t!("login_two_fa_sms_desc").to_string()
                },
            ),
            TwoFactorMethod::Voice => (
                appearance::Icon::Phone,
                if let Some(masked) = active_phone_label {
                    format!("Apple is calling {masked}. Enter the 6-digit code.")
                } else {
                    "Apple is calling your trusted phone. Enter the 6-digit code.".to_string()
                },
            ),
        };

        let header = column![
            container(appearance::icon_badge(
                method_icon,
                46.0,
                22.0,
                appearance::primary_text,
            ))
            .width(Fill)
            .center_x(Fill),
            text("Verify Your Identity")
                .font(appearance::bold_font())
                .size(appearance::FONT_TITLE)
                .width(Fill)
                .align_x(iced::alignment::Horizontal::Center),
            text(description)
                .size(appearance::FONT_CAPTION)
                .width(Fill)
                .align_x(iced::alignment::Horizontal::Center)
                .style(|theme: &Theme| text::Style {
                    color: Some(appearance::muted_text(theme)),
                }),
        ]
        .spacing(appearance::SPACE_XS)
        .align_x(Alignment::Center);

        let mut code_input = text_input("000000", &self.two_factor_code)
            .on_input(Message::TwoFactorCodeChanged)
            .font(appearance::mono_font())
            .align_x(iced::alignment::Horizontal::Center)
            .style(appearance::s_text_input)
            .padding([appearance::SPACE_M, appearance::SPACE_L])
            .size(22.0)
            .width(Fill);
        if !self.is_logging_in {
            code_input = code_input.on_submit(Message::TwoFactorSubmit);
        }

        let latest_hint = text(t!("login_two_fa_latest_hint"))
            .size(11.0)
            .width(Fill)
            .align_x(iced::alignment::Horizontal::Center)
            .style(|theme: &Theme| text::Style {
                color: Some(appearance::muted_text(theme)),
            });
        let mut code_field_content = column![code_input, latest_hint].spacing(appearance::SPACE_XS);

        if let Some(status) = &self.two_factor_status {
            code_field_content = code_field_content.push(
                container(
                    row![
                        appearance::svg_icon_themed(
                            appearance::Icon::CheckCircle,
                            13.0,
                            |t: &Theme| t.palette().success,
                        ),
                        text(status.clone())
                            .size(appearance::FONT_CAPTION)
                            .style(|theme: &Theme| text::Style {
                                color: Some(theme.palette().success),
                            }),
                    ]
                    .spacing(appearance::SPACE_XS)
                    .align_y(Alignment::Center),
                )
                .padding([appearance::SPACE_S, appearance::SPACE_M])
                .width(Fill)
                .style(|theme: &Theme| container::Style {
                    background: Some(iced::Background::Color(
                        theme.palette().success.scale_alpha(0.10),
                    )),
                    border: iced::Border {
                        width: 1.0,
                        color: theme.palette().success.scale_alpha(0.35),
                        radius: appearance::RADIUS_M.into(),
                    },
                    ..Default::default()
                }),
            );
        }

        if let Some(error) = &self.two_factor_delivery_error {
            code_field_content = code_field_content.push(
                container(components::copyable_error(
                    error.clone(),
                    appearance::FONT_CAPTION,
                ))
                .padding([appearance::SPACE_S, appearance::SPACE_M])
                .width(Fill)
                .style(|theme: &Theme| container::Style {
                    background: Some(iced::Background::Color(
                        theme.palette().danger.scale_alpha(0.08),
                    )),
                    border: iced::Border {
                        width: 1.0,
                        color: theme.palette().danger.scale_alpha(0.35),
                        radius: appearance::RADIUS_M.into(),
                    },
                    ..Default::default()
                }),
            );
        }

        if let Some(error) = &self.two_factor_error {
            code_field_content = code_field_content.push(components::copyable_error(
                error.clone(),
                appearance::FONT_CAPTION,
            ));
        }

        let verify_content: Element<'_, Message> = if self.is_logging_in {
            row![
                appearance::svg_icon_spin(
                    appearance::Icon::Loader,
                    15.0,
                    (self.pulse_tick as f32) * 0.65,
                    |_| iced::Color::WHITE,
                ),
                text(t!("login_verifying"))
                    .font(appearance::bold_font())
                    .style(|_| text::Style {
                        color: Some(iced::Color::WHITE),
                    }),
            ]
            .spacing(appearance::SPACE_S)
            .align_y(Alignment::Center)
            .into()
        } else {
            text(t!("login_verify"))
                .font(appearance::bold_font())
                .style(|_| text::Style {
                    color: Some(iced::Color::WHITE),
                })
                .into()
        };

        let verify_button = button(
            container(verify_content)
                .width(Fill)
                .align_x(iced::alignment::Horizontal::Center),
        )
        .on_press_maybe(if self.is_logging_in || self.two_factor_tx.is_none() {
            None
        } else {
            Some(Message::TwoFactorSubmit)
        })
        .padding([appearance::SPACE_S + 3.0, appearance::SPACE_L])
        .width(Fill)
        .style(appearance::p_button);

        let mut content = column![header, code_field_content, verify_button]
            .spacing(appearance::SPACE_M);

        if let Some(stage) = &self.current_stage {
            content = content.push(view_stage_timeline(stage, self.started_at, self.pulse_tick));
        }

        let mut options_rows = column![
            text("Didn't receive a code?")
                .font(appearance::bold_font())
                .size(appearance::FONT_CAPTION),
        ]
        .spacing(appearance::SPACE_S);

        for (id, dial, last_two) in &self.trusted_phones {
            let masked = if !dial.is_empty() {
                dial.clone()
            } else if !last_two.is_empty() {
                format!("\u{2022}\u{2022}\u{2022}\u{2022}{last_two}")
            } else {
                "trusted number".to_string()
            };

            let sms_label = if self.two_factor_method == TwoFactorMethod::Sms {
                "Text again"
            } else {
                "Text (SMS)"
            };
            let sms_btn = button(
                row![
                    appearance::svg_icon_themed(
                        appearance::Icon::MessageSquare,
                        14.0,
                        appearance::muted_text,
                    ),
                    column![
                        text(sms_label)
                            .font(appearance::bold_font())
                            .size(appearance::FONT_CAPTION),
                        text(masked.clone())
                            .size(11.0)
                            .style(|theme: &Theme| text::Style {
                                color: Some(appearance::muted_text(theme)),
                            }),
                    ]
                    .spacing(1),
                ]
                .spacing(appearance::SPACE_S)
                .align_y(Alignment::Center)
                .width(Fill),
            )
            .on_press_maybe(if self.is_logging_in {
                None
            } else {
                Some(Message::SendCodeViaSms(*id))
            })
            .padding([appearance::SPACE_S, appearance::SPACE_S + 2.0])
            .width(Fill)
            .style(appearance::s_button);

            let voice_btn = button(
                row![
                    appearance::svg_icon_themed(
                        appearance::Icon::Phone,
                        14.0,
                        appearance::muted_text,
                    ),
                    column![
                        text("Phone call")
                            .font(appearance::bold_font())
                            .size(appearance::FONT_CAPTION),
                        text(masked)
                            .size(11.0)
                            .style(|theme: &Theme| text::Style {
                                color: Some(appearance::muted_text(theme)),
                            }),
                    ]
                    .spacing(1),
                ]
                .spacing(appearance::SPACE_S)
                .align_y(Alignment::Center)
                .width(Fill),
            )
            .on_press_maybe(if self.is_logging_in {
                None
            } else {
                Some(Message::SendCodeViaVoice(*id))
            })
            .padding([appearance::SPACE_S, appearance::SPACE_S + 2.0])
            .width(Fill)
            .style(appearance::s_button);

            options_rows = options_rows.push(
                row![sms_btn, voice_btn]
                    .spacing(appearance::SPACE_S)
                    .width(Fill),
            );
        }

        let resend_device_btn = button(
            row![
                appearance::svg_icon_themed(
                    appearance::Icon::Smartphone,
                    13.0,
                    appearance::muted_text,
                ),
                text("Send to trusted Apple device").size(appearance::FONT_CAPTION),
            ]
            .spacing(appearance::SPACE_XS + 2.0)
            .align_y(Alignment::Center),
        )
        .on_press_maybe(if self.is_logging_in {
            None
        } else {
            Some(Message::ResendDeviceCode)
        })
        .padding([appearance::SPACE_S, appearance::SPACE_M])
        .width(Fill)
        .style(appearance::s_button);
        options_rows = options_rows.push(resend_device_btn);

        if let Some(url) = &self.cant_use_phone_url {
            let recovery_link = button(
                text("Cannot use this number? \u{2197}").size(appearance::FONT_CAPTION),
            )
            .on_press(Message::OpenDynamicLink(url.clone()))
            .padding(0)
            .style(appearance::link_button);
            options_rows = options_rows.push(recovery_link);
        }

        content = content.push(
            container(options_rows)
                .padding(appearance::SPACE_M)
                .width(Fill)
                .style(|theme: &Theme| container::Style {
                    background: Some(iced::Background::Color(appearance::raised(theme, 0.03))),
                    border: iced::Border {
                        width: 1.0,
                        color: appearance::border_color(theme),
                        radius: appearance::RADIUS_M.into(),
                    },
                    ..Default::default()
                }),
        );

        if let Some(raw) = &self.failure {
            content = content.push(self.view_failure(raw));
        }

        content.into()
    }

    fn view_failure(&self, raw: &str) -> Element<'_, Message> {
        let kind = login_error::classify(raw);
        let troubleshooting = login_error::troubleshooting(kind, raw);

        let header = row![
            appearance::icon_badge(
                appearance::Icon::AlertTriangle,
                30.0,
                15.0,
                appearance::danger_text,
            ),
            text(troubleshooting.title)
                .font(appearance::bold_font())
                .size(appearance::FONT_BODY)
                .style(|theme: &Theme| text::Style {
                    color: Some(appearance::danger_text(theme)),
                }),
        ]
        .spacing(appearance::SPACE_S)
        .align_y(Alignment::Center);

        let summary = text(troubleshooting.summary).size(appearance::FONT_CAPTION);

        let things_to_try = text(t!("login_trouble_things_to_try"))
            .font(appearance::bold_font())
            .size(appearance::FONT_CAPTION);

        let mut steps_column = column![].spacing(appearance::SPACE_XS);
        for (i, step) in troubleshooting.steps.iter().enumerate() {
            let number = text(format!("{}.", i + 1))
                .size(appearance::FONT_CAPTION)
                .width(16)
                .style(|theme: &Theme| text::Style {
                    color: Some(appearance::muted_text(theme)),
                });
            let mut step_body = column![text(step.clone()).size(appearance::FONT_CAPTION)]
                .spacing(appearance::SPACE_XS)
                .width(Fill);
            // The link sits under the step that mentions it, so "check the status page"
            // is directly followed by the page itself.
            if troubleshooting.link_step == Some(i)
                && let Some((label, url)) = &troubleshooting.link
            {
                step_body = step_body.push(link_button(label.clone(), url));
            }
            steps_column = steps_column.push(row![number, step_body].spacing(appearance::SPACE_S));
        }

        let try_again_button = button(text(t!("login_trouble_try_again")))
            .on_press_maybe(if self.is_logging_in {
                None
            } else {
                Some(Message::RetryLogin)
            })
            .style(appearance::p_button);

        let mut actions = row![try_again_button].spacing(appearance::SPACE_S);

        if troubleshooting.offer_reset_anisette {
            actions = actions.push(
                button(text(t!("settings_reset_adi")))
                    .on_press(Message::ResetAnisette)
                    .style(appearance::s_button),
            );
        }

        if let (Some((label, url)), None) = (&troubleshooting.link, troubleshooting.link_step) {
            let (label, url) = (label.clone(), *url);
            actions = actions.push(
                button(text(format!("{} \u{2197}", label)))
                    .on_press(Message::OpenLink(url))
                    .style(appearance::s_button),
            );
        }

        let details_label = if self.show_details {
            t!("login_trouble_hide_details")
        } else {
            t!("login_trouble_show_details")
        };
        let details_toggle = button(
            row![
                appearance::svg_icon_themed(
                    if self.show_details {
                        appearance::Icon::ChevronDown
                    } else {
                        appearance::Icon::ChevronRight
                    },
                    12.0,
                    appearance::muted_text,
                ),
                text(details_label).size(appearance::FONT_CAPTION),
            ]
            .spacing(appearance::SPACE_XS)
            .align_y(Alignment::Center),
        )
        .on_press(Message::ToggleDetails)
        .style(|theme: &Theme, _status| iced::widget::button::Style {
            background: None,
            text_color: appearance::muted_text(theme),
            border: iced::Border::default(),
            shadow: iced::Shadow::default(),
            snap: false,
        })
        .padding(0);

        let mut card_content = column![
            header,
            summary,
            things_to_try,
            steps_column,
            actions.wrap(),
            details_toggle,
        ]
        .spacing(appearance::SPACE_S + 2.0);

        if self.show_details {
            let details_text = selectable_text::selectable_text(raw)
                .size(appearance::FONT_CAPTION);
            card_content = card_content.push(details_text);
        }

        // Error card: danger-tinted background at low alpha, danger border, RADIUS_L corners.
        container(card_content)
            .padding(appearance::SPACE_L)
            .width(Fill)
            .style(|theme: &Theme| container::Style {
                background: Some(iced::Background::Color(
                    theme.palette().danger.scale_alpha(0.08),
                )),
                border: iced::Border {
                    width: 1.0,
                    color: theme.palette().danger.scale_alpha(0.4),
                    radius: appearance::RADIUS_L.into(),
                },
                ..Default::default()
            })
            .into()
    }

    fn perform_login(
        email: String,
        password: String,
        two_factor_rx: std_mpsc::Receiver<Result<TwoFactorAction, String>>,
    ) -> impl iced::futures::Stream<Item = Message> {
        iced::stream::channel(
            10,
            move |mut output: futures::channel::mpsc::Sender<Message>| async move {
                let (bridge_tx, mut bridge_rx) = tokio::sync::mpsc::unbounded_channel::<Message>();
                let email_clone = email.clone();

                std::thread::spawn(move || {
                    let rt = tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build()
                        .unwrap();

                    let anisette_config = crate::defaults::anisette_config();

                    let stage_tx = bridge_tx.clone();
                    let account_result = rt.block_on(Account::login_with_progress(
                        || Ok((email_clone.clone(), password.clone())),
                        |request: TwoFactorRequest| {
                            let phones = request
                                .trusted_phone_numbers
                                .iter()
                                .map(|p| {
                                    (
                                        p.id,
                                        p.number_with_dial_code.clone(),
                                        p.last_two_digits.clone(),
                                    )
                                })
                                .collect();
                            let _ = bridge_tx.send(Message::RequestTwoFactor {
                                method: request.method,
                                phones,
                                active_phone_id: request.active_phone_id,
                                code_rejected: request.previous_code_rejected,
                                status_message: request.status_message,
                                delivery_error: request.delivery_error,
                                cant_use_phone_url: request.cant_use_phone_url,
                            });

                            match two_factor_rx.recv() {
                                Ok(result) => result,
                                Err(_) => Err(t!("login_error_two_factor_cancelled").to_string()),
                            }
                        },
                        anisette_config,
                        move |stage| {
                            let _ = stage_tx.send(Message::StageUpdate(stage));
                        },
                    ));

                    let final_msg = match account_result {
                        Ok(account) => {
                            match rt.block_on(ktool_store::account_from_session(
                                email_clone.clone(),
                                account,
                            )) {
                                Ok(gsa) => Message::LoginSuccess(gsa),
                                Err(e) => {
                                    log::warn!(
                                        "Sign-in failed after Apple login (account setup): {e}"
                                    );
                                    Message::LoginFailed(e.to_string())
                                }
                            }
                        }
                        Err(e) => {
                            log::warn!("Sign-in failed during Apple login: {e}");
                            Message::LoginFailed(e.to_string())
                        }
                    };
                    let _ = bridge_tx.send(final_msg);
                });

                while let Some(msg) = bridge_rx.recv().await {
                    let _ = output.send(msg).await;
                }
            },
        )
    }
}

/// Renders a real-time vertical step timeline driven by live `LoginStage` events.
fn view_stage_timeline<'a>(
    stage: &LoginStage,
    started_at: Option<std::time::Instant>,
    pulse_tick: u64,
) -> Element<'a, Message> {
    let spin_angle = (pulse_tick as f32) * 0.65;
    let elapsed_label = started_at
        .map(|s| format!("{:.1}s", s.elapsed().as_secs_f32()))
        .unwrap_or_default();

    let active_idx = match stage {
        LoginStage::ConnectingAnisette(_) => 0,
        LoginStage::AuthenticatingGrandSlam | LoginStage::RetryingIdentity { .. } => 1,
        LoginStage::SendingTwoFactor(_) | LoginStage::WaitingForTwoFactor(_) => 2,
        LoginStage::VerifyingCode => 3,
        LoginStage::FinalizingSession => 4,
    };

    let detail = match stage {
        LoginStage::ConnectingAnisette(url) => format!("Connecting to {url}…"),
        LoginStage::AuthenticatingGrandSlam => "Authenticating with Apple GrandSlam…".to_string(),
        LoginStage::RetryingIdentity { attempt, max } => {
            format!("Rotating identity ({attempt}/{max})…")
        }
        LoginStage::SendingTwoFactor(TwoFactorMethod::Device) => {
            "Sending prompt to trusted devices…".to_string()
        }
        LoginStage::SendingTwoFactor(TwoFactorMethod::Sms) => "Requesting SMS code…".to_string(),
        LoginStage::SendingTwoFactor(TwoFactorMethod::Voice) => {
            "Requesting voice call…".to_string()
        }
        LoginStage::WaitingForTwoFactor(_) => "Waiting for verification code…".to_string(),
        LoginStage::VerifyingCode => "Verifying code…".to_string(),
        LoginStage::FinalizingSession => "Loading developer session…".to_string(),
    };

    let labels = [
        "Connect Anisette",
        "Authenticate with Apple",
        "Two-factor verification",
        "Verify security code",
        "Finalize session",
    ];

    let mut rows = column![].spacing(6);
    for (idx, label) in labels.iter().enumerate() {
        let marker: Element<'a, Message> = if idx < active_idx {
            appearance::svg_icon_themed(appearance::Icon::CheckCircle, 13.0, |t: &Theme| {
                t.palette().success
            })
            .into()
        } else if idx == active_idx {
            appearance::svg_icon_spin(
                appearance::Icon::Loader,
                13.0,
                spin_angle,
                appearance::primary_text,
            )
            .into()
        } else {
            container(
                container(text(""))
                    .width(5.0)
                    .height(5.0)
                    .style(|t: &Theme| container::Style {
                        background: Some(iced::Background::Color(
                            t.palette().text.scale_alpha(0.25),
                        )),
                        border: iced::Border {
                            radius: 999.0.into(),
                            ..Default::default()
                        },
                        ..Default::default()
                    }),
            )
            .width(13.0)
            .height(13.0)
            .center(13.0)
            .into()
        };

        let label_text = if idx == active_idx {
            text(detail.clone())
                .size(appearance::FONT_CAPTION)
                .font(appearance::bold_font())
                .width(Fill)
        } else if idx < active_idx {
            text((*label).to_string())
                .size(appearance::FONT_CAPTION)
                .width(Fill)
                .style(|t: &Theme| text::Style {
                    color: Some(appearance::muted_text(t)),
                })
        } else {
            text((*label).to_string())
                .size(appearance::FONT_CAPTION)
                .width(Fill)
                .style(|t: &Theme| text::Style {
                    color: Some(appearance::muted_text(t).scale_alpha(0.6)),
                })
        };

        let mut step_row = row![marker, label_text]
            .spacing(appearance::SPACE_S)
            .align_y(Alignment::Center);
        if idx == active_idx && !elapsed_label.is_empty() {
            step_row = step_row.push(
                text(elapsed_label.clone())
                    .size(11.0)
                    .font(appearance::mono_font())
                    .style(|t: &Theme| text::Style {
                        color: Some(appearance::muted_text(t)),
                    }),
            );
        }
        rows = rows.push(step_row);
    }

    let bar = iced::widget::progress_bar(0.0..=5.0, (active_idx + 1) as f32)
        .girth(4.0)
        .style(appearance::s_progress_bar);

    container(column![bar, rows].spacing(appearance::SPACE_S))
        .padding([appearance::SPACE_M, appearance::SPACE_M])
        .width(Fill)
        .style(|theme: &Theme| container::Style {
            background: Some(iced::Background::Color(
                theme.palette().primary.scale_alpha(0.08),
            )),
            border: iced::Border {
                width: 1.0,
                color: theme.palette().primary.scale_alpha(0.32),
                radius: appearance::RADIUS_L.into(),
            },
            ..Default::default()
        })
        .into()
}

/// Underlined-looking text link in the theme's primary color that opens `url` in the browser.
fn link_button<'a>(label: String, url: &'static str) -> Element<'a, Message> {
    button(text(format!("{label} \u{2197}")).size(appearance::FONT_CAPTION))
        .on_press(Message::OpenLink(url))
        .padding(0)
        .style(appearance::link_button)
        .into()
}
