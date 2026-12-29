<div align="center">

  <a href="https://github.com/nk-alam/ktool/releases/latest">
    <img src="docs/assets/hero-banner.svg" width="100%" alt="kTool — Open-Source Cross-Platform iOS IPA Installer, Signer &amp; Dynamic Apps Store" />
  </a>

  <p>
    <a href="https://github.com/nk-alam/ktool/releases/latest"><img src="https://img.shields.io/github/v/release/nk-alam/ktool?style=for-the-badge&color=2563eb&labelColor=0f172a&label=RELEASE" alt="Latest Release" /></a>
    <a href="https://github.com/nk-alam/ktool/releases"><img src="https://img.shields.io/github/downloads/nk-alam/ktool/total?style=for-the-badge&color=0ea5e9&labelColor=0f172a&label=DOWNLOADS" alt="Downloads" /></a>
    <a href="https://github.com/nk-alam/ktool/actions/workflows/master.yml"><img src="https://img.shields.io/github/actions/workflow/status/nk-alam/ktool/master.yml?style=for-the-badge&labelColor=0f172a&label=BUILD" alt="Build Status" /></a>
    <a href="LICENSE"><img src="https://img.shields.io/badge/LICENSE-MIT-10b981?style=for-the-badge&labelColor=0f172a" alt="MIT License" /></a>
    <a href="https://github.com/nk-alam/ktool/labels/good%20first%20issue"><img src="https://img.shields.io/badge/PRs-WELCOME-8b5cf6?style=for-the-badge&labelColor=0f172a" alt="PRs Welcome" /></a>
    <a href="https://github.com/nk-alam/ktool/stargazers"><img src="https://img.shields.io/github/stars/nk-alam/ktool?style=for-the-badge&color=f59e0b&labelColor=0f172a&label=STARS" alt="GitHub Stars" /></a>
  </p>

  <p>
    <a href="#download"><strong>Download</strong></a> ·
    <a href="#features"><strong>Features</strong></a> ·
    <a href="#signing-methods"><strong>Signing</strong></a> ·
    <a href="#comparison"><strong>Compare</strong></a> ·
    <a href="#apps-store"><strong>Apps Store</strong></a> ·
    <a href="#cli"><strong>CLI</strong></a> ·
    <a href="#build-from-source"><strong>Build</strong></a> ·
    <a href="#faq"><strong>FAQ</strong></a>
  </p>

  <p><strong>kTool</strong> is a free, open-source <strong>iOS IPA installer</strong>, <strong>IPA signer</strong>, and <strong>sideloading tool</strong> for <strong>Linux, macOS, and Windows</strong> — built natively in Rust + <code>iced</code> with Apple ID first and optional offline certificate signing.</p>

</div>

<img src="docs/assets/divider.svg" width="100%" alt="" />

## Preview

<div align="center">
  <img src="docs/screenshots/ktool-install-dark.png" width="86%" alt="kTool desktop app — Install screen on Linux with dark theme and Lucide SVG icons" />
  <br />
  <sub><em>kTool running natively on Linux — zero Electron, native GPU rendering, Dark / Light / System themes.</em></sub>
</div>

<img src="docs/assets/divider.svg" width="100%" alt="" />

## How It Works

<div align="center">
  <img src="docs/assets/signing-flow.svg" width="100%" alt="kTool four-step iOS IPA signing and installation pipeline" />
</div>

## Features

