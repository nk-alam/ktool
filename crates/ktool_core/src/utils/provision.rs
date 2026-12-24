use std::fs;
use std::path::{Path, PathBuf};

use crate::Error;
use crate::utils::TEAM_ID_REGEX;
use plist::{Date, Dictionary, Value};

use super::MachO;

/// Profile distribution kind detected from a `.mobileprovision`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProfileKind {
    Development,
    AdHoc,
    Enterprise,
    AppStore,
}

impl std::fmt::Display for ProfileKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Development => write!(f, "Development"),
            Self::AdHoc => write!(f, "Ad-Hoc"),
            Self::Enterprise => write!(f, "Enterprise"),
            Self::AppStore => write!(f, "App Store"),
        }
    }
}

/// Parsed display metadata from a `.mobileprovision` profile.
#[derive(Debug, Clone)]
pub struct ProvisionInfo {
    pub name: String,
    pub team_id: Option<String>,
    pub app_id: Option<String>,
    pub is_wildcard: bool,
    pub expires_at: String,
    pub is_expired: bool,
    pub allows_all_devices: bool,
    pub provisioned_devices: Vec<String>,
    pub get_task_allow: bool,
    pub profile_kind: ProfileKind,
}

#[derive(Clone)]
pub struct MobileProvision {
    pub data: Vec<u8>,
    entitlements: Dictionary,
    expiration_date: Date,
}

impl MobileProvision {
    pub fn load_with_path<P: AsRef<Path>>(path: P) -> Result<Self, Error> {
        let path = path.as_ref();
        let data = fs::read(path)?;

        Self::load_with_bytes(data)
    }

    pub fn load_with_bytes(data: Vec<u8>) -> Result<Self, Error> {
        let (entitlements, expiration_date) = Self::extract_entitlements_from_prov(&data)?;

        Ok(Self {
            data,
            entitlements,
            expiration_date,
        })
    }

    /// Extracts metadata (name, team, bundle ID, wildcard flag, expiry, UDIDs) for UI display & validation.
    pub fn inspect(&self) -> Result<ProvisionInfo, Error> {
        let plist = Self::extract_plist_dict(&self.data)?;
        let name = plist
            .get("Name")
            .and_then(Value::as_string)
            .unwrap_or("Provisioning Profile")
            .to_string();
        let team_id = plist
            .get("TeamIdentifier")
            .and_then(Value::as_array)
            .and_then(|arr| arr.first())
            .and_then(Value::as_string)
            .map(str::to_string)
            .or_else(|| {
                self.entitlements
                    .get("com.apple.developer.team-identifier")
                    .and_then(Value::as_string)
                    .map(str::to_string)
            });
        let app_id = self.bundle_id();
        let is_wildcard = app_id.as_deref().is_some_and(|id| id == "*" || id.ends_with(".*"));
        let allows_all_devices = plist
            .get("ProvisionsAllDevices")
            .and_then(Value::as_boolean)
            .unwrap_or(false);
        let provisioned_devices: Vec<String> = plist
            .get("ProvisionedDevices")
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(Value::as_string)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();
        let exp_sys: std::time::SystemTime = self.expiration_date.into();
        let exp_dt: chrono::DateTime<chrono::Utc> = exp_sys.into();
        let expires_at = exp_dt.format("%Y-%m-%d").to_string();
        let is_expired = exp_dt < chrono::Utc::now();
        let get_task_allow = self
            .entitlements
            .get("get-task-allow")
            .and_then(Value::as_boolean)
            .unwrap_or(false);
        let profile_kind = if allows_all_devices {
            ProfileKind::Enterprise
        } else if get_task_allow {
            ProfileKind::Development
        } else if !provisioned_devices.is_empty() {
            ProfileKind::AdHoc
        } else {
            ProfileKind::AppStore
        };

        Ok(ProvisionInfo {
            name,
            team_id,
            app_id,
            is_wildcard,
            expires_at,
            is_expired,
            allows_all_devices,
            provisioned_devices,
            get_task_allow,
            profile_kind,
        })
    }

    /// Returns true if this provisioning profile authorizes `bundle_id`.
    /// Handles exact IDs, `*`, and prefix wildcards like `com.example.*`.
    pub fn matches_bundle_id(&self, bundle_id: &str) -> bool {
        let Some(profile_app_id) = self.bundle_id() else {
            return true;
        };
        if profile_app_id == "*" {
            return true;
        }
        if let Some(prefix) = profile_app_id.strip_suffix(".*") {
            return bundle_id == prefix || bundle_id.starts_with(&format!("{prefix}."));
        }
        profile_app_id == bundle_id
    }

