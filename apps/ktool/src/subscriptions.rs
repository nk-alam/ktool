use iced::{Subscription, window};
use idevice::usbmuxd::{UsbmuxdConnection, UsbmuxdListenEvent};
use rust_i18n::t;
use std::collections::HashSet;
use std::sync::Arc;
use tray_icon::{TrayIconEvent, menu::MenuEvent};

use crate::{
    defaults::get_data_path,
    screen::{Message, install},
};
use ktool_utils::{Bundle, Device, PlistInfoTrait};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum InstallStep {
    Prepare,
    VerifyAccount,
    RegisterDevice,
    Extract,
    Sign,
    Send,
    Install,
    Export,
    SaveForRefresh,
}

#[derive(Debug, Clone)]
pub(crate) enum InstallEvent {
    Step(InstallStep, i32),
    Done(InstallOutcome),
    Failed(String),
}

#[derive(Debug, Clone)]
pub(crate) enum InstallOutcome {
    Installed,
    Exported(std::path::PathBuf),
    ExportCancelled,
}

/// Runs device or network work on its own thread and runtime: its futures are not `Send`
/// and must not block the window.
pub(crate) fn run_in_background<T, M, F>(
    work: impl FnOnce() -> F + Send + 'static,
    done: impl FnOnce(Result<T, String>) -> M + Send + 'static,
) -> iced::Task<M>
where
    T: Send + 'static,
    M: Send + 'static,
    F: Future<Output = Result<T, String>>,
{
    let (tx, rx) = futures::channel::oneshot::channel();
    std::thread::spawn(move || {
        let result = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .enable_all()
            .build()
            .map_err(|e| e.to_string())
            .and_then(|rt| rt.block_on(work()));
        let _ = tx.send(result);
    });
    iced::Task::perform(
        async move {
            rx.await
                .unwrap_or_else(|_| Err(t!("utilities_error_receive_result").to_string()))
        },
        done,
    )
}

pub(crate) fn device_listener() -> Subscription<Message> {
    Subscription::run(|| {
        iced::stream::channel(
            100,
            |mut output: iced::futures::channel::mpsc::Sender<Message>| async move {
                use iced::futures::{SinkExt, StreamExt};
                let (tx, mut rx) = iced::futures::channel::mpsc::unbounded::<Message>();

                std::thread::spawn(move || {
                    let rt = tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build()
                        .unwrap();

                    rt.block_on(async move {
                        #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
                        {
                            if let Some(mac_udid) = ktool_gestalt::get_udid() {
                                let _ = tx.unbounded_send(Message::DeviceConnected(Device {
                                    name: t!("device_this_mac").to_string(),
                                    udid: mac_udid,
                                    device_id: u32::MAX,
                                    usbmuxd_device: None,
                                    is_mac: true,
                                }));
                            }
                        }

                        // usbmuxd may be missing at launch or restart later, so keep trying.
                        let mut known = HashSet::new();
                        loop {
                            if let Err(e) = watch_devices(&tx, &mut known).await {
                                log::debug!("Lost the usbmuxd connection: {e}");
                            }
                            for id in known.drain() {
                                let _ = tx.unbounded_send(Message::DeviceDisconnected(id));
                            }
                            if tx.is_closed() {
                                return;
                            }
                            tokio::time::sleep(std::time::Duration::from_secs(5)).await;
                        }
                    });
                });

                while let Some(message) = rx.next().await {
                    let _ = output.send(message).await;
                }
            },
        )
    })
}

/// Reports device changes until the usbmuxd connection fails. `known` holds the IDs
/// reported as connected.
async fn watch_devices(
    tx: &iced::futures::channel::mpsc::UnboundedSender<Message>,
    known: &mut HashSet<u32>,
) -> Result<(), idevice::IdeviceError> {
    use iced::futures::StreamExt;

    let mut muxer = UsbmuxdConnection::default().await?;
    for dev in muxer.get_devices().await? {
        known.insert(dev.device_id);
        let _ = tx.unbounded_send(Message::DeviceConnected(Device::new(dev).await));
    }

    let mut stream = muxer.listen().await?;
    while let Some(event) = stream.next().await {
        match event? {
            // Listening starts by replaying the devices that are already connected.
            UsbmuxdListenEvent::Connected(dev) => {
                if known.insert(dev.device_id) {
                    let _ = tx.unbounded_send(Message::DeviceConnected(Device::new(dev).await));
                }
            }
            UsbmuxdListenEvent::Disconnected(id) => {
                known.remove(&id);
                let _ = tx.unbounded_send(Message::DeviceDisconnected(id));
            }
        }
    }
    Ok(())
}

