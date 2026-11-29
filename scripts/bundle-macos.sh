#!/usr/bin/env bash
# Builds "Kestrel.app" and a zip of it in dist/.
#   scripts/bundle-macos.sh [version]          # this Mac's architecture
#   UNIVERSAL=1 scripts/bundle-macos.sh 1.2.3  # arm64 + x86_64 (needs both rustup targets)
set -euo pipefail
cd "$(dirname "$0")/.."

VERSION="${1:-$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)}"
VERSION="${VERSION#v}"
BIN=kestrel
APP="dist/Kestrel.app"

if [[ "${UNIVERSAL:-0}" == 1 ]]; then
  for t in aarch64-apple-darwin x86_64-apple-darwin; do
    cargo build --release --locked --target "$t"
  done
  mkdir -p target/universal
  lipo -create -output "target/universal/$BIN" \
    "target/aarch64-apple-darwin/release/$BIN" "target/x86_64-apple-darwin/release/$BIN"
  EXE="target/universal/$BIN"
  ARCH=universal
else
  cargo build --release --locked
  EXE="target/release/$BIN"
  ARCH="$(uname -m)"
fi

rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$EXE" "$APP/Contents/MacOS/$BIN"
cp assets/Kestrel.icns "$APP/Contents/Resources/Kestrel.icns"
cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>Kestrel</string>
  <key>CFBundleDisplayName</key><string>Kestrel</string>
  <key>CFBundleIdentifier</key><string>app.kestrel.desktop</string>
  <key>CFBundleExecutable</key><string>$BIN</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleIconFile</key><string>Kestrel</string>
  <key>CFBundleShortVersionString</key><string>$VERSION</string>
  <key>CFBundleVersion</key><string>$VERSION</string>
  <key>LSMinimumSystemVersion</key><string>11.0</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSAppleEventsUsageDescription</key><string>Kestrel opens Terminal to sign in to Claude Code.</string>
</dict>
</plist>
PLIST
# Ad-hoc signature so Apple Silicon will run it; not notarized.
codesign --force --deep --sign - "$APP"

ZIP="dist/Kestrel-$VERSION-macos-$ARCH.zip"
rm -f "$ZIP"
ditto -c -k --keepParent "$APP" "$ZIP"
echo "$ZIP"
