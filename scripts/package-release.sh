#!/bin/sh
# Packs the release-mode binaries into the download for one system. The
# release workflow runs it once per target; you can run it by hand too.
# What goes in each download is in docs/design/releases.md. On macOS it
# is a disk image with an install window (packaging/macos/dmg-settings.py); on
# Linux and Windows, an archive. The macOS art is in packaging/macos.
#
# Usage:
#   scripts/package-release.sh OS ARCH [TARGET_TRIPLE]
#
#   OS            macos, windows, or linux
#   ARCH          arm64 or x86_64 (a label for the file name)
#   TARGET_TRIPLE the cargo --target the binaries were built with; leave it
#                 out when they were built for the machine you are on
#
# Environment:
#   VERSION       the version for the file name (default: from Cargo.toml)
#
# Build first, for example:
#   cargo build --release -p kudelma-app -p kudelma-cli
#
# The download is written to dist/, and its path is printed last.
set -eu

if [ "$#" -lt 2 ] || [ "$#" -gt 3 ]; then
    echo "usage: package-release.sh OS ARCH [TARGET_TRIPLE]" >&2
    exit 2
fi
os="$1"
arch="$2"
triple="${3:-}"

cd "$(dirname "$0")/.."

version="${VERSION:-$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)}"
target=$(cargo metadata --format-version 1 --no-deps | sed -n 's/.*"target_directory":"\([^"]*\)".*/\1/p')
if [ -z "$target" ]; then
    echo "package-release.sh: could not find Cargo target directory" >&2
    exit 1
fi
if [ -n "$triple" ]; then
    target="$target/$triple"
fi
target="$target/release"

name="Kudelma-$version-$os-$arch"
stage="dist/$name"

rm -rf "$stage"
mkdir -p "$stage"

case "$os" in
macos)
    # dmgbuild (MIT) writes the window's layout into the image without
    # scripting Finder, so it works on a CI machine with no screen. It runs
    # at this exact version, through uvx or pipx, so nothing needs
    # installing first.
    dmgbuild_version=2.0.0
    if command -v uvx >/dev/null 2>&1; then
        dmgbuild="uvx --from dmgbuild==$dmgbuild_version dmgbuild"
    elif command -v pipx >/dev/null 2>&1; then
        dmgbuild="pipx run --spec dmgbuild==$dmgbuild_version dmgbuild"
    else
        # Checked first, so a missing tool stops the run before the app is
        # sent to Apple for notarisation, not after.
        echo "package-release.sh: the disk image needs uvx (from uv) or pipx to run dmgbuild." >&2
        echo "package-release.sh: install one, for example with: brew install uv" >&2
        exit 1
    fi
    # The app bundle is the download, in a disk image. `kudelma` is left out:
    # a bare binary is not what a Mac user expects, and the app does
    # everything.
    # macOS wants a plain number for the bundle version, so it gets the
    # Cargo.toml version and not a label like -alpha.1.
    KUDELMA_SKIP_BUILD=1 KUDELMA_TARGET="$triple" KUDELMA_VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)" \
        KUDELMA_BUNDLE_ID=io.github.brylie.kudelma \
        sh scripts/bundle-macos.sh >/dev/null
    # Signs with a Developer ID and notarises when KUDELMA_SIGN_IDENTITY and
    # KUDELMA_NOTARY_PROFILE are set. Otherwise it says so and keeps the ad
    # hoc signature (docs/dev/macos-signing.md).
    sh scripts/sign-macos.sh "$target/Kudelma.app"
    # ditto keeps the permissions and attributes that a plain copy drops.
    ditto --norsrc --noextattr --noqtn "$target/Kudelma.app" "$stage/Kudelma.app"
    ;;
windows)
    cp "$target/kudelma-app.exe" "$target/kudelma.exe" "$stage/"
    first_launch="Double-click kudelma-app.exe.
Windows may show \"Windows protected your PC\" because this build is not
signed yet. Choose More info, then Run anyway. If Smart App Control is on,
Windows can block the app. Please leave your protection on, and wait for a
signed build.