pub(crate) fn tray_subscription() -> Subscription<Message> {
    Subscription::run(|| {
        iced::stream::channel(
            100,
            |mut output: iced::futures::channel::mpsc::Sender<Message>| async move {
                use iced::futures::{SinkExt, StreamExt};
                let (tx, mut rx) = iced::futures::channel::mpsc::unbounded::<Message>();

                let menu_tx = tx.clone();
                std::thread::spawn(move || {
                    while let Ok(event) = MenuEvent::receiver().recv() {
                        if menu_tx
                            .unbounded_send(Message::TrayMenuClicked(event.id))
                            .is_err()
                        {
                            break;
                        }
                    }
                });

                // GTK has no event loop of its own here, so it needs a regular tick.
                #[cfg(target_os = "linux")]
                {
                    let gtk_tx = tx.clone();
                    std::thread::spawn(move || {
                        while gtk_tx.unbounded_send(Message::GtkTick).is_ok() {
                            std::thread::sleep(std::time::Duration::from_millis(32));
                        }
                    });
                }

                std::thread::spawn(move || {
                    while let Ok(event) = TrayIconEvent::receiver().recv() {
                        if let TrayIconEvent::DoubleClick {
                            button: tray_icon::MouseButton::Left,
                            ..
                        } = event
                            && tx.unbounded_send(Message::TrayIconClicked).is_err()
                        {
                            break;
                        }
                    }
                });

                while let Some(message) = rx.next().await {
                    let _ = output.send(message).await;
                }
            },
        )
    })
}

/// Polls for the app being reactivated (Dock, Finder, Spotlight) while it has no window.
#[cfg(target_os = "macos")]
pub(crate) fn macos_activation_subscription() -> Subscription<Message> {
    Subscription::run(|| {
        iced::stream::channel(
            1,
            |mut output: iced::futures::channel::mpsc::Sender<Message>| async move {
                use iced::futures::{SinkExt, StreamExt};
                let (tx, mut rx) = iced::futures::channel::mpsc::unbounded::<Message>();

                std::thread::spawn(move || {
                    while tx.unbounded_send(Message::MacOsActivationTick).is_ok() {
                        std::thread::sleep(std::time::Duration::from_millis(250));
                    }
                });

                while let Some(message) = rx.next().await {
                    let _ = output.send(message).await;
                }
            },
        )
    })
}

pub(crate) fn tray_menu_refresh_subscription() -> Subscription<Message> {
    Subscription::run(|| {
        iced::stream::channel(
            10,
            |mut output: iced::futures::channel::mpsc::Sender<Message>| async move {
                use iced::futures::{SinkExt, StreamExt};
                let (tx, mut rx) = iced::futures::channel::mpsc::unbounded::<Message>();

                std::thread::spawn(move || {
                    loop {
                        std::thread::sleep(std::time::Duration::from_secs(30));
                        let _ = tx.unbounded_send(Message::UpdateTrayMenu);
                    }
                });

                while let Some(message) = rx.next().await {
                    let _ = output.send(message).await;
                }
            },
        )
    })
}

pub(crate) fn certificate_reset_subscription() -> Subscription<Message> {
    Subscription::run(|| {
        iced::stream::channel(
            10,
            |mut output: iced::futures::channel::mpsc::Sender<Message>| async move {
                use iced::futures::{SinkExt, StreamExt};
                let (tx, mut rx) = iced::futures::channel::mpsc::unbounded::<Message>();

                std::thread::spawn(move || {
                    while let Some(request) = crate::certificate_reset::wait_for_request() {
                        let _ = tx.unbounded_send(Message::CertificateResetRequested(request));
                    }
                });

                while let Some(message) = rx.next().await {
                    let _ = output.send(message).await;
                }
            },
        )
    })
}

