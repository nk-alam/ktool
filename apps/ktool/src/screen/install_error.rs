use rust_i18n::t;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum InstallErrorKind {
    IdentityInvalidOrRevoked,
    ProfileMismatch,
    InvalidEntitlements,
    SignatureIntegrity,
    AppIntegrity,
    InvalidCodeSignature,
    DeviceNotProvisioned,
    SessionExpired,
    DeviceLocked,
    DeviceDisconnected,
    AppIdLimit,
    CertificateLimit,
    Unknown,
}

pub(crate) fn classify(error: &str) -> InstallErrorKind {
    let lower = error.to_lowercase();

    let has = |needle: &str| lower.contains(needle);

    // Explicit iOS MobileInstallation / libmis verification codes (check before generic strings).
    if has("0xe8008018") || has("identity used to sign the executable is no longer valid") {
        return InstallErrorKind::IdentityInvalidOrRevoked;
    }
    if has("0xe8008015") || has("valid provisioning profile for this executable was not found") {
        return InstallErrorKind::ProfileMismatch;
    }
    if has("0xe8008016") || has("signed with invalid entitlements") {
        return InstallErrorKind::InvalidEntitlements;
    }
    if has("0xe8008017") || has("signed resource has been added, modified, or deleted") {
        return InstallErrorKind::SignatureIntegrity;
    }
    if has("0xe8008019") {
        return InstallErrorKind::AppIntegrity;
    }
    if has("0xe800801c") || has("0xe8008014") {
        return InstallErrorKind::InvalidCodeSignature;
    }
    if has("0xe8008020") || has("0xe8008021") || has("maximum number of installed apps") {
        return InstallErrorKind::DeviceNotProvisioned;
    }

    // App ID limit: "app id" together with "limit" or "maximum",
    // or the explicit "maximum number of app ids" phrase.
    if (has("app id") && (has("limit") || has("maximum"))) || has("maximum number of app ids") {
        return InstallErrorKind::AppIdLimit;
    }

    // Certificate limit: "certificate" together with "limit" or "maximum".
    if has("certificate") && (has("limit") || has("maximum")) {
        return InstallErrorKind::CertificateLimit;
    }

    if has("locked") || has("passwordprotected") || has("password protected") {
        return InstallErrorKind::DeviceLocked;
    }

    if has("disconnected")
        || has("no device")
        || has("device not found")
        || has("connection refused")
        || has("broken pipe")
    {
        return InstallErrorKind::DeviceDisconnected;
    }

    if has("session")
        || has("expired")
        || has("unauthorized")
        || has("401")
        || has("token")
        || has("authenticate")
    {
        return InstallErrorKind::SessionExpired;
    }

    InstallErrorKind::Unknown
}