This Windows version is experimental. Nobody on the project has a Windows
computer, so please tell us how it works for you:
https://github.com/brylie/Kudelma/issues"
    ;;
linux)
    cp "$target/kudelma-app" "$target/kudelma" "$stage/"
    cp packaging/linux/install.sh "$stage/"
    chmod +x "$stage/kudelma-app" "$stage/kudelma" "$stage/install.sh"
    # The menu entry and the icon for install.sh. The macOS icon's pictures
    # serve here too. It has no 48 pixel one, which many Linux desktops use.
    desktop="$stage/desktop"
    mkdir -p "$desktop/icons"
    cp packaging/linux/io.github.brylie.kudelma.desktop "$desktop/"
    iconset=packaging/macos/AppIcon.iconset
    cp "$iconset/icon_16x16.png" "$desktop/icons/16x16.png"
    cp "$iconset/icon_32x32.png" "$desktop/icons/32x32.png"
    cp packaging/linux/icon-48.png "$desktop/icons/48x48.png"
    cp "$iconset/icon_32x32@2x.png" "$desktop/icons/64x64.png"
    cp "$iconset/icon_128x128.png" "$desktop/icons/128x128.png"
    cp "$iconset/icon_256x256.png" "$desktop/icons/256x256.png"
    cp "$iconset/icon_512x512.png" "$desktop/icons/512x512.png"
    first_launch="Put this folder where you want to keep it. Then open a terminal in it and
run: ./install.sh

Kudelma is then in your applications menu. It needs no sudo, and changes
only your own folders. If you move the folder, or unpack a newer version,
run ./install.sh again from the new place. To take Kudelma out of the menu,
run: ./install.sh --uninstall

You can also start it without installing: ./kudelma-app
If that does not start, run: chmod +x kudelma-app install.sh"
    ;;
*)
    echo "package-release.sh: unknown OS '$os' (use macos, windows, or linux)" >&2
    exit 2
    ;;
esac

# The disk image holds only the app: the install window explains itself,
# and the app bundles no library patches (docs/design/patch-library.md,
# rule 12). The archives for Linux and Windows still carry the patches and
# a README.txt until the app's patch library browser can download them.
if [ "$os" != macos ]; then
    mkdir -p "$stage/patch-library"
    cp -R patch-library/patches "$stage/patch-library/patches"
    # The marker identifies these patches as bundled library patches when
    # the player opens one.
    : > "$stage/patch-library/patches/.kudelma-bundled-library"
    cp LICENSE "$stage/LICENSE"

    cat > "$stage/README.txt" <<TEXT
Kudelma $version

A free, open-source modular synthesizer. This is a beta release, before
1.0. We try to keep patches opening in later versions. When one cannot,
the release notes say how to move it by hand.

How to open it
--------------
$first_launch

Then open one of the patches in the patch-library folder, such as
patch-library/patches/subtractive.ron. Connect a MIDI keyboard before you start,
or click "Hold note" in the toolbar, and turn the filter's Cutoff knob.

More help
---------
Getting started: https://github.com/brylie/Kudelma/blob/main/docs/guide/getting-started.md
Source and issues: https://github.com/brylie/Kudelma
Licence: Apache-2.0 (see LICENSE)
TEXT
fi

case "$os" in
macos)
    archive="dist/$name.dmg"
    rm -f "$archive"
    $dmgbuild -s packaging/macos/dmg-settings.py -D app="$stage/Kudelma.app" \
        -D background=packaging/macos/dmg-background.tiff Kudelma "$archive" >&2
    # The image is signed and notarised too, so macOS checks it once when
    # it opens and the app inside needs no further step.
    sh scripts/sign-macos.sh "$archive"
    ;;
windows)
    archive="dist/$name.zip"
    rm -f "$archive"
    (cd dist && 7z a -tzip -bso0 "$name.zip" "$name")
    ;;
linux)
    archive="dist/$name.tar.gz"
    rm -f "$archive"
    tar -C dist -czf "$archive" "$name"
    ;;
esac

echo "$archive"