    pub fn allows_device(&self, udid: &str) -> bool {
        self.inspect()
            .map(|info| {
                info.allows_all_devices
                    || (info.profile_kind != ProfileKind::AppStore
                        && info.provisioned_devices.is_empty())
                    || info
                        .provisioned_devices
                        .iter()
                        .any(|d| d.eq_ignore_ascii_case(udid))
            })
            .unwrap_or(true)
    }

    /// Returns the 10-character App ID Prefix from `application-identifier` (e.g. `8WS935F83D`),
    /// which can differ from `com.apple.developer.team-identifier` on older/Enterprise accounts.
    pub fn app_id_prefix(&self) -> Option<String> {
        let app_id = self
            .entitlements
            .get("application-identifier")?
            .as_string()?;
        let (prefix, _) = app_id.split_once('.')?;
        if prefix.len() == 10 && prefix.chars().all(|c| c.is_ascii_alphanumeric()) {
            Some(prefix.to_string())
        } else {
            None
        }
    }

    /// Checks whether `cert_der` matches any certificate authorized in `DeveloperCertificates`.
    pub fn includes_certificate(&self, cert_der: &[u8]) -> Result<bool, Error> {
        let plist = Self::extract_plist_dict(&self.data)?;
        let Some(certs) = plist.get("DeveloperCertificates").and_then(Value::as_array) else {
            return Ok(true);
        };
        if certs.is_empty() {
            return Ok(true);
        }
        Ok(certs
            .iter()
            .filter_map(Value::as_data)
            .any(|dc| dc == cert_der))
    }

    pub fn merge_entitlements(
        &mut self,
        binary_path: PathBuf,
        new_application_id: &str,
    ) -> Result<(), Error> {
        // Unsigned, stripped, or minimal binaries may have no existing entitlements dict.
        // We MUST still expand wildcard `application-identifier` values so we never sign
        // a literal `*` into the Mach-O (which always triggers iOS error 0xe8008016).
        let binary_entitlements = MachO::new(&binary_path)
            .ok()
            .and_then(|m| m.entitlements().clone())
            .unwrap_or_default();

        // Keychain access groups must use the profile's App ID Prefix (the prefix of
        // `application-identifier`), NOT `com.apple.developer.team-identifier`, because
        // Enterprise/legacy Apple accounts frequently have different values for the two.
        let root_team_id = Self::extract_plist_dict(&self.data)
            .ok()
            .and_then(|plist| {
                plist
                    .get("TeamIdentifier")
                    .and_then(Value::as_array)
                    .and_then(|arr| arr.first())
                    .and_then(Value::as_string)
                    .map(str::to_string)
            })
            .or_else(|| {
                self.entitlements
                    .get("com.apple.developer.team-identifier")
                    .and_then(Value::as_string)
                    .map(str::to_string)
            });

        let prefix = self.app_id_prefix().or_else(|| root_team_id.clone());

        crate::utils::merge_entitlements_with_team(
            &mut self.entitlements,
            &binary_entitlements,
            &prefix,
            &root_team_id,
            &Some(new_application_id.to_string()),
        );

        Ok(())
    }

    pub fn entitlements(&self) -> &Dictionary {
        &self.entitlements
    }

    pub fn expiration_date(&self) -> &Date {
        &self.expiration_date
    }

    pub fn entitlements_as_bytes(&self) -> Result<Vec<u8>, Error> {
        let mut buf = Vec::new();
        Value::Dictionary(self.entitlements.clone()).to_writer_xml(&mut buf)?;
        Ok(buf)
    }

    pub fn bundle_id(&self) -> Option<String> {
        let app_id = self
            .entitlements
            .get("application-identifier")?
            .as_string()?;

        let re = regex::Regex::new(TEAM_ID_REGEX).ok()?;
        let bundle_id = re.replace(app_id, "").to_string();

        Some(bundle_id)
    }

    fn extract_plist_dict(data: &[u8]) -> Result<Dictionary, Error> {
        let start = data
            .windows(6)
            .position(|w| w == b"<plist")
            .ok_or(Error::ProvisioningEntitlementsUnknown)?;
        let end = data
            .windows(8)
            .rposition(|w| w == b"</plist>")
            .ok_or(Error::ProvisioningEntitlementsUnknown)?
            + 8;
        let plist_data = &data[start..end];
        let plist = plist::Value::from_reader_xml(plist_data)?;
        plist
            .as_dictionary()
            .cloned()
            .ok_or(Error::ProvisioningEntitlementsUnknown)
    }

