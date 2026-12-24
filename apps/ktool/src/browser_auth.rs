//! Real-time loopback browser sign-in flow (Antigravity-style).
//!
//! Spins up a temporary HTTP + Server-Sent Events server bound strictly to
//! `127.0.0.1:<random_port>` protected by a random CSRF `state` token, opens
//! the user's default browser, and streams every real backend event live to
//! **both** the browser tab and the kTool desktop window:
//!   - Browser connection handshake (`GET /events?state=...`)
//!   - App Store Connect `.p8` verification (`POST /callback`)
//!   - Offline `.p12` + `.mobileprovision` validation (`POST /callback`)
//!   - Full Apple ID SRP login + live `LoginStage` timeline + in-browser 2FA
//!     (`POST /callback`, `POST /2fa`, `POST /2fa/action`) including SMS,
//!     automated voice call, trusted-device resend, and Apple's recovery URL.
//!
//! Note: Apple's "Sign in with iPhone" passkey QR flow only mints web cookies
//! on `icloud.com` (never GrandSlam/Xcode tokens), so the portal links open
//! Apple's official pages directly for `.p8`/`.p12` creation.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex as StdMutex, mpsc as std_mpsc};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde::{Deserialize, Serialize};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{broadcast, oneshot};
use uuid::Uuid;

use ktool_core::auth::{
    Account, LoginStage, TwoFactorAction, TwoFactorMethod, TwoFactorRequest,
};
use ktool_core::developer::AppStoreConnectClient;
use ktool_core::{CertificateIdentity, MobileProvision, write_private};
use ktool_store::{AscApiKeyProfile, CertificateProfile, GsaAccount};

const MAX_REQUEST_BYTES: usize = 10 * 1024 * 1024; // 10 MB cap for uploaded .p12/.mobileprovision

#[derive(Debug, Clone)]
pub enum BrowserAuthResult {
    AscKey(AscApiKeyProfile),
    Certificate(CertificateProfile),
    SignedInAccount(GsaAccount),
    Cancelled,
}

#[derive(Debug, Clone)]
pub enum BrowserAuthEvent {
    Listening { url: String },
    BrowserConnected,
    Stage { label: String, step: usize, total: usize },
    Validating { message: String },
    TwoFactorRequested(TwoFactorMethod),
    Error(String),
    Completed(BrowserAuthResult),
    Failed(String),
}

