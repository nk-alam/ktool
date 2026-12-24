use std::io::Write;
use std::path::Path;

use plist::Value;
use uuid::Uuid;

mod certificate;
pub(crate) mod key_file;
#[cfg(feature = "tweaks")]
mod macho;
mod ocsp;
mod provision;

pub use certificate::{CertificateIdentity, CertificateInfo};
#[cfg(feature = "tweaks")]
pub use macho::{MachO, MachOExt};
pub use ocsp::{RevocationStatus, check_revocation};
pub use provision::{MobileProvision, ProfileKind, ProvisionInfo};

/// Writes a file that holds secrets: readable only by the current user, and replaced
/// atomically so a concurrent reader or a crash never sees a half-written file.
pub fn write_private(path: &Path, contents: &[u8]) -> std::io::Result<()> {
    let mut temp_name = path.file_name().unwrap_or_default().to_os_string();
    temp_name.push(format!(".{}.tmp", Uuid::new_v4()));
    let temp_path = path.with_file_name(temp_name);

    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }

    let result = options
        .open(&temp_path)
        .and_then(|mut file| {
            file.write_all(contents)?;
            file.sync_all()
        })
        .and_then(|()| std::fs::rename(&temp_path, path));
    if result.is_err() {
        std::fs::remove_file(&temp_path).ok();
    }
    result
}

pub const TEAM_ID_REGEX: &str = r"^[A-Z0-9]{10}\.";

#[cfg(test)]
pub fn merge_entitlements(
    base: &mut plist::Dictionary,
    additions: &plist::Dictionary,
    new_team_id: &Option<String>,
    new_application_id: &Option<String>,
) {
    merge_entitlements_with_team(base, additions, new_team_id, new_team_id, new_application_id);
}

/// Merges entitlements starting from the provisioning profile's `Entitlements` dictionary.
/// `app_id_prefix` is the 10-char prefix of `application-identifier` (used for keychain
/// groups & `application-identifier`); `team_identifier` is the Team ID (used for
/// `com.apple.developer.team-identifier`). They can differ on legacy/Enterprise accounts.
pub fn merge_entitlements_with_team(
    base: &mut plist::Dictionary,
    additions: &plist::Dictionary,
    app_id_prefix: &Option<String>,
    team_identifier: &Option<String>,
    new_application_id: &Option<String>,
) {
    // Snapshot whether the provisioning profile permits arbitrary wildcard keychain groups
    // BEFORE expanding any wildcards.
    let profile_allows_wildcard_keychain = base
        .get("keychain-access-groups")
        .and_then(Value::as_array)
        .is_some_and(|groups| {
            groups
                .iter()
                .filter_map(Value::as_string)
                .any(|s| s.ends_with(".*"))
        });

    // Build exact `application-identifier` — never leave a literal `*` and never corrupt
    // prefix wildcards like `TEAMID.com.foo.*` into `TEAMID.com.foo.com.foo.bar`.
    if let Some(new_app_id) = new_application_id {
        let resolved_app_id = match app_id_prefix {
            Some(prefix) if !prefix.is_empty() => format!("{prefix}.{new_app_id}"),
            _ => match base.get("application-identifier").and_then(Value::as_string) {
                Some(existing) if existing.len() > 11 && existing.as_bytes().get(10) == Some(&b'.') => {
                    format!("{}.{}", &existing[..10], new_app_id)
                }
                _ => new_app_id.clone(),
            },
        };
        base.insert(
            "application-identifier".to_string(),
            Value::String(resolved_app_id),
        );

        // Expand wildcards in remaining profile entitlements safely (e.g. `TEAMID.*` in
        // `keychain-access-groups` or `com.apple.developer.ubiquity-kvstore-identifier`).
        fn replace_wildcard(value: &mut Value, new_app_id: &str) {
            match value {
                Value::String(s) => {
                    if let Some((prefix, _)) = s.split_once(".*") {
                        *s = format!("{prefix}.{new_app_id}");
                    } else if s == "*" {
                        *s = new_app_id.to_string();
                    }
                }
                Value::Array(arr) => {
                    for item in arr.iter_mut() {
                        replace_wildcard(item, new_app_id);
                    }
                }
                Value::Dictionary(dict) => {
                    for v in dict.values_mut() {
                        replace_wildcard(v, new_app_id);
                    }
                }
                _ => {}
            }
        }
        for (key, value) in base.iter_mut() {
            if key == "application-identifier" {
                continue;
            }
            // Don't mutate wildcard associated-domains or entitlements where `*` is valid.
            if key == "com.apple.developer.associated-domains" {
                continue;
            }
            replace_wildcard(value, new_app_id);
        }
    }

    // Ensure `com.apple.developer.team-identifier` is always populated when known.
    if !base.contains_key("com.apple.developer.team-identifier")
        && let Some(tid) = team_identifier
        && !tid.is_empty()
    {
        base.insert(
            "com.apple.developer.team-identifier".to_string(),
            Value::String(tid.clone()),
        );
    }

    if profile_allows_wildcard_keychain
        && let Some(Value::Array(groups)) = additions.get("keychain-access-groups")
    {
        let re = regex::Regex::new(TEAM_ID_REGEX).unwrap();
        let mut merged: Vec<Value> = Vec::new();
        for g in groups {
            if let Value::String(s) = g
                && re.is_match(s)
            {
                let rewritten = match app_id_prefix {
                    Some(new_id) if !new_id.is_empty() => format!("{}.{}", new_id, &s[11..]),
                    _ => s.clone(),
                };
                let val = Value::String(rewritten);
                if !merged.contains(&val) {
                    merged.push(val);
                }
            }
        }
        if !merged.is_empty() {
            base.insert("keychain-access-groups".to_string(), Value::Array(merged));
        }
    }

    // Snapshot resolved app ID before mutably borrowing keychain-access-groups.
    let fallback_app_id = base
        .get("application-identifier")
        .and_then(Value::as_string)
        .filter(|id| !id.contains('*'))
        .map(str::to_string);

    // Remove anything that does not match XXXXXXXXXX. (e.g., `com.apple.token`)
    // and deduplicate entries while preserving order.
    if let Some(Value::Array(groups)) = base.get_mut("keychain-access-groups") {
        let re = regex::Regex::new(TEAM_ID_REGEX).unwrap();
        let mut deduped: Vec<Value> = Vec::new();
        for g in groups.drain(..) {
            if let Value::String(s) = g
                && re.is_match(&s)
            {
                let rewritten = match app_id_prefix {
                    Some(new_id) if !new_id.is_empty() => format!("{}.{}", new_id, &s[11..]),
                    _ => s,
                };
                let val = Value::String(rewritten);
                if !deduped.contains(&val) {
                    deduped.push(val);
                }
            }
        }
        // Always keep the app's own `application-identifier` first in `keychain-access-groups`
        // (matching KSign/zsign/Xcode), so merging a third-party app's original keychain groups
        // never drops the re-signed app's primary keychain group.
        if let Some(app_id) = fallback_app_id {
            let own = Value::String(app_id);
            if let Some(pos) = deduped.iter().position(|v| v == &own) {
                if pos > 0 {
                    deduped.remove(pos);
                    deduped.insert(0, own);
                }
            } else {
                deduped.insert(0, own);
            }
        }
        *groups = deduped;
    }
}

