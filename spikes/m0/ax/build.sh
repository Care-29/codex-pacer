#!/bin/sh
# Local ad-hoc bundle. Building never requests Accessibility permission.
set -eu
umask 077
cd "$(dirname "$0")"
mkdir -p .build
bundle="$PWD/.build/Pacer AX Lab.app"
mkdir -p "$bundle/Contents/MacOS"
bin="$bundle/Contents/MacOS/PacerAXLab"
swiftc -warnings-as-errors -module-cache-path "$PWD/.build/swift-cache" AXProbe.swift -o "$bin"
cat > "$bundle/Contents/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>local.codexpacer.axlab</string>
<key>CFBundleExecutable</key><string>PacerAXLab</string>
<key>CFBundleName</key><string>Pacer AX Lab</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleVersion</key><string>1</string>
<key>CFBundleShortVersionString</key><string>0.1</string>
<key>LSUIElement</key><true/>
<key>NSAccessibilityUsageDescription</key><string>仅核对 Codex 窗口与控件能力。不读取输入框正文，不向 Codex 写入。</string>
</dict></plist>
PLIST
plutil -lint "$bundle/Contents/Info.plist"
codesign --force --sign - "$bundle"
codesign --verify --strict "$bundle"
"$bin" --self-test
