#!/bin/sh
# Local Apple Silicon release candidate. No install, launch, publish or upload.
set -eu
cd "$(dirname "$0")/.."
repo=$(pwd -P)
[ "$(uname -s)" = Darwin ] && [ "$(uname -m)" = arm64 ] || { echo 'This release recipe is verified only for Apple Silicon macOS.' >&2; exit 1; }
version=$(python3 -c 'import json,plistlib,tomllib; from pathlib import Path; p=json.loads(Path("package.json").read_text())["version"]; versions=[p,json.loads(Path("desktop/tauri.conf.json").read_text())["version"],plistlib.loads(Path("desktop/Info.local.plist").read_bytes())["CFBundleShortVersionString"],*(tomllib.loads(Path(f).read_text())["package"]["version"] for f in ("desktop/Cargo.toml","src-tauri/Cargo.toml"))]; assert len(set(versions))==1,"Version mismatch"; print(p)')
test -d node_modules || npm ci --no-audit --no-fund
npm run build
# Prevent machine-specific developer source paths in the shipped executable.
export RUSTFLAGS="--remap-path-prefix=$HOME/.cargo=/cargo --remap-path-prefix=$repo=/pacer-source --remap-path-prefix=$(rustc --print sysroot)=/rust-toolchain --remap-path-prefix=$HOME=/builder-home"
export CFLAGS="-ffile-prefix-map=$repo=/pacer-source -ffile-prefix-map=$HOME=/builder-home"
export OBJCFLAGS="$CFLAGS"
export CARGO_PROFILE_RELEASE_STRIP=symbols
cargo build --release --locked --manifest-path desktop/Cargo.toml
target=$(cargo metadata --locked --no-deps --format-version 1 --manifest-path desktop/Cargo.toml | python3 -c 'import json,sys;print(json.load(sys.stdin)["target_directory"])')
binary="$target/release/codex-pacer-desktop"
python3 -c 'import os,sys; from pathlib import Path; b=Path(sys.argv[1]).read_bytes(); blocked=[p for p in [os.fsencode(os.path.expanduser("~")),os.fsencode(os.getcwd()),b"/Users/",b"/Volumes/"] if p in b]; sys.exit("Review required: absolute developer path marker in executable") if blocked else None' "$binary"
mkdir -p build
out=$(mktemp -d "$repo/build/release-$version-arm64.XXXXXX")
app="$out/Codex Pacer.app"
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT HUP INT TERM
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$binary" "$app/Contents/MacOS/codex-pacer-desktop"
cp desktop/Info.local.plist "$app/Contents/Info.plist"
cp desktop/icons/icon.icns "$app/Contents/Resources/icon.icns"
# Original project license is distinct from the third-party attribution.
cp LICENSE "$app/Contents/Resources/LICENSE"
python3 scripts/collect-release-notices.py "$app/Contents/Resources/ThirdPartyNotices"
codesign --force --sign - "$app"
codesign --verify --strict --deep "$app"
# Copy only explicit bundle contents, never repository or account data.
ditto "$app" "$stage/Codex Pacer.app"
ln -s /Applications "$stage/Applications"
name="Codex-Pacer-$version-macos-arm64.dmg"
hdiutil create -volname "Codex Pacer $version" -srcfolder "$stage" -format UDZO -fs HFS+ "$out/$name"
hdiutil verify "$out/$name"
(cd "$out" && shasum -a 256 "$name" > SHA256SUMS)
printf 'Local release candidate: %s/%s\n' "$out" "$name"
printf 'Ad-hoc signature only; not notarized. Verify and review before distribution.\n'
