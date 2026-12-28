use omnisette::AnisetteConfiguration;
use plist::{Dictionary, Value};
use reqwest::header::{HeaderMap, HeaderValue};
use sha2::{Digest, Sha256};
use srp::groups::G2048;

use crate::Error;

use crate::auth::account::{check_error, field, parse_response_ready, send_with_retry};
use crate::auth::anisette_data::AnisetteData;
use crate::auth::{
    Account, ChallengeRequest, ChallengeRequestBody, GSA_ENDPOINT, InitRequest, InitRequestBody,
    LoginStage, LoginState, RequestHeader, TrustedPhoneNumber, TwoFactorAction, TwoFactorMethod,
    TwoFactorRequest, header_value,
};

/// Apple rejects some newly provisioned anisette identities with SRP error
/// -29004 ("possible environment mismatch"). Retrying with the same identity
/// keeps failing, so sign-in rotates to a fresh identity up to this many times.
const REFUSED_IDENTITY_ERROR_CODE: i64 = -29004;
const MAX_REFUSED_IDENTITY_RETRIES: u32 = 3;

fn is_refused_identity_error(err: &Error) -> bool {
    matches!(err, Error::AuthSrpWithMessage(REFUSED_IDENTITY_ERROR_CODE, _))
}

/// Derives the SRP password buffer from Apple GrandSlam's chosen protocol (`s2k` or `s2k_fo`).
fn derive_srp_password(
    password: &str,
    salt: &[u8],
    iters: u32,
    protocol: Option<&str>,
) -> Result<[u8; 32], Error> {
    let digest = Sha256::digest(password.as_bytes());
    let hex_digest;
    let secret_bytes: &[u8] = if protocol == Some("s2k_fo") {
        hex_digest = hex::encode(digest);
        hex_digest.as_bytes()
    } else {
        digest.as_slice()
    };

    let mut password_buf = [0u8; 32];
    pbkdf2::pbkdf2::<hmac::Hmac<Sha256>>(secret_bytes, salt, iters, &mut password_buf)?;
    Ok(password_buf)
}

impl Account {
    pub async fn login(
        appleid_closure: impl Fn() -> Result<(String, String), String>,
        tfa_closure: impl Fn(TwoFactorRequest) -> Result<TwoFactorAction, String>,
        config: AnisetteConfiguration,
    ) -> Result<Account, Error> {
        Self::login_with_progress(appleid_closure, tfa_closure, config, |_| {}).await
    }

    pub async fn login_with_progress(
        appleid_closure: impl Fn() -> Result<(String, String), String>,
        tfa_closure: impl Fn(TwoFactorRequest) -> Result<TwoFactorAction, String>,
        config: AnisetteConfiguration,
        on_stage: impl Fn(LoginStage),
    ) -> Result<Account, Error> {
        on_stage(LoginStage::ConnectingAnisette(config.anisette_url_v3().clone()));
        let anisette = AnisetteData::new(config).await?;
        Account::login_with_anisette_progress(appleid_closure, tfa_closure, anisette, on_stage)
            .await
    }

    pub async fn login_with_anisette<
        F: Fn() -> Result<(String, String), String>,
        G: Fn(TwoFactorRequest) -> Result<TwoFactorAction, String>,
    >(
        appleid_closure: F,
        tfa_closure: G,
        anisette: AnisetteData,
    ) -> Result<Account, Error> {
        Account::login_with_anisette_progress(appleid_closure, tfa_closure, anisette, |_| {}).await
    }