#[cfg(any(target_os = "linux", target_os = "windows", target_os = "macos"))]
pub(crate) fn relaunch_subscription() -> Subscription<Message> {
    Subscription::run(|| {
        iced::stream::channel(
            10,
            |mut output: iced::futures::channel::mpsc::Sender<Message>| async move {
                use iced::futures::{SinkExt, StreamExt};
                let (tx, mut rx) = iced::futures::channel::mpsc::unbounded::<Message>();

                if let Err(err) = crate::relaunch::start_listener({
                    let tx = tx.clone();
                    move |files| {
                        let _ = tx.unbounded_send(Message::RelaunchRequested(files));
                    }
                }) {
                    log::warn!("Failed to start relaunch listener: {err}");
                }

                while let Some(message) = rx.next().await {
                    let _ = output.send(message).await;
                }
            },
        )
    })
}

#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
pub(crate) fn relaunch_subscription() -> Subscription<Message> {
    Subscription::none()
}

pub(crate) fn file_hover_subscription() -> Subscription<Message> {
    

    window::events().filter_map(|(_id, event)| match event {
        window::Event::FileHovered(_) => Some(Message::MainScreen(install::Message::FilesHovered)),
        window::Event::FilesHoveredLeft => {
            Some(Message::MainScreen(install::Message::FilesHoveredLeft))
        }
        window::Event::FileDropped(path) => {
            Some(Message::MainScreen(install::Message::FilesDropped(vec![
                path,
            ])))
        }
        _ => None,
    })
}

pub(crate) fn installation_progress_listener(
    progress_rx: Option<Arc<std::sync::Mutex<std::sync::mpsc::Receiver<InstallEvent>>>>,
) -> Subscription<InstallEvent> {
    match progress_rx {
        Some(rx) => {
            struct State {
                rx: Arc<std::sync::Mutex<std::sync::mpsc::Receiver<InstallEvent>>>,
            }

            impl std::hash::Hash for State {
                fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
                    Arc::as_ptr(&self.rx).hash(state);
                }
            }

            let state = State { rx };
            Subscription::run_with(state, |state| {
                let rx = state.rx.clone();
                iced::stream::channel(
                    100,
                    move |mut output: iced::futures::channel::mpsc::Sender<InstallEvent>| async move {
                        use iced::futures::{SinkExt, StreamExt};

                        let (tx, mut rx_stream) =
                            iced::futures::channel::mpsc::unbounded::<InstallEvent>();

                        let rx_thread = rx.clone();
                        std::thread::spawn(move || {
                            let Ok(events) = rx_thread.lock() else {
                                return;
                            };
                            // Ends when the install finishes and drops its sender.
                            while let Ok(event) = events.recv() {
                                if tx.unbounded_send(event).is_err() {
                                    break;
                                }
                            }
                        });

                        while let Some(message) = rx_stream.next().await {
                            let _ = output.send(message).await;
                        }
                    },
                )
            })
        }
        None => Subscription::none(),
    }
}