#[derive(Debug, Clone, Serialize)]
struct PhoneViewJson {
    id: u32,
    label: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum SseMessage {
    Connected { message: String },
    Stage { label: String, step: usize, total: usize },
    TwoFactor {
        method: String,
        phones: Vec<PhoneViewJson>,
        active_phone_id: Option<u32>,
        code_rejected: bool,
        status_message: Option<String>,
        delivery_error: Option<String>,
        cant_use_phone_url: Option<String>,
    },
    Error { message: String },
    Done { message: String },
    Cancelled { message: String },
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum CallbackPayload {
    Asc {
        state: String,
        label: Option<String>,
        key_id: String,
        issuer_id: String,
        p8_content: String,
    },
    Cert {
        state: String,
        p12_name: String,
        p12_base64: String,
        p12_password: String,
        provision_name: String,
        provision_base64: String,
    },
    AppleId {
        state: String,
        email: String,
        password: String,
    },
}

#[derive(Deserialize)]
struct TwoFactorSubmitPayload {
    state: String,
    code: String,
}

#[derive(Deserialize)]
struct TwoFactorActionPayload {
    state: String,
    action: String,
    phone_id: Option<u32>,
}

#[derive(Deserialize)]
struct CancelPayload {
    state: String,
}

/// Shared live session state backing concurrent HTTP + SSE connections.
struct Session {
    expected_state: String,
    data_dir: PathBuf,
    emit: Arc<dyn Fn(BrowserAuthEvent) + Send + Sync>,
    sse_tx: broadcast::Sender<SseMessage>,
    finish_tx: StdMutex<Option<oneshot::Sender<BrowserAuthResult>>>,
    two_factor_tx: StdMutex<Option<std_mpsc::Sender<Result<TwoFactorAction, String>>>>,
    apple_login_active: StdMutex<bool>,
    browser_connected: StdMutex<bool>,
}

impl Session {
    fn send_sse(&self, msg: SseMessage) {
        let _ = self.sse_tx.send(msg);
    }

    fn finish(&self, result: BrowserAuthResult) {
        if let Some(tx) = self.finish_tx.lock().ok().and_then(|mut g| g.take()) {
            let _ = tx.send(result);
        }
    }

    fn send_two_factor_action(&self, action: Result<TwoFactorAction, String>) -> bool {
        let guard = self.two_factor_tx.lock().ok();
        if let Some(tx) = guard.as_ref().and_then(|g| g.as_ref()) {
            tx.send(action).is_ok()
        } else {
            false
        }
    }

    fn set_two_factor_tx(&self, tx: Option<std_mpsc::Sender<Result<TwoFactorAction, String>>>) {
        if let Ok(mut guard) = self.two_factor_tx.lock() {
            *guard = tx;
        }
    }
}

/// Handle returned to the desktop UI to cleanly cancel an active loopback session.
#[derive(Clone)]
pub struct BrowserAuthControl {
    cancel_tx: Arc<StdMutex<Option<oneshot::Sender<()>>>>,
    two_factor_tx: Arc<StdMutex<Option<std_mpsc::Sender<Result<TwoFactorAction, String>>>>>,
}

impl BrowserAuthControl {
    pub fn cancel(&self) {
        if let Some(tx) = self.cancel_tx.lock().ok().and_then(|mut g| g.take()) {
            let _ = tx.send(());
        }
        if let Ok(mut guard) = self.two_factor_tx.lock()
            && let Some(tx) = guard.take()
        {
            let _ = tx.send(Err("Cancelled".to_string()));
        }
    }
}

/// Starts the loopback server, returns the live control handle immediately,
/// and runs until a valid credential/account completes or cancellation occurs.
pub async fn run_browser_auth(
    data_dir: PathBuf,
    cancel_rx: oneshot::Receiver<()>,
    shared_2fa_tx: Arc<StdMutex<Option<std_mpsc::Sender<Result<TwoFactorAction, String>>>>>,
    emit: impl Fn(BrowserAuthEvent) + Send + Sync + 'static,
) {
    let listener = match TcpListener::bind("127.0.0.1:0").await {
        Ok(l) => l,
        Err(e) => {
            emit(BrowserAuthEvent::Failed(format!(
                "Could not start local browser callback server: {e}"
            )));
            return;
        }
    };

    let port = match listener.local_addr() {
        Ok(addr) => addr.port(),
        Err(e) => {
            emit(BrowserAuthEvent::Failed(format!(
                "Could not inspect callback server port: {e}"
            )));
            return;
        }
    };

    let state = Uuid::new_v4().to_string();
    let url = format!("http://127.0.0.1:{port}/?state={state}");
    emit(BrowserAuthEvent::Listening { url: url.clone() });
    let _ = open::that(&url);

    let result = serve_session(listener, state, data_dir, cancel_rx, shared_2fa_tx, emit).await;
    let _ = result;
}

/// Core server runner separated from `open::that` so integration tests can drive
/// the full HTTP + SSE flow cleanly without opening a desktop browser window.
pub async fn serve_session(
    listener: TcpListener,
    expected_state: String,
    data_dir: PathBuf,
    mut cancel_rx: oneshot::Receiver<()>,
    shared_2fa_tx: Arc<StdMutex<Option<std_mpsc::Sender<Result<TwoFactorAction, String>>>>>,
    emit: impl Fn(BrowserAuthEvent) + Send + Sync + 'static,
) -> BrowserAuthResult {
    let emit: Arc<dyn Fn(BrowserAuthEvent) + Send + Sync> = Arc::new(emit);
    let (sse_tx, _) = broadcast::channel::<SseMessage>(64);
    let (finish_tx, mut finish_rx) = oneshot::channel::<BrowserAuthResult>();

    let session = Arc::new(Session {
        expected_state,
        data_dir,
        emit: emit.clone(),
        sse_tx,
        finish_tx: StdMutex::new(Some(finish_tx)),
        two_factor_tx: StdMutex::new(None),
        apple_login_active: StdMutex::new(false),
        browser_connected: StdMutex::new(false),
    });

    let final_result = loop {
        tokio::select! {
            _ = &mut cancel_rx => {
                session.send_two_factor_action(Err("Cancelled".to_string()));
                session.send_sse(SseMessage::Cancelled {
                    message: "Sign-in cancelled in kTool.".to_string(),
                });
                break BrowserAuthResult::Cancelled;
            }
            res = &mut finish_rx => {
                break res.unwrap_or(BrowserAuthResult::Cancelled);
            }
            accepted = listener.accept() => {
                let Ok((stream, _)) = accepted else { continue };
                let session_clone = session.clone();
                let shared_2fa_clone = shared_2fa_tx.clone();
                tokio::spawn(async move {
                    handle_connection(stream, session_clone, shared_2fa_clone).await;
                });
            }
        }
    };

    // Give any in-flight SSE/JSON response a brief moment to flush before exiting.
    tokio::time::sleep(std::time::Duration::from_millis(80)).await;
    if let Ok(mut guard) = shared_2fa_tx.lock() {
        *guard = None;
    }
    (emit)(BrowserAuthEvent::Completed(final_result.clone()));
    final_result
}

/// Convenience constructor returning a `BrowserAuthControl` paired with its cancel receiver.
pub fn new_control() -> (
    BrowserAuthControl,
    oneshot::Receiver<()>,
    Arc<StdMutex<Option<std_mpsc::Sender<Result<TwoFactorAction, String>>>>>,
) {
    let (cancel_tx, cancel_rx) = oneshot::channel();
    let shared_2fa_tx = Arc::new(StdMutex::new(None));
    let control = BrowserAuthControl {
        cancel_tx: Arc::new(StdMutex::new(Some(cancel_tx))),
        two_factor_tx: shared_2fa_tx.clone(),
    };
    (control, cancel_rx, shared_2fa_tx)
}

async fn handle_connection(
    mut stream: TcpStream,
    session: Arc<Session>,
    shared_2fa_tx: Arc<StdMutex<Option<std_mpsc::Sender<Result<TwoFactorAction, String>>>>>,
) {
    let Some((method, target, body)) = read_http_request(&mut stream).await else {
        return;
    };

    let (path, query) = target
        .split_once('?')
        .map(|(p, q)| (p, q))
        .unwrap_or((target.as_str(), ""));

    if method == "GET" && path == "/" {
        let html = build_portal_html(&session.expected_state);
        write_response(
            &mut stream,
            "200 OK",
            "text/html; charset=utf-8",
            html.as_bytes(),
        )
        .await;
        return;
    }

    if method == "GET" && path == "/events" {
        let state_param = query_param(query, "state");
        if state_param.as_deref() != Some(session.expected_state.as_str()) {
            write_json_response(
                &mut stream,
                "403 Forbidden",
                serde_json::json!({ "ok": false, "error": "Invalid session token." }),
            )
            .await;
            return;
        }
        handle_sse(stream, session).await;
        return;
    }

    if method == "POST" && path == "/callback" {
        let payload: CallbackPayload = match serde_json::from_slice(&body) {
            Ok(p) => p,
            Err(e) => {
                write_json_response(
                    &mut stream,
                    "400 Bad Request",
                    serde_json::json!({ "ok": false, "error": format!("Invalid request payload: {e}") }),
                )
                .await;
                return;
            }
        };

        let incoming_state = match &payload {
            CallbackPayload::Asc { state, .. }
            | CallbackPayload::Cert { state, .. }
            | CallbackPayload::AppleId { state, .. } => state.as_str(),
        };

        if incoming_state != session.expected_state {
            write_json_response(
                &mut stream,
                "403 Forbidden",
                serde_json::json!({ "ok": false, "error": "Invalid session token. Reload the page from kTool." }),
            )
            .await;
            return;
        }

        match payload {
            CallbackPayload::AppleId {
                email, password, ..
            } => {
                let email = email.trim().to_string();
                if email.is_empty() || password.is_empty() {
                    write_json_response(
                        &mut stream,
                        "400 Bad Request",
                        serde_json::json!({ "ok": false, "error": "Email and password are both required." }),
                    )
                    .await;
                    return;
                }

                let already_active = {
                    let mut guard = session.apple_login_active.lock().unwrap();
                    if *guard {
                        true
                    } else {
                        *guard = true;
                        false
                    }
                };
                if already_active {
                    write_json_response(
                        &mut stream,
                        "409 Conflict",
                        serde_json::json!({ "ok": false, "error": "An Apple ID sign-in is already in progress." }),
                    )
                    .await;
                    return;
                }

                write_json_response(
                    &mut stream,
                    "202 Accepted",
                    serde_json::json!({ "ok": true, "streaming": true }),
                )
                .await;

                start_live_apple_login(session, shared_2fa_tx, email, password);
                return;
            }
            other => {
                match process_non_apple_payload(other, &session).await {
                    Ok((result, message)) => {
                        session.send_sse(SseMessage::Done {
                            message: message.clone(),
                        });
                        write_json_response(
                            &mut stream,
                            "200 OK",
                            serde_json::json!({ "ok": true, "message": message }),
                        )
                        .await;
                        session.finish(result);
                    }
                    Err(err) => {
                        session.send_sse(SseMessage::Error {
                            message: err.clone(),
                        });
                        (session.emit)(BrowserAuthEvent::Error(err.clone()));
                        write_json_response(
                            &mut stream,
                            "400 Bad Request",
                            serde_json::json!({ "ok": false, "error": err }),
                        )
                        .await;
                    }
                }
                return;
            }
        }
    }

    if method == "POST" && path == "/2fa" {
        let payload: TwoFactorSubmitPayload = match serde_json::from_slice(&body) {
            Ok(p) => p,
            Err(e) => {
                write_json_response(
                    &mut stream,
                    "400 Bad Request",
                    serde_json::json!({ "ok": false, "error": format!("Invalid 2FA payload: {e}") }),
                )
                .await;
                return;
            }
        };
        if payload.state != session.expected_state {
            write_json_response(
                &mut stream,
                "403 Forbidden",
                serde_json::json!({ "ok": false, "error": "Invalid session token." }),
            )
            .await;
            return;
        }
        let code = payload.code.trim().to_string();
        if code.is_empty() {
            write_json_response(
                &mut stream,
                "400 Bad Request",
                serde_json::json!({ "ok": false, "error": "Enter the 6-digit verification code." }),
            )
            .await;
            return;
        }
        if session.send_two_factor_action(Ok(TwoFactorAction::SubmitCode(code))) {
            write_json_response(
                &mut stream,
                "200 OK",
                serde_json::json!({ "ok": true }),
            )
            .await;
        } else {
            write_json_response(
                &mut stream,
                "409 Conflict",
                serde_json::json!({ "ok": false, "error": "No active 2FA request." }),
            )
            .await;
        }
        return;
    }

    if method == "POST" && path == "/2fa/action" {
        let payload: TwoFactorActionPayload = match serde_json::from_slice(&body) {
            Ok(p) => p,
            Err(e) => {
                write_json_response(
                    &mut stream,
                    "400 Bad Request",
                    serde_json::json!({ "ok": false, "error": format!("Invalid action payload: {e}") }),
                )
                .await;
                return;
            }
        };
        if payload.state != session.expected_state {
            write_json_response(
                &mut stream,
                "403 Forbidden",
                serde_json::json!({ "ok": false, "error": "Invalid session token." }),
            )
            .await;
            return;
        }
        let action = match payload.action.as_str() {
            "sms" => payload.phone_id.map(TwoFactorAction::SendSms),
            "voice" => payload.phone_id.map(TwoFactorAction::SendVoice),
            "device" => Some(TwoFactorAction::ResendDevice),
            _ => None,
        };
        let Some(action) = action else {
            write_json_response(
                &mut stream,
                "400 Bad Request",
                serde_json::json!({ "ok": false, "error": "Unsupported 2FA delivery action." }),
            )
            .await;
            return;
        };
        if session.send_two_factor_action(Ok(action)) {
            write_json_response(
                &mut stream,
                "200 OK",
                serde_json::json!({ "ok": true }),
            )
            .await;
        } else {
            write_json_response(
                &mut stream,
                "409 Conflict",
                serde_json::json!({ "ok": false, "error": "No active 2FA request." }),
            )
            .await;
        }
        return;
    }

    if method == "POST" && path == "/cancel" {
        if let Ok(payload) = serde_json::from_slice::<CancelPayload>(&body)
            && payload.state == session.expected_state
        {
            session.send_two_factor_action(Err("Cancelled".to_string()));
            session.send_sse(SseMessage::Cancelled {
                message: "Sign-in cancelled.".to_string(),
            });
            write_json_response(
                &mut stream,
                "200 OK",
                serde_json::json!({ "ok": true }),
            )
            .await;
            session.finish(BrowserAuthResult::Cancelled);
            return;
        }
        write_json_response(
            &mut stream,
            "403 Forbidden",
            serde_json::json!({ "ok": false, "error": "Invalid session token." }),
        )
        .await;
        return;
    }

    write_response(&mut stream, "404 Not Found", "text/plain", b"Not Found").await;
}

async fn handle_sse(mut stream: TcpStream, session: Arc<Session>) {
    let mut rx = session.sse_tx.subscribe();
    let header = "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nCache-Control: no-cache\r\nConnection: keep-alive\r\nX-Accel-Buffering: no\r\n\r\n";
    if stream.write_all(header.as_bytes()).await.is_err() {
        return;
    }
    let _ = stream.flush().await;

    let first_connect = {
        let mut guard = session.browser_connected.lock().unwrap();
        if !*guard {
            *guard = true;
            true
        } else {
            false
        }
    };
    if first_connect {
        (session.emit)(BrowserAuthEvent::BrowserConnected);
    }

    let hello = SseMessage::Connected {
        message: "Connected to kTool in real time.".to_string(),
    };
    if write_sse_event(&mut stream, &hello).await.is_err() {
        return;
    }

    loop {
        tokio::select! {
            msg = rx.recv() => {
                match msg {
                    Ok(ev) => {
                        let done = matches!(ev, SseMessage::Done { .. } | SseMessage::Cancelled { .. });
                        if write_sse_event(&mut stream, &ev).await.is_err() || done {
                            return;
                        }
                    }
                    Err(broadcast::error::RecvError::Lagged(_)) => continue,
                    Err(broadcast::error::RecvError::Closed) => return,
                }
            }
            _ = tokio::time::sleep(std::time::Duration::from_secs(15)) => {
                if stream.write_all(b": ping\n\n").await.is_err() {
                    return;
                }
                let _ = stream.flush().await;
            }
        }
    }
}

async fn write_sse_event(stream: &mut TcpStream, msg: &SseMessage) -> std::io::Result<()> {
    let json = serde_json::to_string(msg).unwrap_or_else(|_| "{}".to_string());
    let frame = format!("data: {json}\n\n");
    stream.write_all(frame.as_bytes()).await?;
    stream.flush().await
}

fn start_live_apple_login(
    session: Arc<Session>,
    shared_2fa_tx: Arc<StdMutex<Option<std_mpsc::Sender<Result<TwoFactorAction, String>>>>>,
    email: String,
    password: String,
) {
    let (tx, rx) = std_mpsc::channel::<Result<TwoFactorAction, String>>();
    session.set_two_factor_tx(Some(tx.clone()));
    if let Ok(mut guard) = shared_2fa_tx.lock() {
        *guard = Some(tx);
    }

    std::thread::spawn(move || {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let anisette_config = crate::defaults::anisette_config();

        let stage_session = session.clone();
        let tfa_session = session.clone();
        let email_clone = email.clone();

        let account_result = rt.block_on(Account::login_with_progress(
            || Ok((email_clone.clone(), password.clone())),
            move |request: TwoFactorRequest| {
                let phones: Vec<(u32, String, String)> = request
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

                let phone_json: Vec<PhoneViewJson> = phones
                    .iter()
                    .map(|(id, dial, last_two)| {
                        let label = if !dial.is_empty() {
                            dial.clone()
                        } else if !last_two.is_empty() {
                            format!("••••••{last_two}")
                        } else {
                            "trusted number".to_string()
                        };
                        PhoneViewJson { id: *id, label }
                    })
                    .collect();

                let method_str = match request.method {
                    TwoFactorMethod::Device => "device",
                    TwoFactorMethod::Sms => "sms",
                    TwoFactorMethod::Voice => "voice",
                }
                .to_string();

                tfa_session.send_sse(SseMessage::TwoFactor {
                    method: method_str,
                    phones: phone_json,
                    active_phone_id: request.active_phone_id,
                    code_rejected: request.previous_code_rejected,
                    status_message: request.status_message.clone(),
                    delivery_error: request.delivery_error.clone(),
                    cant_use_phone_url: request.cant_use_phone_url.clone(),
                });

                (tfa_session.emit)(BrowserAuthEvent::TwoFactorRequested(request.method));

                match rx.recv() {
                    Ok(action) => action,
                    Err(_) => Err("Two-factor authentication cancelled.".to_string()),
                }
            },
            anisette_config,
            move |stage| {
                let (label, step, total) = describe_stage(&stage);
                stage_session.send_sse(SseMessage::Stage {
                    label: label.clone(),
                    step,
                    total,
                });
                (stage_session.emit)(BrowserAuthEvent::Stage { label, step, total });
            },
        ));

        session.set_two_factor_tx(None);
        if let Ok(mut guard) = shared_2fa_tx.lock() {
            *guard = None;
        }
        if let Ok(mut active) = session.apple_login_active.lock() {
            *active = false;
        }

        match account_result {
            Ok(account) => {
                let stage_label = "Saving developer session…".to_string();
                session.send_sse(SseMessage::Stage {
                    label: stage_label.clone(),
                    step: 5,
                    total: 5,
                });
                (session.emit)(BrowserAuthEvent::Stage {
                    label: stage_label,
                    step: 5,
                    total: 5,
                });

                match rt.block_on(ktool_store::account_from_session(email.clone(), account)) {
                    Ok(gsa) => {
                        let done_msg = format!("Signed in as {email}. Returning to kTool…");
                        session.send_sse(SseMessage::Done { message: done_msg });
                        session.finish(BrowserAuthResult::SignedInAccount(gsa));
                    }
                    Err(e) => {
                        let err = e.to_string();
                        session.send_sse(SseMessage::Error {
                            message: err.clone(),
                        });
                        (session.emit)(BrowserAuthEvent::Error(err));
                    }
                }
            }
            Err(e) => {
                let err = e.to_string();
                session.send_sse(SseMessage::Error {
                    message: err.clone(),
                });
                (session.emit)(BrowserAuthEvent::Error(err));
            }
        }
    });
}

fn describe_stage(stage: &LoginStage) -> (String, usize, usize) {
    match stage {
        LoginStage::ConnectingAnisette(url) => (format!("Connecting to {url}…"), 1, 5),
        LoginStage::AuthenticatingGrandSlam => {
            ("Authenticating with Apple GrandSlam (SRP)…".to_string(), 2, 5)
        }
        LoginStage::RetryingIdentity { attempt, max } => (
            format!("Rotating device identity ({attempt}/{max}) after Apple -29004…"),
            2,
            5,
        ),
        LoginStage::SendingTwoFactor(TwoFactorMethod::Device) => {
            ("Sending prompt to trusted Apple devices…".to_string(), 3, 5)
        }
        LoginStage::SendingTwoFactor(TwoFactorMethod::Sms) => {
            ("Requesting SMS verification code from Apple…".to_string(), 3, 5)
        }
        LoginStage::SendingTwoFactor(TwoFactorMethod::Voice) => (
            "Requesting automated phone call from Apple…".to_string(),
            3,
            5,
        ),
        LoginStage::WaitingForTwoFactor(_) => ("Waiting for verification code…".to_string(), 3, 5),
        LoginStage::VerifyingCode => ("Verifying security code with Apple…".to_string(), 4, 5),
        LoginStage::FinalizingSession => ("Loading developer session…".to_string(), 5, 5),
    }
}

async fn process_non_apple_payload(
    payload: CallbackPayload,
    session: &Session,
) -> Result<(BrowserAuthResult, String), String> {
    let creds_dir = session.data_dir.join("credentials");
    std::fs::create_dir_all(&creds_dir)
        .map_err(|e| format!("Could not create credentials folder: {e}"))?;

    match payload {
        CallbackPayload::Asc {
            label,
            key_id,
            issuer_id,
            p8_content,
            ..
        } => {
            let msg = "Verifying App Store Connect .p8 key with Apple…".to_string();
            session.send_sse(SseMessage::Stage {
                label: msg.clone(),
                step: 1,
                total: 2,
            });
            (session.emit)(BrowserAuthEvent::Validating { message: msg });

            let client = AppStoreConnectClient::new(&key_id, &issuer_id, &p8_content)
                .map_err(|e| e.to_string())?;
            let info = client.verify().await.map_err(|e| e.to_string())?;

            let save_msg = "Saving verified API key securely…".to_string();
            session.send_sse(SseMessage::Stage {
                label: save_msg.clone(),
                step: 2,
                total: 2,
            });
            (session.emit)(BrowserAuthEvent::Validating { message: save_msg });

            let safe_kid: String = key_id
                .trim()
                .chars()
                .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
                .collect();
            let p8_path = creds_dir.join(format!("AuthKey_{safe_kid}.p8"));
            write_private(&p8_path, p8_content.trim().as_bytes())
                .map_err(|e| format!("Failed to save .p8 key: {e}"))?;

            let profile_label = label
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| format!("ASC Key {safe_kid}"));
            let profile = AscApiKeyProfile::new(profile_label, key_id, issuer_id, p8_path);
            Ok((
                BrowserAuthResult::AscKey(profile),
                format!(
                    "Verified with Apple ({} device(s)). Connected to kTool.",
                    info.device_count
                ),
            ))
        }
        CallbackPayload::Cert {
            p12_name,
            p12_base64,
            p12_password,
            provision_name,
            provision_base64,
            ..
        } => {
            let msg = "Validating .p12 certificate and .mobileprovision profile…".to_string();
            session.send_sse(SseMessage::Stage {
                label: msg.clone(),
                step: 1,
                total: 2,
            });
            (session.emit)(BrowserAuthEvent::Validating { message: msg });

            let p12_bytes = STANDARD
                .decode(p12_base64.trim())
                .map_err(|_| "Invalid .p12 file encoding.".to_string())?;
            let prov_bytes = STANDARD
                .decode(provision_base64.trim())
                .map_err(|_| "Invalid .mobileprovision file encoding.".to_string())?;

            let (cert_info, cert_der_opt, ocsp_fut) = {
                let identity = CertificateIdentity::from_p12(&p12_bytes, &p12_password)
                    .map_err(|e| e.to_string())?;
                let cert_info = identity.info().map_err(|e| e.to_string())?;
                if cert_info.is_expired {
                    return Err(format!("Certificate expired on {}.", cert_info.expires_at));
                }
                let cert_der_opt = identity.cert.as_ref().and_then(|c| c.encode_der().ok());
                let ocsp_fut = ktool_core::check_revocation(&identity);
                (cert_info, cert_der_opt, ocsp_fut)
            };
            let ocsp = ocsp_fut.await;
            if let ktool_core::RevocationStatus::Revoked { reason, revoked_at } = &ocsp {
                return Err(format!(
                    "Certificate '{}' is revoked by Apple ({}{}). iOS will reject it with 0xe8008018.",
                    cert_info.common_name,
                    reason.as_deref().unwrap_or("revoked"),
                    revoked_at
                        .as_deref()
                        .map(|t| format!(", since {t}"))
                        .unwrap_or_default()
                ));
            }
            let provision = MobileProvision::load_with_bytes(prov_bytes.clone())
                .map_err(|e| e.to_string())?;
            let prov_info = provision.inspect().map_err(|e| e.to_string())?;
            if prov_info.is_expired {
                return Err(format!(
                    "Provisioning profile expired on {}.",
                    prov_info.expires_at
                ));
            }
            if let Some(cert_der) = &cert_der_opt
                && matches!(provision.includes_certificate(cert_der), Ok(false))
            {
                return Err(format!(
                    "The .p12 certificate '{}' does not match provisioning profile '{}'. Upload a matching pair.",
                    cert_info.common_name, prov_info.name
                ));
            }

            let save_msg = "Saving certificate securely to keyring…".to_string();
            session.send_sse(SseMessage::Stage {
                label: save_msg.clone(),
                step: 2,
                total: 2,
            });
            (session.emit)(BrowserAuthEvent::Validating { message: save_msg });

            let id_prefix = Uuid::new_v4().to_string();
            let clean_p12 = sanitize_filename(&p12_name, "cert.p12");
            let clean_prov = sanitize_filename(&provision_name, "profile.mobileprovision");
            let p12_path = creds_dir.join(format!("{id_prefix}_{clean_p12}"));
            let prov_path = creds_dir.join(format!("{id_prefix}_{clean_prov}"));
            write_private(&p12_path, &p12_bytes)
                .map_err(|e| format!("Failed to save .p12: {e}"))?;
            write_private(&prov_path, &prov_bytes)
                .map_err(|e| format!("Failed to save .mobileprovision: {e}"))?;

            let mut profile = CertificateProfile::new(
                cert_info.common_name.clone(),
                p12_path,
                prov_path,
                prov_info.team_id.or(cert_info.team_id),
                prov_info.app_id,
                prov_info.is_wildcard,
                cert_info.expires_at,
                prov_info.provisioned_devices.len(),
                prov_info.allows_all_devices,
                &p12_password,
            );
            profile.revocation_status = Some(ocsp.code().to_string());
            profile.revocation_detail = ocsp.detail();
            profile.revocation_checked_at = Some(chrono::Utc::now().format("%Y-%m-%d").to_string());
            Ok((
                BrowserAuthResult::Certificate(profile),
                format!(
                    "Certificate '{}' verified and saved to kTool.",
                    cert_info.common_name
                ),
            ))
        }
        CallbackPayload::AppleId { .. } => {
            Err("Apple ID logins use the live streaming path.".to_string())
        }
    }
}

fn query_param(query: &str, key: &str) -> Option<String> {
    query.split('&').find_map(|pair| {
        let (k, v) = pair.split_once('=')?;
        (k == key).then(|| v.to_string())
    })
}

fn sanitize_filename(raw: &str, fallback: &str) -> String {
    let base = Path::new(raw)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("");
    let clean: String = base
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
        .collect();
    let trimmed = clean.trim_matches('.').replace("..", ".");
    if trimmed.is_empty() {
        fallback.to_string()
    } else {
        trimmed
    }
}

async fn read_http_request(stream: &mut TcpStream) -> Option<(String, String, Vec<u8>)> {
    let mut buf = Vec::with_capacity(4096);
    let mut tmp = [0u8; 4096];
    let header_end = loop {
        let n = stream.read(&mut tmp).await.ok()?;
        if n == 0 {
            return None;
        }
        buf.extend_from_slice(&tmp[..n]);
        if buf.len() > MAX_REQUEST_BYTES {
            return None;
        }
        if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            break pos + 4;
        }
    };