pub(crate) fn title_and_hint(kind: InstallErrorKind) -> (String, String) {
    match kind {
        InstallErrorKind::IdentityInvalidOrRevoked => (
            "Signing certificate rejected or revoked (0xe8008018)".to_string(),
            "iOS refused the signing identity. Retrying the same certificate will not fix this.\n• Run 'Check' on the certificate in Settings → Signing to verify live Apple OCSP status.\n• Public/shared Enterprise certificates can also be blacklisted on the device (PPQ) even if OCSP says 'good'.\n• Verify Date & Time is set to Automatic on both your iPhone and computer.\n• Sign in with Apple ID, or switch to a valid, non-revoked .p12 + .mobileprovision pair or App Store Connect .p8 key.".to_string(),
        ),
        InstallErrorKind::ProfileMismatch => (
            "Provisioning profile mismatch (0xe8008015)".to_string(),
            "The embedded .mobileprovision does not match this app or device.\n• If using an explicit single-app profile, enable 'Remove app extensions' in Features.\n• Verify your iPhone's UDID is included in the profile (unless it's Enterprise/In-House).\n• Check that the bundle ID matches the profile.".to_string(),
        ),
        InstallErrorKind::InvalidEntitlements => (
            "Invalid entitlements (0xe8008016)".to_string(),
            "The app requests entitlements that the provisioning profile does not grant. Enable 'Remove app extensions' or sign with a profile/API key that includes those capabilities.".to_string(),
        ),
        InstallErrorKind::SignatureIntegrity => (
            "Signature integrity check failed (0xe8008017)".to_string(),
            "A resource inside the app bundle appears corrupted or modified after signing. Re-import the original .ipa and try signing again.".to_string(),
        ),
        InstallErrorKind::AppIntegrity => (
            "App integrity check failed (0xe8008019)".to_string(),
            "iOS could not verify this app's integrity. Make sure your iPhone has an active internet connection and the certificate is not revoked.".to_string(),
        ),
        InstallErrorKind::InvalidCodeSignature => (
            "Invalid code signature".to_string(),
            "The signed executable structure or certificate chain was rejected by iOS. Try re-signing with a valid .p12 + .mobileprovision pair (including WWDR intermediate) or another signing method.".to_string(),
        ),
        InstallErrorKind::DeviceNotProvisioned => (
            "Device not provisioned or app limit reached".to_string(),
            "Your iPhone may not be included in this profile, or a free Apple ID has reached the 3-app active limit. Remove an unused sideloaded app or use a profile that includes this device.".to_string(),
        ),
        InstallErrorKind::SessionExpired => (
            t!("install_error_kind_session_expired_title").to_string(),
            t!("install_error_kind_session_expired_hint").to_string(),
        ),
        InstallErrorKind::DeviceLocked => (
            t!("install_error_kind_device_locked_title").to_string(),
            t!("install_error_kind_device_locked_hint").to_string(),
        ),
        InstallErrorKind::DeviceDisconnected => (
            t!("install_error_kind_device_disconnected_title").to_string(),
            t!("install_error_kind_device_disconnected_hint").to_string(),
        ),
        InstallErrorKind::AppIdLimit => (
            t!("install_error_kind_app_id_limit_title").to_string(),
            t!("install_error_kind_app_id_limit_hint").to_string(),
        ),
        InstallErrorKind::CertificateLimit => (
            t!("install_error_kind_certificate_limit_title").to_string(),
            t!("install_error_kind_certificate_limit_hint").to_string(),
        ),
        InstallErrorKind::Unknown => (
            t!("install_error_kind_unknown_title").to_string(),
            t!("install_error_kind_unknown_hint").to_string(),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classify_session_expired() {
        assert_eq!(
            classify("Session expired, please sign in again"),
            InstallErrorKind::SessionExpired
        );
        assert_eq!(
            classify("Error: unauthorized"),
            InstallErrorKind::SessionExpired
        );
        assert_eq!(
            classify("HTTP 401 Unauthorized"),
            InstallErrorKind::SessionExpired
        );
        assert_eq!(
            classify("token is invalid"),
            InstallErrorKind::SessionExpired
        );
        assert_eq!(
            classify("failed to authenticate"),
            InstallErrorKind::SessionExpired
        );
    }

    #[test]
    fn classify_device_locked() {
        assert_eq!(classify("Device is locked"), InstallErrorKind::DeviceLocked);
        assert_eq!(
            classify("passwordprotected device"),
            InstallErrorKind::DeviceLocked
        );
        assert_eq!(
            classify("Password Protected"),
            InstallErrorKind::DeviceLocked
        );
    }

    #[test]
    fn classify_device_disconnected() {
        assert_eq!(
            classify("Device disconnected"),
            InstallErrorKind::DeviceDisconnected
        );
        assert_eq!(
            classify("No device connected"),
            InstallErrorKind::DeviceDisconnected
        );
        assert_eq!(
            classify("device not found"),
            InstallErrorKind::DeviceDisconnected
        );
        assert_eq!(
            classify("connection refused"),
            InstallErrorKind::DeviceDisconnected
        );
        assert_eq!(
            classify("broken pipe"),
            InstallErrorKind::DeviceDisconnected
        );
    }

    #[test]
    fn classify_app_id_limit() {
        assert_eq!(
            classify("App ID limit reached"),
            InstallErrorKind::AppIdLimit
        );
        assert_eq!(
            classify("Maximum app id count exceeded"),
            InstallErrorKind::AppIdLimit
        );
        assert_eq!(
            classify("maximum number of app ids reached"),
            InstallErrorKind::AppIdLimit
        );
    }

    #[test]
    fn classify_certificate_limit() {
        assert_eq!(
            classify("Certificate limit reached"),
            InstallErrorKind::CertificateLimit
        );
        assert_eq!(
            classify("Maximum certificates exceeded"),
            InstallErrorKind::CertificateLimit
        );
    }

    #[test]
    fn classify_unknown() {
        assert_eq!(
            classify("something weird happened"),
            InstallErrorKind::Unknown
        );
        assert_eq!(classify(""), InstallErrorKind::Unknown);
    }

    #[test]
    fn classify_ios_verification_codes() {
        assert_eq!(
            classify("Application verification failed: 0xe8008018 (The identity used to sign the executable is no longer valid.)"),
            InstallErrorKind::IdentityInvalidOrRevoked
        );
        assert_eq!(
            classify("0xe8008015 (A valid provisioning profile for this executable was not found.)"),
            InstallErrorKind::ProfileMismatch
        );
        assert_eq!(
            classify("0xe8008016 (The executable was signed with invalid entitlements.)"),
            InstallErrorKind::InvalidEntitlements
        );
        assert_eq!(
            classify("0xe8008017 (A signed resource has been added, modified, or deleted.)"),
            InstallErrorKind::SignatureIntegrity
        );
    }

    #[test]
    fn title_and_hint_returns_non_empty_for_all_kinds() {
        let kinds = [
            InstallErrorKind::IdentityInvalidOrRevoked,
            InstallErrorKind::ProfileMismatch,
            InstallErrorKind::InvalidEntitlements,
            InstallErrorKind::SignatureIntegrity,
            InstallErrorKind::AppIntegrity,
            InstallErrorKind::InvalidCodeSignature,
            InstallErrorKind::DeviceNotProvisioned,
            InstallErrorKind::SessionExpired,
            InstallErrorKind::DeviceLocked,
            InstallErrorKind::DeviceDisconnected,
            InstallErrorKind::AppIdLimit,
            InstallErrorKind::CertificateLimit,
            InstallErrorKind::Unknown,
        ];
        for kind in kinds {
            let (title, hint) = title_and_hint(kind);
            assert!(!title.is_empty(), "title empty for {:?}", kind);
            assert!(!hint.is_empty(), "hint empty for {:?}", kind);
        }
    }
}
