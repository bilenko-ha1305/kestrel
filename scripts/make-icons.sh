#!/usr/bin/env bash
# Regenerates the app icons from assets/logo.svg (run after editing the logo).
# Needs resvg on PATH: cargo install resvg
# Outputs (committed, so CI doesn't need resvg):
#   assets/Kestrel.icns  - macOS app bundle icon
#   assets/icon.png      - 256px window / Dock icon when running outside the bundle
set -euo pipefail
cd "$(dirname "$0")/.."

SET="$(mktemp -d)/Kestrel.iconset"
mkdir -p "$SET"
for s in 16 32 128 256 512; do
  resvg -w "$s" assets/logo.svg "$SET/icon_${s}x${s}.png"
  resvg -w $((s * 2)) assets/logo.svg "$SET/icon_${s}x${s}@2x.png"
done
iconutil -c icns "$SET" -o assets/Kestrel.icns
resvg -w 256 assets/logo.svg assets/icon.png
echo "assets/Kestrel.icns assets/icon.png"
