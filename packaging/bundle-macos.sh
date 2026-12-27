#!/bin/bash
# Builds Apirils.app (release binary + icon) and installs it.
# Usage: packaging/bundle-macos.sh [install-dir]   (default: /Applications)
set -euo pipefail
cd "$(dirname "$0")/.."

DEST="${1:-/Applications}"
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
OUT=target/bundle/Apirils.app

cargo build --release

rm -rf "$OUT"
mkdir -p "$OUT/Contents/MacOS" "$OUT/Contents/Resources"
cp target/release/apirils "$OUT/Contents/MacOS/apirils"

# packaging/icon.png (1024px) -> AppIcon.icns with every size macOS asks for.
ICONSET=target/bundle/AppIcon.iconset
rm -rf "$ICONSET" && mkdir -p "$ICONSET"
for s in 16 32 128 256 512; do
    sips -z $s $s packaging/icon.png --out "$ICONSET/icon_${s}x${s}.png" >/dev/null
    sips -z $((s * 2)) $((s * 2)) packaging/icon.png --out "$ICONSET/icon_${s}x${s}@2x.png" >/dev/null
done
iconutil -c icns "$ICONSET" -o "$OUT/Contents/Resources/AppIcon.icns"

cat > "$OUT/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
    <key>CFBundleName</key><string>Apirils</string>
    <key>CFBundleDisplayName</key><string>Apirils</string>
    <key>CFBundleIdentifier</key><string>dev.apirils.app</string>
    <key>CFBundleExecutable</key><string>apirils</string>
    <key>CFBundleIconFile</key><string>AppIcon</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleShortVersionString</key><string>${VERSION}</string>
    <key>CFBundleVersion</key><string>${VERSION}</string>
    <key>LSApplicationCategoryType</key><string>public.app-category.developer-tools</string>
    <key>LSMinimumSystemVersion</key><string>11.0</string>
    <key>NSHighResolutionCapable</key><true/>
</dict></plist>
EOF

# Ad-hoc signature so Gatekeeper accepts the locally built app.
codesign --force --deep --sign - "$OUT"

rm -rf "$DEST/Apirils.app"
cp -R "$OUT" "$DEST/"
touch "$DEST/Apirils.app"   # nudge Finder/Launchpad to pick up the icon
echo "Installed: $DEST/Apirils.app"
