# Signing and notarising the macOS build

A downloaded app that is not signed with a Developer ID and notarised by Apple does not open with a double-click: the player must allow it in System Settings first. This page says how to sign and notarise LoomDSP on a Mac, once a certificate exists, and how to check the result.

The scripts do the work. You only create the certificate and the notary profile once, and set two names before you build.

- `scripts/bundle-macos.sh` builds `LoomDSP.app` and signs it ad hoc, which needs no certificate.
- `scripts/sign-macos.sh` signs it again with your Developer ID and the hardened runtime, sends it to Apple for notarisation, and staples the ticket to it.
- `scripts/package-release.sh` runs both, then zips the app with the patch library.
- `scripts/macos-entitlements.plist` lists what the hardened runtime must still allow, with the reason for each.

No key or password is ever in the repository, in an environment variable, or in a log. The scripts read two names, and macOS finds the secrets in your keychain by those names.

| Setting | What it is | Example |
|---|---|---|
| `LOOM_SIGN_IDENTITY` | The certificate's name, exactly as the keychain shows it | `Developer ID Application: Jane Doe (AB12CD34EF)` |
| `LOOM_NOTARY_PROFILE` | The name you give the notary profile in step 3 | `loomdsp-notary` |
| `LOOM_NOTARY_KEYCHAIN` | Optional. The keychain that holds the profile, if it is not the login keychain (for a build machine) | `$RUNNER_TEMP/build.keychain-db` |

With `LOOM_SIGN_IDENTITY` unset, the scripts say so and build as before, signed ad hoc. With only `LOOM_SIGN_IDENTITY` set, the app is signed but not notarised, and macOS still refuses a downloaded copy.

## Checklist: once, before the first signed build

You need the Apple Developer Program membership, as the Account Holder, because only the Account Holder can create a Developer ID certificate.

1. **Create the Developer ID Application certificate.** In Xcode, open Settings, then Accounts, select the team, choose Manage Certificates, then the plus button, then **Developer ID Application**. Xcode makes the private key in your login keychain and installs the certificate beside it. (The other way: make a certificate signing request with Keychain Access, Certificate Assistant, and upload it at developer.apple.com, Certificates. Choose **Developer ID Application**, not Developer ID Installer.)
2. **Check that the keychain sees it, and copy its name.**

   ```sh
   security find-identity -v -p codesigning
   ```

   The line you need reads `"Developer ID Application: Your Name (TEAMID)"`. That whole quoted text is `LOOM_SIGN_IDENTITY`. The ten characters in brackets are your Team ID.
3. **Make an app-specific password for notarisation.** Sign in at account.apple.com, open Sign-In and Security, then App-Specific Passwords, and make one named, for example, "LoomDSP notary". Apple shows it once.
4. **Store it as a notary profile in your keychain.** Run this and paste the app-specific password when it asks:

   ```sh
   xcrun notarytool store-credentials loomdsp-notary --apple-id YOUR_APPLE_ID_EMAIL --team-id TEAMID
   ```

   It checks the password with Apple, then keeps it in the login keychain under the name `loomdsp-notary`. That name is `LOOM_NOTARY_PROFILE`. (An App Store Connect API key works too: `store-credentials` takes `--key`, `--key-id`, and `--issuer` instead.)
5. **Back up the certificate.** In Keychain Access, find the Developer ID Application certificate under My Certificates, export it with its private key as a `.p12` file with a strong password, and keep the file and its password in your password manager. Delete the exported file from the disk afterwards. If the key is lost, the certificate cannot be used again; Apple allows only a few Developer ID certificates per team.

## Each signed build

Build on a Mac with a network connection: signing asks Apple's time stamp server, and notarisation uploads the app.

```sh
export LOOM_SIGN_IDENTITY="Developer ID Application: Your Name (TEAMID)"
export LOOM_NOTARY_PROFILE=loomdsp-notary
cargo build --release -p loom-app -p loom-cli
scripts/package-release.sh macos arm64
```

Notarisation usually takes a few minutes. The script waits, staples the ticket, and prints `signed, notarised, and stapled` at the end. If Apple rejects the app, the script stops, prints the submission ID, and gives the command that shows Apple's log: `xcrun notarytool log SUBMISSION_ID --keychain-profile loomdsp-notary`.

For Intel Macs from an Apple Silicon Mac, add the target first, then build and package for it:

```sh
rustup target add x86_64-apple-darwin
cargo build --release -p loom-app -p loom-cli --target x86_64-apple-darwin
scripts/package-release.sh macos x86_64 x86_64-apple-darwin
```

The zips are in `dist/`. To sign an app that is already built, without packaging it: `scripts/sign-macos.sh path/to/LoomDSP.app`.

## Check the result on a second Mac

Download or copy the zip to a Mac that has never run LoomDSP, unzip it, and run these on the unzipped app before you open it:

```sh
codesign --verify --deep --strict --verbose=2 LoomDSP.app
spctl --assess --type execute --verbose=2 LoomDSP.app
xcrun stapler validate LoomDSP.app
```

| Command | Good answer |
|---|---|
| `codesign --verify` | `valid on disk` and `satisfies its Designated Requirement` |
| `spctl --assess` | `accepted` and `source=Notarized Developer ID` |
| `stapler validate` | `The validate action worked!` |

`spctl` answering `rejected` means the app is not notarised. `source=Unnotarized Developer ID` means it was signed but not notarised. Then double-click the app: macOS asks once whether to open an app downloaded from the internet, and opens it after Open. Play `subtractive.ron` with Hold note and a MIDI keyboard, to check that sound and MIDI work under the hardened runtime.

## What to send testers

- The zip for their Mac: `macos-arm64` for Apple Silicon, `macos-x86_64` for Intel. In System Settings, General, About, a chip name such as "Apple M1" means Apple Silicon.
- Its SHA-256, from `shasum -a 256 dist/*.zip`, so they can check the download.
- The note to unzip it and keep `LoomDSP.app` and the `patch-library` folder side by side. `README.txt` in the zip has the first-launch steps.

## In CI

The release workflow does not sign yet (see the [releases spec](../design/releases.md#signing)). When it does, it runs the same `scripts/sign-macos.sh`: the workflow imports the `.p12` into a temporary keychain, runs `notarytool store-credentials` into the same keychain, and sets the three settings above. The certificate, its password, and the notary password then live only in GitHub secrets that Brylie sets, and signing stays off while those secrets do not exist.
