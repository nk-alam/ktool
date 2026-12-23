//! Official Apple App Store Connect REST API client (`.p8` API Key + Key ID + Issuer ID).
//!
//! Uses pure-Rust ES256 JWT authentication (`p256`) so paid Apple Developer
//! accounts can register devices, bundle IDs, signing certificates, and
//! provisioning profiles with no Apple ID password, no 2FA, and no Anisette.

use std::path::Path;
use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use p256::ecdsa::{Signature, SigningKey, signature::Signer};
use p256::pkcs8::DecodePrivateKey;
use rand::rngs::OsRng;
use rcgen::{DnType, KeyPair, PKCS_RSA_SHA256};
use reqwest::Client;
use rsa::RsaPrivateKey;
use rsa::pkcs8::EncodePrivateKey;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::Error;
use crate::utils::{CertificateIdentity, MobileProvision, key_file};
use crate::secrets;

const ASC_BASE: &str = "https://api.appstoreconnect.apple.com/v1";

#[derive(Debug, Clone)]
pub struct AscDevice {
    pub id: String,
    pub name: String,
    pub udid: String,
    pub platform: String,
}

#[derive(Debug, Clone)]
pub struct AscCertificate {
    pub id: String,
    pub name: String,
    pub serial_number: String,
    pub certificate_type: String,
    pub cert_der: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct AscKeyInfo {
    pub device_count: usize,
}

pub struct AppStoreConnectClient {
    key_id: String,
    issuer_id: String,
    signing_key: SigningKey,
    client: Client,
}

impl AppStoreConnectClient {
    pub fn new(key_id: impl Into<String>, issuer_id: impl Into<String>, p8_pem: &str) -> Result<Self, Error> {
        let key_id = key_id.into().trim().to_string();
        let issuer_id = issuer_id.into().trim().to_string();
        if key_id.is_empty() || issuer_id.is_empty() {
            return Err(Error::Certificate(
                "App Store Connect Key ID and Issuer ID are both required.".into(),
            ));
        }

        let signing_key = SigningKey::from_pkcs8_pem(p8_pem.trim()).map_err(|e| {
            Error::Certificate(format!(
                "Invalid .p8 private key (expected PKCS#8 EC P-256 PEM): {e}"
            ))
        })?;

        let client = reqwest::ClientBuilder::new()
            .connect_timeout(Duration::from_secs(15))
            .timeout(Duration::from_secs(30))
            .build()?;

        Ok(Self {
            key_id,
            issuer_id,
            signing_key,
            client,
        })
    }

    /// Generates an Apple-compatible ES256 JWT valid for 15 minutes (Apple's max is 20 minutes).
    pub fn build_jwt(&self) -> Result<String, Error> {
        let now = chrono::Utc::now().timestamp();
        self.build_jwt_at(now)
    }

    fn build_jwt_at(&self, now_unix: i64) -> Result<String, Error> {
        let header = json!({
            "alg": "ES256",
            "kid": self.key_id,
            "typ": "JWT",
        });
        let payload = json!({
            "iss": self.issuer_id,
            "iat": now_unix,
            "exp": now_unix + 15 * 60,
            "aud": "appstoreconnect-v1",
        });

        let header_b64 = URL_SAFE_NO_PAD.encode(serde_json::to_vec(&header)?);
        let payload_b64 = URL_SAFE_NO_PAD.encode(serde_json::to_vec(&payload)?);
        let signing_input = format!("{header_b64}.{payload_b64}");

        let signature: Signature = self.signing_key.sign(signing_input.as_bytes());
        let sig_b64 = URL_SAFE_NO_PAD.encode(signature.to_bytes());
        Ok(format!("{signing_input}.{sig_b64}"))
    }

    async fn request(&self, method: reqwest::Method, path: &str, body: Option<Value>) -> Result<Value, Error> {
        let token = self.build_jwt()?;
        let url = format!("{ASC_BASE}{path}");
        let mut req = self.client.request(method, &url).bearer_auth(token);
        if let Some(json_body) = body {
            req = req.json(&json_body);
        }
        let resp = req.send().await?;
        let status = resp.status();
        let text = resp.text().await?;
        if !status.is_success() {
            let detail = extract_asc_error(&text)
                .unwrap_or_else(|| format!("HTTP {status}"));
            return Err(Error::DeveloperApi {
                url,
                result_code: status.as_u16() as i64,
                http_code: Some(status.as_u16()),
                message: detail,
            });
        }
        Ok(serde_json::from_str(&text)?)
    }