pub(crate) async fn run_installation(
    package: &ktool_utils::Package,
    device: Option<&Device>,
    options: &ktool_utils::SignerOptions,
    account: Option<&ktool_store::GsaAccount>,
    tx: &std::sync::mpsc::Sender<InstallEvent>,
) -> Result<InstallOutcome, String> {
    use ktool_core::{CertificateIdentity, developer::DeveloperSession};
    use ktool_utils::{Signer, SignerInstallMode, SignerMode};

    let package_file: Bundle;
    let mut certificate_serial = None;
    // Signing fills in the bundle ID; keep the options as the user chose them too.
    let requested_options = options;
    let mut options = options.clone();
    let send_step = |step: InstallStep, percent: i32| {
        let _ = tx.send(InstallEvent::Step(step, percent));
    };

    send_step(InstallStep::Prepare, 10);

    match options.mode {
        SignerMode::Pem => {
            let Some(account) = account else {
                return Err(t!("install_error_gsa_required").to_string());
            };

            send_step(InstallStep::VerifyAccount, 20);

            let session = DeveloperSession::new(
                account.adsid().clone(),
                account.xcode_gs_token().map_err(|e| e.to_string())?,
                crate::defaults::anisette_config(),
            )
            .await
            .map_err(|e| e.to_string())?;

            let teams_response = session.qh_list_teams().await.map_err(|e| e.to_string())?;

            if teams_response.teams.is_empty() {
                return Err(t!("install_error_no_teams").to_string());
            }

            let team_id = account.team_id();

            if !team_id.is_empty() && !teams_response.teams.iter().any(|t| &t.team_id == team_id) {
                return Err(
                    t!("install_error_team_not_found", team = team_id.to_string()).to_string(),
                );
            }

            let team_id = if team_id.is_empty() {
                &teams_response.teams[0].team_id
            } else {
                team_id
            };

            let mut on_certificate_reset = || crate::certificate_reset::confirm();
            let identity = CertificateIdentity::new_with_session(
                &session,
                crate::defaults::get_data_path(),
                None,
                team_id,
                false,
                Some(&mut on_certificate_reset),
            )
            .await
            .map_err(|e| e.to_string())?;

            send_step(InstallStep::RegisterDevice, 30);

            if let Some(dev) = &device {
                session
                    .qh_ensure_device(team_id, &dev.name, &dev.udid)
                    .await
                    .map_err(|e| e.to_string())?;
            }

            send_step(InstallStep::Extract, 50);

            certificate_serial = identity.serial_number.clone();
            let mut signer = Signer::new(Some(identity), options.clone());

            let bundle = package.get_package_bundle().map_err(|e| e.to_string())?;

            send_step(InstallStep::Sign, 70);

            signer
                .modify_bundle(&bundle, &Some(team_id.clone()))
                .await
                .map_err(|e| e.to_string())?;
            signer
                .register_bundle(&bundle, &session, team_id, false)
                .await
                .map_err(|e| e.to_string())?;
            signer
                .sign_bundle(&bundle)
                .await
                .map_err(|e| e.to_string())?;

            options = signer.options.clone();
            package_file = bundle;
        }
        SignerMode::Certificate => {
            send_step(InstallStep::VerifyAccount, 20);
            let store_path = crate::defaults::get_data_path().join("accounts.json");
            let store = ktool_store::AccountStore::load(&Some(store_path))
                .await
                .map_err(|e| e.to_string())?;
            let cert_profile = store
                .selected_cert()
                .ok_or_else(|| {
                    "No .p12 certificate profile selected. Add one in Settings → Offline Certificates."
                        .to_string()
                })?;

            let p12_bytes = std::fs::read(&cert_profile.p12_path)
                .map_err(|e| format!("Could not read .p12 file: {e}"))?;
            let password = cert_profile.load_password().map_err(|e| e.to_string())?;
            let identity = CertificateIdentity::from_p12(&p12_bytes, &password)
                .map_err(|e| e.to_string())?;
            let cert_info = identity.info().map_err(|e| e.to_string())?;
            if cert_info.is_expired {
                return Err(format!(
                    "Selected certificate expired on {}. Import a valid .p12 in Settings.",
                    cert_info.expires_at
                ));
            }
            let ocsp = ktool_core::check_revocation(&identity).await;
            let today = chrono::Utc::now().format("%Y-%m-%d").to_string();
            if !matches!(ocsp, ktool_core::RevocationStatus::Unknown(_)) {
                let store_path = crate::defaults::get_data_path().join("accounts.json");
                if let Ok(mut mut_store) =
                    ktool_store::AccountStore::load(&Some(store_path)).await
                {
                    let _ = mut_store.update_cert_revocation_sync(
                        &cert_profile.id,
                        ocsp.code().to_string(),
                        ocsp.detail(),
                        today,
                    );
                }
            }
            if let ktool_core::RevocationStatus::Revoked { reason, revoked_at } = ocsp {
                return Err(format!(
                    "Selected certificate '{}' is revoked by Apple ({}{}). iOS will reject it with 0xe8008018. Import a valid, non-revoked certificate or sign in with Apple ID.",
                    cert_info.common_name,
                    reason.as_deref().unwrap_or("revoked"),
                    revoked_at
                        .as_deref()
                        .map(|t| format!(", since {t}"))
                        .unwrap_or_default()
                ));
            }

            let provision = ktool_core::MobileProvision::load_with_path(&cert_profile.provision_path)
                .map_err(|e| format!("Could not read .mobileprovision file: {e}"))?;
            let prov_info = provision.inspect().map_err(|e| e.to_string())?;
            if prov_info.is_expired {
                return Err(format!(
                    "Selected provisioning profile expired on {}.",
                    prov_info.expires_at
                ));
            }
            if matches!(options.install_mode, SignerInstallMode::Install)
                && prov_info.profile_kind == ktool_core::ProfileKind::AppStore
            {
                return Err(format!(
                    "Provisioning profile '{}' is an App Store distribution profile and cannot be installed directly over USB. Use a Development, Ad-Hoc, or Enterprise profile (or switch to Export).",
                    prov_info.name
                ));
            }
            if let Some(cert) = &identity.cert
                && let Ok(cert_der) = cert.encode_der()
                && matches!(provision.includes_certificate(&cert_der), Ok(false))
            {
                return Err(format!(
                    "The .p12 certificate '{}' does not match provisioning profile '{}'. Import a matching .p12 + .mobileprovision pair.",
                    cert_info.common_name, prov_info.name
                ));
            }
            if matches!(options.install_mode, SignerInstallMode::Install)
                && let Some(dev) = &device
                && !provision.allows_device(&dev.udid)
            {
                return Err(format!(
                    "Device {} ({}) is not included in {} provisioning profile '{}'.",
                    dev.name, dev.udid, prov_info.profile_kind, prov_info.name
                ));
            }

            // Explicit (non-wildcard) profiles only authorize their exact App ID.
            // Override missing or mismatched bundle IDs (e.g., stale Apple ID `.TEAMID` presets).
            if !prov_info.is_wildcard
                && let Some(profile_app_id) = prov_info.app_id.clone()
                && !profile_app_id.is_empty()
                && profile_app_id != "*"
            {
                let needs_override = options
                    .custom_identifier
                    .as_deref()
                    .is_none_or(|cid| !provision.matches_bundle_id(cid));
                if needs_override {
                    log::info!(
                        "Matching explicit profile bundle ID: {profile_app_id}"
                    );
                    options.custom_identifier = Some(profile_app_id);
                }
            }

            send_step(InstallStep::Extract, 40);
            certificate_serial = identity.serial_number.clone();
            let mut signer = Signer::new(Some(identity), options.clone());
            signer.provisioning_files.push(provision);

            let bundle = package.get_package_bundle().map_err(|e| e.to_string())?;
            if prov_info.is_wildcard {
                let effective_id = options
                    .custom_identifier
                    .clone()
                    .or_else(|| bundle.get_bundle_identifier())
                    .unwrap_or_default();
                if !effective_id.is_empty() && !signer.provisioning_files[0].matches_bundle_id(&effective_id) {
                    return Err(format!(
                        "Bundle ID '{effective_id}' does not match provisioning profile '{}' ({}).",
                        prov_info.name,
                        prov_info.app_id.as_deref().unwrap_or("*")
                    ));
                }
            }
            send_step(InstallStep::Sign, 62);
            signer
                .modify_bundle(&bundle, &prov_info.team_id)
                .await
                .map_err(|e| e.to_string())?;
            signer.sign_bundle(&bundle).await.map_err(|e| e.to_string())?;

            // Pre-install the provisioning profile via MisagentClient on USB devices before app install
            // so Enterprise/Ad-Hoc/Dev profiles are registered immediately alongside embedded.mobileprovision.
            if matches!(options.install_mode, SignerInstallMode::Install)
                && let Some(dev) = &device
                && !dev.is_mac
                && let Some(prov) = signer.provisioning_files.first()
                && let Err(e) = dev.install_profile(prov).await
            {
                log::warn!("Could not pre-install provisioning profile via misagent: {e}");
            }

            options = signer.options.clone();
            package_file = bundle;
        }
        SignerMode::AppStoreConnect => {
            send_step(InstallStep::VerifyAccount, 20);
            let store_path = crate::defaults::get_data_path().join("accounts.json");
            let store = ktool_store::AccountStore::load(&Some(store_path))
                .await
                .map_err(|e| e.to_string())?;
            let key_profile = store
                .selected_asc_key()
                .ok_or_else(|| {
                    "No App Store Connect .p8 API key selected. Add one in Settings → App Store Connect API."
                        .to_string()
                })?;
            let p8_pem = std::fs::read_to_string(&key_profile.p8_path)
                .map_err(|e| format!("Could not read .p8 file: {e}"))?;
            let asc = ktool_core::developer::AppStoreConnectClient::new(
                &key_profile.key_id,
                &key_profile.issuer_id,
                &p8_pem,
            )
            .map_err(|e| e.to_string())?;

            send_step(InstallStep::RegisterDevice, 35);
            let bundle = package.get_package_bundle().map_err(|e| e.to_string())?;
            let dev = device.as_ref().ok_or_else(|| {
                "Connect a device to provision a profile via App Store Connect API.".to_string()
            })?;
            let bundle_id = options
                .custom_identifier
                .clone()
                .or_else(|| bundle.get_bundle_identifier())
                .ok_or_else(|| "Could not determine bundle identifier for app.".to_string())?;
            let app_name = options
                .custom_name
                .clone()
                .or_else(|| bundle.get_name())
                .unwrap_or_else(|| "kTool App".to_string());

            let (identity, provision) = asc
                .ensure_signing_assets(
                    &crate::defaults::get_data_path(),
                    &bundle_id,
                    &app_name,
                    &dev.udid,
                    &dev.name,
                )
                .await
                .map_err(|e| e.to_string())?;
            let prov_info = provision.inspect().map_err(|e| e.to_string())?;

            send_step(InstallStep::Sign, 70);
            certificate_serial = identity.serial_number.clone();
            let mut signer = Signer::new(Some(identity), options.clone());
            signer.provisioning_files.push(provision);
            signer
                .modify_bundle(&bundle, &prov_info.team_id)
                .await
                .map_err(|e| e.to_string())?;
            signer.sign_bundle(&bundle).await.map_err(|e| e.to_string())?;

            if matches!(options.install_mode, SignerInstallMode::Install)
                && !dev.is_mac
                && let Some(prov) = signer.provisioning_files.first()
                && let Err(e) = dev.install_profile(prov).await
            {
                log::warn!("Could not pre-install ASC provisioning profile via misagent: {e}");
            }

            options = signer.options.clone();
            package_file = bundle;
        }
        SignerMode::Adhoc => {
            send_step(InstallStep::Extract, 50);

            let mut signer = Signer::new(None, options.clone());

            let bundle = package.get_package_bundle().map_err(|e| e.to_string())?;

            send_step(InstallStep::Sign, 70);

            signer
                .modify_bundle(&bundle, &None)
                .await
                .map_err(|e| e.to_string())?;
            signer
                .sign_bundle(&bundle)
                .await
                .map_err(|e| e.to_string())?;

            options = signer.options.clone();
            package_file = bundle;
        }
        _ => {
            send_step(InstallStep::Extract, 50);

            let bundle = package.get_package_bundle().map_err(|e| e.to_string())?;

            package_file = bundle;
        }
    }

    let outcome: InstallOutcome;

    match options.install_mode {
        SignerInstallMode::Install => {
            if let Some(dev) = &device {
                send_step(InstallStep::Send, 74);

                if !dev.is_mac {
                    let tx_clone = tx.clone();
                    dev.install_app(package_file.bundle_dir(), move |progress: i32| {
                        let tx = tx_clone.clone();
                        Box::pin(async move {
                            let _ = tx.send(InstallEvent::Step(
                                InstallStep::Install,
                                74 + (progress.clamp(0, 100) / 5),
                            ));
                        })
                    })
                    .await
                    .map_err(|e| t!("install_error_install", error = e.to_string()).to_string())?;

                    if options.app.supports_pairing_file()
                        && let (Some(custom_identifier), Some(pairing_file_bundle_path)) = (
                            options.custom_identifier.as_ref(),
                            options.app.pairing_file_path(),
                        ) {
                            if let Err(e) = dev
                                .install_pairing_record(
                                    custom_identifier,
                                    pairing_file_bundle_path,
                                )
                                .await
                            {
                                log::warn!("Failed to install the pairing file: {e}");
                            }
                        }
                } else {
                    send_step(InstallStep::Install, 90);

                    ktool_utils::install_app_mac(package_file.bundle_dir())
                        .await
                        .map_err(|e| e.to_string())?;
                }
            } else {
                return Err(t!("install_error_no_device").to_string());
            }
            outcome = InstallOutcome::Installed;
        }
        SignerInstallMode::Export => {
            send_step(InstallStep::Export, 90);

            let archive_path = package
                .get_archive_based_on_path(package_file.bundle_dir())
                .map_err(|e| e.to_string())?;

            let file = rfd::AsyncFileDialog::new()
                .set_title(t!("install_save_package_as"))
                .set_file_name(
                    archive_path
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("package.ipa"),
                )
                .save_file()
                .await;

            match file {
                Some(save_path) => {
                    tokio::fs::copy(&archive_path, save_path.path())
                        .await
                        .map_err(|e| e.to_string())?;
                    outcome = InstallOutcome::Exported(save_path.path().to_path_buf());
                }
                None => {
                    outcome = InstallOutcome::ExportCancelled;
                }
            }
        }
    }

    // Exports and cancelled exports have no installed app to keep alive.
    if options.refresh
        && options.mode == SignerMode::Pem
        && matches!(outcome, InstallOutcome::Installed)
        && let (Some(dev), Some(account)) = (device, account)
    {
        send_step(InstallStep::SaveForRefresh, 95);

        let original_name = package_file
            .bundle_dir()
            .file_name()
            .unwrap()
            .to_string_lossy();
        let uuid = uuid::Uuid::new_v4();
        let dest_name = if let Some(dot_pos) = original_name.rfind('.') {
            let (name, ext) = original_name.split_at(dot_pos);
            format!("{}-{}{}", name, uuid, ext)
        } else {
            format!("{}-{}", original_name, uuid)
        };
        let copy_path = get_data_path().join("refresh_store").join(dest_name);

        let saved = save_for_refresh(
            &package_file,
            &copy_path,
            dev,
            account,
            requested_options,
            certificate_serial,
        )
        .await;
        if saved.is_err() {
            tokio::fs::remove_dir_all(&copy_path).await.ok();
        }
        saved?;
    } else if matches!(outcome, InstallOutcome::Installed)
        && let (Some(dev), Some(bundle_id)) = (device, package_file.get_bundle_identifier())
        // A refresh would put the version installed before this one back.
        && let Err(e) = crate::refresh::forget_app(&dev.udid, &bundle_id)
    {
        log::warn!("Failed to forget the previous version: {e}");
    }

    Ok(outcome)
}

