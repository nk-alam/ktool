<div align="center">

  <!-- Animated Hero Banner (real embedded kTool icon + pure SVG/CSS animations) -->
  <a href="https://github.com/nk-alam/ktool/releases/latest">
    <img src="docs/assets/hero-banner.svg" width="100%" alt="kTool — Free Open-Source Cross-Platform iOS IPA Installer, Signer &amp; Dynamic Apps Store" />
  </a>

  <br />

  <!-- Core Status & Trust Badges -->
  <p>
    <a href="https://github.com/nk-alam/ktool/releases/latest"><img src="https://img.shields.io/github/v/release/nk-alam/ktool?style=for-the-badge&color=2563eb&labelColor=0f172a&logo=github&logoColor=white&label=RELEASE" alt="Latest Release" /></a>
    <a href="https://github.com/nk-alam/ktool/releases"><img src="https://img.shields.io/github/downloads/nk-alam/ktool/total?style=for-the-badge&color=0ea5e9&labelColor=0f172a&logo=icloud&logoColor=white&label=DOWNLOADS" alt="Total Downloads" /></a>
    <a href="https://github.com/nk-alam/ktool/actions/workflows/master.yml"><img src="https://img.shields.io/github/actions/workflow/status/nk-alam/ktool/master.yml?style=for-the-badge&labelColor=0f172a&logo=githubactions&logoColor=white&label=MASTERFLOW" alt="MasterFlow Build Status" /></a>
    <a href="LICENSE"><img src="https://img.shields.io/badge/LICENSE-MIT-10b981?style=for-the-badge&labelColor=0f172a" alt="MIT License" /></a>
    <a href="https://github.com/nk-alam/ktool/stargazers"><img src="https://img.shields.io/github/stars/nk-alam/ktool?style=for-the-badge&color=f59e0b&labelColor=0f172a&logo=github&logoColor=white" alt="GitHub Stars" /></a>
  </p>

  <!-- Platform & Tech Badges -->
  <p>
    <img src="https://img.shields.io/badge/Linux-x86__64%20%7C%20aarch64-0f172a?style=flat-square&logo=linux&logoColor=fcc624" alt="Linux x86_64 and aarch64" />
    <img src="https://img.shields.io/badge/macOS-arm64%20%7C%20x86__64-0f172a?style=flat-square&logo=apple&logoColor=white" alt="macOS Apple Silicon and Intel" />
    <img src="https://img.shields.io/badge/Windows-x64%20%7C%20x86%20%7C%20arm64-0f172a?style=flat-square&logo=windows11&logoColor=00adef" alt="Windows x64, x86, and ARM64" />
    <img src="https://img.shields.io/badge/Rust-Edition%202024-0f172a?style=flat-square&logo=rust&logoColor=dea584" alt="Rust Edition 2024" />
    <img src="https://img.shields.io/badge/iced-0.14%20%2B%20wgpu%2027-0f172a?style=flat-square&logo=opengl&logoColor=38bdf8" alt="iced 0.14 and wgpu 27" />
    <img src="https://img.shields.io/badge/Locales-15%20Languages-0f172a?style=flat-square&logo=googletranslate&logoColor=34d399" alt="15 Languages" />
    <img src="https://img.shields.io/badge/Supply%20Chain-SLSA%20Attested-0f172a?style=flat-square&logo=sigstore&logoColor=a78bfa" alt="SLSA Build Provenance Attested" />
  </p>

  <p>
    <a href="#-live-screenshot"><strong>Screenshots</strong></a> ·
    <a href="#-features"><strong>Features</strong></a> ·
    <a href="#-signing-methods"><strong>Signing Methods</strong></a> ·
    <a href="#-dynamic-apps-store"><strong>Apps Store</strong></a> ·
    <a href="#-download--install"><strong>Download</strong></a> ·
    <a href="#-cli-usage-ktool-cli"><strong>CLI</strong></a> ·
    <a href="#-tech-stack"><strong>Tech Stack</strong></a> ·
    <a href="#-build-from-source"><strong>Build</strong></a> ·
    <a href="#-faq"><strong>FAQ</strong></a>
  </p>

  <p>
    <em>Free, open-source <strong>iOS IPA installer</strong>, <strong>IPA signer</strong>, and <strong>sideloading tool</strong> for <strong>Linux, macOS, and Windows</strong> — a fast native Rust alternative to Sideloadly, AltServer, SideStore, KSign, ESign, and Feather.</em>
  </p>

