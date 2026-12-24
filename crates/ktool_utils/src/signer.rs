// TODO: move to plist macro
use futures::future::try_join_all;
use plist::Value;
use std::sync::Arc;
use tokio::fs;

use ktool_core::{
    CertificateIdentity, MobileProvision, SettingsScope, SigningSettings, UnifiedSigner,
    developer::DeveloperSession,
};

use crate::{Bundle, BundleType, Error, PlistInfoTrait, SignerApp, SignerMode, SignerOptions};

pub struct Signer {
    certificate: Option<CertificateIdentity>,
    pub options: SignerOptions,
    pub provisioning_files: Vec<MobileProvision>,
}

impl Signer {
    pub fn new(certificate: Option<CertificateIdentity>, options: SignerOptions) -> Self {
        Self {
            certificate,
            options,
            provisioning_files: Vec::new(),
        }
    }

    pub async fn modify_bundle(
        &mut self,
        bundle: &Bundle,
        team_id: &Option<String>,
    ) -> Result<(), Error> {
        if self.options.mode == SignerMode::None {
            return Ok(());
        }

        if self.options.features.remove_extensions {
            bundle.remove_extensions()?;
        }

        let bundles = bundle
            .collect_bundles_sorted()?
            .into_iter()
            .filter(|b| b.bundle_type().should_have_entitlements())
            .collect::<Vec<_>>();

        if let Some(new_name) = self.options.custom_name.as_ref() {
            bundle.set_name(new_name)?;
        }

        if let Some(new_version) = self.options.custom_version.as_ref() {
            bundle.set_version(new_version)?;
        }

        if self.options.features.support_minimum_os_version {
            bundle.set_info_plist_key("MinimumOSVersion", "7.0")?;
        }

        if self.options.features.support_file_sharing {
            bundle.set_info_plist_key("UIFileSharingEnabled", true)?;
            bundle.set_info_plist_key("UISupportsDocumentBrowser", true)?;
        }

        if self.options.features.support_ipad_fullscreen {
            bundle.set_info_plist_key("UIRequiresFullScreen", true)?;
        }

        if self.options.features.support_game_mode {
            bundle.set_info_plist_key("GCSupportsGameMode", true)?;
        }

        if self.options.features.support_pro_motion {
            bundle.set_info_plist_key("CADisableMinimumFrameDurationOnPhone", true)?;
        }

        if self.options.features.remove_url_schemes {
            bundle.remove_info_plist_key("CFBundleURLTypes")?;
        }

        let identifier = bundle.get_bundle_identifier();

        // Only auto-suffix `.TEAMID` for personal Apple ID signing (`Pem`), where Apple
        // requires globally unique App IDs per team. Offline `.p12` + `.mobileprovision`
        // (KSign/ESign style) and App Store Connect `.p8` profiles should keep the app's
        // bundle ID unless the user (or an explicit non-wildcard profile) overrides it.
        if self.options.mode == SignerMode::Pem
            && self.options.custom_identifier.is_none()
            && let (Some(identifier), Some(team_id)) = (identifier.as_ref(), team_id.as_ref())
        {
            self.options.custom_identifier = Some(format!("{identifier}.{team_id}"));
        }

        if let Some(new_identifier) = self.options.custom_identifier.as_ref()
            && let Some(orig_identifier) = identifier {
                for embedded_bundle in &bundles {
                    embedded_bundle.set_matching_identifier(&orig_identifier, new_identifier)?;
                }
            }

        if (self.options.app == SignerApp::SideStore
            || self.options.app == SignerApp::AltStore
            || self.options.app == SignerApp::LiveContainerAndSideStore)
            && let Some(cert_identity) = &self.certificate
                && let (Some(p12_data), Some(serial_number)) =
                    (&cert_identity.p12_data, &cert_identity.serial_number)
                {
                    let bundles = bundle
                        .collect_bundles_sorted()?
                        .into_iter()
                        .collect::<Vec<_>>();

                    let id_key = match self.options.app {
                        SignerApp::StikStore => "MachineID",
                        _ => "ALTCertificateID",
                    };
                    let cert_file_name = match self.options.app {
                        SignerApp::StikStore => "Certificate.p12",
                        _ => "ALTCertificate.p12",
                    };

                    match self.options.app {
                        SignerApp::LiveContainerAndSideStore => {
                            if let Some(embedded_bundle) = bundles
                                .iter()
                                .find(|b| b.bundle_dir().ends_with("SideStoreApp.framework"))
                            {
                                embedded_bundle.set_info_plist_key(id_key, &**serial_number)?;
                                fs::write(
                                    embedded_bundle.bundle_dir().join(cert_file_name),
                                    p12_data,
                                )
                                .await?;
                            }
                        }
                        SignerApp::SideStore | SignerApp::AltStore => {
                            bundle.set_info_plist_key(id_key, &**serial_number)?;
                            fs::write(bundle.bundle_dir().join(cert_file_name), p12_data).await?;
                        }
                        _ => {}
                    }
                }

        if let Some(custom_icon) = &self.options.custom_icon {
            let image_sizes: &[(&str, u32)] = &[
                ("FRIcon60x60@2x.png", 120),
                ("FRIcon76x76@2x~ipad.png", 152),
            ];

            let img = image::open(custom_icon)?;

            for &(file_name, size) in image_sizes {
                let filled = img.resize_to_fill(size, size, image::imageops::FilterType::Lanczos3);

                let out_path = bundle.bundle_dir().join(file_name);
                filled.save_with_format(&out_path, image::ImageFormat::Png)?;
            }

            let cf_bundle_icons = Value::Dictionary({
                let mut primary = plist::Dictionary::new();
                primary.insert(
                    "CFBundleIconFiles".to_string(),
                    Value::Array(vec![Value::String("FRIcon60x60".to_string())]),
                );
                primary.insert(
                    "CFBundleIconName".to_string(),
                    Value::String("FRIcon".to_string()),
                );
                let mut d = plist::Dictionary::new();
                d.insert(
                    "CFBundlePrimaryIcon".to_string(),
                    Value::Dictionary(primary),
                );
                d
            });

            let cf_bundle_icons_ipad = Value::Dictionary({
                let mut primary = plist::Dictionary::new();
                primary.insert(
                    "CFBundleIconFiles".to_string(),
                    Value::Array(vec![
                        Value::String("FRIcon60x60".to_string()),
                        Value::String("FRIcon76x76".to_string()),
                    ]),
                );
                primary.insert(
                    "CFBundleIconName".to_string(),
                    Value::String("FRIcon".to_string()),
                );
                let mut d = plist::Dictionary::new();
                d.insert(
                    "CFBundlePrimaryIcon".to_string(),
                    Value::Dictionary(primary),
                );
                d
            });

            bundle.set_info_plist_key("CFBundleIcons", cf_bundle_icons)?;
            bundle.set_info_plist_key("CFBundleIcons~ipad", cf_bundle_icons_ipad)?;
        }

        let has_tweaks = self.options.tweaks.as_ref().is_some_and(|t| !t.is_empty());

        if self.options.features.support_ellekit || has_tweaks {
            crate::Tweak::install_ellekit(bundle).await?;
        }

        if let Some(tweak_files) = self.options.tweaks.as_ref() {
            for tweak_file in tweak_files {
                let tweak = crate::Tweak::new(tweak_file, bundle).await?;
                tweak.apply().await?;
            }
        }

        if self.options.features.support_liquid_glass {
            bundle.set_info_plist_key("UIDesignRequiresCompatibility", false)?;

            let executable_name = bundle
                .get_executable()
                .ok_or(Error::BundleInfoPlistMissing)?;

            let executable_path = bundle.bundle_dir().join(&executable_name);
            if !executable_path.exists() {
                return Err(Error::BundleInfoPlistMissing);
            }

            let mut macho = ktool_core::MachO::new(&executable_path)?;
            macho.replace_sdk_version("26.0.0")?;
        }

        Ok(())
    }

