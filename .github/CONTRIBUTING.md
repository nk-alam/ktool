# Contributing to kTool

Thank you for helping build **kTool (IPA Installer)** — an open-source, cross-platform iOS IPA installer and signer written in Rust. Every thoughtful contribution matters, from fixing a typo to improving signing compatibility across platforms.

> **Quick links:** [Ways to Contribute](#ways-to-contribute) · [Development Setup](#development-setup) · [Workspace Map](#workspace-map) · [Quality Checks](#quality-checks) · [PR & Commit Guide](#pr--commit-guide) · [Releases](#releases) · [Reporting Issues](#reporting-issues)

---

## Ways to Contribute

| Area | Where to Start |
| --- | --- |
| **Bug Fixes & Features** | Pick an issue labeled [`good first issue`](https://github.com/nk-alam/ktool/labels/good%20first%20issue) or [`help wanted`](https://github.com/nk-alam/ktool/labels/help%20wanted) |
| **Translations (15 locales)** | Update or add TOML files in `locales/` using `locales/en.toml` as the source of truth |
| **Community Packaging** | Help bring kTool to Homebrew Cask, Flathub, WinGet, Scoop, or AUR |
| **Docs & Screenshots** | Improve `README.md`, `docs/ARCHITECTURE.md`, or add Light-mode / Store / Settings captures |
| **Cross-OS & Auth Testing** | Verify Apple ID SRP, Anisette v3 servers, and USB/Wi-Fi installs across regions and OSes |
| **Ideas & Questions** | Start a thread in [GitHub Discussions](https://github.com/nk-alam/ktool/discussions) |

Please read our [Code of Conduct](../CODE_OF_CONDUCT.md) and [Security Policy](../SECURITY.md) before participating.

---

## Development Setup

Install the latest stable [Rust toolchain](https://rustup.rs/) (workspace uses **`edition = "2024"`**).

| OS | Native Dependencies |
| --- | --- |
| **Linux (Debian / Ubuntu)** | `sudo apt-get update && sudo apt-get install -y libglib2.0-dev libsecret-1-dev libgtk-3-dev libpng-dev libjpeg-dev libgl1-mesa-dev libglu1-mesa-dev libxkbcommon-dev libexpat1-dev libtiff-dev libxdo-dev libappindicator3-dev` |
| **macOS** | Xcode Command Line Tools (`xcode-select --install`) and Homebrew (`brew install create-dmg` for DMG packaging) |
| **Windows** | Visual Studio Build Tools (C++ workload / MSVC) and optional NSIS for installer builds |

```bash
git clone https://github.com/nk-alam/ktool.git
cd ktool
cargo run --bin ktool
```

For USB device detection on Linux, ensure `usbmuxd` is active: `sudo systemctl enable --now usbmuxd`.

---

## Workspace Map

| Path | Responsibility |
| --- | --- |
| `apps/ktool` | Desktop GUI (`iced` 0.14, `wgpu`, Lucide vector SVGs, `canvas_widgets.rs`) |
| `apps/ktool-cli` | Headless CLI (`clap` 4.5) with GUI-parity signing and device commands |
| `crates/ktool_core` | Apple SRP auth (`s2k`/`s2k_fo`), 2FA, ASC `.p8` API, CSR/`.p12`/`.mobileprovision`, pure-Rust OCSP (`ocsp.rs`), Mach-O, OS keyring |
| `crates/ktool_store` | Persistent JSON store, credential metadata, dynamic Apps Store source configs |
| `crates/ktool_utils` | IPA extraction, bundle editing, tweak injection, signing orchestration, `idevice` transport |
| `crates/ktool_gestalt` | macOS-only MobileGestalt helper |
| `3rdparty/` | Vendored forks (`apple-codesign-0.29.0`, `omnisette`, `decompress`) |
| `locales/` | 15 `rust-i18n` translation TOML files |
| `package/` | Linux (`.deb`/`.rpm`/`.pkg.tar.zst`/`.appimage`), macOS (`.dmg`/`.zip`), Windows (NSIS) packaging |
| `docs/` | `ARCHITECTURE.md`, version-free animated SVGs, and live desktop screenshots |

See [`docs/ARCHITECTURE.md`](../docs/ARCHITECTURE.md) for pipeline and UI internals.

---

## Quality Checks

Run these checks before opening a pull request:

```bash
cargo check --bins --workspace --locked
cargo test --workspace --exclude omnisette --exclude ktool_gestalt --locked
```

Review checklist:
- **Zero new compiler warnings** on modified crates.
- **WCAG AA contrast (`>= 4.5:1`)** when changing colors — palette tests in `apps/ktool/src/appearance/mod.rs` validate both Light and Dark themes.
- **HTTPS-only legal sources** when touching default Apps Store feeds (no pirated or cracked app repositories).
- **No secrets or personal data** — never commit Apple IDs, passwords, `.p12`/`.p8`/`.mobileprovision` files, or UDIDs.
- **Preserve attribution & migration** — keep existing MIT copyright headers (`LICENSE`) and non-destructive migration (`~/.config/AetherSign` / `~/.config/PlumeImpactor` → `~/.config/kTool`).
- **Keep SVG/banner assets version-free** under `docs/assets/` so releases stay evergreen.

---

## PR & Commit Guide

1. Fork the repo and create a focused branch (`fix/srp-trim-email`, `feat/new-locale-pt`, `docs/arch-refresh`).
2. Follow [Conventional Commits](https://www.conventionalcommits.org/): `fix(auth): ...`, `feat(ui): ...`, `docs: ...`, `fix(ci): ...`.
3. Open a PR using [`.github/PULL_REQUEST_TEMPLATE.md`](PULL_REQUEST_TEMPLATE.md), attach screenshots for visible UI changes, and update `CHANGELOG.md` / docs when behavior or CLI flags change.

---

## Releases

Builds and releases run strictly manually via [`.github/workflows/master.yml`](workflows/master.yml) (**MasterFlow**, `workflow_dispatch`):

- Modes: `release` (all-OS packages + GitHub Release), `linux` (tests + Linux packages), `ci` (Linux/Windows/macOS tests + NSIS smoke check).
- Version bumping is handled by `.github/scripts/set-version.py` (`patch`, `minor`, `major`, `none`, or explicit `version` override).
- Release notes are extracted automatically from the matching `## vX.Y.Z` heading in [`CHANGELOG.md`](../CHANGELOG.md) — always keep `CHANGELOG.md` updated before triggering a release.

---

## Reporting Issues

Use the templates in `.github/ISSUE_TEMPLATE/` and include:
- OS and architecture (Linux `x86_64`/`aarch64`, macOS `arm64`/`x86_64`, Windows `x64`/`arm64`/`x86`)
- kTool version and signing method (Apple ID, `.p12`, `.p8`, Ad-Hoc, Direct)
- Exact error code (e.g., `-20970`, `0xe8008015`, `0xe8008018`) with any personal info redacted

---

## Recognition

All meaningful contributors — code, bug reports, translations, packaging, docs, and cross-OS testing — are credited in [`CONTRIBUTORS.md`](../CONTRIBUTORS.md).