</div>

<img src="docs/assets/divider.svg" width="100%" alt="" />

## ✨ Why kTool?

Most iOS sideloading tools force an Apple ID login on launch, lock you into a single OS, or wrap heavy web frameworks. **kTool (IPA Installer)** is a lightweight, native GPU-accelerated **Rust + `iced` 0.14** desktop app and headless CLI (`ktool-cli`) built for speed, flexibility, and privacy:

- **No mandatory Apple ID login** — sign and install `.ipa` / `.tipa` files directly with offline `.p12` certificates, App Store Connect `.p8` API keys, built-in CSR / `.p12` creation, Ad-Hoc signing, or direct install.
- **One tool across Linux, macOS, and Windows** — prebuilt `.deb`, `.rpm`, `.pkg.tar.zst`, `.appimage`, `.dmg`, `.zip`, `-setup.exe`, `-portable.exe`, and `ktool-cli` binaries with `SHA256SUMS.txt` and SLSA provenance.
- **Zero Electron, zero telemetry** — native `wgpu` rendering, idle-zero animation clock, OS keyring secret storage, and HTTPS-only dynamic Apps Store feeds.

## 📸 Live Screenshot

<div align="center">
  <img src="docs/screenshots/ktool-install-dark.png" width="88%" alt="kTool v2.0.1 live desktop screenshot — Install screen with dark theme, Lucide SVG icons, and quick navigation cards" />
  <br />
  <sub><em>Live capture of <strong>kTool v2.0.1</strong> running natively on Linux (Wayland) — Dark theme with embedded squircle logo, Lucide SVG iconography, and one-click access to Apps Store, Signing &amp; Certs, and Device Tools.</em></sub>
</div>

<img src="docs/assets/divider.svg" width="100%" alt="" />

## 🔁 How kTool Works

<div align="center">
  <img src="docs/assets/signing-flow.svg" width="100%" alt="kTool end-to-end iOS IPA signing and installation pipeline diagram" />
</div>

## 🚀 Features

<table>
  <tr>
    <td width="50%" valign="top">
      <h3>🔐 Flexible Signing (No Forced Login)</h3>
      <ul>
        <li>Offline <strong><code>.p12</code> + <code>.mobileprovision</code></strong> signing (Personal, Dev, Ad-Hoc, Enterprise)</li>
        <li><strong>App Store Connect API (<code>.p8</code>)</strong> ES256 JWT signing for paid teams</li>
        <li><strong>Built-in CSR &amp; <code>.p12</code> Builder</strong> — pure-Rust RSA-2048 keys, no macOS or OpenSSL CLI needed</li>
        <li><strong>Ad-Hoc</strong> (TrollStore / CoreTrust / jailbreak) &amp; <strong>Direct Install</strong> modes</li>
        <li>Optional <strong>Apple ID</strong> with SMS / Voice / Trusted Device 2FA &amp; Anisette v3 failover</li>
        <li><strong>Export Re-Signed <code>.ipa</code></strong> alongside any signing workflow</li>
      </ul>
    </td>
    <td width="50%" valign="top">
      <h3>🏪 Dynamic Apps Store</h3>
      <ul>
        <li>Browse <strong>AltStore / SideStore / Feather / KSign</strong> HTTPS JSON repositories</li>
        <li>Real <strong>antialiased rounded app icons</strong> cached locally (PNG, JPEG, WebP)</li>
        <li>Full <strong>App Details modal</strong> with descriptions, release notes, bundle ID, &amp; version picker</li>
        <li>Search, source chips, category filters, and <strong>animated loading spinners</strong></li>
        <li>Supports <code>META.repoName</code>, <code>ipawebsite</code>, <code>bundleID</code>, <code>icon</code>, <code>fullDate</code>, <code>down</code>, and JSON <code>null</code> safety</li>
        <li>Add, edit, toggle, probe latency, delete, or restore sources live in <strong>Settings → Sources</strong></li>
      </ul>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <h3>🛠️ IPA Patching &amp; Device Tools</h3>
      <ul>
        <li>Edit bundle identifier, display name, version, and entitlements</li>
        <li>Inject <strong><code>.deb</code>, <code>.dylib</code>, <code>.framework</code>, <code>.bundle</code>, &amp; <code>.appex</code></strong> tweaks</li>
        <li>Automatic <code>misagent</code> <strong><code>.mobileprovision</code></strong> install prior to app upload</li>
        <li>Batch install queues across multiple USB / Wi-Fi connected devices</li>
        <li>Pairing file installer, 7-day refresh tracking, &amp; live filtered device logs</li>
        <li>Detailed iOS error diagnostics (<code>0xe8008015</code>, <code>0xe8008016</code>, <code>0xe8008018</code>, <code>0xe800801c</code>, etc.)</li>
      </ul>
    </td>
    <td width="50%" valign="top">
      <h3>🎨 Native UI, CLI &amp; Security</h3>
      <ul>
        <li>Responsive <strong>1 / 2 / 3-column</strong> grid from compact (<code>780×540</code>) to ultrawide / 4K</li>
        <li><strong>System / Dark / Light</strong> theme swatch cards verified for WCAG AA contrast</li>
        <li>Lucide vector SVG icons, pulsing status indicators, &amp; idle-zero ~30 fps animation clock</li>
        <li>Real-time <strong>loopback browser sign-in</strong> (<code>127.0.0.1</code> HTTP + SSE + CSRF token)</li>
        <li>Full <strong><code>ktool-cli</code></strong> for terminal &amp; CI/CD automation</li>
        <li><strong>15 languages</strong> via <code>rust-i18n</code> &amp; OS keyring credential protection</li>
      </ul>
    </td>
  </tr>
