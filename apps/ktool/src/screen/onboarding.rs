use iced::widget::{button, column, container, row, text};
use iced::{Alignment, Element, Fill, Task};
use ktool_utils::Device;
use rust_i18n::t;

use crate::appearance;
use crate::screen::components;
use crate::screen::login;
use crate::screen::settings;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Welcome,
    BrowserWait,
    SignIn,
    Team,
    Device,
}

#[derive(Debug, Clone)]
pub enum Message {
    GetStarted,
    /// Start the real-time loopback browser sign-in flow (Antigravity-style).
    StartBrowserAuth,
    BrowserEvent(crate::browser_auth::BrowserAuthEvent),
    ReopenBrowserAuth,
    CancelBrowserAuth,
    /// Open Settings directly on the Credentials section (.p12 / .p8) without forcing Apple ID login.
    SetupCredentials,
    /// Skip sign-in completely to use Ad-Hoc, Direct Install, or Export mode.
    SkipSignIn,
    /// Opens Apple's portal in the browser so users can sign in with iPhone (passkey) for .p8/.p12.
    OpenApplePortal,
    /// Handled by the root, which owns the reset confirmation dialog.
    ResetAnisette,
    Login(login::Message),
    SelectTeam(String),
    ContinueTeam(String),
    RetryTeams,
    TrustDevice,
    PairResult(Result<(), String>),
    TeamsLoaded(Result<Vec<settings::Team>, String>),
    AutoAdvance,
    Finish,
}

pub struct OnboardingScreen {
    step: Step,
    login_form: login::LoginForm,
    teams: Vec<settings::Team>,
    teams_loading: bool,
    teams_error: Option<String>,
    selected_team_id: Option<String>,
    pairing_in_progress: bool,
    pair_result: Option<Result<(), String>>,
    browser_url: Option<String>,
    browser_connected: bool,
    browser_status: Option<String>,
    browser_error: Option<String>,
    browser_stage: Option<(usize, usize)>,
    browser_started_at: Option<std::time::Instant>,
    pulse_tick: u64,
}

impl OnboardingScreen {
    pub fn new() -> Self {
        Self {
            step: Step::Welcome,
            login_form: login::LoginForm::new(),
            teams: Vec::new(),
            teams_loading: false,
            teams_error: None,
            selected_team_id: None,
            pairing_in_progress: false,
            pair_result: None,
            browser_url: None,
            browser_connected: false,
            browser_status: None,
            browser_error: None,
            browser_stage: None,
            browser_started_at: None,
            pulse_tick: 0,
        }
    }

    pub fn is_animating(&self) -> bool {
        matches!(self.step, Step::BrowserWait) || self.login_form.is_logging_in()
    }

