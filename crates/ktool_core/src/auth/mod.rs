pub mod account;
pub mod anisette_data;

use omnisette::AnisetteConfiguration;
use reqwest::Client;
use reqwest::header::HeaderValue;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tokio::sync::Mutex;

use crate::auth::anisette_data::AnisetteData;
use crate::{Error, client};

/// Builds a header from server- or user-provided text, which may contain characters
/// that aren't allowed in a header.
pub(crate) fn header_value(value: &str) -> Result<HeaderValue, Error> {
    HeaderValue::from_str(value).map_err(|_| Error::Parse)
}

const GSA_ENDPOINT: &str = "https://gsa.apple.com/grandslam/GsService2";

#[derive(Debug, Clone)]
pub struct Account {
    pub anisette: Arc<Mutex<AnisetteData>>,
    pub spd: Option<plist::Dictionary>,
    pub client: Client,
}

impl Account {
    pub async fn new(config: AnisetteConfiguration) -> Result<Self, Error> {
        let anisette = AnisetteData::new(config).await?;
        Self::new_with_anisette(anisette)
    }

    pub fn new_with_anisette(anisette: AnisetteData) -> Result<Self, Error> {
        let client = client()?;
        Ok(Account {
            anisette: Arc::new(Mutex::new(anisette)),
            spd: None,
            client,
        })
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct InitRequestBody {
    #[serde(rename = "A2k")]
    a_pub: plist::Value,
    cpd: plist::Dictionary,
    #[serde(rename = "o")]
    operation: String,
    ps: Vec<String>,
    #[serde(rename = "u")]
    username: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct RequestHeader {
    #[serde(rename = "Version")]
    version: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct InitRequest {
    #[serde(rename = "Header")]
    header: RequestHeader,
    #[serde(rename = "Request")]
    request: InitRequestBody,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ChallengeRequestBody {
    #[serde(rename = "M1")]
    m: plist::Value,
    cpd: plist::Dictionary,
    c: String,
    #[serde(rename = "o")]
    operation: String,
    #[serde(rename = "u")]
    username: String,
}
#[derive(Debug, Serialize, Deserialize)]
pub struct ChallengeRequest {
    #[serde(rename = "Header")]
    header: RequestHeader,
    #[serde(rename = "Request")]
    request: ChallengeRequestBody,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct AuthTokenRequestBody {
    app: Vec<String>,
    c: plist::Value,
    cpd: plist::Dictionary,
    #[serde(rename = "o")]
    operation: String,
    t: String,
    u: String,
    checksum: plist::Value,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct AuthTokenRequest {
    #[serde(rename = "Header")]
    header: RequestHeader,
    #[serde(rename = "Request")]
    request: AuthTokenRequestBody,
}

#[derive(Clone, Debug)]
pub struct AppToken {
    pub app_tokens: plist::Dictionary,
    pub auth_token: String,
    pub app: String,
}

#[repr(C)]
#[derive(Debug)]
pub enum LoginState {
    LoggedIn,
    NeedsDevice2FA,
    Needs2FAVerification,
    NeedsSMS2FA,
    NeedsSMS2FAVerification(VerifyBody),
    NeedsExtraStep(String),
    NeedsLogin,
}

#[derive(Serialize, Debug, Clone)]
struct VerifyCode {
    code: String,
}

#[derive(Serialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct VerifyBody {
    pub phone_number: PhoneNumber,
    pub mode: String,
    security_code: Option<VerifyCode>,
}

#[derive(Serialize, Debug, Clone)]
pub struct PhoneNumber {
    pub id: u32,
}

#[repr(C)]
#[derive(Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct TrustedPhoneNumber {
    pub number_with_dial_code: String,
    pub last_two_digits: String,
    pub push_mode: String,
    pub id: u32,
}

/// Real-time progress events emitted during Apple ID authentication.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoginStage {
    ConnectingAnisette(String),
    AuthenticatingGrandSlam,
    RetryingIdentity { attempt: u32, max: u32 },
    SendingTwoFactor(TwoFactorMethod),
    WaitingForTwoFactor(TwoFactorMethod),
    VerifyingCode,
    FinalizingSession,
}

/// Channel through which Apple delivered (or will deliver) the 2FA code
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TwoFactorMethod {
    /// Code pushed to the account's trusted devices
    Device,
    /// Code sent over SMS to a trusted phone number
    Sms,
    /// Automated voice call delivering the code to a trusted phone number
    Voice,
}

/// Context passed to the 2FA callback so the caller can render the right prompt
/// and offer Apple's real delivery alternatives (SMS, voice call, device resend, recovery link).
#[derive(Debug, Clone)]
pub struct TwoFactorRequest {
    pub method: TwoFactorMethod,
    pub trusted_phone_numbers: Vec<TrustedPhoneNumber>,
    /// Phone ID that the last SMS/voice code was sent to (if applicable).
    pub active_phone_id: Option<u32>,
    /// The previous code was rejected; the caller should say so and ask again.
    pub previous_code_rejected: bool,
    /// Real status message from the last delivery request (e.g., code sent via voice/SMS/device).
    pub status_message: Option<String>,
    /// Real error returned by Apple when requesting another code (stays on 2FA screen).
    pub delivery_error: Option<String>,
    /// Apple's real recovery / "Cannot use this number?" URL from `GET /auth`.
    pub cant_use_phone_url: Option<String>,
}

/// How the caller chose to respond to a 2FA prompt
#[derive(Debug, Clone)]
pub enum TwoFactorAction {
    /// Submit the verification code the user entered
    SubmitCode(String),
    /// Request a fresh code be sent via SMS (`mode: "sms"`) to the trusted phone number with this id
    SendSms(u32),
    /// Request an automated phone call (`mode: "voice"`) to the trusted phone number with this id
    SendVoice(u32),
    /// Re-send the 2FA prompt to trusted Apple devices (`GET /auth/verify/trusteddevice`)
    ResendDevice,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuthenticationExtras {
    pub trusted_phone_numbers: Vec<TrustedPhoneNumber>,
    pub recovery_url: Option<String>,
    pub cant_use_phone_number_url: Option<String>,
    pub dont_have_access_url: Option<String>,
    pub recovery_web_url: Option<String>,
    pub repair_phone_number_url: Option<String>,
    pub repair_phone_number_web_url: Option<String>,
    #[serde(skip)]
    pub new_state: Option<LoginState>,
}