</table>

<img src="docs/assets/divider.svg" width="100%" alt="" />

## 🔑 Signing Methods

| Method | Apple ID Required? | 2FA / Anisette? | Best For |
| --- | :---: | :---: | --- |
| **Offline Certificate (`.p12` + `.mobileprovision`)** | ❌ No | ❌ No | Personal, Development, Ad-Hoc, or In-House certs (KSign / ESign / Feather style) |
| **App Store Connect API (`.p8` + Key ID + Issuer ID)** | ❌ No | ❌ No | Paid Apple Developer teams (official ES256 JWT REST API) |
| **Built-in CSR & `.p12` Builder** | ❌ No | ❌ No | Generate RSA-2048 `.key` + `.certSigningRequest`, then pack Apple's `.cer` into `.p12` |
| **Ad-Hoc Sign** | ❌ No | ❌ No | TrollStore, CoreTrust, jailbroken iOS, or AppSync Unified |
| **No Modify / Direct Install** | ❌ No | ❌ No | Installing already-signed `.ipa` / `.tipa` files directly over USB or Wi-Fi |
| **Apple ID (Free 7-day / Paid)** | ✅ Optional | ✅ Yes | Standard sideloading with 2FA, Anisette v3 failover, and 7-day refresh tracking |

> **Note on iOS Code Signatures:** Stock iOS devices only run apps signed by an **Apple Root CA**–issued certificate paired with a matching, non-revoked `.mobileprovision` profile. Pure self-signed keystores work only on TrollStore / jailbroken devices. When installing with a `.p12` or `.p8` key, kTool automatically installs the matching `.mobileprovision` via `misagent` before uploading the `.ipa`.

## 🏪 Dynamic Apps Store

kTool ships with **4 live-verified, open-source & emulator HTTPS JSON repositories** (real icons & descriptions, cross-repo deduplication by `bundleIdentifier`, `32 MiB` feed limit, zero cracked commercial App Store apps):

| Source | Approx. Apps | Feed URL |
| --- | :---: | --- |
| **Kevin's Sideload Source** | 54 | `https://raw.githubusercontent.com/KB01111/Sideload-Sources/main/source.json` |
| **Quantum Source** | 38 | `https://quarksources.github.io/quantumsource.json` |
| **SideStore Team Picks** | 23 | `https://community-apps.sidestore.io/sidecommunity.json` |
| **AltStore Complete** | 8 | `https://quarksources.github.io/altstore-complete.json` |

