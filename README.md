<div align="center">
  <img src="package/linux/icons/hicolor/128x128/apps/io.github.nkalam.kTool.png" width="104" alt="kTool — Open-Source iOS IPA Installer and Sideloader Logo" />
  <h1>kTool — IPA Installer</h1>
  <p><strong>Free, open-source cross-platform iOS IPA signer, sideloader, and dynamic Apps Store for Linux, macOS, and Windows.</strong></p>
  <p>Install iOS <code>.ipa</code> and <code>.tipa</code> apps with <strong>no mandatory Apple ID login</strong> using offline <code>.p12</code> certificates, App Store Connect API (<code>.p8</code>), built-in CSR / <code>.p12</code> key creation, Ad-Hoc signing, direct install, or optional Apple ID with 2FA and 7-day auto-refresh.</p>

  <p>
    <a href="https://github.com/nk-alam/ktool/actions/workflows/master.yml"><img src="https://img.shields.io/github/actions/workflow/status/nk-alam/ktool/master.yml?branch=main&style=flat-square&label=MasterFlow" alt="MasterFlow CI status" /></a>
    <a href="https://github.com/nk-alam/ktool/releases"><img src="https://img.shields.io/github/v/release/nk-alam/ktool?style=flat-square&color=2563eb&include_prereleases" alt="Latest release" /></a>
    <a href="https://github.com/nk-alam/ktool/stargazers"><img src="https://img.shields.io/github/stars/nk-alam/ktool?style=flat-square&color=f59e0b" alt="GitHub stars" /></a>
    <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-10b981?style=flat-square" alt="MIT License" /></a>
    <img src="https://img.shields.io/badge/platform-Linux%20%7C%20macOS%20%7C%20Windows-0f172a?style=flat-square" alt="Supported platforms: Linux, macOS, Windows" />
    <img src="https://img.shields.io/badge/built%20with-Rust%20%2B%20iced%200.14-2563eb?style=flat-square" alt="Built with Rust and iced" />
  </p>

  <p>
    <a href="#features">Features</a> ·
    <a href="#signing-methods">Signing Methods</a> ·
    <a href="#dynamic-apps-store">Apps Store</a> ·
    <a href="#installation">Installation</a> ·
    <a href="#build-from-source">Build</a> ·
    <a href="#cli-usage-ktool-cli">CLI</a> ·
    <a href="#faq">FAQ</a>
  </p>
</div>

---

## Why kTool?

**kTool (IPA Installer)** is a fast, modern, native Rust desktop app and CLI tool for **iOS app signing and sideloading** on Linux, macOS, and Windows — built as a clean, privacy-respecting alternative to Sideloadly, AltServer, SideStore, KSign, ESign, and Feather.

Unlike legacy sideloaders that force Apple ID passwords on launch, kTool lets you **choose the signing workflow that fits your device and certificate** — with responsive Dark, Light, and System themes verified for WCAG AA contrast, crisp vector SVG icons, smooth transition animations, and zero background telemetry.

## Features

- **No Mandatory Apple ID Login** — Launch straight into installing, browsing, or configuring certificates without entering an Apple password.
- **Every Modern iOS Signing Method** — Offline `.p12` + `.mobileprovision`, App Store Connect API (`.p8`), built-in pure-Rust CSR & `.p12` generator, Ad-Hoc signing, Direct / No-Modify install, and optional Apple ID (Free 7-day or Paid Developer).
- **Dynamic Apps Store (AltStore / SideStore / KSign Repos)** — Browse, search, filter by source or category, pick versions, and download `.ipa` files directly from multiple configurable HTTPS JSON repositories.
- **Manage Sources Live Inside Settings** — Add, edit, upgrade URLs, enable/disable, probe latency, delete, or restore official default repositories with zero restarts.
- **Real-Time Browser Loopback Sign-In** — Local `127.0.0.1` HTTP + SSE session with CSRF protection for live `.p8`, `.p12`, and Apple ID sign-in flows.
- **Built-In Signing Key / CSR & `.p12` Builder** — Pure-Rust RSA-2048 key + PKCS#10 `.certSigningRequest` generator and `.cer` + `.key` → `.p12` packager (no macOS or OpenSSL CLI required).
- **Export Re-Signed `.ipa`** — Export signed packages alongside any signing mode for backup or offline distribution.
- **5-Tab Settings Redesign** — Cleanly organized across **General** (System/Dark/Light theme cards, startup launch, language, shortcuts), **Signing & Certs**, **Sources**, **Troubleshooting** (Anisette v3 failover & latency test), and **About**.
- **Responsive & Animated Native UI** — Adaptive 1/2/3-column catalog grid (`780×540` up to ultrawide/4K), Lucide vector SVG icons, pulsing live device indicators, rotating refresh spinners, and smooth ease-out screen transitions with zero idle CPU overhead.
- **App & Device Management** — Batch install queues across multiple devices, bundle ID / display name / entitlement editing, `.dylib` tweak injection, pairing file installation, refresh history tracking, and live device console logs.
- **Headless CLI (`ktool-cli`)** — Scriptable IPA signing and account automation for CI/CD and power users.
- **15 Languages** — Localized via `rust-i18n`.

