//! Saved offline signing credentials (`.p12` + `.mobileprovision`) and
//! official App Store Connect API keys (`.p8` + Key ID + Issuer ID).
//!
//! `.p12` passwords are stored in the OS keyring (`ktool_core::secrets`) whenever
//! available, never in plain text inside `accounts.json`.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use ktool_core::Error;
use ktool_core::secrets;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CertificateProfile {
    pub id: String,
    pub label: String,
    pub p12_path: PathBuf,
    pub provision_path: PathBuf,
    pub team_id: Option<String>,
    pub app_id: Option<String>,
    pub is_wildcard: bool,
    pub expires_at: String,
    pub device_count: usize,
    pub allows_all_devices: bool,
    /// Keyring entry ID holding the `.p12` password (never written in plaintext when vault works).
    #[serde(default)]
    password_secret_id: Option<String>,
    #[serde(default)]
    fallback_password: Option<String>,
    /// Cached live OCSP check result (`"good"`, `"revoked"`, or `"unknown"`).
    #[serde(default)]
    pub revocation_status: Option<String>,
    #[serde(default)]
    pub revocation_detail: Option<String>,
    #[serde(default)]
    pub revocation_checked_at: Option<String>,
}

impl CertificateProfile {
    pub fn new(
        label: String,
        p12_path: PathBuf,
        provision_path: PathBuf,
        team_id: Option<String>,
        app_id: Option<String>,
        is_wildcard: bool,
        expires_at: String,
        device_count: usize,
        allows_all_devices: bool,
        password: &str,
    ) -> Self {
        let id = Uuid::new_v4().to_string();
        let mut profile = Self {
            id: id.clone(),
            label,
            p12_path,
            provision_path,
            team_id,
            app_id,
            is_wildcard,
            expires_at,
            device_count,
            allows_all_devices,
            password_secret_id: None,
            fallback_password: None,
            revocation_status: None,
            revocation_detail: None,
            revocation_checked_at: None,
        };
        profile.store_password(password);
        profile
    }

    pub fn store_password(&mut self, password: &str) {
        if let Some(vault) = secrets::vault() {
            let key = format!("cert-password:{}", self.id);
            if vault.put(&key, password.as_bytes()).is_ok() {
                self.password_secret_id = Some(key);
                self.fallback_password = None;
                return;
            }
        }
        self.fallback_password = Some(password.to_string());
    }

    pub fn load_password(&self) -> Result<String, Error> {
        if let (Some(key), Some(vault)) = (&self.password_secret_id, secrets::vault()) {
            let bytes = vault
                .get(key)?
                .ok_or_else(|| Error::Certificate("Saved .p12 password missing from keyring".into()))?;
            return String::from_utf8(bytes)
                .map_err(|_| Error::Certificate("Saved .p12 password is not valid UTF-8".into()));
        }
        Ok(self.fallback_password.clone().unwrap_or_default())
    }

    pub fn is_revoked(&self) -> bool {
        self.revocation_status.as_deref() == Some("revoked")
    }

    pub fn forget_secret(&self) {
        if let (Some(key), Some(vault)) = (&self.password_secret_id, secrets::vault()) {
            secrets::forget(vault, key);
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AscApiKeyProfile {
    pub id: String,
    pub label: String,
    pub key_id: String,
    pub issuer_id: String,
    pub p8_path: PathBuf,
}

impl AscApiKeyProfile {
    pub fn new(label: String, key_id: String, issuer_id: String, p8_path: PathBuf) -> Self {
        Self {
            id: Uuid::new_v4().to_string(),
            label,
            key_id: key_id.trim().to_string(),
            issuer_id: issuer_id.trim().to_string(),
            p8_path,
        }
    }
}
