use crate::Error;
use base64::{Engine, engine::general_purpose};
use reqwest::header::{HeaderMap, HeaderName, HeaderValue};

use crate::auth::account::{extract_apple_error_message, field, send_with_retry};
use crate::auth::{
    Account, AuthenticationExtras, LoginState, PhoneNumber, VerifyBody, VerifyCode, header_value,
};

impl Account {
    pub async fn send_2fa_to_devices(&self) -> Result<LoginState, Error> {
        let headers = self.build_2fa_headers(false).await?;

        let res = send_with_retry(|_| {
            self.client
                .get("https://gsa.apple.com/auth/verify/trusteddevice")
                .headers(headers.clone())
        })
        .await?;

        let status_code = res.status();
        log::info!("2FA: push to trusted devices -> HTTP {status_code}");

        if !status_code.is_success() {
            let body = res.text().await.unwrap_or_default();
            let msg = extract_apple_error_message(&body)
                .unwrap_or_else(|| format!("Failed to send 2FA to devices (HTTP {status_code})"));
            return Err(Error::AuthSrpWithMessage(status_code.as_u16() as i64, msg));
        }

        Ok(LoginState::Needs2FAVerification)
    }

    pub async fn send_sms_2fa_to_devices(&self, phone_id: u32) -> Result<LoginState, Error> {
        self.send_phone_2fa(phone_id, "sms").await
    }

    pub async fn send_voice_2fa_to_devices(&self, phone_id: u32) -> Result<LoginState, Error> {
        self.send_phone_2fa(phone_id, "voice").await
    }

    pub(crate) fn phone_body(phone_id: u32, mode: &str) -> VerifyBody {
        VerifyBody {
            phone_number: PhoneNumber { id: phone_id },
            mode: mode.to_string(),
            security_code: None,
        }
    }

    /// Calls Apple's real `PUT https://gsa.apple.com/auth/verify/phone` endpoint
    /// with `mode: "sms"` or `mode: "voice"`.
    async fn send_phone_2fa(&self, phone_id: u32, mode: &str) -> Result<LoginState, Error> {
        let headers = self.build_2fa_headers(true).await?;

        let body = Self::phone_body(phone_id, mode);

        let res = send_with_retry(|_| {
            self.client
                .put("https://gsa.apple.com/auth/verify/phone")
                .headers(headers.clone())
                .json(&body)
        })
        .await?;

        let status_code = res.status();
        log::info!("2FA: request {mode} code to phone id {phone_id} -> HTTP {status_code}");

        if !status_code.is_success() {
            let raw = res.text().await.unwrap_or_default();
            log::warn!(
                "2FA: {mode} request failed -> HTTP {status_code}: {}",
                raw.chars().take(400).collect::<String>()
            );
            let msg = if status_code.as_u16() == 423 || status_code.as_u16() == 429 {
                extract_apple_error_message(&raw).unwrap_or_else(|| {
                    format!(
                        "Too many {mode} code requests (HTTP {status_code}). Wait a few minutes and try again."
                    )
                })
            } else {
                extract_apple_error_message(&raw).unwrap_or_else(|| {
                    format!("Failed to send {mode} 2FA code (HTTP {status_code})")
                })
            };
            return Err(Error::AuthSrpWithMessage(status_code.as_u16() as i64, msg));
        }

        Ok(LoginState::NeedsSMS2FAVerification(body))
    }

    pub async fn get_auth_extras(&self) -> Result<AuthenticationExtras, Error> {
        let headers = self.build_2fa_headers(true).await?;

        let req = send_with_retry(|_| {
            self.client
                .get("https://gsa.apple.com/auth")
                .headers(headers.clone())
                .header("Accept", "application/json")
        })
        .await?;
        let status = req.status();
        let status_code = status.as_u16();
        log::info!("2FA: GET /auth (trusted phones) -> HTTP {status_code}");
        if !status.is_success() {
            return Err(Error::GeneralHttpError {
                url: req.url().to_string(),
                status: status_code,
            });
        }
        let mut new_state = req.json::<AuthenticationExtras>().await?;
        if status_code == 201
            && let Some(id) = new_state.trusted_phone_numbers.first().map(|p| p.id)
        {
            new_state.new_state = Some(LoginState::NeedsSMS2FAVerification(VerifyBody {
                phone_number: PhoneNumber { id },
                mode: "sms".to_string(),
                security_code: None,
            }));
        }

        Ok(new_state)
    }