## Signing Methods

| Method | Apple ID Required? | 2FA / Anisette? | Best For |
| --- | :---: | :---: | --- |
| **Offline Certificate (`.p12` + `.mobileprovision`)** | No | No | Personal, Ad-Hoc, Development, or Enterprise/In-House certs (KSign / ESign / Feather style) |
| **App Store Connect API (`.p8` + Key ID + Issuer ID)** | No | No | Paid Apple Developer teams (ES256 JWT REST API) |
| **CSR & `.p12` Builder** | No | No | Generate RSA-2048 `.key` + `.certSigningRequest` inside kTool, then bundle Apple's `.cer` into a `.p12` |
| **Ad-Hoc Sign** | No | No | TrollStore, CoreTrust, jailbroken iOS, or AppSync Unified |
| **No Modify / Direct Install** | No | No | Installing already-signed `.ipa` files directly over USB or Wi-Fi |
| **Apple ID (Free 7-day / Paid)** | Yes (Optional) | Yes | Standard sideloading with SMS / Voice / Trusted Device 2FA, Anisette v3 failover, and 7-day auto-refresh |

> **Important Note on iOS Signatures:** Stock (unmodified) iOS devices only execute apps signed with a certificate issued by **Apple Root CA** and paired with a matching non-revoked `.mobileprovision` profile. Pure self-signed keystores work only on TrollStore / jailbroken devices. When installing with a certificate or ASC key, kTool automatically installs the `.mobileprovision` profile via `misagent` before uploading the `.ipa`.

## Dynamic Apps Store

kTool ships with **4 live-verified, high-count, open-source & emulator HTTPS JSON** repositories (~123 entries — **100% with real app icons and descriptions**, deduplicated across repos with an App Details modal; fully editable, toggleable, or removable inside **Settings → Sources**):

| Source | Apps | Feed URL |
| --- | :---: | --- |
| **Kevin's Sideload Source** | 54 | `https://raw.githubusercontent.com/KB01111/Sideload-Sources/main/source.json` |
| **Quantum Source** | 38 | `https://quarksources.github.io/quantumsource.json` |
| **SideStore Team Picks** | 23 | `https://community-apps.sidestore.io/sidecommunity.json` |
| **AltStore Complete** | 8 | `https://quarksources.github.io/altstore-complete.json` |

kTool enforces **HTTPS only**, validates AltStore/SideStore/Feather/KSign JSON schemas, verifies SHA-256 hashes when provided, caches antialiased rounded app icons locally, and never bundles pirated or cracked commercial App Store apps.

## Architecture

```mermaid
flowchart LR
  GUI["apps/ktool (iced 0.14 GUI)"] --> Core["crates/ktool_core"]
  GUI --> Utils["crates/ktool_utils"]
  GUI --> Store["crates/ktool_store"]
  CLI["apps/ktool-cli (clap CLI)"] --> Core
  CLI --> Utils
  CLI --> Store
  Store --> Core
  Store --> Utils
  Utils --> Core
  Core --> Codesign["3rdparty/apple-codesign"]
  Core --> Omnisette["3rdparty/omnisette"]
  Utils --> Decompress["3rdparty/decompress"]
```

