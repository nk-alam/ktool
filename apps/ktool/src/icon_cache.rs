//! Asynchronous disk- and memory-backed cache for remote app icons (`iconURL`).
//! Runs HTTP fetches and image decoding on a shared background Tokio runtime so
//! it works safely when invoked from `iced::Task::perform` (which does not use Tokio).

use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::Duration;

use iced::widget::image as ui_image;
use image::imageops::FilterType;
use sha2::{Digest, Sha256};

const ICON_SIZE: u32 = 96;
const MAX_ICON_BYTES: usize = 2 * 1024 * 1024;
const MAX_CONCURRENT_FETCHES: usize = 8;

fn cache_dir() -> Option<PathBuf> {
    let base = if cfg!(windows) {
        std::env::var_os("LOCALAPPDATA").map(PathBuf::from)
    } else if cfg!(target_os = "macos") {
        std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Library/Caches"))
    } else {
        std::env::var_os("XDG_CACHE_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")))
    }?;
    let dir = base.join("kTool").join("icons");
    let _ = std::fs::create_dir_all(&dir);
    Some(dir)
}

fn cache_path_for(url: &str) -> Option<PathBuf> {
    let mut hasher = Sha256::new();
    hasher.update(url.as_bytes());
    let key: String = hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    Some(cache_dir()?.join(format!("{key}.png")))
}

fn runtime() -> Option<&'static tokio::runtime::Runtime> {
    static RT: OnceLock<Option<tokio::runtime::Runtime>> = OnceLock::new();
    RT.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .ok()
    })
    .as_ref()
}

fn http_client() -> Option<&'static reqwest::Client> {
    static CLIENT: OnceLock<Option<reqwest::Client>> = OnceLock::new();
    CLIENT
        .get_or_init(|| {
            reqwest::Client::builder()
                .timeout(Duration::from_secs(10))
                .user_agent(concat!("kTool/", env!("CARGO_PKG_VERSION")))
                .build()
                .ok()
        })
        .as_ref()
}

fn semaphore() -> &'static tokio::sync::Semaphore {
    static SEM: OnceLock<tokio::sync::Semaphore> = OnceLock::new();
    SEM.get_or_init(|| tokio::sync::Semaphore::new(MAX_CONCURRENT_FETCHES))
}

/// Total bytes used by cached remote icons on disk.
pub fn cache_size_bytes() -> u64 {
    let Some(dir) = cache_dir() else {
        return 0;
    };
    std::fs::read_dir(dir)
        .ok()
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| e.metadata().ok())
        .filter(|m| m.is_file())
        .map(|m| m.len())
        .sum()
}

/// Removes all cached remote icons from disk and returns the count deleted.
pub fn clear_cache() -> usize {
    let Some(dir) = cache_dir() else {
        return 0;
    };
    let mut removed = 0;
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_file() && std::fs::remove_file(&path).is_ok() {
                removed += 1;
            }
        }
    }
    removed
}

/// Fetches an app icon by HTTPS URL (hitting disk cache first) and returns an
/// antialiased rounded-square `iced::widget::image::Handle`.
pub async fn load_or_fetch(url: String) -> Option<ui_image::Handle> {
    if !url.starts_with("https://") {
        return None;
    }

    let rt = runtime()?;
    let join = rt.spawn(async move { fetch_inner(url).await });
    join.await.ok().flatten()
}

