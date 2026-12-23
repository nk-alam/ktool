use std::fs;
use std::path::{Path, PathBuf};

use crate::Error;
use crate::utils::TEAM_ID_REGEX;
use plist::{Date, Dictionary, Value};

use super::MachO;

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
        let provisioned_devices = plist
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

        Ok(ProvisionInfo {
            name,
            team_id,
            app_id,
            is_wildcard,
            expires_at,
            is_expired,
            allows_all_devices,
            provisioned_devices,
        })
    }

    pub fn allows_device(&self, udid: &str) -> bool {
        self.inspect()
            .map(|info| {
                info.allows_all_devices
                    || info.provisioned_devices.is_empty()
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
        let macho = MachO::new(&binary_path)?;
        let binary_entitlements = macho
            .entitlements()
            .clone()
            .ok_or(Error::ProvisioningEntitlementsUnknown)?;

        // Keychain access groups must use the profile's App ID Prefix (the prefix of
        // `application-identifier`), NOT `com.apple.developer.team-identifier`, because
        // Enterprise/legacy Apple accounts frequently have different values for the two.
        let prefix = self.app_id_prefix().or_else(|| {
            self.entitlements
                .get("com.apple.developer.team-identifier")
                .and_then(Value::as_string)
                .map(|s| s.to_owned())
        });

        crate::utils::merge_entitlements(
            &mut self.entitlements,
            &binary_entitlements,
            &prefix,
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
