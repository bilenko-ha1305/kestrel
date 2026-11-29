#!/usr/bin/env bash
# Builds dist/Kestrel-<version>-linux-<arch>.tar.gz: binary, icon, .desktop entry, installer.
set -euo pipefail
cd "$(dirname "$0")/.."

VERSION="${1:-$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)}"
VERSION="${VERSION#v}"
ARCH="$(uname -m | sed 's/x86_64/x64/;s/aarch64/arm64/')"
NAME="Kestrel-$VERSION-linux-$ARCH"
OUT="dist/$NAME"

cargo build --release --locked
rm -rf "$OUT"
mkdir -p "$OUT"
cp target/release/kestrel "$OUT/"
cp assets/icon.png "$OUT/kestrel.png"
cat > "$OUT/kestrel.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=Kestrel
Comment=Git client with Claude Code
Exec=kestrel %F
Icon=kestrel
Terminal=false
Categories=Development;RevisionControl;
StartupWMClass=kestrel
DESKTOP
cat > "$OUT/install.sh" <<'INSTALL'
#!/bin/sh
# Installs Kestrel for the current user (~/.local).
set -e
cd "$(dirname "$0")"
mkdir -p ~/.local/bin ~/.local/share/applications ~/.local/share/icons/hicolor/256x256/apps
install -m 755 kestrel ~/.local/bin/kestrel
install -m 644 kestrel.png ~/.local/share/icons/hicolor/256x256/apps/kestrel.png
sed "s|^Exec=kestrel|Exec=$HOME/.local/bin/kestrel|" kestrel.desktop > ~/.local/share/applications/kestrel.desktop
echo "Installed. Launch Kestrel from your app menu or run ~/.local/bin/kestrel"
INSTALL
chmod +x "$OUT/install.sh"
tar -C dist -czf "dist/$NAME.tar.gz" "$NAME"
echo "dist/$NAME.tar.gz"
