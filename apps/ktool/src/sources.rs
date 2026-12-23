//! AltStore / SideStore / Feather / KSign-compatible dynamic app sources and IPA downloads.

use std::collections::HashMap;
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

/// Live-verified, high-count, open-source & emulator AltStore/SideStore JSON repositories
/// (all 100% HTTPS, real `iconURL`s and descriptions, zero cracked commercial App Store apps).
/// Users can add, edit, disable, remove, or restore any custom source inside Settings → Sources.
pub const DEFAULT_SOURCES: &[(&str, &str)] = &[
    (
        "Kevin's Sideload Source",
        "https://raw.githubusercontent.com/KB01111/Sideload-Sources/main/source.json",
    ),
    (
        "Quantum Source",
        "https://quarksources.github.io/quantumsource.json",
    ),
    (
        "SideStore Team Picks",
        "https://community-apps.sidestore.io/sidecommunity.json",
    ),
    (
        "AltStore Complete",
        "https://quarksources.github.io/altstore-complete.json",
    ),
];

#[derive(Debug, Clone, PartialEq)]
pub struct Source {
    pub name: String,
    pub subtitle: Option<String>,
    pub website: Option<String>,
    pub apps: Vec<SourceApp>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceVersion {
    pub version: String,
    pub date: Option<String>,
    pub size: Option<u64>,
    pub description: Option<String>,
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
    pub icon_url: Option<String>,
    pub tint_color: Option<String>,
    pub screenshot_urls: Vec<String>,
    pub version: Option<String>,
    pub version_date: Option<String>,
    pub version_description: Option<String>,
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
struct RawMeta {
    #[serde(rename = "repoName")]
    repo_name: Option<String>,
}

#[derive(Deserialize)]
struct RawSource {
    name: Option<String>,
    subtitle: Option<String>,
    website: Option<String>,
    ipawebsite: Option<String>,
    #[serde(rename = "META", alias = "meta")]
    meta: Option<RawMeta>,
    #[serde(default)]
    apps: Vec<Value>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawApp {
    name: String,
    bundle_identifier: Option<String>,
    #[serde(rename = "bundleID")]
    bundle_id: Option<String>,
    developer_name: Option<String>,
    subtitle: Option<String>,
    localized_description: Option<String>,
    #[serde(default)]
    description: Option<String>,
    category: Option<String>,
    #[serde(rename = "iconURL")]
    icon_url: Option<String>,
    #[serde(rename = "icon")]
    legacy_icon_url: Option<String>,
    tint_color: Option<String>,
    #[serde(default, rename = "screenshotURLs")]
    screenshot_urls: Option<Vec<String>>,
    #[serde(default)]
    versions: Option<Vec<RawVersion>>,
    // Older sources describe their only version directly on the app object.
    #[serde(flatten)]
    latest: RawVersion,
}

#[derive(Deserialize)]
struct RawVersion {
    version: Option<String>,
    #[serde(alias = "versionDate")]
    date: Option<String>,
    #[serde(rename = "fullDate")]
    full_date: Option<String>,
    #[serde(rename = "downloadURL", alias = "download_url")]
    download_url: Option<String>,
    #[serde(rename = "down")]
    down_url: Option<String>,
    #[serde(alias = "versionDescription")]
    localized_description: Option<String>,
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
    let parsed: Vec<SourceApp> = raw.apps.into_iter().filter_map(parse_app).collect();
    let apps = deduplicate_apps(parsed);
    let name = raw
        .name
        .filter(|s| !s.trim().is_empty())
        .or_else(|| {
            raw.meta
                .and_then(|meta| meta.repo_name)
                .filter(|s| !s.trim().is_empty())
        })
        .unwrap_or_else(|| url.to_string());
    let website = raw
        .website
        .filter(|s| !s.trim().is_empty())
        .or_else(|| raw.ipawebsite.filter(|s| !s.trim().is_empty()));
    Ok(Source {
        name: name.trim().to_string(),
        subtitle: raw.subtitle.filter(|s| !s.trim().is_empty()),
        website,
        apps,
    })
}

/// Deduplicates duplicate entries within a single repository by `bundle_identifier`
/// (falling back to lowercased app name + developer), merging all versions cleanly.
fn deduplicate_apps(apps: Vec<SourceApp>) -> Vec<SourceApp> {
    let mut index_by_key: HashMap<String, usize> = HashMap::new();
    let mut out: Vec<SourceApp> = Vec::with_capacity(apps.len());

    for app in apps {
        let key = if let Some(bid) = &app.bundle_identifier {
            format!("bid:{}", bid.trim().to_lowercase())
        } else {
            format!(
                "name:{}::{}",
                app.name.trim().to_lowercase(),
                app.developer.as_deref().unwrap_or("").trim().to_lowercase()
            )
        };

        if let Some(&idx) = index_by_key.get(&key) {
            let existing = &mut out[idx];
            if existing.icon_url.is_none() {
                existing.icon_url = app.icon_url;
            }
            if existing.developer.is_none() {
                existing.developer = app.developer;
            }
            if existing.description.is_none() {
                existing.description = app.description;
            }
            if existing.subtitle.is_none() {
                existing.subtitle = app.subtitle;
            }
            if existing.screenshot_urls.is_empty() {
                existing.screenshot_urls = app.screenshot_urls;
            }
            // Seed existing's flat entry before merging duplicates so the first version is never lost.
            if existing.versions.is_empty() {
                existing.versions.push(SourceVersion {
                    version: existing
                        .version
                        .clone()
                        .unwrap_or_else(|| "Latest".to_string()),
                    date: existing.version_date.clone(),
                    size: existing.size,
                    description: existing.version_description.clone(),
                    download: existing.download.clone(),
                });
            }
            let incoming: Vec<SourceVersion> = if !app.versions.is_empty() {
                app.versions
            } else {
                vec![SourceVersion {
                    version: app.version.clone().unwrap_or_else(|| "Latest".to_string()),
                    date: app.version_date.clone(),
                    size: app.size,
                    description: app.version_description.clone(),
                    download: app.download.clone(),
                }]
            };
            for v in incoming {
                if !existing.versions.iter().any(|ev| ev.download.url == v.download.url) {
                    existing.versions.push(v);
                }
            }
            if existing.versions.len() > 1 {
                // Keep newest dated entry first when dates are present.
                existing.versions.sort_by(|a, b| b.date.cmp(&a.date));
                if let Some(top) = existing.versions.first() {
                    existing.version = Some(top.version.clone());
                    existing.version_date = top.date.clone();
                    existing.size = top.size;
                    existing.download = top.download.clone();
                    if top.description.is_some() {
                        existing.version_description = top.description.clone();
                    }
                }
            }
        } else {
            index_by_key.insert(key, out.len());
            out.push(app);
        }
    }

    out
}

fn parse_size(v: Option<Value>) -> Option<u64> {
    match v? {
        Value::Number(n) => n.as_u64(),
        Value::String(s) => s.trim().parse::<u64>().ok(),
        _ => None,
    }
}

fn clean_https_url(raw: Option<String>) -> Option<String> {
    let trimmed = raw?.trim().to_string();
    if trimmed.starts_with("https://") {
        Some(trimmed)
    } else {
        None
    }
}

fn parse_app(value: Value) -> Option<SourceApp> {
    let app: RawApp = serde_json::from_value(value).ok()?;
    let versions: Vec<SourceVersion> = app
        .versions
        .unwrap_or_default()
        .into_iter()
        .filter_map(|v| {
            let url = clean_https_url(v.download_url).or_else(|| clean_https_url(v.down_url))?;
            Some(SourceVersion {
                version: v
                    .version
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or_else(|| "Latest".to_string()),
                date: v
                    .date
                    .filter(|date| !date.trim().is_empty())
                    .or(v.full_date)
                    .filter(|s| !s.trim().is_empty()),
                size: parse_size(v.size),
                description: v.localized_description.filter(|s| !s.trim().is_empty()),
                download: Download {
                    url,
                    sha256: v.sha256.filter(|hash| !hash.is_empty()),
                },
            })
        })
        .collect();

    let (latest_version, latest_date, latest_desc, latest_size, latest_download) =
        if let Some(first) = versions.first() {
            (
                Some(first.version.clone()),
                first.date.clone(),
                first.description.clone(),
                first.size,
                first.download.clone(),
            )
        } else {
            (
                app.latest.version.filter(|s| !s.trim().is_empty()),
                app.latest
                    .date
                    .filter(|date| !date.trim().is_empty())
                    .or(app.latest.full_date)
                    .filter(|s| !s.trim().is_empty()),
                app.latest
                    .localized_description
                    .filter(|s| !s.trim().is_empty()),
                parse_size(app.latest.size),
                Download {
                    url: clean_https_url(app.latest.download_url)
                        .or_else(|| clean_https_url(app.latest.down_url))?,
                    sha256: app.latest.sha256.filter(|hash| !hash.is_empty()),
                },
            )
        };

    let description = app
        .localized_description
        .filter(|s| !s.trim().is_empty())
        .or_else(|| app.description.filter(|s| !s.trim().is_empty()));

    let screenshot_urls = app
        .screenshot_urls
        .unwrap_or_default()
        .into_iter()
        .filter(|u| u.starts_with("https://"))
        .take(6)
        .collect();

    Some(SourceApp {
        name: app.name,
        bundle_identifier: app
            .bundle_identifier
            .filter(|id| !id.trim().is_empty())
            .or(app.bundle_id)
            .filter(|s| !s.trim().is_empty()),
        developer: app.developer_name.filter(|s| !s.trim().is_empty()),
        subtitle: app.subtitle.filter(|s| !s.trim().is_empty()),
        description,
        category: app.category.filter(|s| !s.trim().is_empty()),
        icon_url: clean_https_url(app.icon_url).or_else(|| clean_https_url(app.legacy_icon_url)),
        tint_color: app.tint_color.filter(|s| !s.trim().is_empty()),
        screenshot_urls,
        version: latest_version,
        version_date: latest_date,
        version_description: latest_desc,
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
    fn reads_new_and_old_entries_dedups_and_skips_broken_ones() {
        let source = parse(
            "https://example.com",
            br#"{"name": "Test", "apps": [
                {"name": "New", "bundleIdentifier": "com.example.new", "developerName": "Dev", "category": "utilities", "iconURL": "https://cdn.example/icon.png", "subtitle": "Cool", "versions": [
                    {"version": "2.0", "date": "2026-01-01", "downloadURL": "https://a/2.ipa", "size": 5, "sha256": "ab"},
                    {"version": "1.0", "downloadURL": "https://a/1.ipa"}]},
                {"name": "New Dup", "bundleIdentifier": "com.example.new", "versions": [
                    {"version": "3.0", "date": "2026-06-01", "downloadURL": "https://a/3.ipa"}]},
                {"name": "Old", "version": "1.1", "downloadURL": "https://a/old.ipa", "size": "42"},
                {"name": "No download"},
                {"bundleIdentifier": "no.name"}
            ]}"#,
        )
        .unwrap();
        assert_eq!(source.apps.len(), 2);
        assert_eq!(source.apps[0].name, "New");
        assert_eq!(source.apps[0].version.as_deref(), Some("3.0"));
        assert_eq!(source.apps[0].versions.len(), 3);
        assert_eq!(
            source.apps[0].icon_url.as_deref(),
            Some("https://cdn.example/icon.png")
        );
        assert_eq!(source.apps[1].name, "Old");
        assert_eq!(source.apps[1].size, Some(42));
    }

    #[test]
    fn reads_app_store_metadata_and_icon_urls() {
        let source = parse(
            "https://example.com",
            br#"{
                "name": "Example Repository",
                "apps": [{
                    "name": "Example App",
                    "bundleIdentifier": "org.example.app",
                    "version": "2.4.1",
                    "versionDate": "2026-12-23",
                    "downloadURL": "https://example.com/example.ipa",
                    "localizedDescription": "An example app description.",
                    "iconURL": "https://example.com/icon.png"
                }]
            }"#,
        )
        .unwrap();

        let app = &source.apps[0];
        assert_eq!(app.bundle_identifier.as_deref(), Some("org.example.app"));
        assert_eq!(
            app.description.as_deref(),
            Some("An example app description.")
        );
        assert_eq!(
            app.icon_url.as_deref(),
            Some("https://example.com/icon.png")
        );
        assert_eq!(app.version.as_deref(), Some("2.4.1"));
    }

    #[test]
    fn reads_alternate_app_repository_fields() {
        let source = parse(
            "https://example.com/apps.json",
            br#"{
                "name": "Demo",
                "sourceURL": "https://repository.demo.org/",
                "apps": [{
                    "name": "Demo App",
                    "bundleIdentifier": "org.demo.app",
                    "bundleID": "org.demo.app",
                    "versionDate": "2026-12-23",
                    "fullDate": "20261223212013",
                    "down": "https://example.com/demo.ipa",
                    "downloadURL": "https://example.com/demo-latest.ipa",
                    "size": 42,
                    "icon": "https://example.com/icon.png",
                    "iconURL": "https://example.com/icon-latest.png"
                }, {
                    "name": "Legacy Fields",
                    "bundleID": "org.demo.legacy",
                    "fullDate": "20261223212013",
                    "down": "https://example.com/legacy.ipa",
                    "icon": "https://example.com/legacy.png"
                }]
            }"#,
        )
        .unwrap();

        assert_eq!(source.apps.len(), 2);
        let app = &source.apps[0];
        assert_eq!(app.bundle_identifier.as_deref(), Some("org.demo.app"));
        assert_eq!(app.version_date.as_deref(), Some("2026-12-23"));
        assert_eq!(app.download.url, "https://example.com/demo-latest.ipa");
        assert_eq!(app.size, Some(42));
        assert_eq!(
            app.icon_url.as_deref(),
            Some("https://example.com/icon-latest.png")
        );
        let legacy = &source.apps[1];
        assert_eq!(legacy.bundle_identifier.as_deref(), Some("org.demo.legacy"));
        assert_eq!(legacy.version_date.as_deref(), Some("20261223212013"));
        assert_eq!(legacy.download.url, "https://example.com/legacy.ipa");
        assert_eq!(
            legacy.icon_url.as_deref(),
            Some("https://example.com/legacy.png")
        );
    }

    #[test]
    fn reads_meta_fallbacks_and_merges_duplicate_flat_entries() {
        let source = parse(
            "https://repository.demo.org/",
            br#"{
                "name": "   ",
                "identifier": "org.demo.repo",
                "sourceURL": "https://repository.demo.org/",
                "iconURL": "https://demo.org/demo-512x512.png",
                "ipawebsite": "https://apps.demo.org",
                "subtitle": "Sample IPA Library",
                "META": {
                    "repoName": "Demo IPA Repo",
                    "repoIcon": "https://demo.org/demo-512x512.png"
                },
                "apps": [
                    {
                        "name": "SampleOne",
                        "type": 1,
                        "bundleID": "org.demo.one",
                        "bundleIdentifier": "org.demo.one",
                        "version": "1.2.0",
                        "versionDate": "2026-12-23",
                        "fullDate": "20261223212013",
                        "size": 141570037,
                        "down": "https://example.com/one-1.2.0.ipa",
                        "downloadURL": "http://insecure.example.com/skip.ipa",
                        "developerName": "",
                        "localizedDescription": "Sample description",
                        "icon": "https://example.com/one-legacy.png",
                        "iconURL": "https://example.com/one.png",
                        "versions": null,
                        "screenshotURLs": null
                    },
                    {
                        "name": "SampleOne",
                        "type": 1,
                        "bundleID": "org.demo.one",
                        "bundleIdentifier": "org.demo.one",
                        "version": "1.1.0",
                        "versionDate": "2026-12-10",
                        "fullDate": "20261210120000",
                        "size": 120000000,
                        "down": "https://example.com/one-1.1.0.ipa",
                        "downloadURL": "https://example.com/one-1.1.0.ipa",
                        "developerName": "Demo Dev",
                        "localizedDescription": "Older build",
                        "icon": "https://example.com/one.png",
                        "iconURL": ""
                    }
                ]
            }"#,
        )
        .unwrap();

        assert_eq!(source.name, "Demo IPA Repo");
        assert_eq!(source.website.as_deref(), Some("https://apps.demo.org"));
        assert_eq!(source.apps.len(), 1);
        let app = &source.apps[0];
        assert_eq!(app.bundle_identifier.as_deref(), Some("org.demo.one"));
        assert_eq!(app.version.as_deref(), Some("1.2.0"));
        assert_eq!(app.download.url, "https://example.com/one-1.2.0.ipa");
        assert_eq!(app.size, Some(141570037));
        assert_eq!(app.developer.as_deref(), Some("Demo Dev"));
        assert_eq!(app.icon_url.as_deref(), Some("https://example.com/one.png"));
        assert_eq!(app.versions.len(), 2);
        assert_eq!(app.versions[0].version, "1.2.0");
        assert_eq!(app.versions[1].version, "1.1.0");
    }

    #[test]
    fn default_sources_are_all_valid_https_urls() {
        assert!(DEFAULT_SOURCES.len() >= 4);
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
