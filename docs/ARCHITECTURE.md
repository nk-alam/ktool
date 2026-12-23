# kTool Architecture

## Workspace Layout

```text
.
├── apps/
│   ├── ktool/             # Desktop GUI (iced 0.14 + wgpu + Lucide vector SVGs)
│   └── ktool-cli/         # Headless CLI (clap)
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
├── package/
│   ├── linux/             # io.github.nkalam.kTool.desktop + hicolor PNG icons (16–512)
│   ├── macos/             # kTool.app bundle template + Info.plist
│   └── windows/           # NSIS installer script, icons, and silent test script
└── .github/workflows/     # CI (Linux/Windows/macOS), Linux AppImage, Release, Metainfo
```

## UI & Animation System (`apps/ktool/src/appearance/`)

- `mod.rs`: Theme palette tokens (`AppTheme::Dark` / `AppTheme::Light` / `ThemePreference`), WCAG AA contrast helpers (`primary_text`, `danger_text`, `muted_text`), responsive `LayoutMode` breakpoints (`Compact` < 900px, `Regular` 900–1239px, `Wide` ≥ 1240px), easing curves (`ease_out_cubic`, `pulse_alpha`).
- `icons.rs`: Embedded 24×24 Lucide-compatible stroke SVGs dynamically tinted via `iced::widget::svg::Style`, rotation support (`svg_icon_spin`), and cached `app_logo_el` PNG handle.
- `button.rs` / `picklist.rs`: Hairline slate controls with hover elevation (`card_button`, `ghost_button`, `p_button`, `s_button`, `d_button`, `link_button`).
- **Idle-Zero Animation Clock:** `Impactor::subscription()` only runs `anim_tick_subscription()` (~30fps) during active screen transitions, repository refreshes, package imports, or running installs — returning to `0` wakeups when idle.

## Compatibility & Migration

- **Config Directory:** `~/.config/kTool` (Linux/macOS) or `%APPDATA%\kTool` (Windows). Automatically performs a one-time non-destructive copy from `~/.config/AetherSign` or `~/.config/PlumeImpactor` on first launch.
- **OS Keyring:** Preserves `SERVICE = "AetherSign"` in `crates/ktool_core/src/secrets.rs` so existing saved `.p12` passwords, API keys, and tokens stay readable across upgrades.
- **Environment Variable:** Reads `KTOOL_ANISETTE_URL` with fallback to `AETHERSIGN_ANISETTE_URL`.