    /// Validates the `.p8` key, Key ID, and Issuer ID against Apple's live API.
    pub async fn verify(&self) -> Result<AscKeyInfo, Error> {
        let devices = self.list_devices().await?;
        Ok(AscKeyInfo {
            device_count: devices.len(),
        })
    }

    pub async fn list_devices(&self) -> Result<Vec<AscDevice>, Error> {
        let json = self
            .request(reqwest::Method::GET, "/devices?limit=200", None)
            .await?;
        let items = json
            .get("data")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        Ok(items
            .into_iter()
            .filter_map(|item| {
                let id = item.get("id")?.as_str()?.to_string();
                let attrs = item.get("attributes")?;
                Some(AscDevice {
                    id,
                    name: attrs.get("name")?.as_str()?.to_string(),
                    udid: attrs.get("udid")?.as_str()?.to_string(),
                    platform: attrs
                        .get("platform")
                        .and_then(Value::as_str)
                        .unwrap_or("IOS")
                        .to_string(),
                })
            })
            .collect())
    }

    pub async fn ensure_device(&self, udid: &str, name: &str) -> Result<AscDevice, Error> {
        let existing = self.list_devices().await?;
        if let Some(dev) = existing
            .into_iter()
            .find(|d| d.udid.eq_ignore_ascii_case(udid))
        {
            return Ok(dev);
        }

        let body = json!({
            "data": {
                "type": "devices",
                "attributes": {
                    "name": name,
                    "platform": "IOS",
                    "udid": udid,
                }
            }
        });
        let resp = self
            .request(reqwest::Method::POST, "/devices", Some(body))
            .await?;
        let data = resp.get("data").ok_or(Error::Parse)?;
        let id = data.get("id").and_then(Value::as_str).ok_or(Error::Parse)?;
        Ok(AscDevice {
            id: id.to_string(),
            name: name.to_string(),
            udid: udid.to_string(),
            platform: "IOS".to_string(),
        })
    }

    pub async fn ensure_bundle_id(&self, identifier: &str, name: &str) -> Result<String, Error> {
        let query = format!("/bundleIds?filter[identifier]={identifier}&limit=5");
        let resp = self.request(reqwest::Method::GET, &query, None).await?;
        if let Some(arr) = resp.get("data").and_then(Value::as_array)
            && let Some(found) = arr.iter().find(|item| {
                item.get("attributes")
                    .and_then(|a| a.get("identifier"))
                    .and_then(Value::as_str)
                    == Some(identifier)
            })
            && let Some(id) = found.get("id").and_then(Value::as_str)
        {
            return Ok(id.to_string());
        }

        let clean_name = super::strip_invalid_chars(name);
        let display = if clean_name.is_empty() {
            "kTool App".to_string()
        } else {
            clean_name
        };

        let body = json!({
            "data": {
                "type": "bundleIds",
                "attributes": {
                    "identifier": identifier,
                    "name": display,
                    "platform": "IOS",
                }
            }
        });
        let created = self
            .request(reqwest::Method::POST, "/bundleIds", Some(body))
            .await?;
        created
            .get("data")
            .and_then(|d| d.get("id"))
            .and_then(Value::as_str)
            .map(str::to_string)
            .ok_or(Error::Parse)
    }

    pub async fn list_certificates(&self) -> Result<Vec<AscCertificate>, Error> {
        let json = self
            .request(
                reqwest::Method::GET,
                "/certificates?filter[certificateType]=IOS_DEVELOPMENT,DEVELOPMENT&limit=50",
                None,
            )
            .await?;
        let items = json
            .get("data")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        Ok(items
            .into_iter()
            .filter_map(|item| {
                let id = item.get("id")?.as_str()?.to_string();
                let attrs = item.get("attributes")?;
                let content = attrs.get("certificateContent")?.as_str()?;
                let cert_der = STANDARD.decode(content).ok()?;
                Some(AscCertificate {
                    id,
                    name: attrs
                        .get("displayName")
                        .or_else(|| attrs.get("name"))
                        .and_then(Value::as_str)
                        .unwrap_or("iOS Development")
                        .to_string(),
                    serial_number: attrs
                        .get("serialNumber")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_string(),
                    certificate_type: attrs
                        .get("certificateType")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_string(),
                    cert_der,
                })
            })
            .collect())
    }

