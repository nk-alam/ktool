# kTool Architecture

<img src="assets/signing-flow.svg" width="100%" alt="kTool End-to-End Signing and Installation Pipeline" />

## Workspace Layout

```text
.
├── apps/
│   ├── ktool/             # Desktop GUI (iced 0.14 + wgpu 27 + Lucide SVGs + Canvas widgets)
│   └── ktool-cli/         # Headless CLI (clap 4.5, GUI-parity signing & OCSP checks)
├── crates/
│   ├── ktool_core/        # SRP auth (s2k/s2k_fo), 2FA, ASC ES256 API, CSR/.p12/profile, OCSP, Mach-O, keyring
│   ├── ktool_store/       # Config persistence, credential refs, dynamic Apps Store sources
│   ├── ktool_utils/       # IPA extraction, bundle tweaks, dylib injection, signing, idevice
│   └── ktool_gestalt/     # macOS-only MobileGestalt helper
├── 3rdparty/
│   ├── apple-codesign-0.29.0/
│   ├── decompress/
│   └── omnisette/         # Remote Anisette v3 client
├── locales/               # 15 rust-i18n translation files
├── docs/
│   ├── assets/            # Version-free animated SVG hero, signing flow, tech stack, divider
│   ├── screenshots/       # Live desktop screenshots
│   └── ARCHITECTURE.md
├── package/
│   ├── linux/             # build-deb.sh, nfpm.yaml (RPM/Arch), postinst.sh, desktop entry & icons
│   ├── macos/             # kTool.app bundle template, Info.plist & DMG background
│   └── windows/           # NSIS installer script, icons, and silent smoke test (test-installer.ps1)
├── CONTRIBUTORS.md        # Original creator credits & community contributors
└── .github/
    ├── scripts/
    │   ├── set-version.py # Stdlib Python 3.x Cargo.toml + Cargo.lock version bumper
    │   └── build-macos.sh # Shared dual-arch macOS build/sign/DMG script
    └── workflows/
        └── master.yml     # Single manual MasterFlow CI/CD & release pipeline
```

## UI & Animation System (`apps/ktool/src/appearance/`)

- `mod.rs`: Theme palette tokens (`AppTheme::Dark` / `AppTheme::Light` / `ThemePreference`), WCAG AA contrast helpers (`primary_text`, `danger_text`, `muted_text`), responsive `LayoutMode` breakpoints (`Compact` < 900 px, `Regular` 900–1239 px, `Wide` ≥ 1240 px), easing curves (`ease_out_cubic`, `pulse_alpha`).
- `canvas_widgets.rs`: Vector widgets built on `iced::widget::canvas` (`DropZoneBackdrop` ambient glow, dashed border, animated corner brackets) with zero idle allocations and automatic Dark/Light adaptation.
- `icons.rs`: Embedded 24×24 Lucide-compatible stroke SVGs tinted via `iced::widget::svg::Style`, spin helper (`svg_icon_spin`), and cached `app_logo_el` PNG handle.
- `button.rs` / `picklist.rs`: Hairline slate controls with hover elevation (`card_button`, `ghost_button`, `p_button`, `s_button`, `d_button`, `link_button`).
- **Idle-Zero Animation Clock:** `Impactor::subscription()` runs `anim_tick_subscription()` (~30 fps) only during active transitions, refreshes, icon fetches, downloads, package imports, or running installs — dropping to `0` wakeups when idle.

## Auth & Signing Pipeline (`crates/ktool_core/`, `crates/ktool_utils/`)

- **Apple ID Primary Flow:** Onboarding and sign-in prioritize Apple ID + 2FA while keeping offline `.p12`, App Store Connect `.p8`, Ad-Hoc, and Direct Install cleanly optional.
- **SRP Handshake (`auth/account/login.rs`):** Supports both `s2k` and `s2k_fo` GrandSlam password key derivation and normalizes email inputs (`trim().to_lowercase()`).
- **Structured Login Diagnostics (`apps/ktool/src/screen/login_error.rs`):** Classifies `-20970` as `AccountRejectedOnInit` before generic wrong-password checks, offering a direct **Reset Anisette** action and `account.apple.com` link.
- **Pure-Rust Live OCSP (`utils/ocsp.rs`):** Performs RFC 6960 revocation checks against Apple's responder using pure Rust (zero external `openssl` binary calls). Both GUI and `ktool-cli sign` share the same certificate checks, leaf selection, `keychain-access-groups` ordering, wildcard entitlement expansion, stale `_CodeSignature` removal, and unmatched extension stripping.

## Apps Store & Icon Pipeline (`apps/ktool/src/sources.rs`, `icon_cache.rs`)

- **Shared Tokio Runtime:** `icon_cache.rs` uses a lazy multi-thread Tokio runtime so icon fetches never panic outside an ambient reactor; `app_store.rs` routes fetches through `subscriptions::run_in_background`.
- **Schema Normalization:** Parses AltStore/SideStore/Feather/KSign feeds plus flat schemas (`bundleID`/`bundleIdentifier`, `downloadURL`/`down`, `iconURL`/`icon`, `versionDate`/`fullDate`, `META.repoName`, `ipawebsite`, integer/string `size`, JSON `null` `versions`/`screenshotURLs`). Enforces HTTPS-only feeds, icons, and downloads (`32 MiB` feed limit).
- **Deduplication:** Seeds flat entries' initial version before merging duplicates by `bundleIdentifier`, keeping versions sorted newest-first and backfilling missing metadata.
- **Icon Cache:** Bounded-concurrency fetch, PNG/JPEG/WebP decode via `image` 0.25, square-crop + 96×96 resize + SDF antialiased rounded-square alpha mask, stored in `~/.cache/kTool/icons/<sha256>.png` with monogram fallback.

## Release & CI Pipeline (`MasterFlow`)

- Strictly manual `workflow_dispatch` trigger with inputs: `mode`, `bump_version`, `version`, `commit_version_bump`, `prerelease`, `draft`, and `macos_runner`.
- **CI Mode (`mode=ci`):** Runs `verify-core` (Linux), `verify-windows`, `verify-nsis-stub`, and `verify-macos` (`macos-15`) with automatic `verify-macos-fallback` (`macos-15-intel`) when runner acquisition fails.
- **Release Mode (`mode=release`):** `build-macos` uses a 3-tier runner pool fallback (`macos-15` → `macos-26` → `macos-15-intel`) driven by `runner_acquired` outputs so arm64 queue timeouts never block a release.
- **Publishing (`publish-release`):** Extracts the matching `## vX.Y.Z` section from `CHANGELOG.md` for GitHub Release notes, links all 31 assets (installers, portables, archives, `ktool-cli`, `SHA256SUMS.txt`), attests SLSA build provenance, commits `Cargo.toml`/`Cargo.lock` non-fatally to `main`, and creates tags via the GitHub Releases API (`target_commitish`).

## Compatibility & Migration

- **Config Directory:** `~/.config/kTool` (Linux/macOS) or `%APPDATA%\kTool` (Windows). One-time non-destructive copy from `~/.config/AetherSign` or `~/.config/PlumeImpactor` on first launch.
- **OS Keyring:** Preserves `SERVICE = "AetherSign"` in `crates/ktool_core/src/secrets.rs` so existing saved `.p12` passwords, API keys, and tokens remain readable across upgrades.
- **Environment Variable:** Reads `KTOOL_ANISETTE_URL` with fallback to `AETHERSIGN_ANISETTE_URL`.