    pub fn tick(&mut self) {
        self.pulse_tick = self.pulse_tick.wrapping_add(1);
        let _ = self.login_form.update(login::Message::Tick);
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::ResetAnisette => Task::none(),
            Message::SetupCredentials => Task::none(),
            Message::SkipSignIn => Task::none(),
            Message::StartBrowserAuth => {
                self.step = Step::BrowserWait;
                self.browser_url = None;
                self.browser_connected = false;
                self.browser_error = None;
                self.browser_stage = None;
                self.browser_started_at = Some(std::time::Instant::now());
                self.browser_status = Some("Starting local loopback callback server…".to_string());
                Task::none()
            }
            Message::ReopenBrowserAuth => {
                if let Some(url) = &self.browser_url {
                    let _ = open::that(url);
                }
                Task::none()
            }
            Message::CancelBrowserAuth => {
                self.step = Step::Welcome;
                self.browser_url = None;
                self.browser_connected = false;
                self.browser_status = None;
                self.browser_error = None;
                self.browser_stage = None;
                self.browser_started_at = None;
                Task::none()
            }
            Message::BrowserEvent(event) => {
                match event {
                    crate::browser_auth::BrowserAuthEvent::Listening { url } => {
                        self.browser_url = Some(url);
                        self.browser_status = Some(
                            "Opening your browser… waiting for live connection.".to_string(),
                        );
                    }
                    crate::browser_auth::BrowserAuthEvent::BrowserConnected => {
                        self.browser_connected = true;
                        self.browser_status = Some(
                            "Browser connected live. Sign in with Apple ID, .p8, or .p12 in your browser tab.".to_string(),
                        );
                    }
                    crate::browser_auth::BrowserAuthEvent::Stage { label, step, total } => {
                        self.browser_stage = Some((step, total));
                        self.browser_status = Some(label);
                        self.browser_error = None;
                    }
                    crate::browser_auth::BrowserAuthEvent::Validating { message } => {
                        self.browser_status = Some(message);
                        self.browser_error = None;
                    }
                    crate::browser_auth::BrowserAuthEvent::TwoFactorRequested(method) => {
                        self.browser_stage = Some((3, 5));
                        self.browser_status = Some(match method {
                            ktool_core::auth::TwoFactorMethod::Sms => {
                                "Enter the SMS verification code in your browser tab.".to_string()
                            }
                            ktool_core::auth::TwoFactorMethod::Voice => {
                                "Enter the phone-call verification code in your browser tab."
                                    .to_string()
                            }
                            ktool_core::auth::TwoFactorMethod::Device => {
                                "Enter the verification code from your trusted Apple device in your browser tab."
                                    .to_string()
                            }
                        });
                    }
                    crate::browser_auth::BrowserAuthEvent::Error(err)
                    | crate::browser_auth::BrowserAuthEvent::Failed(err) => {
                        self.browser_error = Some(err);
                    }
                    crate::browser_auth::BrowserAuthEvent::Completed(result) => match result {
                        crate::browser_auth::BrowserAuthResult::Cancelled => {
                            self.step = Step::Welcome;
                            self.browser_url = None;
                            self.browser_connected = false;
                            self.browser_status = None;
                            self.browser_stage = None;
                            self.browser_started_at = None;
                        }
                        crate::browser_auth::BrowserAuthResult::SignedInAccount(_) => {
                            self.step = Step::Team;
                            self.teams_loading = true;
                            self.teams_error = None;
                            self.browser_url = None;
                            self.browser_connected = false;
                            self.browser_stage = None;
                            self.browser_started_at = None;
                            self.browser_status = Some("Signed in!".to_string());
                        }
                        crate::browser_auth::BrowserAuthResult::AscKey(_)
                        | crate::browser_auth::BrowserAuthResult::Certificate(_) => {
                            self.step = Step::Device;
                            self.browser_url = None;
                            self.browser_connected = false;
                            self.browser_stage = None;
                            self.browser_started_at = None;
                            self.browser_status = Some("Connected!".to_string());
                        }
                    },
                }
                Task::none()
            }
            Message::OpenApplePortal => {
                let _ = open::that("https://appstoreconnect.apple.com/access/integrations/api");
                Task::none()
            }
            Message::GetStarted => {
                self.step = Step::SignIn;
                Task::none()
            }
            Message::Login(msg) => {
                if let login::Message::ResetAnisette = msg {
                    return Task::done(Message::ResetAnisette);
                }
                if let login::Message::OpenBrowserAuth = msg {
                    return Task::done(Message::StartBrowserAuth);
                }
                if let login::Message::LoginSuccess(_) = msg {
                    self.step = Step::Team;
                    self.teams_loading = true;
                    self.teams_error = None;
                    return Task::none();
                }
                if let login::Message::LoginCancel = msg {
                    self.step = Step::Welcome;
                }
                let task = self.login_form.update(msg);
                task.map(Message::Login)
            }
            Message::SelectTeam(team_id) => {
                self.selected_team_id = Some(team_id);
                Task::none()
            }
            Message::ContinueTeam(_) => {
                self.step = Step::Device;
                Task::none()
            }
            Message::RetryTeams => {
                self.teams_loading = true;
                self.teams_error = None;
                Task::none()
            }
            Message::TrustDevice => {
                self.pairing_in_progress = true;
                self.pair_result = None;
                Task::none()
            }
            Message::PairResult(result) => {
                self.pairing_in_progress = false;
                self.pair_result = Some(result);
                Task::none()
            }
            Message::TeamsLoaded(result) => {
                self.teams_loading = false;
                match result {
                    Ok(teams) => {
                        let first_team_id = teams.first().map(|t| t.id.clone());
                        self.teams = teams;
                        self.teams_error = None;
                        if self.teams.len() == 1
                            && let Some(id) = first_team_id {
                                self.selected_team_id = Some(id);
                            }
                    }
                    Err(e) => {
                        self.teams_error = Some(e);
                    }
                }
                Task::none()
            }
            Message::AutoAdvance => {
                self.step = Step::Device;
                Task::none()
            }
            Message::Finish => Task::done(Message::Finish),
        }
    }

    pub fn view(&self, device: Option<&Device>) -> Element<'_, Message> {
        let step_indicator = match self.step {
            Step::Welcome | Step::BrowserWait => None,
            Step::SignIn => Some(1),
            Step::Team => Some(2),
            Step::Device => Some(3),
        };

        let step_content = match self.step {
            Step::Welcome => self.view_welcome(),
            Step::BrowserWait => self.view_browser_wait(),
            Step::SignIn => self.view_signin(),
            Step::Team => self.view_team(),
            Step::Device => self.view_device(device),
        };

        let mut card_content = column![].spacing(appearance::SPACE_L);

        if let Some(n) = step_indicator {
            card_content = card_content.push(
                container(
                    text(t!("onboarding_step_indicator", current = n, total = 3))
                        .size(appearance::FONT_CAPTION)
                        .style(|theme: &iced::Theme| text::Style {
                            color: Some(appearance::muted_text(theme)),
                        }),
                )
                .width(Fill)
                .align_x(Alignment::Center),
            );
        }

        card_content = card_content.push(step_content);

        let card = components::card(card_content.into());

        // Center the card both horizontally and vertically in the full-window layout.
        // The max_width caps the card at ~440px for readability.
        container(container(card).max_width(440.0).width(Fill))
            .width(Fill)
            .height(Fill)
            .center(Fill)
            .into()
    }

    fn view_welcome(&self) -> Element<'_, Message> {
        let logo = container(appearance::app_logo_el(60.0))
            .width(Fill)
            .center_x(Fill);

        let heading = text("Welcome to kTool")
            .font(appearance::bold_font())
            .size(appearance::FONT_TITLE)
            .width(Fill)
            .align_x(iced::alignment::Horizontal::Center);

        let subtitle = text("Choose how you want to sign iOS apps. No Apple ID login is required.")
            .size(appearance::FONT_BODY)
            .width(Fill)
            .align_x(iced::alignment::Horizontal::Center)
            .style(|theme: &iced::Theme| text::Style {
                color: Some(appearance::muted_text(theme)),
            });

        let browser_btn = button(
            row![
                appearance::svg_icon_color(appearance::Icon::Globe, 18.0, iced::Color::WHITE),
                column![
                    text("Continue with Browser")
                        .font(appearance::bold_font())
                        .size(appearance::FONT_BODY),
                    text("Real-time loopback · supports Sign in with iPhone for .p8 / .p12")
                        .size(appearance::FONT_CAPTION),
                ]
                .spacing(2)
                .width(Fill),
            ]
            .spacing(appearance::SPACE_M)
            .align_y(iced::Alignment::Center),
        )
        .on_press(Message::StartBrowserAuth)
        .padding([appearance::SPACE_M, appearance::SPACE_L])
        .width(Fill)
        .style(appearance::p_button);

        let apple_id_btn = button(
            row![
                appearance::svg_icon_themed(
                    appearance::Icon::User,
                    18.0,
                    appearance::primary_text,
                ),
                column![
                    text("Sign in with Apple ID directly")
                        .font(appearance::bold_font())
                        .size(appearance::FONT_BODY),
                    text("Free (7-day) or Paid · live progress · SMS / Voice / Device 2FA")
                        .size(appearance::FONT_CAPTION)
                        .style(|theme: &iced::Theme| text::Style {
                            color: Some(appearance::muted_text(theme)),
                        }),
                ]
                .spacing(2)
                .width(Fill),
            ]
            .spacing(appearance::SPACE_M)
            .align_y(iced::Alignment::Center),
        )
        .on_press(Message::GetStarted)
        .padding([appearance::SPACE_M, appearance::SPACE_L])
        .width(Fill)
        .style(appearance::s_button);

        let cert_btn = button(
            row![
                appearance::svg_icon_themed(
                    appearance::Icon::ShieldCheck,
                    18.0,
                    appearance::primary_text,
                ),
                column![
                    text("Certificate (.p12) or ASC API (.p8)")
                        .font(appearance::bold_font())
                        .size(appearance::FONT_BODY),
                    text("No Apple ID password, no 2FA, no Anisette needed")
                        .size(appearance::FONT_CAPTION)
                        .style(|theme: &iced::Theme| text::Style {
                            color: Some(appearance::muted_text(theme)),
                        }),
                ]
                .spacing(2)
                .width(Fill),
            ]
            .spacing(appearance::SPACE_M)
            .align_y(iced::Alignment::Center),
        )
        .on_press(Message::SetupCredentials)
        .padding([appearance::SPACE_M, appearance::SPACE_L])
        .width(Fill)
        .style(appearance::s_button);

        let skip_btn = button(
            row![
                appearance::svg_icon_themed(
                    appearance::Icon::Package,
                    18.0,
                    appearance::muted_text,
                ),
                column![
                    text("Skip for now — Ad-Hoc / Direct Install")
                        .font(appearance::bold_font())
                        .size(appearance::FONT_BODY),
                    text("Sign ad-hoc, export IPAs, or install pre-signed apps")
                        .size(appearance::FONT_CAPTION)
                        .style(|theme: &iced::Theme| text::Style {
                            color: Some(appearance::muted_text(theme)),
                        }),
                ]
                .spacing(2)
                .width(Fill),
            ]
            .spacing(appearance::SPACE_M)
            .align_y(iced::Alignment::Center),
        )
        .on_press(Message::SkipSignIn)
        .padding([appearance::SPACE_M, appearance::SPACE_L])
        .width(Fill)
        .style(appearance::s_button);

        let portal_hint = button(
            row![
                text("Use Sign in with iPhone on Apple Developer Portal")
                    .size(appearance::FONT_CAPTION),
                appearance::svg_icon_themed(
                    appearance::Icon::ExternalLink,
                    12.0,
                    appearance::primary_text,
                ),
            ]
            .spacing(appearance::SPACE_XS)
            .align_y(iced::Alignment::Center),
        )
        .on_press(Message::OpenApplePortal)
        .padding(0)
        .style(appearance::link_button);

        column![
            logo,
            heading,
            subtitle,
            browser_btn,
            apple_id_btn,
            cert_btn,
            skip_btn,
            portal_hint
        ]
        .spacing(appearance::SPACE_M)
        .align_x(Alignment::Center)
        .into()
    }

    fn view_browser_wait(&self) -> Element<'_, Message> {
        let elapsed = self
            .browser_started_at
            .map(|s| format!("{:.1}s", s.elapsed().as_secs_f32()))
            .unwrap_or_default();
        components::browser_auth_card(
            self.browser_connected,
            self.browser_status
                .as_deref()
                .unwrap_or("Complete setup in your browser to continue."),
            self.browser_stage,
            self.browser_url.as_deref(),
            self.browser_error.as_deref(),
            elapsed,
            self.pulse_tick,
            Message::CancelBrowserAuth,
            Message::ReopenBrowserAuth,
        )
    }

    fn view_signin(&self) -> Element<'_, Message> {
        // Back lives in the form's button row so it lines up with Next.
        let back_label =
            (!self.login_form.is_logging_in()).then(|| t!("onboarding_back").to_string());
        self.login_form.view(back_label).map(Message::Login)
    }

    fn view_team(&self) -> Element<'_, Message> {
        if self.teams_loading {
            return container(text(t!("onboarding_loading_teams"))).into();
        }

        if let Some(ref error) = self.teams_error {
            let retry = button(text(t!("onboarding_retry")))
                .on_press(Message::RetryTeams)
                .style(appearance::s_button);
            return column![
                components::copyable_error(error.clone(), appearance::FONT_BODY,),
                retry,
            ]
            .spacing(appearance::SPACE_M)
            .into();
        }

        let mut team_buttons = column![].spacing(appearance::SPACE_S);
        for team in &self.teams {
            let is_selected = self.selected_team_id.as_ref() == Some(&team.id);
            let style = if is_selected {
                appearance::p_button
            } else {
                appearance::s_button
            };
            let label = format!("{} ({})", team.name, team.id);
            let team_button = button(text(label).align_x(Alignment::Start))
                .on_press(Message::SelectTeam(team.id.clone()))
                .style(style)
                .width(Fill);
            team_buttons = team_buttons.push(team_button);
        }

        let helper = text(t!("onboarding_team_helper"))
            .size(appearance::FONT_CAPTION)
            .style(|theme: &iced::Theme| text::Style {
                color: Some(appearance::muted_text(theme)),
            });

        let continue_button = button(text(t!("onboarding_continue")))
            .on_press_maybe(self.selected_team_id.clone().map(Message::ContinueTeam))
            .style(appearance::p_button);

        column![team_buttons, helper, continue_button,]
            .spacing(appearance::SPACE_M)
            .align_x(Alignment::Center)
            .into()
    }

    fn view_device(&self, device: Option<&Device>) -> Element<'_, Message> {
        let heading = text(t!("onboarding_connect_device_heading"))
            .font(appearance::bold_font())
            .size(appearance::FONT_SUBHEAD);

        let checklist = column![
            text(t!("onboarding_device_checklist_1")),
            text(t!("onboarding_device_checklist_2")),
            text(t!("onboarding_device_checklist_3")),
        ]
        .spacing(appearance::SPACE_S);

        let status_line = match device {
            None => {
                text(t!("onboarding_waiting_device")).style(|theme: &iced::Theme| text::Style {
                    color: Some(appearance::muted_text(theme)),
                })
            }
            Some(d) => text(t!("onboarding_found_device", name = d.name.clone())),
        };

        let mut trust_button = None;
        if device.is_some() {
            let label = if self.pairing_in_progress {
                t!("onboarding_pairing").to_string()
            } else {
                t!("onboarding_trust_computer").to_string()
            };
            trust_button = Some(
                button(text(label))
                    .on_press_maybe(if self.pairing_in_progress {
                        None
                    } else {
                        Some(Message::TrustDevice)
                    })
                    .style(appearance::s_button),
            );
        }

        let mut status_extra = column![].spacing(appearance::SPACE_S);
        if let Some(ref result) = self.pair_result {
            match result {
                Ok(()) => {
                    status_extra = status_extra.push(text(t!("onboarding_pair_success")).style(
                        |theme: &iced::Theme| text::Style {
                            color: Some(theme.palette().success),
                        },
                    ));
                }
                Err(e) => {
                    status_extra = status_extra.push(components::copyable_error(
                        t!("onboarding_pair_error", error = e.clone()).to_string(),
                        appearance::FONT_BODY,
                    ));
                }
            }
        }

        let buttons = row![
            button(text(t!("onboarding_skip_for_now")))
                .on_press(Message::Finish)
                .style(appearance::s_button),
            container(text("")).width(Fill),
            button(text(t!("onboarding_finish")))
                .on_press(Message::Finish)
                .style(appearance::p_button),
        ]
        .spacing(appearance::SPACE_S)
        .align_y(Alignment::Center);

        let mut content = column![heading, checklist, status_line].spacing(appearance::SPACE_M);

        if let Some(tb) = trust_button {
            content = content.push(tb);
        }
        content = content.push(status_extra);
        content = content.push(buttons);

        content.align_x(Alignment::Center).into()
    }
}