| Area | Highlights |
| --- | --- |
| **Flexible Signing** | **Apple ID + 2FA** (primary), optional offline `.p12` + `.mobileprovision` with **pure-Rust live Apple OCSP revocation checking**, App Store Connect `.p8` API (ES256 JWT), RSA-2048 CSR & `.p12` builder, Ad-Hoc (TrollStore / jailbreak), Direct Install, and re-signed `.ipa` export |
| **Dynamic Apps Store** | AltStore / SideStore / Feather / KSign-compatible HTTPS JSON feeds, local rounded icon cache (PNG/JPEG/WebP), App Details modal, version picker, search, filters, loading spinners, and live source management in **Settings → Sources** |
| **Device & Tweak Tools** | Bundle ID / name / version / entitlement patching, `.deb` / `.dylib` / `.framework` / `.bundle` / `.appex` injection, automatic `misagent` profile install, batch multi-device queues, pairing files, live console logs, and iOS error diagnostics (`0xe8008015`–`0xe8008021`) |
| **Native Experience** | Responsive 1/2/3-column layout, WCAG AA Dark / Light / System themes, Lucide vector SVGs, idle-zero ~30 fps animation clock, loopback browser sign-in (`127.0.0.1` HTTP + SSE + CSRF), `ktool-cli`, and 15 languages (`rust-i18n`) |

## Signing Methods

| Method | Apple ID | Anisette / 2FA | Best For |
| --- | :---: | :---: | --- |
| **Apple ID (Free 7-day / Paid)** | **Primary** | Yes | Standard sideloading with redesigned 2FA, Anisette v3 failover & refresh tracking |
| **Offline `.p12` + `.mobileprovision`** | Optional | No | Dev, Ad-Hoc, or Enterprise certs with live OCSP check & automatic extension cleanup |
| **App Store Connect API (`.p8`)** | Optional | No | Paid Apple Developer teams |
| **Built-in CSR & `.p12` Builder** | Optional | No | Generating RSA-2048 keys & packing `.cer` → `.p12` without a Mac |
| **Ad-Hoc Sign** | Optional | No | TrollStore, CoreTrust, jailbroken iOS, AppSync Unified |
| **Direct / No-Modify Install** | Optional | No | Already-signed `.ipa` / `.tipa` files over USB or Wi-Fi |

> Stock iOS requires a certificate issued by **Apple Root CA** with a matching, non-revoked `.mobileprovision` profile. Self-signed keys only work on TrollStore or jailbroken devices.

## Comparison

A modern open-source desktop alternative to **Sideloadly**, **AltServer**, **SideStore**, **KSign**, **ESign**, and **Feather**:

| Capability | kTool | Sideloadly | AltServer | KSign / ESign / Feather |
| --- | :---: | :---: | :---: | :---: |
| Open Source (MIT) | ✅ | ❌ | ✅ | Varies |
| Linux + macOS + Windows | ✅ | macOS / Win | macOS / Win | iOS only |
| No Forced Apple ID Login | ✅ | ❌ | ❌ | ✅ |
| `.p12` / `.p8` / CSR Builder | ✅ | Partial | ❌ | `.p12` |
| Dynamic HTTPS Apps Store | ✅ | ❌ | ✅ | ✅ |
| Headless CLI (`ktool-cli`) | ✅ | ❌ | ❌ | ❌ |
| Zero Telemetry / OS Keyring | ✅ | ❌ | ✅ | Varies |

## Apps Store

Includes **4 verified open-source & emulator HTTPS JSON repositories** (real icons & descriptions, cross-repo deduplication, `32 MiB` feed limit, zero cracked commercial App Store apps):

| Source | Apps | URL |
| --- | :---: | --- |
| **Kevin's Sideload Source** | ~54 | `https://raw.githubusercontent.com/KB01111/Sideload-Sources/main/source.json` |
| **Quantum Source** | ~38 | `https://quarksources.github.io/quantumsource.json` |
| **SideStore Team Picks** | ~23 | `https://community-apps.sidestore.io/sidecommunity.json` |
| **AltStore Complete** | ~8 | `https://quarksources.github.io/altstore-complete.json` |

Add any custom HTTPS JSON source in **Settings → Sources**. Supports standard AltStore / SideStore / Feather / KSign schemas plus flat legacy formats (`bundleID`, `icon`, `fullDate`, `down`, `META.repoName`, `ipawebsite`, integer/string `size`, and JSON `null` fields).