    pub async fn register_bundle(
        &mut self,
        bundle: &Bundle,
        session: &DeveloperSession,
        team_id: &String,
        is_refresh: bool,
    ) -> Result<(), Error> {
        if self.options.mode != SignerMode::Pem {
            return Ok(());
        }

        let bundles = bundle
            .collect_bundles_sorted()?
            .into_iter()
            .filter(|b| b.bundle_type().should_have_entitlements())
            .collect::<Vec<_>>();
        let signer_settings = &self.options;

        // An unknown team is treated as free, which only requests what every team can use.
        let is_free_team = session
            .qh_list_teams()
            .await?
            .teams
            .iter()
            .find(|team| team.team_id == *team_id)
            .is_none_or(|team| team.xcode_free_only);

        let bundle_arc = Arc::new(bundle.clone());
        let session_arc = Arc::new(session);
        let team_id_arc = Arc::new(team_id.clone());

        let futures = bundles.iter().filter_map(|sub_bundle| {
            let sub_bundle = sub_bundle.clone();
            let bundle = bundle_arc.clone();
            let session = session_arc.clone();
            let team_id = team_id_arc.clone();
            let signer_settings = signer_settings.clone();

            if signer_settings.embedding.single_profile
                && sub_bundle.bundle_dir() != bundle.bundle_dir()
            {
                return None;
            }
            if *sub_bundle.bundle_type() != BundleType::AppExtension
                && *sub_bundle.bundle_type() != BundleType::App
            {
                return None;
            }

            Some(async move {
                let bundle_executable_name = sub_bundle
                    .get_executable()
                    .ok_or_else(|| Error::Other("Failed to get bundle executable name.".into()))?;
                let bundle_executable_path = sub_bundle.bundle_dir().join(&bundle_executable_name);

                let macho = ktool_core::MachO::new(&bundle_executable_path)?;

                let id = sub_bundle
                    .get_bundle_identifier()
                    .ok_or_else(|| Error::Other("Failed to get bundle identifier.".into()))?;

                let name = sub_bundle.get_bundle_name().unwrap_or_else(|| id.clone());

                session.qh_ensure_app_id(&team_id, &name, &id).await?;

                let app_id_id = session
                    .qh_get_app_id(&team_id, &id)
                    .await?
                    .ok_or_else(|| Error::Other("Failed to get ensured app ID.".into()))?;

                if let Some(e) = macho.entitlements().as_ref() {
                    session
                        .v1_request_capabilities_for_entitlements(&team_id, &id, e, is_free_team)
                        .await?;
                }

                if let Some(app_groups) = macho.app_groups_for_entitlements() {
                    let mut app_group_ids: Vec<String> = Vec::new();

                    for group in &app_groups {
                        if !group.starts_with("group.") {
                            continue;
                        }
                        let mut group_name = format!("{group}.{team_id}");

                        if is_refresh {
                            group_name = group.clone();
                        }
                        let group_id = session
                            .qh_ensure_app_group(&team_id, &group_name, &group_name)
                            .await?;
                        app_group_ids.push(group_id.application_group);
                    }

                    let default_group = format!("group.{}.{}", id, team_id);
                    if !app_group_ids.contains(&default_group) {
                        let default_group_id = session
                            .qh_ensure_app_group(&team_id, &default_group, &default_group)
                            .await?;
                        app_group_ids.push(default_group_id.application_group);
                    }

                    if !is_refresh
                        && (signer_settings.app == SignerApp::SideStore
                            || signer_settings.app == SignerApp::AltStore)
                        {
                            bundle.set_info_plist_key(
                                "ALTAppGroups",
                                Value::Array(
                                    app_groups
                                        .iter()
                                        .map(|s| Value::String(format!("{s}.{team_id}")))
                                        .collect(),
                                ),
                            )?;
                        }

                    session
                        .qh_assign_app_group(&team_id, &app_id_id.app_id_id, &app_group_ids)
                        .await?;
                }

                let profiles = session
                    .qh_get_profile(&team_id, &app_id_id.app_id_id)
                    .await?;
                let profile_data = profiles.provisioning_profile.encoded_profile;

                tokio::fs::write(
                    sub_bundle.bundle_dir().join("embedded.mobileprovision"),
                    &profile_data,
                )
                .await?;
                let mobile_provision =
                    MobileProvision::load_with_bytes(profile_data.as_ref().to_vec())?;
                Ok::<_, Error>(mobile_provision)
            })
        });

        let provisionings: Vec<MobileProvision> = try_join_all(futures).await?;
        self.provisioning_files = provisionings;

        Ok(())
    }

