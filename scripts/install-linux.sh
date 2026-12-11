#!/usr/bin/env bash
# Install kbox with desktop integration (no sudo). Run from an extracted release
# archive — kbox, session-runner/, hicolor/ and kbox.desktop must sit next to it.
# Usage: install.sh [--prefix DIR] [--uninstall]   (default prefix: ~/.local)
set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PREFIX="$HOME/.local"
UNINSTALL=0
while [ $# -gt 0 ]; do
  case "$1" in
    --prefix) PREFIX="$2"; shift 2 ;;
    --uninstall) UNINSTALL=1; shift ;;
    *) echo "unknown option: $1" >&2; exit 1 ;;
  esac
done

BIN="$HERE/kbox"
RUNNER="$HERE/session-runner"
HICOLOR="$HERE/hicolor"
DESKTOP_SRC="$HERE/kbox.desktop"
SHARE="$PREFIX/share/kbox"
APPS="$PREFIX/share/applications"

if [ "$UNINSTALL" -eq 1 ]; then
  rm -f "$PREFIX/bin/kbox" "$APPS/kbox.desktop"
  rm -rf "$SHARE"
  for d in "$PREFIX"/share/icons/hicolor/*; do
    [ -d "$d" ] || continue
    rm -f "$d/apps/kbox.png" "$d/apps/kbox.svg"
  done
  command -v update-desktop-database >/dev/null && update-desktop-database "$APPS" || true
  echo "Uninstalled kbox from $PREFIX"
  exit 0
fi

for f in "$BIN" "$RUNNER" "$HICOLOR" "$DESKTOP_SRC"; do
  [ -e "$f" ] || { echo "error: not found: $f (run from an extracted release archive)" >&2; exit 1; }
done

mkdir -p "$SHARE" "$PREFIX/bin" "$APPS" "$PREFIX/share/icons"
rm -rf "$SHARE/session-runner"
cp "$BIN" "$SHARE/kbox"
chmod +x "$SHARE/kbox"
cp -R "$RUNNER" "$SHARE/session-runner"
ln -sfn "../share/kbox/kbox" "$PREFIX/bin/kbox"

mkdir -p "$PREFIX/share/icons/hicolor"
cp -R "$HICOLOR"/. "$PREFIX/share/icons/hicolor/"
sed "s|^Exec=.*|Exec=$PREFIX/bin/kbox|" "$DESKTOP_SRC" > "$APPS/kbox.desktop"

command -v update-desktop-database >/dev/null && update-desktop-database "$APPS" || true
command -v gtk-update-icon-cache >/dev/null && gtk-update-icon-cache -q "$PREFIX/share/icons/hicolor" || true

case ":$PATH:" in
  *":$PREFIX/bin:"*) ;;
  *) echo "note: add $PREFIX/bin to PATH to launch kbox from a terminal" ;;
esac
echo "Installed kbox to $PREFIX (binary, icons, desktop entry)"
