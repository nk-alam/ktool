# Creators, Credits & Contributors

> **Quick links:** [Original Creators](#original-creators) · [Upstream Projects](#upstream-projects) · [Maintainer](#maintainer) · [Community Contributors](#community-contributors) · [Join This List](#join-this-list)

**kTool** exists thanks to generous open-source creators, library authors, and community members who made cross-platform iOS sideloading accessible to everyone.

---

## Original Creators

| Creator | Attribution |
| --- | --- |
| **Samara M** ([@khcrysalis](https://github.com/khcrysalis) / [@claration](https://github.com/claration)) | Original creator and lead developer of **Impactor** (*formerly PlumeImpactor*), whose MIT-licensed Rust architecture forms the foundation of kTool ([`LICENSE`](LICENSE)). |
| **Paige** | Original icon design and Flatpak packaging in upstream *Impactor*. |

## Upstream Projects

| Project / Author | Role in kTool |
| --- | --- |
| [**idevice**](https://github.com/jkcoxson/idevice) — Jackson Coxson ([@jkcoxson](https://github.com/jkcoxson)) | Pure-Rust iOS USB / Wi-Fi communication, `installd`, `misagent`, and lockdown services. |
| [**apple-codesign**](https://github.com/indygreg/apple-platform-rs) — Gregory Szorc ([@indygreg](https://github.com/indygreg)) | Pure-Rust Apple code signing & Mach-O signature builder (vendored in `3rdparty/apple-codesign-0.29.0`, MPL-2.0). |
| [**omnisette**](https://github.com/SideStore/omnisette) — SideStore contributors | Anisette v3 client for Apple GrandSlam authentication (vendored in `3rdparty/omnisette`, MPL-2.0). |
| [**SideStore**](https://github.com/SideStore/SideStore) & [**AltStore**](https://github.com/altstoreio/AltStore) | GrandSlam authentication references, Anisette ecosystem, and repository JSON feed specification. |
| [**zsign**](https://github.com/zhlynn/zsign) | Reference for `.p12` + `.mobileprovision` signing, extension handling, and entitlement rules. |
| [**Feather**](https://github.com/khcrysalis/Feather) / **KSign** / **ESign** | Inspiration for offline certificate management, live OCSP checks, and dynamic source catalogs. |
| **gms.py · isideload · Sideloader · PyDunk** | Upstream Apple GrandSlam / Developer API protocol references credited by *Impactor*. |
| [**iced**](https://iced.rs) · **wgpu** · [**Lucide Icons**](https://lucide.dev) | Cross-platform native Rust GUI, GPU rendering, and MIT vector iconography. |
| [**rust-i18n**](https://github.com/longbridge/rust-i18n) · [**nFPM**](https://nfpm.goreleaser.com) | Localization (15 languages) and RPM / Arch Linux packaging. |

## Maintainer

| Maintainer | Focus |
| --- | --- |
| **Nk Alam** ([@nk-alam](https://github.com/nk-alam)) | kTool maintainer — UI/UX redesign, Apple ID-first login & 2FA flow, offline `.p12`/`.p8`/CSR & pure-Rust OCSP signing, dynamic Apps Store, and `MasterFlow` cross-platform releases. |

## Community Contributors

| Contributor | Contribution |
| --- | --- |
| **[@seyed-sabbagh](https://github.com/seyed-sabbagh)** | Reported Apple ID SRP `-20970` ([Issue #1](https://github.com/nk-alam/ktool/issues/1)), leading to `s2k_fo` protocol derivation, email whitespace trimming, and accurate `-20970` diagnostics in `v2.0.3`. |

---

## Join This List

Every meaningful contribution earns credit here — code, bug reports, translations, packaging, docs, and cross-OS testing:

| Step | Link |
| --- | --- |
| **Pick a starter issue** | [`good first issue`](https://github.com/nk-alam/ktool/labels/good%20first%20issue) · [`help wanted`](https://github.com/nk-alam/ktool/labels/help%20wanted) |
| **Discuss an idea** | [GitHub Discussions](https://github.com/nk-alam/ktool/discussions) |
| **Read the guide** | [`.github/CONTRIBUTING.md`](.github/CONTRIBUTING.md) |
