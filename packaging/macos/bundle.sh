#!/bin/sh
# Make Quran.app from a built binary (run on macOS).
#   packaging/macos/bundle.sh <binary> <version> <out-dir>
# Writes <out-dir>/Quran.app, ad-hoc signed (not notarized).
set -eu
bin=$1
version=$2
out=$3
here=$(cd "$(dirname "$0")" && pwd)
icons="$here/../icons"
app="$out/Quran.app"

rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$bin" "$app/Contents/MacOS/quran"

iconset=$(mktemp -d)/quran.iconset
mkdir -p "$iconset"
for s in 16 32 128 256 512; do
  cp "$icons/quran-$s.png" "$iconset/icon_${s}x${s}.png"
  d=$((s * 2))
  cp "$icons/quran-$d.png" "$iconset/icon_${s}x${s}@2x.png"
done
iconutil -c icns -o "$app/Contents/Resources/quran.icns" "$iconset"

cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>Quran</string>
  <key>CFBundleDisplayName</key><string>Quran</string>
  <key>CFBundleIdentifier</key><string>io.github.youssofashraf.quran</string>
  <key>CFBundleExecutable</key><string>quran</string>
  <key>CFBundleIconFile</key><string>quran</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>${version}</string>
  <key>CFBundleVersion</key><string>${version}</string>
  <key>CFBundleDevelopmentRegion</key><string>en</string>
  <key>CFBundleLocalizations</key><array><string>en</string><string>ar</string></array>
  <key>LSApplicationCategoryType</key><string>public.app-category.education</string>
  <key>LSMinimumSystemVersion</key><string>11.0</string>
  <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
PLIST

codesign --force --deep --sign - "$app"