    pub async fn sign_bundle(&self, bundle: &Bundle) -> Result<(), Error> {
        if self.options.mode == SignerMode::None {
            return Ok(());
        }

        // For Certificate / App Store Connect modes, remove embedded extensions or App Clips
        // that are not covered by any provided provisioning profile BEFORE signing, so the
        // main bundle's resource seal stays consistent and iOS won't reject with 0xe8008015.
        if matches!(
            self.options.mode,
            SignerMode::Certificate | SignerMode::AppStoreConnect
        ) && !self.provisioning_files.is_empty()
        {
            self.strip_unmatched_extensions(bundle)?;
        }

        let bundles = bundle.collect_bundles_sorted()?;

        let settings = Self::build_base_settings(self.certificate.as_ref())?;
        let entitlements_xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict/>
</plist>
"#.to_string();

        for sub_bundle in &bundles {
            log::info!("Signing bundle: {}", sub_bundle.bundle_dir().display());
            Self::sign_single_bundle(
                self,
                sub_bundle,
                &self.provisioning_files,
                settings.clone(),
                &entitlements_xml,
            )?;
        }

        if let Some(cert) = &self.certificate
            && let Some(key) = &cert.key {
                key.finish()?;
            }

        Ok(())
    }

    fn strip_unmatched_extensions(&self, bundle: &Bundle) -> Result<(), Error> {
        let mut to_remove = Vec::new();
        for dir in ["PlugIns", "Extensions", "AppClips", "Watch"] {
            let Ok(entries) = std::fs::read_dir(bundle.bundle_dir().join(dir)) else {
                continue;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                if !path.is_dir() {
                    continue;
                }
                let Ok(sub) = Bundle::new(&path) else {
                    continue;
                };
                if !sub.bundle_type().should_have_entitlements() {
                    continue;
                }
                let Some(sub_id) = sub.get_bundle_identifier() else {
                    continue;
                };
                let covered = self
                    .provisioning_files
                    .iter()
                    .any(|prov| prov.matches_bundle_id(&sub_id));
                if !covered {
                    log::info!(
                        "Removing unmatched embedded bundle '{}' ({sub_id}) for profile compatibility",
                        path.display()
                    );
                    to_remove.push(path);
                }
            }
        }
        for path in to_remove {
            let _ = std::fs::remove_dir_all(path);
        }
        Ok(())
    }

