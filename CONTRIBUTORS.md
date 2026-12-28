# Creators, Credits & Contributors

kTool builds on the work of generous open-source creators, maintainers, and community reporters. Thank you to everyone who made cross-platform iOS sideloading possible.

## Original Creators (Upstream Foundation)

| Person | Contribution |
| --- | --- |
| **Samara M** ([@khcrysalis](https://github.com/khcrysalis) / [@claration](https://github.com/claration)) | Original creator and lead developer of **Impactor** (*formerly PlumeImpactor*), whose MIT-licensed Rust architecture powers kTool ([`LICENSE`](LICENSE)). |
| **Paige** | Original icon design and Flatpak packaging in upstream *Impactor*. |

## Core Upstream Open-Source Projects

| Project / Author | Role in kTool |
| --- | --- |
| [**idevice**](https://github.com/jkcoxson/idevice) — Jackson Coxson ([@jkcoxson](https://github.com/jkcoxson)) | Pure-Rust iOS USB / Wi-Fi device communication, `installd`, `misagent`, and lockdown services. |
| [**apple-codesign**](https://github.com/indygreg/apple-platform-rs) — Gregory Szorc ([@indygreg](https://github.com/indygreg)) | Pure-Rust Apple code signing & Mach-O signature builder (vendored fork in `3rdparty/apple-codesign-0.29.0`, MPL-2.0). |
| [**omnisette**](https://github.com/SideStore/omnisette) — SideStore contributors | Anisette v3 client used during Apple GrandSlam authentication (vendored fork in `3rdparty/omnisette`, MPL-2.0). |
| [**SideStore**](https://github.com/SideStore/SideStore) & [**AltStore**](https://github.com/altstoreio/AltStore) | GrandSlam authentication references, Anisette ecosystem, and repository JSON feed specification. |
| [**zsign**](https://github.com/zhlynn/zsign) | Reference for `.p12` + `.mobileprovision` signing, extension handling, and entitlement rules. |
| [**Feather**](https://github.com/khcrysalis/Feather) / **KSign** / **ESign** | Inspiration for offline certificate management, live OCSP status, and dynamic source catalogs. |
| **gms.py · isideload · Sideloader · PyDunk** | Upstream Apple GrandSlam / Developer API protocol references credited by *Impactor*. |
| [**iced**](https://iced.rs) · **wgpu** · **Lucide Icons** | Cross-platform native Rust GUI, GPU rendering, and MIT vector iconography. |
| [**rust-i18n**](https://github.com/longbridge/rust-i18n) · [**nFPM**](https://nfpm.goreleaser.com) | Localization (15 languages) and RPM / Arch Linux packaging. |

## Maintainer

- **Nk Alam** ([@nk-alam](https://github.com/nk-alam)) — kTool maintainer, UI/UX redesign, offline `.p12` / `.p8` / CSR / pure-Rust OCSP signing, dynamic Apps Store, and cross-platform MasterFlow releases.

## Community Contributors & Reporters

- **[@seyed-sabbagh](https://github.com/seyed-sabbagh)** — Reported Apple ID SRP `-20970` ([Issue #1](https://github.com/nk-alam/ktool/issues/1)), leading to `s2k_fo` protocol derivation, email whitespace trimming, and accurate `-20970` diagnostics.

---

## Want to Join This List?

Every meaningful contribution counts — code, bug reports, translations, packaging, docs, and testing across OSes:

- Browse [**Good First Issues**](https://github.com/nk-alam/ktool/labels/good%20first%20issue) and [**Help Wanted**](https://github.com/nk-alam/ktool/labels/help%20wanted)
- Ask questions or pitch ideas in [**GitHub Discussions**](https://github.com/nk-alam/ktool/discussions)
- Read [`.github/CONTRIBUTING.md`](.github/CONTRIBUTING.md) before opening a PR
