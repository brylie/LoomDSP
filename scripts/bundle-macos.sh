#!/bin/sh
# Builds kudelma-app in release mode and wraps it in a minimal Kudelma.app, so
# macOS desktop automation tools (which find apps by bundle) can see and
# drive the window. They also read its accessibility tree, so they can find
# a control by name, read its value, and act on it, as VoiceOver does. The
# control channel (docs/design/control-channel.md) reaches what the tree
# does not, such as the canvas's pointer state.
#
# Signed ad hoc only: no Developer ID and no notarisation. The icon comes
# from packaging/macos/AppIcon.iconset, made into AppIcon.icns. The
# release workflow (docs/design/releases.md) uses it too, with these
# optional variables:
#   KUDELMA_TARGET=x86_64-apple-darwin   build for another target triple
#   KUDELMA_SKIP_BUILD=1                 use the binary that is already built
#   KUDELMA_BUNDLE_ID=io.github.brylie.kudelma   the bundle identifier
#   KUDELMA_VERSION=0.1.0                the version shown by macOS
#
# Usage:
#   scripts/bundle-macos.sh
#   app=$(scripts/bundle-macos.sh)
#   open "$app" --args "$PWD/patch-library/patches/fm-feedback.ron"
#
# `open` starts the app in `/`, so give it absolute paths. You can also run
# the binary inside the bundle directly, with relative paths:
#   "$app/Contents/MacOS/kudelma-app" patch-library/patches/fm-feedback.ron
set -eu

cd "$(dirname "$0")/.."

if [ "$(uname -s)" != Darwin ]; then
    echo "bundle-macos.sh: app bundles are for macOS only" >&2
    exit 1
fi

triple="${KUDELMA_TARGET:-}"
if [ -z "${KUDELMA_SKIP_BUILD:-}" ]; then
    if [ -n "$triple" ]; then
        cargo build --release -p kudelma-app --target "$triple"
    else
        cargo build --release -p kudelma-app
    fi
fi

target=$(cargo metadata --format-version 1 --no-deps | sed -n 's/.*"target_directory":"\([^"]*\)".*/\1/p')
if [ -z "$target" ]; then
    echo "bundle-macos.sh: could not find Cargo target directory" >&2
    exit 1
fi
if [ -n "$triple" ]; then
    target="$target/$triple"
fi
target="$target/release"
app="$target/Kudelma.app"
version="${KUDELMA_VERSION:-$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)}"
bundle_id="${KUDELMA_BUNDLE_ID:-io.github.brylie.kudelma.dev}"

# Start from an empty bundle, so nothing from an older build is left in it.
rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$target/kudelma-app" "$app/Contents/MacOS/kudelma-app"
# The app icon. iconutil ships with macOS. The small sizes in the iconset
# are drawn by hand (packaging/macos/source), because the master scaled
# down below 64 pixels turns to mush.
iconutil -c icns packaging/macos/AppIcon.iconset -o "$app/Contents/Resources/AppIcon.icns"
# The player drags only the app to Applications, so the licence goes inside
# it. Everything in the bundle must be in place before it is signed below:
# a file added afterwards breaks the signature.
cp LICENSE "$app/Contents/Resources/LICENSE"

cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleIdentifier</key>
    <string>$bundle_id</string>
    <key>CFBundleName</key>
    <string>Kudelma</string>
    <key>CFBundleDisplayName</key>
    <string>Kudelma</string>
    <key>CFBundleExecutable</key>
    <string>kudelma-app</string>
    <key>CFBundleIconFile</key>
    <string>AppIcon</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleInfoDictionaryVersion</key>
    <string>6.0</string>
    <key>CFBundleShortVersionString</key>
    <string>$version</string>
    <key>CFBundleVersion</key>
    <string>$version</string>
    <key>NSHighResolutionCapable</key>
    <true/>
    <key>NSMicrophoneUsageDescription</key>
    <string>Kudelma uses audio input so patches can process live sound.</string>
</dict>
</plist>
PLIST

# Sign the whole bundle ad hoc. The linker signs the bare binary ad hoc, but
# that signature does not cover Info.plist, so `codesign --verify` and
# Gatekeeper reject the bundle ("code has no resources but signature
# indicates they must be present"), and a downloaded copy can be called
# damaged. An ad hoc signature over the bundle is valid, so a downloaded
# copy gets the "unidentified developer" warning, which the player can
# pass in System Settings. It needs no certificate. A Developer ID signature
# and notarisation replace it later (docs/design/releases.md, Signing).
codesign --force --sign - --identifier "$bundle_id" "$app" >&2

echo "$app"
