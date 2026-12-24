#!/bin/sh
# Signs Kudelma.app with a Developer ID and the hardened runtime, then
# notarises it with Apple and staples the ticket, so a downloaded copy opens
# with no Open Anyway step. Given a disk image, it signs, notarises, and
# staples the image the same way. scripts/package-release.sh runs it on the
# app, then on the disk image that holds it; you can run it by hand too. The steps for getting the
# certificate and the notary profile are in docs/dev/macos-signing.md.
#
# Usage:
#   scripts/sign-macos.sh path/to/Kudelma.app
#   scripts/sign-macos.sh path/to/Kudelma.dmg
#
# Settings, from the environment. Both are names, not secrets: the private
# key and the notary password stay in the keychain, and this script never
# reads or prints them.
#   KUDELMA_SIGN_IDENTITY   the certificate's name, as
#                        `security find-identity -v -p codesigning` shows it:
#                        "Developer ID Application: Name (TEAMID)".
#                        Unset: the app keeps its ad hoc signature, and the
#                        script says so and exits 0.
#   KUDELMA_NOTARY_PROFILE  the notarytool keychain profile, made once with
#                        `xcrun notarytool store-credentials`.
#                        Unset: the app is signed but not notarised.
#   KUDELMA_NOTARY_KEYCHAIN optional: the keychain that holds the profile, for
#                        a build machine that keeps it outside the login
#                        keychain.
#
# Messages go to standard error. Exit status: 0 when the app is signed as
# asked, or left ad hoc because no identity is set; non-zero on any failure,
# so a release never ships an app that failed half way.
set -eu

if [ "$#" -ne 1 ]; then
    echo "usage: sign-macos.sh path/to/Kudelma.app|path/to/Kudelma.dmg" >&2
    exit 2
fi
app="$1"
case "$app" in
*.dmg)
    kind=dmg
    if [ ! -f "$app" ]; then
        echo "sign-macos.sh: no disk image at $app" >&2
        exit 1
    fi
    ;;
*)
    kind=app
    if [ ! -d "$app" ]; then
        echo "sign-macos.sh: no app bundle at $app" >&2
        exit 1
    fi
    ;;
esac

here=$(cd "$(dirname "$0")" && pwd -P)
entitlements="$here/macos-entitlements.plist"

identity="${KUDELMA_SIGN_IDENTITY:-}"
profile="${KUDELMA_NOTARY_PROFILE:-}"
keychain="${KUDELMA_NOTARY_KEYCHAIN:-}"

if [ -z "$identity" ]; then
    if [ "$kind" = dmg ]; then
        echo "sign-macos.sh: KUDELMA_SIGN_IDENTITY is not set, so $app is left unsigned." >&2
    else
        echo "sign-macos.sh: KUDELMA_SIGN_IDENTITY is not set, so $app keeps its ad hoc signature." >&2
    fi
    echo "sign-macos.sh: players must pass the first-launch check with Open Anyway. See docs/dev/macos-signing.md." >&2
    exit 0
fi

# --options runtime turns on the hardened runtime, which notarisation
# needs. --timestamp asks Apple's server for a secure time stamp, which
# notarisation also needs, so signing needs a network connection.
# A disk image takes a plain signature: the hardened runtime and the
# entitlements belong to the app's code, which is signed already.
echo "sign-macos.sh: signing with \"$identity\"" >&2
if [ "$kind" = dmg ]; then
    codesign --force --timestamp --sign "$identity" "$app" >&2
    codesign --verify --strict --verbose=2 "$app" >&2
else
    codesign --force --timestamp --options runtime \
        --entitlements "$entitlements" \
        --sign "$identity" "$app" >&2
    codesign --verify --deep --strict --verbose=2 "$app" >&2
fi

if [ -z "$profile" ]; then
    echo "sign-macos.sh: KUDELMA_NOTARY_PROFILE is not set, so $app is signed but not notarised." >&2
    echo "sign-macos.sh: macOS still refuses a downloaded copy until it is notarised." >&2
    exit 0
fi

# notarytool takes a zip, a disk image, or a package, not a bare bundle.
# For an app, the zip is only for Apple: the ticket is stapled to the app
# itself, and package-release.sh puts the stapled app in the disk image
# afterwards. A disk image goes to Apple as it is.
work=$(mktemp -d "${TMPDIR:-/tmp}/kudelma-notary.XXXXXX")
trap 'rm -rf "$work"' EXIT
trap 'exit 130' INT TERM
if [ "$kind" = dmg ]; then
    upload="$app"
else
    upload="$work/Kudelma.zip"
    ditto -c -k --keepParent "$app" "$upload"
fi

echo "sign-macos.sh: sending to Apple for notarisation with profile \"$profile\" (this takes a few minutes)" >&2
if [ -n "$keychain" ]; then
    xcrun notarytool submit "$upload" --keychain-profile "$profile" \
        --keychain "$keychain" --wait --output-format plist > "$work/result.plist"
else
    xcrun notarytool submit "$upload" --keychain-profile "$profile" \
        --wait --output-format plist > "$work/result.plist"
fi
status=$(/usr/libexec/PlistBuddy -c "Print :status" "$work/result.plist" 2>/dev/null || echo unknown)
id=$(/usr/libexec/PlistBuddy -c "Print :id" "$work/result.plist" 2>/dev/null || echo unknown)
if [ "$status" != Accepted ]; then
    echo "sign-macos.sh: notarisation ended as \"$status\" (submission $id)." >&2
    if [ -n "$keychain" ]; then
        echo "sign-macos.sh: read Apple's log with: xcrun notarytool log $id --keychain-profile \"$profile\" --keychain \"$keychain\"" >&2
    else
        echo "sign-macos.sh: read Apple's log with: xcrun notarytool log $id --keychain-profile \"$profile\"" >&2
    fi
    exit 1
fi

xcrun stapler staple "$app" >&2
xcrun stapler validate "$app" >&2
if [ "$kind" = dmg ]; then
    spctl --assess --type open --context context:primary-signature --verbose=2 "$app" >&2
else
    spctl --assess --type execute --verbose=2 "$app" >&2
fi
echo "sign-macos.sh: $app is signed, notarised, and stapled." >&2
