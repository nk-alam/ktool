#!/usr/bin/env bash
set -euo pipefail

# Build, bundle, sign, (optionally) notarize, and package kTool + ktool-cli
# for both arm64 and x86_64 macOS targets on a single runner.
: "${VERSION:?VERSION must be set}"
: "${BUNDLE_NAME:=kTool}"
: "${IDENTITY:=-}"
: "${HAS_NOTARY_LOGIN:=false}"

# Release binaries are stripped below and .dSYM bundles are not shipped;
# skipping full debuginfo/dsymutil cuts dual-arch CI build time substantially.
export CARGO_PROFILE_RELEASE_DEBUG=0
export CARGO_PROFILE_RELEASE_SPLIT_DEBUGINFO=off

mkdir -p dist/out
for PAIR in "aarch64-apple-darwin:arm64" "x86_64-apple-darwin:x86_64"; do
  TARGET="${PAIR%%:*}"
  ARCH="${PAIR##*:}"
  echo "=== Building macOS ${ARCH} (${TARGET}) ==="
  cargo build --bins --workspace --release --target "$TARGET" --locked

  cp "target/${TARGET}/release/ktool" "dist/ktool-macos-${ARCH}"
  cp "target/${TARGET}/release/ktool-cli" "dist/ktool-cli-macos-${ARCH}"
  tar -czf "dist/out/ktool-cli-macos-${ARCH}.tar.gz" -C dist "ktool-cli-macos-${ARCH}"

  rm -rf dist/dmg "dist/${BUNDLE_NAME}.app"
  mkdir -p dist/dmg
  cp -R "package/macos/${BUNDLE_NAME}.app" "dist/${BUNDLE_NAME}.app"
  cp "dist/ktool-macos-${ARCH}" "dist/${BUNDLE_NAME}.app/Contents/MacOS/ktool"
  chmod +x "dist/${BUNDLE_NAME}.app/Contents/MacOS/ktool"
  strip "dist/${BUNDLE_NAME}.app/Contents/MacOS/ktool"
  /usr/libexec/PlistBuddy -c "Set :CFBundleShortVersionString ${VERSION}" "./dist/${BUNDLE_NAME}.app/Contents/Info.plist"
  /usr/libexec/PlistBuddy -c "Set :CFBundleVersion ${VERSION}" "./dist/${BUNDLE_NAME}.app/Contents/Info.plist"

  mv "dist/${BUNDLE_NAME}.app" dist/dmg/
  codesign --deep --force --options runtime \
    --sign "$IDENTITY" "dist/dmg/${BUNDLE_NAME}.app"

  ditto -c -k --sequesterRsrc --keepParent \
    "dist/dmg/${BUNDLE_NAME}.app" \
    "dist/out/${BUNDLE_NAME}-macos-${ARCH}.zip"

  create-dmg \
    --volname "${BUNDLE_NAME}" \
    --background "package/macos/background.png" \
    --window-pos 200 120 \
    --window-size 660 400 \
    --icon-size 128 \
    --icon "${BUNDLE_NAME}.app" 180 205 \
    --hide-extension "${BUNDLE_NAME}.app" \
    --app-drop-link 480 205 \
    "dist/out/${BUNDLE_NAME}-macos-${ARCH}.dmg" dist/dmg

  if [[ "$HAS_NOTARY_LOGIN" == "true" ]]; then
    xcrun notarytool submit "dist/out/${BUNDLE_NAME}-macos-${ARCH}.dmg" \
      --apple-id "${APPLE_ID_EMAIL}" \
      --password "${APPLE_ID_PASSWORD}" \
      --team-id "${APPLE_ID_TEAM}" --wait
    xcrun stapler staple "dist/out/${BUNDLE_NAME}-macos-${ARCH}.dmg"
  fi
done

ls -lh dist/out/