    pub async fn create_development_certificate(&self, csr_pem: &str) -> Result<AscCertificate, Error> {
        let csr_b64 = STANDARD.encode(csr_pem.as_bytes());
        let body = json!({
            "data": {
                "type": "certificates",
                "attributes": {
                    "certificateType": "IOS_DEVELOPMENT",
                    "csrContent": csr_b64,
                }
            }
        });
        let resp = self
            .request(reqwest::Method::POST, "/certificates", Some(body))
            .await?;
        let data = resp.get("data").ok_or(Error::Parse)?;
        let id = data.get("id").and_then(Value::as_str).ok_or(Error::Parse)?;
        let attrs = data.get("attributes").ok_or(Error::Parse)?;
        let content = attrs
            .get("certificateContent")
            .and_then(Value::as_str)
            .ok_or(Error::Parse)?;
        let cert_der = STANDARD.decode(content).map_err(|_| Error::Parse)?;
        Ok(AscCertificate {
            id: id.to_string(),
            name: attrs
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("iOS Development")
                .to_string(),
            serial_number: attrs
                .get("serialNumber")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string(),
            certificate_type: "IOS_DEVELOPMENT".to_string(),
            cert_der,
        })
    }

    pub async fn create_development_profile(
        &self,
        name: &str,
        bundle_id_resource_id: &str,
        cert_id: &str,
        device_ids: &[String],
    ) -> Result<MobileProvision, Error> {
        let devices_rel: Vec<Value> = device_ids
            .iter()
            .map(|id| json!({ "type": "devices", "id": id }))
            .collect();
        let body = json!({
            "data": {
                "type": "profiles",
                "attributes": {
                    "name": name,
                    "profileType": "IOS_APP_DEVELOPMENT",
                },
                "relationships": {
                    "bundleId": {
                        "data": { "type": "bundleIds", "id": bundle_id_resource_id }
                    },
                    "certificates": {
                        "data": [{ "type": "certificates", "id": cert_id }]
                    },
                    "devices": {
                        "data": devices_rel
                    }
                }
            }
        });
        let resp = self
            .request(reqwest::Method::POST, "/profiles", Some(body))
            .await?;
        let content = resp
            .get("data")
            .and_then(|d| d.get("attributes"))
            .and_then(|a| a.get("profileContent"))
            .and_then(Value::as_str)
            .ok_or(Error::Parse)?;
        let bytes = STANDARD.decode(content).map_err(|_| Error::Parse)?;
        MobileProvision::load_with_bytes(bytes)
    }

    /// End-to-end signing asset provisioning via the official App Store Connect API.
    pub async fn ensure_signing_assets(
        &self,
        config_dir: &Path,
        bundle_id: &str,
        app_name: &str,
        udid: &str,
        device_name: &str,
    ) -> Result<(CertificateIdentity, MobileProvision), Error> {
        let key_dir = config_dir.join("asc_keys").join(&self.key_id);
        std::fs::create_dir_all(&key_dir)?;

        let existing_certs = self.list_certificates().await?;
        let (cert, key_pem) = if let Some(saved_pem) = key_file::load(&key_dir, secrets::vault())? {
            let priv_key = RsaPrivateKey::from_pkcs8_pem(&saved_pem)?;
            use rsa::pkcs1::EncodeRsaPublicKey;
            let pub_der = priv_key.to_public_key().to_pkcs1_der()?.as_bytes().to_vec();
            let matched = existing_certs.into_iter().find(|c| {
                x509_certificate::X509Certificate::from_der(&c.cert_der)
                    .ok()
                    .is_some_and(|x| x.public_key_data().as_ref() == pub_der.as_slice())
            });
            if let Some(found) = matched {
                (found, saved_pem)
            } else {
                self.generate_and_upload_cert(&key_dir).await?
            }
        } else {
            self.generate_and_upload_cert(&key_dir).await?
        };

        let device = self.ensure_device(udid, device_name).await?;
        let bundle_res_id = self.ensure_bundle_id(bundle_id, app_name).await?;
        let profile_name = format!(
            "kTool {} {}",
            super::strip_invalid_chars(app_name),
            chrono::Utc::now().format("%Y%m%d%H%M")
        );
        let provision = self
            .create_development_profile(&profile_name, &bundle_res_id, &cert.id, &[device.id])
            .await?;

        let identity =
            CertificateIdentity::from_der_and_pkcs8_pem(&cert.cert_der, &key_pem, cert.serial_number)?;
        Ok((identity, provision))
    }

