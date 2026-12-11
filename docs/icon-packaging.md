# Icon packaging

How kbox's app icon gets from the SVG source into builds and releases. The design lives in `icons/kbox-wordmark-tile.svg`; everything else is generated from it.

## Requirements

Building the icon sets needs a few standard tools. Most systems already have the last two; only the first one usually needs installing.

- **`rsvg-convert`** — renders the SVG to PNGs. Install with Homebrew on macOS (`brew install librsvg`) or apt on Debian/Ubuntu (`sudo apt install librsvg2-bin`).
- **`python3`** — builds the Windows `.ico` file from the rendered PNGs. Any recent version works; no packages needed.
- **`iconutil`** — builds the macOS `.icns`. Built into macOS; on Linux and Windows this step is skipped automatically.

## Generating

Run from the repo root:

```
./icons/build-icons.sh [source.svg]
```

The optional argument overrides the source SVG; by default it uses the tile wordmark. The script writes everything into `icons/app/`:

- `macos/kbox.icns` — the macOS app bundle icon. **Committed**, since Windows CI and macOS bundling both need it without running the pipeline.
- `windows/kbox.ico` — the Windows executable icon, embedded by `kbox-desktop/build.rs`. **Committed** for the same reason.
- `linux/` — hicolor icon theme, a flat `kbox.png`, and a `kbox.desktop` entry. Gitignored; regenerated on demand by packaging.

## How each platform uses them

- **Windows** — nothing to run: `build.rs` embeds the ico into every `kbox.exe` build, debug included.
- **macOS** — the icon belongs to the `.app` bundle, not the binary. `scripts/bundle-macos.sh` assembles `kbox.app` with the icon and the session runner inside `Contents/Resources`. To see the icon during development, bundle the debug binary and `open` the app instead of using `cargo run`.
- **Linux** — `scripts/install-linux.sh` installs the binary, icons and desktop entry into `~/.local` without sudo. Run it once and desktop environments pick up the icon. The same script ships as `install.sh` inside the release tar.gz.

## Changing the logo

Update the SVG, rerun the script, and commit the SVG together with the regenerated `kbox.icns` and `kbox.ico`. The Linux output needs no commits.