#[cfg(test)]
mod tests {
    use super::write_private;
    use plist::Value;

    #[test]
    fn write_private_replaces_the_file_and_leaves_no_temp_file() {
        let dir = std::env::temp_dir().join(format!("plume_test_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("secret.json");
        std::fs::write(&path, "old").unwrap();

        write_private(&path, b"new").unwrap();

        assert_eq!(std::fs::read(&path).unwrap(), b"new");
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&path).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn merge_entitlements_preserves_legacy_app_id_prefix() {
        let mut base = plist::Dictionary::new();
        base.insert(
            "application-identifier".into(),
            Value::String("8WS935F83D.com.severance.mobile.yuhsGW".into()),
        );
        base.insert(
            "com.apple.developer.team-identifier".into(),
            Value::String("Y8PWC7RPQM".into()),
        );
        base.insert(
            "keychain-access-groups".into(),
            Value::Array(vec![
                Value::String("8WS935F83D.*".into()),
                Value::String("com.apple.token".into()),
            ]),
        );

        let mut additions = plist::Dictionary::new();
        additions.insert(
            "keychain-access-groups".into(),
            Value::Array(vec![Value::String("EQHXZ8M8AV.com.google.common.SSO".into())]),
        );

        super::merge_entitlements(
            &mut base,
            &additions,
            &Some("8WS935F83D".into()),
            &Some("com.severance.mobile.yuhsGW".into()),
        );

        assert_eq!(
            base.get("application-identifier").and_then(Value::as_string),
            Some("8WS935F83D.com.severance.mobile.yuhsGW")
        );
        assert_eq!(
            base.get("com.apple.developer.team-identifier")
                .and_then(Value::as_string),
            Some("Y8PWC7RPQM")
        );
        let groups = base
            .get("keychain-access-groups")
            .and_then(Value::as_array)
            .unwrap();
        assert_eq!(
            groups,
            &vec![
                Value::String("8WS935F83D.com.severance.mobile.yuhsGW".into()),
                Value::String("8WS935F83D.com.google.common.SSO".into()),
            ]
        );
    }

    #[test]
    fn merge_entitlements_handles_wildcards_without_leaving_asterisks() {
        let mut base = plist::Dictionary::new();
        base.insert(
            "application-identifier".into(),
            Value::String("ABCDE12345.com.foo.*".into()),
        );
        base.insert(
            "keychain-access-groups".into(),
            Value::Array(vec![
                Value::String("ABCDE12345.*".into()),
                Value::String("com.apple.token".into()),
            ]),
        );

        let mut additions = plist::Dictionary::new();
        additions.insert(
            "keychain-access-groups".into(),
            Value::Array(vec![Value::String("com.apple.token".into())]),
        );

        super::merge_entitlements_with_team(
            &mut base,
            &additions,
            &Some("ABCDE12345".into()),
            &Some("TEAM999999".into()),
            &Some("com.foo.bar".into()),
        );

        assert_eq!(
            base.get("application-identifier").and_then(Value::as_string),
            Some("ABCDE12345.com.foo.bar")
        );
        assert_eq!(
            base.get("com.apple.developer.team-identifier")
                .and_then(Value::as_string),
            Some("TEAM999999")
        );
        let groups = base
            .get("keychain-access-groups")
            .and_then(Value::as_array)
            .unwrap();
        assert_eq!(
            groups,
            &vec![Value::String("ABCDE12345.com.foo.bar".into())]
        );
    }
}
