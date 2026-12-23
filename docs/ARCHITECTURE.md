# kTool Architecture

<img src="assets/signing-flow.svg" width="100%" alt="kTool End-to-End Signing and Installation Pipeline" />

## Workspace Layout

```text
.
├── apps/
│   ├── ktool/             # Desktop GUI (iced 0.14 + wgpu 27 + Lucide vector SVGs)
│   └── ktool-cli/         # Headless CLI (clap 4.5)
├── crates/
│   ├── ktool_core/        # Auth/SRP, 2FA, ASC ES256 API, CSR/.p12/provision, Mach-O, OS keyring
│   ├── ktool_store/       # Config persistence, credential refs, dynamic Apps Store sources
│   ├── ktool_utils/       # IPA extraction, bundle tweaks, dylib injection, signing, idevice
│   └── ktool_gestalt/     # macOS-only MobileGestalt helper
├── 3rdparty/
│   ├── apple-codesign-0.29.0/
│   ├── decompress/
│   └── omnisette/         # Remote Anisette v3 client
├── locales/               # 15 rust-i18n translation files
├── docs/
│   ├── assets/            # Animated SVG hero, signing flow, tech stack, divider
│   ├── screenshots/       # Live desktop screenshots
│   └── ARCHITECTURE.md
├── package/
│   ├── linux/             # build-deb.sh, nfpm.yaml (RPM/Arch), postinst.sh, desktop entry & icons
│   ├── macos/             # kTool.app bundle template, Info.plist & DMG background
│   └── windows/           # NSIS installer script, icons, and silent smoke test (test-installer.ps1)
└── .github/
    ├── scripts/
    │   ├── set-version.py # Stdlib Python 3.x Cargo.toml + Cargo.lock version bumper
    │   └── build-macos.sh # Shared dual-arch macOS build/sign/DMG script
    └── workflows/
        └── master.yml     # Single manual MasterFlow CI/CD & release pipeline
```

## UI & Animation System (`apps/ktool/src/appearance/`)

- `mod.rs`: Theme palette tokens (`AppTheme::Dark` / `AppTheme::Light` / `ThemePreference`), WCAG AA contrast helpers (`primary_text`, `danger_text`, `muted_text`), responsive `LayoutMode` breakpoints (`Compact` < 900 px, `Regular` 900–1239 px, `Wide` ≥ 1240 px), easing curves (`ease_out_cubic`, `pulse_alpha`).
- `icons.rs`: Embedded 24×24 Lucide-compatible stroke SVGs dynamically tinted via `iced::widget::svg::Style`, rotation support (`svg_icon_spin`), and cached `app_logo_el` PNG handle.
- `button.rs` / `picklist.rs`: Hairline slate controls with hover elevation (`card_button`, `ghost_button`, `p_button`, `s_button`, `d_button`, `link_button`).
- **Idle-Zero Animation Clock:** `Impactor::subscription()` only runs `anim_tick_subscription()` (~30 fps) during active screen transitions, repository refreshes, icon fetches, downloads, package imports, or running installs — returning to `0` wakeups when idle.

## Apps Store & Icon Pipeline (`apps/ktool/src/sources.rs`, `icon_cache.rs`)

- **Shared Tokio Runtime:** `icon_cache.rs` uses a lazy multi-thread Tokio runtime so icon downloads never panic outside an ambient reactor; `app_store.rs` routes fetches through `subscriptions::run_in_background`.
- **Schema Normalization:** Parses AltStore/SideStore/Feather/KSign feeds plus flat schemas (`bundleID`/`bundleIdentifier`, `downloadURL`/`down`, `iconURL`/`icon`, `versionDate`/`fullDate`, `META.repoName`, `ipawebsite`, integer/string `size`, JSON `null` `versions`/`screenshotURLs`). Enforces HTTPS-only for feeds, icons, and downloads (`32 MiB` feed limit).
- **Deduplication:** Seeds flat entries' initial version before merging duplicates by `bundleIdentifier`, preserving all versions sorted newest-first and backfilling missing metadata (`icon`, `developer`, `description`, `subtitle`, `screenshots`).
- **Icon Cache:** Bounded-concurrency fetch, PNG/JPEG/WebP decode via `image` 0.25, square-crop + 96×96 resize + SDF antialiased rounded-square alpha mask, stored in `~/.cache/kTool/icons/<sha256>.png` with deterministic monogram fallback.

## Release Pipeline (`MasterFlow`)

- Strictly manual `workflow_dispatch` trigger with inputs: `mode`, `bump_version`, `version`, `commit_version_bump`, `prerelease`, `draft`, and `macos_runner`.
- `build-macos` defaults to `macos-15` and falls back to `macos-26` automatically if cancelled in queue.
- `publish-release` builds `SHA256SUMS.txt`, attests SLSA build provenance, commits `Cargo.toml`/`Cargo.lock` non-fatally to `main`, and creates the release tag via the GitHub Releases API (`target_commitish`).

## Compatibility & Migration

- **Config Directory:** `~/.config/kTool` (Linux/macOS) or `%APPDATA%\kTool` (Windows). Performs a one-time non-destructive copy from `~/.config/AetherSign` or `~/.config/PlumeImpactor` on first launch.
- **OS Keyring:** Preserves `SERVICE = "AetherSign"` in `crates/ktool_core/src/secrets.rs` so existing saved `.p12` passwords, API keys, and tokens stay readable across upgrades.
- **Environment Variable:** Reads `KTOOL_ANISETTE_URL` with fallback to `AETHERSIGN_ANISETTE_URL`.