    pub async fn login_with_anisette_progress<
        F: Fn() -> Result<(String, String), String>,
        G: Fn(TwoFactorRequest) -> Result<TwoFactorAction, String>,
        P: Fn(LoginStage),
    >(
        appleid_closure: F,
        tfa_closure: G,
        anisette: AnisetteData,
        on_stage: P,
    ) -> Result<Account, Error> {
        let mut _self = Account::new_with_anisette(anisette)?;
        let (username, password) = appleid_closure().map_err(|e| {
            Error::AuthSrpWithMessage(0, format!("Failed to get Apple ID credentials: {}", e))
        })?;

        on_stage(LoginStage::AuthenticatingGrandSlam);
        let mut identity_resets: u32 = 0;
        let mut response = loop {
            match _self.login_email_pass(&username, &password).await {
                Ok(state) => break state,
                Err(err)
                    if is_refused_identity_error(&err)
                        && identity_resets < MAX_REFUSED_IDENTITY_RETRIES =>
                {
                    identity_resets += 1;
                    on_stage(LoginStage::RetryingIdentity {
                        attempt: identity_resets,
                        max: MAX_REFUSED_IDENTITY_RETRIES,
                    });
                    log::warn!(
                        "Apple refused the anisette identity (-29004); provisioning a new one ({identity_resets}/{MAX_REFUSED_IDENTITY_RETRIES})"
                    );
                    _self.reset_anisette().await?;
                    on_stage(LoginStage::AuthenticatingGrandSlam);
                }
                Err(err) => return Err(err),
            }
        };
        // Cached so the caller can be offered SMS, voice call, and Apple's recovery URL
        // even when a trusted device handled the initial push.
        let mut trusted_phone_numbers: Vec<TrustedPhoneNumber> = Vec::new();
        let mut cant_use_phone_url: Option<String> = None;
        let mut active_phone_id: Option<u32> = None;
        // A mistyped code re-prompts instead of aborting the whole sign-in.
        const MAX_CODE_ATTEMPTS: u32 = 5;
        let mut rejected_codes: u32 = 0;
        let mut code_rejected = false;
        let mut status_message: Option<String> = None;
        let mut delivery_error: Option<String> = None;

        let capture_extras = |extras: crate::auth::AuthenticationExtras,
                              phones: &mut Vec<TrustedPhoneNumber>,
                              recovery: &mut Option<String>| {
            *phones = extras.trusted_phone_numbers;
            if recovery.is_none() {
                *recovery = extras
                    .cant_use_phone_number_url
                    .or(extras.recovery_web_url)
                    .or(extras.recovery_url)
                    .or(extras.dont_have_access_url);
            }
        };

        let phone_label = |phones: &[TrustedPhoneNumber], id: u32| -> String {
            phones
                .iter()
                .find(|p| p.id == id)
                .map(|p| {
                    if !p.number_with_dial_code.is_empty() {
                        p.number_with_dial_code.clone()
                    } else {
                        format!("••••••{}", p.last_two_digits)
                    }
                })
                .unwrap_or_else(|| "your trusted phone number".to_string())
        };

        loop {
            log::info!("2FA: login state {response:?}");
            match response {
                LoginState::NeedsDevice2FA => {
                    on_stage(LoginStage::SendingTwoFactor(TwoFactorMethod::Device));
                    response = _self.send_2fa_to_devices().await?;
                    status_message =
                        Some("Verification code sent to your trusted Apple devices.".to_string());
                    if trusted_phone_numbers.is_empty()
                        && let Ok(extras) = _self.get_auth_extras().await
                    {
                        capture_extras(extras, &mut trusted_phone_numbers, &mut cant_use_phone_url);
                    }
                }
                LoginState::Needs2FAVerification => {
                    if trusted_phone_numbers.is_empty()
                        && let Ok(extras) = _self.get_auth_extras().await
                    {
                        capture_extras(extras, &mut trusted_phone_numbers, &mut cant_use_phone_url);
                    }
                    let request = TwoFactorRequest {
                        method: TwoFactorMethod::Device,
                        trusted_phone_numbers: trusted_phone_numbers.clone(),
                        active_phone_id,
                        previous_code_rejected: std::mem::take(&mut code_rejected),
                        status_message: std::mem::take(&mut status_message),
                        delivery_error: std::mem::take(&mut delivery_error),
                        cant_use_phone_url: cant_use_phone_url.clone(),
                    };
                    on_stage(LoginStage::WaitingForTwoFactor(TwoFactorMethod::Device));
                    match tfa_closure(request).map_err(|e| {
                        Error::AuthSrpWithMessage(0, format!("Failed to get 2FA code: {}", e))
                    })? {
                        TwoFactorAction::SubmitCode(code) => {
                            on_stage(LoginStage::VerifyingCode);
                            match _self.verify_2fa(code).await {
                            Ok(next) => response = next,
                            // -21669: incorrect verification code.
                            Err(Error::AuthSrpWithMessage(-21669, _) | Error::Bad2faCode)
                                if rejected_codes + 1 < MAX_CODE_ATTEMPTS =>
                            {
                                rejected_codes += 1;
                                code_rejected = true;
                                response = LoginState::Needs2FAVerification;
                            }
                            Err(e) => return Err(e),
                            }
                        },
                        TwoFactorAction::SendSms(id) => {
                            on_stage(LoginStage::SendingTwoFactor(TwoFactorMethod::Sms));
                            match _self.send_sms_2fa_to_devices(id).await {
                            Ok(next) => {
                                active_phone_id = Some(id);
                                status_message = Some(format!(
                                    "Text message sent to {}.",
                                    phone_label(&trusted_phone_numbers, id)
                                ));
                                response = next;
                            }
                            Err(e) => {
                                delivery_error = Some(e.to_string());
                                response = LoginState::Needs2FAVerification;
                            }
                            }
                        },
                        TwoFactorAction::SendVoice(id) => {
                            on_stage(LoginStage::SendingTwoFactor(TwoFactorMethod::Voice));
                            match _self.send_voice_2fa_to_devices(id).await {
                                Ok(next) => {
                                    active_phone_id = Some(id);
                                    status_message = Some(format!(
                                        "Apple is calling {} with your verification code.",
                                        phone_label(&trusted_phone_numbers, id)
                                    ));
                                    response = next;
                                }
                                Err(e) => {
                                    delivery_error = Some(e.to_string());
                                    response = LoginState::Needs2FAVerification;
                                }
                            }
                        }
                        TwoFactorAction::ResendDevice => {
                            on_stage(LoginStage::SendingTwoFactor(TwoFactorMethod::Device));
                            match _self.send_2fa_to_devices().await {
                            Ok(next) => {
                                status_message = Some(
                                    "A new verification prompt was sent to your trusted devices."
                                        .to_string(),
                                );
                                response = next;
                            }
                            Err(e) => {
                                delivery_error = Some(e.to_string());
                                response = LoginState::Needs2FAVerification;
                            }
                            }
                        },
                    }
                }
                LoginState::NeedsSMS2FA => {
                    if trusted_phone_numbers.is_empty()
                        && let Ok(extras) = _self.get_auth_extras().await
                    {
                        let already_sent = extras.new_state.is_some();
                        let new_state = extras.new_state;
                        capture_extras(
                            crate::auth::AuthenticationExtras {
                                trusted_phone_numbers: extras.trusted_phone_numbers,
                                recovery_url: extras.recovery_url,
                                cant_use_phone_number_url: extras.cant_use_phone_number_url,
                                dont_have_access_url: extras.dont_have_access_url,
                                recovery_web_url: extras.recovery_web_url,
                                repair_phone_number_url: extras.repair_phone_number_url,
                                repair_phone_number_web_url: extras.repair_phone_number_web_url,
                                new_state: None,
                            },
                            &mut trusted_phone_numbers,
                            &mut cant_use_phone_url,
                        );
                        // HTTP 201 from /auth means Apple already texted a code. Asking
                        // for another would invalidate it and leave the user with two
                        // codes, only the second of which works.
                        if already_sent && let Some(state) = new_state {
                            active_phone_id = trusted_phone_numbers.first().map(|p| p.id);
                            if let Some(id) = active_phone_id {
                                status_message = Some(format!(
                                    "Text message sent to {}.",
                                    phone_label(&trusted_phone_numbers, id)
                                ));
                            }
                            response = state;
                            continue;
                        }
                    }
                    let id = trusted_phone_numbers.first().map(|p| p.id).unwrap_or(1);
                    active_phone_id = Some(id);
                    response = _self.send_sms_2fa_to_devices(id).await?;
                    status_message = Some(format!(
                        "Text message sent to {}.",
                        phone_label(&trusted_phone_numbers, id)
                    ));
                }
                LoginState::NeedsSMS2FAVerification(body) => {
                    let method = if body.mode == "voice" {
                        TwoFactorMethod::Voice
                    } else {
                        TwoFactorMethod::Sms
                    };
                    let request = TwoFactorRequest {
                        method: method.clone(),
                        trusted_phone_numbers: trusted_phone_numbers.clone(),
                        active_phone_id: Some(body.phone_number.id),
                        previous_code_rejected: std::mem::take(&mut code_rejected),
                        status_message: std::mem::take(&mut status_message),
                        delivery_error: std::mem::take(&mut delivery_error),
                        cant_use_phone_url: cant_use_phone_url.clone(),
                    };
                    on_stage(LoginStage::WaitingForTwoFactor(method));
                    match tfa_closure(request).map_err(|e| {
                        Error::AuthSrpWithMessage(0, format!("Failed to get 2FA code: {}", e))
                    })? {
                        TwoFactorAction::SubmitCode(code) => {
                            on_stage(LoginStage::VerifyingCode);
                            match _self.verify_sms_2fa(code, body.clone()).await {
                                Ok(next) => response = next,
                                Err(Error::Bad2faCode)
                                    if rejected_codes + 1 < MAX_CODE_ATTEMPTS =>
                                {
                                    rejected_codes += 1;
                                    code_rejected = true;
                                    response = LoginState::NeedsSMS2FAVerification(body);
                                }
                                Err(e) => return Err(e),
                            }
                        }
                        TwoFactorAction::SendSms(id) => {
                            on_stage(LoginStage::SendingTwoFactor(TwoFactorMethod::Sms));
                            match _self.send_sms_2fa_to_devices(id).await {
                            Ok(next) => {
                                active_phone_id = Some(id);
                                status_message = Some(format!(
                                    "New text message sent to {}.",
                                    phone_label(&trusted_phone_numbers, id)
                                ));
                                response = next;
                            }
                            Err(e) => {
                                delivery_error = Some(e.to_string());
                                response = LoginState::NeedsSMS2FAVerification(body);
                            }
                            }
                        },
                        TwoFactorAction::SendVoice(id) => {
                            on_stage(LoginStage::SendingTwoFactor(TwoFactorMethod::Voice));
                            match _self.send_voice_2fa_to_devices(id).await {
                                Ok(next) => {
                                    active_phone_id = Some(id);
                                    status_message = Some(format!(
                                        "Apple is calling {} with your verification code.",
                                        phone_label(&trusted_phone_numbers, id)
                                    ));
                                    response = next;
                                }
                                Err(e) => {
                                    delivery_error = Some(e.to_string());
                                    response = LoginState::NeedsSMS2FAVerification(body);
                                }
                            }
                        }
                        TwoFactorAction::ResendDevice => {
                            on_stage(LoginStage::SendingTwoFactor(TwoFactorMethod::Device));
                            match _self.send_2fa_to_devices().await {
                            Ok(next) => {
                                status_message = Some(
                                    "A new verification prompt was sent to your trusted devices."
                                        .to_string(),
                                );
                                response = next;
                            }
                            Err(e) => {
                                delivery_error = Some(e.to_string());
                                response = LoginState::NeedsSMS2FAVerification(body);
                            }
                            }
                        },
                    }
                }
                LoginState::NeedsLogin => {
                    on_stage(LoginStage::FinalizingSession);
                    response = _self.login_email_pass(&username, &password).await?
                }
                LoginState::LoggedIn => {
                    on_stage(LoginStage::FinalizingSession);
                    return Ok(_self);
                }
                LoginState::NeedsExtraStep(step) => {
                    if _self.get_pet().is_some() {
                        return Ok(_self);
                    } else {
                        return Err(Error::ExtraStep(step));
                    }
                }
            }
        }
    }

