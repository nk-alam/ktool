# Changelog

## v2.0.0 — kTool (IPA Installer)

Initial open-source release of **kTool**, redesigned and restructured from the ground up in Rust + `iced` 0.14.

### Highlights
- **Rebranded & Restructured Workspace:** Cleanly organized into `apps/ktool`, `apps/ktool-cli`, `crates/ktool_core`, `crates/ktool_store`, `crates/ktool_utils`, and `crates/ktool_gestalt`, with reverse-DNS app ID `io.github.nkalam.kTool`.
- **Non-Mandatory Apple ID Signing:** Full support for offline `.p12` + `.mobileprovision`, App Store Connect `.p8` API keys, pure-Rust RSA-2048 CSR/`.p12` builder, Ad-Hoc signing, Direct / No-Modify install, and optional Apple ID with 2FA + 7-day auto-refresh.
- **Dynamic Apps Store:** Browse AltStore / SideStore / KSign-compatible HTTPS JSON repositories with a responsive 1/2/3-column card grid, source & category filters, search, multi-version picking, direct `.ipa` URL downloads, and full CRUD management inside **Settings → Sources**.
- **Vector SVG Icons & Smooth Animations:** Replaced legacy 9-glyph icon font with crisp Lucide stroke SVGs, embedded kTool squircle logo across sidebar/about/onboarding/browser-auth, theme selector cards (`System` / `Dark` / `Light`), pulsing device/connection dots, rotating refresh spinners, and ease-out screen transitions with zero idle CPU usage.
- **Redesigned 5-Tab Settings:** Organized cleanly into **General**, **Signing & Certs**, **Sources**, **Troubleshooting**, and **About** with WCAG AA contrast verified across both Light and Dark themes.
- **Accurate iOS Error Diagnostics:** Detailed guidance for `0xe8008015`, `0xe8008016`, `0xe8008017`, `0xe8008018`, `0xe8008019`, `0xe800801c`/`0xe8008014`, and `0xe8008020`/`0xe8008021`, plus automatic `misagent` provisioning profile installation before app upload.
- **CI & Packaging Fixes:** Updated GitHub Actions (`ci.yml`, `build-linux.yml`, `release.yml`, `meta.yml`) to use `macos-15`, `Swatinem/rust-cache`, explicit timeouts, and debranded binary/installer paths.
