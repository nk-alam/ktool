mod login;
mod token;
mod two_factor_auth;

use std::time::Duration;

use aes::cipher::BlockModeDecrypt;
use cbc::cipher::{KeyIvInit, block_padding::Pkcs7};
use hmac::{Hmac, KeyInit, Mac};
use reqwest::header::HeaderValue;
use reqwest::{RequestBuilder, Response};
use sha2::Sha256;
use srp::ClientVerifier;

use crate::Error;

pub(super) const MAX_GSA_RETRIES: u32 = 4;

pub(super) fn is_retryable_status(status: u16) -> bool {
    matches!(status, 502 | 503 | 504)
}

pub(super) fn is_retryable_reqwest_error(err: &reqwest::Error) -> bool {
    err.is_connect() || err.is_timeout() || err.is_request()
}

/// Sends an Apple request, retrying dropped/stale keep-alive sockets and
/// transient 502/503/504 edge statuses with exponential backoff. Retries force
/// `Connection: close` so hyper always establishes a fresh socket.
pub(super) async fn send_with_retry<F>(mut build_request: F) -> Result<Response, Error>
where
    F: FnMut(bool) -> RequestBuilder,
{
    let mut attempt: u32 = 0;
    loop {
        let force_close = attempt > 0;
        let req = if force_close {
            build_request(true).header(reqwest::header::CONNECTION, HeaderValue::from_static("close"))
        } else {
            build_request(false)
        };

        match req.send().await {
            Ok(resp) => {
                let status = resp.status().as_u16();
                if is_retryable_status(status) && attempt < MAX_GSA_RETRIES {
                    attempt += 1;
                    let delay = Duration::from_millis(400 * (1u64 << (attempt - 1)));
                    log::warn!(
                        "Transient HTTP {status} from {}; retrying {attempt}/{MAX_GSA_RETRIES} in {delay:?}",
                        resp.url()
                    );
                    tokio::time::sleep(delay).await;
                    continue;
                }
                return Ok(resp);
            }
            Err(err) if is_retryable_reqwest_error(&err) && attempt < MAX_GSA_RETRIES => {
                attempt += 1;
                let delay = Duration::from_millis(400 * (1u64 << (attempt - 1)));
                log::warn!(
                    "Transient request error ({err}); retrying with fresh socket {attempt}/{MAX_GSA_RETRIES} in {delay:?}"
                );
                tokio::time::sleep(delay).await;
            }
            Err(err) => return Err(err.into()),
        }
    }
}

/// Extracts Apple's human-readable error message from a JSON 2FA response body
/// (without leaking secrets or dumping huge HTML pages).
pub(super) fn extract_apple_error_message(body: &str) -> Option<String> {
    let val: serde_json::Value = serde_json::from_str(body).ok()?;
    for key in ["service_errors", "serviceErrors"] {
        if let Some(arr) = val.get(key).and_then(|v| v.as_array()) {
            for item in arr {
                if let Some(msg) = item.get("message").and_then(|v| v.as_str()) {
                    let trimmed = msg.trim();
                    if !trimmed.is_empty() {
                        let code = item.get("code").and_then(|v| v.as_str());
                        return Some(match code {
                            Some(c) if !c.is_empty() => format!("{trimmed} (code {c})"),
                            _ => trimmed.to_string(),
                        });
                    }
                }
            }
        }
    }
    val.get("em")
        .or_else(|| val.get("message"))
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

pub async fn parse_response(
    res: Result<Response, reqwest::Error>,
) -> Result<plist::Dictionary, Error> {
    parse_response_ready(res?).await
}

pub async fn parse_response_ready(res: Response) -> Result<plist::Dictionary, Error> {
    let status = res.status();

    if !status.is_success() {
        return Err(Error::GeneralHttpError {
            url: res.url().to_string(),
            status: status.as_u16(),
        });
    }

    let text = res.text().await?;
    let res: plist::Dictionary = plist::from_bytes(text.as_bytes())?;
    res.get("Response")
        .and_then(|response| response.as_dictionary())
        .cloned()
        .ok_or(Error::Parse)
}

pub fn check_error(res: &plist::Dictionary) -> Result<(), Error> {
    let res = match res.get("Status") {
        Some(plist::Value::Dictionary(d)) => d,
        _ => res,
    };

    let code = res
        .get("ec")
        .and_then(|v| v.as_signed_integer())
        .ok_or(Error::Parse)?;
    if code != 0 {
        let message = res
            .get("em")
            .and_then(|v| v.as_string())
            .unwrap_or("Unknown error");
        return Err(Error::AuthSrpWithMessage(code, message.to_owned()));
    }

    Ok(())
}

pub fn decrypt_cbc(usr: &ClientVerifier<Sha256>, data: &[u8]) -> Result<Vec<u8>, Error> {
    let extra_data_key = create_session_key(usr, "extra data key:");
    let extra_data_iv = create_session_key(usr, "extra data iv:");
    let extra_data_iv = &extra_data_iv[..16];

    cbc::Decryptor::<aes::Aes256>::new_from_slices(&extra_data_key, extra_data_iv)
        .unwrap()
        .decrypt_padded_vec::<Pkcs7>(data)
        .map_err(|_| Error::Parse)
}

/// Reads a required field of an Apple response, which is an error rather than a crash
/// when Apple changes or omits it.
pub(super) fn field<'a, T>(
    dict: &'a plist::Dictionary,
    key: &str,
    convert: impl FnOnce(&'a plist::Value) -> Option<T>,
) -> Result<T, Error> {
    dict.get(key).and_then(convert).ok_or_else(|| {
        log::error!("Apple response has no usable {key:?} field");
        Error::Parse
    })
}

pub fn create_session_key(usr: &ClientVerifier<Sha256>, name: &str) -> Vec<u8> {
    Hmac::<Sha256>::new_from_slice(usr.key())
        .unwrap()
        .chain_update(name.as_bytes())
        .finalize()
        .into_bytes()
        .to_vec()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retryable_status_matches_edge_5xx_only() {
        for s in [502, 503, 504] {
            assert!(is_retryable_status(s));
        }
        for s in [200, 400, 403, 423, 429, 500] {
            assert!(!is_retryable_status(s));
        }
    }

    #[test]
    fn extracts_service_error_messages() {
        let body = r#"{"service_errors":[{"code":"-28248","message":"Too many verification codes have been sent."}]}"#;
        assert_eq!(
            extract_apple_error_message(body),
            Some("Too many verification codes have been sent. (code -28248)".to_string())
        );
        let html = "<html>503</html>";
        assert_eq!(extract_apple_error_message(html), None);
    }
}