### Compatible Custom JSON Sources
You can add any custom HTTPS JSON source under **Settings → Sources** (auto-detects the repo name, probes latency, validates schema, verifies SHA-256 digests when provided). kTool accepts standard AltStore / SideStore / Feather / KSign feeds as well as legacy flat schemas (`versions[]` or top-level version fields, `bundleIdentifier`/`bundleID`, `downloadURL`/`down`, `iconURL`/`icon`, `versionDate`/`fullDate`, `META.repoName`, `ipawebsite`, integer or string `size`, and explicit JSON `null` values).

<img src="docs/assets/divider.svg" width="100%" alt="" />

## 🧱 Tech Stack

<div align="center">
  <img src="docs/assets/tech-stack.svg" width="100%" alt="kTool Tech Stack — Rust 2024, iced 0.14, wgpu 27, tokio, idevice, apple-codesign, omnisette, keyring, clap" />
</div>

### Workspace Structure

```text
ktool/
├── apps/
│   ├── ktool/               # Cross-platform desktop GUI (iced 0.14 + wgpu 27 + Lucide SVGs)
│   └── ktool-cli/           # Headless CLI (clap 4.5) for signing, Mach-O, account & device ops
├── crates/
│   ├── ktool_core/          # SRP auth, 2FA, ASC ES256 API, CSR/.p12/provision, Mach-O, keyring
│   ├── ktool_store/         # Persistent config store, credential refs & Apps Store sources
│   ├── ktool_utils/         # IPA extraction, tweak injection, signing orchestration, idevice
│   └── ktool_gestalt/       # macOS-only MobileGestalt helper for local Mac UDID lookup
├── 3rdparty/                # Vendored forks: apple-codesign 0.29, omnisette, decompress
├── locales/                 # 15 translations (ar, de, en, es, fi, fr, it, ja, pl, ru, tr, ua, vi, zh_cn, zh_tw)
├── package/
│   ├── linux/               # build-deb.sh, nfpm.yaml (RPM/Arch), postinst.sh, desktop entry & icons
│   ├── macos/               # kTool.app bundle template, Info.plist & DMG background
│   └── windows/             # NSIS installer script, icons & silent smoke test
├── docs/
│   ├── assets/              # Animated SVG hero, signing flow, tech stack & dividers
│   ├── screenshots/         # Live desktop captures
│   └── ARCHITECTURE.md      # Technical architecture & compatibility notes
└── .github/
    ├── scripts/             # set-version.py (Python 3.x), build-macos.sh
    └── workflows/master.yml # Manual MasterFlow CI/CD (all OS builds, SHA-256, SLSA, Release)
```

See [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) for deeper technical notes.

<img src="docs/assets/divider.svg" width="100%" alt="" />

## 📥 Download & Install