    let head = String::from_utf8_lossy(&buf[..header_end]).to_string();
    let mut lines = head.lines();
    let first = lines.next()?;
    let mut parts = first.split_whitespace();
    let method = parts.next()?.to_string();
    let target = parts.next()?.to_string();

    let content_length = lines
        .find_map(|line| {
            let (k, v) = line.split_once(':')?;
            k.eq_ignore_ascii_case("content-length")
                .then(|| v.trim().parse::<usize>().ok())
                .flatten()
        })
        .unwrap_or(0);

    if content_length > MAX_REQUEST_BYTES {
        return None;
    }

    while buf.len() - header_end < content_length {
        let n = stream.read(&mut tmp).await.ok()?;
        if n == 0 {
            break;
        }
        buf.extend_from_slice(&tmp[..n]);
        if buf.len() > MAX_REQUEST_BYTES + header_end {
            return None;
        }
    }

    let body = buf[header_end..buf.len().min(header_end + content_length)].to_vec();
    Some((method, target, body))
}

async fn write_json_response(stream: &mut TcpStream, status: &str, value: serde_json::Value) {
    let body = value.to_string();
    write_response(stream, status, "application/json", body.as_bytes()).await;
}

async fn write_response(stream: &mut TcpStream, status: &str, content_type: &str, body: &[u8]) {
    let header = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(header.as_bytes()).await;
    let _ = stream.write_all(body).await;
    let _ = stream.flush().await;
}

