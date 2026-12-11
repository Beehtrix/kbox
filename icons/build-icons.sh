#!/usr/bin/env bash
# Regenerate the macOS and Windows app icons from the tile SVG into icons/app/.
# Both outputs are committed: macos/kbox.icns, windows/kbox.ico.
# Requires rsvg-convert (brew install librsvg), python3, iconutil (macOS only).
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
SRC="${1:-$SCRIPT_DIR/kbox-wordmark-tile.svg}"
OUT="$SCRIPT_DIR/app"
SCRATCH="$(mktemp -d)"
trap 'rm -rf "$SCRATCH"' EXIT

command -v rsvg-convert >/dev/null || { echo "error: rsvg-convert not found (brew install librsvg)" >&2; exit 1; }
[ -f "$SRC" ] || { echo "error: SVG not found: $SRC" >&2; exit 1; }

MAC=(16 32 64 128 256 512 1024)
WIN=(16 24 32 48 64 128 256)

rm -rf "$OUT"
mkdir -p "$OUT/macos" "$OUT/windows"

# Rasterize every distinct size straight from the vector.
for s in $(printf '%s\n' "${MAC[@]}" "${WIN[@]}" | sort -n -u); do
  rsvg-convert -w "$s" -h "$s" -o "$SCRATCH/kbox-$s.png" "$SRC"
done

# macOS icns.
ICONSET="$SCRATCH/kbox.iconset"
mkdir -p "$ICONSET"
pair() { cp "$SCRATCH/kbox-$2.png" "$ICONSET/icon_$1x$1.png"; cp "$SCRATCH/kbox-$3.png" "$ICONSET/icon_$1x$1@2x.png"; }
pair 16 16 32; pair 32 32 64; pair 128 128 256; pair 256 256 512; pair 512 512 1024
if command -v iconutil >/dev/null; then iconutil -c icns -o "$OUT/macos/kbox.icns" "$ICONSET"
else echo "warning: iconutil not found — skipped kbox.icns" >&2; fi

# Windows ico: PNG-compressed entries (Vista+), container written in stdlib python.
python3 - "$OUT/windows/kbox.ico" "$SCRATCH" "${WIN[@]}" <<'PY'
import struct, sys
out, png_dir = sys.argv[1], sys.argv[2]
blobs = [(int(s), open(f"{png_dir}/kbox-{s}.png", "rb").read()) for s in sys.argv[3:]]
header = struct.pack("<HHH", 0, 1, len(blobs))  # reserved, type=icon, count
offset = 6 + 16 * len(blobs)
entries = data = b""
for s, blob in blobs:  # width/height byte 0 encodes 256
    entries += struct.pack("<BBBBHHII", s % 256, s % 256, 0, 0, 1, 32, len(blob), offset)
    data, offset = data + blob, offset + len(blob)
open(out, "wb").write(header + entries + data)
PY

echo "Done: $OUT/{macos/kbox.icns, windows/kbox.ico}"