Grab the latest release (**`v2.0.1`**, `31` verified assets) from [**GitHub Releases**](https://github.com/nk-alam/ktool/releases/tag/v2.0.1):

| Platform | Architecture | Downloads | Format |
| --- | :---: | --- | --- |
| **Debian / Ubuntu / Mint** | `x86_64` · `aarch64` | [`kTool_2.0.1_amd64.deb`](https://github.com/nk-alam/ktool/releases/download/v2.0.1/kTool_2.0.1_amd64.deb) · [`arm64.deb`](https://github.com/nk-alam/ktool/releases/download/v2.0.1/kTool_2.0.1_arm64.deb) | `.deb` |
| **Fedora / RHEL / openSUSE** | `x86_64` · `aarch64` | [`ktool-2.0.1-1.x86_64.rpm`](https://github.com/nk-alam/ktool/releases/download/v2.0.1/ktool-2.0.1-1.x86_64.rpm) · [`aarch64.rpm`](https://github.com/nk-alam/ktool/releases/download/v2.0.1/ktool-2.0.1-1.aarch64.rpm) | `.rpm` |
| **Arch / Manjaro / EndeavourOS** | `x86_64` · `aarch64` | [`ktool-2.0.1-1-x86_64.pkg.tar.zst`](https://github.com/nk-alam/ktool/releases/download/v2.0.1/ktool-2.0.1-1-x86_64.pkg.tar.zst) · [`aarch64`](https://github.com/nk-alam/ktool/releases/download/v2.0.1/ktool-2.0.1-1-aarch64.pkg.tar.zst) | `.pkg.tar.zst` |
| **Linux Universal** | `x86_64` · `aarch64` | [`kTool-linux-x86_64.appimage`](https://github.com/nk-alam/ktool/releases/download/v2.0.1/kTool-linux-x86_64.appimage) · [`aarch64.appimage`](https://github.com/nk-alam/ktool/releases/download/v2.0.1/kTool-linux-aarch64.appimage) | `.appimage` |
| **Linux Portable** | `x86_64` · `aarch64` | [`kTool-linux-x86_64.tar.gz`](https://github.com/nk-alam/ktool/releases/download/v2.0.1/kTool-linux-x86_64.tar.gz) · [`aarch64.tar.gz`](https://github.com/nk-alam/ktool/releases/download/v2.0.1/kTool-linux-aarch64.tar.gz) | `.tar.gz` |
| **macOS (Apple Silicon)** | `arm64` | [`kTool-macos-arm64.dmg`](https://github.com/nk-alam/ktool/releases/download/v2.0.1/kTool-macos-arm64.dmg) · [`zip`](https://github.com/nk-alam/ktool/releases/download/v2.0.1/kTool-macos-arm64.zip) | `.dmg` / `.zip` |
| **macOS (Intel)** | `x86_64` | [`kTool-macos-x86_64.dmg`](https://github.com/nk-alam/ktool/releases/download/v2.0.1/kTool-macos-x86_64.dmg) · [`zip`](https://github.com/nk-alam/ktool/releases/download/v2.0.1/kTool-macos-x86_64.zip) | `.dmg` / `.zip` |
| **Windows Installer** | `x64` · `arm64` · `x86` | [`x86_64-setup.exe`](https://github.com/nk-alam/ktool/releases/download/v2.0.1/kTool-windows-x86_64-setup.exe) · [`arm64`](https://github.com/nk-alam/ktool/releases/download/v2.0.1/kTool-windows-arm64-setup.exe) · [`x86`](https://github.com/nk-alam/ktool/releases/download/v2.0.1/kTool-windows-x86-setup.exe) | NSIS `.exe` |
| **Windows Portable** | `x64` · `arm64` · `x86` | [`x86_64-portable.exe`](https://github.com/nk-alam/ktool/releases/download/v2.0.1/kTool-windows-x86_64-portable.exe) · [`arm64`](https://github.com/nk-alam/ktool/releases/download/v2.0.1/kTool-windows-arm64-portable.exe) · [`x86`](https://github.com/nk-alam/ktool/releases/download/v2.0.1/kTool-windows-x86-portable.exe) | `.exe` / `.zip` |
| **Standalone CLI** | All OS / Arches | [`ktool-cli-*`](https://github.com/nk-alam/ktool/releases/tag/v2.0.1) | Binary / `.tar.gz` |
| **Verify Checksums** | All | [`SHA256SUMS.txt`](https://github.com/nk-alam/ktool/releases/download/v2.0.1/SHA256SUMS.txt) | SHA-256 + SLSA |

### Quick Install (Linux)
```bash
sudo apt install ./kTool_2.0.1_amd64.deb             # Debian / Ubuntu / Mint / Pop!_OS
sudo dnf install ./ktool-2.0.1-1.x86_64.rpm          # Fedora / RHEL / openSUSE
sudo pacman -U ./ktool-2.0.1-1-x86_64.pkg.tar.zst    # Arch / Manjaro / EndeavourOS
sudo systemctl enable --now usbmuxd                  # Enable USB detection for iPhone/iPad
```

> **macOS First Launch (ad-hoc signed):** Right-click **`kTool.app`** → **Open** (or allow it in **System Settings → Privacy & Security**).

### Verify Downloads
```bash
sha256sum -c SHA256SUMS.txt --ignore-missing
```
Every release also includes a GitHub **SLSA build provenance attestation** (for `v2.0.1`, see [attestation #86064898](https://github.com/nk-alam/ktool/attestations/86064898)).

<img src="docs/assets/divider.svg" width="100%" alt="" />

## 💻 CLI Usage (`ktool-cli`)

`ktool-cli` gives power users and CI pipelines full scriptable access to signing, Mach-O inspection, Apple Developer account operations, and device management:

```bash
# 1. Offline .p12 + .mobileprovision signing (no Apple ID required)
ktool-cli sign \
  --package app.ipa \
  --p12 cert.p12 --p12-password "secret" \
  --provision profile.mobileprovision \
  --custom-identifier com.example.myapp \
  --custom-name "My App" \
  --tweaks tweak.dylib \
  --output signed.ipa

# 2. App Store Connect API (.p8) signing & direct device install
ktool-cli sign \
  --package app.ipa \
  --asc-key AuthKey_ABC123.p8 --asc-key-id ABC123 --asc-issuer-id <uuid> \
  --register-and-install --udid <device-udid>

# 3. Inspect or patch Mach-O binaries
ktool-cli mach-o --entitlements MyApp
ktool-cli mach-o --list-dylibs MyApp
ktool-cli mach-o --add-dylib @rpath/MyLib.dylib MyApp

# 4. Install a pre-signed .ipa or pairing file to a connected device
ktool-cli device --udid <device-udid> --install signed.ipa
ktool-cli device --udid <device-udid> --pairing --pairing-path pairingFile.plist

# 5. Manage Apple Developer accounts (optional)
ktool-cli account list
ktool-cli account certificates
ktool-cli account devices
```

## ⌨️ Keyboard Shortcuts

| Action | Shortcut |
| --- | --- |
| Install screen | `Ctrl / Cmd + 1` |
| Apps Store | `Ctrl / Cmd + 2` |
| My Apps | `Ctrl / Cmd + 3` |
| Device Tools | `Ctrl / Cmd + 4` |
| Settings | `Ctrl / Cmd + 5` or `Ctrl / Cmd + ,` |
| Import `.ipa` / `.tipa` | `Ctrl / Cmd + O` |

## 🛠️ Build from Source

### Prerequisites
- Stable [Rust toolchain](https://rustup.rs/) (`edition = "2024"`)
- **Linux system libraries (Debian / Ubuntu):**
  ```bash
  sudo apt-get update
  sudo apt-get install -y libglib2.0-dev libsecret-1-dev libgtk-3-dev libpng-dev libjpeg-dev \
    libgl1-mesa-dev libglu1-mesa-dev libxkbcommon-dev libexpat1-dev libtiff-dev libxdo-dev \
    libappindicator3-dev
  ```

### Compile, Test & Package
```bash
git clone https://github.com/nk-alam/ktool.git
cd ktool

# Run unit tests (omnisette needs Apple libs/network; ktool_gestalt is macOS-only)
cargo test --workspace --exclude omnisette --exclude ktool_gestalt --locked

# Build optimized release binaries
cargo build --bins --workspace --release --locked

# Run GUI or CLI
./target/release/ktool
./target/release/ktool-cli --help

# Platform packaging targets
make deb                                # Debian/Ubuntu .deb package
make linux PROFILE=release APPIMAGE=1   # Linux AppImage
make macos PROFILE=release BUNDLE=1     # macOS .app bundle
make windows PROFILE=release NSIS=1     # Windows portable + NSIS installer
```

### Automated Releases (`MasterFlow`)
Releases are driven by a single manual GitHub Actions workflow — [`.github/workflows/master.yml`](.github/workflows/master.yml) (**Actions → MasterFlow → Run workflow**). It never auto-runs on push; you choose `mode`, `bump_version` (`patch` / `minor` / `major` / `none`), optional custom `version`, `commit_version_bump`, `prerelease`, `draft`, and `macos_runner` (`macos-15` default with automatic fallback to `macos-26`).

## 🩺 Troubleshooting

| Symptom / Code | Likely Cause & Fix |
| --- | --- |
| **`0xe8008015`** — Provisioning profile not found | Verify the `.p12` certificate is embedded in the `.mobileprovision` file. Enable **Remove App Extensions** when using a single-app explicit profile on an `.ipa` containing widgets/plugins. |
| **`0xe8008018`** — Certificate rejected or revoked | Shared public Enterprise certs can be blacklisted by Apple's device/PPQ check even if OCSP reports `good`. Enable **Automatic Date & Time** on both devices, or switch to a personal `.p12`, ASC `.p8`, or Apple ID. |
| **Apple ID / Anisette errors** | Open **Settings → Troubleshooting** to test latency, switch Anisette v3 servers, or reset ADI data. |
| **iPhone not detected on Linux** | Run `sudo systemctl enable --now usbmuxd`, unlock your iPhone, and tap **Trust This Computer**. |
| **Upgrading from AetherSign / PlumeImpactor** | kTool automatically migrates `~/.config/AetherSign` and `~/.config/PlumeImpactor` into `~/.config/kTool` non-destructively while keeping OS keyring access intact. |

## ❓ FAQ

<details>
<summary><strong>Does kTool require an Apple ID to install IPA files?</strong></summary>
<p>No. You can sign and install IPAs using offline <code>.p12</code> + <code>.mobileprovision</code> certificates, an App Store Connect <code>.p8</code> API key, Ad-Hoc signing (TrollStore / jailbreak), or Direct Install for pre-signed IPAs. Apple ID login is strictly optional.</p>
</details>

<details>
<summary><strong>How does kTool compare to Sideloadly, AltServer, SideStore, KSign, ESign, and Feather?</strong></summary>
<p>kTool brings the offline certificate / repo experience popularized by KSign, ESign, and Feather together with desktop USB / Wi-Fi sideloading like Sideloadly and AltServer — built natively in Rust for Linux, macOS, and Windows with no forced Apple ID login and zero telemetry.</p>
</details>

<details>
<summary><strong>Where are passwords, API keys, and certificates stored?</strong></summary>
<p>Sensitive secrets live inside your OS encrypted keyring (Secret Service on Linux, Keychain on macOS, Credential Manager on Windows). App config and repository URLs live in <code>~/.config/kTool/accounts.json</code> (or <code>%APPDATA%\kTool\</code> on Windows). See <a href="SECURITY.md">SECURITY.md</a>.</p>
</details>

<details>
<summary><strong>Can I add custom AltStore / SideStore / KSign JSON sources?</strong></summary>
<p>Yes — open <strong>Settings → Sources</strong> to add any HTTPS JSON feed URL, customize its display name, test latency, toggle sources on or off, or restore the 4 official defaults anytime.</p>
</details>

<details>
<summary><strong>Is kTool free and open source?</strong></summary>
<p>Yes. kTool is distributed under the <a href="LICENSE">MIT License</a>. Contributions, translations, and bug reports are welcome — see <a href=".github/CONTRIBUTING.md">CONTRIBUTING.md</a>.</p>
</details>

<img src="docs/assets/divider.svg" width="100%" alt="" />

## 🔒 Security & Privacy

Read [SECURITY.md](SECURITY.md) for credential storage details, loopback browser sign-in CSRF protection, HTTPS-only repository enforcement, and how to report vulnerabilities privately.

## 🙏 Credits & License

kTool builds on exceptional open-source projects:
- Original upstream foundation: [Samara M](https://github.com/khcrysalis) ([LICENSE](LICENSE): `Copyright 2025 Samara M`, MIT)
- iOS communication stack: [`idevice`](https://github.com/jkcoxson/idevice)
- Code signing & Anisette: `apple-codesign`, `omnisette`, `rcgen`, `p12-keystore`
- UI & Icons: [`iced`](https://iced.rs), [`wgpu`](https://wgpu.rs), and [Lucide Icons](https://lucide.dev)
- Source feed specs: [AltStore](https://altstore.io), [SideStore](https://sidestore.io)

<div align="center">
  <br />
  <p>Maintained by <a href="https://github.com/nk-alam"><strong>Nk Alam</strong></a> · Licensed under the <a href="LICENSE"><strong>MIT License</strong></a></p>
  <p><sub>If kTool helped you sideload on Linux, macOS, or Windows, consider giving it a ⭐ on GitHub!</sub></p>
</div>

<!-- Keywords for discoverability: ios ipa installer, ipa signer, sideload ipa linux, sideload ipa windows, sideload ipa macos, install ipa without apple id, p12 mobileprovision signer, app store connect p8 signer, altstore alternative linux, sideloadly alternative open source, sidestore desktop, ksign esign feather alternative, rust iced ios tool, idevice gui, trollstore ipa signer, ad-hoc ipa signer, ktool-cli -->
