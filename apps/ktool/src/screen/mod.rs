pub(crate) mod apps;
pub(crate) mod components;
mod device_tools;
pub(crate) mod install;
pub(crate) mod install_error;
pub(crate) mod login;
pub(crate) mod login_error;
pub(crate) mod onboarding;
mod package;
mod progress;
mod queue;
mod selectable_text;
mod sensitive_text;
pub(crate) mod settings;
mod signing_assets;
mod app_store;
mod devices;

use std::collections::VecDeque;

use iced::Length::Fill;
use iced::event::{self, Event, Status};
use iced::keyboard::{self, Key, key};
use iced::widget::operation::{focus_next, focus_previous};
use iced::widget::{column, container, pick_list, row, stack, text};
use iced::window;
use iced::{Element, Subscription, Task, Theme};

use ktool_store::AccountStore;
use ktool_utils::{Device, PlistInfoTrait, SignerOptions};
use rust_i18n::t;

use self::settings::UpdateStatus;
use crate::subscriptions;
use crate::tray::ImpactorTray;
use crate::{appearance, defaults};

// On macOS the titlebar is transparent and the traffic lights float over the
// top-left corner, so the sidebar starts below them. Onboarding keeps its own
// spacer instead (see view_top_bar's replacement in `view`).
#[cfg(target_os = "macos")]
const SIDEBAR_TOP_INSET: f32 = 28.0;
#[cfg(not(target_os = "macos"))]
const SIDEBAR_TOP_INSET: f32 = appearance::SPACE_L;

// Onboarding keeps the old full-window layout; on macOS its content still
// starts below the traffic lights.
#[cfg(target_os = "macos")]
const WINDOW_TOP_PADDING: f32 = 2.0;
#[cfg(not(target_os = "macos"))]
const WINDOW_TOP_PADDING: f32 = appearance::THEME_PADDING;

static REFRESH_DAEMON_DEVICES: std::sync::OnceLock<crate::refresh::ConnectedDevices> =
    std::sync::OnceLock::new();

pub fn set_refresh_daemon_devices(devices: crate::refresh::ConnectedDevices) {
    let _ = REFRESH_DAEMON_DEVICES.set(devices);
}

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub enum Message {
    // Navigation
    NavigateToScreen(ImpactorScreenType),
    NavigateToSettingsTab(settings::SettingsTab),
    NextScreen,
    PreviousScreen,
    TabPressed {
        shift: bool,
    },

    // Device management
    ComboBoxSelected(String),
    DeviceConnected(Device),
    DeviceDisconnected(u32),

    // Tray
    TrayMenuClicked(tray_icon::menu::MenuId),
    TrayIconClicked,
    #[cfg(target_os = "linux")]
    GtkTick,
    #[cfg(target_os = "macos")]
    MacOsActivationTick,

    // Refresh operations
    RefreshAppNow {
        udid: String,
        app_path: String,
    },
    ForgetApp {
        udid: String,
        app_path: String,
    },
    /// Install a newer package over an app: pick the file, load it, then show its options.
    UpdateApp {
        udid: String,
        app_path: String,
    },
    UpdateFilePicked {
        udid: String,
        app_path: String,
        file: Option<std::path::PathBuf>,
    },
    UpdatePackageLoaded {
        udid: String,
        app_path: String,
        package: Result<ktool_utils::Package, String>,
    },
    RefreshAllNow,
    RefreshFinished {
        total: usize,
        failed: usize,
    },
    UpdateTrayMenu,

    // Window management
    /// Another launch of the app, with the files it was asked to open.
    RelaunchRequested(Vec<std::path::PathBuf>),
    ShowWindow,
    HideWindow,
    Quit,

    SystemThemeChanged(iced::theme::Mode),
    UpdateChecked {
        /// The user asked for the check, so they want to hear about failures too.
        is_manual: bool,
        result: Result<Option<crate::updates::Release>, String>,
    },
    DownloadUpdate {
        release: crate::updates::Release,
        is_manual: bool,
    },
    UpdateDownloaded {
        release: crate::updates::Release,
        is_manual: bool,
        result: Result<(), String>,
    },
    InstallUpdate,
    UpdateInstalled(Result<crate::self_update::Installation, String>),

    // Login sheet
    Login(login::Message),

    // Real-time browser auth modal (reachable from Settings, Login sheet, Sidebar, Onboarding)
    StartBrowserAuth,
    BrowserAuthEvent(crate::browser_auth::BrowserAuthEvent),
    ReopenBrowserAuth,
    CancelBrowserAuth,
    AuthPulse,
    AnimFrame(std::time::Instant),
    WindowResized(f32, f32),

    // Onboarding
    OnboardingScreen(onboarding::Message),

    // Banner
    ShowBanner(components::Banner),
    DismissBanner,
    AutoDismissBanner(u64),

    // Pending confirmations
    ConfirmPending,
    CancelPending,

    // Export P12
    ExportP12Finished(Result<Option<std::path::PathBuf>, String>),

    // Keyboard
    EscapePressed,
    /// Cmd/Ctrl+O: open an IPA through the main screen's file dialog flow.
    OpenFileShortcut,
    /// Cmd/Ctrl+R: refresh the active screen (Apps Store, Device Tools, My Apps).
    RefreshShortcut,
    OpenFiles(Vec<std::path::PathBuf>),
    /// Double-click on the macOS title strip, like a native titlebar.
    ToggleMaximize(window::Id),

    // Screen-specific messages
    MainScreen(install::Message),
    AppsScreen(apps::Message),
    SourcesScreen(app_store::Message),
    QueueScreen(queue::Message),
    UtilitiesScreen(devices::Message),
    /// The app's name, and whether it was removed.
    AppUninstalled(String, Result<(), String>),
    SettingsScreen(settings::Message),
    InstallerScreen(package::Message),
    ProgressScreen(progress::Message),
    CertificateResetRequested(crate::certificate_reset::ConfirmationRequest),
    ConfirmCertificateReset,
    CancelCertificateReset,

    // Installation
    StartInstallation,
}

#[derive(Debug, Clone)]
pub enum PendingConfirm {
    RemoveAccount(String), // email
    ResetAnisette,
    ForgetApp { udid: String, app_path: String },
    UninstallApp {
        device: Device,
        app: ktool_utils::InstalledApp,
    },
    RemoveAsset {
        email: String,
        team_id: String,
        removal: crate::signing_assets::Removal,
    },
    RemoveSource {
        id: String,
        name: String,
    },
}

#[derive(Debug, Clone)]
struct BrowserAuthOverlay {
    url: Option<String>,
    connected: bool,
    status: String,
    error: Option<String>,
    stage: Option<(usize, usize)>,
    started_at: std::time::Instant,
    pulse_tick: u64,
}

impl BrowserAuthOverlay {
    fn new() -> Self {
        Self {
            url: None,
            connected: false,
            status: "Starting local loopback callback server…".to_string(),
            error: None,
            stage: None,
            started_at: std::time::Instant::now(),
            pulse_tick: 0,
        }
    }
}

pub struct Impactor {
    current_screen: ImpactorScreen,
    installer_screen: Option<package::PackageScreen>,
    /// The progress screen of an install that keeps running while another screen is shown.
    background_install: Option<progress::ProgressScreen>,
    queue: Option<queue::QueueScreen>,
    devices: Vec<Device>,
    selected_device: Option<Device>,
    tray: Option<ImpactorTray>,
    main_window: Option<window::Id>,
    account_store: Option<AccountStore>,
    login_sheet: Option<login::LoginForm>,
    banner: Option<components::Banner>,
    banner_generation: u64,
    pending_installation: bool,
    certificate_reset_queue: VecDeque<crate::certificate_reset::ConfirmationRequest>,
    selected_locale: Option<String>,
    pending_confirm: Option<PendingConfirm>,
    exporting_p12: bool,
    theme_pref: appearance::ThemePreference,
    system_theme_mode: iced::theme::Mode,
    theme: appearance::AppTheme,
    window_width: f32,
    window_height: f32,
    now: std::time::Instant,
    anim_start: std::time::Instant,
    transition_anim: iced::Animation<bool>,
    cached_store: Option<app_store::AppStoreScreen>,
    cached_store_sources: Vec<(String, String)>,
    updates: UpdateStatus,
    last_update_check: std::time::Instant,
    browser_auth_control: Option<crate::browser_auth::BrowserAuthControl>,
    browser_auth_overlay: Option<BrowserAuthOverlay>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ImpactorScreenType {
    Main,
    Sources,
    Apps,
    Utilities,
    Settings,
    Installer,
    Progress,
}

enum ImpactorScreen {
    Main(install::GeneralScreen),
    Apps(apps::AppsScreen),
    Sources(app_store::AppStoreScreen),
    /// Shows `Impactor::queue`, which outlives the screen while it installs.
    Queue,
    Utilities(devices::UtilitiesScreen),
    Settings(settings::SettingsScreen),
    Installer(package::PackageScreen),
    Progress(progress::ProgressScreen),
    Onboarding(onboarding::OnboardingScreen),
}

impl Impactor {
    pub fn new() -> (Self, Task<Message>) {
        let mut tray = ImpactorTray::new();
        let mut store = Self::init_account_store_sync();
        if let Err(e) = store.ensure_default_sources_sync(crate::sources::DEFAULT_SOURCES) {
            log::warn!("Failed to seed default Apps Store sources: {e}");
        }
        tray.update_refresh_apps(&store);
        let theme_pref = match store.theme_preference() {
            Some("dark") => appearance::ThemePreference::Dark,
            Some("light") => appearance::ThemePreference::Light,
            _ => appearance::ThemePreference::System,
        };
        let system_theme_mode = iced::theme::Mode::Dark;
        let theme = appearance::AppTheme::resolve(theme_pref, system_theme_mode);
        let selected_locale = store.locale().map(str::to_string);
        if let Some(code) = &selected_locale {
            rust_i18n::set_locale(code);
        }
        let start_in_tray = crate::startup::start_in_tray_from_args();
        let needs_onboarding = !store.onboarding_completed();
        let (main_window, open_task) = if start_in_tray && !needs_onboarding {
            (None, Task::none())
        } else {
            let (id, open_task) = window::open(defaults::default_window_settings());
            (Some(id), open_task.discard())
        };
        crate::macos_app::set_main_window_visible(true);
        crate::macos_app::reset_activation_state();

        let current_screen = if needs_onboarding {
            ImpactorScreen::Onboarding(onboarding::OnboardingScreen::new())
        } else {
            ImpactorScreen::Main(install::GeneralScreen::new())
        };

        (
            Self {
                current_screen,
                installer_screen: None,
                background_install: None,
                queue: None,
                devices: Vec::new(),
                selected_device: None,
                tray: Some(tray),
                main_window,
                account_store: Some(store),
                login_sheet: None,
                banner: None,
                banner_generation: 0,
                pending_installation: false,
                certificate_reset_queue: VecDeque::new(),
                selected_locale,
                pending_confirm: None,
                exporting_p12: false,
                theme_pref,
                system_theme_mode,
                theme,
                window_width: 1120.0,
                window_height: 780.0,
                now: std::time::Instant::now(),
                anim_start: std::time::Instant::now(),
                transition_anim: iced::Animation::new(true)
                    .duration(std::time::Duration::from_millis(240))
                    .easing(iced::animation::Easing::EaseOutCubic),
                cached_store: None,
                cached_store_sources: Vec::new(),
                updates: UpdateStatus::default(),
                last_update_check: std::time::Instant::now(),
                browser_auth_control: None,
                browser_auth_overlay: None,
            },
            Task::batch([
                open_task,
                iced::system::theme().map(Message::SystemThemeChanged),
                Self::check_for_updates(false),
                Task::done(Message::OpenFiles(crate::startup::files_from_args())),
            ]),
        )
    }

    fn init_account_store_sync() -> AccountStore {
        let path = defaults::get_data_path().join("accounts.json");
        AccountStore::load_or_recover_sync(&path).unwrap_or_else(|e| {
            log::error!("Failed to load the account store: {e}");
            AccountStore::default()
        })
    }

    /// The devices of the picker, with a unique label for each.
    fn labeled_devices(&self) -> Vec<(String, &Device)> {
        let devices: Vec<&Device> = self.devices.iter().filter(|d| !d.is_mac).collect();
        ktool_utils::device_labels(&devices)
            .into_iter()
            .zip(devices)
            .collect()
    }

    /// A device can be connected over USB and Wi-Fi at the same time. USB is preferred.
    fn best_connection(&self, udid: &str) -> Option<&Device> {
        self.devices
            .iter()
            .filter(|d| d.udid == udid)
            .min_by_key(|d| {
                !d.usbmuxd_device.as_ref().is_some_and(|u| {
                    matches!(u.connection_type, idevice::usbmuxd::Connection::Usb)
                })
            })
    }

    /// Tells the refresh daemon how to reach a device.
    fn sync_daemon_device(&self, udid: &str) {
        let Some(mut daemon_devices) = REFRESH_DAEMON_DEVICES.get().and_then(|d| d.lock().ok())
        else {
            return;
        };
        match self.best_connection(udid) {
            Some(device) => daemon_devices.insert(udid.to_string(), device.clone()),
            None => daemon_devices.remove(udid),
        };
    }

    fn refresh_targets(targets: Vec<crate::refresh::RefreshTarget>) -> Task<Message> {
        let Some(devices) = REFRESH_DAEMON_DEVICES.get().cloned() else {
            return Task::none();
        };
        let total = targets.len();
        subscriptions::run_in_background(
            move || async move { Ok(crate::refresh::refresh_now(devices, targets).await) },
            move |result| Message::RefreshFinished {
                total,
                failed: result.unwrap_or(total),
            },
        )
    }

    fn needs_onboarding(&self) -> bool {
        match &self.account_store {
            None => true,
            Some(store) => store.accounts().is_empty(),
        }
    }

    fn ensure_selected_account(&mut self) {
        self.account_store = Some(Self::init_account_store_sync());
        if let Some(store) = &mut self.account_store
            && !store.accounts().is_empty() && store.selected_account().is_none() {
                let mut emails: Vec<_> = store.accounts().keys().cloned().collect();
                emails.sort();
                if let Some(email) = emails.first() {
                    let _ = store.account_select_sync(email);
                }
            }
    }

    fn save_signed_in_account(&mut self, account: ktool_store::GsaAccount) -> String {
        let email = account.email().clone();
        // Always change a freshly loaded store: the refresh daemon and running installs write
        // it too, and saving an older in-memory copy would discard their updates.
        let mut store = Self::init_account_store_sync();
        if let Err(e) = store.accounts_add_sync(account) {
            log::error!("Failed to save account: {:?}", e);
        }
        self.account_store = Some(store);
        email
    }

