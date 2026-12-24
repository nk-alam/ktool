use std::collections::HashMap;

use iced::widget::{button, column, container, pick_list, row, text, text_input, toggler};
use iced::{Alignment, Element, Fill, Task, Theme};
use ktool_store::AccountStore;
use rust_i18n::t;

use super::signing_assets::{self, AssetsState};
use crate::appearance::{self, ThemePreference};
use crate::screen::components;
use crate::screen::selectable_text;
use crate::screen::sensitive_text::{Mask, sensitive_text};
use crate::signing_assets::{Removal, SigningAssets};
use crate::updates::Release;

pub const GITHUB_URL: &str = "https://github.com/nk-alam/ktool";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SettingsTab {
    #[default]
    General,
    Signing,
    Sources,
    Troubleshooting,
    About,
}

impl SettingsTab {
    fn label(self) -> &'static str {
        match self {
            Self::General => "General",
            Self::Signing => "Signing",
            Self::Sources => "Sources",
            Self::Troubleshooting => "Diagnostics",
            Self::About => "About",
        }
    }

    fn icon(self) -> appearance::Icon {
        match self {
            Self::General => appearance::Icon::Sliders,
            Self::Signing => appearance::Icon::ShieldCheck,
            Self::Sources => appearance::Icon::Globe,
            Self::Troubleshooting => appearance::Icon::Terminal,
            Self::About => appearance::Icon::Info,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Team {
    pub name: String,
    pub id: String,
}

impl std::fmt::Display for Team {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.name)
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub enum UpdateStatus {
    #[default]
    Unknown,
    Checking,
    UpToDate,
    Available(Release),
    Downloading(Release),
    Ready(Release),
    Installing(Release),
}

#[derive(Debug, Clone)]
pub enum Message {
    SelectTab(SettingsTab),
    // General
    SelectTheme(ThemePreference),
    ToggleAutoStart(bool),
    SelectLocale(Option<String>),
    // Apple ID accounts
    ShowLogin,
    StartBrowserAuth,
    SelectAccount(usize),
    RemoveAccount(usize),
    ExportP12,
    SelectTeam(String, String),
    FetchTeams(String),
    TeamsLoaded(String, Result<Vec<Team>, String>),
    // Offline .p12 + .mobileprovision
    PickCertP12,
    CertP12Picked(Option<std::path::PathBuf>),
    PickCertProvision,
    CertProvisionPicked(Option<std::path::PathBuf>),
    CertPasswordChanged(String),
    AddCertProfile,
    SelectCertProfile(String),
    RemoveCertProfile(String),
    CheckCertStatus(String),
    CertStatusChecked {
        id: String,
        status: String,
        detail: Option<String>,
    },
    // App Store Connect .p8 API key
    PickAscP8,
    AscP8Picked(Option<std::path::PathBuf>),
    AscKeyIdChanged(String),
    AscIssuerIdChanged(String),
    AscLabelChanged(String),
    TestAscKey,
    AscTestResult(Result<usize, String>),
    AddAscKey,
    SelectAscKey(String),
    RemoveAscKey(String),
    // In-app CSR / Key & .cer -> .p12 builder
    ToggleCsrBuilder,
    CsrNameChanged(String),
    CsrEmailChanged(String),
    GenerateCsrAndKey,
    PickCerForP12,
    CerForP12Picked(Option<std::path::PathBuf>),
    PickKeyForP12,
    KeyForP12Picked(Option<std::path::PathBuf>),
    BuildP12PasswordChanged(String),
    BuildP12FromCer,
    BuildP12Finished(Result<Option<std::path::PathBuf>, String>),
    // Dynamic Apps Store sources (multi-source CRUD + live test)
    SourceNameChanged(String),
    SourceUrlChanged(String),
    AddSource,
    ToggleSource(String, bool),
    BeginEditSource(String, String, String),
    EditSourceNameChanged(String),
    EditSourceUrlChanged(String),
    SaveEditSource(String),
    CancelEditSource,
    RemoveSource(String),
    CopySourceUrl(String),
    OpenSourceUrl(String),
    TestSource(String, String),
    SourceTestResult(String, Result<(u64, String, usize), String>),
    TestAllSources(Vec<(String, String)>),
    RestoreDefaultSources,
    OpenAppsStore,
    // Troubleshooting
    ResetAnisetteData,
    SelectAnisetteServer(String),
    TestAnisetteServer,
    AnisetteTestResult(Result<(u64, String), String>),
    OpenDataFolder,
    CopyDataPath,
    ClearIconCache,
    // About & assets
    OpenLink(std::borrow::Cow<'static, str>),
    CheckForUpdates,
    DownloadUpdate(Release),
    InstallUpdate,
    LoadAssets,
    AssetsLoaded(Result<SigningAssets, String>),
    RemoveAsset(Removal),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocaleChoice {
    code: Option<String>,
}

impl LocaleChoice {
    fn system() -> Self {
        Self { code: None }
    }

    fn explicit(code: String) -> Self {
        Self { code: Some(code) }
    }

    fn code(&self) -> Option<&str> {
        self.code.as_deref()
    }
}

impl std::fmt::Display for LocaleChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.code {
            None => write!(f, "{}", rust_i18n::t!("settings_system_language")),
            Some(code) => {
                let name = rust_i18n::t!("_language_name", locale = code);
                write!(f, "{name}")
            }
        }
    }
}

#[derive(Debug)]
pub struct SettingsScreen {
    pub active_tab: SettingsTab,
    teams: HashMap<String, Vec<Team>>,
    teams_errors: HashMap<String, String>,
    loading_teams: Option<String>,
    pub assets: AssetsState,
    anisette_url: String,
    anisette_status: Option<(bool, String)>,
    anisette_testing: bool,
    // Offline .p12 + .mobileprovision draft
    draft_p12_path: Option<std::path::PathBuf>,
    draft_provision_path: Option<std::path::PathBuf>,
    draft_p12_password: String,
    cert_status: Option<(bool, String)>,
    checking_certs: HashMap<String, bool>,
    // App Store Connect .p8 API key draft
    draft_p8_path: Option<std::path::PathBuf>,
    draft_asc_key_id: String,
    draft_asc_issuer_id: String,
    draft_asc_label: String,
    asc_testing: bool,
    asc_status: Option<(bool, String)>,
    // In-app CSR / Key & .cer -> .p12 builder (collapsed by default)
    show_csr_builder: bool,
    csr_common_name: String,
    csr_email: String,
    csr_status: Option<(bool, String)>,
    builder_cer_path: Option<std::path::PathBuf>,
    builder_key_path: Option<std::path::PathBuf>,
    builder_p12_password: String,
    builder_status: Option<(bool, String)>,
    // Dynamic Apps Store sources manager
    draft_source_name: String,
    draft_source_url: String,
    source_status: Option<(bool, String)>,
    editing_source_id: Option<String>,
    edit_source_name: String,
    edit_source_url: String,
    source_tests: HashMap<String, Result<(u64, String, usize), String>>,
    testing_sources: HashMap<String, bool>,
    cache_bytes: u64,
    cache_status: Option<String>,
}

impl SettingsScreen {
    pub fn new() -> Self {
        Self::with_tab(SettingsTab::General)
    }

    pub fn with_tab(active_tab: SettingsTab) -> Self {
        Self {
            active_tab,
            teams: HashMap::new(),
            teams_errors: HashMap::new(),
            loading_teams: None,
            assets: AssetsState::default(),
            anisette_url: crate::defaults::get_anisette_v3_url(),
            anisette_status: None,
            anisette_testing: false,
            draft_p12_path: None,
            draft_provision_path: None,
            draft_p12_password: String::new(),
            cert_status: None,
            checking_certs: HashMap::new(),
            draft_p8_path: None,
            draft_asc_key_id: String::new(),
            draft_asc_issuer_id: String::new(),
            draft_asc_label: String::new(),
            asc_testing: false,
            asc_status: None,
            show_csr_builder: false,
            csr_common_name: "kTool Development".to_string(),
            csr_email: String::new(),
            csr_status: None,
            builder_cer_path: None,
            builder_key_path: None,
            builder_p12_password: String::new(),
            builder_status: None,
            draft_source_name: String::new(),
            draft_source_url: String::new(),
            source_status: None,
            editing_source_id: None,
            edit_source_name: String::new(),
            edit_source_url: String::new(),
            source_tests: HashMap::new(),
            testing_sources: HashMap::new(),
            cache_bytes: crate::icon_cache::cache_size_bytes(),
            cache_status: None,
        }
    }

    pub fn is_busy(&self) -> bool {
        self.anisette_testing
            || self.asc_testing
            || !self.testing_sources.is_empty()
            || !self.checking_certs.is_empty()
    }

    pub fn set_cert_checking(&mut self, id: String, checking: bool) {
        if checking {
            self.checking_certs.insert(id, true);
        } else {
            self.checking_certs.remove(&id);
        }
    }

    pub fn set_cert_check_note(&mut self, is_err: bool, msg: String) {
        self.cert_status = Some((is_err, msg));
    }

    pub fn clear_source_test(&mut self, id: &str) {
        self.source_tests.remove(id);
        self.testing_sources.remove(id);
    }

    pub fn draft_source(&self) -> (&str, &str) {
        (&self.draft_source_name, &self.draft_source_url)
    }

    pub fn clear_draft_source(&mut self, msg: String) {
        self.draft_source_name.clear();
        self.draft_source_url.clear();
        self.source_status = Some((false, msg));
    }

    pub fn set_source_status(&mut self, is_err: bool, msg: String) {
        self.source_status = Some((is_err, msg));
    }

    pub fn edit_source_draft(&self) -> (&str, &str) {
        (&self.edit_source_name, &self.edit_source_url)
    }

    pub fn clear_edit_source(&mut self, msg: String) {
        self.editing_source_id = None;
        self.edit_source_name.clear();
        self.edit_source_url.clear();
        self.source_status = Some((false, msg));
    }

    pub fn cancel_source_edit_if_active(&mut self) -> bool {
        if self.editing_source_id.take().is_some() {
            self.edit_source_name.clear();
            self.edit_source_url.clear();
            true
        } else {
            false
        }
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::SelectTab(tab) => {
                self.active_tab = tab;
                Task::none()
            }
            Message::FetchTeams(ref email) => {
                self.loading_teams = Some(email.clone());
                self.teams_errors.remove(email);
                Task::none()
            }
            Message::TeamsLoaded(email, result) => {
                self.loading_teams = None;
                match result {
                    Ok(teams) => {
                        self.teams.insert(email.clone(), teams);
                        self.teams_errors.remove(&email);
                    }
                    Err(e) => {
                        self.teams_errors.insert(email, e);
                    }
                }
                Task::none()
            }
            Message::SelectTeam(_, _) => {
                self.assets = AssetsState::default();
                Task::none()
            }
            Message::AssetsLoaded(result) => {
                self.assets.finish(result);
                Task::none()
            }
            Message::ResetAnisetteData => {
                self.anisette_status = None;
                Task::none()
            }
            Message::SelectAnisetteServer(url) => {
                if let Err(err) = crate::defaults::set_anisette_v3_url(&url) {
                    self.anisette_status = Some((true, format!("Failed to save server: {err}")));
                } else {
                    self.anisette_url = url;
                    self.anisette_status = Some((
                        false,
                        "Server updated. Next sign-in will provision a fresh identity.".to_string(),
                    ));
                }
                Task::none()
            }
            Message::TestAnisetteServer => {
                self.anisette_testing = true;
                self.anisette_status = Some((false, "Checking server…".to_string()));
                let url = self.anisette_url.clone();
                crate::subscriptions::run_in_background(
                    move || async move {
                        ktool_core::omnisette_probe_anisette(&url)
                            .await
                            .map_err(|e| e.to_string())
                    },
                    Message::AnisetteTestResult,
                )
            }
            Message::AnisetteTestResult(result) => {
                self.anisette_testing = false;
                self.anisette_status = Some(match result {
                    Ok((ms, info)) => (false, format!("Online ({ms} ms) · {info}")),
                    Err(err) => (true, format!("Unavailable: {err}")),
                });
                Task::none()
            }
            Message::OpenDataFolder => {
                let _ = open::that(crate::defaults::get_data_path());
                Task::none()
            }
            Message::CopyDataPath => {
                iced::clipboard::write(crate::defaults::get_data_path().display().to_string())
            }
            Message::ClearIconCache => {
                let removed = crate::icon_cache::clear_cache();
                self.cache_bytes = crate::icon_cache::cache_size_bytes();
                self.cache_status = Some(format!("Cleared {removed} cached icon(s)."));
                Task::none()
            }
            Message::CopySourceUrl(url) => iced::clipboard::write(url),
            Message::OpenSourceUrl(url) => {
                let _ = open::that(url);
                Task::none()
            }
            Message::PickCertP12 => Task::perform(
                async {
                    rfd::AsyncFileDialog::new()
                        .add_filter("PKCS#12 Certificate", &["p12", "pfx"])
                        .pick_file()
                        .await
                        .map(|h| h.path().to_path_buf())
                },
                Message::CertP12Picked,
            ),
            Message::CertP12Picked(path) => {
                self.draft_p12_path = path;
                self.cert_status = None;
                Task::none()
            }
            Message::PickCertProvision => Task::perform(
                async {
                    rfd::AsyncFileDialog::new()
                        .add_filter("Provisioning Profile", &["mobileprovision"])
                        .pick_file()
                        .await
                        .map(|h| h.path().to_path_buf())
                },
                Message::CertProvisionPicked,
            ),
            Message::CertProvisionPicked(path) => {
                self.draft_provision_path = path;
                self.cert_status = None;
                Task::none()
            }
            Message::CertPasswordChanged(pw) => {
                self.draft_p12_password = pw;
                Task::none()
            }
            Message::PickAscP8 => Task::perform(
                async {
                    rfd::AsyncFileDialog::new()
                        .add_filter("App Store Connect Key", &["p8"])
                        .pick_file()
                        .await
                        .map(|h| h.path().to_path_buf())
                },
                Message::AscP8Picked,
            ),
            Message::AscP8Picked(path) => {
                self.draft_p8_path = path;
                self.asc_status = None;
                Task::none()
            }
            Message::AscKeyIdChanged(v) => {
                self.draft_asc_key_id = v;
                Task::none()
            }
            Message::AscIssuerIdChanged(v) => {
                self.draft_asc_issuer_id = v;
                Task::none()
            }
            Message::AscLabelChanged(v) => {
                self.draft_asc_label = v;
                Task::none()
            }
            Message::TestAscKey => {
                let Some(p8_path) = self.draft_p8_path.clone() else {
                    self.asc_status = Some((true, "Choose a .p8 key file first.".to_string()));
                    return Task::none();
                };
                let key_id = self.draft_asc_key_id.clone();
                let issuer_id = self.draft_asc_issuer_id.clone();
                self.asc_testing = true;
                self.asc_status = Some((false, "Verifying key with Apple…".to_string()));
                crate::subscriptions::run_in_background(
                    move || async move {
                        let pem = std::fs::read_to_string(&p8_path)
                            .map_err(|e| format!("Could not read .p8 file: {e}"))?;
                        let client =
                            ktool_core::developer::AppStoreConnectClient::new(key_id, issuer_id, &pem)
                                .map_err(|e| e.to_string())?;
                        let info = client.verify().await.map_err(|e| e.to_string())?;
                        Ok(info.device_count)
                    },
                    Message::AscTestResult,
                )
            }
            Message::AscTestResult(result) => {
                self.asc_testing = false;
                self.asc_status = Some(match result {
                    Ok(count) => (
                        false,
                        format!("Valid API key · {count} registered device(s) on account."),
                    ),
                    Err(e) => (true, e),
                });
                Task::none()
            }
            Message::ToggleCsrBuilder => {
                self.show_csr_builder = !self.show_csr_builder;
                Task::none()
            }
            Message::CsrNameChanged(v) => {
                self.csr_common_name = v;
                Task::none()
            }
            Message::CsrEmailChanged(v) => {
                self.csr_email = v;
                Task::none()
            }
            Message::GenerateCsrAndKey => {
                let name = if self.csr_common_name.trim().is_empty() {
                    "kTool Development"
                } else {
                    self.csr_common_name.trim()
                };
                match ktool_core::CertificateIdentity::generate_csr_and_key(name, &self.csr_email) {
                    Ok((key_pem, csr_pem)) => {
                        let dir = crate::defaults::get_data_path().join("keys").join("csr");
                        if let Err(e) = std::fs::create_dir_all(&dir) {
                            self.csr_status = Some((true, format!("Failed to create folder: {e}")));
                            return Task::none();
                        }
                        let stamp = chrono::Utc::now().format("%Y%m%d_%H%M%S");
                        let key_path = dir.join(format!("ktool_{stamp}.key"));
                        let csr_path = dir.join(format!("ktool_{stamp}.certSigningRequest"));
                        if let Err(e) = ktool_core::write_private(&key_path, key_pem.as_bytes()) {
                            self.csr_status = Some((true, format!("Failed to save private key: {e}")));
                            return Task::none();
                        }
                        if let Err(e) = std::fs::write(&csr_path, csr_pem.as_bytes()) {
                            self.csr_status = Some((true, format!("Failed to save CSR: {e}")));
                            return Task::none();
                        }
                        self.builder_key_path = Some(key_path.clone());
                        self.csr_status = Some((
                            false,
                            format!(
                                "Saved CSR: {}\nPrivate key (0600): {}",
                                csr_path.display(),
                                key_path.display()
                            ),
                        ));
                    }
                    Err(e) => self.csr_status = Some((true, e.to_string())),
                }
                Task::none()
            }
            Message::PickCerForP12 => Task::perform(
                async {
                    rfd::AsyncFileDialog::new()
                        .add_filter("Apple Certificate", &["cer", "crt", "pem", "der"])
                        .pick_file()
                        .await
                        .map(|h| h.path().to_path_buf())
                },
                Message::CerForP12Picked,
            ),
            Message::CerForP12Picked(path) => {
                self.builder_cer_path = path;
                self.builder_status = None;
                Task::none()
            }
            Message::PickKeyForP12 => Task::perform(
                async {
                    rfd::AsyncFileDialog::new()
                        .add_filter("Private Key", &["key", "pem"])
                        .pick_file()
                        .await
                        .map(|h| h.path().to_path_buf())
                },
                Message::KeyForP12Picked,
            ),
            Message::KeyForP12Picked(path) => {
                self.builder_key_path = path;
                self.builder_status = None;
                Task::none()
            }
            Message::BuildP12PasswordChanged(pw) => {
                self.builder_p12_password = pw;
                Task::none()
            }
            Message::BuildP12FromCer => {
                let Some(cer_path) = self.builder_cer_path.clone() else {
                    self.builder_status = Some((true, "Choose an Apple-signed .cer file first.".to_string()));
                    return Task::none();
                };
                let Some(key_path) = self.builder_key_path.clone() else {
                    self.builder_status = Some((true, "Choose (or generate) the matching .key private key first.".to_string()));
                    return Task::none();
                };
                let pw = self.builder_p12_password.clone();
                let label = self.csr_common_name.clone();
                crate::subscriptions::run_in_background(
                    move || async move {
                        let cer = std::fs::read(&cer_path)
                            .map_err(|e| format!("Could not read .cer file: {e}"))?;
                        let key = std::fs::read(&key_path)
                            .map_err(|e| format!("Could not read .key file: {e}"))?;
                        let p12 = ktool_core::CertificateIdentity::create_p12_from_cer_and_key(
                            &cer, &key, &pw, &label,
                        )
                        .map_err(|e| e.to_string())?;
                        let save = rfd::AsyncFileDialog::new()
                            .set_title("Save signing certificate (.p12)")
                            .set_file_name("ktool_certificate.p12")
                            .save_file()
                            .await;
                        if let Some(handle) = save {
                            let path = handle.path().to_path_buf();
                            ktool_core::write_private(&path, &p12)
                                .map_err(|e| format!("Failed to save .p12: {e}"))?;
                            return Ok(Some(path));
                        }
                        Ok(None)
                    },
                    Message::BuildP12Finished,
                )
            }
            Message::BuildP12Finished(result) => {
                match result {
                    Ok(Some(path)) => {
                        self.draft_p12_path = Some(path.clone());
                        self.draft_p12_password = self.builder_p12_password.clone();
                        self.builder_status = Some((
                            false,
                            format!("Built .p12 at {} and loaded in Offline Certificates above.", path.display()),
                        ));
                    }
                    Ok(None) => {}
                    Err(e) => self.builder_status = Some((true, e)),
                }
                Task::none()
            }
            // Sources manager local state
            Message::SourceNameChanged(v) => {
                self.draft_source_name = v;
                self.source_status = None;
                Task::none()
            }
            Message::SourceUrlChanged(v) => {
                self.draft_source_url = v;
                self.source_status = None;
                Task::none()
            }
            Message::BeginEditSource(id, name, url) => {
                self.editing_source_id = Some(id);
                self.edit_source_name = name;
                self.edit_source_url = url;
                Task::none()
            }
            Message::EditSourceNameChanged(v) => {
                self.edit_source_name = v;
                Task::none()
            }
            Message::EditSourceUrlChanged(v) => {
                self.edit_source_url = v;
                Task::none()
            }
            Message::CancelEditSource => {
                self.editing_source_id = None;
                self.edit_source_name.clear();
                self.edit_source_url.clear();
                Task::none()
            }
            Message::TestSource(id, url) => {
                self.testing_sources.insert(id.clone(), true);
                let id_clone = id.clone();
                crate::subscriptions::run_in_background(
                    move || async move { crate::sources::probe(&url).await },
                    move |result| Message::SourceTestResult(id_clone, result),
                )
            }
            Message::SourceTestResult(id, result) => {
                self.testing_sources.remove(&id);
                self.source_tests.insert(id, result);
                Task::none()
            }
            Message::TestAllSources(list) => {
                let tasks: Vec<Task<Message>> = list
                    .into_iter()
                    .map(|(id, url)| {
                        self.testing_sources.insert(id.clone(), true);
                        let id_clone = id.clone();
                        crate::subscriptions::run_in_background(
                            move || async move { crate::sources::probe(&url).await },
                            move |result| Message::SourceTestResult(id_clone, result),
                        )
                    })
                    .collect();
                Task::batch(tasks)
            }
            Message::OpenLink(url) => {
                let _ = open::that(url.as_ref());
                Task::none()
            }
            _ => Task::none(),
        }
    }

    pub fn view<'a>(
        &'a self,
        account_store: &'a Option<AccountStore>,
        selected_locale: &'a Option<String>,
        theme_pref: ThemePreference,
        exporting_p12: bool,
        updates: &'a UpdateStatus,
        layout: appearance::LayoutMode,
        spin_angle: f32,
    ) -> Element<'a, Message> {
        let Some(store) = account_store else {
            return components::page(
                t!("nav_settings").to_string(),
                None,
                Vec::new(),
                text(t!("settings_loading_accounts")).into(),
            );
        };

        let tabs = self.view_tab_bar();
        let tab_body: Element<'a, Message> = match self.active_tab {
            SettingsTab::General => self.view_general_tab(selected_locale, theme_pref, layout),
            SettingsTab::Signing => self.view_signing_tab(store, exporting_p12, spin_angle),
            SettingsTab::Sources => self.view_sources_tab(store, layout, spin_angle),
            SettingsTab::Troubleshooting => self.view_troubleshooting_tab(spin_angle),
            SettingsTab::About => self.view_about_tab(updates),
        };

        components::page_with_max(
            t!("nav_settings").to_string(),
            None,
            Vec::new(),
            column![tabs, tab_body].spacing(appearance::SPACE_L).into(),
            layout.content_max_width(),
        )
    }

    fn view_tab_bar(&self) -> Element<'_, Message> {
        let tabs = [
            SettingsTab::General,
            SettingsTab::Signing,
            SettingsTab::Sources,
            SettingsTab::Troubleshooting,
            SettingsTab::About,
        ];
        let mut bar = row![].spacing(appearance::SPACE_XS);
        for tab in tabs {
            let active = self.active_tab == tab;
            let label_content = row![
                if active {
                    appearance::svg_icon_color(tab.icon(), 14.0, iced::Color::WHITE)
                } else {
                    appearance::svg_icon_themed(tab.icon(), 14.0, appearance::muted_text)
                },
                text(tab.label()).size(appearance::FONT_CAPTION),
            ]
            .spacing(appearance::SPACE_XS + 2.0)
            .align_y(Alignment::Center);
            bar = bar.push(
                button(label_content)
                    .on_press(Message::SelectTab(tab))
                    .padding([appearance::SPACE_S, appearance::SPACE_M])
                    .style(if active {
                        appearance::p_button
                    } else {
                        appearance::ghost_button
                    }),
            );
        }
        container(bar.wrap())
            .padding(appearance::SPACE_XS)
            .style(|t: &Theme| container::Style {
                background: Some(iced::Background::Color(appearance::surface_card(t))),
                border: iced::Border {
                    width: 1.0,
                    color: appearance::border_color(t),
                    radius: appearance::RADIUS_L.into(),
                },
                ..Default::default()
            })
            .into()
    }

    fn view_general_tab<'a>(
        &'a self,
        selected_locale: &'a Option<String>,
        theme_pref: ThemePreference,
        layout: appearance::LayoutMode,
    ) -> Element<'a, Message> {
        let auto_start_enabled = crate::startup::auto_start_enabled();
        let m = appearance::mod_key_label();

        let theme_cards: Element<'a, Message> = if matches!(layout, appearance::LayoutMode::Compact)
        {
            column![
                theme_option_card(
                    appearance::Icon::Monitor,
                    "System",
                    theme_pref == ThemePreference::System,
                    ThemePreference::System,
                ),
                theme_option_card(
                    appearance::Icon::Moon,
                    "Dark",
                    theme_pref == ThemePreference::Dark,
                    ThemePreference::Dark,
                ),
                theme_option_card(
                    appearance::Icon::Sun,
                    "Light",
                    theme_pref == ThemePreference::Light,
                    ThemePreference::Light,
                ),
            ]
            .spacing(appearance::SPACE_S)
            .into()
        } else {
            row![
                theme_option_card(
                    appearance::Icon::Monitor,
                    "System",
                    theme_pref == ThemePreference::System,
                    ThemePreference::System,
                ),
                theme_option_card(
                    appearance::Icon::Moon,
                    "Dark",
                    theme_pref == ThemePreference::Dark,
                    ThemePreference::Dark,
                ),
                theme_option_card(
                    appearance::Icon::Sun,
                    "Light",
                    theme_pref == ThemePreference::Light,
                    ThemePreference::Light,
                ),
            ]
            .spacing(appearance::SPACE_S)
            .width(Fill)
            .into()
        };

        let appearance_row = container(
            column![
                text("Appearance")
                    .font(appearance::bold_font())
                    .size(appearance::FONT_BODY),
                theme_cards,
            ]
            .spacing(appearance::SPACE_S),
        )
        .padding(iced::Padding {
            bottom: appearance::SPACE_XS,
            ..iced::Padding::ZERO
        })
        .width(Fill);

        let auto_start_row = components::list_row(
            None,
            t!("settings_launch_on_startup").to_string(),
            Some("Keep running in tray for background refresh.".to_string()),
            Some(
                toggler(auto_start_enabled)
                    .on_toggle(Message::ToggleAutoStart)
                    .size(19.0)
                    .style(appearance::s_toggler)
                    .into(),
            ),
        );

        let language_row = components::list_row(
            None,
            t!("settings_language").to_string(),
            None,
            Some(self.view_language_picker(selected_locale)),
        );

        let shortcuts = components::section(
            "Shortcuts".to_string(),
            components::card(components::list(vec![
                shortcut_row("Install", vec![format!("{m} 1")]),
                shortcut_row("Apps Store", vec![format!("{m} 2")]),
                shortcut_row("My Apps", vec![format!("{m} 3")]),
                shortcut_row("Device Tools", vec![format!("{m} 4")]),
                shortcut_row("Settings", vec![format!("{m} 5"), format!("{m} ,")]),
                shortcut_row("Open Package", vec![format!("{m} O")]),
                shortcut_row("Refresh View", vec![format!("{m} R")]),
            ])),
        );

        column![
            components::section(
                "Preferences".to_string(),
                components::card(components::list(vec![
                    appearance_row.into(),
                    auto_start_row,
                    language_row,
                ])),
            ),
            shortcuts,
        ]
        .spacing(appearance::SPACE_L)
        .into()
    }

    fn view_signing_tab<'a>(
        &'a self,
        store: &'a AccountStore,
        exporting_p12: bool,
        spin_angle: f32,
    ) -> Element<'a, Message> {
        let mut accounts: Vec<_> = store.accounts().iter().collect();
        accounts.sort_by_key(|(email, _)| *email);
        let selected_index = store
            .selected_account()
            .and_then(|acc| accounts.iter().position(|(e, _)| *e == acc.email()));

        let summary_label = if let Some(acc) = store.selected_account() {
            (components::StatusKind::Ok, format!("Apple ID · {}", acc.email()))
        } else if let Some(cert) = store.selected_cert() {
            (components::StatusKind::Info, format!("Cert · {}", cert.label))
        } else if let Some(key) = store.selected_asc_key() {
            (components::StatusKind::Info, format!("ASC · {}", key.label))
        } else {
            (components::StatusKind::Neutral, "Ad-Hoc".to_string())
        };

        let summary_card = components::card(
            row![
                text("Active Default")
                    .font(appearance::bold_font())
                    .size(appearance::FONT_BODY)
                    .width(Fill),
                components::status_pill(summary_label.0, summary_label.1),
            ]
            .spacing(appearance::SPACE_M)
            .align_y(Alignment::Center)
            .into(),
        );

        let mut body = column![
            summary_card,
            self.view_account_section(&accounts, selected_index),
        ]
        .spacing(appearance::SPACE_L);

        if store.selected_account().is_some() {
            body = body.push(self.view_certificate_section(exporting_p12));
            body = body.push(signing_assets::view(&self.assets, true, |serial| {
                store
                    .refreshes()
                    .values()
                    .flat_map(|device| &device.apps)
                    .filter(|app| app.certificate_serial.as_deref() == Some(serial))
                    .count()
            }));
        }

        body = body
            .push(self.view_offline_certs_section(store, spin_angle))
            .push(self.view_asc_keys_section(store))
            .push(self.view_csr_builder_section());

        body.into()
    }

    fn view_account_section<'a>(
        &'a self,
        accounts: &[(&'a String, &'a ktool_store::GsaAccount)],
        selected_index: Option<usize>,
    ) -> Element<'a, Message> {
        let mut rows: Vec<Element<'a, Message>> = Vec::new();

        if accounts.is_empty() {
            rows.push(
                row![
                    appearance::icon_badge(
                        appearance::Icon::User,
                        36.0,
                        17.0,
                        appearance::primary_text,
                    ),
                    column![
                        text("Sign in with your Apple ID")
                            .font(appearance::bold_font())
                            .size(appearance::FONT_BODY),
                        text("Primary signing method for free 7-day or paid developer teams.")
                            .size(appearance::FONT_CAPTION)
                            .style(|theme: &Theme| text::Style {
                                color: Some(appearance::muted_text(theme)),
                            }),
                    ]
                    .spacing(2)
                    .width(Fill),
                    components::status_pill(components::StatusKind::Info, "Recommended".to_string()),
                ]
                .spacing(appearance::SPACE_M)
                .align_y(Alignment::Center)
                .into(),
            );
        } else {
            for (index, (email, account)) in accounts.iter().enumerate() {
                let is_selected = Some(index) == selected_index;
                let select_btn = button(text(if is_selected {
                    t!("settings_selected").to_string()
                } else {
                    t!("settings_select").to_string()
                }))
                .on_press_maybe((!is_selected).then_some(Message::SelectAccount(index)))
                .style(if is_selected {
                    appearance::p_button
                } else {
                    appearance::s_button
                });

                let mut item_col = column![
                    row![
                        container(
                            sensitive_text(account.email().clone(), Mask::Email)
                                .size(appearance::FONT_BODY)
                        )
                        .width(Fill),
                        select_btn,
                    ]
                    .spacing(appearance::SPACE_S)
                    .align_y(Alignment::Center),
                ]
                .spacing(appearance::SPACE_S);

                if is_selected {
                    let team_id = account.team_id();
                    let is_loading = self.loading_teams.as_ref() == Some(*email);
                    let teams = self.teams.get(*email).cloned().unwrap_or_default();
                    let teams_error = self.teams_errors.get(*email).cloned();

                    if let Some(ref err) = teams_error {
                        item_col = item_col.push(components::copyable_error(
                            t!("settings_couldnt_load_teams", error = err.clone()).to_string(),
                            appearance::FONT_CAPTION,
                        ));
                    } else {
                        let current_team = if !team_id.is_empty() {
                            teams.iter().find(|t| t.id == *team_id).cloned()
                        } else {
                            None
                        };
                        let placeholder = if is_loading {
                            t!("settings_loading_teams").to_string()
                        } else {
                            t!("settings_select_teams").to_string()
                        };
                        let email_owned = email.to_string();
                        let team_pick = pick_list(teams, current_team, move |selected: Team| {
                            Message::SelectTeam(email_owned.clone(), selected.id)
                        })
                        .placeholder(placeholder)
                        .on_open(Message::FetchTeams(email.to_string()))
                        .style(appearance::s_pick_list)
                        .width(Fill);

                        let mut team_line = row![
                            text(t!("settings_team"))
                                .size(appearance::FONT_CAPTION)
                                .style(|t: &Theme| text::Style {
                                    color: Some(appearance::muted_text(t)),
                                }),
                            team_pick,
                        ]
                        .spacing(appearance::SPACE_S)
                        .align_y(Alignment::Center);

                        if !team_id.is_empty() {
                            team_line = team_line.push(
                                sensitive_text(team_id.to_string(), Mask::Blur)
                                    .font(appearance::mono_font())
                                    .size(appearance::FONT_CAPTION)
                                    .no_wrap(),
                            );
                        }
                        item_col = item_col.push(team_line);
                    }
                }
                rows.push(item_col.into());
            }
        }

        let add_account_label = if accounts.is_empty() {
            "Sign in with Apple ID".to_string()
        } else {
            t!("settings_add_account").to_string()
        };
        let mut action_buttons = row![
            button(text(add_account_label))
                .on_press(Message::ShowLogin)
                .style(appearance::p_button),
            button(text("Continue in Browser \u{2197}"))
                .on_press(Message::StartBrowserAuth)
                .style(appearance::s_button),
        ]
        .spacing(appearance::SPACE_S);

        if let Some(index) = selected_index {
            action_buttons = action_buttons.push(
                button(text(t!("settings_remove_account")))
                    .on_press(Message::RemoveAccount(index))
                    .style(appearance::d_button),
            );
        }

        components::section(
            "Apple ID".to_string(),
            components::card(
                column![components::list(rows), action_buttons.wrap()]
                    .spacing(appearance::SPACE_M)
                    .into(),
            ),
        )
    }

    pub fn try_build_cert_profile(
        &mut self,
    ) -> Result<ktool_store::CertificateProfile, String> {
        let p12_path = self
            .draft_p12_path
            .clone()
            .ok_or_else(|| "Select a .p12 certificate file first.".to_string())?;
        let prov_path = self
            .draft_provision_path
            .clone()
            .ok_or_else(|| "Select a .mobileprovision file first.".to_string())?;
        let p12_bytes =
            std::fs::read(&p12_path).map_err(|e| format!("Failed to read .p12 file: {e}"))?;
        let identity =
            ktool_core::CertificateIdentity::from_p12(&p12_bytes, &self.draft_p12_password)
                .map_err(|e| e.to_string())?;
        let cert_info = identity.info().map_err(|e| e.to_string())?;
        if cert_info.is_expired {
            return Err(format!(
                "Certificate expired on {}. Import a valid .p12 certificate.",
                cert_info.expires_at
            ));
        }
        let provision = ktool_core::MobileProvision::load_with_path(&prov_path)
            .map_err(|e| format!("Failed to read .mobileprovision: {e}"))?;
        let prov_info = provision.inspect().map_err(|e| e.to_string())?;
        if prov_info.is_expired {
            return Err(format!(
                "Provisioning profile expired on {}. Import a valid .mobileprovision.",
                prov_info.expires_at
            ));
        }
        if let Some(cert) = &identity.cert
            && let Ok(cert_der) = cert.encode_der()
            && matches!(provision.includes_certificate(&cert_der), Ok(false))
        {
            return Err(format!(
                "The .p12 certificate '{}' does not match provisioning profile '{}'. Select a matching pair.",
                cert_info.common_name, prov_info.name
            ));
        }

        let status_msg = if prov_info.profile_kind == ktool_core::ProfileKind::AppStore {
            "Saved — App Store profile (Export only; cannot install over USB).".to_string()
        } else {
            format!(
                "Saved {} certificate securely to keyring.",
                prov_info.profile_kind
            )
        };

        let profile = ktool_store::CertificateProfile::new(
            cert_info.common_name,
            p12_path,
            prov_path,
            prov_info.team_id.or(cert_info.team_id),
            prov_info.app_id,
            prov_info.is_wildcard,
            cert_info.expires_at,
            prov_info.provisioned_devices.len(),
            prov_info.allows_all_devices,
            &self.draft_p12_password,
        );
        self.draft_p12_password.clear();
        self.cert_status = Some((false, status_msg));
        Ok(profile)
    }

    pub fn set_cert_error(&mut self, msg: String) {
        self.cert_status = Some((true, msg));
    }

    pub fn try_build_asc_key(&mut self) -> Result<ktool_store::AscApiKeyProfile, String> {
        let p8_path = self
            .draft_p8_path
            .clone()
            .ok_or_else(|| "Select a .p8 API key file first.".to_string())?;
        let pem =
            std::fs::read_to_string(&p8_path).map_err(|e| format!("Could not read .p8 file: {e}"))?;
        let _ = ktool_core::developer::AppStoreConnectClient::new(
            &self.draft_asc_key_id,
            &self.draft_asc_issuer_id,
            &pem,
        )
        .map_err(|e| e.to_string())?;
        let label = if self.draft_asc_label.trim().is_empty() {
            format!("ASC Key {}", self.draft_asc_key_id.trim())
        } else {
            self.draft_asc_label.trim().to_string()
        };
        let profile = ktool_store::AscApiKeyProfile::new(
            label,
            self.draft_asc_key_id.clone(),
            self.draft_asc_issuer_id.clone(),
            p8_path,
        );
        self.asc_status = Some((false, "App Store Connect API key saved.".to_string()));
        Ok(profile)
    }

    pub fn set_asc_error(&mut self, msg: String) {
        self.asc_status = Some((true, msg));
    }

    fn view_offline_certs_section<'a>(
        &'a self,
        store: &'a AccountStore,
        spin_angle: f32,
    ) -> Element<'a, Message> {
        let selected_id = store.selected_cert().map(|c| c.id.as_str());
        let today = chrono::Utc::now().format("%Y-%m-%d").to_string();
        let mut rows: Vec<Element<'a, Message>> = Vec::new();
        for cert in store.cert_profiles() {
            let is_sel = selected_id == Some(cert.id.as_str());
            let is_expired = cert.expires_at < today;
            let is_revoked = cert.is_revoked();
            let is_checking = self.checking_certs.contains_key(&cert.id);
            let (status_kind, status_label) = if is_expired {
                (components::StatusKind::Danger, "Expired".to_string())
            } else if is_revoked {
                (components::StatusKind::Danger, "Revoked".to_string())
            } else if cert.revocation_status.as_deref() == Some("good") {
                (components::StatusKind::Ok, "Valid".to_string())
            } else {
                (components::StatusKind::Neutral, "Unchecked".to_string())
            };
            let scope_label = if cert.allows_all_devices {
                "Enterprise"
            } else if cert.is_wildcard {
                "Wildcard"
            } else {
                "Explicit"
            };
            let scope_detail = if cert.allows_all_devices {
                "All devices".to_string()
            } else if cert.is_wildcard {
                format!("{} device(s)", cert.device_count)
            } else {
                format!(
                    "{} · {} device(s)",
                    cert.app_id.as_deref().unwrap_or("App"),
                    cert.device_count
                )
            };
            let mut subtitle = format!(
                "Team {} · Expires {} · {scope_label} ({scope_detail})",
                cert.team_id.as_deref().unwrap_or("—"),
                cert.expires_at,
            );
            if is_revoked
                && let Some(detail) = &cert.revocation_detail
            {
                subtitle.push_str(&format!(" · Revoked: {detail}"));
            } else if cert.revocation_status.as_deref() == Some("unknown")
                && let Some(detail) = &cert.revocation_detail
            {
                subtitle.push_str(&format!(" · OCSP: {detail}"));
            }
            let check_icon: Element<'a, Message> = if is_checking {
                appearance::svg_icon_spin(
                    appearance::Icon::Refresh,
                    13.0,
                    spin_angle,
                    appearance::primary_text,
                )
                .into()
            } else {
                appearance::svg_icon(appearance::Icon::Refresh, 13.0).into()
            };
            let check_btn = button(
                row![check_icon, text("Check").size(appearance::FONT_CAPTION)]
                    .spacing(4)
                    .align_y(Alignment::Center),
            )
            .on_press_maybe((!is_checking).then(|| Message::CheckCertStatus(cert.id.clone())))
            .padding([appearance::SPACE_XS + 1.0, appearance::SPACE_S])
            .style(appearance::s_button);
            let select_btn = button(text(if is_sel { "Selected" } else { "Select" }))
                .on_press_maybe((!is_sel).then(|| Message::SelectCertProfile(cert.id.clone())))
                .style(if is_sel {
                    appearance::p_button
                } else {
                    appearance::s_button
                });
            let remove_btn = button(text(t!("options_remove")))
                .on_press(Message::RemoveCertProfile(cert.id.clone()))
                .style(appearance::d_button);
            rows.push(components::list_row(
                None,
                cert.label.clone(),
                Some(subtitle),
                Some(
                    row![
                        components::status_pill(status_kind, status_label),
                        check_btn,
                        select_btn,
                        remove_btn,
                    ]
                    .spacing(appearance::SPACE_XS + 2.0)
                    .align_y(Alignment::Center)
                    .into(),
                ),
            ));
        }

        let p12_name = self
            .draft_p12_path
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "Choose .p12 / .pfx".to_string());
        let prov_name = self
            .draft_provision_path
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "Choose .mobileprovision".to_string());

        let cert_ready =
            self.draft_p12_path.is_some() && self.draft_provision_path.is_some();
        let mut form = column![
            components::field(
                "Certificate & Provisioning Profile".to_string(),
                Some("Password stored in OS keyring.".to_string()),
                row![
                    button(text(p12_name))
                        .on_press(Message::PickCertP12)
                        .style(appearance::s_button),
                    button(text(prov_name))
                        .on_press(Message::PickCertProvision)
                        .style(appearance::s_button),
                ]
                .spacing(appearance::SPACE_S)
                .wrap()
                .into(),
            ),
            components::field(
                ".p12 Password".to_string(),
                None,
                row![
                    text_input("Leave empty if none", &self.draft_p12_password)
                        .on_input(Message::CertPasswordChanged)
                        .secure(true)
                        .style(appearance::s_text_input)
                        .padding(appearance::SPACE_S)
                        .width(Fill),
                    button(text("Import Certificate"))
                        .on_press(Message::AddCertProfile)
                        .style(if cert_ready {
                            appearance::p_button
                        } else {
                            appearance::s_button
                        }),
                ]
                .spacing(appearance::SPACE_S)
                .align_y(Alignment::Center)
                .into(),
            ),
        ]
        .spacing(appearance::SPACE_M);

        if let Some((is_err, msg)) = &self.cert_status {
            form = form.push(components::status_note(*is_err, msg.clone()));
        }

        let mut content = column![].spacing(appearance::SPACE_M);
        if !rows.is_empty() {
            content = content.push(components::list(rows));
            content = content.push(components::divider());
        }
        content = content.push(form);
        components::section(
            "Offline Certificates (.p12 + .mobileprovision) — Optional".to_string(),
            components::card(content.into()),
        )
    }

    fn view_asc_keys_section<'a>(&'a self, store: &'a AccountStore) -> Element<'a, Message> {
        let selected_id = store.selected_asc_key().map(|k| k.id.as_str());
        let mut rows: Vec<Element<'a, Message>> = Vec::new();
        for key in store.asc_keys() {
            let is_sel = selected_id == Some(key.id.as_str());
            let subtitle = format!("Key ID {} · Issuer {}", key.key_id, key.issuer_id);
            let select_btn = button(text(if is_sel { "Selected" } else { "Select" }))
                .on_press_maybe((!is_sel).then(|| Message::SelectAscKey(key.id.clone())))
                .style(if is_sel {
                    appearance::p_button
                } else {
                    appearance::s_button
                });
            let remove_btn = button(text(t!("options_remove")))
                .on_press(Message::RemoveAscKey(key.id.clone()))
                .style(appearance::d_button);
            rows.push(components::list_row(
                None,
                key.label.clone(),
                Some(subtitle),
                Some(row![select_btn, remove_btn].spacing(appearance::SPACE_S).into()),
            ));
        }

        let p8_name = self
            .draft_p8_path
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "Choose .p8 key".to_string());

        let asc_ready = self.draft_p8_path.is_some()
            && !self.draft_asc_key_id.trim().is_empty()
            && !self.draft_asc_issuer_id.trim().is_empty();
        let mut form = column![
            row![
                container(components::field(
                    "Label (optional)".to_string(),
                    None,
                    text_input("My Team Key", &self.draft_asc_label)
                        .on_input(Message::AscLabelChanged)
                        .style(appearance::s_text_input)
                        .padding(appearance::SPACE_S)
                        .width(Fill)
                        .into(),
                ))
                .width(Fill),
                container(components::field(
                    "Private Key (.p8)".to_string(),
                    None,
                    button(text(p8_name))
                        .on_press(Message::PickAscP8)
                        .padding([appearance::SPACE_S, appearance::SPACE_M])
                        .style(appearance::s_button)
                        .into(),
                )),
            ]
            .spacing(appearance::SPACE_S)
            .align_y(Alignment::End),
            row![
                container(components::field(
                    "Key ID".to_string(),
                    None,
                    text_input("2X9R4HXF34", &self.draft_asc_key_id)
                        .on_input(Message::AscKeyIdChanged)
                        .style(appearance::s_text_input)
                        .padding(appearance::SPACE_S)
                        .width(Fill)
                        .into(),
                ))
                .width(iced::Length::FillPortion(1)),
                container(components::field(
                    "Issuer ID".to_string(),
                    None,
                    text_input("xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx", &self.draft_asc_issuer_id)
                        .on_input(Message::AscIssuerIdChanged)
                        .style(appearance::s_text_input)
                        .padding(appearance::SPACE_S)
                        .width(Fill)
                        .into(),
                ))
                .width(iced::Length::FillPortion(2)),
            ]
            .spacing(appearance::SPACE_S),
            row![
                button(text(if self.asc_testing {
                    "Testing…"
                } else {
                    "Test Key"
                }))
                .on_press_maybe((!self.asc_testing).then_some(Message::TestAscKey))
                .style(appearance::s_button),
                button(text("Save API Key"))
                    .on_press(Message::AddAscKey)
                    .style(if asc_ready {
                        appearance::p_button
                    } else {
                        appearance::s_button
                    }),
                button(text("App Store Connect \u{2197}"))
                    .on_press(Message::OpenLink(
                        "https://appstoreconnect.apple.com/access/integrations/api".into(),
                    ))
                    .style(appearance::s_button),
            ]
            .spacing(appearance::SPACE_S)
            .wrap(),
        ]
        .spacing(appearance::SPACE_M);

        if let Some((is_err, msg)) = &self.asc_status {
            form = form.push(components::status_note(*is_err, msg.clone()));
        }

        let mut content = column![].spacing(appearance::SPACE_M);
        if !rows.is_empty() {
            content = content.push(components::list(rows));
            content = content.push(components::divider());
        }
        content = content.push(form);
        components::section(
            "App Store Connect API (.p8) — Optional".to_string(),
            components::card(content.into()),
        )
    }

    fn view_csr_builder_section(&self) -> Element<'_, Message> {
        let cer_name = self
            .builder_cer_path
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "Choose .cer".to_string());
        let key_name = self
            .builder_key_path
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "Choose .key".to_string());

        let mut inner = column![
            text("Generate a pure-Rust RSA-2048 key + CSR (no macOS or OpenSSL needed), upload the CSR to Apple Developer Portal, then convert the downloaded .cer into a .p12.")
                .size(appearance::FONT_CAPTION)
                .style(|t: &Theme| text::Style {
                    color: Some(appearance::muted_text(t)),
                }),
            row![
                container(components::field(
                    "Common Name".to_string(),
                    None,
                    text_input("kTool Development", &self.csr_common_name)
                        .on_input(Message::CsrNameChanged)
                        .style(appearance::s_text_input)
                        .padding(appearance::SPACE_S)
                        .width(Fill)
                        .into(),
                ))
                .width(Fill),
                container(components::field(
                    "Email (optional)".to_string(),
                    None,
                    text_input("you@example.com", &self.csr_email)
                        .on_input(Message::CsrEmailChanged)
                        .style(appearance::s_text_input)
                        .padding(appearance::SPACE_S)
                        .width(Fill)
                        .into(),
                ))
                .width(Fill),
            ]
            .spacing(appearance::SPACE_S),
            row![
                button(text("Generate Key & CSR"))
                    .on_press(Message::GenerateCsrAndKey)
                    .style(appearance::p_button),
                button(text("Apple Certificates Portal \u{2197}"))
                    .on_press(Message::OpenLink(
                        "https://developer.apple.com/account/resources/certificates/add".into(),
                    ))
                    .style(appearance::s_button),
            ]
            .spacing(appearance::SPACE_S)
            .wrap(),
        ]
        .spacing(appearance::SPACE_M);

        if let Some((is_err, msg)) = &self.csr_status {
            inner = inner.push(components::status_note(*is_err, msg.clone()));
        }

        inner = inner
            .push(components::divider())
            .push(
                components::field(
                    "Convert Apple-signed .cer + .key → .p12".to_string(),
                    None,
                    row![
                        button(text(cer_name))
                            .on_press(Message::PickCerForP12)
                            .style(appearance::s_button),
                        button(text(key_name))
                            .on_press(Message::PickKeyForP12)
                            .style(appearance::s_button),
                    ]
                    .spacing(appearance::SPACE_S)
                    .wrap()
                    .into(),
                ),
            )
            .push(
                row![
                    text_input(".p12 password (optional)", &self.builder_p12_password)
                        .on_input(Message::BuildP12PasswordChanged)
                        .secure(true)
                        .style(appearance::s_text_input)
                        .padding(appearance::SPACE_S)
                        .width(Fill),
                    button(text("Build & Save .p12"))
                        .on_press(Message::BuildP12FromCer)
                        .style(appearance::p_button),
                ]
                .spacing(appearance::SPACE_S)
                .align_y(Alignment::Center),
            );

        if let Some((is_err, msg)) = &self.builder_status {
            inner = inner.push(components::status_note(*is_err, msg.clone()));
        }

        components::card(components::collapsible(
            self.show_csr_builder,
            "Create Signing Key / CSR & .p12 Builder".to_string(),
            Some("Optional utility for building an Apple-signed .p12 without a Mac.".to_string()),
            Message::ToggleCsrBuilder,
            inner.into(),
        ))
    }

    fn view_sources_tab<'a>(
        &'a self,
        store: &'a AccountStore,
        layout: appearance::LayoutMode,
        spin_angle: f32,
    ) -> Element<'a, Message> {
        let configs = store.source_configs();
        let enabled_count = configs.iter().filter(|s| s.enabled).count();
        let all_pairs: Vec<(String, String)> = configs
            .iter()
            .map(|s| (s.id.clone(), s.url.clone()))
            .collect();
        let any_testing = !self.testing_sources.is_empty();

        let has_url = !self.draft_source_url.trim().is_empty();
        let name_input = components::field(
            "Name (optional)".to_string(),
            None,
            text_input("Auto-detected", &self.draft_source_name)
                .on_input(Message::SourceNameChanged)
                .style(appearance::s_text_input)
                .padding(appearance::SPACE_S)
                .width(Fill)
                .into(),
        );
        let url_input = components::field(
            "HTTPS Source URL".to_string(),
            None,
            text_input("https://example.com/apps.json", &self.draft_source_url)
                .on_input(Message::SourceUrlChanged)
                .on_submit_maybe(has_url.then_some(Message::AddSource))
                .style(appearance::s_text_input)
                .padding(appearance::SPACE_S)
                .width(Fill)
                .into(),
        );
        let form_fields: Element<'a, Message> =
            if matches!(layout, appearance::LayoutMode::Compact) {
                column![name_input, url_input]
                    .spacing(appearance::SPACE_S)
                    .into()
            } else {
                row![
                    container(name_input).width(iced::Length::FillPortion(1)),
                    container(url_input).width(iced::Length::FillPortion(2)),
                ]
                .spacing(appearance::SPACE_S)
                .into()
            };

        let test_all_icon: Element<'a, Message> = if any_testing {
            appearance::svg_icon_spin(
                appearance::Icon::Refresh,
                14.0,
                spin_angle,
                appearance::primary_text,
            )
            .into()
        } else {
            appearance::svg_icon(appearance::Icon::Refresh, 14.0).into()
        };

        let add_source_label: Element<'a, Message> = if has_url {
            appearance::icon_label_light(appearance::Icon::Plus, "Add Source", 14.0)
        } else {
            appearance::icon_label(appearance::Icon::Plus, "Add Source", 14.0)
        };
        let add_btn = button(add_source_label)
            .on_press_maybe(has_url.then_some(Message::AddSource))
            .style(if has_url {
                appearance::p_button
            } else {
                appearance::s_button
            });
        let test_all_btn = button(
            row![test_all_icon, text("Test All").size(appearance::FONT_BODY)]
                .spacing(appearance::SPACE_S)
                .align_y(Alignment::Center),
        )
        .on_press_maybe(
            (!all_pairs.is_empty() && !any_testing).then_some(Message::TestAllSources(all_pairs)),
        )
        .style(appearance::s_button);
        let restore_btn = button(text("Restore Defaults"))
            .on_press(Message::RestoreDefaultSources)
            .style(appearance::s_button);
        let open_store_btn =
            button(appearance::icon_label(appearance::Icon::Store, "Apps Store", 14.0))
                .on_press(Message::OpenAppsStore)
                .style(appearance::s_button);
        let action_row: Element<'a, Message> = if matches!(layout, appearance::LayoutMode::Compact) {
            row![add_btn, test_all_btn, restore_btn, open_store_btn]
                .spacing(appearance::SPACE_S)
                .wrap()
                .into()
        } else {
            row![
                add_btn,
                test_all_btn,
                restore_btn,
                container(text("")).width(Fill),
                open_store_btn,
            ]
            .spacing(appearance::SPACE_S)
            .align_y(Alignment::Center)
            .into()
        };

        let mut add_form = column![form_fields, action_row].spacing(appearance::SPACE_M);

        if let Some((is_err, msg)) = &self.source_status {
            add_form = add_form.push(components::status_note(*is_err, msg.clone()));
        }

        let mut rows: Vec<Element<'a, Message>> = Vec::new();
        for src in configs {
            let is_editing = self.editing_source_id.as_deref() == Some(src.id.as_str());
            if is_editing {
                let id_save = src.id.clone();
                rows.push(
                    column![
                        row![
                            text_input("Source name", &self.edit_source_name)
                                .on_input(Message::EditSourceNameChanged)
                                .style(appearance::s_text_input)
                                .padding(appearance::SPACE_S)
                                .width(iced::Length::FillPortion(1)),
                            text_input("https://...", &self.edit_source_url)
                                .on_input(Message::EditSourceUrlChanged)
                                .on_submit(Message::SaveEditSource(id_save.clone()))
                                .style(appearance::s_text_input)
                                .padding(appearance::SPACE_S)
                                .width(iced::Length::FillPortion(2)),
                        ]
                        .spacing(appearance::SPACE_S),
                        row![
                            button(text("Save"))
                                .on_press(Message::SaveEditSource(id_save))
                                .style(appearance::p_button),
                            button(text("Cancel"))
                                .on_press(Message::CancelEditSource)
                                .style(appearance::s_button),
                        ]
                        .spacing(appearance::SPACE_S),
                    ]
                    .spacing(appearance::SPACE_S)
                    .into(),
                );
                continue;
            }

            let is_testing = self.testing_sources.get(&src.id).copied().unwrap_or(false);
            let status_pill: Option<Element<'a, Message>> = if is_testing {
                Some(components::status_pill(
                    components::StatusKind::Info,
                    "Checking…".to_string(),
                ))
            } else {
                self.source_tests.get(&src.id).map(|res| match res {
                    Ok((ms, _name, count)) => components::status_pill(
                        components::StatusKind::Ok,
                        format!("{count} apps · {ms} ms"),
                    ),
                    Err(_) => components::status_pill(
                        components::StatusKind::Danger,
                        "Unreachable".to_string(),
                    ),
                })
            };

            let id_toggle = src.id.clone();
            let toggle = toggler(src.enabled)
                .on_toggle(move |v| Message::ToggleSource(id_toggle.clone(), v))
                .size(18.0)
                .style(appearance::s_toggler);

            let test_icon: Element<'a, Message> = if is_testing {
                appearance::svg_icon_spin(
                    appearance::Icon::Refresh,
                    13.0,
                    spin_angle,
                    appearance::primary_text,
                )
                .into()
            } else {
                appearance::svg_icon(appearance::Icon::Refresh, 13.0).into()
            };

            let mut header_line = row![
                toggle,
                column![
                    text(src.name.clone())
                        .font(appearance::bold_font())
                        .size(appearance::FONT_BODY),
                    text(src.url.clone())
                        .size(appearance::FONT_CAPTION)
                        .font(appearance::mono_font())
                        .style(|t: &Theme| text::Style {
                            color: Some(appearance::muted_text(t)),
                        }),
                ]
                .spacing(2)
                .width(Fill),
            ]
            .spacing(appearance::SPACE_M)
            .align_y(Alignment::Center);
            if let Some(pill) = status_pill {
                header_line = header_line.push(pill);
            }

            let actions = row![
                button(row![test_icon, text("Test").size(appearance::FONT_CAPTION)]
                    .spacing(appearance::SPACE_XS)
                    .align_y(Alignment::Center))
                .on_press_maybe(
                    (!is_testing).then(|| Message::TestSource(src.id.clone(), src.url.clone()))
                )
                .padding([5, 10])
                .style(appearance::s_button),
                button(appearance::svg_icon_themed(
                    appearance::Icon::Copy,
                    13.0,
                    appearance::muted_text,
                ))
                .on_press(Message::CopySourceUrl(src.url.clone()))
                .padding(6)
                .style(appearance::ghost_button),
                button(appearance::svg_icon_themed(
                    appearance::Icon::ExternalLink,
                    13.0,
                    appearance::muted_text,
                ))
                .on_press(Message::OpenSourceUrl(src.url.clone()))
                .padding(6)
                .style(appearance::ghost_button),
                button(appearance::svg_icon_themed(
                    appearance::Icon::Edit,
                    13.0,
                    appearance::muted_text,
                ))
                .on_press(Message::BeginEditSource(
                    src.id.clone(),
                    src.name.clone(),
                    src.url.clone(),
                ))
                .padding(6)
                .style(appearance::ghost_button),
                button(appearance::svg_icon_themed(
                    appearance::Icon::Trash,
                    13.0,
                    appearance::danger_text,
                ))
                .on_press(Message::RemoveSource(src.id.clone()))
                .padding(6)
                .style(appearance::ghost_button),
            ]
            .spacing(appearance::SPACE_XS)
            .align_y(Alignment::Center);

            rows.push(
                column![header_line, actions]
                    .spacing(appearance::SPACE_XS)
                    .into(),
            );
        }

        let list_card = if rows.is_empty() {
            components::card(components::empty_state(
                appearance::Icon::Globe,
                "No sources configured".to_string(),
                "Add an HTTPS repository URL or restore the defaults.".to_string(),
                None,
            ))
        } else {
            components::card(components::list(rows))
        };

        column![
            components::section("Add Source".to_string(), components::card(add_form.into())),
            components::section(
                format!("Sources ({enabled_count} enabled / {} total)", configs.len()),
                list_card,
            ),
        ]
        .spacing(appearance::SPACE_L)
        .into()
    }

    fn view_certificate_section(&self, exporting_p12: bool) -> Element<'_, Message> {
        let export_btn = button(text(if exporting_p12 {
            t!("settings_exporting").to_string()
        } else {
            t!("settings_action_export").to_string()
        }))
        .on_press_maybe((!exporting_p12).then_some(Message::ExportP12))
        .style(appearance::s_button);

        components::section(
            "Apple ID Certificate Export".to_string(),
            components::card(components::list_row(
                None,
                t!("settings_export_p12").to_string(),
                Some(t!("settings_certificate_helper").to_string()),
                Some(export_btn.into()),
            )),
        )
    }

    fn view_troubleshooting_tab(&self, spin_angle: f32) -> Element<'_, Message> {
        let presets: Vec<String> = ktool_core::ANISETTE_V3_SERVERS
            .iter()
            .map(|s| (*s).to_string())
            .collect();
        let server_picker = pick_list(
            presets,
            Some(self.anisette_url.clone()),
            Message::SelectAnisetteServer,
        )
        .style(appearance::s_pick_list)
        .width(Fill);

        let test_icon: Element<'_, Message> = if self.anisette_testing {
            appearance::svg_icon_spin(
                appearance::Icon::Refresh,
                14.0,
                spin_angle,
                appearance::primary_text,
            )
            .into()
        } else {
            appearance::svg_icon(appearance::Icon::Refresh, 14.0).into()
        };
        let test_btn = button(
            row![
                test_icon,
                text(if self.anisette_testing {
                    "Testing…"
                } else {
                    "Test"
                })
                .size(appearance::FONT_BODY),
            ]
            .spacing(appearance::SPACE_XS)
            .align_y(Alignment::Center),
        )
        .on_press_maybe((!self.anisette_testing).then_some(Message::TestAnisetteServer))
        .style(appearance::s_button);

        let mut anisette_col = column![
            components::field(
                "Anisette v3 Server".to_string(),
                Some("Automatic failover across healthy servers.".to_string()),
                row![server_picker, test_btn]
                    .spacing(appearance::SPACE_S)
                    .align_y(Alignment::Center)
                    .into(),
            ),
        ]
        .spacing(appearance::SPACE_S);

        if let Some((is_err, status)) = &self.anisette_status {
            anisette_col = anisette_col.push(components::status_note(*is_err, status.clone()));
        }

        let reset_row = components::list_row(
            None,
            t!("settings_reset_adi").to_string(),
            Some("Clears cached Apple device identity.".to_string()),
            Some(
                button(text(t!("settings_action_reset")))
                    .on_press(Message::ResetAnisetteData)
                    .style(appearance::d_button)
                    .into(),
            ),
        );

        let data_path = crate::defaults::get_data_path().display().to_string();
        let data_row = column![
            text("Data Folder")
                .font(appearance::bold_font())
                .size(appearance::FONT_BODY),
            row![
                container(
                    selectable_text::selectable_text(data_path)
                        .mono()
                        .size(appearance::FONT_CAPTION),
                )
                .width(Fill),
                button(appearance::svg_icon_themed(
                    appearance::Icon::Copy,
                    14.0,
                    appearance::muted_text,
                ))
                .on_press(Message::CopyDataPath)
                .padding(7)
                .style(appearance::ghost_button),
                button(appearance::icon_label(
                    appearance::Icon::Folder,
                    "Open",
                    14.0,
                ))
                .on_press(Message::OpenDataFolder)
                .style(appearance::s_button),
            ]
            .spacing(appearance::SPACE_S)
            .align_y(Alignment::Center),
        ]
        .spacing(appearance::SPACE_XS);

        let mut cache_row = components::list_row(
            None,
            "Icon Cache".to_string(),
            Some(super::package::format_size(self.cache_bytes)),
            Some(
                button(text("Clear Cache"))
                    .on_press_maybe((self.cache_bytes > 0).then_some(Message::ClearIconCache))
                    .style(appearance::s_button)
                    .into(),
            ),
        );
        if let Some(msg) = &self.cache_status {
            cache_row = column![cache_row, components::status_note(false, msg.clone())]
                .spacing(appearance::SPACE_XS)
                .into();
        }

        column![
            components::section(
                "Anisette & Identity".to_string(),
                components::card(components::list(vec![anisette_col.into(), reset_row])),
            ),
            components::section(
                "Storage".to_string(),
                components::card(components::list(vec![data_row.into(), cache_row])),
            ),
        ]
        .spacing(appearance::SPACE_L)
        .into()
    }

    fn view_about_tab<'a>(&'a self, updates: &'a UpdateStatus) -> Element<'a, Message> {
        let version = env!("CARGO_PKG_VERSION");

        let status = match updates {
            UpdateStatus::Available(release) => {
                Some(t!("update_available", version = release.version))
            }
            UpdateStatus::Downloading(release) => {
                Some(t!("update_downloading", version = release.version))
            }
            UpdateStatus::Ready(release) => Some(t!("update_ready", version = release.version)),
            UpdateStatus::Installing(_) => Some(t!("update_installing")),
            UpdateStatus::UpToDate => Some(t!("update_none")),
            UpdateStatus::Unknown | UpdateStatus::Checking => None,
        };

        let action = match updates {
            UpdateStatus::Available(release) => button(text(t!("update_download")))
                .on_press(if release.download.is_some() {
                    Message::DownloadUpdate(release.clone())
                } else {
                    Message::OpenLink(release.url.clone().into())
                })
                .style(appearance::p_button),
            UpdateStatus::Downloading(_) => {
                button(text(t!("update_download"))).style(appearance::p_button)
            }
            UpdateStatus::Ready(_) => button(text(t!("update_restart")))
                .on_press(Message::InstallUpdate)
                .style(appearance::p_button),
            UpdateStatus::Installing(_) => {
                button(text(t!("update_restart"))).style(appearance::p_button)
            }
            UpdateStatus::Checking => {
                button(text(t!("update_check"))).style(appearance::s_button)
            }
            UpdateStatus::Unknown | UpdateStatus::UpToDate => button(text(t!("update_check")))
                .on_press(Message::CheckForUpdates)
                .style(appearance::s_button),
        };

        let hero = components::card(
            row![
                appearance::app_logo_el(56.0),
                column![
                    row![
                        text("kTool")
                            .font(appearance::bold_font())
                            .size(appearance::FONT_TITLE),
                        components::status_pill(
                            components::StatusKind::Info,
                            "IPA Installer".to_string(),
                        ),
                        components::status_pill(
                            components::StatusKind::Ok,
                            format!("v{version}"),
                        ),
                    ]
                    .spacing(appearance::SPACE_S)
                    .align_y(Alignment::Center)
                    .wrap(),
                    text("Open-source cross-platform iOS IPA signer, installer, and dynamic Apps Store.")
                        .size(appearance::FONT_BODY)
                        .style(|t: &Theme| text::Style {
                            color: Some(appearance::muted_text(t)),
                        }),
                ]
                .spacing(appearance::SPACE_XS)
                .width(Fill),
            ]
            .spacing(appearance::SPACE_M)
            .align_y(Alignment::Center)
            .into(),
        );

        let version_row = components::list_row(
            None,
            t!("settings_version").to_string(),
            Some(match status {
                Some(status) => format!("{version} · {status}"),
                None => version.to_string(),
            }),
            Some(action.into()),
        );

        let github_row = components::list_row(
            None,
            "GitHub".to_string(),
            Some(GITHUB_URL.to_string()),
            Some(
                row![
                    button(appearance::icon_label(
                        appearance::Icon::Star,
                        "Star",
                        13.0,
                    ))
                    .on_press(Message::OpenLink(GITHUB_URL.into()))
                    .style(appearance::s_button),
                    button(text("Open \u{2197}"))
                        .on_press(Message::OpenLink(GITHUB_URL.into()))
                        .style(appearance::s_button),
                ]
                .spacing(appearance::SPACE_S)
                .into(),
            ),
        );

        let credits_row = components::list_row(
            None,
            "License & Credits".to_string(),
            Some("MIT License · Built with iced, idevice, apple-codesign, SideStore/AltStore repo spec, and inspired by claration/Impactor.".to_string()),
            None,
        );

        column![
            hero,
            components::section(
                "Software".to_string(),
                components::card(components::list(vec![version_row, github_row, credits_row])),
            ),
        ]
        .spacing(appearance::SPACE_L)
        .into()
    }

    fn view_language_picker<'a>(
        &'a self,
        selected_locale: &'a Option<String>,
    ) -> Element<'a, Message> {
        let mut codes: Vec<String> = rust_i18n::available_locales!()
            .into_iter()
            .map(|s| s.to_string())
            .collect();
        codes.sort();

        let mut choices: Vec<LocaleChoice> = Vec::with_capacity(codes.len() + 1);
        choices.push(LocaleChoice::system());
        choices.extend(codes.into_iter().map(LocaleChoice::explicit));

        let current = match selected_locale {
            None => LocaleChoice::system(),
            Some(code) => LocaleChoice::explicit(code.clone()),
        };

        pick_list(choices, Some(current), |choice: LocaleChoice| {
            Message::SelectLocale(choice.code().map(|s| s.to_string()))
        })
        .style(appearance::s_pick_list)
        .into()
    }
}