    pub async fn login_email_pass(
        &mut self,
        username: &str,
        password: &str,
    ) -> Result<LoginState, Error> {
        let username_for_spd = username.trim().to_lowercase();
        let srp_client = srp::Client::<G2048, Sha256>::new_with_options(false);
        let a: Vec<u8> = (0..32).map(|_| rand::random::<u8>()).collect();
        let a_pub = srp_client.compute_public_ephemeral(&a);

        let anisette = self.get_anisette().await?;

        let mut gsa_headers = HeaderMap::new();
        gsa_headers.insert(
            "Content-Type",
            HeaderValue::from_str("text/x-xml-plist").unwrap(),
        );
        gsa_headers.insert("Accept", HeaderValue::from_str("*/*").unwrap());
        gsa_headers.insert(
            "User-Agent",
            header_value(&anisette.user_agent)?,
        );
        gsa_headers.insert(
            "X-MMe-Client-Info",
            header_value(&anisette.get_header("x-mme-client-info")?)?,
        );

        let header = RequestHeader {
            version: "1.0.1".to_string(),
        };
        let init_body = InitRequestBody {
            a_pub: plist::Value::Data(a_pub),
            cpd: anisette.to_plist(true, false, false),
            operation: "init".to_string(),
            ps: vec!["s2k".to_string(), "s2k_fo".to_string()],
            username: username_for_spd.clone(),
        };

        let init_packet = InitRequest {
            header: header.clone(),
            request: init_body,
        };

        let mut buffer = Vec::new();
        plist::to_writer_xml(&mut buffer, &init_packet)?;

        let res = self.post_gsa_with_retry(&gsa_headers, &buffer).await?;
        check_error(&res)?;

        let salt = field(&res, "s", |v| v.as_data())?;
        let b_pub = field(&res, "B", |v| v.as_data())?;
        let iters = field(&res, "i", |v| v.as_signed_integer())?;
        let c = field(&res, "c", |v| v.as_string())?;
        let protocol = res.get("sp").and_then(|v| v.as_string());

        let password_buf = derive_srp_password(password, salt, iters as u32, protocol)?;

        let verifier = srp_client
            .process_reply(&a, username_for_spd.as_bytes(), &password_buf, salt, b_pub)
            .map_err(|e| Error::AuthSrpWithMessage(0, format!("Invalid server reply: {e}")))?;

        let challenge_body = ChallengeRequestBody {
            m: plist::Value::Data(verifier.proof().to_vec()),
            c: c.to_string(),
            cpd: anisette.to_plist(true, false, false),
            operation: "complete".to_string(),
            username: username_for_spd.clone(),
        };

        let challenge_packet = ChallengeRequest {
            header,
            request: challenge_body,
        };

        let mut buffer = Vec::new();
        plist::to_writer_xml(&mut buffer, &challenge_packet)?;

        gsa_headers.insert("Connection", HeaderValue::from_static("close"));

        let res = self.post_gsa_with_retry(&gsa_headers, &buffer).await?;
        check_error(&res)?;

        let m2 = field(&res, "M2", |v| v.as_data())?;
        verifier
            .verify_server(m2)
            .map_err(|e| Error::AuthSrpWithMessage(0, format!("Invalid server proof: {e}")))?;

        let spd_encrypted = field(&res, "spd", |v| v.as_data())?;
        let spd_decrypted = super::decrypt_cbc(&verifier, spd_encrypted)?;
        let mut spd: Dictionary = plist::from_bytes(&spd_decrypted)?;

        if !spd.contains_key("appleId") {
            spd.insert(
                "appleId".to_string(),
                plist::Value::String(username_for_spd),
            );
        }

        self.spd = Some(spd);

        let status = field(&res, "Status", |v| v.as_dictionary())?;
        if let Some(Value::String(auth_type)) = status.get("au") {
            log::info!("2FA: GSA auth type {auth_type:?}");
            return match auth_type.as_str() {
                "trustedDeviceSecondaryAuth" => Ok(LoginState::NeedsDevice2FA),
                "secondaryAuth" => Ok(LoginState::NeedsSMS2FA),
                other => Ok(LoginState::NeedsExtraStep(other.to_string())),
            };
        }

        if status.get("hsc").and_then(|v| v.as_signed_integer()) == Some(409) {
            return Ok(LoginState::Needs2FAVerification);
        }

        Ok(LoginState::LoggedIn)
    }

