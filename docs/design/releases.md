# Release Downloads Specification

How a tagged version of LoomDSP becomes downloads for macOS, Windows, and Linux, for people who do not build from source.

- **Kind:** living specification.
- **Status:** Agreed
- **Decision behind it:** [ADR-0027](../adr/0027-prebuilt-release-downloads.md)
- **Use case and requirements:** NFR-PORT-01 (the app builds on all three systems), NFR-OSS-03.
- **Code:** `.github/workflows/release.yml`, `scripts/bundle-macos.sh`, `scripts/package-release.sh`.

<!-- Spec first: agree on this before building. Keep it true as the code is
     built. See README.md in this folder. -->

## Goal

A musician opens the GitHub releases page, downloads one file for their computer, unpacks it, and opens LoomDSP. They never install Rust.

A maintainer pushes one tag, and the downloads appear on the release page with checksums.

## Behaviour

### Tags and releases

| Tag | Release kind |
|---|---|
| `v0.1.0-alpha.1` (any tag with a `-` suffix) | Pre-release |
| `v1.0.0` (no suffix) | Full release |

The tag, without the `v` and without any `-` suffix, must equal the `version` in the workspace `Cargo.toml`. The workflow stops if they differ. So `v0.1.0-alpha.1` needs version `0.1.0`. *Why:* the version shown in the app must not disagree with the tag. The suffix is a release label and does not change the code version.

The file names use the whole tag without the `v` (`0.1.0-alpha.1`), so the downloads say which release they are from.

### Downloads

Each release carries these files, with `VERSION` as the tag without the `v`.

| File | Contents |
|---|---|
| `LoomDSP-VERSION-macos-arm64.zip` | `LoomDSP.app` for Apple Silicon, `patch-library/patches/`, `LICENSE`, `README.txt` |
| `LoomDSP-VERSION-macos-x86_64.zip` | The same for Intel Macs |
| `LoomDSP-VERSION-windows-x86_64.zip` | `loom-app.exe`, `loom.exe`, `patch-library/patches/`, `LICENSE`, `README.txt` |
| `LoomDSP-VERSION-linux-x86_64.tar.gz` | `loom-app`, `loom`, `patch-library/patches/`, `LICENSE`, `README.txt` |
| `SHA256SUMS.txt` | One SHA-256 line per file above |

`README.txt` is short and plain. It says how to open the app on that system (see "First launch") and links to the [getting-started guide](../guide/getting-started.md).
The packaged `patch-library/patches` folder holds the [library patches](patch-library.md) until the app's patch library browser can download them. It has a `.loomdsp-bundled-library` marker. It lets the app recognize a library patch opened from the download folder when macOS runs a translocated copy of the app.

The release notes are generated from the merged pull requests, followed by a fixed note that early alpha builds are unsigned and can break old patches.

### Workflow

1. **Trigger.** A push of a tag matching `v*`, or a manual run (`workflow_dispatch`).
2. **Check.** Confirm the tag matches the `Cargo.toml` version (see above). A manual run uses the `Cargo.toml` version.
3. **Build.** One job per target builds `loom-app` and `loom` in release mode.
4. **Smoke test.** Each job runs the binary it just built, with no audio device and no window:
   - `loom-app patch-library/patches/subtractive.ron --dump-ui --frames 4800` exits with code 0 and prints JSON.
   - `loom render patch-library/patches/subtractive.ron -o smoke.wav --note 60` writes a non-empty file.
5. **Package.** Pack the files in the table, using `scripts/package-release.sh`.
6. **Upload.** Upload each archive as a workflow artifact.
7. **Publish** (tag runs only, not manual runs). One final job downloads the artifacts, writes `SHA256SUMS.txt`, and creates the GitHub release with all files.

A manual run stops after step 6. It uploads artifacts so a maintainer can download and test them, and it publishes nothing.

### Release checklist

Before pushing a tag, a maintainer:

1. Runs the workflow by hand and checks that it passes.
2. Reads the descriptions of the pull requests merged since the last release, and notes every break they list (AGENTS.md requires each one to list its breaks).

After the release is created, the maintainer edits its notes to add those breaks under a "Breaking changes" heading. *Why:* the generated notes list pull request titles only, so the breaks would be lost without this step, and a downloaded alpha can stop opening old patches.

### Signing

The release workflow signs nothing yet. Signing code that cannot be tested should not run in a job that can write releases, so CI signing waits until the certificates exist and their secrets are set.

On macOS, a local build can be signed and notarised already. `scripts/package-release.sh` runs `scripts/sign-macos.sh` on the app before it is zipped. With `LOOM_SIGN_IDENTITY` set, that script signs with the Developer ID certificate and the hardened runtime, using the entitlements in `scripts/macos-entitlements.plist`. With `LOOM_NOTARY_PROFILE` set too, it notarises the app with `notarytool` and staples the ticket. Both settings are names: the key and the password stay in the keychain. With neither set, it says so and leaves the ad hoc signature. The steps for the certificate and the profile are in [macOS signing](../dev/macos-signing.md). *Why a script of its own:* the same step serves a build on Brylie's Mac now and the workflow later, so the workflow only has to fill a temporary keychain and set the names.

Without a certificate, `scripts/bundle-macos.sh` signs the bundle ad hoc, which needs no certificate. *Why:* the linker signs only the bare binary, and that signature does not cover `Info.plist`. A bundle signed that way fails `codesign --verify`, and a downloaded copy can be reported as damaged, with no way to open it from System Settings. An ad hoc signature over the whole bundle is valid, so the player meets the ordinary first-launch check in the table below.

