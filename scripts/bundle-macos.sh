#!/usr/bin/env bash
# Assemble kbox.app from a built binary, the session-runner install tree and the
# committed app icon, then ad-hoc code-sign it.
#
# Usage: scripts/bundle-macos.sh [--binary path] [--session-runner dir]
#                               [--version x.y.z] [--output dir]
# Defaults: target/release/kbox, kbox-session-runner/build/install/kbox-session-runner,
#           workspace version from Cargo.toml, target/bundle.
#
# Requires macOS (icon paths are macOS-only in release CI; codesign is macOS-only).
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BINARY="$ROOT/target/release/kbox"
RUNNER="$ROOT/kbox-session-runner/build/install/kbox-session-runner"
OUTPUT="$ROOT/target/bundle"
VERSION="$(grep -m1 '^version = ' "$ROOT/Cargo.toml" | cut -d'"' -f2)"

while [ $# -gt 0 ]; do
  case "$1" in
    --binary) BINARY="$2"; shift 2 ;;
    --session-runner) RUNNER="$2"; shift 2 ;;
    --version) VERSION="$2"; shift 2 ;;
    --output) OUTPUT="$2"; shift 2 ;;
    *) echo "unknown option: $1" >&2; exit 1 ;;
  esac
done

for f in "$BINARY" "$RUNNER" "$ROOT/icons/app/macos/kbox.icns"; do
  [ -e "$f" ] || { echo "error: not found: $f" >&2; exit 1; }
done

APP="$OUTPUT/kbox.app"
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"

cp "$BINARY" "$APP/Contents/MacOS/kbox"
chmod +x "$APP/Contents/MacOS/kbox"
cp "$ROOT/icons/app/macos/kbox.icns" "$APP/Contents/Resources/kbox.icns"
cp -R "$RUNNER" "$APP/Contents/Resources/session-runner"

cat > "$APP/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleDevelopmentRegion</key><string>en</string>
  <key>CFBundleDisplayName</key><string>kbox</string>
  <key>CFBundleExecutable</key><string>kbox</string>
  <key>CFBundleIconFile</key><string>kbox</string>
  <key>CFBundleIdentifier</key><string>dev.kbox.kbox</string>
  <key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
  <key>CFBundleName</key><string>kbox</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$VERSION</string>
  <key>CFBundleVersion</key><string>$VERSION</string>
  <key>LSApplicationCategoryType</key><string>public.app-category.developer-tools</string>
  <key>LSMinimumSystemVersion</key><string>11.0</string>
  <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
EOF

codesign --force --sign "${CODESIGN_IDENTITY:--}" "$APP"
codesign --verify --strict "$APP"

echo "Done: $APP"