<img src="docs/assets/divider.svg" width="100%" alt="" />

## Tech Stack

<div align="center">
  <img src="docs/assets/tech-stack.svg" width="100%" alt="kTool Rust 2024 tech stack and core crates" />
</div>

<details>
<summary><strong>Workspace Layout</strong></summary>

```text
ktool/
├── apps/ktool/            # Desktop GUI (iced 0.14 + wgpu 27 + Lucide SVGs)
├── apps/ktool-cli/        # Headless CLI (clap 4.5)
├── crates/ktool_core/     # SRP auth, 2FA, ASC API, CSR/.p12/profile, Mach-O, keyring
├── crates/ktool_store/    # Config store, credential refs & Apps Store sources
├── crates/ktool_utils/    # IPA extraction, tweak inject, signing, idevice transport
├── crates/ktool_gestalt/  # macOS MobileGestalt helper
├── 3rdparty/              # Vendored forks (apple-codesign 0.29, omnisette, decompress)
├── locales/               # 15 rust-i18n translation files
├── package/               # Linux (deb/rpm/arch/AppImage), macOS (dmg/zip), Windows (NSIS)
├── docs/                  # Animated SVGs, screenshots, social preview & ARCHITECTURE.md
└── .github/               # MasterFlow workflow, scripts, issue/PR templates
```

See [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) for deep technical details.
</details>

<img src="docs/assets/divider.svg" width="100%" alt="" />

## Download

