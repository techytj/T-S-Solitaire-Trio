#!/usr/bin/env bash
# Build the Mac release on a Mac: a Universal app (Apple Silicon + Intel) in a .dmg.
#   release/TS-Solitaire-Trio-<version>-macOS.dmg
# Needs Xcode's command-line tools and rustup. The app is ad-hoc signed only (no
# Apple Developer ID), so the first launch needs System Settings > Privacy & Security >
# Open Anyway (right-click > Open stopped working in macOS 15).
# The release workflow runs this on GitHub's macOS runner.
set -euo pipefail
cd "$(dirname "$0")/../.."
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
WORK=target/mac
APP="$WORK/T&S Solitaire Trio.app"
DMG=release/TS-Solitaire-Trio-$VERSION-macOS.dmg
export MACOSX_DEPLOYMENT_TARGET=11.0

rustup target add aarch64-apple-darwin x86_64-apple-darwin
cargo build --release --locked -p tstrio --target aarch64-apple-darwin
cargo build --release --locked -p tstrio --target x86_64-apple-darwin

rm -rf "$WORK" && mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources" release
lipo -create -output "$APP/Contents/MacOS/tstrio" \
  target/aarch64-apple-darwin/release/tstrio target/x86_64-apple-darwin/release/tstrio
sed "s/@VERSION@/$VERSION/g" packaging/macos/Info.plist > "$APP/Contents/Info.plist"
cp LICENSE THIRD_PARTY.md "$APP/Contents/Resources/"

# icon: every size the .icns wants, from the 512 px artwork
ICONSET="$WORK/tstrio.iconset"
mkdir -p "$ICONSET"
for s in 16 32 128 256 512; do
  sips -z $s $s assets/icons/512x512.png --out "$ICONSET/icon_${s}x${s}.png" >/dev/null
  d=$((s * 2))
  if [ $d -le 512 ]; then sips -z $d $d assets/icons/512x512.png --out "$ICONSET/icon_${s}x${s}@2x.png" >/dev/null; fi
done
iconutil -c icns "$ICONSET" -o "$APP/Contents/Resources/tstrio.icns"

# ad-hoc signature (Apple Silicon will not run an unsigned binary)
codesign --force --deep --sign - "$APP"
codesign --verify --deep "$APP"
lipo -info "$APP/Contents/MacOS/tstrio"

# disk image: the app plus a shortcut to Applications to drag it onto
STAGE="$WORK/dmg"
mkdir -p "$STAGE"
cp -R "$APP" "$STAGE/"
ln -s /Applications "$STAGE/Applications"
rm -f "$DMG"
hdiutil create -volname "T&S Solitaire Trio" -srcfolder "$STAGE" -format UDZO -fs HFS+ "$DMG" >/dev/null
echo "built $DMG"