    fn extract_entitlements_from_prov(data: &[u8]) -> Result<(Dictionary, Date), Error> {
        let dict = Self::extract_plist_dict(data)?;
        let expiration_date = dict.get("ExpirationDate").and_then(|v| v.as_date());
        let entitlements = dict
            .get("Entitlements")
            .and_then(|v| v.as_dictionary())
            .cloned()
            .ok_or(Error::ProvisioningEntitlementsUnknown);

        Ok((
            entitlements?,
            expiration_date.ok_or(Error::ProvisioningEntitlementsUnknown)?,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_profile(
        app_id: &str,
        get_task_allow: bool,
        all_devices: bool,
        udids: &[&str],
    ) -> MobileProvision {
        let mut ent = Dictionary::new();
        ent.insert("application-identifier".into(), Value::String(app_id.into()));
        ent.insert("get-task-allow".into(), Value::Boolean(get_task_allow));
        ent.insert(
            "keychain-access-groups".into(),
            Value::Array(vec![Value::String("ABCDE12345.*".into())]),
        );

        let mut dict = Dictionary::new();
        dict.insert("Name".into(), Value::String("Test Profile".into()));
        dict.insert(
            "TeamIdentifier".into(),
            Value::Array(vec![Value::String("TEAM999999".into())]),
        );
        dict.insert("ProvisionsAllDevices".into(), Value::Boolean(all_devices));
        if !udids.is_empty() {
            dict.insert(
                "ProvisionedDevices".into(),
                Value::Array(udids.iter().map(|u| Value::String((*u).into())).collect()),
            );
        }
        dict.insert(
            "ExpirationDate".into(),
            Value::Date(Date::from(std::time::SystemTime::now() + std::time::Duration::from_secs(86400 * 30))),
        );
        dict.insert("Entitlements".into(), Value::Dictionary(ent));

        let mut buf = Vec::new();
        Value::Dictionary(dict).to_writer_xml(&mut buf).unwrap();
        MobileProvision::load_with_bytes(buf).unwrap()
    }

    #[test]
    fn matches_bundle_id_supports_exact_star_and_prefix() {
        let exact = sample_profile("ABCDE12345.com.example.app", true, false, &["00008110"]);
        assert!(exact.matches_bundle_id("com.example.app"));
        assert!(!exact.matches_bundle_id("com.example.app.widget"));

        let star = sample_profile("ABCDE12345.*", true, false, &["00008110"]);
        assert!(star.matches_bundle_id("com.anything.here"));

        let prefix = sample_profile("ABCDE12345.com.example.*", true, false, &["00008110"]);
        assert!(prefix.matches_bundle_id("com.example"));
        assert!(prefix.matches_bundle_id("com.example.app"));
        assert!(prefix.matches_bundle_id("com.example.app.widget"));
        assert!(!prefix.matches_bundle_id("com.example2.app"));
    }

    #[test]
    fn detects_profile_kinds_and_blocks_app_store_usb_install() {
        let dev = sample_profile("ABCDE12345.*", true, false, &["UDID-1"]);
        assert_eq!(dev.inspect().unwrap().profile_kind, ProfileKind::Development);
        assert!(dev.allows_device("UDID-1"));
        assert!(!dev.allows_device("UDID-2"));

        let adhoc = sample_profile("ABCDE12345.*", false, false, &["UDID-1"]);
        assert_eq!(adhoc.inspect().unwrap().profile_kind, ProfileKind::AdHoc);
        assert!(adhoc.allows_device("UDID-1"));
        assert!(!adhoc.allows_device("UDID-2"));

        let ent = sample_profile("ABCDE12345.*", false, true, &[]);
        assert_eq!(ent.inspect().unwrap().profile_kind, ProfileKind::Enterprise);
        assert!(ent.allows_device("ANY-UDID"));

        let app_store = sample_profile("ABCDE12345.com.example.app", false, false, &[]);
        assert_eq!(
            app_store.inspect().unwrap().profile_kind,
            ProfileKind::AppStore
        );
        assert!(!app_store.allows_device("ANY-UDID"));
    }

    #[test]
    fn merge_entitlements_expands_wildcard_even_without_binary_entitlements() {
        let mut prov = sample_profile("ABCDE12345.*", true, false, &["UDID-1"]);
        prov.merge_entitlements(PathBuf::from("/nonexistent/binary"), "com.example.demo")
            .unwrap();
        assert_eq!(
            prov.entitlements()
                .get("application-identifier")
                .and_then(Value::as_string),
            Some("ABCDE12345.com.example.demo")
        );
        assert_eq!(
            prov.entitlements()
                .get("com.apple.developer.team-identifier")
                .and_then(Value::as_string),
            Some("TEAM999999")
        );
        let groups = prov
            .entitlements()
            .get("keychain-access-groups")
            .and_then(Value::as_array)
            .unwrap();
        assert_eq!(
            groups,
            &vec![Value::String("ABCDE12345.com.example.demo".into())]
        );
    }
}
