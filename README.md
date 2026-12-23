<div align="center">
  <img src="package/linux/icons/hicolor/128x128/apps/dev.khcrysalis.PlumeImpactor.png" width="96" alt="kTool icon" />
  <h1>kTool</h1>
  <p><strong>IPA Installer</strong> — Modern, open-source cross-platform iOS signer, installer & dynamic Apps Store.</p>
  <p>
    <a href="https://github.com/nk-alam/ktool/releases"><img src="https://img.shields.io/github/v/release/nk-alam/ktool?style=flat-square&color=2563eb" alt="Release" /></a>
    <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-10b981?style=flat-square" alt="License" /></a>
  </p>
</div>

---

## Features

- **No Mandatory Apple ID Login** — Sign and install IPAs using whichever method fits your setup:
  - **Offline Certificates (`.p12` + `.mobileprovision`)** — KSign / ESign / Feather style (Development, Ad-Hoc, Enterprise / In-House, or personal certificates; passwords stored in your OS keyring).
  - **Create Signing Key / CSR & `.p12` Builder** — Pure-Rust RSA-2048 key + PKCS#10 `.certSigningRequest` generator and `.cer` + `.key` → `.p12` packager inside Settings (no macOS or OpenSSL CLI needed).
  - **App Store Connect API (`.p8` + Key ID + Issuer ID)** — Official Apple REST API via ES256 JWT (zero password, 2FA, or Anisette).
  - **Ad-Hoc Sign** — For TrollStore, CoreTrust, jailbroken devices, or AppSync Unified.
  - **No Modify / Direct Install** — Install pre-signed IPAs directly over USB or Wi-Fi.
  - **Optional Apple ID (Free 7-day / Paid)** — Real-time GrandSlam SRP + Anisette v3 failover, live step timeline, SMS / Voice call / Trusted Device 2FA, and 7-day auto-refresh.
  - **Real-Time Browser Loopback Sign-In** — Local `127.0.0.1` HTTP + SSE session with CSRF protection for live `.p8`, `.p12`, and Apple ID sign-in.
- **Dynamic Apps Store** — Browse and download IPAs directly from AltStore / SideStore / KSign-compatible HTTPS JSON repositories with source filters, dynamic categories, multi-field search, and per-app version picking. Add, edit, toggle, test, or restore sources anytime inside **Settings → Sources**.
- **Export Re-Signed `.ipa`** — Works alongside every signing mode for offline sharing or other devices.
- **5-Tab Settings Redesign** — Organized cleanly across **General** (System/Dark/Light theme, language, autostart, shortcuts), **Signing & Certs**, **Sources**, **Troubleshooting** (Anisette v3 server picker + latency probe), and **About**.
- **App & Device Management** — Queue multiple IPAs/devices, view expiry status and refresh history, install pairing files, tweak bundle metadata/entitlements/dylibs, and stream live device logs.
- **15 Languages** — Powered by `rust-i18n`.

## Default Apps Store Sources

kTool ships with verified official & open-source AltStore/SideStore JSON repositories (all editable or removable in **Settings → Sources**):

- AltStore Official (`https://apps.altstore.io/`)
- SideStore Team Picks (`https://community-apps.sidestore.io/sidecommunity.json`)
- UTM Repository (`https://alt.getutm.app`)
- Provenance Emulator (`https://provenance-emu.com/apps.json`)
- DolphiniOS / OatmealDome (`https://altstore.oatmealdome.me`)
- Yattee (`https://raw.githubusercontent.com/yattee/yattee/main/altstore-source.json`)

You can add any other HTTPS AltStore/SideStore-compatible JSON source dynamically inside **Settings → Sources**.

## Building from Source

### Prerequisites (Linux / Debian / Ubuntu)

```bash
sudo apt install build-essential pkg-config libssl-dev \
  libgtk-3-dev libsecret-1-dev libayatana-appindicator3-dev \
  libxdo-dev libgl1-mesa-dev libglu1-mesa-dev libtiff-dev
```

### Build & Run

```bash
# Run unit & integration tests
cargo test --workspace --exclude omnisette --exclude plume_gestalt

# Build release binaries (GUI + CLI)
cargo build --bins --workspace --release

# Run GUI / CLI
./target/release/plumeimpactor
./target/release/plumesign --help
```

### Environment Variables

- `KTOOL_ANISETTE_URL` — Override the Anisette v3 server URL (falls back to `AETHERSIGN_ANISETTE_URL`).

## Project Layout

| Path | Description |
| --- | --- |
| `apps/plumeimpactor` | Desktop GUI application (built with `iced`) |
| `apps/plumesign` | Headless CLI signer & account utility |
| `crates/plume_core` | Apple auth/2FA, ASC API client, `.p12`/`.mobileprovision`/CSR utilities, Mach-O signing |
| `crates/plume_store` | Persistent config, credential profiles (OS keyring), dynamic Apps Store sources |
| `crates/plume_utils` | IPA packaging, bundle modification, signer orchestration, `idevice` helpers |
| `3rdparty/` | Vendored `apple-codesign`, `omnisette`, `decompress`, `plume_gestalt` |
| `locales/` | 15 translation files |

## Contributing

Contributions are welcome! See [CONTRIBUTING.md](.github/CONTRIBUTING.md) for guidelines and checks before opening a PR.

## Acknowledgements

- Original inspiration and upstream codebase: [claration/Impactor](https://github.com/claration/Impactor) & [DevYatsu/ympactor](https://github.com/DevYatsu/ympactor)
- Community repos & specs: [SideStore](https://github.com/SideStore), [AltStore](https://altstore.io), [Feather](https://github.com/khcrysalis/Feather)
- Key libraries: `iced`, `idevice`, `apple-codesign`, `p12-keystore`, `p256`, `rcgen`, `rsa`

## License

Licensed under the [MIT License](LICENSE). Original copyright notice preserved per MIT terms.
