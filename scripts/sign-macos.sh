#!/bin/sh
# Signs LoomDSP.app with a Developer ID and the hardened runtime, then
# notarises it with Apple and staples the ticket, so a downloaded copy opens
# with no Open Anyway step. scripts/package-release.sh runs it before it
# zips the app; you can run it by hand too. The steps for getting the
# certificate and the notary profile are in docs/dev/macos-signing.md.
#
# Usage:
#   scripts/sign-macos.sh path/to/LoomDSP.app
#
# Settings, from the environment. Both are names, not secrets: the private
# key and the notary password stay in the keychain, and this script never
# reads or prints them.
#   LOOM_SIGN_IDENTITY   the certificate's name, as
#                        `security find-identity -v -p codesigning` shows it:
#                        "Developer ID Application: Name (TEAMID)".
#                        Unset: the app keeps its ad hoc signature, and the
#                        script says so and exits 0.
#   LOOM_NOTARY_PROFILE  the notarytool keychain profile, made once with
#                        `xcrun notarytool store-credentials`.
#                        Unset: the app is signed but not notarised.
#   LOOM_NOTARY_KEYCHAIN optional: the keychain that holds the profile, for
#                        a build machine that keeps it outside the login
#                        keychain.
#
# Messages go to standard error. Exit status: 0 when the app is signed as
# asked, or left ad hoc because no identity is set; non-zero on any failure,
# so a release never ships an app that failed half way.
set -eu

if [ "$#" -ne 1 ]; then
    echo "usage: sign-macos.sh path/to/LoomDSP.app" >&2
    exit 2
fi
app="$1"
if [ ! -d "$app" ]; then
    echo "sign-macos.sh: no app bundle at $app" >&2
    exit 1
fi

here=$(cd "$(dirname "$0")" && pwd -P)
entitlements="$here/macos-entitlements.plist"

identity="${LOOM_SIGN_IDENTITY:-}"
profile="${LOOM_NOTARY_PROFILE:-}"
keychain="${LOOM_NOTARY_KEYCHAIN:-}"

if [ -z "$identity" ]; then
    echo "sign-macos.sh: LOOM_SIGN_IDENTITY is not set, so $app keeps its ad hoc signature." >&2
    echo "sign-macos.sh: players must pass the first-launch check with Open Anyway. See docs/dev/macos-signing.md." >&2
    exit 0
fi

# --options runtime turns on the hardened runtime, which notarisation
# needs. --timestamp asks Apple's server for a secure time stamp, which
# notarisation also needs, so signing needs a network connection.
echo "sign-macos.sh: signing with \"$identity\"" >&2
codesign --force --timestamp --options runtime \
    --entitlements "$entitlements" \
    --sign "$identity" "$app" >&2
codesign --verify --deep --strict --verbose=2 "$app" >&2

if [ -z "$profile" ]; then
    echo "sign-macos.sh: LOOM_NOTARY_PROFILE is not set, so $app is signed but not notarised." >&2
    echo "sign-macos.sh: macOS still refuses a downloaded copy until it is notarised." >&2
    exit 0
fi

# notarytool takes a zip, a disk image, or a package, not a bare bundle.
# The zip is only for Apple: the ticket is stapled to the app itself, and
# package-release.sh zips the stapled app afterwards.
work=$(mktemp -d "${TMPDIR:-/tmp}/loom-notary.XXXXXX")
trap 'rm -rf "$work"' EXIT
trap 'exit 130' INT TERM
ditto -c -k --keepParent "$app" "$work/LoomDSP.zip"

echo "sign-macos.sh: sending to Apple for notarisation with profile \"$profile\" (this takes a few minutes)" >&2
if [ -n "$keychain" ]; then
    xcrun notarytool submit "$work/LoomDSP.zip" --keychain-profile "$profile" \
        --keychain "$keychain" --wait --output-format plist > "$work/result.plist"
else
    xcrun notarytool submit "$work/LoomDSP.zip" --keychain-profile "$profile" \
        --wait --output-format plist > "$work/result.plist"
fi
status=$(/usr/libexec/PlistBuddy -c "Print :status" "$work/result.plist" 2>/dev/null || echo unknown)
id=$(/usr/libexec/PlistBuddy -c "Print :id" "$work/result.plist" 2>/dev/null || echo unknown)
if [ "$status" != Accepted ]; then
    echo "sign-macos.sh: notarisation ended as \"$status\" (submission $id)." >&2
    echo "sign-macos.sh: read Apple's log with: xcrun notarytool log $id --keychain-profile \"$profile\"" >&2
    exit 1
fi

xcrun stapler staple "$app" >&2
xcrun stapler validate "$app" >&2
spctl --assess --type execute --verbose=2 "$app" >&2
echo "sign-macos.sh: $app is signed, notarised, and stapled." >&2