    async fn fetch_teams_for_account(
        account: ktool_store::GsaAccount,
    ) -> Result<Vec<settings::Team>, String> {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let rt = tokio::runtime::Runtime::new().unwrap();
            let result = rt.block_on(crate::subscriptions::fetch_teams(&account));
            let _ = tx.send(result);
        });
        rx.recv()
            .unwrap_or_else(|_| Err("Failed to receive teams result".to_string()))
    }

    fn forward_to_onboarding(&mut self, msg: onboarding::Message) -> Task<Message> {
        match &mut self.current_screen {
            ImpactorScreen::Onboarding(screen) => screen.update(msg).map(Message::OnboardingScreen),
            _ => Task::none(),
        }
    }

    fn start_teams_fetch(account_store: &Option<AccountStore>, email: String) -> Task<Message> {
        if let Some(store) = account_store
            && let Some(account) = store.accounts().get(&email) {
                let account_clone = account.clone();
                return Task::perform(Self::fetch_teams_for_account(account_clone), |result| {
                    Message::OnboardingScreen(onboarding::Message::TeamsLoaded(result))
                });
            }
        Task::none()
    }

    fn start_teams_fetch_for_settings(
        account_store: &Option<AccountStore>,
        email: String,
    ) -> Task<Message> {
        if let Some(store) = account_store
            && let Some(account) = store.accounts().get(&email) {
                let account_clone = account.clone();
                let email_clone = email.clone();
                return Task::perform(
                    Self::fetch_teams_for_account(account_clone),
                    move |result| {
                        Message::SettingsScreen(settings::Message::TeamsLoaded(email_clone, result))
                    },
                );
            }
        Task::none()
    }

    fn respond_to_next_certificate_reset(&mut self, accepted: bool) {
        if let Some(request) = self.certificate_reset_queue.pop_front() {
            request.respond(accepted);
        }
    }

    fn cancel_pending_certificate_resets(&mut self) {
        while let Some(request) = self.certificate_reset_queue.pop_front() {
            request.respond(false);
        }
    }

    fn check_for_updates(is_manual: bool) -> Task<Message> {
        subscriptions::run_in_background(crate::updates::check, move |result| {
            Message::UpdateChecked { is_manual, result }
        })
    }

    /// Also offers a downloaded update in the tray menu, which works without a window.
    fn set_update_status(&mut self, status: UpdateStatus) -> Task<Message> {
        self.updates = status;
        let version = match &self.updates {
            UpdateStatus::Ready(release) => Some(release.version.clone()),
            _ => None,
        };
        if let Some(tray) = &mut self.tray {
            tray.set_ready_update(version);
        }
        Task::done(Message::UpdateTrayMenu)
    }

    pub fn theme(&self) -> Theme {
        self.theme.to_iced_theme()
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::SystemThemeChanged(mode) => {
                self.system_theme_mode = mode;
                self.theme = appearance::AppTheme::resolve(self.theme_pref, mode);
                Task::none()
            }
            Message::UpdateChecked { is_manual, result } => match result {
                _ if matches!(self.updates, UpdateStatus::Installing(_)) => Task::none(),
                Ok(Some(release)) => {
                    // Already on its way since an earlier check.
                    if let UpdateStatus::Downloading(known) | UpdateStatus::Ready(known) =
                        &self.updates
                        && *known == release
                    {
                        return Task::none();
                    }
                    if release.download.is_some() {
                        return Task::done(Message::DownloadUpdate { release, is_manual });
                    }
                    let status = UpdateStatus::Available(release.clone());
                    let is_news = self.updates != status;
                    let tray_task = self.set_update_status(status);
                    if is_manual || !is_news {
                        return tray_task;
                    }
                    let banner = t!("update_banner", version = release.version).to_string();
                    tray_task.chain(Task::done(Message::ShowBanner(components::Banner::info(
                        banner,
                    ))))
                }
                Ok(None) => self.set_update_status(UpdateStatus::UpToDate),
                Err(e) => {
                    log::warn!("Failed to check for updates: {e}");
                    if !is_manual {
                        return Task::none();
                    }
                    self.updates = UpdateStatus::Unknown;
                    Task::done(Message::ShowBanner(components::Banner::error(
                        t!("update_failed", error = e).to_string(),
                    )))
                }
            },
            Message::DownloadUpdate { release, is_manual } => {
                let tray_task = self.set_update_status(UpdateStatus::Downloading(release.clone()));
                let wanted = release.clone();
                let download = subscriptions::run_in_background(
                    move || crate::updates::download(wanted),
                    move |result| Message::UpdateDownloaded {
                        release,
                        is_manual,
                        result: result.map(drop),
                    },
                );
                Task::batch([tray_task, download])
            }
            Message::UpdateDownloaded {
                release,
                is_manual,
                result,
            } => {
                // A newer release may have replaced it in the meantime.
                if self.updates != UpdateStatus::Downloading(release.clone()) {
                    return Task::none();
                }
                match result {
                    Ok(()) => {
                        let version = release.version.clone();
                        let tray_task = self.set_update_status(UpdateStatus::Ready(release));
                        let message = t!("update_ready_banner", version = version).to_string();
                        if self.main_window.is_none() {
                            // Sending blocks on some platforms.
                            std::thread::spawn(move || {
                                notify_rust::Notification::new()
                                    .summary(crate::APP_DISPLAY_NAME)
                                    .body(&message)
                                    .show()
                                    .ok();
                            });
                            return tray_task;
                        }
                        let banner = Message::ShowBanner(components::Banner::info(message));
                        Task::batch([tray_task, Task::done(banner)])
                    }
                    Err(e) => {
                        log::warn!("Failed to download the update: {e}");
                        self.updates = UpdateStatus::Available(release);
                        if !is_manual {
                            return Task::none();
                        }
                        Task::done(Message::ShowBanner(components::Banner::error(
                            t!("update_install_failed", error = e).to_string(),
                        )))
                    }
                }
            }
            Message::InstallUpdate => {
                let UpdateStatus::Ready(release) = &self.updates else {
                    return Task::none();
                };
                if self.install_running() || crate::refresh::is_refreshing() {
                    return Task::batch([
                        Task::done(Message::ShowWindow),
                        Task::done(Message::ShowBanner(components::Banner::info(
                            t!("install_busy").to_string(),
                        ))),
                    ]);
                }
                let release = release.clone();
                self.updates = UpdateStatus::Installing(release.clone());
                subscriptions::run_in_background(
                    move || crate::updates::install(release),
                    Message::UpdateInstalled,
                )
            }
            Message::UpdateInstalled(result) => {
                let result = result.and_then(|installation| {
                    crate::relaunch::release();
                    installation.launch().map_err(|e| e.to_string())
                });
                let Err(e) = result else {
                    return Task::done(Message::Quit);
                };
                log::error!("Failed to install the update: {e}");
                if let UpdateStatus::Installing(release) = &self.updates {
                    self.updates = UpdateStatus::Ready(release.clone());
                }
                Task::batch([
                    Task::done(Message::ShowWindow),
                    Task::done(Message::ShowBanner(components::Banner::error(
                        t!("update_install_failed", error = e).to_string(),
                    ))),
                ])
            }
            Message::ComboBoxSelected(value) => {
                self.selected_device = self
                    .labeled_devices()
                    .into_iter()
                    .find(|(label, _)| *label == value)
                    .map(|(_, device)| device.clone());

                if let ImpactorScreen::Utilities(_) = self.current_screen {
                    let rppairing_enabled = match &self.current_screen {
                        ImpactorScreen::Utilities(screen) => screen.rppairing_enabled,
                        _ => false,
                    };
                    self.current_screen = ImpactorScreen::Utilities(
                        devices::UtilitiesScreen::new(self.selected_device.clone()),
                    );
                    return Task::done(Message::UtilitiesScreen(devices::Message::RefreshApps(
                        rppairing_enabled,
                    )));
                }

                Task::none()
            }
            Message::DeviceConnected(device) => {
                if !self.devices.iter().any(|d| d.device_id == device.device_id) {
                    self.devices.push(device.clone());

                    if self.selected_device.is_none()
                        && device.device_id != u32::MAX
                        && !device.is_mac
                    {
                        self.selected_device = Some(device.clone());
                    }
                }

                self.sync_daemon_device(&device.udid);

                if let ImpactorScreen::Utilities(_) = self.current_screen {
                    let rppairing_enabled = match &self.current_screen {
                        ImpactorScreen::Utilities(screen) => screen.rppairing_enabled,
                        _ => false,
                    };
                    self.current_screen = ImpactorScreen::Utilities(
                        devices::UtilitiesScreen::new(self.selected_device.clone()),
                    );
                    return Task::done(Message::UtilitiesScreen(devices::Message::RefreshApps(
                        rppairing_enabled,
                    )));
                }

                Task::none()
            }
            Message::DeviceDisconnected(id) => {
                let udid = self
                    .devices
                    .iter()
                    .find(|d| d.device_id == id)
                    .map(|d| d.udid.clone());

                self.devices.retain(|d| d.device_id != id);

                if self.selected_device.as_ref().map(|d| d.device_id) == Some(id) {
                    self.selected_device = self.devices.iter().find(|d| !d.is_mac).cloned();
                }

                if let Some(udid) = udid {
                    self.sync_daemon_device(&udid);
                }

                if let ImpactorScreen::Utilities(_) = self.current_screen {
                    let rppairing_enabled = match &self.current_screen {
                        ImpactorScreen::Utilities(screen) => screen.rppairing_enabled,
                        _ => false,
                    };
                    self.current_screen = ImpactorScreen::Utilities(
                        devices::UtilitiesScreen::new(self.selected_device.clone()),
                    );
                    return Task::done(Message::UtilitiesScreen(devices::Message::RefreshApps(
                        rppairing_enabled,
                    )));
                }

                Task::none()
            }
            Message::NavigateToScreen(screen_type) => {
                if matches!(self.current_screen, ImpactorScreen::Onboarding(_)) {
                    return Task::none();
                }
                self.navigate_to_screen(screen_type.clone());
                self.trigger_transition();

                if screen_type == ImpactorScreenType::Sources {
                    self.account_store = Some(Self::init_account_store_sync());
                    let configs: Vec<(String, String)> = self
                        .account_store
                        .as_ref()
                        .map(|s| {
                            s.source_configs()
                                .iter()
                                .filter(|c| c.enabled)
                                .map(|c| (c.name.clone(), c.url.clone()))
                                .collect()
                        })
                        .unwrap_or_default();
                    if let Some(cached) = self.cached_store.take()
                        && self.cached_store_sources == configs
                    {
                        self.current_screen = ImpactorScreen::Sources(cached);
                        return Task::none();
                    }
                    let (screen, task) = app_store::AppStoreScreen::new(&configs);
                    self.cached_store_sources = configs;
                    self.current_screen = ImpactorScreen::Sources(screen);
                    return task.map(Message::SourcesScreen);
                }

                if screen_type == ImpactorScreenType::Utilities {
                    let rppairing_enabled = match &self.current_screen {
                        ImpactorScreen::Utilities(screen) => screen.rppairing_enabled,
                        _ => false,
                    };
                    return Task::done(Message::UtilitiesScreen(devices::Message::RefreshApps(
                        rppairing_enabled,
                    )));
                }

                if screen_type == ImpactorScreenType::Settings
                    && let Some(email) = self
                        .account_store
                        .as_ref()
                        .and_then(|s| s.selected_account())
                        .map(|a| a.email().clone())
                    {
                        return Task::done(Message::SettingsScreen(settings::Message::FetchTeams(
                            email,
                        )));
                    }

                Task::none()
            }

            Message::NavigateToSettingsTab(tab) => {
                if matches!(self.current_screen, ImpactorScreen::Onboarding(_)) {
                    return Task::none();
                }
                self.navigate_to_screen(ImpactorScreenType::Settings);
                self.trigger_transition();
                self.current_screen =
                    ImpactorScreen::Settings(settings::SettingsScreen::with_tab(tab));
                if tab == settings::SettingsTab::Signing
                    && let Some(email) = self
                        .account_store
                        .as_ref()
                        .and_then(|s| s.selected_account())
                        .map(|a| a.email().clone())
                {
                    return Task::done(Message::SettingsScreen(settings::Message::FetchTeams(
                        email,
                    )));
                }
                Task::none()
            }
            Message::TabPressed { shift } => {
                if shift {
                    focus_previous()
                } else {
                    focus_next()
                }
            }
            Message::NextScreen => {
                let next_screen = match self.current_screen {
                    ImpactorScreen::Main(_) => ImpactorScreenType::Installer,
                    ImpactorScreen::Apps(_) => return Task::none(),
                    ImpactorScreen::Sources(_) | ImpactorScreen::Queue => return Task::none(),
                    ImpactorScreen::Utilities(_) => return Task::none(),
                    ImpactorScreen::Installer(_) => ImpactorScreenType::Progress,
                    ImpactorScreen::Settings(_) => return Task::none(),
                    ImpactorScreen::Progress(_) => return Task::none(),
                    ImpactorScreen::Onboarding(_) => return Task::none(),
                };

                self.navigate_to_screen(next_screen);
                Task::none()
            }
            Message::PreviousScreen => match &self.current_screen {
                ImpactorScreen::Main(_) | ImpactorScreen::Queue => Task::none(),
                ImpactorScreen::Apps(_) | ImpactorScreen::Sources(_) => {
                    self.navigate_to_screen(ImpactorScreenType::Main);
                    Task::none()
                }
                ImpactorScreen::Utilities(_) => {
                    self.navigate_to_screen(ImpactorScreenType::Main);
                    Task::none()
                }
                ImpactorScreen::Installer(_) => {
                    self.navigate_to_screen(ImpactorScreenType::Main);
                    Task::none()
                }
                ImpactorScreen::Progress(p) if p.is_installing => Task::none(),
                ImpactorScreen::Progress(_) => {
                    if let Some(installer) = self.installer_screen.take() {
                        self.current_screen = ImpactorScreen::Installer(installer);
                    } else {
                        self.navigate_to_screen(ImpactorScreenType::Main);
                    }
                    Task::none()
                }
                ImpactorScreen::Settings(_) => {
                    self.navigate_to_screen(ImpactorScreenType::Main);
                    Task::none()
                }
                ImpactorScreen::Onboarding(_) => Task::none(),
            },
            Message::TrayIconClicked => Task::done(Message::ShowWindow),
            Message::TrayMenuClicked(id) => {
                if let Some(tray) = &self.tray {
                    if let Some(action) = tray.get_action(&id) {
                        match action {
                            crate::tray::TrayAction::Show => Task::done(Message::ShowWindow),
                            crate::tray::TrayAction::Quit => Task::done(Message::Quit),
                            crate::tray::TrayAction::InstallUpdate => {
                                Task::done(Message::InstallUpdate)
                            }
                            crate::tray::TrayAction::RefreshAll => {
                                Task::done(Message::RefreshAllNow)
                            }
                            crate::tray::TrayAction::RefreshApp { udid, app_path } => {
                                Task::done(Message::RefreshAppNow {
                                    udid: udid.clone(),
                                    app_path: app_path.clone(),
                                })
                            }
                            crate::tray::TrayAction::ForgetApp { udid, app_path } => {
                                Task::done(Message::ForgetApp {
                                    udid: udid.clone(),
                                    app_path: app_path.clone(),
                                })
                            }
                        }
                    } else {
                        Task::none()
                    }
                } else {
                    Task::none()
                }
            }
            #[cfg(target_os = "linux")]
            Message::GtkTick => {
                while gtk::glib::MainContext::default().iteration(false) {}
                Task::none()
            }
            #[cfg(target_os = "macos")]
            Message::MacOsActivationTick => {
                if self.main_window.is_none() && crate::macos_app::activation_reopen_requested() {
                    Task::done(Message::RelaunchRequested(Vec::new()))
                } else {
                    Task::none()
                }
            }
            Message::RelaunchRequested(files) => {
                let show = if self.main_window.is_none() || !files.is_empty() {
                    Task::done(Message::ShowWindow)
                } else {
                    Task::none()
                };
                Task::batch([show, Task::done(Message::OpenFiles(files))])
            }
            Message::CertificateResetRequested(request) => {
                self.certificate_reset_queue.push_back(request);
                if self.main_window.is_none() {
                    Task::done(Message::ShowWindow)
                } else {
                    Task::none()
                }
            }
            Message::ConfirmCertificateReset => {
                self.respond_to_next_certificate_reset(true);
                Task::none()
            }
            Message::CancelCertificateReset => {
                self.respond_to_next_certificate_reset(false);
                Task::none()
            }
            Message::ShowWindow => {
                crate::macos_app::set_main_window_visible(true);
                if let Some(id) = self.main_window {
                    window::gain_focus(id)
                } else {
                    let (id, open_task) = window::open(defaults::default_window_settings());
                    self.main_window = Some(id);
                    open_task.discard()
                }
            }
            Message::HideWindow => {
                if let Some(id) = self.main_window {
                    self.cancel_pending_certificate_resets();
                    self.main_window = None;
                    crate::macos_app::set_main_window_visible(false);
                    window::close(id)
                } else {
                    Task::none()
                }
            }
            Message::Quit => {
                self.tray.take();
                std::process::exit(0);
            }
            Message::Login(msg) => {
                let Some(form) = self.login_sheet.as_mut() else {
                    return Task::none();
                };
                // A cancelled attempt keeps running in the background; drop its late results
                // so they can't land in a sheet that was reopened since.
                let is_attempt_result = matches!(
                    msg,
                    login::Message::LoginSuccess(_)
                        | login::Message::LoginFailed(_)
                        | login::Message::RequestTwoFactor { .. }
                );
                if is_attempt_result && !form.is_awaiting_result() {
                    return Task::none();
                }
                let task = form.update(msg.clone());

                match msg {
                    login::Message::LoginSuccess(account) => {
                        let email = self.save_signed_in_account(account);
                        self.login_sheet = None;
                        self.ensure_selected_account();

                        if let ImpactorScreen::Settings(_) = self.current_screen {
                            self.current_screen =
                                ImpactorScreen::Settings(settings::SettingsScreen::new());
                        }

                        let mut tasks = vec![Task::done(Message::ShowBanner(
                            components::Banner::success(
                                t!("login_success", email = email).to_string(),
                            ),
                        ))];

                        if self.pending_installation {
                            self.pending_installation = false;
                            tasks.push(Task::done(Message::InstallerScreen(
                                package::Message::RequestInstallation,
                            )));
                        }

                        Task::batch(tasks)
                    }
                    login::Message::LoginCancel | login::Message::TwoFactorCancel => {
                        self.login_sheet = None;
                        self.pending_installation = false;
                        Task::none()
                    }
                    login::Message::ResetAnisette => {
                        self.pending_confirm = Some(PendingConfirm::ResetAnisette);
                        Task::none()
                    }
                    login::Message::OpenBrowserAuth => {
                        self.login_sheet = None;
                        Task::done(Message::StartBrowserAuth)
                    }
                    _ => task.map(Message::Login),
                }
            }
            Message::StartBrowserAuth => {
                if let Some(ctrl) = self.browser_auth_control.take() {
                    ctrl.cancel();
                }
                let (control, cancel_rx, shared_2fa) = crate::browser_auth::new_control();
                self.browser_auth_control = Some(control);
                self.browser_auth_overlay = Some(BrowserAuthOverlay::new());
                let data_dir = defaults::get_data_path();
                Task::run(
                    iced::stream::channel(
                        16,
                        move |mut output: futures::channel::mpsc::Sender<
                            crate::browser_auth::BrowserAuthEvent,
                        >| async move {
                            use iced::futures::SinkExt;
                            let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
                            std::thread::spawn(move || {
                                let rt = tokio::runtime::Builder::new_current_thread()
                                    .enable_all()
                                    .build()
                                    .unwrap();
                                rt.block_on(crate::browser_auth::run_browser_auth(
                                    data_dir,
                                    cancel_rx,
                                    shared_2fa,
                                    move |ev| {
                                        let _ = tx.send(ev);
                                    },
                                ));
                            });
                            while let Some(ev) = rx.recv().await {
                                let _ = output.send(ev).await;
                            }
                        },
                    ),
                    Message::BrowserAuthEvent,
                )
            }
            Message::ReopenBrowserAuth => {
                if let Some(url) = self.browser_auth_overlay.as_ref().and_then(|o| o.url.as_ref())
                {
                    let _ = open::that(url);
                }
                Task::none()
            }
            Message::CancelBrowserAuth => {
                if let Some(ctrl) = self.browser_auth_control.take() {
                    ctrl.cancel();
                }
                self.browser_auth_overlay = None;
                Task::none()
            }
            Message::AuthPulse => {
                if let Some(overlay) = &mut self.browser_auth_overlay {
                    overlay.pulse_tick = overlay.pulse_tick.wrapping_add(1);
                }
                if let Some(form) = &mut self.login_sheet {
                    let _ = form.update(login::Message::Tick);
                }
                if let ImpactorScreen::Onboarding(screen) = &mut self.current_screen {
                    screen.tick();
                }
                Task::none()
            }
            Message::AnimFrame(instant) => {
                self.now = instant;
                Task::none()
            }
            Message::WindowResized(width, height) => {
                if width > 0.0 {
                    self.window_width = width;
                }
                if height > 0.0 {
                    self.window_height = height;
                }
                Task::none()
            }
            Message::BrowserAuthEvent(ev) => {
                use crate::browser_auth::{BrowserAuthEvent, BrowserAuthResult};
                match ev {
                    BrowserAuthEvent::Listening { url } => {
                        if let Some(o) = &mut self.browser_auth_overlay {
                            o.url = Some(url);
                            o.status = "Opening your browser… waiting for live connection.".to_string();
                        }
                        Task::none()
                    }
                    BrowserAuthEvent::BrowserConnected => {
                        if let Some(o) = &mut self.browser_auth_overlay {
                            o.connected = true;
                            o.status = "Browser connected live. Sign in with Apple ID, .p8, or .p12 in your browser tab.".to_string();
                        }
                        Task::none()
                    }
                    BrowserAuthEvent::Stage { label, step, total } => {
                        if let Some(o) = &mut self.browser_auth_overlay {
                            o.stage = Some((step, total));
                            o.status = label;
                            o.error = None;
                        }
                        Task::none()
                    }
                    BrowserAuthEvent::Validating { message } => {
                        if let Some(o) = &mut self.browser_auth_overlay {
                            o.status = message;
                            o.error = None;
                        }
                        Task::none()
                    }
                    BrowserAuthEvent::TwoFactorRequested(method) => {
                        if let Some(o) = &mut self.browser_auth_overlay {
                            o.stage = Some((3, 5));
                            o.status = match method {
                                ktool_core::auth::TwoFactorMethod::Sms => {
                                    "Enter the SMS verification code in your browser tab.".to_string()
                                }
                                ktool_core::auth::TwoFactorMethod::Voice => {
                                    "Enter the phone-call verification code in your browser tab.".to_string()
                                }
                                ktool_core::auth::TwoFactorMethod::Device => {
                                    "Enter the verification code from your trusted Apple device in your browser tab.".to_string()
                                }
                            };
                        }
                        Task::none()
                    }
                    BrowserAuthEvent::Error(err) | BrowserAuthEvent::Failed(err) => {
                        if let Some(o) = &mut self.browser_auth_overlay {
                            o.error = Some(err);
                        }
                        Task::none()
                    }
                    BrowserAuthEvent::Completed(result) => {
                        self.browser_auth_control = None;
                        self.browser_auth_overlay = None;
                        match result {
                            BrowserAuthResult::Cancelled => Task::none(),
                            BrowserAuthResult::AscKey(profile) => {
                                self.account_store = Some(Self::init_account_store_sync());
                                let label = profile.label.clone();
                                if let Some(store) = &mut self.account_store {
                                    let _ = store.add_asc_key_sync(profile);
                                }
                                self.pending_installation = false;
                                Task::done(Message::ShowBanner(components::Banner::success(
                                    format!("Connected App Store Connect key '{label}'."),
                                )))
                            }
                            BrowserAuthResult::Certificate(profile) => {
                                self.account_store = Some(Self::init_account_store_sync());
                                let label = profile.label.clone();
                                if let Some(store) = &mut self.account_store {
                                    let _ = store.add_cert_profile_sync(profile);
                                }
                                self.pending_installation = false;
                                Task::done(Message::ShowBanner(components::Banner::success(
                                    format!("Connected certificate '{label}'."),
                                )))
                            }
                            BrowserAuthResult::SignedInAccount(account) => {
                                let email = self.save_signed_in_account(account);
                                self.ensure_selected_account();
                                let mut tasks = vec![
                                    Task::done(Message::ShowBanner(components::Banner::success(
                                        t!("login_success", email = email.clone()).to_string(),
                                    ))),
                                    Self::start_teams_fetch_for_settings(&self.account_store, email),
                                ];
                                if self.pending_installation {
                                    self.pending_installation = false;
                                    tasks.push(Task::done(Message::InstallerScreen(
                                        package::Message::RequestInstallation,
                                    )));
                                }
                                Task::batch(tasks)
                            }
                        }
                    }
                }
            }
            Message::OnboardingScreen(msg) => {
                if !matches!(self.current_screen, ImpactorScreen::Onboarding(_)) {
                    return Task::none();
                }

                match msg {
                    onboarding::Message::ResetAnisette => {
                        self.pending_confirm = Some(PendingConfirm::ResetAnisette);
                        Task::none()
                    }
                    onboarding::Message::SetupCredentials => {
                        if let Some(store) = &mut self.account_store {
                            let _ = store.mark_onboarding_completed_sync();
                        }
                        self.navigate_to_screen(ImpactorScreenType::Settings);
                        self.trigger_transition();
                        self.current_screen = ImpactorScreen::Settings(
                            settings::SettingsScreen::with_tab(settings::SettingsTab::Signing),
                        );
                        Task::none()
                    }
                    onboarding::Message::SkipSignIn => {
                        if let Some(store) = &mut self.account_store {
                            let _ = store.mark_onboarding_completed_sync();
                        }
                        self.navigate_to_screen(ImpactorScreenType::Main);
                        Task::done(Message::ShowBanner(components::Banner::success(
                            "Ready for Ad-Hoc, Direct Install, or Export — add a certificate or Apple ID anytime in Settings.".to_string(),
                        )))
                    }
                    onboarding::Message::StartBrowserAuth => {
                        if let Some(ctrl) = self.browser_auth_control.take() {
                            ctrl.cancel();
                        }
                        let (control, cancel_rx, shared_2fa) = crate::browser_auth::new_control();
                        self.browser_auth_control = Some(control);
                        let ui_task =
                            self.forward_to_onboarding(onboarding::Message::StartBrowserAuth);
                        let data_dir = defaults::get_data_path();
                        let stream_task = Task::run(
                            iced::stream::channel(
                                16,
                                move |mut output: futures::channel::mpsc::Sender<
                                    crate::browser_auth::BrowserAuthEvent,
                                >| async move {
                                    use iced::futures::SinkExt;
                                    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
                                    std::thread::spawn(move || {
                                        let rt = tokio::runtime::Builder::new_current_thread()
                                            .enable_all()
                                            .build()
                                            .unwrap();
                                        rt.block_on(crate::browser_auth::run_browser_auth(
                                            data_dir,
                                            cancel_rx,
                                            shared_2fa,
                                            move |ev| {
                                                let _ = tx.send(ev);
                                            },
                                        ));
                                    });
                                    while let Some(ev) = rx.recv().await {
                                        let _ = output.send(ev).await;
                                    }
                                },
                            ),
                            |ev| Message::OnboardingScreen(onboarding::Message::BrowserEvent(ev)),
                        );
                        Task::batch([ui_task, stream_task])
                    }
                    onboarding::Message::CancelBrowserAuth => {
                        if let Some(ctrl) = self.browser_auth_control.take() {
                            ctrl.cancel();
                        }
                        self.forward_to_onboarding(onboarding::Message::CancelBrowserAuth)
                    }
                    onboarding::Message::BrowserEvent(ev) => {
                        let mut extra = Task::none();
                        match &ev {
                            crate::browser_auth::BrowserAuthEvent::Completed(
                                crate::browser_auth::BrowserAuthResult::AscKey(profile),
                            ) => {
                                self.browser_auth_control = None;
                                self.account_store = Some(Self::init_account_store_sync());
                                if let Some(store) = &mut self.account_store {
                                    let _ = store.add_asc_key_sync(profile.clone());
                                }
                            }
                            crate::browser_auth::BrowserAuthEvent::Completed(
                                crate::browser_auth::BrowserAuthResult::Certificate(profile),
                            ) => {
                                self.browser_auth_control = None;
                                self.account_store = Some(Self::init_account_store_sync());
                                if let Some(store) = &mut self.account_store {
                                    let _ = store.add_cert_profile_sync(profile.clone());
                                }
                            }
                            crate::browser_auth::BrowserAuthEvent::Completed(
                                crate::browser_auth::BrowserAuthResult::SignedInAccount(account),
                            ) => {
                                self.browser_auth_control = None;
                                let email = self.save_signed_in_account(account.clone());
                                extra = Self::start_teams_fetch(&self.account_store, email);
                            }
                            crate::browser_auth::BrowserAuthEvent::Completed(_) => {
                                self.browser_auth_control = None;
                            }
                            _ => {}
                        }
                        let ui_task =
                            self.forward_to_onboarding(onboarding::Message::BrowserEvent(ev));
                        Task::batch([ui_task, extra])
                    }
                    onboarding::Message::Login(login::Message::LoginSuccess(account)) => {
                        let email = self.save_signed_in_account(account.clone());
                        let fetch_task = Self::start_teams_fetch(&self.account_store, email);
                        let task = self.forward_to_onboarding(onboarding::Message::Login(
                            login::Message::LoginSuccess(account),
                        ));
                        Task::batch([task, fetch_task])
                    }
                    onboarding::Message::TeamsLoaded(result) => {
                        // Without a team nothing can be signed, so surface it here instead of
                        // letting every later install fail.
                        let result = match result {
                            Ok(teams) if teams.is_empty() => {
                                Err(t!("onboarding_no_teams").to_string())
                            }
                            other => other,
                        };
                        let auto_advance = matches!(&result, Ok(teams) if teams.len() == 1);
                        if auto_advance {
                            self.account_store = Some(Self::init_account_store_sync());
                            if let Ok(teams) = &result
                                && teams.len() == 1
                                    && let Some(store) = &mut self.account_store
                                        && let Some(account) = store.selected_account().cloned() {
                                            let email = account.email().clone();
                                            let team_id = teams[0].id.clone();
                                            if let Err(e) =
                                                store.update_account_team_sync(&email, team_id)
                                            {
                                                log::error!("Failed to update team: {:?}", e);
                                            } else {
                                                self.account_store =
                                                    Some(Self::init_account_store_sync());
                                            }
                                        }
                            self.forward_to_onboarding(onboarding::Message::AutoAdvance)
                        } else {
                            self.forward_to_onboarding(onboarding::Message::TeamsLoaded(result))
                        }
                    }
                    onboarding::Message::ContinueTeam(team_id) => {
                        self.account_store = Some(Self::init_account_store_sync());
                        if let Some(store) = &mut self.account_store
                            && let Some(account) = store.selected_account().cloned() {
                                let email = account.email().clone();
                                if let Err(e) =
                                    store.update_account_team_sync(&email, team_id.clone())
                                {
                                    log::error!("Failed to update team: {:?}", e);
                                } else {
                                    self.account_store = Some(Self::init_account_store_sync());
                                }
                            }
                        self.forward_to_onboarding(onboarding::Message::ContinueTeam(team_id))
                    }
                    onboarding::Message::RetryTeams => {
                        let email = self
                            .account_store
                            .as_ref()
                            .and_then(|s| s.selected_account().map(|a| a.email().clone()));
                        if let Some(email) = email {
                            let fetch_task = Self::start_teams_fetch(&self.account_store, email);
                            let task = self.forward_to_onboarding(onboarding::Message::RetryTeams);
                            Task::batch([task, fetch_task])
                        } else {
                            Task::none()
                        }
                    }
                    onboarding::Message::TrustDevice => {
                        if let Some(device) = self.selected_device.clone() {
                            let _ = self.forward_to_onboarding(onboarding::Message::TrustDevice);
                            let (tx, rx) = futures::channel::oneshot::channel();
                            std::thread::spawn(move || {
                                let rt = tokio::runtime::Runtime::new().unwrap();
                                let result = rt.block_on(async move {
                                    device.pair().await.map_err(|e| e.to_string())
                                });
                                let _ = tx.send(result);
                            });
                            Task::perform(
                                async move {
                                    rx.await.unwrap_or_else(|_| {
                                        Err("Failed to receive pairing result".to_string())
                                    })
                                },
                                |result| {
                                    Message::OnboardingScreen(onboarding::Message::PairResult(
                                        result,
                                    ))
                                },
                            )
                        } else {
                            Task::none()
                        }
                    }
                    onboarding::Message::Finish => {
                        self.account_store = Some(Self::init_account_store_sync());
                        if let Some(store) = &mut self.account_store {
                            let _ = store.mark_onboarding_completed_sync();
                        }
                        self.navigate_to_screen(ImpactorScreenType::Main);
                        Task::done(Message::ShowBanner(components::Banner::success(
                            t!("onboarding_done").to_string(),
                        )))
                    }
                    _ => self.forward_to_onboarding(msg),
                }
            }
            Message::ShowBanner(banner) => {
                let kind = banner.kind;
                self.banner = Some(banner);
                self.banner_generation += 1;
                let generation = self.banner_generation;

                if matches!(
                    kind,
                    components::BannerKind::Success | components::BannerKind::Info
                ) {
                    Task::perform(
                        async move {
                            let (tx, rx) = futures::channel::oneshot::channel();
                            std::thread::spawn(move || {
                                std::thread::sleep(std::time::Duration::from_secs(5));
                                let _ = tx.send(());
                            });
                            let _ = rx.await;
                            generation
                        },
                        Message::AutoDismissBanner,
                    )
                } else {
                    Task::none()
                }
            }
            Message::DismissBanner => {
                self.banner = None;
                Task::none()
            }
            Message::AutoDismissBanner(generation) => {
                if generation == self.banner_generation {
                    self.banner = None;
                }
                Task::none()
            }
            Message::EscapePressed => {
                if self.certificate_reset_queue.front().is_some() {
                    return Task::done(Message::CancelCertificateReset);
                }
                if self.pending_confirm.is_some() {
                    self.pending_confirm = None;
                    return Task::none();
                }
                if self.browser_auth_overlay.is_some() {
                    return Task::done(Message::CancelBrowserAuth);
                }
                if self.login_sheet.is_some() {
                    self.login_sheet = None;
                    self.pending_installation = false;
                    return Task::none();
                }
                if matches!(self.current_screen, ImpactorScreen::Onboarding(_)) {
                    return Task::none();
                }
                // Let open modals and inline edits swallow Escape before navigating back.
                if let ImpactorScreen::Sources(screen) = &mut self.current_screen
                    && screen.close_details_if_open()
                {
                    return Task::none();
                }
                if let ImpactorScreen::Settings(screen) = &mut self.current_screen
                    && screen.cancel_source_edit_if_active()
                {
                    return Task::none();
                }
                if matches!(
                    self.current_screen,
                    ImpactorScreen::Settings(_)
                        | ImpactorScreen::Apps(_)
                        | ImpactorScreen::Sources(_)
                        | ImpactorScreen::Utilities(_)
                        | ImpactorScreen::Installer(_)
                ) {
                    return Task::done(Message::PreviousScreen);
                }
                Task::none()
            }
            Message::ToggleMaximize(id) => window::toggle_maximize(id),
            Message::OpenFiles(files) => {
                if files.is_empty() || matches!(self.current_screen, ImpactorScreen::Onboarding(_))
                {
                    return Task::none();
                }
                if self.install_running() {
                    return Task::done(Message::ShowBanner(components::Banner::info(
                        t!("install_busy").to_string(),
                    )));
                }
                self.discard_finished_queue();
                // A new main screen would lose the files that are already loading.
                if !matches!(self.current_screen, ImpactorScreen::Main(_)) {
                    self.navigate_to_screen(ImpactorScreenType::Main);
                }
                if self.queue.is_some() {
                    return Task::done(Message::QueueScreen(queue::Message::FilesPicked(files)));
                }
                Task::done(Message::MainScreen(install::Message::FilesDropped(files)))
            }
            Message::OpenFileShortcut => {
                if matches!(self.current_screen, ImpactorScreen::Onboarding(_)) {
                    return Task::none();
                }
                if self.install_running() {
                    self.navigate_to_screen(ImpactorScreenType::Main);
                    return Task::none();
                }
                self.discard_finished_queue();
                if self.queue.is_some() {
                    self.navigate_to_screen(ImpactorScreenType::Main);
                    return Task::done(Message::QueueScreen(queue::Message::AddFiles));
                }
                // Route through a fresh main screen so the picked file starts the
                // install flow, exactly like the drop zone's button does.
                self.navigate_to_screen(ImpactorScreenType::Main);
                Task::done(Message::MainScreen(install::Message::OpenFileDialog))
            }
            Message::RefreshShortcut => match &self.current_screen {
                ImpactorScreen::Sources(_) => {
                    Task::done(Message::SourcesScreen(app_store::Message::RefreshAll))
                }
                ImpactorScreen::Utilities(screen) => Task::done(Message::UtilitiesScreen(
                    devices::Message::RefreshApps(screen.rppairing_enabled),
                )),
                ImpactorScreen::Apps(_) => {
                    Task::done(Message::AppsScreen(apps::Message::Tick))
                }
                _ => Task::none(),
            },
            Message::MainScreen(msg) => {
                if let ImpactorScreen::Main(ref mut screen) = self.current_screen {
                    let task = screen.update(msg.clone()).map(Message::MainScreen);

                    if let install::Message::NavigateToInstaller(package) = msg {
                        self.open_installer(package);
                    } else if let install::Message::NavigateToQueue(packages, errors) = msg {
                        self.open_queue(packages, errors);
                    } else if let install::Message::OpenSources = msg {
                        return Task::done(Message::NavigateToScreen(ImpactorScreenType::Sources));
                    }

                    task
                } else {
                    // The user left while the packages were loading.
                    match msg {
                        install::Message::NavigateToInstaller(package) => {
                            package.remove_package_stage();
                        }
                        install::Message::PackagesLoaded(packages, _)
                        | install::Message::NavigateToQueue(packages, _) => {
                            packages.into_iter().for_each(|p| p.remove_package_stage());
                        }
                        _ => {}
                    }
                    Task::none()
                }
            }
            Message::QueueScreen(msg) => {
                let Some(queue) = self.queue.as_mut() else {
                    if let queue::Message::PackagesLoaded(packages, _) = msg {
                        packages.into_iter().for_each(|p| p.remove_package_stage());
                    }
                    return Task::none();
                };
                match msg {
                    queue::Message::PackagesLoaded(packages, errors) => {
                        let items = packages.into_iter().map(Self::package_screen).collect();
                        queue.add_items(items, errors);
                        Task::none()
                    }
                    queue::Message::Edit(index) => {
                        if let Some(mut item) = queue.take_for_editing(index) {
                            item.in_queue = true;
                            self.current_screen = ImpactorScreen::Installer(item);
                        }
                        Task::none()
                    }
                    queue::Message::Remove(index) => {
                        if let Some(item) = queue.take_for_editing(index) {
                            Self::cleanup_package_stage(&item);
                        }
                        Task::none()
                    }
                    queue::Message::Start => self.start_queue(),
                    queue::Message::Close => {
                        if !queue.is_running() {
                            for item in self.queue.take().into_iter().flat_map(|q| q.into_items()) {
                                Self::cleanup_package_stage(&item);
                            }
                            self.navigate_to_screen(ImpactorScreenType::Main);
                        }
                        Task::none()
                    }
                    queue::Message::Finished => {
                        let _ = queue.update(msg);
                        let (done, total) = queue.summary();
                        let text = t!("queue_finished", done = done, total = total).to_string();
                        let banner = if done == total {
                            components::Banner::success(text)
                        } else {
                            components::Banner::error(text)
                        };
                        Task::batch([
                            Task::done(Message::UpdateTrayMenu),
                            Task::done(Message::ShowBanner(banner)),
                        ])
                    }
                    _ => queue.update(msg).map(Message::QueueScreen),
                }
            }
            Message::SourcesScreen(msg) => {
                let ImpactorScreen::Sources(ref mut screen) = self.current_screen else {
                    if let app_store::Message::PackageReady(package)
                    | app_store::Message::Downloaded(Ok(package)) = msg
                    {
                        package.remove_package_stage();
                    }
                    return Task::none();
                };
                match msg {
                    app_store::Message::ManageSources => {
                        Task::done(Message::NavigateToSettingsTab(settings::SettingsTab::Sources))
                    }
                    app_store::Message::PackageReady(package) => {
                        self.open_installer(package);
                        Task::none()
                    }
                    _ => screen.update(msg).map(Message::SourcesScreen),
                }
            }
            Message::AppsScreen(msg) => {
                if !matches!(self.current_screen, ImpactorScreen::Apps(_)) {
                    return Task::none();
                }
                match msg {
                    apps::Message::Tick => {
                        // The daemon may have updated accounts.json on disk; reload.
                        self.account_store = Some(Self::init_account_store_sync());
                        if let ImpactorScreen::Apps(ref mut screen) = self.current_screen {
                            let _ = screen.update(msg);
                            screen.refresh_icons(self.account_store.as_ref());
                        }
                        Task::none()
                    }
                    apps::Message::RefreshNow { udid, app_path } => {
                        Task::done(Message::RefreshAppNow { udid, app_path })
                    }
                    apps::Message::RefreshAll => Task::done(Message::RefreshAllNow),
                    apps::Message::Update { udid, app_path } => {
                        Task::done(Message::UpdateApp { udid, app_path })
                    }
                    apps::Message::Forget { udid, app_path } => {
                        Task::done(Message::ForgetApp { udid, app_path })
                    }
                    apps::Message::ToggleEnabled {
                        udid,
                        app_path,
                        enabled,
                    } => {
                        // Reload first: the refresh daemon writes schedules to disk, and saving
                        // an older in-memory copy would overwrite them.
                        let mut store = Self::init_account_store_sync();
                        let path = std::path::PathBuf::from(&app_path);
                        if let Err(e) = store.update_refresh_app_sync(&udid, &path, |app| {
                            app.enabled = enabled;
                        }) {
                            log::error!("Failed to toggle app enabled: {:?}", e);
                        }
                        self.account_store = Some(store);
                        Task::done(Message::UpdateTrayMenu)
                    }
                    apps::Message::EnableAutoStart => {
                        match crate::startup::set_auto_start_enabled(true) {
                            Ok(()) => Task::done(Message::AppsScreen(apps::Message::Tick)),
                            Err(err) => Task::done(Message::ShowBanner(components::Banner::error(
                                t!("apps_auto_start_error", error = err).to_string(),
                            ))),
                        }
                    }
                    apps::Message::NavigateToInstall => {
                        Task::done(Message::NavigateToScreen(ImpactorScreenType::Main))
                    }
                    other => {
                        if let ImpactorScreen::Apps(ref mut screen) = self.current_screen {
                            screen.update(other).map(Message::AppsScreen)
                        } else {
                            Task::none()
                        }
                    }
                }
            }
            Message::UtilitiesScreen(devices::Message::Uninstall(device, app)) => {
                self.pending_confirm = Some(PendingConfirm::UninstallApp { device, app });
                Task::none()
            }
            Message::AppUninstalled(name, result) => {
                let banner = match result {
                    Ok(()) => components::Banner::success(
                        t!("device_apps_uninstalled", name = name).to_string(),
                    ),
                    Err(e) => components::Banner::error(
                        t!("device_apps_uninstall_failed", name = name, error = e).to_string(),
                    ),
                };
                let reload = match &mut self.current_screen {
                    ImpactorScreen::Utilities(screen) => {
                        screen.load_all_apps().map(Message::UtilitiesScreen)
                    }
                    _ => Task::none(),
                };
                Task::batch([
                    reload,
                    Task::done(Message::UpdateTrayMenu),
                    Task::done(Message::ShowBanner(banner)),
                ])
            }
            Message::UtilitiesScreen(msg) => {
                if let ImpactorScreen::Utilities(ref mut screen) = self.current_screen {
                    screen.update(msg).map(Message::UtilitiesScreen)
                } else {
                    Task::none()
                }
            }
            Message::SettingsScreen(msg) => {
                if let ImpactorScreen::Settings(ref mut screen) = self.current_screen {
                    match msg {
                        settings::Message::ShowLogin => {
                            self.login_sheet = Some(login::LoginForm::new());
                            if self.main_window.is_none() {
                                return Task::done(Message::ShowWindow);
                            }
                            Task::none()
                        }
                        settings::Message::StartBrowserAuth => {
                            Task::done(Message::StartBrowserAuth)
                        }
                        settings::Message::SelectAccount(index) => {
                            let mut selected_email = None;
                            // The index refers to the list on screen, so read it first.
                            let email = self.account_store.as_ref().and_then(|store| {
                                let mut emails: Vec<_> = store.accounts().keys().cloned().collect();
                                emails.sort();
                                emails.get(index).cloned()
                            });
                            self.account_store = Some(Self::init_account_store_sync());
                            if let (Some(store), Some(email)) = (&mut self.account_store, email)
                                && store.account_select_sync(&email).is_ok()
                            {
                                screen.assets = Default::default();
                                selected_email = Some(email);
                            }
                            if let Some(email) = selected_email {
                                return Task::done(Message::SettingsScreen(
                                    settings::Message::FetchTeams(email),
                                ));
                            }
                            Task::none()
                        }
                        settings::Message::RemoveAccount(index) => {
                            if let Some(store) = &self.account_store {
                                let mut emails: Vec<_> = store.accounts().keys().cloned().collect();
                                emails.sort();
                                if let Some(email) = emails.get(index) {
                                    self.pending_confirm =
                                        Some(PendingConfirm::RemoveAccount(email.clone()));
                                }
                            }
                            Task::none()
                        }
                        settings::Message::ExportP12 => {
                            if let Some(account) = self
                                .account_store
                                .as_ref()
                                .and_then(|s| s.selected_account().cloned())
                            {
                                self.exporting_p12 = true;
                                let (tx, rx) = futures::channel::oneshot::channel();
                                std::thread::spawn(move || {
                                    let rt = tokio::runtime::Builder::new_current_thread()
                                        .enable_all()
                                        .build()
                                        .unwrap();
                                    let result = rt.block_on(async move {
                                        crate::subscriptions::export_certificate(account).await
                                    });
                                    let _ = tx.send(result);
                                });
                                return Task::perform(
                                    async move {
                                        rx.await.unwrap_or_else(|_| {
                                            Err("Failed to receive export result".to_string())
                                        })
                                    },
                                    Message::ExportP12Finished,
                                );
                            }
                            Task::none()
                        }
                        settings::Message::ToggleAutoStart(enabled) => {
                            if let Err(err) = crate::startup::set_auto_start_enabled(enabled) {
                                log::error!("Failed to update auto-start: {err}");
                                return Task::done(Message::ShowBanner(components::Banner::error(
                                    t!("apps_auto_start_error", error = err).to_string(),
                                )));
                            }
                            Task::none()
                        }
                        settings::Message::FetchTeams(ref email) => {
                            // Let the screen mark the email as loading before the fetch starts.
                            let email = email.clone();
                            let _ = screen.update(msg);
                            Self::start_teams_fetch_for_settings(&self.account_store, email)
                        }
                        settings::Message::SelectTeam(ref email, ref team_id) => {
                            self.account_store = Some(Self::init_account_store_sync());
                            if let Some(store) = &mut self.account_store {
                                if let Err(e) =
                                    store.update_account_team_sync(email, team_id.clone())
                                {
                                    log::error!("Failed to update team: {:?}", e);
                                } else {
                                    self.account_store = Some(Self::init_account_store_sync());
                                }
                            }
                            screen.update(msg).map(Message::SettingsScreen)
                        }
                        settings::Message::SelectLocale(choice) => {
                            self.selected_locale = choice.clone();
                            let effective = choice
                                .clone()
                                .or_else(defaults::system_locale)
                                .unwrap_or_else(|| "en".to_string());
                            rust_i18n::set_locale(&effective);
                            self.account_store = Some(Self::init_account_store_sync());
                            if let Some(store) = &mut self.account_store
                                && let Err(err) = store.set_locale_sync(choice) {
                                    log::error!("Failed to persist locale: {err}");
                                }
                            Task::none()
                        }
                        settings::Message::CheckForUpdates => {
                            self.updates = UpdateStatus::Checking;
                            Self::check_for_updates(true)
                        }
                        settings::Message::DownloadUpdate(release) => {
                            Task::done(Message::DownloadUpdate {
                                release,
                                is_manual: true,
                            })
                        }
                        settings::Message::InstallUpdate => Task::done(Message::InstallUpdate),
                        settings::Message::LoadAssets => {
                            let Some(account) = self
                                .account_store
                                .as_ref()
                                .and_then(|s| s.selected_account().cloned())
                            else {
                                return Task::none();
                            };
                            screen.assets.loading = true;
                            subscriptions::run_in_background(
                                move || crate::signing_assets::load(account),
                                |result| {
                                    Message::SettingsScreen(settings::Message::AssetsLoaded(result))
                                },
                            )
                        }
                        settings::Message::RemoveAsset(removal) => {
                            if let Some(assets) = &screen.assets.assets {
                                self.pending_confirm = Some(PendingConfirm::RemoveAsset {
                                    email: assets.email.clone(),
                                    team_id: assets.team_id.clone(),
                                    removal,
                                });
                            }
                            Task::none()
                        }
                        settings::Message::SelectTheme(pref) => {
                            self.theme_pref = pref;
                            self.theme =
                                appearance::AppTheme::resolve(pref, self.system_theme_mode);
                            let value = match pref {
                                appearance::ThemePreference::System => None,
                                appearance::ThemePreference::Dark => Some("dark".to_string()),
                                appearance::ThemePreference::Light => Some("light".to_string()),
                            };
                            self.account_store = Some(Self::init_account_store_sync());
                            if let Some(store) = &mut self.account_store {
                                let _ = store.set_theme_preference_sync(value);
                            }
                            Task::none()
                        }
                        settings::Message::AddSource => {
                            let (name_raw, url_raw) = screen.draft_source();
                            match crate::sources::normalize_url(url_raw) {
                                Ok(url) => {
                                    let name = if name_raw.trim().is_empty() {
                                        url.clone()
                                    } else {
                                        name_raw.trim().to_string()
                                    };
                                    self.account_store = Some(Self::init_account_store_sync());
                                    if let Some(store) = &mut self.account_store {
                                        if let Err(e) = store.add_source_config_sync(name, url.clone()) {
                                            screen.set_source_status(true, e.to_string());
                                        } else {
                                            let new_id = store
                                                .source_configs()
                                                .iter()
                                                .find(|s| s.url == url)
                                                .map(|s| s.id.clone());
                                            screen.clear_draft_source(
                                                "Source added — checking feed…".to_string(),
                                            );
                                            if let Some(id) = new_id {
                                                return screen
                                                    .update(settings::Message::TestSource(id, url))
                                                    .map(Message::SettingsScreen);
                                            }
                                        }
                                    }
                                }
                                Err(e) => screen.set_source_status(true, e),
                            }
                            Task::none()
                        }
                        settings::Message::ToggleSource(id, enabled) => {
                            self.account_store = Some(Self::init_account_store_sync());
                            if let Some(store) = &mut self.account_store {
                                let _ = store.toggle_source_config_sync(&id, enabled);
                            }
                            Task::none()
                        }
                        settings::Message::SaveEditSource(id) => {
                            let (name_raw, url_raw) = screen.edit_source_draft();
                            match crate::sources::normalize_url(url_raw) {
                                Ok(url) => {
                                    let name = name_raw.trim().to_string();
                                    self.account_store = Some(Self::init_account_store_sync());
                                    if let Some(store) = &mut self.account_store {
                                        let enabled = store
                                            .source_configs()
                                            .iter()
                                            .find(|s| s.id == id)
                                            .map(|s| s.enabled)
                                            .unwrap_or(true);
                                        if let Err(e) =
                                            store.update_source_config_sync(&id, name, url, enabled)
                                        {
                                            screen.set_source_status(true, e.to_string());
                                        } else {
                                            screen.clear_edit_source("Source updated.".to_string());
                                        }
                                    }
                                }
                                Err(e) => screen.set_source_status(true, e),
                            }
                            Task::none()
                        }
                        settings::Message::RemoveSource(id) => {
                            let name = self
                                .account_store
                                .as_ref()
                                .and_then(|s| s.source_configs().iter().find(|c| c.id == id))
                                .map(|c| c.name.clone())
                                .unwrap_or_else(|| "this source".to_string());
                            self.pending_confirm = Some(PendingConfirm::RemoveSource { id, name });
                            Task::none()
                        }
                        settings::Message::RestoreDefaultSources => {
                            self.account_store = Some(Self::init_account_store_sync());
                            if let Some(store) = &mut self.account_store {
                                if let Err(e) = store.restore_default_sources_sync(
                                    crate::sources::DEFAULT_SOURCES,
                                ) {
                                    screen.set_source_status(true, e.to_string());
                                } else {
                                    screen.set_source_status(
                                        false,
                                        "Official open-source repositories restored.".to_string(),
                                    );
                                }
                            }
                            Task::none()
                        }
                        settings::Message::OpenAppsStore => {
                            Task::done(Message::NavigateToScreen(ImpactorScreenType::Sources))
                        }
                        settings::Message::ResetAnisetteData => {
                            self.pending_confirm = Some(PendingConfirm::ResetAnisette);
                            Task::none()
                        }
                        settings::Message::AddCertProfile => {
                            match screen.try_build_cert_profile() {
                                Ok(profile) => {
                                    let cert_id = profile.id.clone();
                                    self.account_store = Some(Self::init_account_store_sync());
                                    if let Some(store) = &mut self.account_store
                                        && let Err(e) = store.add_cert_profile_sync(profile)
                                    {
                                        screen.set_cert_error(e.to_string());
                                        return Task::none();
                                    }
                                    return Task::done(Message::SettingsScreen(
                                        settings::Message::CheckCertStatus(cert_id),
                                    ));
                                }
                                Err(e) => screen.set_cert_error(e),
                            }
                            Task::none()
                        }
                        settings::Message::CheckCertStatus(id) => {
                            let cert_opt = self
                                .account_store
                                .as_ref()
                                .and_then(|s| s.cert_profiles().iter().find(|c| c.id == id))
                                .cloned();
                            let Some(cert) = cert_opt else {
                                return Task::none();
                            };
                            screen.set_cert_checking(id.clone(), true);
                            let id_done = id.clone();
                            subscriptions::run_in_background(
                                move || async move {
                                    let p12_bytes = std::fs::read(&cert.p12_path)
                                        .map_err(|e| format!("Could not read .p12: {e}"))?;
                                    let password =
                                        cert.load_password().map_err(|e| e.to_string())?;
                                    let identity = ktool_core::CertificateIdentity::from_p12(
                                        &p12_bytes, &password,
                                    )
                                    .map_err(|e| e.to_string())?;
                                    let ocsp = ktool_core::check_revocation(&identity).await;
                                    Ok((ocsp.code().to_string(), ocsp.detail()))
                                },
                                move |res| {
                                    let (status, detail) = match res {
                                        Ok((s, d)) => (s, d),
                                        Err(e) => ("unknown".to_string(), Some(e)),
                                    };
                                    Message::SettingsScreen(settings::Message::CertStatusChecked {
                                        id: id_done,
                                        status,
                                        detail,
                                    })
                                },
                            )
                        }
                        settings::Message::CertStatusChecked { id, status, detail } => {
                            screen.set_cert_checking(id.clone(), false);
                            let today = chrono::Utc::now().format("%Y-%m-%d").to_string();
                            self.account_store = Some(Self::init_account_store_sync());
                            if let Some(store) = &mut self.account_store {
                                let _ = store.update_cert_revocation_sync(
                                    &id,
                                    status.clone(),
                                    detail.clone(),
                                    today,
                                );
                            }
                            match status.as_str() {
                                "revoked" => screen.set_cert_check_note(
                                    true,
                                    format!(
                                        "Certificate is REVOKED by Apple ({}). iOS will reject it with 0xe8008018.",
                                        detail.as_deref().unwrap_or("revoked")
                                    ),
                                ),
                                "good" => screen.set_cert_check_note(
                                    false,
                                    "OCSP check passed: certificate is valid and not revoked."
                                        .to_string(),
                                ),
                                _ => screen.set_cert_check_note(
                                    true,
                                    format!(
                                        "OCSP check inconclusive: {}",
                                        detail.as_deref().unwrap_or("offline")
                                    ),
                                ),
                            }
                            Task::none()
                        }
                        settings::Message::SelectCertProfile(id) => {
                            self.account_store = Some(Self::init_account_store_sync());
                            if let Some(store) = &mut self.account_store {
                                let _ = store.select_cert_profile_sync(&id);
                            }
                            Task::none()
                        }
                        settings::Message::RemoveCertProfile(id) => {
                            self.account_store = Some(Self::init_account_store_sync());
                            if let Some(store) = &mut self.account_store {
                                let _ = store.remove_cert_profile_sync(&id);
                            }
                            Task::none()
                        }
                        settings::Message::AddAscKey => {
                            match screen.try_build_asc_key() {
                                Ok(key) => {
                                    self.account_store = Some(Self::init_account_store_sync());
                                    if let Some(store) = &mut self.account_store
                                        && let Err(e) = store.add_asc_key_sync(key)
                                    {
                                        screen.set_asc_error(e.to_string());
                                    }
                                }
                                Err(e) => screen.set_asc_error(e),
                            }
                            Task::none()
                        }
                        settings::Message::SelectAscKey(id) => {
                            self.account_store = Some(Self::init_account_store_sync());
                            if let Some(store) = &mut self.account_store {
                                let _ = store.select_asc_key_sync(&id);
                            }
                            Task::none()
                        }
                        settings::Message::RemoveAscKey(id) => {
                            self.account_store = Some(Self::init_account_store_sync());
                            if let Some(store) = &mut self.account_store {
                                let _ = store.remove_asc_key_sync(&id);
                            }
                            Task::none()
                        }
                        _ => screen.update(msg).map(Message::SettingsScreen),
                    }
                } else {
                    Task::none()
                }
            }
            Message::InstallerScreen(msg) => {
                if let ImpactorScreen::Installer(ref mut screen) = self.current_screen {
                    match msg {
                        package::Message::Back | package::Message::RequestInstallation
                            if screen.in_queue =>
                        {
                            self.finish_queue_edit();
                            self.current_screen = ImpactorScreen::Queue;
                            Task::none()
                        }
                        package::Message::InstallOnSeveral => {
                            if self.install_running() {
                                return Task::done(Message::ShowBanner(components::Banner::info(
                                    t!("install_busy").to_string(),
                                )));
                            }
                            let screen = std::mem::replace(
                                &mut self.current_screen,
                                ImpactorScreen::Queue,
                            );
                            if let ImpactorScreen::Installer(item) = screen {
                                self.add_to_queue(vec![item], Vec::new());
                            }
                            Task::none()
                        }
                        package::Message::SelectCertProfile(id) => {
                            self.account_store = Some(Self::init_account_store_sync());
                            if let Some(store) = &mut self.account_store {
                                let _ = store.select_cert_profile_sync(&id);
                            }
                            Task::none()
                        }
                        package::Message::SelectAscKey(id) => {
                            self.account_store = Some(Self::init_account_store_sync());
                            if let Some(store) = &mut self.account_store {
                                let _ = store.select_asc_key_sync(&id);
                            }
                            Task::none()
                        }
                        package::Message::OpenSettings => {
                            Task::done(Message::NavigateToSettingsTab(settings::SettingsTab::Signing))
                        }
                        package::Message::StartBrowserAuth => Task::done(Message::StartBrowserAuth),
                        package::Message::OpenAppleLogin => {
                            self.login_sheet = Some(login::LoginForm::new());
                            Task::none()
                        }
                        package::Message::Back => Task::done(Message::PreviousScreen),
                        package::Message::RequestInstallation => {
                            if screen.selected_package.is_none() {
                                return Task::none();
                            }

                            use ktool_utils::SignerMode;
                            match screen.options.mode {
                                SignerMode::Certificate => {
                                    let has_cert = self
                                        .account_store
                                        .as_ref()
                                        .and_then(|s| s.selected_cert())
                                        .is_some();
                                    if !has_cert {
                                        return Task::done(Message::ShowBanner(
                                            components::Banner::error(
                                                "No .p12 certificate selected. Import one in Settings or switch signing method.".to_string(),
                                            ),
                                        ));
                                    }
                                }
                                SignerMode::AppStoreConnect => {
                                    let has_key = self
                                        .account_store
                                        .as_ref()
                                        .and_then(|s| s.selected_asc_key())
                                        .is_some();
                                    if !has_key {
                                        return Task::done(Message::ShowBanner(
                                            components::Banner::error(
                                                "No App Store Connect .p8 key selected. Add one in Settings or switch signing method.".to_string(),
                                            ),
                                        ));
                                    }
                                }
                                SignerMode::Pem
                                    if Self::installer_account(&self.account_store, screen)
                                        .is_none() =>
                                {
                                    self.pending_installation = true;
                                    self.login_sheet = Some(login::LoginForm::new());
                                    if self.main_window.is_none() {
                                        return Task::done(Message::ShowWindow);
                                    }
                                    return Task::none();
                                }
                                _ => {}
                            }

                            self.start_installation_task()
                        }
                        _ => screen.update(msg).map(Message::InstallerScreen),
                    }
                } else {
                    Task::none()
                }
            }
            Message::ProgressScreen(msg) => {
                if let ImpactorScreen::Progress(ref mut screen) = self.current_screen {
                    match msg {
                        progress::Message::Back => Task::done(Message::PreviousScreen),
                        progress::Message::Retry => {
                            if let Some(installer) = self.installer_screen.take() {
                                self.current_screen = ImpactorScreen::Installer(installer);
                            } else {
                                self.navigate_to_screen(ImpactorScreenType::Main);
                                return Task::none();
                            }
                            Task::done(Message::InstallerScreen(
                                package::Message::RequestInstallation,
                            ))
                        }
                        progress::Message::SignInAgain => {
                            if let Some(installer) = self.installer_screen.take() {
                                self.current_screen = ImpactorScreen::Installer(installer);
                            } else {
                                self.navigate_to_screen(ImpactorScreenType::Main);
                                return Task::none();
                            }
                            self.pending_installation = true;
                            self.login_sheet = Some(login::LoginForm::new());
                            if self.main_window.is_none() {
                                return Task::done(Message::ShowWindow);
                            }
                            Task::none()
                        }
                        progress::Message::ViewApps => {
                            Task::done(Message::NavigateToScreen(ImpactorScreenType::Apps))
                        }
                        progress::Message::InstallAnother | progress::Message::Done => {
                            self.navigate_to_screen(ImpactorScreenType::Main);
                            Task::none()
                        }
                        progress::Message::ExportCancelled => {
                            if let Some(installer) = self.installer_screen.take() {
                                self.current_screen = ImpactorScreen::Installer(installer);
                            } else {
                                self.navigate_to_screen(ImpactorScreenType::Main);
                            }
                            Task::done(Message::ShowBanner(components::Banner::info(
                                t!("progress_export_cancelled").to_string(),
                            )))
                        }
                        progress::Message::InstallationFinished => {
                            Task::done(Message::UpdateTrayMenu)
                        }
                        _ => screen.update(msg).map(Message::ProgressScreen),
                    }
                } else if let Some(screen) = self.background_install.as_mut() {
                    // The user is on another screen: keep the parked install up to date and
                    // tell them when it ends; its result shows when they return to Install.
                    match msg {
                        progress::Message::Event(subscriptions::InstallEvent::Failed(err)) => {
                            let app = screen.app_name().to_string();
                            let _ = screen.update(progress::Message::Event(
                                subscriptions::InstallEvent::Failed(err),
                            ));
                            Task::done(Message::ShowBanner(components::Banner::error(
                                t!("install_background_failed", app = app).to_string(),
                            )))
                        }
                        progress::Message::Event(_) => {
                            screen.update(msg).map(Message::ProgressScreen)
                        }
                        progress::Message::InstallationFinished => {
                            let app = screen.app_name().to_string();
                            Task::batch([
                                Task::done(Message::UpdateTrayMenu),
                                Task::done(Message::ShowBanner(components::Banner::success(
                                    t!("install_background_done", app = app).to_string(),
                                ))),
                            ])
                        }
                        progress::Message::ExportCancelled => {
                            self.background_install = None;
                            Task::done(Message::ShowBanner(components::Banner::info(
                                t!("progress_export_cancelled").to_string(),
                            )))
                        }
                        _ => Task::none(),
                    }
                } else {
                    Task::none()
                }
            }
            Message::RefreshAppNow { udid, app_path } => {
                Self::refresh_targets(vec![(udid, app_path.into())])
            }
            Message::UpdateApp { udid, app_path } => {
                if self.install_running() {
                    return Task::done(Message::ShowBanner(components::Banner::info(
                        t!("install_busy").to_string(),
                    )));
                }
                Task::perform(install::pick_package(), move |file| {
                    Message::UpdateFilePicked {
                        udid,
                        app_path,
                        file,
                    }
                })
            }
            Message::UpdateFilePicked {
                udid,
                app_path,
                file,
            } => {
                let Some(file) = file else {
                    return Task::none();
                };
                subscriptions::run_in_background(
                    move || async move {
                        ktool_utils::Package::new(file).map_err(|e| e.to_string())
                    },
                    move |package| Message::UpdatePackageLoaded {
                        udid,
                        app_path,
                        package,
                    },
                )
            }
            Message::UpdatePackageLoaded {
                udid,
                app_path,
                package,
            } => {
                let package = match package {
                    Ok(package) => package,
                    Err(reason) => {
                        return Task::done(Message::ShowBanner(components::Banner::error(
                            t!("home_invalid_file", reason = reason).to_string(),
                        )));
                    }
                };
                let store = Self::init_account_store_sync();
                let target = store.get_refresh_device(&udid).and_then(|device| {
                    let app = device
                        .apps
                        .iter()
                        .find(|app| app.path.to_string_lossy() == app_path)?;
                    let target = package::UpdateTarget {
                        udid: udid.clone(),
                        bundle_id: app.bundle_id.clone()?,
                        account: device.account_for(app).to_string(),
                    };
                    Some((target, app.options.clone()))
                });
                // The app may have been forgotten, or an install started, in the meantime.
                let Some((target, saved)) = target.filter(|_| !self.install_running()) else {
                    package.remove_package_stage();
                    return Task::none();
                };
                self.navigate_to_screen(ImpactorScreenType::Main);
                let mut options = SignerOptions::default();
                package.load_into_signer_options(&mut options);
                let mut installer = package::PackageScreen::new(Some(package), options);
                if let Some(saved) = saved {
                    installer.restore_options(&saved);
                }
                installer.set_update_target(target);
                self.current_screen = ImpactorScreen::Installer(installer);
                Task::none()
            }
            Message::RefreshAllNow => {
                self.account_store = Some(Self::init_account_store_sync());
                let connected = self.devices.iter().map(|d| d.udid.clone()).collect();
                let targets = self
                    .account_store
                    .as_ref()
                    .map(|store| crate::refresh::refreshable_apps(store, &connected))
                    .unwrap_or_default();
                if targets.is_empty() {
                    return Task::done(Message::ShowBanner(components::Banner::info(
                        t!("refresh_all_none").to_string(),
                    )));
                }
                let banner = components::Banner::info(
                    t!("refresh_all_started", count = targets.len()).to_string(),
                );
                Task::batch([
                    Task::done(Message::ShowBanner(banner)),
                    Self::refresh_targets(targets),
                ])
            }
            Message::RefreshFinished { total, failed } => {
                let mut tasks = vec![Task::done(Message::UpdateTrayMenu)];
                // A single refresh shows its result in its own row.
                if total > 1 {
                    let banner = if failed == 0 {
                        components::Banner::success(
                            t!("refresh_all_done", count = total).to_string(),
                        )
                    } else {
                        components::Banner::error(
                            t!("refresh_all_failed", failed = failed, count = total).to_string(),
                        )
                    };
                    tasks.push(Task::done(Message::ShowBanner(banner)));
                }
                Task::batch(tasks)
            }
            Message::ForgetApp { udid, app_path } => {
                self.pending_confirm = Some(PendingConfirm::ForgetApp { udid, app_path });
                if self.main_window.is_none() {
                    return Task::done(Message::ShowWindow);
                }
                Task::none()
            }
            Message::UpdateTrayMenu => {
                const UPDATE_CHECK_INTERVAL: std::time::Duration =
                    std::time::Duration::from_secs(24 * 60 * 60);

                self.account_store = Some(Self::init_account_store_sync());

                if let Some(store) = &self.account_store {
                    match &mut self.tray {
                        Some(existing_tray) => {
                            existing_tray.update_refresh_apps(store);
                        }
                        None => {
                            let mut new_tray = ImpactorTray::new();
                            new_tray.update_refresh_apps(store);
                            self.tray = Some(new_tray);
                        }
                    }
                }
                // The app can stay in the tray for weeks.
                if self.last_update_check.elapsed() > UPDATE_CHECK_INTERVAL {
                    self.last_update_check = std::time::Instant::now();
                    return Self::check_for_updates(false);
                }
                Task::none()
            }
            Message::ConfirmPending => {
                if let Some(pending) = self.pending_confirm.take() {
                    match pending {
                        PendingConfirm::RemoveAccount(email) => {
                            let mut store = Self::init_account_store_sync();
                            if let Err(e) = crate::refresh::remove_account(&mut store, &email) {
                                log::error!("Failed to remove account: {e}");
                            }
                            self.account_store = Some(store);
                            self.ensure_selected_account();
                            if self.needs_onboarding() {
                                self.current_screen =
                                    ImpactorScreen::Onboarding(onboarding::OnboardingScreen::new());
                            }
                            return Task::done(Message::UpdateTrayMenu);
                        }
                        PendingConfirm::RemoveAsset {
                            email,
                            team_id,
                            removal,
                        } => {
                            let Some(account) = self
                                .account_store
                                .as_ref()
                                .and_then(|s| s.get_account(&email).cloned())
                            else {
                                return Task::none();
                            };
                            if let ImpactorScreen::Settings(screen) = &mut self.current_screen {
                                screen.assets.loading = true;
                            }
                            return subscriptions::run_in_background(
                                move || crate::signing_assets::remove(account, team_id, removal),
                                |result| {
                                    Message::SettingsScreen(settings::Message::AssetsLoaded(result))
                                },
                            );
                        }
                        PendingConfirm::UninstallApp { device, app } => {
                            if self.install_running() {
                                return Task::done(Message::ShowBanner(components::Banner::info(
                                    t!("install_busy").to_string(),
                                )));
                            }
                            return subscriptions::run_in_background(
                                move || async move {
                                    device
                                        .uninstall_app(&app.bundle_id)
                                        .await
                                        .map_err(|e| e.to_string())?;
                                    // Otherwise the next refresh would install it again.
                                    crate::refresh::forget_app(&device.udid, &app.bundle_id)
                                        .map_err(|e| e.to_string())
                                },
                                move |result| Message::AppUninstalled(app.name, result),
                            );
                        }
                        PendingConfirm::ResetAnisette => {
                            let path = crate::defaults::get_data_path().join("state.plist");
                            let _ = std::fs::remove_file(path);
                            return Task::done(Message::ShowBanner(components::Banner::success(
                                t!("settings_reset_adi_done").to_string(),
                            )));
                        }
                        PendingConfirm::ForgetApp { udid, app_path } => {
                            self.account_store = Some(Self::init_account_store_sync());
                            if let Some(store) = &mut self.account_store
                                && let Some(mut refresh_device) =
                                    store.get_refresh_device(&udid).cloned()
                                {
                                    if let Some(app) = refresh_device
                                        .apps
                                        .iter()
                                        .find(|a| a.path.to_string_lossy() == app_path)
                                    {
                                        let app_path_buf = app.path.clone();
                                        std::thread::spawn(move || {
                                            if app_path_buf.exists() {
                                                if let Err(e) =
                                                    std::fs::remove_dir_all(&app_path_buf)
                                                {
                                                    log::error!(
                                                        "Failed to delete app at {:?}: {}",
                                                        app_path_buf,
                                                        e
                                                    );
                                                } else {
                                                    log::info!("Deleted app at {:?}", app_path_buf);
                                                }
                                            }
                                        });
                                    }

                                    refresh_device
                                        .apps
                                        .retain(|a| a.path.to_string_lossy() != app_path);

                                    if refresh_device.apps.is_empty() {
                                        let _ = store.remove_refresh_device_sync(&udid);
                                    } else {
                                        let _ =
                                            store.add_or_update_refresh_device_sync(refresh_device);
                                    }

                                    self.account_store = Some(Self::init_account_store_sync());
                                }
                            return Task::done(Message::UpdateTrayMenu);
                        }
                        PendingConfirm::RemoveSource { id, .. } => {
                            self.account_store = Some(Self::init_account_store_sync());
                            if let Some(store) = &mut self.account_store {
                                let _ = store.remove_source_config_sync(&id);
                            }
                            if let ImpactorScreen::Settings(screen) = &mut self.current_screen {
                                screen.clear_source_test(&id);
                            }
                            return Task::none();
                        }
                    }
                }
                Task::none()
            }
            Message::CancelPending => {
                self.pending_confirm = None;
                Task::none()
            }
            Message::ExportP12Finished(result) => {
                self.exporting_p12 = false;
                match result {
                    Ok(Some(path)) => {
                        return Task::done(Message::ShowBanner(components::Banner::success(
                            t!(
                                "settings_export_p12_done",
                                path = path.display().to_string()
                            )
                            .to_string(),
                        )));
                    }
                    Ok(None) => {}
                    Err(e) => {
                        return Task::done(Message::ShowBanner(components::Banner::error(
                            t!("settings_export_p12_failed", error = e).to_string(),
                        )));
                    }
                }
                Task::none()
            }
            Message::StartInstallation => Task::none(),
        }
    }

    pub fn subscription(&self) -> Subscription<Message> {
        let device_subscription = subscriptions::device_listener();

        let tray_subscription = subscriptions::tray_subscription();

        let hover_subscription = if let ImpactorScreen::Main(_) = self.current_screen {
            subscriptions::file_hover_subscription()
        } else {
            Subscription::none()
        };

        let active_progress = match &self.current_screen {
            ImpactorScreen::Progress(progress) => Some(progress),
            _ => self.background_install.as_ref(),
        };
        let progress_subscription = if let Some(progress) = active_progress {
            subscriptions::installation_progress_listener(progress.progress_rx.clone())
                .map(|event| Message::ProgressScreen(progress::Message::Event(event)))
        } else {
            Subscription::none()
        };

        let tab_subscription = event::listen_with(|event, status, _window| match (event, status) {
            (
                Event::Keyboard(keyboard::Event::KeyPressed {
                    key: Key::Named(key::Named::Tab),
                    modifiers,
                    ..
                }),
                Status::Ignored,
            ) => Some(Message::TabPressed {
                shift: modifiers.shift(),
            }),
            (
                Event::Keyboard(keyboard::Event::KeyPressed {
                    key: Key::Named(key::Named::Escape),
                    ..
                }),
                _,
            ) => Some(Message::EscapePressed),
            _ => None,
        });

        // Cmd (macOS) / Ctrl (other platforms) shortcuts: 1-4 switch screens,
        // O opens an IPA, comma opens Settings. The guards (onboarding, running
        // install) live in `update`, not here.
        let shortcut_subscription = event::listen_with(|event, _status, _window| {
            let Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers, .. }) = event else {
                return None;
            };
            if !modifiers.command() {
                return None;
            }
            match key.as_ref() {
                Key::Character("1") => Some(Message::NavigateToScreen(ImpactorScreenType::Main)),
                Key::Character("2") => Some(Message::NavigateToScreen(ImpactorScreenType::Sources)),
                Key::Character("3") => Some(Message::NavigateToScreen(ImpactorScreenType::Apps)),
                Key::Character("4") => {
                    Some(Message::NavigateToScreen(ImpactorScreenType::Utilities))
                }
                Key::Character("5") => {
                    Some(Message::NavigateToScreen(ImpactorScreenType::Settings))
                }
                Key::Character("o") | Key::Character("O") => Some(Message::OpenFileShortcut),
                Key::Character("r") | Key::Character("R") => Some(Message::RefreshShortcut),
                Key::Character(",") => {
                    Some(Message::NavigateToScreen(ImpactorScreenType::Settings))
                }
                _ => None,
            }
        });

        let tray_menu_refresh_subscription = subscriptions::tray_menu_refresh_subscription();
        let certificate_reset_subscription = subscriptions::certificate_reset_subscription();
        let relaunch_subscription = subscriptions::relaunch_subscription();

        let close_subscription = iced::event::listen_with(|event, _status, _id| {
            match event {
                iced::Event::Window(window::Event::CloseRequested) => Some(Message::HideWindow),
                iced::Event::Window(window::Event::Resized(size)) => {
                    Some(Message::WindowResized(size.width, size.height))
                }
                _ => None,
            }
        });

        #[cfg(target_os = "macos")]
        let activation_subscription = if self.main_window.is_none() {
            subscriptions::macos_activation_subscription()
        } else {
            Subscription::none()
        };
        #[cfg(not(target_os = "macos"))]
        let activation_subscription = Subscription::none();

        let apps_tick_subscription = if self.main_window.is_some()
            && matches!(self.current_screen, ImpactorScreen::Apps(_))
        {
            subscriptions::apps_refresh_tick_subscription()
        } else {
            Subscription::none()
        };

        let pulse_active = self.browser_auth_overlay.is_some()
            || self.login_sheet.as_ref().is_some_and(|f| f.is_logging_in())
            || matches!(&self.current_screen, ImpactorScreen::Onboarding(s) if s.is_animating());
        let pulse_subscription = if pulse_active {
            subscriptions::auth_pulse_subscription()
        } else {
            Subscription::none()
        };

        let has_live_device = self.devices.iter().any(|d| !d.is_mac);
        let anim_active = self.main_window.is_some()
            && (self.transition_anim.is_animating(self.now)
                || has_live_device
                || matches!(&self.current_screen, ImpactorScreen::Sources(s) if s.is_busy())
                || matches!(&self.current_screen, ImpactorScreen::Settings(s) if s.is_busy())
                || matches!(&self.current_screen, ImpactorScreen::Main(s) if s.is_animating(self.now))
                || matches!(&self.current_screen, ImpactorScreen::Progress(p) if p.is_installing)
                || matches!(&self.current_screen, ImpactorScreen::Queue if self.queue.as_ref().is_some_and(|q| q.is_running()))
                || self
                    .background_install
                    .as_ref()
                    .is_some_and(|p| p.is_installing));
        let anim_subscription = if anim_active {
            subscriptions::anim_tick_subscription()
        } else {
            Subscription::none()
        };

        Subscription::batch(vec![
            activation_subscription,
            device_subscription,
            tray_subscription,
            hover_subscription,
            progress_subscription,
            tray_menu_refresh_subscription,
            certificate_reset_subscription,
            relaunch_subscription,
            close_subscription,
            tab_subscription,
            shortcut_subscription,
            apps_tick_subscription,
            pulse_subscription,
            anim_subscription,
            iced::system::theme_changes().map(Message::SystemThemeChanged),
        ])
    }

    pub fn view(&self, window_id: window::Id) -> Element<'_, Message> {
        let base: Element<'_, Message> =
            if matches!(self.current_screen, ImpactorScreen::Onboarding(_)) {
                // Onboarding keeps its full-window layout without the sidebar; the
                // spacer keeps its content below the macOS traffic lights.
                let screen_content = self.view_current_screen();
                container(
                    column!(container(text("")).width(Fill).height(28.0), screen_content,)
                        .spacing(appearance::THEME_PADDING),
                )
                .padding(iced::Padding {
                    top: WINDOW_TOP_PADDING,
                    ..iced::Padding::new(appearance::THEME_PADDING)
                })
                .into()
            } else {
                let sidebar = self.view_sidebar();

                // The banner sits inset at the top of the content area, aligned with page padding.
                let mut content_children = Vec::new();
                let trans_t = self.transition_anim.interpolate(0.0, 1.0, self.now);
                let transitioning = self.transition_anim.is_animating(self.now);
                if transitioning {
                    content_children.push(
                        container(
                            iced::widget::progress_bar(0.0..=1.0, trans_t)
                                .style(appearance::s_progress_bar)
                                .girth(2.0),
                        )
                        .width(Fill)
                        .into(),
                    );
                }
                if let Some(banner) = &self.banner {
                    content_children.push(
                        container(components::banner_view(banner, Message::DismissBanner))
                            .width(Fill)
                            .padding(iced::Padding {
                                top: appearance::SPACE_M,
                                right: appearance::SPACE_XL,
                                bottom: 0.0,
                                left: appearance::SPACE_XL,
                            })
                            .into(),
                    );
                }
                let slide_top = if transitioning {
                    (1.0 - trans_t) * 14.0
                } else {
                    0.0
                };
                content_children.push(
                    container(self.view_current_screen())
                        .width(Fill)
                        .height(Fill)
                        .padding(iced::Padding {
                            top: slide_top,
                            ..iced::Padding::ZERO
                        })
                        .into(),
                );

                let content = container(column(content_children).spacing(appearance::SPACE_XS))
                    .width(Fill)
                    .height(Fill);

                let sidebar_rule = iced::widget::rule::vertical(1).style(|theme: &Theme| {
                    iced::widget::rule::Style {
                        color: appearance::border_color(theme),
                        radius: 0.0.into(),
                        fill_mode: iced::widget::rule::FillMode::Full,
                        snap: true,
                    }
                });

                row![sidebar, sidebar_rule, content]
                    .width(Fill)
                    .height(Fill)
                    .into()
            };

        // The transparent titlebar keeps native dragging but loses
        // double-click-to-zoom, so a strip over the titlebar area restores it.
        #[cfg(target_os = "macos")]
        let base: Element<'_, Message> = stack![
            base,
            iced::widget::mouse_area(container(text("")).width(Fill).height(SIDEBAR_TOP_INSET))
                .on_double_click(Message::ToggleMaximize(window_id)),
        ]
        .width(Fill)
        .height(Fill)
        .into();
        #[cfg(not(target_os = "macos"))]
        let _ = window_id;

        // Overlay priority: certificate reset dialog on top, then pending_confirm, then browser auth / login sheet.
        let mut overlays: Vec<Element<'_, Message>> = Vec::new();
        if let Some(form) = &self.login_sheet {
            overlays.push(components::modal(
                form.view(Some(t!("cancel").to_string()))
                    .map(Message::Login),
            ));
        }
        if let Some(overlay) = &self.browser_auth_overlay {
            overlays.push(self.view_browser_auth_overlay(overlay));
        }
        if let Some(pending) = &self.pending_confirm {
            overlays.push(self.view_pending_confirm(pending));
        }
        if self.certificate_reset_queue.front().is_some() {
            overlays.push(self.view_certificate_reset_prompt());
        }

        if overlays.is_empty() {
            base
        } else {
            let mut all = vec![base];
            all.extend(overlays);
            stack(all).into()
        }
    }

    fn view_current_screen(&self) -> Element<'_, Message> {
        let layout = appearance::LayoutMode::from_width(self.window_width);
        let elapsed = self.now.saturating_duration_since(self.anim_start).as_secs_f32();
        let spin_angle = elapsed * 6.0;
        let pulse_phase = elapsed * 2.6;
        match &self.current_screen {
            ImpactorScreen::Main(screen) => screen
                .view(self.now, layout, self.window_height, pulse_phase)
                .map(Message::MainScreen),
            ImpactorScreen::Utilities(screen) => {
                screen.view(layout, spin_angle).map(Message::UtilitiesScreen)
            }
            ImpactorScreen::Sources(screen) => screen
                .view(layout, spin_angle, pulse_phase)
                .map(Message::SourcesScreen),
            ImpactorScreen::Queue => match &self.queue {
                Some(queue) => {
                    let devices = self.connected_devices();
                    let labels = ktool_utils::device_labels(&devices.iter().collect::<Vec<_>>());
                    let udids = devices.into_iter().map(|d| d.udid);
                    queue
                        .view(labels.into_iter().zip(udids).collect(), spin_angle)
                        .map(Message::QueueScreen)
                }
                None => column![].into(),
            },
            ImpactorScreen::Apps(screen) => {
                let connected_udids: Vec<String> =
                    self.devices.iter().map(|d| d.udid.clone()).collect();
                screen
                    .view(self.account_store.as_ref(), &connected_udids)
                    .map(Message::AppsScreen)
            }
            ImpactorScreen::Settings(screen) => screen
                .view(
                    &self.account_store,
                    &self.selected_locale,
                    self.theme_pref,
                    self.exporting_p12,
                    &self.updates,
                    layout,
                    spin_angle,
                )
                .map(Message::SettingsScreen),
            ImpactorScreen::Installer(screen) => {
                let device = self.installer_device(screen);
                screen
                    .view(
                        device.is_some(),
                        device.map(|d| d.name.clone()),
                        self.connected_devices().len() > 1,
                        self.account_store.as_ref(),
                        layout,
                    )
                    .map(Message::InstallerScreen)
            }
            ImpactorScreen::Progress(screen) => {
                screen.view(spin_angle).map(Message::ProgressScreen)
            }
            ImpactorScreen::Onboarding(screen) => screen
                .view(self.selected_device.as_ref())
                .map(Message::OnboardingScreen),
        }
    }

    fn view_sidebar(&self) -> Element<'_, Message> {
        let nav_msg = |screen: ImpactorScreenType| Some(Message::NavigateToScreen(screen));
        let mod_key = appearance::mod_key_label();

        let running_percent = match (&self.background_install, &self.queue) {
            (Some(p), _) if p.is_installing => Some(p.percent()),
            (_, Some(queue)) if queue.is_running() => Some(queue.percent()),
            _ => None,
        };
        let install_badge = running_percent.map(|p| format!("{}%", p.clamp(0, 100)));
        let install_label = t!("nav_install").to_string();

        // The install flow (installer and progress screens) counts as "Install".
        let install_selected = matches!(
            self.current_screen,
            ImpactorScreen::Main(_)
                | ImpactorScreen::Queue
                | ImpactorScreen::Installer(_)
                | ImpactorScreen::Progress(_)
        );
        let sources_selected = matches!(self.current_screen, ImpactorScreen::Sources(_));
        let apps_selected = matches!(self.current_screen, ImpactorScreen::Apps(_));
        let devices_selected = matches!(self.current_screen, ImpactorScreen::Utilities(_));
        let settings_selected = matches!(self.current_screen, ImpactorScreen::Settings(_));

        let layout = appearance::LayoutMode::from_width(self.window_width);
        let nav = column![
            components::nav_item_with_hint(
                appearance::Icon::Download,
                install_label,
                install_selected,
                install_badge,
                Some(format!("{mod_key} 1")),
                nav_msg(ImpactorScreenType::Main),
            ),
            components::nav_item_with_hint(
                appearance::Icon::Store,
                "Apps Store".to_string(),
                sources_selected,
                None,
                Some(format!("{mod_key} 2")),
                nav_msg(ImpactorScreenType::Sources),
            ),
            components::nav_item_with_hint(
                appearance::Icon::Grid,
                t!("nav_my_apps").to_string(),
                apps_selected,
                self.account_store.as_ref().and_then(|store| {
                    let count = apps::attention_count(store, chrono::Utc::now());
                    if count > 0 {
                        Some(count.to_string())
                    } else {
                        None
                    }
                }),
                Some(format!("{mod_key} 3")),
                nav_msg(ImpactorScreenType::Apps),
            ),
            components::nav_item_with_hint(
                appearance::Icon::Wrench,
                "Device Tools".to_string(),
                devices_selected,
                None,
                Some(format!("{mod_key} 4")),
                nav_msg(ImpactorScreenType::Utilities),
            ),
            components::nav_item_with_hint(
                appearance::Icon::Settings,
                t!("nav_settings").to_string(),
                settings_selected,
                matches!(
                    self.updates,
                    UpdateStatus::Available(_) | UpdateStatus::Ready(_)
                )
                .then(|| "1".to_string()),
                Some(format!("{mod_key} 5")),
                nav_msg(ImpactorScreenType::Settings),
            ),
        ]
        .spacing(appearance::SPACE_XS);

        let labeled_devices = self.labeled_devices();
        let selected_device_name = self.selected_device.as_ref().and_then(|selected| {
            labeled_devices
                .iter()
                .find(|(_, device)| device.device_id == selected.device_id)
                .map(|(label, _)| label.clone())
        });
        let device_names: Vec<String> =
            labeled_devices.into_iter().map(|(label, _)| label).collect();
        let has_devices = !device_names.is_empty();
        let elapsed = self.now.saturating_duration_since(self.anim_start).as_secs_f32();
        let device_picker: Element<'_, Message> = if !has_devices {
            container(
                row![
                    appearance::live_dot(10.0, 0.0, false),
                    text("No device")
                        .size(appearance::FONT_CAPTION)
                        .style(|t: &Theme| text::Style {
                            color: Some(appearance::muted_text(t)),
                        }),
                ]
                .spacing(appearance::SPACE_S)
                .align_y(iced::Alignment::Center),
            )
            .width(Fill)
            .padding([appearance::SPACE_S, appearance::SPACE_M])
            .style(|t: &Theme| container::Style {
                background: Some(iced::Background::Color(appearance::raised(t, 0.03))),
                border: iced::Border {
                    width: 1.0,
                    color: appearance::border_color(t),
                    radius: appearance::RADIUS_M.into(),
                },
                ..Default::default()
            })
            .into()
        } else {
            let placeholder_str = selected_device_name
                .clone()
                .unwrap_or_else(|| t!("topbar_no_device").to_string());
            column![
                row![
                    appearance::live_dot(10.0, elapsed * 2.6, true),
                    text("Connected")
                        .size(11.0)
                        .style(|t: &Theme| text::Style {
                            color: Some(t.palette().success),
                        }),
                ]
                .spacing(appearance::SPACE_XS)
                .align_y(iced::Alignment::Center),
                pick_list(
                    device_names,
                    selected_device_name,
                    Message::ComboBoxSelected,
                )
                .style(appearance::s_pick_list)
                .placeholder(placeholder_str)
                .width(Fill),
            ]
            .spacing(appearance::SPACE_XS)
            .into()
        };

        let account_email = self
            .account_store
            .as_ref()
            .and_then(|s| s.selected_account())
            .map(|a| a.email().clone());
        let has_cert = self
            .account_store
            .as_ref()
            .is_some_and(|s| s.selected_cert().is_some());
        let has_asc = self
            .account_store
            .as_ref()
            .is_some_and(|s| s.selected_asc_key().is_some());
        let open_signing = Message::NavigateToSettingsTab(settings::SettingsTab::Signing);
        let account_row: Element<'_, Message> = if let Some(email) = account_email {
            iced::widget::button(
                row![
                    appearance::svg_icon_themed(
                        appearance::Icon::User,
                        14.0,
                        |t: &Theme| t.palette().success,
                    ),
                    container(
                        sensitive_text::sensitive_text(email, sensitive_text::Mask::Email)
                            .size(appearance::FONT_CAPTION)
                            .no_wrap()
                            .style(|theme: &Theme| text::Style {
                                color: Some(theme.palette().success),
                            }),
                    )
                    .width(Fill)
                    .clip(true),
                    appearance::svg_icon_themed(
                        appearance::Icon::ChevronRight,
                        12.0,
                        appearance::muted_text,
                    ),
                ]
                .spacing(appearance::SPACE_XS + 2.0)
                .align_y(iced::Alignment::Center),
            )
            .on_press(open_signing)
            .padding([appearance::SPACE_S, appearance::SPACE_M])
            .width(Fill)
            .style(appearance::s_button)
            .into()
        } else if has_cert || has_asc {
            let (icon, label) = if has_cert {
                (appearance::Icon::ShieldCheck, "Certificate (Optional)")
            } else {
                (appearance::Icon::Key, "ASC API (Optional)")
            };
            iced::widget::button(
                row![
                    appearance::svg_icon_themed(icon, 14.0, appearance::muted_text),
                    text(label)
                        .size(appearance::FONT_CAPTION)
                        .width(Fill)
                        .style(|theme: &Theme| text::Style {
                            color: Some(appearance::muted_text(theme)),
                        }),
                    appearance::svg_icon_themed(
                        appearance::Icon::ChevronRight,
                        12.0,
                        appearance::muted_text,
                    ),
                ]
                .spacing(appearance::SPACE_XS + 2.0)
                .align_y(iced::Alignment::Center),
            )
            .on_press(open_signing)
            .padding([appearance::SPACE_S, appearance::SPACE_M])
            .width(Fill)
            .style(appearance::s_button)
            .into()
        } else {
            iced::widget::button(
                row![
                    appearance::svg_icon_themed(
                        appearance::Icon::User,
                        13.0,
                        appearance::primary_text,
                    ),
                    text("Sign in with Apple ID")
                        .size(appearance::FONT_CAPTION)
                        .style(|t: &Theme| text::Style {
                            color: Some(appearance::primary_text(t)),
                        }),
                ]
                .spacing(appearance::SPACE_XS + 2.0)
                .align_y(iced::Alignment::Center),
            )
            .on_press(open_signing)
            .padding([appearance::SPACE_S, appearance::SPACE_M])
            .width(Fill)
            .style(appearance::s_button)
            .into()
        };

        let brand_header = row![
            appearance::app_logo_el(30.0),
            column![
                text("kTool")
                    .font(appearance::bold_font())
                    .size(appearance::FONT_SUBHEAD),
                text("IPA Installer")
                    .size(11.0)
                    .style(|t: &Theme| text::Style {
                        color: Some(appearance::muted_text(t)),
                    }),
            ]
            .spacing(1),
        ]
        .spacing(appearance::SPACE_S)
        .align_y(iced::Alignment::Center)
        .padding(iced::Padding::ZERO.horizontal(appearance::SPACE_XS));

        let content = column![
            brand_header,
            components::divider(),
            nav,
            // Spacer pushes the device picker and account row to the bottom.
            container(text("")).width(Fill).height(Fill),
            device_picker,
            account_row,
        ]
        .spacing(appearance::SPACE_M)
        .padding(iced::Padding {
            top: SIDEBAR_TOP_INSET,
            ..iced::Padding::new(appearance::SPACE_M)
        });

        container(content)
            .width(layout.sidebar_width())
            .height(Fill)
            .style(|theme: &Theme| container::Style {
                background: Some(iced::Background::Color(appearance::surface_sidebar(theme))),
                border: iced::Border {
                    width: 0.0,
                    color: appearance::border_color(theme),
                    radius: 0.0.into(),
                },
                ..Default::default()
            })
            .into()
    }

    fn view_browser_auth_overlay<'a>(
        &'a self,
        overlay: &'a BrowserAuthOverlay,
    ) -> Element<'a, Message> {
        let elapsed = format!("{:.1}s", overlay.started_at.elapsed().as_secs_f32());
        components::modal(components::browser_auth_card(
            overlay.connected,
            &overlay.status,
            overlay.stage,
            overlay.url.as_deref(),
            overlay.error.as_deref(),
            elapsed,
            overlay.pulse_tick,
            Message::CancelBrowserAuth,
            Message::ReopenBrowserAuth,
        ))
    }

    fn view_certificate_reset_prompt(&self) -> Element<'_, Message> {
        let Some(request) = self.certificate_reset_queue.front() else {
            return container(text("")).into();
        };

        components::confirm_dialog(
            t!("certificate_reset_required").to_string(),
            request.message.clone(),
            t!("certificate_reset_continue").to_string(),
            Message::CancelCertificateReset,
            Message::ConfirmCertificateReset,
            true,
        )
    }

    fn view_pending_confirm(&self, pending: &PendingConfirm) -> Element<'_, Message> {
        match pending {
            PendingConfirm::RemoveAccount(email) => {
                let mut body = t!("confirm_remove_account_body", email = email.clone()).to_string();
                let is_last = self
                    .account_store
                    .as_ref()
                    .map(|s| s.accounts().len() <= 1)
                    .unwrap_or(false);
                if is_last {
                    body.push_str(t!("confirm_remove_last_account").as_ref());
                }
                components::confirm_dialog(
                    t!("confirm_remove_account_title").to_string(),
                    body,
                    t!("confirm_remove").to_string(),
                    Message::CancelPending,
                    Message::ConfirmPending,
                    true,
                )
            }
            PendingConfirm::RemoveAsset { removal, .. } => {
                use crate::signing_assets::Removal;
                let (title, body, action) = match removal {
                    Removal::AppId { identifier, .. } => (
                        t!("confirm_delete_app_id_title"),
                        t!("confirm_delete_app_id_body", id = identifier.clone()),
                        t!("assets_delete"),
                    ),
                    Removal::Certificate { name, .. } => (
                        t!("confirm_revoke_title"),
                        t!("confirm_revoke_body", name = name.clone()),
                        t!("assets_revoke"),
                    ),
                };
                components::confirm_dialog(
                    title.to_string(),
                    body.to_string(),
                    action.to_string(),
                    Message::CancelPending,
                    Message::ConfirmPending,
                    true,
                )
            }
            PendingConfirm::UninstallApp { device, app } => components::confirm_dialog(
                t!("confirm_uninstall_title").to_string(),
                t!(
                    "confirm_uninstall_body",
                    name = app.name.clone(),
                    device = device.name.clone()
                )
                .to_string(),
                t!("device_apps_uninstall").to_string(),
                Message::CancelPending,
                Message::ConfirmPending,
                true,
            ),
            PendingConfirm::ResetAnisette => components::confirm_dialog(
                t!("confirm_reset_anisette_title").to_string(),
                t!("confirm_reset_anisette_body").to_string(),
                t!("confirm_reset").to_string(),
                Message::CancelPending,
                Message::ConfirmPending,
                true,
            ),
            PendingConfirm::ForgetApp { .. } => components::confirm_dialog(
                t!("confirm_forget_app_title").to_string(),
                t!("confirm_forget_app_body").to_string(),
                t!("confirm_forget").to_string(),
                Message::CancelPending,
                Message::ConfirmPending,
                true,
            ),
            PendingConfirm::RemoveSource { name, .. } => components::confirm_dialog(
                "Remove Source".to_string(),
                format!("Remove '{name}' from your Apps Store sources? You can re-add it or restore defaults anytime."),
                t!("options_remove").to_string(),
                Message::CancelPending,
                Message::ConfirmPending,
                true,
            ),
        }
    }

    fn trigger_transition(&mut self) {
        let now = std::time::Instant::now();
        self.now = now;
        self.transition_anim = iced::Animation::new(false)
            .duration(std::time::Duration::from_millis(240))
            .easing(iced::animation::Easing::EaseOutCubic)
            .go(true, now);
    }

    fn navigate_to_screen(&mut self, screen_type: ImpactorScreenType) {
        self.finish_queue_edit();
        if let ImpactorScreen::Main(screen) = &mut self.current_screen {
            screen.loaded.drain(..).for_each(|p| p.remove_package_stage());
        }
        // Cache Apps Store state across tab switches so search, filters, and repos persist.
        if screen_type != ImpactorScreenType::Sources
            && matches!(self.current_screen, ImpactorScreen::Sources(_))
        {
            let placeholder =
                ImpactorScreen::Main(install::GeneralScreen::new());
            if let ImpactorScreen::Sources(mut store_screen) =
                std::mem::replace(&mut self.current_screen, placeholder)
            {
                let _ = store_screen.close_details_if_open();
                self.cached_store = Some(store_screen);
            }
        }
        let leaving_flow = matches!(
            screen_type,
            ImpactorScreenType::Sources
                | ImpactorScreenType::Apps
                | ImpactorScreenType::Utilities
                | ImpactorScreenType::Settings
        );
        if leaving_flow
            && matches!(&self.current_screen, ImpactorScreen::Progress(p) if p.is_installing)
        {
            let placeholder =
                ImpactorScreen::Apps(apps::AppsScreen::new(self.account_store.as_ref()));
            if let ImpactorScreen::Progress(p) =
                std::mem::replace(&mut self.current_screen, placeholder)
            {
                self.background_install = Some(p);
            }
        }

        if screen_type == ImpactorScreenType::Main {
            // Already looking at the running install: nothing to do.
            if matches!(&self.current_screen, ImpactorScreen::Progress(p) if p.is_installing) {
                return;
            }
            if let Some(p) = self.background_install.take() {
                self.current_screen = ImpactorScreen::Progress(p);
                return;
            }
        }

        // Leaving the install flow through the sidebar nav abandons the staged package,
        // unless an install still uses it (or its Retry may).
        if self.background_install.is_none()
            && matches!(
                screen_type,
                ImpactorScreenType::Main
                    | ImpactorScreenType::Sources
                    | ImpactorScreenType::Apps
                    | ImpactorScreenType::Utilities
                    | ImpactorScreenType::Settings
            )
        {
            if let ImpactorScreen::Installer(installer) = &self.current_screen {
                Self::cleanup_package_stage(installer);
            }
            if let Some(installer) = self.installer_screen.take() {
                Self::cleanup_package_stage(&installer);
            }
        }

        match screen_type {
            ImpactorScreenType::Main if self.queue.is_some() => {
                self.current_screen = ImpactorScreen::Queue;
            }
            ImpactorScreenType::Main => {
                self.current_screen = ImpactorScreen::Main(install::GeneralScreen::new());
            }
            ImpactorScreenType::Sources => {
                // Populated with fetch task in NavigateToScreen handler.
            }
            ImpactorScreenType::Apps => {
                // Reload from disk: the daemon may have updated accounts.json.
                self.account_store = Some(Self::init_account_store_sync());
                self.current_screen =
                    ImpactorScreen::Apps(apps::AppsScreen::new(self.account_store.as_ref()));
            }
            ImpactorScreenType::Utilities => {
                self.current_screen = ImpactorScreen::Utilities(devices::UtilitiesScreen::new(
                    self.selected_device.clone(),
                ));
            }
            ImpactorScreenType::Settings => {
                self.current_screen = ImpactorScreen::Settings(settings::SettingsScreen::new());
            }
            ImpactorScreenType::Progress => {
                // Progress screen is normally created by start_installation_task with a
                // proper context. This path is only reachable via the unused NextScreen
                // message, so use a placeholder context.
                self.current_screen = ImpactorScreen::Progress(progress::ProgressScreen::new(
                    progress::ProgressContext {
                        app_name: String::new(),
                        device_name: None,
                        export: false,
                        apple_id_signing: false,
                        re_signs: false,
                        auto_refresh: false,
                    },
                ));
            }
            _ => {}
        }
    }

    /// The device an install goes to: the one with the app when updating it.
    fn installer_device(&self, installer: &package::PackageScreen) -> Option<&Device> {
        match &installer.update_target {
            Some(target) => self.best_connection(&target.udid),
            None => self.selected_device.as_ref(),
        }
    }

    fn installer_account<'a>(
        store: &'a Option<AccountStore>,
        installer: &package::PackageScreen,
    ) -> Option<&'a ktool_store::GsaAccount> {
        let store = store.as_ref()?;
        match &installer.update_target {
            Some(target) => store.get_account(&target.account),
            None => store.selected_account(),
        }
    }

    /// Shows a package's options, starting from those it was last installed with.
    fn open_installer(&mut self, package: ktool_utils::Package) {
        self.current_screen = ImpactorScreen::Installer(Self::package_screen(package));
    }

    /// Chooses the default signing method with Apple ID as the first priority,
    /// falling back to optional `.p12` certificates, `.p8` API keys, or Ad-Hoc.
    fn default_signer_mode(store: &AccountStore) -> ktool_utils::SignerMode {
        use ktool_utils::SignerMode;
        if store.selected_account().is_some() {
            SignerMode::Pem
        } else if store.selected_cert().is_some() {
            SignerMode::Certificate
        } else if store.selected_asc_key().is_some() {
            SignerMode::AppStoreConnect
        } else {
            SignerMode::Adhoc
        }
    }

    fn mode_is_ready(store: &AccountStore, mode: ktool_utils::SignerMode) -> bool {
        use ktool_utils::SignerMode;
        match mode {
            SignerMode::Certificate => store.selected_cert().is_some(),
            SignerMode::AppStoreConnect => store.selected_asc_key().is_some(),
            SignerMode::Pem => store.selected_account().is_some(),
            SignerMode::Adhoc | SignerMode::None => true,
        }
    }

    fn package_screen(package: ktool_utils::Package) -> package::PackageScreen {
        let store = Self::init_account_store_sync();
        let mut options = SignerOptions::default();
        package.load_into_signer_options(&mut options);
        let preferred_mode = Self::default_signer_mode(&store);
        options.mode = preferred_mode;
        let preset = package
            .get_bundle_identifier()
            .and_then(|id| store.preset(&id).cloned());
        let mut installer = package::PackageScreen::new(Some(package), options);
        if let Some(preset) = preset {
            installer.restore_options(&preset);
            // If the saved preset relied on a removed/unconfigured credential (e.g. Apple ID
            // after switching to an imported .p12 certificate), fall back to the active method.
            if !Self::mode_is_ready(&store, installer.options.mode) {
                installer.options.mode = preferred_mode;
            }
        }
        installer
    }

    fn install_running(&self) -> bool {
        matches!(&self.current_screen, ImpactorScreen::Progress(p) if p.is_installing)
            || self
                .background_install
                .as_ref()
                .is_some_and(|p| p.is_installing)
            || self.queue.as_ref().is_some_and(|q| q.is_running())
    }

    /// One entry per device, however it is connected.
    fn connected_devices(&self) -> Vec<Device> {
        let mut udids: Vec<&str> = Vec::new();
        for device in self.devices.iter().filter(|d| !d.is_mac) {
            if !udids.contains(&device.udid.as_str()) {
                udids.push(&device.udid);
            }
        }
        udids
            .into_iter()
            .filter_map(|udid| self.best_connection(udid).cloned())
            .collect()
    }

    fn open_queue(&mut self, packages: Vec<ktool_utils::Package>, errors: Vec<String>) {
        let items = packages.into_iter().map(Self::package_screen).collect();
        self.add_to_queue(items, errors);
        self.current_screen = ImpactorScreen::Queue;
    }

    fn add_to_queue(&mut self, items: Vec<package::PackageScreen>, errors: Vec<String>) {
        match &mut self.queue {
            Some(queue) if !queue.has_started() => queue.add_items(items, errors),
            _ => {
                let device = self.selected_device.as_ref();
                let queue = queue::QueueScreen::new(items, errors, device);
                let finished = self.queue.replace(queue);
                for item in finished.into_iter().flat_map(|q| q.into_items()) {
                    Self::cleanup_package_stage(&item);
                }
            }
        }
    }

    /// Makes room for a new install; a finished queue would otherwise stay on screen.
    fn discard_finished_queue(&mut self) {
        let finished = self
            .queue
            .take_if(|queue| queue.has_started() && !queue.is_running());
        for item in finished.into_iter().flat_map(|q| q.into_items()) {
            Self::cleanup_package_stage(&item);
        }
    }

    /// Returns the app whose options are on screen to the queue it came from.
    fn finish_queue_edit(&mut self) {
        let is_editing = matches!(&self.current_screen, ImpactorScreen::Installer(i) if i.in_queue);
        if !is_editing {
            return;
        }
        let screen = std::mem::replace(&mut self.current_screen, ImpactorScreen::Queue);
        if let (ImpactorScreen::Installer(mut item), Some(queue)) = (screen, &mut self.queue) {
            item.in_queue = false;
            queue.put_back(item);
        }
    }

    fn start_queue(&mut self) -> Task<Message> {
        if self.install_running() {
            return Task::done(Message::ShowBanner(components::Banner::info(
                t!("install_busy").to_string(),
            )));
        }
        let devices = self.connected_devices();
        let account = self
            .account_store
            .as_ref()
            .and_then(|s| s.selected_account().cloned());
        let Some(queue) = &mut self.queue else {
            return Task::none();
        };
        let missing_cert = queue
            .items()
            .iter()
            .any(|item| item.options.mode == ktool_utils::SignerMode::Certificate)
            && self
                .account_store
                .as_ref()
                .and_then(|s| s.selected_cert())
                .is_none();
        if missing_cert {
            return Task::done(Message::ShowBanner(components::Banner::error(
                "No .p12 certificate selected for queued app(s). Import one in Settings.".to_string(),
            )));
        }
        let missing_asc = queue
            .items()
            .iter()
            .any(|item| item.options.mode == ktool_utils::SignerMode::AppStoreConnect)
            && self
                .account_store
                .as_ref()
                .and_then(|s| s.selected_asc_key())
                .is_none();
        if missing_asc {
            return Task::done(Message::ShowBanner(components::Banner::error(
                "No App Store Connect .p8 key selected for queued app(s). Add one in Settings.".to_string(),
            )));
        }
        let needs_account = queue
            .items()
            .iter()
            .any(|item| item.options.mode == ktool_utils::SignerMode::Pem);
        if needs_account && account.is_none() {
            self.login_sheet = Some(login::LoginForm::new());
            return Task::none();
        }

        let mut store = Self::init_account_store_sync();
        for item in queue.items() {
            Self::save_preset(&mut store, item);
        }
        self.account_store = Some(store);
        queue
            .start(&devices, account.as_ref())
            .map(Message::QueueScreen)
    }

    fn save_preset(store: &mut AccountStore, installer: &package::PackageScreen) {
        let package = installer.selected_package.as_ref();
        if let Some(bundle_id) = package.and_then(|p| p.get_bundle_identifier())
            && let Err(e) = store.set_preset_sync(&bundle_id, installer.options_to_save())
        {
            log::error!("Failed to remember the options of {bundle_id}: {e}");
        }
    }

    fn cleanup_package_stage(installer: &package::PackageScreen) {
        if !ktool_utils::delete_after_finished() {
            return;
        }
        if let Some(package) = installer.selected_package.clone() {
            package.remove_package_stage();
        }
    }

    fn start_installation_task(&mut self) -> Task<Message> {
        if let ImpactorScreen::Installer(installer) = &self.current_screen {
            let Some(package) = installer.selected_package.clone() else {
                return Task::none();
            };

            let device = self.installer_device(installer).cloned();
            let options = installer.options.clone();
            let account = Self::installer_account(&self.account_store, installer).cloned();

            // An update belongs to one installed app; it says nothing about new installs.
            if installer.update_target.is_none() {
                let mut store = Self::init_account_store_sync();
                Self::save_preset(&mut store, installer);
                self.account_store = Some(store);
            }

            use ktool_utils::{SignerInstallMode, SignerMode};
            let ctx = progress::ProgressContext {
                app_name: package.get_name().unwrap_or_else(|| "App".to_string()),
                device_name: device.as_ref().map(|d| d.name.clone()),
                export: matches!(options.install_mode, SignerInstallMode::Export),
                apple_id_signing: matches!(options.mode, SignerMode::Pem),
                re_signs: !matches!(options.mode, SignerMode::None),
                auto_refresh: options.refresh,
            };

            let (tx, rx) = std::sync::mpsc::channel();
            let progress_rx = std::sync::Arc::new(std::sync::Mutex::new(rx));

            let mut progress_screen = progress::ProgressScreen::new(ctx);
            progress_screen.start_installation(progress_rx.clone());

            let previous = std::mem::replace(
                &mut self.current_screen,
                ImpactorScreen::Progress(progress_screen),
            );
            if let ImpactorScreen::Installer(installer) = previous
                && let Some(stale) = self.installer_screen.replace(installer) {
                    Self::cleanup_package_stage(&stale);
                }

            std::thread::spawn(move || {
                let rt = tokio::runtime::Runtime::new().unwrap();
                let tx_error = tx.clone();
                rt.block_on(async move {
                    match subscriptions::run_installation(
                        &package,
                        device.as_ref(),
                        &options,
                        account.as_ref(),
                        &tx,
                    )
                    .await
                    {
                        Ok(outcome) => {
                            let _ = tx.send(subscriptions::InstallEvent::Done(outcome));
                        }
                        Err(e) => {
                            let _ = tx_error.send(subscriptions::InstallEvent::Failed(e));
                        }
                    }
                });
            });

            Task::none()
        } else {
            Task::none()
        }
    }
}
