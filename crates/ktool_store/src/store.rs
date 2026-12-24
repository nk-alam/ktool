use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use ktool_core::secrets::{self, Vault};
use ktool_core::{Error, write_private};
use ktool_utils::SignerOptions;

use crate::{
    AscApiKeyProfile, CertificateProfile, GsaAccount, RefreshApp, RefreshDevice, RefreshRecord,
};

/// Older refresh attempts are dropped beyond this many.
const REFRESH_HISTORY_LIMIT: usize = 50;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AppSourceConfig {
    pub id: String,
    pub name: String,
    pub url: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
}

fn default_true() -> bool {
    true
}

impl AppSourceConfig {
    pub fn new(name: impl Into<String>, url: impl Into<String>, enabled: bool) -> Self {
        Self {
            id: uuid::Uuid::new_v4().to_string(),
            name: name.into(),
            url: url.into(),
            enabled,
        }
    }
}

#[derive(Debug, Serialize, Deserialize, Default, Clone)]
pub struct AccountStore {
    selected_account: Option<String>,      // Email
    accounts: HashMap<String, GsaAccount>, // Email -> GsaAccount
    #[serde(default)]
    refreshes: HashMap<String, RefreshDevice>, // UDID -> RefreshDevice (apps?)
    #[serde(default)]
    refresh_history: Vec<RefreshRecord>, // Newest first
    #[serde(default)]
    presets: HashMap<String, SignerOptions>, // Original bundle ID -> last used options
    #[serde(default)]
    sources: Vec<String>, // Legacy addresses of app sources
    #[serde(default)]
    source_configs: Vec<AppSourceConfig>, // Dynamic multi-source Apps Store repos
    #[serde(default)]
    sources_initialized: bool,
    #[serde(default)]
    theme_preference: Option<String>, // None/"system", "dark", "light"
    #[serde(default)]
    locale: Option<String>, // None = system locale
    #[serde(default)]
    onboarding_completed: bool,
    #[serde(default)]
    cert_profiles: Vec<CertificateProfile>,
    #[serde(default)]
    selected_cert_id: Option<String>,
    #[serde(default)]
    asc_keys: Vec<AscApiKeyProfile>,
    #[serde(default)]
    selected_asc_key_id: Option<String>,
    #[serde(skip)]
    path: Option<PathBuf>,
}

impl AccountStore {
    pub async fn load(path: &Option<PathBuf>) -> Result<Self, Error> {
        if let Some(path) = path {
            let mut settings = if !path.exists() {
                Self::default()
            } else {
                let contents = tokio::fs::read_to_string(path).await?;
                serde_json::from_str(&contents)?
            };
            settings.path = Some(path.clone());
            Ok(settings)
        } else {
            Ok(Self::default())
        }
    }

    pub fn load_sync(path: &Option<PathBuf>) -> Result<Self, Error> {
        if let Some(path) = path {
            let mut settings = if !path.exists() {
                Self::default()
            } else {
                let contents = std::fs::read_to_string(path)?;
                serde_json::from_str(&contents)?
            };
            settings.path = Some(path.clone());
            Ok(settings)
        } else {
            Ok(Self::default())
        }
    }

    /// Like `load_sync`, but a file that cannot be parsed is moved aside so the app can
    /// start with an empty store without destroying what was there.
    pub fn load_or_recover_sync(path: &Path) -> Result<Self, Error> {
        let path_option = Some(path.to_path_buf());
        match Self::load_sync(&path_option) {
            Err(Error::SerdeJson(_)) => {
                std::fs::rename(path, path.with_extension("json.corrupt"))?;
                Self::load_sync(&path_option)
            }
            result => result,
        }
    }

    pub async fn save(&self) -> Result<(), Error> {
        if let Some(path) = &self.path {
            if let Some(parent) = path.parent() {
                tokio::fs::create_dir_all(parent).await?;
            }

            write_private(path, serde_json::to_string_pretty(self)?.as_bytes())?;
        }
        Ok(())
    }