fn build_portal_html(state: &str) -> String {
    let state_json = serde_json::to_string(state).unwrap_or_else(|_| "\"\"".to_string());
    format!(
        r#"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8"/>
<meta name="viewport" content="width=device-width,initial-scale=1"/>
<title>Connect to kTool</title>
<style>
  :root {{ --bg:#0f172a; --card:#131d33; --border:rgba(241,245,249,.12); --text:#f1f5f9; --muted:#94a3b8; --primary:#2563eb; --primary-h:#3b82f6; --ok:#10b981; --err:#ef4444; }}
  * {{ box-sizing:border-box; font-family:Inter,system-ui,-apple-system,sans-serif; }}
  body {{ margin:0; min-height:100vh; display:grid; place-items:center; background:radial-gradient(circle at top right,#172554 0%,#0f172a 55%); color:var(--text); padding:24px; }}
  .card {{ width:100%; max-width:540px; background:var(--card); border:1px solid var(--border); border-radius:16px; padding:28px; box-shadow:0 24px 60px rgba(0,0,0,.45); }}
  .brand {{ display:flex; align-items:center; justify-content:space-between; gap:12px; margin-bottom:14px; }}
  .brand-left {{ display:flex; align-items:center; gap:12px; }}
  .logo {{ width:38px; height:38px; border-radius:10px; background:linear-gradient(135deg,#0f172a,#2563eb 75%,#38bdf8); display:grid; place-items:center; font-weight:700; font-size:20px; border:1px solid rgba(255,255,255,.2); }}
  h1 {{ margin:0; font-size:19px; }} .sub {{ margin:3px 0 0; color:var(--muted); font-size:12.5px; }}
  .live-pill {{ display:inline-flex; align-items:center; gap:6px; font-size:11.5px; font-weight:600; padding:5px 10px; border-radius:999px; background:rgba(16,185,129,.12); border:1px solid rgba(16,185,129,.35); color:#6ee7b7; white-space:nowrap; }}
  .live-pill.off {{ background:rgba(148,163,184,.1); border-color:rgba(148,163,184,.3); color:var(--muted); }}
  .dot {{ width:7px; height:7px; border-radius:50%; background:currentColor; animation:pulse 1.5s infinite; }}
  @keyframes pulse {{ 0%,100% {{ opacity:1; }} 50% {{ opacity:.35; }} }}
  @keyframes spin {{ to {{ transform:rotate(360deg); }} }}
  .tabs {{ display:grid; grid-template-columns:1fr 1fr 1fr; gap:6px; background:rgba(15,23,42,.65); padding:4px; border-radius:10px; margin:16px 0; }}
  .tab {{ background:transparent; color:var(--muted); border:0; padding:9px 8px; border-radius:7px; font-size:13px; font-weight:600; cursor:pointer; }}
  .tab.active {{ background:var(--primary); color:#fff; }}
  label {{ display:block; font-size:12px; font-weight:600; color:var(--muted); margin:12px 0 6px; }}
  input[type=text],input[type=password],input[type=email],input[type=file] {{ width:100%; padding:10px 12px; border-radius:8px; border:1px solid var(--border); background:#0b1222; color:var(--text); font-size:14px; }}
  input:focus {{ outline:2px solid rgba(37,99,235,.55); border-color:var(--primary); }}
  .portal-link {{ display:inline-block; margin-top:6px; font-size:12px; color:#60a5fa; text-decoration:none; }}
  .portal-link:hover {{ text-decoration:underline; }}
  .btn {{ width:100%; margin-top:16px; padding:11px; border:0; border-radius:8px; background:var(--primary); color:#fff; font-weight:600; font-size:14px; cursor:pointer; }}
  .btn:hover {{ background:var(--primary-h); }}
  .btn:disabled {{ opacity:.55; cursor:not-allowed; }}
  .btn-sec {{ background:rgba(241,245,249,.07); border:1px solid var(--border); color:var(--text); padding:9px 10px; border-radius:8px; font-size:12.5px; font-weight:600; cursor:pointer; width:100%; }}
  .btn-sec:hover {{ background:rgba(241,245,249,.12); }}
  .hidden {{ display:none !important; }}
  .timeline {{ margin-top:14px; padding:13px 14px; border-radius:10px; background:rgba(37,99,235,.09); border:1px solid rgba(37,99,235,.35); }}
  .tl-head {{ display:flex; align-items:center; gap:9px; font-size:13px; font-weight:600; color:#dbeafe; }}
  .spinner {{ width:14px; height:14px; border:2px solid rgba(96,165,250,.3); border-top-color:#60a5fa; border-radius:50%; animation:spin .8s linear infinite; flex-shrink:0; }}
  .tl-bar {{ margin-top:9px; height:4px; border-radius:999px; background:rgba(15,23,42,.8); overflow:hidden; }}
  .tl-fill {{ height:100%; background:linear-gradient(90deg,#2563eb,#38bdf8); transition:width .25s ease; }}
  .tl-meta {{ margin-top:6px; font-size:11.5px; color:var(--muted); display:flex; justify-content:space-between; }}
  .tfa-box {{ margin-top:14px; padding:16px; border-radius:10px; background:#0b1222; border:1px solid rgba(37,99,235,.38); }}
  .tfa-desc {{ font-size:13px; color:#cbd5e1; margin:4px 0 10px; }}
  .tfa-grid {{ display:grid; grid-template-columns:1fr 1fr; gap:8px; margin-top:10px; }}
  .status {{ margin-top:14px; padding:11px 13px; border-radius:8px; font-size:13px; display:none; }}
  .status.ok {{ display:block; background:rgba(16,185,129,.12); border:1px solid rgba(16,185,129,.4); color:#6ee7b7; }}
  .status.err {{ display:block; background:rgba(239,68,68,.12); border:1px solid rgba(239,68,68,.4); color:#fca5a5; }}
  .done-card {{ text-align:center; padding:18px 8px; }}
  .done-icon {{ width:54px; height:54px; border-radius:50%; margin:0 auto 12px; display:grid; place-items:center; font-size:26px; background:rgba(16,185,129,.15); border:1px solid rgba(16,185,129,.45); color:#6ee7b7; }}
  .note {{ margin-top:16px; font-size:11.5px; color:var(--muted); text-align:center; display:flex; justify-content:space-between; align-items:center; }}
  .cancel-link {{ background:none; border:0; color:var(--muted); font-size:11.5px; cursor:pointer; text-decoration:underline; }}
</style>
</head>
<body>
<div class="card">
  <div class="brand">
    <div class="brand-left">
      <div class="logo">A</div>
      <div><h1>Connect to kTool</h1><p class="sub">Real-time loopback session · stays on this device</p></div>
    </div>
    <div id="live-pill" class="live-pill off"><span class="dot"></span><span id="live-text">Connecting</span></div>
  </div>

  <div id="main-area">
    <div class="tabs">
      <button class="tab active" type="button" onclick="showTab('apple',this)">Apple ID</button>
      <button class="tab" type="button" onclick="showTab('asc',this)">ASC API (.p8)</button>
      <button class="tab" type="button" onclick="showTab('cert',this)">Certificate (.p12)</button>
    </div>

    <form id="f-apple" onsubmit="return submitApple(event)">
      <label>Apple ID Email</label><input id="ap-email" type="email" required placeholder="name@example.com" autocomplete="username"/>
      <label>Password</label><input id="ap-pw" type="password" required placeholder="Apple ID password" autocomplete="current-password"/>
      <button id="ap-btn" class="btn" type="submit">Sign in with Apple ID</button>
    </form>

    <form id="f-asc" class="hidden" onsubmit="return submitAsc(event)">
      <a class="portal-link" href="https://appstoreconnect.apple.com/access/integrations/api" target="_blank" rel="noopener">Open App Store Connect (Sign in with iPhone passkey) ↗</a>
      <label>Label (optional)</label><input id="asc-label" type="text" placeholder="My Team API Key"/>
      <label>Key ID</label><input id="asc-kid" type="text" required placeholder="e.g. 2X9R4HXF34"/>
      <label>Issuer ID</label><input id="asc-iss" type="text" required placeholder="xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx"/>
      <label>.p8 Private Key File</label><input id="asc-file" type="file" accept=".p8" required/>
      <button class="btn" type="submit">Verify & Connect to kTool</button>
    </form>

    <form id="f-cert" class="hidden" onsubmit="return submitCert(event)">
      <a class="portal-link" href="https://developer.apple.com/account/resources/certificates/list" target="_blank" rel="noopener">Open Apple Certificates Portal (Sign in with iPhone passkey) ↗</a>
      <label>.p12 / .pfx Certificate</label><input id="cert-p12" type="file" accept=".p12,.pfx" required/>
      <label>.p12 Password</label><input id="cert-pw" type="password" placeholder="Leave empty if none"/>
      <label>.mobileprovision Profile</label><input id="cert-prov" type="file" accept=".mobileprovision" required/>
      <button class="btn" type="submit">Validate & Connect to kTool</button>
    </form>

    <div id="timeline" class="timeline hidden">
      <div class="tl-head"><span class="spinner"></span><span id="tl-label">Starting…</span></div>
      <div class="tl-bar"><div id="tl-fill" class="tl-fill" style="width:15%"></div></div>
      <div class="tl-meta"><span id="tl-step">Step 1</span><span id="tl-elapsed">0.0s</span></div>
    </div>

    <div id="tfa-box" class="tfa-box hidden">
      <strong style="font-size:14px">Two-factor authentication</strong>
      <p id="tfa-desc" class="tfa-desc">Enter the 6-digit verification code from Apple.</p>
      <div id="tfa-status" class="status"></div>
      <form onsubmit="return submit2fa(event)">
        <input id="tfa-code" type="text" inputmode="numeric" maxlength="6" placeholder="6-digit code" required autocomplete="one-time-code" style="font-size:18px;letter-spacing:0.2em;text-align:center"/>
        <button id="tfa-btn" class="btn" type="submit">Verify code</button>
      </form>
      <div id="tfa-options" class="tfa-grid"></div>
      <div style="margin-top:10px;display:grid;gap:8px">
        <button type="button" class="btn-sec" onclick="sendTfaAction('device', null)">Send prompt to trusted Apple device</button>
        <a id="tfa-recovery" class="portal-link hidden" target="_blank" rel="noopener">Cannot use this number? ↗</a>
      </div>
    </div>
  </div>

  <div id="done-area" class="done-card hidden">
    <div class="done-icon">✓</div>
    <h2 style="margin:0 0 8px;font-size:18px">Connected to kTool</h2>
    <p id="done-msg" class="sub" style="font-size:13.5px"></p>
    <p class="sub" style="margin-top:14px">You can safely close this browser tab.</p>
  </div>

  <div id="status" class="status"></div>
  <div class="note">
    <span>127.0.0.1 loopback · CSRF protected</span>
    <button class="cancel-link" type="button" onclick="cancelSession()">Cancel</button>
  </div>
</div>
<script>
const STATE = {state_json};
let timer = null;
let startedAt = null;
let finished = false;

function startTimer() {{
  if (!startedAt) startedAt = Date.now();
  if (!timer) {{
    timer = setInterval(() => {{
      const s = ((Date.now() - startedAt) / 1000).toFixed(1);
      document.getElementById('tl-elapsed').textContent = s + 's';
    }}, 150);
  }}
}}
function stopTimer() {{
  if (timer) {{ clearInterval(timer); timer = null; }}
  startedAt = null;
}}

function showTab(id, el) {{
  document.querySelectorAll('#main-area > form').forEach(f => f.classList.add('hidden'));
  document.querySelectorAll('.tab').forEach(t => t.classList.remove('active'));
  document.getElementById('f-' + id).classList.remove('hidden');
  el.classList.add('active');
  setStatus('', '');
}}

function setStatus(kind, msg) {{
  const s = document.getElementById('status');
  s.className = 'status' + (kind ? ' ' + kind : '');
  s.textContent = msg;
}}

function setTimeline(label, step, total) {{
  startTimer();
  const box = document.getElementById('timeline');
  box.classList.remove('hidden');
  document.getElementById('tl-label').textContent = label;
  const pct = Math.max(12, Math.min(100, Math.round((step / Math.max(1, total)) * 100)));
  document.getElementById('tl-fill').style.width = pct + '%';
  document.getElementById('tl-step').textContent = 'Step ' + step + ' of ' + total;
}}

function showDone(msg) {{
  finished = true;
  stopTimer();
  document.getElementById('main-area').classList.add('hidden');
  document.getElementById('done-area').classList.remove('hidden');
  document.getElementById('done-msg').textContent = msg;
  setStatus('', '');
}}

function connectEvents() {{
  const es = new EventSource('/events?state=' + encodeURIComponent(STATE));
  const pill = document.getElementById('live-pill');
  const txt = document.getElementById('live-text');
  es.onopen = () => {{ pill.classList.remove('off'); txt.textContent = 'Live'; }};
  es.onerror = () => {{ if (!finished) {{ pill.classList.add('off'); txt.textContent = 'Disconnected'; }} }};
  es.onmessage = (ev) => {{
    let m;
    try {{ m = JSON.parse(ev.data); }} catch {{ return; }}
    if (m.type === 'connected') {{
      pill.classList.remove('off'); txt.textContent = 'Live';
    }} else if (m.type === 'stage') {{
      setTimeline(m.label, m.step, m.total);
    }} else if (m.type === 'two_factor') {{
      render2fa(m);
    }} else if (m.type === 'error') {{
      stopTimer();
      document.getElementById('timeline').classList.add('hidden');
      document.getElementById('ap-btn').disabled = false;
      document.getElementById('tfa-btn').disabled = false;
      setStatus('err', m.message);
    }} else if (m.type === 'done') {{
      showDone(m.message);
      es.close();
    }} else if (m.type === 'cancelled') {{
      finished = true;
      stopTimer();
      pill.classList.add('off'); txt.textContent = 'Cancelled';
      document.getElementById('timeline').classList.add('hidden');
      document.getElementById('tfa-box').classList.add('hidden');
      setStatus('err', m.message);
      es.close();
    }}
  }};
}}

function render2fa(m) {{
  setStatus('', '');
  document.getElementById('timeline').classList.add('hidden');
  document.getElementById('tfa-box').classList.remove('hidden');
  document.getElementById('tfa-btn').disabled = false;
  const desc = document.getElementById('tfa-desc');
  if (m.method === 'sms') desc.textContent = 'Enter the verification code sent via SMS.';
  else if (m.method === 'voice') desc.textContent = 'Apple is calling your trusted phone number. Enter the 6-digit code you hear.';
  else desc.textContent = 'Enter the verification code shown on your trusted Apple device.';

  const st = document.getElementById('tfa-status');
  if (m.delivery_error) {{ st.className = 'status err'; st.textContent = m.delivery_error; }}
  else if (m.code_rejected) {{ st.className = 'status err'; st.textContent = 'That code was rejected. Enter the newest code.'; }}
  else if (m.status_message) {{ st.className = 'status ok'; st.textContent = m.status_message; }}
  else {{ st.className = 'status'; st.textContent = ''; }}

  const opts = document.getElementById('tfa-options');
  opts.textContent = '';
  (m.phones || []).forEach(p => {{
    const sms = document.createElement('button');
    sms.type = 'button'; sms.className = 'btn-sec';
    sms.textContent = (m.method === 'sms' ? 'Text again ' : 'Text SMS ') + p.label;
    sms.onclick = () => sendTfaAction('sms', p.id);
    const call = document.createElement('button');
    call.type = 'button'; call.className = 'btn-sec';
    call.textContent = 'Phone call ' + p.label;
    call.onclick = () => sendTfaAction('voice', p.id);
    opts.appendChild(sms); opts.appendChild(call);
  }});

  const rec = document.getElementById('tfa-recovery');
  if (m.cant_use_phone_url) {{ rec.href = m.cant_use_phone_url; rec.classList.remove('hidden'); }}
  else {{ rec.classList.add('hidden'); }}
  document.getElementById('tfa-code').value = '';
  document.getElementById('tfa-code').focus();
}}

function readText(f) {{ return new Promise((res,rej)=>{{ const r=new FileReader(); r.onload=()=>res(r.result); r.onerror=rej; r.readAsText(f); }}); }}
function readB64(f) {{ return new Promise((res,rej)=>{{ const r=new FileReader(); r.onload=()=>res(r.result.split(',')[1]); r.onerror=rej; r.readAsDataURL(f); }}); }}

async function send(payload, btn) {{
  if (btn) btn.disabled = true;
  setStatus('', '');
  try {{
    const resp = await fetch('/callback', {{ method:'POST', headers:{{'Content-Type':'application/json'}}, body:JSON.stringify(payload) }});
    const data = await resp.json();
    if (data.ok && data.streaming) {{
      setTimeline('Connecting to kTool…', 1, 5);
    }} else if (data.ok) {{
      showDone(data.message);
    }} else {{
      stopTimer();
      setStatus('err', data.error || 'Verification failed.');
      if (btn) btn.disabled = false;
    }}
  }} catch (e) {{
    stopTimer();
    setStatus('err', 'Could not reach kTool: ' + e.message);
    if (btn) btn.disabled = false;
  }}
}}

async function submitApple(e) {{
  e.preventDefault();
  setTimeline('Starting Apple ID sign-in…', 1, 5);
  await send({{ kind:'apple_id', state:STATE, email:document.getElementById('ap-email').value, password:document.getElementById('ap-pw').value }}, document.getElementById('ap-btn'));
}}
async function submitAsc(e) {{
  e.preventDefault();
  const f = document.getElementById('asc-file').files[0];
  const p8 = await readText(f);
  setTimeline('Verifying App Store Connect .p8 key with Apple…', 1, 2);
  await send({{ kind:'asc', state:STATE, label:document.getElementById('asc-label').value, key_id:document.getElementById('asc-kid').value, issuer_id:document.getElementById('asc-iss').value, p8_content:p8 }}, e.submitter);
}}
async function submitCert(e) {{
  e.preventDefault();
  const p12 = document.getElementById('cert-p12').files[0];
  const prov = document.getElementById('cert-prov').files[0];
  const [p12b, provb] = await Promise.all([readB64(p12), readB64(prov)]);
  setTimeline('Validating .p12 certificate and .mobileprovision…', 1, 2);
  await send({{ kind:'cert', state:STATE, p12_name:p12.name, p12_base64:p12b, p12_password:document.getElementById('cert-pw').value, provision_name:prov.name, provision_base64:provb }}, e.submitter);
}}
async function submit2fa(e) {{
  e.preventDefault();
  document.getElementById('tfa-btn').disabled = true;
  setTimeline('Verifying security code with Apple…', 4, 5);
  const resp = await fetch('/2fa', {{ method:'POST', headers:{{'Content-Type':'application/json'}}, body:JSON.stringify({{ state:STATE, code:document.getElementById('tfa-code').value }}) }});
  const data = await resp.json();
  if (!data.ok) {{
    stopTimer();
    document.getElementById('tfa-btn').disabled = false;
    setStatus('err', data.error || 'Could not submit code.');
  }}
}}
async function sendTfaAction(action, phoneId) {{
  setTimeline(action === 'voice' ? 'Requesting automated phone call…' : action === 'sms' ? 'Requesting SMS code…' : 'Sending prompt to trusted device…', 3, 5);
  await fetch('/2fa/action', {{ method:'POST', headers:{{'Content-Type':'application/json'}}, body:JSON.stringify({{ state:STATE, action, phone_id:phoneId }}) }});
}}
async function cancelSession() {{
  await fetch('/cancel', {{ method:'POST', headers:{{'Content-Type':'application/json'}}, body:JSON.stringify({{ state:STATE }}) }});
}}
connectEvents();
</script>
</body>
</html>"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncBufReadExt, BufReader};

    #[test]
    fn portal_html_embeds_csrf_state_and_all_tabs() {
        let html = build_portal_html("test-state-123");
        assert!(html.contains(r#"const STATE = "test-state-123";"#));
        assert!(html.contains("/events?state="));
        assert!(html.contains("/callback"));
        assert!(html.contains("/2fa/action"));
        assert!(html.contains("appstoreconnect.apple.com/access/integrations/api"));
        assert!(html.contains("developer.apple.com/account/resources/certificates/list"));
    }

    #[test]
    fn sanitize_filename_strips_path_traversal_and_dots() {
        assert_eq!(
            sanitize_filename("../../evil.p12", "fallback.p12"),
            "evil.p12"
        );
        assert_eq!(sanitize_filename("..", "fallback.p12"), "fallback.p12");
        assert_eq!(sanitize_filename("", "fallback.p12"), "fallback.p12");
    }

    #[tokio::test]
    async fn loopback_sse_connect_csrf_and_cancel_work_end_to_end() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let (control, cancel_rx, shared_2fa) = new_control();
        let state = "csrf-test-token".to_string();
        let events = Arc::new(StdMutex::new(Vec::new()));
        let events_cb = events.clone();

        let server = tokio::spawn(serve_session(
            listener,
            state.clone(),
            std::env::temp_dir().join("ktool-browser-auth-test"),
            cancel_rx,
            shared_2fa,
            move |ev| {
                events_cb.lock().unwrap().push(format!("{ev:?}"));
            },
        ));

        // 1. Wrong CSRF state must be rejected with 403.
        let mut bad = TcpStream::connect(addr).await.unwrap();
        bad.write_all(b"GET /events?state=wrong HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n")
            .await
            .unwrap();
        let mut bad_buf = String::new();
        bad.read_to_string(&mut bad_buf).await.unwrap();
        assert!(bad_buf.starts_with("HTTP/1.1 403 Forbidden"));

        // 2. Valid SSE connection triggers BrowserConnected and receives connected frame.
        let sse_stream = TcpStream::connect(addr).await.unwrap();
        let (r, mut w) = sse_stream.into_split();
        w.write_all(
            b"GET /events?state=csrf-test-token HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n",
        )
        .await
        .unwrap();
        let mut reader = BufReader::new(r);
        let mut status_line = String::new();
        reader.read_line(&mut status_line).await.unwrap();
        assert!(status_line.starts_with("HTTP/1.1 200 OK"));
        let mut saw_connected = false;
        for _ in 0..10 {
            let mut line = String::new();
            let n = reader.read_line(&mut line).await.unwrap();
            if n == 0 {
                break;
            }
            if line.contains(r#""type":"connected""#) {
                saw_connected = true;
                break;
            }
        }
        assert!(saw_connected, "expected initial SSE connected event");

        // 3. Control cancel cleanly ends the server and notifies the SSE listener.
        control.cancel();
        let result = server.await.unwrap();
        assert!(matches!(result, BrowserAuthResult::Cancelled));

        let recorded = events.lock().unwrap();
        assert!(recorded.iter().any(|e| e.contains("BrowserConnected")));
        assert!(recorded.iter().any(|e| e.contains("Cancelled")));
    }
}
