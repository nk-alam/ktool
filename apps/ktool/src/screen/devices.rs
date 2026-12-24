use iced::widget::{button, column, container, row, text, text_input, toggler};
use iced::{Alignment, Element, Fill, Task};
use rust_i18n::t;

use crate::appearance;
use crate::defaults::get_data_path;
use crate::screen::components;
use crate::screen::device_tools::{self, DeveloperTools};
use crate::screen::sensitive_text::{Mask, sensitive_text};
use crate::subscriptions::run_in_background;
use ktool_utils::{Device, InstalledApp, SignerAppReal};
use std::collections::HashMap;

#[derive(Debug, Clone)]
struct StatusMessage {
    text: String,
    is_error: bool,
}

impl StatusMessage {
    fn success(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            is_error: false,
        }
    }

    fn error(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            is_error: true,
        }
    }
}

#[allow(unused)]
#[derive(Debug, Clone)]
pub enum Message {
    RefreshApps(bool),
    AppsLoaded(Result<Vec<SignerAppReal>, String>),
    InstallPairingFile(SignerAppReal),
    Trust,
    PairResult(Result<(), String>),
    InstallPairingResult(String, Result<(), String>),
    ToggleRPPairing(bool),
    CopyUdid(String),
    AppSearchChanged(String),
    /// The apps of the device with this UDID.
    AllAppsLoaded(String, Result<Vec<InstalledApp>, String>),
    /// The root asks for confirmation first.
    Uninstall(Device, InstalledApp),
    /// For the device with this UDID.
    Developer(String, device_tools::Message),
}

#[derive(Debug, Clone)]
pub struct UtilitiesScreen {
    device: Option<Device>,
    installed_apps: Vec<SignerAppReal>,
    /// `None` while loading.
    all_apps: Option<Result<Vec<InstalledApp>, String>>,
    app_search: String,
    status_message: Option<StatusMessage>,
    app_statuses: HashMap<String, StatusMessage>,
    developer: Option<DeveloperTools>,
    loading: bool,
    trust_loading: bool,
    pub rppairing_enabled: bool,
}