    pub fn save_sync(&self) -> Result<(), Error> {
        if let Some(path) = &self.path {
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent)?;
            }

            write_private(path, serde_json::to_string_pretty(self)?.as_bytes())?;
        }
        Ok(())
    }

    pub fn accounts(&self) -> &HashMap<String, GsaAccount> {
        &self.accounts
    }

    pub fn path(&self) -> Option<PathBuf> {
        self.path.clone()
    }

    pub fn get_account(&self, email: &str) -> Option<&GsaAccount> {
        self.accounts.get(email)
    }

    pub async fn accounts_add(&mut self, account: GsaAccount) -> Result<(), Error> {
        let old_token = self.insert_account(account, secrets::vault());
        self.save().await?;
        forget_token(old_token, secrets::vault());
        Ok(())
    }

    pub fn accounts_add_sync(&mut self, account: GsaAccount) -> Result<(), Error> {
        let old_token = self.insert_account(account, secrets::vault());
        self.save_sync()?;
        forget_token(old_token, secrets::vault());
        Ok(())
    }

    /// Selects a new account, and returns the ID of the token it replaces.
    fn insert_account(
        &mut self,
        mut account: GsaAccount,
        vault: Option<&dyn Vault>,
    ) -> Option<String> {
        if let Some(vault) = vault
            && let Err(e) = account.protect(vault)
        {
            log::warn!("Keeping the session in the account store: {e}");
        }
        let email = account.email().clone();
        self.selected_account = Some(email.clone());
        self.accounts.insert(email, account).and_then(token_id)
    }

    /// Moves tokens that are still in the file into the keychain.
    pub fn protect_accounts_sync(&mut self) -> Result<(), Error> {
        match secrets::vault() {
            Some(vault) => self.protect_accounts_with(vault),
            None => Ok(()),
        }
    }

    fn protect_accounts_with(&mut self, vault: &dyn Vault) -> Result<(), Error> {
        let mut result = Ok(());
        let mut changed = false;
        for account in self.accounts.values_mut() {
            match account.protect(vault) {
                Ok(moved) => changed |= moved,
                // The next ones would fail too, each after a timeout.
                Err(e) => {
                    result = Err(e);
                    break;
                }
            }
        }
        if changed {
            self.save_sync()?;
        }
        result
    }

    pub async fn accounts_remove(&mut self, email: &str) -> Result<(), Error> {
        let old_token = self.accounts.remove(email).and_then(token_id);
        if self.selected_account.as_ref() == Some(&email.to_string()) {
            self.selected_account = None;
        }
        self.remove_account_refreshes(email);
        self.save().await?;
        forget_token(old_token, secrets::vault());
        Ok(())
    }

    pub fn accounts_remove_sync(&mut self, email: &str) -> Result<(), Error> {
        let old_token = self.accounts.remove(email).and_then(token_id);
        if self.selected_account.as_ref() == Some(&email.to_string()) {
            self.selected_account = None;
        }
        self.remove_account_refreshes(email);
        self.save_sync()?;
        forget_token(old_token, secrets::vault());
        Ok(())
    }

    /// Refreshes need the account that signed them; without it they fail forever.
    fn remove_account_refreshes(&mut self, email: &str) {
        for device in self.refreshes.values_mut() {
            let mut apps = std::mem::take(&mut device.apps);
            apps.retain(|app| device.account_for(app) != email);
            device.apps = apps;
        }
        self.refreshes.retain(|_, device| !device.apps.is_empty());
    }

    pub async fn account_select(&mut self, email: &str) -> Result<(), Error> {
        if self.accounts.contains_key(email) {
            self.selected_account = Some(email.to_string());
            self.save().await
        } else {
            Err(Error::Parse) // we need better errors
        }
    }

    pub fn account_select_sync(&mut self, email: &str) -> Result<(), Error> {
        if self.accounts.contains_key(email) {
            self.selected_account = Some(email.to_string());
            self.save_sync()
        } else {
            Err(Error::Parse) // we need better errors
        }
    }

    pub fn selected_account(&self) -> Option<&GsaAccount> {
        if let Some(email) = &self.selected_account {
            self.accounts.get(email)
        } else {
            None
        }
    }

    pub fn locale(&self) -> Option<&str> {
        self.locale.as_deref()
    }

    pub fn set_locale_sync(&mut self, locale: Option<String>) -> Result<(), Error> {
        self.locale = locale;
        self.save_sync()
    }

    pub async fn accounts_add_from_session(
        &mut self,
        email: String,
        account: ktool_core::auth::Account,
    ) -> Result<(), Error> {
        let first_name = account.get_name().0;
        let s = ktool_core::developer::DeveloperSession::using_account(account).await?;
        let teams_response = s.qh_list_teams().await?;
        let adsid = s.adsid().clone();
        let xcode_gs_token = s.xcode_gs_token().clone();

        let team_id = if teams_response.teams.is_empty() {
            "".to_string()
        } else {
            teams_response.teams[0].team_id.clone()
        };

        let account = GsaAccount::new(email, first_name, adsid, xcode_gs_token, team_id);

        self.accounts_add(account).await?;

        Ok(())
    }

    pub async fn update_account_team(&mut self, email: &str, team_id: String) -> Result<(), Error> {
        if let Some(account) = self.accounts.get_mut(email) {
            account.set_team_id(team_id);
            self.save().await
        } else {
            Err(Error::Parse)
        }
    }

    pub fn update_account_team_sync(&mut self, email: &str, team_id: String) -> Result<(), Error> {
        if let Some(account) = self.accounts.get_mut(email) {
            account.set_team_id(team_id);
            self.save_sync()
        } else {
            Err(Error::Parse)
        }
    }

    pub fn refreshes(&self) -> &HashMap<String, RefreshDevice> {
        &self.refreshes
    }

    /// The options an app was last installed with, by the bundle ID in its package.
    pub fn preset(&self, bundle_id: &str) -> Option<&SignerOptions> {
        self.presets.get(bundle_id)
    }

    /// Remembers the options of an app, or forgets them when `options` is None.
    pub fn set_preset_sync(
        &mut self,
        bundle_id: &str,
        options: Option<SignerOptions>,
    ) -> Result<(), Error> {
        match options {
            Some(options) => self.presets.insert(bundle_id.to_string(), options),
            None => self.presets.remove(bundle_id),
        };
        self.save_sync()
    }

    /// Stops refreshing an app, and returns the path of its stored copy.
    pub fn remove_refresh_app_sync(
        &mut self,
        udid: &str,
        bundle_id: &str,
    ) -> Result<Option<PathBuf>, Error> {
        let Some(device) = self.refreshes.get_mut(udid) else {
            return Ok(None);
        };
        let Some(index) = device
            .apps
            .iter()
            .position(|app| app.bundle_id.as_deref() == Some(bundle_id))
        else {
            return Ok(None);
        };
        let path = device.apps.remove(index).path;
        if device.apps.is_empty() {
            self.refreshes.remove(udid);
        }
        self.save_sync()?;
        Ok(Some(path))
    }

    pub fn sources(&self) -> &[String] {
        &self.sources
    }

    pub fn add_source_sync(&mut self, url: String) -> Result<(), Error> {
        if !self.sources.contains(&url) {
            self.sources.push(url);
        }
        self.save_sync()
    }

    pub fn remove_source_sync(&mut self, url: &str) -> Result<(), Error> {
        self.sources.retain(|source| source != url);
        self.save_sync()
    }

    /// Past refresh attempts, newest first.
    pub fn refresh_history(&self) -> &[RefreshRecord] {
        &self.refresh_history
    }

    /// Adds an attempt without saving: it goes with the refresh app update that follows.
    pub fn push_refresh_record(&mut self, record: RefreshRecord) {
        self.refresh_history.insert(0, record);
        self.refresh_history.truncate(REFRESH_HISTORY_LIMIT);
    }

    pub fn get_refresh_device(&self, udid: &str) -> Option<&RefreshDevice> {
        self.refreshes.get(udid)
    }

    pub async fn add_or_update_refresh_device(
        &mut self,
        device: RefreshDevice,
    ) -> Result<(), Error> {
        self.refreshes.insert(device.udid.clone(), device);
        self.save().await
    }

    pub fn add_or_update_refresh_device_sync(
        &mut self,
        device: RefreshDevice,
    ) -> Result<(), Error> {
        self.refreshes.insert(device.udid.clone(), device);
        self.save_sync()
    }

    pub async fn remove_refresh_device(&mut self, udid: &str) -> Result<(), Error> {
        self.refreshes.remove(udid);
        self.save().await
    }

    pub fn remove_refresh_device_sync(&mut self, udid: &str) -> Result<(), Error> {
        self.refreshes.remove(udid);
        self.save_sync()
    }

    /// Mutates one refresh app, identified by device UDID and app path, and saves.
    /// Returns false when no such app is stored.
    pub async fn update_refresh_app(
        &mut self,
        udid: &str,
        path: &Path,
        f: impl FnOnce(&mut RefreshApp),
    ) -> Result<bool, Error> {
        let updated = self.update_refresh_app_mut(udid, path, f);
        if updated {
            self.save().await?;
        }
        Ok(updated)
    }

    pub fn update_refresh_app_sync(
        &mut self,
        udid: &str,
        path: &Path,
        f: impl FnOnce(&mut RefreshApp),
    ) -> Result<bool, Error> {
        let updated = self.update_refresh_app_mut(udid, path, f);
        if updated {
            self.save_sync()?;
        }
        Ok(updated)
    }

    fn update_refresh_app_mut(
        &mut self,
        udid: &str,
        path: &Path,
        f: impl FnOnce(&mut RefreshApp),
    ) -> bool {
        let Some(app) = self
            .refreshes
            .get_mut(udid)
            .and_then(|device| device.apps.iter_mut().find(|a| a.path == path))
        else {
            return false;
        };
        f(app);
        true
    }

    pub fn onboarding_completed(&self) -> bool {
        self.onboarding_completed
            || !self.accounts.is_empty()
            || !self.cert_profiles.is_empty()
            || !self.asc_keys.is_empty()
    }

    pub fn mark_onboarding_completed_sync(&mut self) -> Result<(), Error> {
        self.onboarding_completed = true;
        self.save_sync()
    }

    pub fn cert_profiles(&self) -> &[CertificateProfile] {
        &self.cert_profiles
    }

    pub fn selected_cert(&self) -> Option<&CertificateProfile> {
        let id = self.selected_cert_id.as_deref()?;
        self.cert_profiles.iter().find(|c| c.id == id)
    }

    pub fn add_cert_profile_sync(&mut self, profile: CertificateProfile) -> Result<(), Error> {
        self.selected_cert_id = Some(profile.id.clone());
        self.cert_profiles.push(profile);
        self.onboarding_completed = true;
        self.save_sync()
    }

    pub fn select_cert_profile_sync(&mut self, id: &str) -> Result<(), Error> {
        if self.cert_profiles.iter().any(|c| c.id == id) {
            self.selected_cert_id = Some(id.to_string());
            self.save_sync()?;
        }
        Ok(())
    }

    pub fn update_cert_revocation_sync(
        &mut self,
        id: &str,
        status: String,
        detail: Option<String>,
        checked_at: String,
    ) -> Result<(), Error> {
        if let Some(cert) = self.cert_profiles.iter_mut().find(|c| c.id == id) {
            cert.revocation_status = Some(status);
            cert.revocation_detail = detail;
            cert.revocation_checked_at = Some(checked_at);
            self.save_sync()?;
        }
        Ok(())
    }

    pub fn remove_cert_profile_sync(&mut self, id: &str) -> Result<(), Error> {
        if let Some(pos) = self.cert_profiles.iter().position(|c| c.id == id) {
            let removed = self.cert_profiles.remove(pos);
            removed.forget_secret();
            if self.selected_cert_id.as_deref() == Some(id) {
                self.selected_cert_id = self.cert_profiles.first().map(|c| c.id.clone());
            }
            self.save_sync()?;
        }
        Ok(())
    }

    pub fn asc_keys(&self) -> &[AscApiKeyProfile] {
        &self.asc_keys
    }

    pub fn selected_asc_key(&self) -> Option<&AscApiKeyProfile> {
        let id = self.selected_asc_key_id.as_deref()?;
        self.asc_keys.iter().find(|k| k.id == id)
    }

    pub fn add_asc_key_sync(&mut self, key: AscApiKeyProfile) -> Result<(), Error> {
        self.selected_asc_key_id = Some(key.id.clone());
        self.asc_keys.push(key);
        self.onboarding_completed = true;
        self.save_sync()
    }

    pub fn select_asc_key_sync(&mut self, id: &str) -> Result<(), Error> {
        if self.asc_keys.iter().any(|k| k.id == id) {
            self.selected_asc_key_id = Some(id.to_string());
            self.save_sync()?;
        }
        Ok(())
    }

    pub fn remove_asc_key_sync(&mut self, id: &str) -> Result<(), Error> {
        if let Some(pos) = self.asc_keys.iter().position(|k| k.id == id) {
            self.asc_keys.remove(pos);
            if self.selected_asc_key_id.as_deref() == Some(id) {
                self.selected_asc_key_id = self.asc_keys.first().map(|k| k.id.clone());
            }
            self.save_sync()?;
        }
        Ok(())
    }

    pub fn theme_preference(&self) -> Option<&str> {
        self.theme_preference.as_deref()
    }

    pub fn set_theme_preference_sync(&mut self, pref: Option<String>) -> Result<(), Error> {
        self.theme_preference = pref;
        self.save_sync()
    }

    pub fn source_configs(&self) -> &[AppSourceConfig] {
        &self.source_configs
    }

    pub fn enabled_source_urls(&self) -> Vec<String> {
        self.source_configs
            .iter()
            .filter(|s| s.enabled)
            .map(|s| s.url.clone())
            .collect()
    }

    /// Migrates legacy `sources: Vec<String>` entries, upgrades unmodified v1 small defaults
    /// to the richer verified catalog, and seeds defaults on first launch.
    pub fn ensure_default_sources_sync(&mut self, defaults: &[(&str, &str)]) -> Result<(), Error> {
        let mut changed = false;
        if !self.sources.is_empty() {
            for url in std::mem::take(&mut self.sources) {
                if !self.source_configs.iter().any(|s| s.url == url) {
                    self.source_configs
                        .push(AppSourceConfig::new(url.clone(), url, true));
                }
            }
            self.sources_initialized = true;
            changed = true;
        }
        // Automatically upgrade untouched v1 default lists (small 1–2 app feeds)
        // to the newer high-count verified catalog without disturbing custom sources.
        const LEGACY_V1_DEFAULTS: &[&str] = &[
            "https://apps.altstore.io/",
            "https://community-apps.sidestore.io/sidecommunity.json",
            "https://alt.getutm.app",
            "https://provenance-emu.com/apps.json",
            "https://altstore.oatmealdome.me",
            "https://raw.githubusercontent.com/yattee/yattee/main/altstore-source.json",
        ];
        let is_exact_legacy_v1 = !self.source_configs.is_empty()
            && self.source_configs.len() == LEGACY_V1_DEFAULTS.len()
            && self
                .source_configs
                .iter()
                .all(|s| LEGACY_V1_DEFAULTS.contains(&s.url.as_str()));
        if (!self.sources_initialized && self.source_configs.is_empty()) || is_exact_legacy_v1 {
            self.source_configs.clear();
            for (name, url) in defaults {
                self.source_configs
                    .push(AppSourceConfig::new(*name, *url, true));
            }
            self.sources_initialized = true;
            changed = true;
        }
        if changed {
            self.save_sync()?;
        }
        Ok(())
    }

    pub fn add_source_config_sync(&mut self, name: String, url: String) -> Result<(), Error> {
        self.sources_initialized = true;
        if let Some(existing) = self.source_configs.iter_mut().find(|s| s.url == url) {
            if !name.trim().is_empty() {
                existing.name = name;
            }
            existing.enabled = true;
        } else {
            let label = if name.trim().is_empty() {
                url.clone()
            } else {
                name
            };
            self.source_configs.push(AppSourceConfig::new(label, url, true));
        }
        self.save_sync()
    }

    pub fn update_source_config_sync(
        &mut self,
        id: &str,
        name: String,
        url: String,
        enabled: bool,
    ) -> Result<(), Error> {
        if let Some(entry) = self.source_configs.iter_mut().find(|s| s.id == id) {
            entry.name = if name.trim().is_empty() {
                url.clone()
            } else {
                name.trim().to_string()
            };
            entry.url = url;
            entry.enabled = enabled;
            self.save_sync()?;
        }
        Ok(())
    }

    pub fn toggle_source_config_sync(&mut self, id: &str, enabled: bool) -> Result<(), Error> {
        if let Some(entry) = self.source_configs.iter_mut().find(|s| s.id == id) {
            entry.enabled = enabled;
            self.save_sync()?;
        }
        Ok(())
    }

    pub fn remove_source_config_sync(&mut self, id: &str) -> Result<(), Error> {
        self.sources_initialized = true;
        self.source_configs.retain(|s| s.id != id);
        self.save_sync()
    }

    pub fn restore_default_sources_sync(&mut self, defaults: &[(&str, &str)]) -> Result<(), Error> {
        for (name, url) in defaults {
            if !self.source_configs.iter().any(|s| s.url == *url) {
                self.source_configs
                    .push(AppSourceConfig::new(*name, *url, true));
            }
        }
        self.sources_initialized = true;
        self.save_sync()
    }
}

