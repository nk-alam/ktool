#!/usr/bin/env bash
set -euo pipefail

# Build a Debian/Ubuntu .deb package for kTool (GUI + CLI + desktop + hicolor icons).
# Usage: package/linux/build-deb.sh [VERSION] [ARCH] [BIN_DIR] [OUT_DIR]
#   VERSION : e.g. 2.0.0 (defaults to Cargo.toml workspace version)
#   ARCH    : amd64 | arm64 (auto-detected from uname -m)
#   BIN_DIR : directory containing ktool and ktool-cli (default: target/release)
#   OUT_DIR : output directory for the .deb file (default: dist)

REPO_ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
APP_ID="io.github.nkalam.kTool"

VERSION="${1:-$(awk '/\[workspace.package\]/,/^$/' "$REPO_ROOT/Cargo.toml" | sed -nE 's/^version *= *"([^"]*)".*/\1/p')}"
RAW_ARCH="${2:-$(uname -m)}"
case "$RAW_ARCH" in
  x86_64|amd64) DEB_ARCH="amd64" ;;
  aarch64|arm64) DEB_ARCH="arm64" ;;
  armv7l|armhf) DEB_ARCH="armhf" ;;
  *) echo "Unsupported Debian architecture: $RAW_ARCH" >&2; exit 1 ;;
esac

BIN_DIR="${3:-$REPO_ROOT/target/release}"
OUT_DIR="${4:-$REPO_ROOT/dist}"
mkdir -p "$OUT_DIR"

if [[ ! -x "$BIN_DIR/ktool" ]]; then
  echo "Missing executable: $BIN_DIR/ktool" >&2
  exit 1
fi
if [[ ! -x "$BIN_DIR/ktool-cli" ]]; then
  echo "Missing executable: $BIN_DIR/ktool-cli" >&2
  exit 1
fi

STAGE="$(mktemp -d)"
chmod 0755 "$STAGE"
trap 'rm -rf "$STAGE"' EXIT

mkdir -p \
  "$STAGE/DEBIAN" \
  "$STAGE/usr/bin" \
  "$STAGE/usr/share/applications" \
  "$STAGE/usr/share/doc/ktool"

# Copy binaries (strip only if strip is present and matches arch)
install -m 755 "$BIN_DIR/ktool" "$STAGE/usr/bin/ktool"
install -m 755 "$BIN_DIR/ktool-cli" "$STAGE/usr/bin/ktool-cli"
if command -v strip >/dev/null 2>&1; then
  strip --strip-unneeded "$STAGE/usr/bin/ktool" "$STAGE/usr/bin/ktool-cli" 2>/dev/null || true
fi

# Desktop entry & hicolor icon theme
install -m 644 "$REPO_ROOT/package/linux/$APP_ID.desktop" \
  "$STAGE/usr/share/applications/$APP_ID.desktop"

for sz in 16 32 48 64 128 256 512; do
  src="$REPO_ROOT/package/linux/icons/hicolor/${sz}x${sz}/apps/$APP_ID.png"
  if [[ -f "$src" ]]; then
    install -Dm644 "$src" "$STAGE/usr/share/icons/hicolor/${sz}x${sz}/apps/$APP_ID.png"
  fi
done

# Documentation & MIT license
install -m 644 "$REPO_ROOT/LICENSE" "$STAGE/usr/share/doc/ktool/copyright"
install -m 644 "$REPO_ROOT/README.md" "$STAGE/usr/share/doc/ktool/README.md"

INSTALLED_SIZE="$(du -sk "$STAGE/usr" | awk '{print $1}')"

cat > "$STAGE/DEBIAN/control" <<EOF
Package: ktool
Version: ${VERSION}
Section: utils
Priority: optional
Architecture: ${DEB_ARCH}
Installed-Size: ${INSTALLED_SIZE}
Maintainer: Nk Alam <84551080+nk-alam@users.noreply.github.com>
Homepage: https://github.com/nk-alam/ktool
Depends: libc6, libglib2.0-0t64 | libglib2.0-0, libgtk-3-0t64 | libgtk-3-0, libsecret-1-0, libxkbcommon0, libayatana-appindicator3-1 | libappindicator3-1
Recommends: usbmuxd, libplist-utils, ca-certificates
Description: kTool — IPA Installer (iOS signer, sideloader & dynamic Apps Store)
 Cross-platform open-source iOS IPA signer, installer, and dynamic Apps Store
 built in Rust and iced. Supports offline .p12 + .mobileprovision certificates,
 App Store Connect API (.p8), built-in RSA-2048 CSR and .p12 creation, Ad-Hoc
 signing, direct install, and optional Apple ID with 2FA and 7-day refresh.
 Also ships the ktool-cli headless command-line tool.
EOF

cat > "$STAGE/DEBIAN/postinst" <<'EOF'
#!/bin/sh
set -e
if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database -q /usr/share/applications || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -q -f -t /usr/share/icons/hicolor || true
fi
EOF
chmod 755 "$STAGE/DEBIAN/postinst"

cat > "$STAGE/DEBIAN/postrm" <<'EOF'
#!/bin/sh
set -e
if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database -q /usr/share/applications || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -q -f -t /usr/share/icons/hicolor || true
fi
EOF
chmod 755 "$STAGE/DEBIAN/postrm"

OUT_FILE="$OUT_DIR/kTool_${VERSION}_${DEB_ARCH}.deb"
dpkg-deb --root-owner-group --build "$STAGE" "$OUT_FILE"
echo "Built Debian package: $OUT_FILE ($(du -h "$OUT_FILE" | awk '{print $1}'))"
dpkg-deb --info "$OUT_FILE"