Signing in the workflow is added in a later change that updates this section:

| System | Needs | Where it goes |
|---|---|---|
| macOS | Developer ID certificate and notarisation credentials, as GitHub secrets | The workflow imports the certificate into a temporary keychain, stores the notary profile there, and sets the names. `scripts/package-release.sh` then signs, notarises, and staples as it does locally. |
| Windows | A signing certificate, or a signing service account | The workflow signs `loom-app.exe` and `loom.exe` before packaging. |

*Why later, not now:* the path without a certificate is the one we can test in CI today. The ADR keeps the door open, because every build already goes through one packaging script.

### First launch

Builds without a certificate make the operating system warn. `README.txt`, the project README, and the getting-started guide give these steps. A notarised macOS build only asks once whether to open an app downloaded from the internet, and its `README.txt` says so instead: `scripts/package-release.sh` chooses the text by checking the stapled ticket.

| System | What happens | What to do |
|---|---|---|
| macOS | The app is not opened, because Apple cannot check it | Close the message. In System Settings, Privacy & Security, choose **Open Anyway** beside LoomDSP, enter the password, and choose **Open Anyway** again. On macOS 14 or older, right-click the app and choose **Open**. Since macOS 15, that right-click no longer passes the check. |
| Windows | SmartScreen shows "Windows protected your PC" | Choose **More info**, then **Run anyway**. |
| Linux | No warning | Run `chmod +x loom-app` if the file is not executable, then `./loom-app`. |

Each page says why the warning appears (the build is not signed yet) and how to check the download: compare its SHA-256 with `SHA256SUMS.txt`.

## Rules

1. **One tag, one release.** The files come only from the tagged commit. *Why:* anyone can rebuild the same release from source.
2. **Checksums are published.** *Why:* people can check that a download is the file we built.
3. **A manual run never publishes.** *Why:* a dry run must be safe to start at any time.
4. **Permissions are minimal.** Build jobs have read access. Only the final job can write releases. *Why:* a compromised build step must not be able to change releases.
5. **Actions are pinned** to versions, as in `ci.yml`. *Why:* the release workflow runs with write access, so it must not change under us.
6. **The Linux build uses the oldest Ubuntu runner we support.** *Why:* a binary built against a newer C library does not start on older systems.

## Acceptance criteria

- [ ] Given a tag that matches `Cargo.toml`, when it is pushed, then a release appears with the five files in the table.
- [ ] Given a tag that does not match `Cargo.toml`, when it is pushed, then the workflow fails before building.
- [ ] Given a tag with a `-` suffix, when the release is made, then it is marked as a pre-release.
- [ ] Given a manual run, when it ends, then artifacts exist and no release was created.
- [ ] Given a built binary, when the smoke test runs, then it exits with code 0 on each system, including Intel macOS.
- [ ] Given a tag that was deleted before publishing, when the release step runs, then it fails and creates no release.
- [ ] Manual, on each system: download the release, check the checksum, open the app following `README.txt`, play `subtractive.ron` with a MIDI keyboard or **Hold note**, and hear sound.
- [ ] Manual: `loom --help` runs from the unpacked Windows and Linux archives.

### macOS signing

- [x] Given a bundle from `scripts/bundle-macos.sh`, when it is checked with `codesign --verify --deep --strict`, then it is valid (it is signed ad hoc over the whole bundle).
- [x] Given no `LOOM_SIGN_IDENTITY`, when `scripts/package-release.sh macos arm64` runs, then `scripts/sign-macos.sh` says the app keeps its ad hoc signature, exits 0, and the zip's `README.txt` gives the Open Anyway steps.
- [x] Given `LOOM_SIGN_IDENTITY=-` (an ad hoc stand-in for a certificate), when `scripts/sign-macos.sh` runs, then the app is signed with the hardened runtime and the audio input entitlement, and it starts.
- [ ] Manual: with Brylie's Developer ID and notary profile set, the script signs, notarises, and staples; on a second Mac, `spctl --assess` answers `source=Notarized Developer ID` and `xcrun stapler validate` succeeds ([macOS signing](../dev/macos-signing.md)).
- [ ] Manual: the notarised app plays `subtractive.ron` with sound from a MIDI keyboard, so the hardened runtime blocks neither audio nor MIDI.
- [ ] Manual: on macOS 15 or later, a downloaded build without a Developer ID opens after Open Anyway in System Settings, as `README.txt` says.

## Out of scope

- Signing and notarisation in the workflow, and getting the certificates (see Signing above). Signing a local macOS build is in scope.
- Installers: a macOS disk image, a Windows MSI, a Linux AppImage.
- Package managers (Homebrew, winget, Flathub).
- Linux on ARM, and Windows on ARM.
- Automatic updates inside the app.
- Plugin and standalone export of patches (ADR-0004, roadmap "Later").

## Open points

- **Which Ubuntu runner is the oldest we support?** The leaning is the oldest hosted runner that still gets the ALSA and graphics packages the build needs. Decide when the workflow is first run.
- **App icon.** The macOS bundle has no icon yet. An icon needs a design.
- **Intel macOS.** The Intel build runs on the `macos-15-intel` runner. If GitHub retires that runner, build Intel by cross-compiling on Apple Silicon (no smoke test), or ship Apple Silicon only and say so.