fn token_id(account: GsaAccount) -> Option<String> {
    account.token_id().map(str::to_string)
}

/// Runs after saving, so the file never refers to a token that is gone.
fn forget_token(id: Option<String>, vault: Option<&dyn Vault>) {
    if let (Some(id), Some(vault)) = (id, vault) {
        secrets::forget(vault, &id);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::Ordering;

    use ktool_core::secrets::MemoryVault;

    use super::*;

    struct TestDir(PathBuf);

    impl TestDir {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("ktool_store_{name}_{}", std::process::id()));
            std::fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }
    }

    impl Drop for TestDir {
        fn drop(&mut self) {
            std::fs::remove_dir_all(&self.0).ok();
        }
    }

    fn account(email: &str) -> GsaAccount {
        GsaAccount::new(
            email.to_string(),
            String::new(),
            String::new(),
            String::new(),
            String::new(),
        )
    }

    fn app(path: &str, account: Option<&str>) -> RefreshApp {
        let mut app: RefreshApp = serde_json::from_str(&format!(
            r#"{{"path": "{path}", "scheduled_refresh": "2030-01-01T00:00:00Z"}}"#
        ))
        .unwrap();
        app.account = account.map(str::to_string);
        app
    }

    #[test]
    fn save_and_load_round_trip() {
        let dir = TestDir::new("round_trip");
        let path = Some(dir.0.join("accounts.json"));
        let mut store = AccountStore::load_sync(&path).unwrap();
        store.accounts_add_sync(account("a@test")).unwrap();

        let loaded = AccountStore::load_sync(&path).unwrap();
        assert_eq!(loaded.selected_account().unwrap().email(), "a@test");
    }

    fn account_with_token(token: &str) -> GsaAccount {
        GsaAccount::new(
            "a@test".to_string(),
            String::new(),
            String::new(),
            token.to_string(),
            String::new(),
        )
    }

    #[test]
    fn tokens_move_from_the_file_into_the_vault() {
        let dir = TestDir::new("vault");
        let path = Some(dir.0.join("accounts.json"));
        let vault = MemoryVault::default();
        let read = || std::fs::read_to_string(dir.0.join("accounts.json")).unwrap();
        let mut store = AccountStore::load_sync(&path).unwrap();
        store.accounts_add_sync(account_with_token("s3cret")).unwrap();
        assert!(read().contains("s3cret"));

        store.protect_accounts_with(&vault).unwrap();
        assert!(!read().contains("s3cret"));
        let loaded = AccountStore::load_sync(&path).unwrap();
        let account = loaded.selected_account().unwrap();
        assert_eq!(account.token_from(Some(&vault)).unwrap(), "s3cret");

        // Locked is not the same as signed out.
        vault.locked.store(true, Ordering::Relaxed);
        let error = account.token_from(Some(&vault)).unwrap_err();
        assert!(matches!(error, Error::Keychain(_)));
        vault.locked.store(false, Ordering::Relaxed);

        let old = store.insert_account(account_with_token("newer"), Some(&vault));
        forget_token(old, Some(&vault));
        assert_eq!(vault.secrets.lock().unwrap().len(), 1);
        let account = store.selected_account().unwrap();
        assert_eq!(account.token_from(Some(&vault)).unwrap(), "newer");
    }

    #[test]
    fn a_token_stays_in_the_file_when_the_vault_refuses_it() {
        let vault = MemoryVault::default();
        vault.locked.store(true, Ordering::Relaxed);
        let mut store = AccountStore::default();
        store.insert_account(account_with_token("s3cret"), Some(&vault));
        assert!(store.protect_accounts_with(&vault).is_err());
        let account = store.selected_account().unwrap();
        assert_eq!(account.token_from(Some(&vault)).unwrap(), "s3cret");
    }

    #[test]
    fn corrupt_store_is_moved_aside() {
        let dir = TestDir::new("corrupt");
        let path = dir.0.join("accounts.json");
        std::fs::write(&path, "{\"accounts\":").unwrap();

        let mut store = AccountStore::load_or_recover_sync(&path).unwrap();
        assert!(store.accounts().is_empty());
        assert_eq!(
            std::fs::read_to_string(dir.0.join("accounts.json.corrupt")).unwrap(),
            "{\"accounts\":"
        );

        // The recovered store must still save to the original path.
        store.accounts_add_sync(account("a@test")).unwrap();
        assert!(AccountStore::load_sync(&Some(path)).is_ok());
    }

    #[test]
    fn refresh_history_keeps_the_newest_records_first() {
        let mut store = AccountStore::default();
        for i in 0..REFRESH_HISTORY_LIMIT + 5 {
            store.push_refresh_record(RefreshRecord {
                app: i.to_string(),
                device: String::new(),
                at: chrono::DateTime::UNIX_EPOCH,
                error: None,
            });
        }
        assert_eq!(store.refresh_history().len(), REFRESH_HISTORY_LIMIT);
        assert_eq!(store.refresh_history()[0].app, "54");
    }

    #[test]
    fn removing_an_account_keeps_apps_signed_by_others() {
        let mut store = AccountStore::default();
        store.accounts_add_sync(account("a@test")).unwrap();
        store.accounts_add_sync(account("b@test")).unwrap();
        store
            .add_or_update_refresh_device_sync(RefreshDevice {
                udid: "udid".to_string(),
                name: String::new(),
                account: "a@test".to_string(),
                apps: vec![app("/legacy", None), app("/b", Some("b@test"))],
                is_mac: false,
            })
            .unwrap();

        store.accounts_remove_sync("a@test").unwrap();
        let apps = &store.get_refresh_device("udid").unwrap().apps;
        assert_eq!(apps.len(), 1);
        assert_eq!(apps[0].path, Path::new("/b"));

        store.accounts_remove_sync("b@test").unwrap();
        assert!(store.refreshes().is_empty());
    }
}
