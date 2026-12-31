# Broom macOS DMG — "Drag to Applications" (design board: macOS V3)

Background artwork and layout for the Broom Desktop `.dmg`. The DMG is built by Tauri's built-in
DMG bundler (`npx @tauri-apps/cli@2 build --bundles dmg` in `app/`, see `.github/workflows/desktop.yml`).
macOS draws the real `Broom.app` icon and the `Applications` symlink on top of this background at the
positions below.

## Files

| File | Size | Purpose |
| --- | --- | --- |
| `background.png` | 660 × 420 | 1x background. **This is the file Tauri copies into the DMG** (`.background/background.png`). |
| `background@2x.png` | 1320 × 840 | 2x (Retina) version of the same artwork. See "Retina" below. |
| `src/make_background.py` | — | Source of the artwork (pycairo, vector, no external images). Re-run to regenerate both PNGs. |

Regenerate:

```sh
python packaging/macos/dmg/src/make_background.py
```

Fonts baked into the image: Segoe UI (headline, subline, wordmark) and Consolas (mono labels). Both are
drawn with the same coordinates at 1x and 2x, so the two files match.

No `VolumeIcon.icns` is shipped: `.icns` needs `iconutil` (macOS). Tauri's DMG bundler already creates an
icns from the app icons and passes it as `--volicon`, so the mounted volume gets the Broom icon anyway.
The CLI tarball DMG (`packaging/macos/make-dmg.sh`) is unchanged and still uses its own window.

## Layout (points, origin = top-left of the window content)

| Slot | x | y | Notes |
| --- | --- | --- | --- |
| `Broom.app` icon | 180 | 170 | Finder draws the app icon (128 px) here; soft blue light pool in the background is centred on this point (radius 104). |
| `Applications` folder | 480 | 170 | Finder draws the Applications symlink here; soft warm light pool (radius 104). |

Both positions are symmetric around the 660 px window width (330 ± 150) and match Tauri's default DMG
positions (`appPosition 180,170` / `applicationFolderPosition 480,170`). The background keeps the area
under the icons free of artwork: headline + subline sit above y ≈ 106, the dotted arrow with the
"DRAG TO INSTALL" label sits between the two icon slots (x 266–404, y 159–201), and all footer text
ends above y = 370 so a Finder title bar can never clip it.

Artwork tokens: background `#182034 → #101627 → #0a0d17`, accent `#7ea8e8`, accent2 `#e0b278`,
bright text `#f3f6ff`, mono hint `#8d98b9`, dot lattice 18 px grid at 6 % white.

## Required `tauri.conf.json` (parent to add)

Put the two PNGs where the bundler can reach them. The Tauri CLI changes its working directory to the
`src-tauri` folder before bundling and the DMG bundler resolves `background` against that directory, so
copy the files to `app/src-tauri/dmg/` and reference `dmg/background.png`:

```sh
mkdir -p app/src-tauri/dmg
cp packaging/macos/dmg/background.png packaging/macos/dmg/background@2x.png app/src-tauri/dmg/
```

```json
"bundle": {
  "macOS": {
    "dmg": {
      "background": "dmg/background.png",
      "windowSize": { "width": 660, "height": 420 },
      "appPosition": { "x": 180, "y": 170 },
      "applicationFolderPosition": { "x": 480, "y": 170 }
    }
  }
}
```

(`windowPosition` is optional; leave it out so macOS places the window itself.)

Alternative without copying: `"background": "../../packaging/macos/dmg/background.png"` — it resolves to
the same file from `app/src-tauri/`, but keeping a copy under `app/src-tauri/dmg/` keeps the Tauri
project self-contained.

### Retina

Tauri's bundled `bundle_dmg` script copies **only** the configured background file into the mounted
image (`cp "$BACKGROUND_FILE" "$MOUNT_DIR/.background/$BACKGROUND_FILE_NAME"`). It does not copy a
`@2x` companion. `background@2x.png` is therefore included for parity/future use: to get a crisp Retina
window, the release workflow would have to copy it next to `background.png` inside `.background/` after
mounting (Finder then picks `background.png` / `background@2x.png` automatically). Without that step
macOS upscales the 1x background on Retina displays — still correct, slightly softer.

## State coverage of this design

The drag-to-Applications window is the whole install UI (the happy path is just drag and drop): welcome
copy, arrow and hint are on the background. There is no progress screen (Finder copies silently), and
uninstall is "drag Broom to the Trash" — the app's own uninstall/update flows live inside Broom Desktop
(Settings → update check; quit and move to Trash). The design board's extra sheet states (options,
update, uninstall) are not part of the DMG artwork.

## Verification

- Rendered on Windows with pycairo; PNG IHDR checked with Pillow: `background.png` 660×420 RGB,
  `background@2x.png` 1320×840 RGB.
- Both images inspected visually (text not clipped, arrow centred between the two light pools, footer
  above y = 370).
- Not verified: the real Finder window on macOS (window/icon placement, background clipping by the
  title bar, Retina rendering). Check on a Mac with `cd app && npx @tauri-apps/cli@2 build --bundles dmg`
  and open the resulting `.dmg`.
