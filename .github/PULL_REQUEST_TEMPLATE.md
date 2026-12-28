## Summary

<!-- Briefly explain what this PR changes and why. -->

## Related Issue

<!-- e.g., Fixes #123 or Refs #45 (remove if not applicable). -->

## Type of Change

- [ ] Bug fix
- [ ] New feature
- [ ] UI / UX, theme, or animation improvement
- [ ] Signing, auth, or device compatibility
- [ ] Translations (`locales/`)
- [ ] Documentation / packaging / CI (`MasterFlow`)

## Verification

<!-- Note which OS/arch you tested on and paste brief results or screenshots for UI changes. -->

- [ ] `cargo check --bins --workspace --locked` passes with zero new warnings
- [ ] `cargo test --workspace --exclude omnisette --exclude ktool_gestalt --locked` passes
- [ ] Tested affected flow manually (specify OS / arch / signing method):

## Contributor Checklist

- [ ] No secrets, Apple IDs, `.p12`/`.p8`/`.mobileprovision` files, UDIDs, or cracked app sources added
- [ ] Kept MIT copyright headers and non-destructive config/keyring migration intact
- [ ] Updated `CHANGELOG.md` / docs if behavior, defaults, or CLI flags changed
- [ ] Screenshots attached for visible UI changes (no version text baked into assets)
