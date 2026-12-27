#!/bin/bash
set -eu
cd "$(dirname "$0")"
cargo build --locked --release
app="target/S3 Studio.app/Contents"
mkdir -p "$app/MacOS" "$app/Resources" target/Studio.iconset
swift icon.swift
iconutil -c icns target/Studio.iconset -o "$app/Resources/Studio.icns"
cp target/release/s3-studio "$app/MacOS/"
cat > "$app/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundleName</key><string>S3 Studio</string>
<key>CFBundleExecutable</key><string>s3-studio</string>
<key>CFBundleIdentifier</key><string>org.s3bridge.studio</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleIconFile</key><string>Studio</string>
<key>CFBundleVersion</key><string>1</string>
<key>CFBundleShortVersionString</key><string>0.1.0</string>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>
PLIST
codesign --force --sign - "target/S3 Studio.app"
