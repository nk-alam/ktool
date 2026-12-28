# Changelog

All notable changes to **kTool (IPA Installer)** are documented here.
The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and versions follow [Semantic Versioning](https://semver.org/).

> **Downloads & Attestations:** Every release ships verified binaries and `SHA256SUMS.txt` on the [GitHub Releases](https://github.com/nk-alam/ktool/releases) page.

---

## v2.0.3 — SRP Auth Fixes, CI Resilience & Community Docs

### Fixed
- **Apple ID SRP `s2k_fo` Derivation:** Added `s2k_fo` protocol support alongside `s2k` in `crates/ktool_core/src/auth/account/login.rs` so GrandSlam authentication derives the password key correctly regardless of the protocol selected by Apple.
- **Email Whitespace Normalization:** Trimmed leading and trailing whitespace from Apple ID emails before SRP handshake initialization (`username.trim().to_lowercase()`).
- **Accurate `-20970` Sign-In Diagnostics:** Added `LoginErrorKind::AccountRejectedOnInit` in `apps/ktool/src/screen/login_error.rs` and matched `-20970` *before* generic wrong-password checks so users are not told to reset a working password when Apple rejects the handshake early. Includes actionable troubleshooting steps, a direct **Reset Anisette** action, and an `account.apple.com` link.
- **CI macOS Runner Fallback (`MasterFlow`):** Split `verify-windows-and-macos` into dedicated `verify-windows`, `verify-macos`, and `verify-macos-fallback` jobs (`macos-15` → `macos-15-intel` on runner acquisition failure) so `mode=ci` runs no longer fail during arm64 queue congestion.

### Changed
- **Changelog-Driven Release Notes:** `publish-release` in `.github/workflows/master.yml` now extracts the matching `## vX.Y.Z` section directly from `CHANGELOG.md` (with a clean fallback summary) and lists all 31 release assets including Windows portable builds, archives, and `ktool-cli`.
- **Redesigned Community Documentation:** Overhauled `CODE_OF_CONDUCT.md`, `.github/CONTRIBUTING.md`, `SECURITY.md`, `CONTRIBUTORS.md`, `.github/PULL_REQUEST_TEMPLATE.md`, `docs/ARCHITECTURE.md`, and `CHANGELOG.md` with clear tables, privacy-first guidelines, and updated workspace references.
- **Original Creator Credits & Community Hub:** Added `CONTRIBUTORS.md` honoring Samara M (`@khcrysalis` / `@claration`), Paige, and upstream open-source projects, enabled [GitHub Discussions](https://github.com/nk-alam/ktool/discussions), linked issue templates, and acknowledged `@seyed-sabbagh` for reporting [Issue #1](https://github.com/nk-alam/ktool/issues/1).

---

## v2.0.2 — Apple ID Priority, Live OCSP Signing & UI Polish

### Added
- **Pure-Rust Live Apple OCSP Checker:** Added `crates/ktool_core/src/utils/ocsp.rs` implementing RFC 6960 revocation checks against Apple's responder with zero external `openssl` binary dependencies.
- **Hardware-Accelerated Canvas Widgets:** Added `apps/ktool/src/appearance/canvas_widgets.rs` with smooth `DropZoneBackdrop` glow, animated corner brackets, and zero idle allocations.
- **3-Tier macOS Release Fallback:** Extended `MasterFlow` release builds with `runner_acquired` outputs across `macos-15` → `macos-26` → `macos-15-intel` so runner acquisition timeouts automatically roll over to alternate pools.

### Changed
- **Apple ID-First Onboarding & Redesigned Login / 2FA:** Prioritized Apple ID + 2FA across onboarding and sign-in while keeping offline `.p12`, `.p8`, Ad-Hoc, and Direct Install cleanly accessible as optional methods.
- **Full UI/UX Polish & `ktool-cli` Parity:** Refined Install, Apps Store, My Apps, Package Options, Device Tools, Progress, Queue, and Settings views, and brought `ktool-cli sign` into parity with GUI certificate signing and OCSP checks.
- **Version-Free Visual Assets:** Removed version text from `docs/assets/*.svg` and refreshed live Linux UI screenshots and the social preview card.

### Fixed
- **Certificate Signing & Provisioning Reliability:** Hardened leaf-certificate selection, `keychain-access-groups` ordering, wildcard entitlement expansion, stale `_CodeSignature` cleanup, and unmatched extension stripping across `ktool_core` and `ktool_utils`.

---

## v2.0.1 — Apps Store Resilience, Loading Animations & MasterFlow CI

### Added
- **Animated Loading Spinners:** Rotating `Icon::Loader` indicators in `apps/ktool/src/screen/app_store.rs` during active IPA downloads and app icon fetches.
- **Extended Compatible JSON Schema Support:** Generic alias handling in `apps/ktool/src/sources.rs` for custom HTTPS sources (`META.repoName`, `ipawebsite`, `bundleID`/`bundleIdentifier`, `icon`/`iconURL`, `versionDate`/`fullDate`, `down`/`downloadURL`, `versions: null`, `screenshotURLs: null`, and blank/non-HTTPS `downloadURL` fallback to HTTPS `down`).
- **Automated / Input-Controlled Versioning (`MasterFlow`):** Added `.github/scripts/set-version.py` (Python 3.x compatible) and `workflow_dispatch` inputs (`mode`, `bump_version`, `version`, `commit_version_bump`, `prerelease`, `draft`, `macos_runner`).
- **Shared macOS Packaging Script:** Extracted `.github/scripts/build-macos.sh` with `macos-15` default pool and automatic fallback to `macos-26` on queue timeout.
- **Visual Documentation:** Added live `kTool` screenshot, custom animated SVG hero banner, signing pipeline diagram, and tech-stack card in `docs/`.

### Fixed
- **Flat-Entry Version Loss on Deduplication:** Fixed `deduplicate_apps` so flat entries without a `versions[]` array seed their initial version before merging duplicates with the same `bundleIdentifier` (also preserves `developer` from duplicates when blank).
- **Windows Installer Smoke Test:** Updated `package/windows/test-installer.ps1` to wait for `explorer.exe` spawn and binary unlock before updating/uninstalling, with exact exit-code reporting.
- **Windows x86 Cross-Compile:** Selected `i686-w64-mingw32` vs `x86_64-w64-mingw32` dynamically in `apps/ktool/build.rs`.
- **Release Tag Creation:** Switched `publish-release` to create tags via the GitHub Releases API (`target_commitish`) instead of `git push origin "$TAG"` so `GITHUB_TOKEN` never hits `workflows` permission errors.
- **Python 3.12 CI Compatibility:** Replaced `Path.read_text(..., newline="")` with `path.open(..., newline="")` in `.github/scripts/set-version.py`.
- **Release Notes & Title:** Improved categorized release notes and title formatting in `.github/workflows/master.yml`.

### Changed
- **Manual-Only CI/CD:** `MasterFlow` now runs strictly via `workflow_dispatch` (no automatic `push` or `pull_request` triggers).
- **Settings Label:** Updated custom source URL label to `HTTPS Source URL (AltStore / SideStore / KSign / compatible JSON)`.

---

## v2.0.0 — kTool (IPA Installer)

Initial open-source release of **kTool**, redesigned and restructured from the ground up in Rust + `iced` 0.14.

### Highlights
- **Rebranded & Restructured Workspace:** Organized into `apps/ktool`, `apps/ktool-cli`, `crates/ktool_core`, `crates/ktool_store`, `crates/ktool_utils`, and `crates/ktool_gestalt`, with reverse-DNS app ID `io.github.nkalam.kTool`.
- **Non-Mandatory Apple ID Signing:** Offline `.p12` + `.mobileprovision`, App Store Connect `.p8` API keys, pure-Rust RSA-2048 CSR/`.p12` builder, Ad-Hoc signing, Direct / No-Modify install, and optional Apple ID with 2FA + 7-day auto-refresh.
- **Dynamic Apps Store:** 4 live-verified open-source/emulator HTTPS JSON repos with real cached rounded icons, App Details modal, search, source & category filters, version picker, and full CRUD management inside **Settings → Sources**.
- **Vector SVG Icons & Smooth Animations:** Lucide stroke SVGs, embedded kTool squircle logo, theme swatch cards (`System` / `Dark` / `Light`), pulsing device indicators, and ease-out screen transitions with zero idle CPU usage.
- **Redesigned 5-Tab Settings:** Clean tabbed Settings with WCAG AA contrast verified across Light and Dark themes.
- **Accurate iOS Error Diagnostics:** Actionable guidance for `0xe8008015`–`0xe8008021` plus automatic `misagent` provisioning profile installation before app upload.
- **Consolidated Cross-Platform Packaging:** Unified CI/CD into `.github/workflows/master.yml` (`MasterFlow`) producing Linux `.deb`/`.rpm`/`.pkg.tar.zst`/`.appimage`/`.tar.gz`, macOS `arm64`/`x86_64` `.dmg`/`.zip`, Windows `x86_64`/`x86`/`arm64` `-setup.exe`/`-portable.exe`/`.zip`, `ktool-cli`, `SHA256SUMS.txt`, and SLSA build provenance.