impl UtilitiesScreen {
    pub fn new(device: Option<Device>) -> Self {
        let mut screen = Self {
            developer: device
                .clone()
                .filter(|d| !d.is_mac)
                .map(DeveloperTools::new),
            device,
            installed_apps: Vec::new(),
            all_apps: None,
            app_search: String::new(),
            status_message: None,
            app_statuses: HashMap::new(),
            loading: false,
            trust_loading: false,
            rppairing_enabled: false,
        };

        if screen.device.as_ref().map(|d| d.is_mac).unwrap_or(false) {
            screen.status_message = Some(StatusMessage::error(t!(
                "utilities_mac_devices_not_supported"
            )));
        }

        screen
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::RefreshApps(_) => {
                if self.device.as_ref().is_some_and(|d| d.is_mac) {
                    return Task::none();
                }
                self.loading = true;
                // Pairing triggers a reload; its success message must survive it.
                self.status_message.take_if(|status| status.is_error);
                self.app_statuses.clear();
                if let Some(device) = self.device.clone() {
                    let supported = run_in_background(
                        move || async move {
                            device.installed_apps().await.map_err(|e| {
                                t!("utilities_error_load_apps", error = e.to_string()).to_string()
                            })
                        },
                        Message::AppsLoaded,
                    );
                    Task::batch([
                        supported,
                        self.load_all_apps(),
                        self.load_developer_status(),
                    ])
                } else {
                    self.loading = false;
                    self.installed_apps.clear();
                    Task::none()
                }
            }
            Message::AppsLoaded(result) => {
                self.loading = false;
                match result {
                    Ok(apps) => {
                        self.installed_apps = apps;
                        self.status_message.take_if(|status| status.is_error);
                    }
                    Err(e) => {
                        self.status_message = Some(StatusMessage::error(e));
                        self.installed_apps.clear();
                    }
                }
                Task::none()
            }
            Message::InstallPairingFile(app) => {
                if let Some(device) = self.device.clone() {
                    let bundle_id = app.bundle_id.clone().unwrap_or_default();
                    let pairing_path = app.app.pairing_file_path().unwrap_or_default();
                    let app_key = Self::app_key(&app);
                    let rppairing_enabled = self.rppairing_enabled;

                    run_in_background(
                        move || async move {
                            if rppairing_enabled {
                                device
                                    .install_remote_pairing_record(
                                        &bundle_id,
                                        pairing_path,
                                        get_data_path(),
                                    )
                                    .await
                                    .map_err(|e| {
                                        t!(
                                            "utilities_error_install_remote_pairing",
                                            error = e.to_string()
                                        )
                                        .to_string()
                                    })
                            } else {
                                device
                                    .install_pairing_record(&bundle_id, pairing_path)
                                    .await
                                    .map_err(|e| {
                                        t!("utilities_error_install_pairing", error = e.to_string())
                                            .to_string()
                                    })
                            }
                        },
                        move |result| Message::InstallPairingResult(app_key, result),
                    )
                } else {
                    Task::none()
                }
            }
            Message::Trust => {
                self.trust_loading = self.device.is_some();
                self.status_message = None;
                if let Some(device) = self.device.clone() {
                    run_in_background(
                        move || async move {
                            device.pair().await.map_err(|e| {
                                t!("utilities_error_pair", error = e.to_string()).to_string()
                            })
                        },
                        Message::PairResult,
                    )
                } else {
                    Task::none()
                }
            }
            Message::PairResult(result) => {
                self.trust_loading = false;
                match result {
                    Ok(_) => {
                        self.status_message =
                            Some(StatusMessage::success(t!("utilities_paired_success")));
                        // Listing apps fails on an untrusted device, so try again now.
                        return Task::done(Message::RefreshApps(self.rppairing_enabled));
                    }
                    Err(e) => {
                        self.status_message = Some(StatusMessage::error(e));
                    }
                }
                Task::none()
            }
            Message::InstallPairingResult(app_key, result) => {
                let status = match result {
                    Ok(_) => StatusMessage::success(t!("utilities_device_paired_success")),
                    Err(e) => StatusMessage::error(e),
                };
                self.app_statuses.insert(app_key, status);
                Task::none()
            }
            Message::ToggleRPPairing(enabled) => {
                self.rppairing_enabled = enabled;
                Task::perform(async move { Message::RefreshApps(enabled) }, |msg| msg)
            }
            Message::CopyUdid(udid) => iced::clipboard::write(udid),
            Message::AppSearchChanged(query) => {
                self.app_search = query;
                Task::none()
            }
            Message::AllAppsLoaded(udid, result) => {
                // The user may have picked another device in the meantime.
                if self.device.as_ref().is_some_and(|d| d.udid == udid) {
                    self.all_apps = Some(result);
                }
                Task::none()
            }
            Message::Developer(udid, message) => match &mut self.developer {
                Some(tools) if self.device.as_ref().is_some_and(|d| d.udid == udid) => tools
                    .update(message)
                    .map(move |m| Message::Developer(udid.clone(), m)),
                _ => Task::none(),
            },
            // Handled by the root.
            Message::Uninstall(..) => Task::none(),
        }
    }

    fn load_developer_status(&mut self) -> Task<Message> {
        let (Some(device), Some(tools)) = (&self.device, &mut self.developer) else {
            return Task::none();
        };
        let udid = device.udid.clone();
        tools
            .load_status()
            .map(move |m| Message::Developer(udid.clone(), m))
    }

    pub fn load_all_apps(&mut self) -> Task<Message> {
        let Some(device) = self.device.clone().filter(|d| !d.is_mac) else {
            return Task::none();
        };
        self.all_apps = None;
        let udid = device.udid.clone();
        run_in_background(
            move || async move { device.list_apps().await.map_err(|e| e.to_string()) },
            move |result| Message::AllAppsLoaded(udid, result),
        )
    }

    pub fn view(
        &self,
        layout: appearance::LayoutMode,
        spin_angle: f32,
    ) -> Element<'_, Message> {
        // Every tool below needs a device, so show only the centered empty state.
        if self.device.is_none() {
            return components::page_empty(
                "Device Tools".to_string(),
                None,
                self.view_device_card(),
            );
        }

        let mut body = column![].spacing(appearance::SPACE_L);

        // Device card + Trust/Remote Pairing sit cleanly in 2 columns on Regular/Wide.
        if let Some(ref device) = self.device
            && !device.is_mac
        {
            if matches!(layout, appearance::LayoutMode::Compact) {
                body = body
                    .push(self.view_device_card())
                    .push(self.view_trust_and_remote_card());
            } else {
                body = body.push(
                    row![
                        container(self.view_device_card()).width(Fill),
                        container(self.view_trust_and_remote_card()).width(Fill),
                    ]
                    .spacing(appearance::SPACE_L),
                );
            }
        } else {
            body = body.push(self.view_device_card());
        }

        body = body.push(self.view_pairing_files_section());

        if let Some(device) = self.device.as_ref().filter(|d| !d.is_mac) {
            if let Some(tools) = &self.developer {
                let udid = &device.udid;
                body = body.push(
                    tools
                        .view(spin_angle)
                        .map(move |m| Message::Developer(udid.clone(), m)),
                );
            }
            body = body.push(self.view_all_apps_section(device));
        }

        if let Some(ref status) = self.status_message {
            let msg: Element<'_, Message> = if status.is_error {
                components::copyable_error(status.text.clone(), appearance::FONT_BODY)
            } else {
                text(&status.text)
                    .size(appearance::FONT_BODY)
                    .style(|theme: &iced::Theme| text::Style {
                        color: Some(theme.palette().success),
                    })
                    .into()
            };
            body = body.push(msg);
        }

        components::page_with_max(
            "Device Tools".to_string(),
            None,
            Vec::new(),
            body.into(),
            layout.content_max_width(),
        )
    }

    fn view_trust_and_remote_card(&self) -> Element<'_, Message> {
        let trust_btn = button(text(if self.trust_loading {
            "Pairing…"
        } else {
            "Trust"
        }))
        .on_press_maybe((!self.trust_loading).then_some(Message::Trust))
        .style(appearance::s_button);

        let trust_row = components::list_row(
            None,
            "Trust Computer".to_string(),
            Some("Accept prompt on device.".to_string()),
            Some(trust_btn.into()),
        );

        let toggle = toggler(self.rppairing_enabled)
            .on_toggle(Message::ToggleRPPairing)
            .size(19.0)
            .style(appearance::s_toggler);

        let rp_row = components::list_row(
            None,
            "Remote Pairing (17.4+)".to_string(),
            Some("For Wi-Fi pairing files.".to_string()),
            Some(toggle.into()),
        );

        components::card(components::list(vec![trust_row, rp_row]))
    }

    fn view_device_card(&self) -> Element<'_, Message> {
        match &self.device {
            Some(device) => {
                let name = text(&device.name)
                    .font(appearance::bold_font())
                    .size(appearance::FONT_SUBHEAD);

                // Connection type from the usbmuxd device.
                let conn_label = match &device.usbmuxd_device {
                    Some(d) => match &d.connection_type {
                        idevice::usbmuxd::Connection::Usb => {
                            t!("devices_connection_usb").to_string()
                        }
                        idevice::usbmuxd::Connection::Network(_) => {
                            t!("devices_connection_wifi").to_string()
                        }
                        idevice::usbmuxd::Connection::Unknown(_) => {
                            t!("devices_connection_unknown").to_string()
                        }
                    },
                    None => t!("devices_connection_local").to_string(),
                };

                let status_pill = components::status_pill(
                    components::StatusKind::Ok,
                    t!("devices_status_connected").to_string(),
                );

                let copy_btn = button(text(t!("utilities_copy")))
                    .on_press(Message::CopyUdid(device.udid.clone()))
                    .style(appearance::s_button);

                // Hidden until clicked; the Copy button still copies the real UDID.
                let udid_text = sensitive_text(device.udid.clone(), Mask::Full)
                    .font(appearance::mono_font())
                    .size(appearance::FONT_CAPTION);

                let header = row![name, container(text("")).width(Fill), status_pill,]
                    .spacing(appearance::SPACE_S)
                    .align_y(Alignment::Center);

                let conn_row = components::list_row(
                    None,
                    t!("devices_connection").to_string(),
                    Some(conn_label),
                    None,
                );

                let udid_row = row![
                    text(t!("devices_udid")).size(appearance::FONT_BODY),
                    container(text("")).width(Fill),
                    udid_text,
                    copy_btn,
                ]
                .spacing(appearance::SPACE_S)
                .align_y(Alignment::Center);

                let content = column![
                    header,
                    iced::widget::rule::horizontal(1).style(|theme: &iced::Theme| {
                        iced::widget::rule::Style {
                            color: appearance::border_color(theme),
                            radius: 0.0.into(),
                            fill_mode: iced::widget::rule::FillMode::Full,
                            snap: true,
                        }
                    }),
                    conn_row,
                    udid_row,
                ]
                .spacing(appearance::SPACE_M);

                components::card(content.into())
            }
            None => components::empty_state(
                appearance::Icon::Smartphone,
                "No device connected".to_string(),
                "Connect an iPhone or iPad via USB.".to_string(),
                None,
            ),
        }
    }

    fn view_pairing_files_section(&self) -> Element<'_, Message> {
        let refresh_button_text = if self.loading {
            "Scanning…"
        } else {
            "Rescan"
        };

        let can_refresh =
            self.device.is_some() && !self.device.as_ref().unwrap().is_mac && !self.loading;

        let refresh_btn = button(appearance::icon_label(
            appearance::Icon::Refresh,
            refresh_button_text,
            13.0,
        ))
        .on_press_maybe(if can_refresh {
            Some(Message::RefreshApps(self.rppairing_enabled))
        } else {
            None
        })
        .style(appearance::s_button);

        let refresh_row = components::list_row(
            None,
            "Pairing Files".to_string(),
            Some("SideStore, StikDebug & compatible apps".to_string()),
            Some(refresh_btn.into()),
        );

        let mut rows: Vec<Element<'_, Message>> = vec![refresh_row];

        if let Some(ref device) = self.device
            && !device.is_mac && !self.loading && self.installed_apps.is_empty()
        {
            rows.push(
                text("No compatible apps found on this device.")
                    .size(appearance::FONT_CAPTION)
                    .style(|theme: &iced::Theme| text::Style {
                        color: Some(appearance::muted_text(theme)),
                    })
                    .into(),
            );
        }

        if !self.installed_apps.is_empty() {
            for app in &self.installed_apps {
                let app_key = Self::app_key(app);
                let bundle_id = app.bundle_id.clone().unwrap_or_else(|| "—".to_string());

                let install_btn = button(text("Install"))
                    .on_press(Message::InstallPairingFile(app.clone()))
                    .style(appearance::s_button);

                let mut subtitle = bundle_id;
                if let Some(status) = self.app_statuses.get(&app_key) {
                    subtitle = format!("{subtitle} · {}", status.text);
                }

                rows.push(components::list_row(
                    None,
                    app.app.to_string(),
                    Some(subtitle),
                    Some(install_btn.into()),
                ));
            }
        }

        components::section(
            "Pairing Files".to_string(),
            components::card(components::list(rows)),
        )
    }

    fn view_all_apps_section<'a>(&'a self, device: &'a Device) -> Element<'a, Message> {
        let note = |content| {
            text(content)
                .size(appearance::FONT_CAPTION)
                .style(|theme: &iced::Theme| text::Style {
                    color: Some(appearance::muted_text(theme)),
                })
        };
        let (title, content): (String, Element<'a, Message>) = match &self.all_apps {
            None => (
                "Installed Apps".to_string(),
                note("Loading apps…").into(),
            ),
            Some(Err(e)) => (
                "Installed Apps".to_string(),
                components::copyable_error(e.clone(), appearance::FONT_CAPTION),
            ),
            Some(Ok(apps)) if apps.is_empty() => (
                "Installed Apps (0)".to_string(),
                note("No apps installed.").into(),
            ),
            Some(Ok(apps)) => {
                let q = self.app_search.trim().to_lowercase();
                let filtered: Vec<&InstalledApp> = apps
                    .iter()
                    .filter(|a| {
                        q.is_empty()
                            || a.name.to_lowercase().contains(&q)
                            || a.bundle_id.to_lowercase().contains(&q)
                    })
                    .collect();
                let can_enable_jit = self.developer.as_ref().is_some_and(|d| d.is_ready());
                let search = text_input("Filter by name or bundle ID…", &self.app_search)
                    .on_input(Message::AppSearchChanged)
                    .style(appearance::s_text_input)
                    .padding(appearance::SPACE_S)
                    .width(Fill);
                let rows: Vec<Element<'a, Message>> = filtered
                    .into_iter()
                    .map(|app| {
                        let details: Vec<String> = [
                            app.size.map(super::package::format_size),
                            app.version.clone(),
                            Some(app.bundle_id.clone()),
                        ]
                        .into_iter()
                        .flatten()
                        .collect();
                        let mut trailing = row![].spacing(appearance::SPACE_S);
                        if app.debuggable {
                            let enable = Message::Developer(
                                device.udid.clone(),
                                device_tools::Message::EnableJit(app.clone()),
                            );
                            trailing = trailing.push(
                                button(text("JIT"))
                                    .on_press_maybe(can_enable_jit.then_some(enable))
                                    .style(appearance::s_button),
                            );
                        }
                        trailing = trailing.push(
                            button(text("Uninstall"))
                                .on_press(Message::Uninstall(device.clone(), app.clone()))
                                .style(appearance::ghost_button),
                        );
                        components::list_row(
                            None,
                            app.name.clone(),
                            Some(details.join(" · ")),
                            Some(trailing.into()),
                        )
                    })
                    .collect();
                let body = if rows.is_empty() {
                    column![search, note("No matching apps.")].spacing(appearance::SPACE_S)
                } else {
                    column![search, components::list(rows)].spacing(appearance::SPACE_S)
                };
                (format!("Installed Apps ({})", apps.len()), body.into())
            }
        };
        components::section(title, components::card(content))
    }

    fn app_key(app: &SignerAppReal) -> String {
        app.bundle_id.clone().unwrap_or_else(|| app.app.to_string())
    }
}