    pub fn get_pet(&self) -> Option<String> {
        let tokens = self.spd.as_ref()?.get("t")?.as_dictionary()?;
        let pet = tokens.get("com.apple.gs.idms.pet")?.as_dictionary()?;

        Some(pet.get("token")?.as_string()?.to_string())
    }

    pub fn get_name(&self) -> (String, String) {
        // Only used for display, and Apple leaves these out for some accounts.
        let name = |key: &str| {
            self.spd
                .as_ref()
                .and_then(|spd| spd.get(key))
                .and_then(|v| v.as_string())
                .unwrap_or_default()
                .to_string()
        };
        (name("fn"), name("ln"))
    }

    async fn post_gsa_with_retry(
        &self,
        headers: &HeaderMap,
        body: &[u8],
    ) -> Result<Dictionary, Error> {
        let res = send_with_retry(|_| {
            self.client
                .post(GSA_ENDPOINT)
                .headers(headers.clone())
                .body(body.to_vec())
        })
        .await?;
        parse_response_ready(res).await
    }

    pub async fn get_anisette(&self) -> Result<AnisetteData, Error> {
        let mut locked = self.anisette.lock().await;
        if locked.needs_refresh() {
            *locked = locked.refresh().await?;
        }
        Ok(locked.clone())
    }