    fn sign_single_bundle(
        &self,
        bundle: &Bundle,
        provisioning_files: &[MobileProvision],
        mut settings: SigningSettings<'_>,
        entitlements_xml: &String,
    ) -> Result<(), Error> {
        if *bundle.bundle_type() == BundleType::Unknown {
            return Ok(());
        }

        // Remove stale code signature directory so old SHA-1 or mismatched seals never remain.
        let stale_sig = bundle.bundle_dir().join("_CodeSignature");
        if stale_sig.is_dir() {
            let _ = std::fs::remove_dir_all(&stale_sig);
        }

        let mut entitlements_xml = entitlements_xml.clone();

        // Only Apps and AppExtensions should have entitlements from provisioning profiles.
        // Dylibs, frameworks, and other components should be signed without entitlements.
        if self.options.mode != SignerMode::Adhoc
            && bundle.bundle_type().should_have_entitlements()
            && !provisioning_files.is_empty()
        {
            let target_id = bundle.get_bundle_identifier();
            let matched_prov = target_id.as_deref().and_then(|bid| {
                provisioning_files
                    .iter()
                    .find(|prov| prov.bundle_id().as_deref() == Some(bid))
                    .or_else(|| {
                        provisioning_files
                            .iter()
                            .find(|prov| prov.matches_bundle_id(bid))
                    })
            });

            if let Some(prov) = matched_prov.or_else(|| provisioning_files.first()) {
                let mut prov = prov.clone();

                if let Some(bundle_executable) = bundle.get_executable()
                    && let Some(bundle_id) = target_id.as_deref()
                {
                    let binary_path = bundle.bundle_dir().join(bundle_executable);
                    prov.merge_entitlements(binary_path, bundle_id)?;
                }

                std::fs::write(
                    bundle.bundle_dir().join("embedded.mobileprovision"),
                    &prov.data,
                )?;

                let ent_xml = prov.entitlements_as_bytes()?;
                entitlements_xml = String::from_utf8_lossy(&ent_xml).to_string();
            }
        }

        if self.options.mode != SignerMode::Adhoc {
            if self.options.embedding.single_profile
                && let Some(ent_path) = &self.options.custom_entitlements {
                    let ent_bytes = std::fs::read(ent_path)?;
                    entitlements_xml = String::from_utf8_lossy(&ent_bytes).to_string();
                }
            settings.set_entitlements_xml(SettingsScope::Main, entitlements_xml)?;
        }

        UnifiedSigner::new(settings).sign_path_in_place(bundle.bundle_dir())?;

        Ok(())
    }