/// Copies the signed app to `copy_path` and enrols it in auto-refresh.
async fn save_for_refresh(
    package_file: &Bundle,
    copy_path: &std::path::Path,
    dev: &Device,
    account: &ktool_store::GsaAccount,
    options: &ktool_utils::SignerOptions,
    certificate_serial: Option<String>,
) -> Result<(), String> {
    use ktool_core::MobileProvision;

    ktool_utils::copy_dir_recursively(package_file.bundle_dir(), copy_path)
        .await
        .map_err(|e| e.to_string())?;

    let provision = MobileProvision::load_with_path(&copy_path.join("embedded.mobileprovision"))
        .map_err(|e| e.to_string())?;
    let expires_at = provision
        .expiration_date()
        .to_xml_format()
        .parse::<chrono::DateTime<chrono::Utc>>()
        .unwrap_or_else(|_| chrono::Utc::now() + chrono::Duration::days(4));

    let refresh_app = ktool_store::RefreshApp {
        name: package_file.get_name(),
        bundle_id: package_file.get_bundle_identifier(),
        path: copy_path.to_path_buf(),
        scheduled_refresh: expires_at - chrono::Duration::days(3),
        expires_at: Some(expires_at),
        last_refreshed: None,
        last_error: None,
        failure_count: 0,
        next_attempt: None,
        enabled: true,
        account: Some(account.email().clone()),
        single_profile: options.embedding.single_profile,
        certificate_serial,
        options: Some(options.clone()),
    };

    // Load from disk now: the refresh daemon may have written during the install.
    let store_path = Some(get_data_path().join("accounts.json"));
    let mut store = ktool_store::AccountStore::load(&store_path)
        .await
        .map_err(|e| e.to_string())?;
    let mut refresh_device = store
        .get_refresh_device(&dev.udid)
        .cloned()
        .unwrap_or_else(|| ktool_store::RefreshDevice {
            udid: dev.udid.clone(),
            name: dev.name.clone(),
            account: account.email().clone(),
            apps: Vec::new(),
            is_mac: dev.is_mac,
        });

    let existing = refresh_device
        .apps
        .iter_mut()
        .find(|a| a.bundle_id == refresh_app.bundle_id);
    let replaced = match existing {
        Some(app) => Some(std::mem::replace(app, refresh_app).path),
        None => {
            refresh_device.apps.push(refresh_app);
            None
        }
    };

    store
        .add_or_update_refresh_device_sync(refresh_device)
        .map_err(|e| e.to_string())?;

    // The replaced copy is stale; delete it, but only inside our refresh store.
    if let Some(old_path) = replaced
        && old_path.starts_with(get_data_path().join("refresh_store"))
        && let Err(e) = tokio::fs::remove_dir_all(&old_path).await
    {
        log::warn!("Failed to delete old refresh copy at {old_path:?}: {e}");
    }

    Ok(())
}

