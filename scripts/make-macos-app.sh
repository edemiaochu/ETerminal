#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."

cargo build --release
APP="build/macos/ETerminal.app"
mkdir -p "$APP/Contents/MacOS"
cp "target/release/eterminal" "$APP/Contents/MacOS/eterminal"
cat > "$APP/Contents/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleName</key><string>ETerminal</string>
    <key>CFBundleDisplayName</key><string>ETerminal</string>
    <key>CFBundleExecutable</key><string>eterminal</string>
    <key>CFBundleIdentifier</key><string>com.eterminal.app</string>
    <key>CFBundleShortVersionString</key><string>0.2.0</string>
    <key>CFBundleVersion</key><string>0.2.0</string>
    <key>LSMinimumSystemVersion</key><string>12.0</string>
    <key>NSHighResolutionCapable</key><true/>
    <key>NSSupportsAutomaticGraphicsSwitching</key><true/>
</dict>
</plist>
PLIST
echo "Built $APP"
