#!/bin/sh
# Builds only a local ad-hoc-signed app. No notarization, publishing or install.
set -eu
cd "$(dirname "$0")/.."
test "$(uname -s)" = Darwin || { echo "macOS required" >&2; exit 1; }
test -d node_modules || npm ci --no-audit --no-fund
npm run build
cargo build --locked --manifest-path desktop/Cargo.toml
target=$(cargo metadata --locked --no-deps --format-version 1 --manifest-path desktop/Cargo.toml | python3 -c 'import json,sys;print(json.load(sys.stdin)["target_directory"])')
mkdir -p build
stage=$(mktemp -d "build/local-XXXXXX")
app="$stage/Codex Pacer.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$target/debug/codex-pacer-desktop" "$app/Contents/MacOS/codex-pacer-desktop"
cp desktop/Info.local.plist "$app/Contents/Info.plist"
cp desktop/icons/icon.icns "$app/Contents/Resources/icon.icns"
codesign --force --sign - "$app"
codesign --verify --strict "$app"
printf 'Built %s/%s\n' "$(pwd)" "$app"
