#!/bin/bash
set -euo pipefail

repo="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$repo"

if [[ "$(uname -s):$(uname -m)" != "Darwin:arm64" ]]; then
  printf '%s\n' "Run this script on an Apple Silicon Mac." >&2
  exit 1
fi

cargo build --locked -p orbit-ade --release --no-default-features
mkdir -p dist
stage="$(mktemp -d "$repo/dist/.orbit-stage.XXXXXX")"
trap 'rm -rf "$stage"' EXIT
bundle="$stage/Orbit.app"
mkdir -p "$bundle/Contents/MacOS" "$bundle/Contents/Resources"
install -m 755 "${CARGO_TARGET_DIR:-target}/release/orbit-ade" "$bundle/Contents/MacOS/orbit-ade"
install -m 644 apps/ade/Info.plist "$bundle/Contents/Info.plist"
install -m 644 NOTICE "$bundle/Contents/Resources/NOTICE"
install -m 644 LICENSE "$bundle/Contents/Resources/LICENSE"
install -m 644 apps/ade/fonts/JetBrainsMono-OFL.txt "$bundle/Contents/Resources/JetBrainsMono-OFL.txt"

iconset="$stage/Orbit.iconset"
mkdir -p "$iconset"
for size in 16 32 128 256 512; do
  sips -z "$size" "$size" assets/prod/black-macos-1024.png --out "$iconset/icon_${size}x${size}.png" >/dev/null
  scaled=$((size * 2))
  sips -z "$scaled" "$scaled" assets/prod/black-macos-1024.png --out "$iconset/icon_${size}x${size}@2x.png" >/dev/null
done
iconutil -c icns "$iconset" -o "$bundle/Contents/Resources/Orbit.icns"
codesign --force --sign - "$bundle"
codesign --verify --strict "$bundle"
if [[ -e dist/Orbit.app ]]; then
  ditto "$bundle" dist/Orbit.app
else
  mv "$bundle" dist/Orbit.app
fi
codesign --verify --strict dist/Orbit.app
printf '%s\n' "$repo/dist/Orbit.app"
