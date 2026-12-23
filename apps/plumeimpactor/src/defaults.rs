use std::{
    env, fs,
    path::{Path, PathBuf},
};

use iced::window;

use crate::appearance;

pub(crate) fn default_settings() -> iced::Settings {
    iced::Settings {
        default_font: appearance::p_font(),
        default_text_size: appearance::THEME_FONT_SIZE.into(),
        fonts: appearance::load_fonts(),
        ..Default::default()
    }
}

pub(crate) fn default_window_settings() -> window::Settings {
    #[cfg(target_os = "macos")]
    let platform_specific = window::settings::PlatformSpecific {
        titlebar_transparent: true,
        title_hidden: true,
        fullsize_content_view: true,
        ..Default::default()
    };

    #[cfg(target_os = "linux")]
    let platform_specific = window::settings::PlatformSpecific {
        application_id: String::from("dev.khcrysalis.PlumeImpactor"),
        ..Default::default()
    };

    #[cfg(target_os = "windows")]
    let platform_specific = window::settings::PlatformSpecific::default();

    window::Settings {
        size: iced::Size::new(1120.0, 780.0),
        position: window::Position::Centered,
        exit_on_close_request: false,
        resizable: true,
        min_size: Some(iced::Size::new(780.0, 540.0)),
        icon: Some(load_window_icon()),
        platform_specific,
        ..Default::default()
    }
}

fn load_window_icon() -> window::Icon {
    let bytes = include_bytes!(
        "../../../package/linux/icons/hicolor/64x64/apps/dev.khcrysalis.PlumeImpactor.png"
    );
    let image = image::load_from_memory_with_format(bytes, image::ImageFormat::Png)
        .expect("Failed to load icon bytes")
        .to_rgba8();
    let (width, height) = image.dimensions();
    window::icon::from_rgba(image.into_raw(), width, height).unwrap()
}

pub fn get_data_path() -> PathBuf {
    let base = if cfg!(windows) {
        env::var("APPDATA").unwrap()
    } else {
        env::var("XDG_CONFIG_HOME").unwrap_or_else(|_| env::var("HOME").unwrap() + "/.config")
    };

    let dir = Path::new(&base).join("kTool");
    let legacy_aether = Path::new(&base).join("AetherSign");
    let legacy_plume = Path::new(&base).join("PlumeImpactor");

    // One-time non-destructive migration from prior AetherSign or PlumeImpactor config dirs.
    if !dir.exists() {
        if legacy_aether.exists() {
            copy_dir_recursive(&legacy_aether, &dir);
        } else if legacy_plume.exists() {
            fs::create_dir_all(&dir).ok();
            let legacy_accounts = legacy_plume.join("accounts.json");
            let new_accounts = dir.join("accounts.json");
            if legacy_accounts.exists() && !new_accounts.exists() {
                let _ = fs::copy(&legacy_accounts, &new_accounts);
            }
            let legacy_keys = legacy_plume.join("keys");
            if legacy_keys.is_dir() {
                copy_dir_recursive(&legacy_keys, &dir.join("keys"));
            }
        }
    }

    fs::create_dir_all(&dir).ok();

    dir
}

fn copy_dir_recursive(src: &Path, dst: &Path) {
    if fs::create_dir_all(dst).is_err() {
        return;
    }
    let Ok(entries) = fs::read_dir(src) else {
        return;
    };
    for entry in entries.flatten() {
        let from = entry.path();
        let to = dst.join(entry.file_name());
        if from.is_dir() {
            copy_dir_recursive(&from, &to);
        } else if !to.exists() {
            let _ = fs::copy(&from, &to);
        }
    }
}

pub fn anisette_v3_url_path() -> PathBuf {
    get_data_path().join("anisette-v3-url")
}

/// Returns the active Anisette v3 server URL:
/// 1. `AETHERSIGN_ANISETTE_URL` environment variable
/// 2. `<config>/anisette-v3-url` file
/// 3. `plume_core::DEFAULT_ANISETTE_URL_V3`
pub fn get_anisette_v3_url() -> String {
    if let Ok(env_url) = env::var("KTOOL_ANISETTE_URL").or_else(|_| env::var("AETHERSIGN_ANISETTE_URL")) {
        let trimmed = env_url.trim().trim_end_matches('/');
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }
    if let Ok(file_url) = fs::read_to_string(anisette_v3_url_path()) {
        let trimmed = file_url.trim().trim_end_matches('/');
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }
    plume_core::DEFAULT_ANISETTE_URL_V3.to_string()
}

/// Persists the chosen Anisette v3 server URL and clears any cached `state.plist`
/// so the next sign-in provisions against the newly selected server.
pub fn set_anisette_v3_url(url: &str) -> std::io::Result<()> {
    let trimmed = url.trim().trim_end_matches('/');
    fs::write(anisette_v3_url_path(), trimmed)?;
    let state_path = get_data_path().join("state.plist");
    match fs::remove_file(state_path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
    }
}

pub fn anisette_config() -> plume_core::AnisetteConfiguration {
    plume_core::AnisetteConfiguration::default()
        .set_configuration_path(get_data_path())
        .set_anisette_url_v3(get_anisette_v3_url())
}

/// The system locale, as one of the names used in `locales/` when it needs mapping.
pub(crate) fn system_locale() -> Option<String> {
    current_locale::current_locale()
        .ok()
        .map(|locale| map_locale(&locale))
}

fn map_locale(locale: &str) -> String {
    let normalized = locale.to_ascii_lowercase().replace('_', "-");
    let mut parts = normalized.split('-');
    match parts.next() {
        Some("uk") => "ua".to_string(),
        Some("zh") => {
            let traditional = parts.any(|part| matches!(part, "hant" | "tw" | "hk" | "mo"));
            if traditional { "zh_tw" } else { "zh_cn" }.to_string()
        }
        _ => locale.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::map_locale;

    #[test]
    fn system_locales_map_to_our_file_names() {
        for (system, expected) in [
            ("uk-UA", "ua"),
            ("zh-Hans-CN", "zh_cn"),
            ("zh_CN", "zh_cn"),
            ("zh-Hant-HK", "zh_tw"),
            ("zh-TW", "zh_tw"),
            ("fr-FR", "fr-FR"),
        ] {
            assert_eq!(map_locale(system), expected);
        }
    }
}