Latest release: [**`kTool v2.0.3`**](https://github.com/nk-alam/ktool/releases/tag/v2.0.3) — `31` checksummed & [SLSA-attested](https://github.com/nk-alam/ktool/attestations) assets:

| Platform | Architecture | Downloads |
| --- | :---: | --- |
| **Debian / Ubuntu / Mint** | `x86_64` · `aarch64` | [`kTool_2.0.3_amd64.deb`](https://github.com/nk-alam/ktool/releases/download/v2.0.3/kTool_2.0.3_amd64.deb) · [`arm64.deb`](https://github.com/nk-alam/ktool/releases/download/v2.0.3/kTool_2.0.3_arm64.deb) |
| **Fedora / RHEL / openSUSE** | `x86_64` · `aarch64` | [`ktool-2.0.3-1.x86_64.rpm`](https://github.com/nk-alam/ktool/releases/download/v2.0.3/ktool-2.0.3-1.x86_64.rpm) · [`aarch64.rpm`](https://github.com/nk-alam/ktool/releases/download/v2.0.3/ktool-2.0.3-1.aarch64.rpm) |
| **Arch / Manjaro / EndeavourOS** | `x86_64` · `aarch64` | [`x86_64.pkg.tar.zst`](https://github.com/nk-alam/ktool/releases/download/v2.0.3/ktool-2.0.3-1-x86_64.pkg.tar.zst) · [`aarch64`](https://github.com/nk-alam/ktool/releases/download/v2.0.3/ktool-2.0.3-1-aarch64.pkg.tar.zst) |
| **Linux Universal / Portable** | `x86_64` · `aarch64` | [`x86_64.appimage`](https://github.com/nk-alam/ktool/releases/download/v2.0.3/kTool-linux-x86_64.appimage) · [`aarch64.appimage`](https://github.com/nk-alam/ktool/releases/download/v2.0.3/kTool-linux-aarch64.appimage) · [`tar.gz`](https://github.com/nk-alam/ktool/releases/download/v2.0.3/kTool-linux-x86_64.tar.gz) |
| **macOS** | `arm64` · `x86_64` | [`arm64.dmg`](https://github.com/nk-alam/ktool/releases/download/v2.0.3/kTool-macos-arm64.dmg) · [`arm64.zip`](https://github.com/nk-alam/ktool/releases/download/v2.0.3/kTool-macos-arm64.zip) · [`x86_64.dmg`](https://github.com/nk-alam/ktool/releases/download/v2.0.3/kTool-macos-x86_64.dmg) · [`x86_64.zip`](https://github.com/nk-alam/ktool/releases/download/v2.0.3/kTool-macos-x86_64.zip) |
| **Windows Installer** | `x64` · `arm64` · `x86` | [`x86_64-setup.exe`](https://github.com/nk-alam/ktool/releases/download/v2.0.3/kTool-windows-x86_64-setup.exe) · [`arm64`](https://github.com/nk-alam/ktool/releases/download/v2.0.3/kTool-windows-arm64-setup.exe) · [`x86`](https://github.com/nk-alam/ktool/releases/download/v2.0.3/kTool-windows-x86-setup.exe) |
| **Windows Portable** | `x64` · `arm64` · `x86` | [`x86_64-portable.exe`](https://github.com/nk-alam/ktool/releases/download/v2.0.3/kTool-windows-x86_64-portable.exe) · [`arm64`](https://github.com/nk-alam/ktool/releases/download/v2.0.3/kTool-windows-arm64-portable.exe) · [`x86`](https://github.com/nk-alam/ktool/releases/download/v2.0.3/kTool-windows-x86-portable.exe) |
| **CLI & Checksums** | All | [`ktool-cli-*`](https://github.com/nk-alam/ktool/releases/tag/v2.0.3) · [`SHA256SUMS.txt`](https://github.com/nk-alam/ktool/releases/download/v2.0.3/SHA256SUMS.txt) |

```bash
# Linux quick install + USB device support
sudo apt install ./kTool_2.0.3_amd64.deb             # Debian / Ubuntu
sudo dnf install ./ktool-2.0.3-1.x86_64.rpm          # Fedora / RHEL
sudo pacman -U ./ktool-2.0.3-1-x86_64.pkg.tar.zst    # Arch Linux
sudo systemctl enable --now usbmuxd                  # Required for USB detection

# Verify download integrity
sha256sum -c SHA256SUMS.txt --ignore-missing
```

> **macOS first launch (ad-hoc signed):** Right-click **`kTool.app`** → **Open** (or allow in **System Settings → Privacy & Security**).

## CLI

```bash
# Offline .p12 + .mobileprovision signing (no Apple ID required)
ktool-cli sign --package app.ipa --p12 cert.p12 --p12-password "secret" \
  --provision profile.mobileprovision --tweaks tweak.dylib --output signed.ipa

# App Store Connect API (.p8) signing & install
ktool-cli sign --package app.ipa --asc-key AuthKey.p8 \
  --asc-key-id KEYID --asc-issuer-id UUID --register-and-install --udid UDID

# Mach-O inspection & patching · Device install · Optional Apple ID management
ktool-cli mach-o --list-dylibs MyApp
ktool-cli device --udid UDID --install signed.ipa
ktool-cli account list
```

## Build from Source

```bash
# Linux build deps (Debian/Ubuntu)
sudo apt-get install -y libglib2.0-dev libsecret-1-dev libgtk-3-dev libpng-dev libjpeg-dev \
  libgl1-mesa-dev libglu1-mesa-dev libxkbcommon-dev libexpat1-dev libtiff-dev libxdo-dev \
  libappindicator3-dev

git clone https://github.com/nk-alam/ktool.git && cd ktool
cargo test --workspace --exclude omnisette --exclude ktool_gestalt --locked
cargo build --bins --workspace --release --locked
```

Packaging targets: `make deb`, `make linux PROFILE=release APPIMAGE=1`, `make macos PROFILE=release BUNDLE=1`, `make windows PROFILE=release NSIS=1`. Releases run manually via [`.github/workflows/master.yml`](.github/workflows/master.yml) (**MasterFlow**) with selectable version bumping, `CHANGELOG.md`-driven release notes, and automatic macOS runner fallbacks (`macos-15` → `macos-26` → `macos-15-intel`).

## Shortcuts & Troubleshooting

| Action | Shortcut | Error / Symptom | Fix |
| --- | --- | --- | --- |
| Install / Store / My Apps | `Ctrl/Cmd + 1 / 2 / 3` | **`0xe8008015`** | Ensure `.p12` matches `.mobileprovision`; enable **Remove App Extensions** |
| Device Tools / Settings | `Ctrl/Cmd + 4 / 5` or `,` | **`0xe8008018`** | Shared cert revoked/blacklisted — check date/time or switch cert/API/ID |
| Import `.ipa` / `.tipa` | `Ctrl/Cmd + O` | **No USB device on Linux** | Run `sudo systemctl enable --now usbmuxd` & trust computer |

## FAQ

<details>
<summary><strong>Does kTool require an Apple ID?</strong></summary>
<p>No. Sign with offline <code>.p12</code> + <code>.mobileprovision</code>, an App Store Connect <code>.p8</code> key, Ad-Hoc signing (TrollStore/jailbreak), or direct install for pre-signed IPAs. Apple ID login is strictly optional.</p>
</details>

<details>
<summary><strong>Where are secrets and repository configs stored?</strong></summary>
<p>Passwords, keys, and tokens live in your OS encrypted keyring (Secret Service, Keychain, Credential Manager). Non-secret metadata and custom Apps Store URLs live in <code>~/.config/kTool/accounts.json</code> (or <code>%APPDATA%\kTool\</code>). See <a href="SECURITY.md">SECURITY.md</a>.</p>
</details>

<details>
<summary><strong>How do I configure the GitHub social preview image?</strong></summary>
<p>A ready-to-upload <code>1280×640</code> preview card is included at <a href="docs/assets/social-preview.png"><code>docs/assets/social-preview.png</code></a> — upload it under <strong>Settings → Social preview</strong> on GitHub for polished link embeds on X, Reddit, Discord, and LinkedIn.</p>
</details>

<img src="docs/assets/divider.svg" width="100%" alt="" />

## Contributing, Creators & License

Contributions from every community are welcome — code, bug reports, translations (`locales/`), packaging, documentation, and testing across Linux, macOS, and Windows:

- **Start here:** [`.github/CONTRIBUTING.md`](.github/CONTRIBUTING.md) · [**Good First Issues**](https://github.com/nk-alam/ktool/labels/good%20first%20issue) · [**Help Wanted**](https://github.com/nk-alam/ktool/labels/help%20wanted) · [**Discussions**](https://github.com/nk-alam/ktool/discussions)
- **Policies & History:** [`CODE_OF_CONDUCT.md`](CODE_OF_CONDUCT.md) · [`SECURITY.md`](SECURITY.md) · [`CHANGELOG.md`](CHANGELOG.md)
- **Original Creators & Credits:** See [`CONTRIBUTORS.md`](CONTRIBUTORS.md) — built on the MIT-licensed foundation of **Samara M** ([@khcrysalis](https://github.com/khcrysalis) / [@claration](https://github.com/claration), *Impactor* / *PlumeImpactor*) and **Paige**, plus [`idevice`](https://github.com/jkcoxson/idevice) ([@jkcoxson](https://github.com/jkcoxson)), [`apple-codesign`](https://github.com/indygreg/apple-platform-rs) ([@indygreg](https://github.com/indygreg)), `omnisette`, [`SideStore`](https://sidestore.io) / [`AltStore`](https://altstore.io), [`zsign`](https://github.com/zhlynn/zsign), [`iced`](https://iced.rs), [Lucide Icons](https://lucide.dev), and our community contributors ([@seyed-sabbagh](https://github.com/seyed-sabbagh)).

<div align="center">
  <p>Maintained by <a href="https://github.com/nk-alam"><strong>Nk Alam</strong></a> · <a href="LICENSE">MIT License</a></p>
  <p><sub>Found kTool useful? Star the repo to help others discover open-source cross-platform iOS sideloading.</sub></p>
</div>