    async fn reset_anisette(&self) -> Result<AnisetteData, Error> {
        let mut locked = self.anisette.lock().await;
        *locked = locked.reset_and_refresh().await?;
        Ok(locked.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refused_identity_only_matches_29004() {
        assert!(is_refused_identity_error(&Error::AuthSrpWithMessage(
            -29004,
            "This action could not be completed due to possible environment mismatch.".into(),
        )));
        assert!(!is_refused_identity_error(&Error::AuthSrpWithMessage(
            -22406,
            "Incorrect password".into(),
        )));
        assert!(!is_refused_identity_error(&Error::AuthSrpWithMessage(
            -1,
            "Unexpected response".into(),
        )));
        assert!(!is_refused_identity_error(&Error::Bad2faCode));
    }

    #[test]
    fn derive_srp_password_supports_s2k_and_s2k_fo() {
        let salt = b"0123456789abcdef";
        let s2k = derive_srp_password("example-pass", salt, 1000, Some("s2k")).unwrap();
        let default = derive_srp_password("example-pass", salt, 1000, None).unwrap();
        let s2k_fo = derive_srp_password("example-pass", salt, 1000, Some("s2k_fo")).unwrap();
        assert_eq!(s2k, default);
        assert_ne!(s2k, s2k_fo);
    }
}