fn theme_option_card<'a>(
    icon: appearance::Icon,
    label: &'static str,
    selected: bool,
    pref: ThemePreference,
) -> Element<'a, Message> {
    let swatch: Element<'a, Message> = match pref {
        ThemePreference::Dark => container(text(""))
            .width(iced::Length::Fixed(24.0))
            .height(iced::Length::Fixed(16.0))
            .style(|_t: &Theme| container::Style {
                background: Some(iced::Background::Color(iced::color!(0x090e1a))),
                border: iced::Border {
                    width: 1.0,
                    color: iced::color!(0x334155),
                    radius: 4.0.into(),
                },
                ..Default::default()
            })
            .into(),
        ThemePreference::Light => container(text(""))
            .width(iced::Length::Fixed(24.0))
            .height(iced::Length::Fixed(16.0))
            .style(|_t: &Theme| container::Style {
                background: Some(iced::Background::Color(iced::color!(0xf8fafc))),
                border: iced::Border {
                    width: 1.0,
                    color: iced::color!(0x94a3b8),
                    radius: 4.0.into(),
                },
                ..Default::default()
            })
            .into(),
        ThemePreference::System => row![
            container(text(""))
                .width(iced::Length::Fixed(12.0))
                .height(iced::Length::Fixed(16.0))
                .style(|_t: &Theme| container::Style {
                    background: Some(iced::Background::Color(iced::color!(0x090e1a))),
                    border: iced::Border {
                        width: 1.0,
                        color: iced::color!(0x334155),
                        radius: iced::border::Radius {
                            top_left: 4.0,
                            bottom_left: 4.0,
                            top_right: 0.0,
                            bottom_right: 0.0,
                        },
                    },
                    ..Default::default()
                }),
            container(text(""))
                .width(iced::Length::Fixed(12.0))
                .height(iced::Length::Fixed(16.0))
                .style(|_t: &Theme| container::Style {
                    background: Some(iced::Background::Color(iced::color!(0xf8fafc))),
                    border: iced::Border {
                        width: 1.0,
                        color: iced::color!(0x94a3b8),
                        radius: iced::border::Radius {
                            top_left: 0.0,
                            bottom_left: 0.0,
                            top_right: 4.0,
                            bottom_right: 4.0,
                        },
                    },
                    ..Default::default()
                }),
        ]
        .into(),
    };

    let icon_el = appearance::svg_icon_themed(
        icon,
        15.0,
        if selected {
            appearance::primary_text
        } else {
            appearance::muted_text
        },
    );

    button(
        row![
            swatch,
            icon_el,
            text(label)
                .font(if selected {
                    appearance::bold_font()
                } else {
                    appearance::p_font()
                })
                .size(appearance::FONT_BODY)
                .width(Fill),
            if selected {
                appearance::svg_icon_themed(
                    appearance::Icon::Check,
                    14.0,
                    appearance::primary_text,
                )
                .into()
            } else {
                Element::from(container(text("")).width(iced::Length::Fixed(14.0)))
            },
        ]
        .spacing(appearance::SPACE_S)
        .align_y(Alignment::Center),
    )
    .width(Fill)
    .padding([appearance::SPACE_M, appearance::SPACE_M])
    .on_press(Message::SelectTheme(pref))
    .style(move |theme: &Theme, status: button::Status| {
        let palette = theme.palette();
        let (bg, border_c, width) = if selected {
            (
                palette.primary.scale_alpha(0.14),
                appearance::primary_text(theme),
                1.5,
            )
        } else if matches!(status, button::Status::Hovered) {
            (
                appearance::raised(theme, 0.07),
                palette.text.scale_alpha(0.24),
                1.0,
            )
        } else {
            (
                appearance::raised(theme, 0.03),
                appearance::border_color(theme),
                1.0,
            )
        };
        button::Style {
            background: Some(iced::Background::Color(bg)),
            text_color: if selected {
                appearance::primary_text(theme)
            } else {
                palette.text
            },
            border: iced::Border {
                color: border_c,
                width,
                radius: appearance::RADIUS_M.into(),
            },
            ..Default::default()
        }
    })
    .into()
}

fn shortcut_row<'a>(label: &'static str, combos: Vec<String>) -> Element<'a, Message> {
    let mut keys = row![].spacing(appearance::SPACE_XS).align_y(Alignment::Center);
    for (i, combo) in combos.into_iter().enumerate() {
        if i > 0 {
            keys = keys.push(
                text("/")
                    .size(appearance::FONT_CAPTION)
                    .style(|t: &Theme| text::Style {
                        color: Some(appearance::muted_text(t)),
                    }),
            );
        }
        keys = keys.push(components::kbd_badge(combo));
    }
    row![text(label).size(appearance::FONT_BODY).width(Fill), keys]
        .padding(iced::Padding::ZERO.vertical(2.0))
        .align_y(Alignment::Center)
        .into()
}