#[allow(dead_code)]
pub(crate) async fn export_certificate(
    account: ktool_store::GsaAccount,
) -> Result<Option<std::path::PathBuf>, String> {
    use ktool_core::{CertificateIdentity, developer::DeveloperSession};

    let session = DeveloperSession::new(
        account.adsid().clone(),
        account.xcode_gs_token().map_err(|e| e.to_string())?,
        crate::defaults::anisette_config(),
    )
    .await
    .map_err(|e| e.to_string())?;

    let teams_response = session.qh_list_teams().await.map_err(|e| e.to_string())?;

    if teams_response.teams.is_empty() {
        return Err(t!("install_error_no_teams").to_string());
    }

    let team_id = account.team_id();

    if !team_id.is_empty() && !teams_response.teams.iter().any(|t| &t.team_id == team_id) {
        return Err(t!("install_error_team_not_found", team = team_id.to_string()).to_string());
    }

    let team_id = if team_id.is_empty() {
        &teams_response.teams[0].team_id
    } else {
        team_id
    };

    let mut on_certificate_reset = crate::certificate_reset::confirm;
    let identity = CertificateIdentity::new_with_session(
        &session,
        crate::defaults::get_data_path(),
        None,
        team_id,
        true,
        Some(&mut on_certificate_reset),
    )
    .await
    .map_err(|e| e.to_string())?;

    let Some(p12_data) = identity.p12_data else {
        return Err(t!("install_error_missing_p12").to_string());
    };

    let file = rfd::AsyncFileDialog::new()
        .set_title(t!("install_save_certificate_as"))
        .set_file_name(format!("{}_certificate.p12", team_id))
        .save_file()
        .await;

    if let Some(save_path) = file {
        ktool_core::write_private(save_path.path(), &p12_data)
            .map_err(|e| e.to_string())?;
        return Ok(Some(save_path.path().to_path_buf()));
    }

    Ok(None)
}

