#!/bin/bash
# Makes the app for macOS and puts it in a zip. Usage: setup/macos.sh <program> <folder with Licences.txt, also for the results>
set -eu
app=$1; mkdir -p "$2"; out=$(cd "$2" && pwd); here=$(cd "$(dirname "$0")/.." && pwd)
version=$(sed -n 's/^version = "\(.*\)"/\1/p' "$here/Cargo.toml" | head -1)
work=$(mktemp -d); trap 'rm -rf "$work"' EXIT
bundle="$work/Cricket Island.app/Contents"
mkdir -p "$bundle/MacOS" "$bundle/Resources" "$work/icon.iconset"
cp "$app" "$bundle/MacOS/cricket-island"
cp "$out/Licences.txt" "$bundle/Resources/"
for size in 16 32 128 256; do cp "$here/../build/icons/${size}x${size}.png" "$work/icon.iconset/icon_${size}x${size}.png"; done
iconutil -c icns -o "$bundle/Resources/icon.icns" "$work/icon.iconset"
cat > "$bundle/Info.plist" <<P
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>local.cricket.island.rust</string>
<key>CFBundleName</key><string>Cricket Island</string>
<key>CFBundleExecutable</key><string>cricket-island</string>
<key>CFBundleIconFile</key><string>icon</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>${version%%-*}</string>
<key>CFBundleVersion</key><string>1</string>
<key>LSMinimumSystemVersion</key><string>12.0</string>
<key>LSUIElement</key><true/>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>
P
# Signed without an identity: Apple processors don't run a program that has no signature at all
codesign --force --sign - "$work/Cricket Island.app"
codesign --verify "$work/Cricket Island.app"
ditto -c -k --keepParent "$work/Cricket Island.app" "$out/Cricket-Island-Rust-macOS.zip"