    fn build_base_settings(
        certificate: Option<&CertificateIdentity>,
    ) -> Result<SigningSettings<'_>, Error> {
        let mut settings = SigningSettings::default();

        if let Some(cert) = certificate {
            cert.load_into_signing_settings(&mut settings)?;
        }

        settings.set_for_notarization(false);
        settings.set_shallow(true);

        Ok(settings)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remove_url_schemes_drops_only_the_url_types() {
        let app = std::env::temp_dir().join(format!("plume_urls_{}.app", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&app).unwrap();
        let mut plist = plist::Dictionary::new();
        plist.insert("CFBundleName".into(), "Test".into());
        plist.insert("CFBundleURLTypes".into(), Value::Array(Vec::new()));
        Value::Dictionary(plist)
            .to_file_xml(app.join("Info.plist"))
            .unwrap();
        let bundle = Bundle::new(&app).unwrap();
        let has_url_types = || {
            let plist = Value::from_file(app.join("Info.plist")).unwrap();
            plist.as_dictionary().unwrap().contains_key("CFBundleURLTypes")
        };
        let runtime = tokio::runtime::Runtime::new().unwrap();

        for remove in [false, true] {
            let mut options = SignerOptions {
                mode: SignerMode::Adhoc,
                ..Default::default()
            };
            options.features.remove_url_schemes = remove;
            runtime
                .block_on(Signer::new(None, options).modify_bundle(&bundle, &None))
                .unwrap();
            assert_eq!(has_url_types(), !remove);
        }
        assert_eq!(bundle.get_bundle_name().as_deref(), Some("Test"));

        std::fs::remove_dir_all(app).unwrap();
    }

    fn make_synthetic_profile(app_id: &str) -> MobileProvision {
        let mut ent = plist::Dictionary::new();
        ent.insert("application-identifier".into(), Value::String(app_id.into()));
        ent.insert("get-task-allow".into(), Value::Boolean(true));
        let mut dict = plist::Dictionary::new();
        dict.insert("Name".into(), Value::String("Test".into()));
        dict.insert(
            "ExpirationDate".into(),
            Value::Date(plist::Date::from(
                std::time::SystemTime::now() + std::time::Duration::from_secs(86400 * 30),
            )),
        );
        dict.insert("Entitlements".into(), Value::Dictionary(ent));
        let mut buf = Vec::new();
        Value::Dictionary(dict).to_writer_xml(&mut buf).unwrap();
        MobileProvision::load_with_bytes(buf).unwrap()
    }

    #[test]
    fn strip_unmatched_extensions_removes_only_uncovered_plugins() {
        let app = std::env::temp_dir().join(format!("ktool_ext_{}.app", uuid::Uuid::new_v4()));
        let plugin = app.join("PlugIns").join("Widget.appex");
        std::fs::create_dir_all(&plugin).unwrap();

        let mut app_plist = plist::Dictionary::new();
        app_plist.insert("CFBundleIdentifier".into(), "com.example.app".into());
        Value::Dictionary(app_plist)
            .to_file_xml(app.join("Info.plist"))
            .unwrap();

        let mut plugin_plist = plist::Dictionary::new();
        plugin_plist.insert("CFBundleIdentifier".into(), "com.example.app.widget".into());
        Value::Dictionary(plugin_plist)
            .to_file_xml(plugin.join("Info.plist"))
            .unwrap();

        let bundle = Bundle::new(&app).unwrap();

        let mut wildcard_signer = Signer::new(None, SignerOptions::default());
        wildcard_signer
            .provisioning_files
            .push(make_synthetic_profile("ABCDE12345.com.example.*"));
        wildcard_signer.strip_unmatched_extensions(&bundle).unwrap();
        assert!(plugin.exists(), "wildcard profile should keep matching extension");

        let mut explicit_signer = Signer::new(None, SignerOptions::default());
        explicit_signer
            .provisioning_files
            .push(make_synthetic_profile("ABCDE12345.com.example.app"));
        explicit_signer.strip_unmatched_extensions(&bundle).unwrap();
        assert!(
            !plugin.exists(),
            "explicit single-app profile should remove unmatched extension"
        );

        std::fs::remove_dir_all(app).unwrap();
    }
}