| Path | Description |
| --- | --- |
| `apps/ktool` | Cross-platform desktop GUI (`iced` 0.14 + `wgpu` + Lucide SVG icons) |
| `apps/ktool-cli` | Headless CLI tool for signing, inspecting, and account tasks |
| `crates/ktool_core` | Apple GrandSlam SRP auth, 2FA, App Store Connect API, CSR/`.p12`/`.mobileprovision`, Mach-O & OS keyring |
| `crates/ktool_store` | Persistent config store, credential metadata, dynamic Apps Store sources, migration |
| `crates/ktool_utils` | IPA extraction, bundle tweaks, dylib injection, signing orchestration, `idevice` USB/Wi-Fi |
| `crates/ktool_gestalt` | macOS-only MobileGestalt helper for local Mac UDID lookup |
| `3rdparty/` | Vendored forks (`apple-codesign-0.29.0`, `omnisette`, `decompress`) |

See [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) for deeper technical details.

## Installation

### Prebuilt Binaries
Download the latest release for your platform from [GitHub Releases](https://github.com/nk-alam/ktool/releases):

| Platform | Packages | Notes |
| --- | --- | --- |
| **Linux (`x86_64` / `aarch64`)** | `.deb` (Debian/Ubuntu), `.rpm` (Fedora/RHEL), `.pkg.tar.zst` (Arch), `.appimage`, `.tar.gz` | Includes `ktool` GUI + `ktool-cli` + desktop entry & icons; enable `usbmuxd` for USB |
| **macOS (`arm64` Apple Silicon & `x86_64` Intel)** | `.dmg`, `.zip`, `ktool-cli-*.tar.gz` | Drag **kTool.app** to **Applications**; right-click → **Open** on first launch if ad-hoc signed |
| **Windows (`x86_64` / `x86` / `arm64`)** | `-setup.exe` (NSIS installer), `-portable.exe`, `.zip`, `ktool-cli-*.exe` | Optional PATH & `.ipa`/`.tipa` association |
| **Verification** | `SHA256SUMS.txt` + SLSA build provenance | Every release is checksummed & attested in GitHub Actions |

#### Quick Install (Linux Packages)
```bash
sudo apt install ./kTool_2.0.0_amd64.deb       # Debian / Ubuntu / Pop!_OS / Mint
sudo dnf install ./ktool-2.0.0-1.x86_64.rpm    # Fedora / RHEL / openSUSE
sudo pacman -U ./ktool-2.0.0-1-x86_64.pkg.tar.zst  # Arch / Manjaro / EndeavourOS
```

### Linux USB Prerequisites
On Debian/Ubuntu/Fedora/Arch, ensure `usbmuxd` is installed and running so iPhones/iPads appear over USB:

```bash
sudo systemctl enable --now usbmuxd
```

## Build from Source

### Prerequisites
- Rust stable toolchain (`edition = "2024"`)
- **Linux system libraries (Debian/Ubuntu):**
  ```bash
  sudo apt-get update
  sudo apt-get install -y libglib2.0-dev libsecret-1-dev libgtk-3-dev libpng-dev libjpeg-dev \
    libgl1-mesa-dev libglu1-mesa-dev libxkbcommon-dev libexpat1-dev libtiff-dev libxdo-dev \
    libappindicator3-dev
  ```

### Compile, Test & Run

```bash
git clone https://github.com/nk-alam/ktool.git
cd ktool

# Run unit tests (omnisette needs Apple libs/network; ktool_gestalt is macOS-only)
cargo test --workspace --exclude omnisette --exclude ktool_gestalt

# Build optimized release binaries
cargo build --bins --workspace --release

# Launch GUI or CLI
./target/release/ktool
./target/release/ktool-cli --help
```

### Packaging Targets
```bash
make linux PROFILE=release APPIMAGE=1   # Linux AppImage
make macos PROFILE=release BUNDLE=1     # macOS .app bundle
make windows PROFILE=release NSIS=1     # Windows portable + NSIS installer
```

## CLI Usage (`ktool-cli`)

`ktool-cli` provides scriptable IPA signing directly from your terminal or CI pipeline:

```bash
ktool-cli --help
```

## Keyboard Shortcuts

| Action | Shortcut |
| --- | --- |
| Install screen | `Ctrl / Cmd + 1` |
| Apps Store | `Ctrl / Cmd + 2` |
| My Apps | `Ctrl / Cmd + 3` |
| Device Tools | `Ctrl / Cmd + 4` |
| Settings | `Ctrl / Cmd + 5` or `Ctrl / Cmd + ,` |
| Import `.ipa` / `.tipa` | `Ctrl / Cmd + O` |

## Troubleshooting

- **`0xe8008015` (Provisioning profile not found):** Make sure the `.p12` certificate is included inside the `.mobileprovision` file, and enable **Remove App Extensions** if using a single-app explicit profile on an `.ipa` with widgets/plugins.
- **`0xe8008018` (Signing certificate rejected or revoked):** Shared public Enterprise certificates can be blacklisted by Apple's device/PPQ check even when global OCSP returns `good`. Verify **Automatic Date & Time** is enabled on both your iPhone and computer, or switch to a personal `.p12`, App Store Connect `.p8`, or Apple ID.
- **Apple ID / Anisette errors:** Open **Settings → Troubleshooting** to test or switch Anisette v3 servers and reset ADI data.
- **Existing Config Migration:** kTool automatically and non-destructively migrates prior `~/.config/AetherSign` and `~/.config/PlumeImpactor` configs into `~/.config/kTool` on first launch while preserving OS keyring access.

## FAQ

<details>
<summary><strong>Does kTool require an Apple ID to install IPAs?</strong></summary>
No. You can sign and install IPAs with offline <code>.p12</code> + <code>.mobileprovision</code> certificates, an App Store Connect <code>.p8</code> API key, Ad-Hoc signing (TrollStore/jailbreak), or direct install for pre-signed IPAs. Apple ID login is completely optional.
</details>

<details>
<summary><strong>Where are my passwords, tokens, and certificates stored?</strong></summary>
Sensitive secrets (certificate passwords, API private keys, session tokens) are stored in your OS keyring (Secret Service on Linux, Keychain on macOS, Credential Manager on Windows). Configuration metadata and dynamic Apps Store sources live in <code>~/.config/kTool/accounts.json</code> (or <code>%APPDATA%\kTool\</code> on Windows). See <a href="SECURITY.md">SECURITY.md</a>.
</details>

<details>
<summary><strong>Can I add custom AltStore / SideStore / KSign JSON sources?</strong></summary>
Yes. Go to <strong>Settings → Sources</strong> to add any HTTPS JSON repository URL, edit names/URLs inline, test latency, toggle sources on/off, or restore official defaults anytime.
</details>

<details>
<summary><strong>Is kTool free and open source?</strong></summary>
Yes. kTool is released under the <a href="LICENSE">MIT License</a>. Contributions, bug reports, and feature requests are welcome — see <a href=".github/CONTRIBUTING.md">CONTRIBUTING.md</a>.
</details>

## Security & Privacy

Read [SECURITY.md](SECURITY.md) for details on credential storage, loopback browser auth CSRF protection, and reporting security vulnerabilities.

## Credits & License

kTool builds on the shoulders of awesome open-source work:
- Original upstream foundation: [Samara M](https://github.com/khcrysalis) (`LICENSE`: `Copyright 2025 Samara M`, MIT)
- iOS communication stack: [`idevice`](https://github.com/jkcoxson/idevice)
- Code signing & Anisette: `apple-codesign`, `omnisette`, `rcgen`, `p12-keystore`
- UI & Icons: [`iced`](https://iced.rs) and [Lucide Icons](https://lucide.dev) (ISC/MIT geometry)
- Community source specifications: [AltStore](https://altstore.io), [SideStore](https://sidestore.io)

Maintained by [Nk Alam](https://github.com/nk-alam) · Licensed under the [MIT License](LICENSE).
