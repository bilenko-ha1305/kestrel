---
name: kestrel-icons
description: Change the Kestrel logo/app icon - edit assets/logo.svg, preview it at large and small sizes, and regenerate the macOS .icns, Windows .ico and window PNG. Use when asked to change, tweak or regenerate the app icon or logo.
---

# Change the app icon

`assets/logo.svg` is the source: a 1024×1024 canvas with the macOS icon tile (824×824 at offset 100,
corner radius 186), a blue gradient and a white kestrel in flight. Everything else is generated and
committed so CI doesn't need SVG tools:

| File | Used for |
|---|---|
| `assets/Kestrel.icns` | macOS app bundle (`scripts/bundle-macos.sh`) |
| `assets/kestrel.ico` | Windows `.exe` icon (`build.rs`) |
| `assets/icon.png` | window icon at runtime (`main.rs`) and the Linux `.desktop` icon |

## Steps

1. Install the renderer once: `cargo install resvg` (or into a scratch dir with `--root`, then put its
   `bin` on `PATH`).
2. Edit `assets/logo.svg`.
3. Preview, and look at each PNG with the Read tool:
   ```sh
   resvg -w 512 assets/logo.svg /tmp/logo-512.png
   resvg -w 32 assets/logo.svg /tmp/logo-32.png && sips -z 128 128 /tmp/logo-32.png --out /tmp/logo-32x4.png
   ```
   Check that it reads as a bird at 32 px. Keep shapes bold and simple, and keep contrast between the
   bird and the tile (dark wingtips must not blend into the blue).
4. Regenerate: `scripts/make-icons.sh`. It writes all three files; `.ico` packing is done by
   `scripts/png2ico.py`.
5. Verify: `file assets/kestrel.ico` lists 7 sizes; `sips -s format png assets/Kestrel.icns --out
   /tmp/i.png` gives 1024 px; rebuild with `scripts/bundle-macos.sh`.
6. macOS may cache the old icon for an app at the same path; moving the app or restarting the Dock
   refreshes it.
