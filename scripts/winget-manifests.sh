#!/usr/bin/env bash
# Render the seclerp.kbox winget manifests for a release into the winget-pkgs layout
# (manifests/s/seclerp/kbox/<version>/) from the templates in packaging/winget/.
#
# Usage: scripts/winget-manifests.sh --tag vX.Y.Z --version X.Y.Z --zip <path>
#                                    [--release-notes <file>] --out <dir>
# Runs on macOS and in Git Bash on Windows.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
TEMPLATES="$ROOT/packaging/winget"
TAG=""
VERSION=""
ZIP=""
NOTES=""
OUT=""

usage() {
  echo "usage: $0 --tag vX.Y.Z --version X.Y.Z --zip <path> [--release-notes <file>] --out <dir>" >&2
  exit 2
}

while [ $# -gt 0 ]; do
  case "$1" in
    --tag) [ $# -ge 2 ] || usage; TAG="$2"; shift 2 ;;
    --version) [ $# -ge 2 ] || usage; VERSION="$2"; shift 2 ;;
    --zip) [ $# -ge 2 ] || usage; ZIP="$2"; shift 2 ;;
    --release-notes) [ $# -ge 2 ] || usage; NOTES="$2"; shift 2 ;;
    --out) [ $# -ge 2 ] || usage; OUT="$2"; shift 2 ;;
    *) usage ;;
  esac
done

[ -n "$TAG" ] && [ -n "$VERSION" ] && [ -n "$ZIP" ] && [ -n "$OUT" ] || usage
if ! [[ "$VERSION" =~ ^[0-9]+(\.[0-9]+)+$ ]]; then
  echo "error: --version must look like X.Y.Z, got: $VERSION" >&2
  exit 2
fi
if [ ! -f "$ZIP" ]; then
  echo "error: zip not found: $ZIP" >&2
  exit 1
fi
if [ -n "$NOTES" ] && [ ! -f "$NOTES" ]; then
  echo "error: release notes file not found: $NOTES" >&2
  exit 1
fi

if command -v sha256sum >/dev/null 2>&1; then
  SHA256="$(sha256sum "$ZIP" | cut -d' ' -f1)"
else
  SHA256="$(shasum -a 256 "$ZIP" | cut -d' ' -f1)"
fi
SHA256="$(printf '%s' "$SHA256" | tr 'a-f' 'A-F')"
RELEASE_DATE="$(date -u +%Y-%m-%d)"

DEST="$OUT/manifests/s/seclerp/kbox/$VERSION"
mkdir -p "$DEST"

for name in seclerp.kbox.yaml seclerp.kbox.installer.yaml seclerp.kbox.locale.en-US.yaml; do
  sed \
    -e "s|{{VERSION}}|$VERSION|g" \
    -e "s|{{TAG}}|$TAG|g" \
    -e "s|{{INSTALLER_SHA256}}|$SHA256|g" \
    -e "s|{{RELEASE_DATE}}|$RELEASE_DATE|g" \
    "$TEMPLATES/$name" > "$DEST/$name"
done

# The release notes become a literal block under ReleaseNotes; without notes the placeholder line is dropped.
BLOCK="$(mktemp)"
trap 'rm -f "$BLOCK"' EXIT
if [ -n "$NOTES" ]; then
  { echo "ReleaseNotes: |2"; sed 's/^/  /' "$NOTES"; } > "$BLOCK"
else
  : > "$BLOCK"
fi
LOCALE="$DEST/seclerp.kbox.locale.en-US.yaml"
awk -v block="$BLOCK" '
  /^\{\{RELEASE_NOTES\}\}$/ {
    while ((getline line < block) > 0) print line
    close(block)
    next
  }
  { print }
' "$LOCALE" > "$LOCALE.tmp" && mv "$LOCALE.tmp" "$LOCALE"

echo "$OUT"
