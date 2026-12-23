# Contributing to kTool

Thank you for helping improve **kTool — IPA Installer**!

## Guidelines

1. **Keep changes focused and verifiable:** Run tests and confirm zero new compiler warnings before opening a pull request.
2. **No private/leaked enterprise certificates, piracy repositories, or Apple security bypasses:** Default Apps Store sources must be legitimate, public, open-source repositories.
3. **Never commit credentials, `.p12`, `.p8`, `.mobileprovision`, or personal tokens.**
4. **Preserve upstream license attributions** in `LICENSE` and credits.

## Workspace Layout

| Path | Role |
| --- | --- |
| `apps/plumeimpactor` | Desktop GUI (`iced`) |
| `apps/plumesign` | CLI tool |
| `crates/plume_core` | Auth, 2FA, ASC REST API, CSR/`.p12`/`.mobileprovision`, Mach-O utilities |
| `crates/plume_store` | Config store, OS keyring credential metadata, Apps Store source configs |
| `crates/plume_utils` | Package extraction, bundle modification, signing orchestration, `idevice` |
| `3rdparty/decompress` | Archive extraction helpers |

## Development Checks

```bash
# Run tests
cargo test --workspace --exclude omnisette --exclude plume_gestalt

# Build release binaries
cargo build --bins --workspace --release
```

Open bugs and feature ideas at <https://github.com/nk-alam/ktool/issues>.
