//! AltStore / SideStore / KSign-compatible dynamic app sources and IPA downloads.

use std::io::Write;
use std::time::Instant;

use ktool_utils::Package;
use rust_i18n::t;
use serde::Deserialize;
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::http;

const SOURCE_LIMIT: usize = 32 * 1024 * 1024;
const PACKAGE_LIMIT: u64 = 8 * 1024 * 1024 * 1024;

/// Verified official & open-source AltStore/SideStore JSON repositories seeded by default.
/// Users can edit, disable, remove, or add any custom HTTPS source inside Settings → Sources.
pub const DEFAULT_SOURCES: &[(&str, &str)] = &[
    ("AltStore Official", "https://apps.altstore.io/"),
    (
        "SideStore Team Picks",
        "https://community-apps.sidestore.io/sidecommunity.json",
    ),
    ("UTM Repository", "https://alt.getutm.app"),
    ("Provenance Emulator", "https://provenance-emu.com/apps.json"),
    ("DolphiniOS (OatmealDome)", "https://altstore.oatmealdome.me"),
    (
        "Yattee",
        "https://raw.githubusercontent.com/yattee/yattee/main/altstore-source.json",
    ),
];

#[derive(Debug, Clone, PartialEq)]
pub struct Source {
    pub name: String,
    pub subtitle: Option<String>,
    pub website: Option<String>,
    pub apps: Vec<SourceApp>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SourceVersion {
    pub version: String,
    pub date: Option<String>,
    pub size: Option<u64>,
    pub download: Download,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SourceApp {
    pub name: String,
    pub bundle_identifier: Option<String>,
    pub developer: Option<String>,
    pub subtitle: Option<String>,
    pub description: Option<String>,
    pub category: Option<String>,
    pub version: Option<String>,
    pub size: Option<u64>,
    pub download: Download,
    pub versions: Vec<SourceVersion>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Download {
    pub url: String,
    pub sha256: Option<String>,
}

#[derive(Deserialize)]
struct RawSource {
    name: Option<String>,
    subtitle: Option<String>,
    website: Option<String>,
    apps: Vec<Value>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawApp {
    name: String,
    bundle_identifier: Option<String>,
    developer_name: Option<String>,
    subtitle: Option<String>,
    localized_description: Option<String>,
    category: Option<String>,
    #[serde(default)]
    versions: Vec<RawVersion>,
    // Older sources describe their only version on the app itself.
    #[serde(flatten)]
    latest: RawVersion,
}

#[derive(Deserialize)]
struct RawVersion {
    version: Option<String>,
    date: Option<String>,
    #[serde(rename = "downloadURL")]
    download_url: Option<String>,
    size: Option<Value>,
    sha256: Option<String>,
}

pub async fn fetch(url: &str) -> Result<Source, String> {
    parse(url, &http::get(url, SOURCE_LIMIT).await?)
}

/// Probes a source URL and returns `(latency_ms, source_name, app_count)`.
pub async fn probe(url: &str) -> Result<(u64, String, usize), String> {
    let start = Instant::now();
    let src = fetch(url).await?;
    let ms = start.elapsed().as_millis() as u64;
    Ok((ms, src.name, src.apps.len()))
}

fn parse(url: &str, data: &[u8]) -> Result<Source, String> {
    let data = data.strip_prefix(b"\xef\xbb\xbf").unwrap_or(data);
    let raw: RawSource = serde_json::from_slice(data)
        .map_err(|e| t!("sources_not_a_source", error = e.to_string()).to_string())?;
    Ok(Source {
        name: raw
            .name
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| url.to_string()),
        subtitle: raw.subtitle.filter(|s| !s.trim().is_empty()),
        website: raw.website.filter(|s| !s.trim().is_empty()),
        // One broken entry must not hide the rest of the source.
        apps: raw.apps.into_iter().filter_map(parse_app).collect(),
    })
}

fn parse_app(value: Value) -> Option<SourceApp> {
    let app: RawApp = serde_json::from_value(value).ok()?;
    let versions: Vec<SourceVersion> = app
        .versions
        .into_iter()
        .filter_map(|v| {
            let url = v.download_url?;
            Some(SourceVersion {
                version: v.version.unwrap_or_else(|| "Latest".to_string()),
                date: v.date,
                size: v.size.and_then(|size| size.as_u64()),
                download: Download {
                    url,
                    sha256: v.sha256.filter(|hash| !hash.is_empty()),
                },
            })
        })
        .collect();

    let (latest_version, latest_size, latest_download) = if let Some(first) = versions.first() {
        (
            Some(first.version.clone()),
            first.size,
            first.download.clone(),
        )
    } else {
        (
            app.latest.version,
            app.latest.size.and_then(|size| size.as_u64()),
            Download {
                url: app.latest.download_url?,
                sha256: app.latest.sha256.filter(|hash| !hash.is_empty()),
            },
        )
    };

    Some(SourceApp {
        name: app.name,
        bundle_identifier: app.bundle_identifier.filter(|s| !s.trim().is_empty()),
        developer: app.developer_name.filter(|s| !s.trim().is_empty()),
        subtitle: app.subtitle.filter(|s| !s.trim().is_empty()),
        description: app
            .localized_description
            .filter(|s| !s.trim().is_empty()),
        category: app.category.filter(|s| !s.trim().is_empty()),
        version: latest_version,
        size: latest_size,
        download: latest_download,
        versions,
    })
}

/// Turns what the user typed into an HTTPS address.
pub fn normalize_url(input: &str) -> Result<String, String> {
    let input = input.trim();
    let url = if input.contains("://") {
        input.to_string()
    } else {
        format!("https://{input}")
    };
    match reqwest::Url::parse(&url) {
        Ok(url) if url.scheme() == "https" && url.has_host() => Ok(url.into()),
        _ => Err(t!("sources_invalid_url").to_string()),
    }
}

/// Downloads and opens a package. `on_progress` gets a percentage when the size is known,
/// and stops the download by returning false.
pub async fn download(
    download: Download,
    on_progress: impl FnMut(Option<u8>) -> bool,
) -> Result<Package, String> {
    let path = std::env::temp_dir().join(format!("ktool_download_{}.ipa", uuid::Uuid::new_v4()));
    let result = download_to(&download, &path, on_progress)
        .await
        .and_then(|()| Package::new(path.clone()).map_err(|e| e.to_string()));
    // The package keeps its own copy.
    std::fs::remove_file(path).ok();
    result
}

pub async fn download_to(
    download: &Download,
    path: &std::path::Path,
    mut on_progress: impl FnMut(Option<u8>) -> bool,
) -> Result<(), String> {
    let mut response = http::client()?
        .get(&download.url)
        .send()
        .await
        .and_then(|response| response.error_for_status())
        .map_err(|e| http::describe(&e))?;
    let total = response.content_length().filter(|total| *total > 0);

    let mut file = std::fs::File::create(path).map_err(|e| e.to_string())?;
    let mut hasher = Sha256::new();
    let mut received = 0;
    let mut last_percent = None;
    while let Some(chunk) = response.chunk().await.map_err(|e| http::describe(&e))? {
        received += chunk.len() as u64;
        if received > PACKAGE_LIMIT {
            return Err(t!("sources_too_large").to_string());
        }
        file.write_all(&chunk).map_err(|e| e.to_string())?;
        hasher.update(&chunk);

        let percent = total.map(|total| (received * 100 / total).min(100) as u8);
        if (percent != last_percent || percent.is_none()) && !on_progress(percent) {
            return Err(t!("login_error_cancelled").to_string());
        }
        last_percent = percent;
    }

    verify_hash(&hasher.finalize(), download.sha256.as_deref())
}

pub fn verify_hash(actual: &[u8], expected: Option<&str>) -> Result<(), String> {
    let actual: String = actual.iter().map(|byte| format!("{byte:02x}")).collect();
    match expected {
        Some(expected) if !expected.eq_ignore_ascii_case(&actual) => {
            Err(t!("sources_bad_hash").to_string())
        }
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_new_and_old_entries_and_skips_broken_ones() {
        let source = parse(
            "https://example.com",
            br#"{"name": "Test", "apps": [
                {"name": "New", "bundleIdentifier": "com.example.new", "developerName": "Dev", "category": "utilities", "subtitle": "Cool", "versions": [
                    {"version": "2.0", "date": "2026-01-01", "downloadURL": "https://a/2.ipa", "size": 5, "sha256": "ab"},
                    {"version": "1.0", "downloadURL": "https://a/1.ipa"}]},
                {"name": "Old", "version": "1.1", "downloadURL": "https://a/old.ipa", "size": "?"},
                {"name": "No download"},
                {"bundleIdentifier": "no.name"}
            ]}"#,
        )
        .unwrap();
        let summary: Vec<_> = source
            .apps
            .iter()
            .map(|app| {
                (
                    app.name.as_str(),
                    app.bundle_identifier.as_deref(),
                    app.version.as_deref(),
                    app.size,
                    app.versions.len(),
                    app.download.url.as_str(),
                    app.download.sha256.as_deref(),
                )
            })
            .collect();
        assert_eq!(
            summary,
            [
                ("New", Some("com.example.new"), Some("2.0"), Some(5), 2, "https://a/2.ipa", Some("ab")),
                ("Old", None, Some("1.1"), None, 0, "https://a/old.ipa", None),
            ]
        );
    }

    #[test]
    fn default_sources_are_all_valid_https_urls() {
        assert!(DEFAULT_SOURCES.len() >= 5);
        for (name, url) in DEFAULT_SOURCES {
            assert!(!name.is_empty());
            assert!(normalize_url(url).is_ok(), "invalid default URL: {url}");
        }
    }

    #[test]
    fn a_web_page_is_not_a_source() {
        assert!(parse("https://example.com", b"<html></html>").is_err());
    }

    #[test]
    fn addresses_must_be_https() {
        assert_eq!(
            normalize_url(" apps.altstore.io ").unwrap(),
            "https://apps.altstore.io/"
        );
        for bad in ["http://example.com", "file:///etc/passwd", "", "https://"] {
            assert!(normalize_url(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_wrong_hash_is_refused() {
        let hash = Sha256::digest(b"data");
        let hex: String = hash.iter().map(|b| format!("{b:02X}")).collect();
        assert!(verify_hash(&hash, None).is_ok());
        assert!(verify_hash(&hash, Some(&hex)).is_ok());
        assert!(verify_hash(&hash, Some("00")).is_err());
    }
}
