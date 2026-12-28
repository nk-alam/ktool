# Contributing to kTool

Thank you for helping improve **kTool (IPA Installer)**! Pull requests, bug reports, translations, and documentation fixes are welcome.

## Development Setup

1. Install the latest stable [Rust toolchain](https://rustup.rs/) (`edition = "2024"`).
2. On Linux (Debian/Ubuntu), install the native GUI and keyring libraries:
   ```bash
   sudo apt-get update
   sudo apt-get install -y libglib2.0-dev libsecret-1-dev libgtk-3-dev libpng-dev libjpeg-dev \
     libgl1-mesa-dev libglu1-mesa-dev libxkbcommon-dev libexpat1-dev libtiff-dev libxdo-dev \
     libappindicator3-dev
   ```

## Repository Structure

| Path | Responsibility |
| --- | --- |
| `apps/ktool` | Desktop GUI (`iced` 0.14, `wgpu`, Lucide vector SVGs) |
| `apps/ktool-cli` | Headless CLI (`clap`) |
| `crates/ktool_core` | Apple SRP auth, 2FA, ASC API, CSR/`.p12`/`.mobileprovision`, pure-Rust OCSP (`ocsp.rs`), Mach-O, OS keyring |
| `crates/ktool_store` | Persistent JSON store, credential metadata, dynamic Apps Store source configs |
| `crates/ktool_utils` | IPA extraction, bundle editing, tweak injection, signing orchestration, `idevice` |
| `crates/ktool_gestalt` | macOS-only MobileGestalt wrapper |
| `3rdparty/` | Vendored forks (`apple-codesign-0.29.0`, `omnisette`, `decompress`) |
| `locales/` | 15 `rust-i18n` translation TOML files |

## Checks Before Submitting a PR

```bash
cargo check --bins --workspace --locked
cargo test --workspace --exclude omnisette --exclude ktool_gestalt --locked
```

Please verify:
- **Zero compiler warnings** on modified crates.
- **WCAG AA contrast** (`>= 4.5:1`) if you modify theme colors (`apps/ktool/src/appearance/mod.rs` tests both Light and Dark palettes automatically).
- **HTTPS-only** official/open-source feeds when touching default Apps Store sources (no pirated or cracked repositories).
- **Never commit secrets**, Apple IDs, `.p12`/`.p8`/`.mobileprovision` files, or personal data.
- Preserve existing MIT copyright headers and do not break non-destructive config migration (`~/.config/AetherSign` / `~/.config/PlumeImpactor` → `~/.config/kTool`).

## Ways to Contribute

- **Good first issues:** Browse [`good first issue`](https://github.com/nk-alam/ktool/labels/good%20first%20issue) and [`help wanted`](https://github.com/nk-alam/ktool/labels/help%20wanted).
- **Translations:** Update or add TOML files under `locales/` (using `locales/en.toml` as the source of truth).
- **Packaging:** Help bring kTool to Homebrew Cask, Flathub, WinGet, Scoop, and AUR.
- **Discussions:** Ask questions or propose features in [GitHub Discussions](https://github.com/nk-alam/ktool/discussions).
- **Credits:** Contributors are recognized in [`CONTRIBUTORS.md`](../CONTRIBUTORS.md).

## Opening Issues

Use the issue templates under `.github/ISSUE_TEMPLATE/` and include:
- OS and architecture (Linux x86_64/arm64, macOS arm64, Windows x64/x86/arm64)
- kTool version and signing method used (`.p12`, `.p8`, Apple ID, Ad-Hoc, Direct)
- Exact error code (e.g., `0xe8008015`, `0xe8008018`) with any personal info redacted
