#!/bin/sh
# Local ad-hoc bundle. Building never requests Accessibility permission.
set -eu
umask 077
cd "$(dirname "$0")"
mkdir -p .build
bundle="$PWD/.build/Pacer AX Lab.app"
mkdir -p "$bundle/Contents/MacOS"
bin="$bundle/Contents/MacOS/PacerAXLab"
stamp=.build/axlab.sha256
fingerprint() {
    shasum -a 256 AXProbe.swift build.sh "$bundle/Contents/Info.plist" "$bin"
}
# Replacing even an identical ad-hoc build can invalidate a local AX grant.
if [ -f "$stamp" ] && [ -x "$bin" ] && codesign --verify --strict "$bundle" &&
    fingerprint | cmp -s "$stamp" -; then
    "$bin" --self-test
    exit 0
fi
swiftc -warnings-as-errors -module-cache-path "$PWD/.build/swift-cache" AXProbe.swift -o "$bin"
cat > "$bundle/Contents/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>local.codexpacer.axlab</string>
<key>CFBundleExecutable</key><string>PacerAXLab</string>
<key>CFBundleName</key><string>Pacer AX Lab</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleVersion</key><string>2</string>
<key>CFBundleShortVersionString</key><string>0.2</string>
<key>LSUIElement</key><true/>
<key>NSAccessibilityUsageDescription</key><string>核对 Codex 窗口和控件，显式选择时临时请求 Electron 辅助功能树。不读取草稿、不输入、不点击。</string>
</dict></plist>
PLIST
plutil -lint "$bundle/Contents/Info.plist"
codesign --force --sign - "$bundle"
codesign --verify --strict "$bundle"
"$bin" --self-test
fingerprint > "$stamp"