async fn fetch_inner(url: String) -> Option<ui_image::Handle> {
    // 1. Check disk cache first (instant on repeat visits).
    if let Some(path) = cache_path_for(&url)
        && let Ok(bytes) = tokio::fs::read(&path).await
        && let Ok(img) = image::load_from_memory(&bytes)
    {
        let rgba = img.to_rgba8();
        let (w, h) = rgba.dimensions();
        return Some(ui_image::Handle::from_rgba(w, h, rgba.into_raw()));
    }

    // 2. Bounded concurrent network fetch.
    let _permit = semaphore().acquire().await.ok()?;
    let client = http_client()?;
    let response = client.get(&url).send().await.ok()?.error_for_status().ok()?;
    if let Some(len) = response.content_length()
        && len > MAX_ICON_BYTES as u64
    {
        return None;
    }
    let bytes = response.bytes().await.ok()?;
    if bytes.is_empty() || bytes.len() > MAX_ICON_BYTES {
        return None;
    }

    // 3. Decode, square-crop, resize, apply rounded squircle mask, and cache off-thread.
    let cache_path = cache_path_for(&url);
    let raw = bytes.to_vec();
    tokio::task::spawn_blocking(move || {
        let decoded = image::load_from_memory(&raw).ok()?;
        let (w, h) = (decoded.width(), decoded.height());
        let side = w.min(h);
        let cropped = if w != h {
            decoded.crop_imm((w - side) / 2, (h - side) / 2, side, side)
        } else {
            decoded
        };
        let mut rgba = cropped
            .resize_exact(ICON_SIZE, ICON_SIZE, FilterType::Triangle)
            .to_rgba8();
        apply_rounded_mask(&mut rgba, ICON_SIZE as f32 * 0.22);

        if let Some(path) = cache_path {
            let _ = rgba.save(&path);
        }
        Some(ui_image::Handle::from_rgba(
            ICON_SIZE,
            ICON_SIZE,
            rgba.into_raw(),
        ))
    })
    .await
    .ok()
    .flatten()
}

/// Applies a smooth antialiased rounded-rectangle alpha mask using a 2D SDF.
fn apply_rounded_mask(img: &mut image::RgbaImage, radius: f32) {
    let w = img.width() as f32;
    let h = img.height() as f32;
    let half_w = w * 0.5;
    let half_h = h * 0.5;
    let r = radius.min(half_w).min(half_h);
    let bx = half_w - r;
    let by = half_h - r;

    for (x, y, px) in img.enumerate_pixels_mut() {
        let dx = (x as f32 + 0.5 - half_w).abs() - bx;
        let dy = (y as f32 + 0.5 - half_h).abs() - by;
        let outside = (dx.max(0.0).hypot(dy.max(0.0))) + dx.max(dy).min(0.0) - r;
        let cov = (0.5 - outside).clamp(0.0, 1.0);
        if cov < 1.0 {
            px[3] = ((px[3] as f32) * cov).round() as u8;
        }
    }
}

/// Deterministic pleasant monogram accent colour for fallback icons when offline.
pub fn fallback_color(name: &str) -> iced::Color {
    const PALETTE: &[(f32, f32, f32)] = &[
        (0.15, 0.39, 0.92), // royal blue
        (0.05, 0.58, 0.53), // teal
        (0.49, 0.23, 0.93), // violet
        (0.85, 0.47, 0.02), // amber
        (0.88, 0.11, 0.28), // rose
        (0.01, 0.52, 0.78), // sky
        (0.13, 0.60, 0.33), // emerald
        (0.39, 0.40, 0.95), // indigo
    ];
    let hash = name
        .bytes()
        .fold(5381usize, |acc, b| acc.wrapping_mul(33).wrapping_add(b as usize));
    let (r, g, b) = PALETTE[hash % PALETTE.len()];
    iced::Color::from_rgb(r, g, b)
}

/// 1–2 uppercase character monogram derived from an app title.
pub fn monogram(name: &str) -> String {
    let words: Vec<&str> = name.split_whitespace().collect();
    if words.len() >= 2 {
        let mut out = String::new();
        for w in words.iter().take(2) {
            if let Some(ch) = w.chars().next() {
                out.extend(ch.to_uppercase());
            }
        }
        if !out.is_empty() {
            return out;
        }
    }
    name.chars()
        .take(2)
        .flat_map(|c| c.to_uppercase())
        .collect::<String>()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn works_without_ambient_tokio_reactor() {
        assert_eq!(monogram("Delta"), "DE");
        assert_eq!(monogram("UTM SE"), "US");
        // Must return None cleanly outside Tokio (no panic).
        let res = iced::futures::executor::block_on(load_or_fetch("http://invalid".to_string()));
        assert!(res.is_none());
    }
}