pub(crate) async fn fetch_teams(
    account: &ktool_store::GsaAccount,
) -> Result<Vec<crate::screen::settings::Team>, String> {
    use ktool_core::developer::DeveloperSession;

    let session = DeveloperSession::new(
        account.adsid().clone(),
        account.xcode_gs_token().map_err(|e| e.to_string())?,
        crate::defaults::anisette_config(),
    )
    .await
    .map_err(|e| e.to_string())?;

    let teams_response = session.qh_list_teams().await.map_err(|e| e.to_string())?;

    Ok(teams_response
        .teams
        .into_iter()
        .map(|t| crate::screen::settings::Team {
            name: t.name,
            id: t.team_id,
        })
        .collect())
}

/// Lightweight 250ms UI pulse emitted only while an interactive login or
/// loopback browser auth session is actively running.
pub(crate) fn auth_pulse_subscription() -> Subscription<Message> {
    Subscription::run(|| {
        iced::stream::channel(
            4,
            |mut output: iced::futures::channel::mpsc::Sender<Message>| async move {
                use iced::futures::SinkExt;
                let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
                std::thread::spawn(move || {
                    loop {
                        std::thread::sleep(std::time::Duration::from_millis(250));
                        if tx.send(()).is_err() {
                            break;
                        }
                    }
                });
                while rx.recv().await.is_some() {
                    if output.send(Message::AuthPulse).await.is_err() {
                        break;
                    }
                }
            },
        )
    })
}

/// Periodic 10s tick emitted only while the My Apps screen is visible so
/// background daemon refresh results appear live without manual navigation.
pub(crate) fn apps_refresh_tick_subscription() -> Subscription<Message> {
    Subscription::run(|| {
        iced::stream::channel(
            2,
            |mut output: iced::futures::channel::mpsc::Sender<Message>| async move {
                use iced::futures::SinkExt;
                let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
                std::thread::spawn(move || {
                    loop {
                        std::thread::sleep(std::time::Duration::from_secs(10));
                        if tx.send(()).is_err() {
                            break;
                        }
                    }
                });
                while rx.recv().await.is_some() {
                    if output
                        .send(Message::AppsScreen(crate::screen::apps::Message::Tick))
                        .await
                        .is_err()
                    {
                        break;
                    }
                }
            },
        )
    })
}

/// Vsync-aligned frame subscription (`iced::window::frames`) active ONLY while
/// transitions, hover animations, spinners, or live progress rings are running.
/// Zero idle CPU when settled or hidden in tray.
pub(crate) fn anim_tick_subscription() -> Subscription<Message> {
    window::frames().map(Message::AnimFrame)
}