    async fn generate_and_upload_cert(&self, key_dir: &Path) -> Result<(AscCertificate, String), Error> {
        let priv_key = RsaPrivateKey::new(&mut OsRng, 2048)?;
        let priv_der = priv_key.to_pkcs8_der()?;
        let key_pem = priv_key.to_pkcs8_pem(Default::default())?.to_string();
        let kp = KeyPair::from_der(priv_der.as_bytes())?;

        let mut params = rcgen::CertificateParams::new(vec![]);
        params.alg = &PKCS_RSA_SHA256;
        params.key_pair = Some(kp);
        params
            .distinguished_name
            .push(DnType::CommonName, "kTool");
        let csr_pem = rcgen::Certificate::from_params(params)?.serialize_request_pem()?;

        let cert = self.create_development_certificate(&csr_pem).await?;
        key_file::save(key_dir, secrets::vault(), &key_pem)?;
        Ok((cert, key_pem))
    }
}

#[derive(Deserialize)]
struct AscErrorBody {
    errors: Vec<AscErrorItem>,
}

#[derive(Deserialize)]
struct AscErrorItem {
    title: Option<String>,
    detail: Option<String>,
    code: Option<String>,
}

fn extract_asc_error(body: &str) -> Option<String> {
    let parsed: AscErrorBody = serde_json::from_str(body).ok()?;
    let first = parsed.errors.first()?;
    let msg = first
        .detail
        .as_deref()
        .or(first.title.as_deref())?
        .trim();
    if msg.is_empty() {
        return None;
    }
    Some(match first.code.as_deref() {
        Some(code) if !code.is_empty() => format!("{msg} ({code})"),
        _ => msg.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use p256::pkcs8::EncodePrivateKey;

    #[test]
    fn builds_valid_es256_jwt_for_app_store_connect() {
        let sk = SigningKey::random(&mut OsRng);
        let pem = sk.to_pkcs8_pem(Default::default()).unwrap().to_string();
        let client = AppStoreConnectClient::new("KEY123", "ISSUER-UUID", &pem).unwrap();

        let jwt = client.build_jwt_at(1_700_000_000).unwrap();
        let parts: Vec<&str> = jwt.split('.').collect();
        assert_eq!(parts.len(), 3);

        let header: Value =
            serde_json::from_slice(&URL_SAFE_NO_PAD.decode(parts[0]).unwrap()).unwrap();
        let claims: Value =
            serde_json::from_slice(&URL_SAFE_NO_PAD.decode(parts[1]).unwrap()).unwrap();
        assert_eq!(header["alg"], "ES256");
        assert_eq!(header["kid"], "KEY123");
        assert_eq!(header["typ"], "JWT");
        assert_eq!(claims["iss"], "ISSUER-UUID");
        assert_eq!(claims["aud"], "appstoreconnect-v1");
        assert_eq!(claims["iat"], 1_700_000_000);
        assert_eq!(claims["exp"], 1_700_000_900);
        assert_eq!(URL_SAFE_NO_PAD.decode(parts[2]).unwrap().len(), 64);
    }

    #[test]
    fn extracts_asc_api_error_detail() {
        let raw = r#"{"errors":[{"code":"NOT_AUTHORIZED","title":"Authentication credentials are missing or invalid.","detail":"Provide a properly configured and signed bearer token."}]}"#;
        assert_eq!(
            extract_asc_error(raw),
            Some("Provide a properly configured and signed bearer token. (NOT_AUTHORIZED)".into())
        );
    }
}