    pub async fn verify_2fa(&self, code: String) -> Result<LoginState, Error> {
        // The code is typed by the user, so it may hold characters a header can't carry.
        let code = HeaderValue::from_str(&code).map_err(|_| Error::Bad2faCode)?;
        let headers = self.build_2fa_headers(false).await?;
        let res = send_with_retry(|_| {
            self.client
                .get("https://gsa.apple.com/grandslam/GsService2/validate")
                .headers(headers.clone())
                .header(HeaderName::from_static("security-code"), code.clone())
        })
        .await?;

        let status_code = res.status();
        if !status_code.is_success() {
            return Err(Error::GeneralHttpError {
                url: res.url().to_string(),
                status: status_code.as_u16(),
            });
        }

        let res: plist::Dictionary = plist::from_bytes(res.text().await?.as_bytes())?;
        let status = res
            .get("Status")
            .and_then(|s| s.as_dictionary())
            .unwrap_or(&res);
        log::info!(
            "2FA: verify device code -> ec {:?}, em {:?}",
            status.get("ec").and_then(|v| v.as_signed_integer()),
            status.get("em").and_then(|v| v.as_string())
        );

        super::check_error(&res)?;

        Ok(LoginState::NeedsLogin)
    }

    pub async fn verify_sms_2fa(
        &self,
        code: String,
        mut body: VerifyBody,
    ) -> Result<LoginState, Error> {
        let headers = self.build_2fa_headers(true).await?;
        body.security_code = Some(VerifyCode { code });
        let res = send_with_retry(|_| {
            self.client
                .post("https://gsa.apple.com/auth/verify/phone/securitycode")
                .headers(headers.clone())
                .json(&body)
        })
        .await?;

        let status_code = res.status();
        if !status_code.is_success() {
            // Apple's error body explains why (wrong code, expired, locked); no secrets in it.
            let raw = res.text().await.unwrap_or_default();
            log::info!(
                "2FA: verify SMS code -> HTTP {status_code}: {}",
                raw.chars().take(400).collect::<String>()
            );
            if status_code.as_u16() == 423 || status_code.as_u16() == 429 {
                let msg = extract_apple_error_message(&raw).unwrap_or_else(|| {
                    format!("Too many verification attempts (HTTP {status_code}). Wait a few minutes and try again.")
                });
                return Err(Error::AuthSrpWithMessage(status_code.as_u16() as i64, msg));
            }
            return Err(Error::Bad2faCode);
        }
        log::info!("2FA: verify SMS code -> HTTP {status_code}");

        Ok(LoginState::NeedsLogin)
    }

    async fn build_2fa_headers(&self, sms: bool) -> Result<HeaderMap, Error> {
        let spd = self.spd.as_ref().ok_or(Error::Parse)?;
        let dsid = field(spd, "adsid", |v| v.as_string())?;
        let token = field(spd, "GsIdmsToken", |v| v.as_string())?;

        let identity_token = general_purpose::STANDARD.encode(format!("{}:{}", dsid, token));

        let mut headers = HeaderMap::new();
        let valid_anisette = self.get_anisette().await?;
        for (k, v) in valid_anisette.generate_headers(false, true, true) {
            headers.insert(
                HeaderName::from_bytes(k.as_bytes()).map_err(|_| Error::Parse)?,
                header_value(&v)?,
            );
        }
        if !sms {
            headers.insert("Content-Type", HeaderValue::from_static("text/x-xml-plist"));
            headers.insert("Accept", HeaderValue::from_static("text/x-xml-plist"));
        } else {
            headers.insert("Content-Type", HeaderValue::from_static("application/json"));
            headers.insert("Accept", HeaderValue::from_static("application/json"));
        }
        headers.insert(
            "User-Agent",
            header_value(&valid_anisette.user_agent)?,
        );
        headers.insert("Accept-Language", HeaderValue::from_static("en-us"));
        headers.insert(
            "X-Apple-Identity-Token",
            header_value(&identity_token)?,
        );

        if let Ok(locale) = valid_anisette.get_header("x-apple-locale") {
            headers.insert("Loc", header_value(&locale)?);
        }

        Ok(headers)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phone_body_matches_apple_sms_and_voice_schema() {
        let sms = serde_json::to_value(Account::phone_body(2, "sms")).unwrap();
        assert_eq!(sms["phoneNumber"]["id"], 2);
        assert_eq!(sms["mode"], "sms");

        let voice = serde_json::to_value(Account::phone_body(2, "voice")).unwrap();
        assert_eq!(voice["phoneNumber"]["id"], 2);
        assert_eq!(voice["mode"], "voice");
    }
}
