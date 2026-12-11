# Icon packaging

The source app icon is `icons/kbox-wordmark-tile.svg`, per-platform icons are generated from it.

## Requirements

Building the icon sets needs a few standard tools. Most systems already have the last two; only the first one usually needs installing.

### `rsvg-convert`

Renders the SVG to PNGs.

Install with Homebrew on macOS:
```
brew install librsvg
```

### `python3` (only for Windows)

Builds the Windows `.ico` file from the rendered PNGs. Any recent version works, no packages needed.

### `iconutil`

Builds the macOS `.icns`. Already built into macOS.

## Generating

Run from the repo root:

```
./icons/build-icons.sh [source.svg]
```

The optional argument overrides the source SVG; by default it uses the tile wordmark. The script writes everything into `icons/app/`:

- `macos/kbox.icns`: the macOS app bundle icon.
- `windows/kbox.ico`: the Windows executable icon, embedded by `kbox-desktop/build.rs`.

## How each platform uses them

- **Windows**: automatically. `build.rs` embeds the ico into every `kbox.exe` build.
- **macOS**: the icon belongs to the `.app` bundle, not the binary. `scripts/bundle-macos.sh` assembles `kbox.app` with the icon and the session runner inside `Contents/Resources`.

## Changing the logo

Update the SVG, rerun the script, and commit the SVG together with the regenerated `kbox.icns` and `kbox.ico`.
