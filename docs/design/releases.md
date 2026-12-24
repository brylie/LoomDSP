# Release Downloads Specification

How a tagged version of Kudelma becomes downloads for macOS, Linux, and Windows, for people who do not build from source.

- **Kind:** living specification.
- **Status:** Agreed
- **Decisions behind it:** [ADR-0027](../adr/0027-prebuilt-release-downloads.md), [ADR-0097](../adr/0097-versions-and-what-a-release-promises.md) (versions, platforms, publishing, signing), [ADR-0102](../adr/0102-windows-gets-an-experimental-download.md) (Windows)
- **Use case and requirements:** NFR-PORT-01 (the app builds on all three systems), NFR-OSS-03.
- **Code:** `.github/workflows/release.yml`, `.github/release.yml`, `scripts/release_version.py`, `scripts/bundle-macos.sh`, `scripts/package-release.sh`, `scripts/sign-macos.sh`, `packaging/macos/` (the install window's settings and background, and the app icon), `packaging/windows/` (the app icon).
- **Maintainer steps:** [Releasing](../dev/releasing.md).

<!-- Spec first: agree on this before building. Keep it true as the code is
     built. See README.md in this folder. -->

## Goal

A musician opens the GitHub releases page, downloads one file for their computer, unpacks it, and opens Kudelma. They never install Rust.

A maintainer publishes one release in the GitHub interface, and the downloads and checksums appear on it.

## Behaviour

### Tags and releases

| Tag | Release kind |
|---|---|
| `v0.1.0-rc.1` (a tag with a `-alpha.N`, `-beta.N`, or `-rc.N` label) | Pre-release |
| `v0.1.0` (no label) | Full release |

Any other tag that starts with `v` stops the workflow, including `v0.1.0-rc1`. *Why:* SemVer compares a dotted number as a number, so `rc.10` comes after `rc.9`, but `rc10` comes before `rc2` (ADR-0097).

The tag, without the `v` and without its label, must equal the `version` in the workspace `Cargo.toml`. The workflow stops if they differ. So `v0.1.0-rc.1` needs version `0.1.0`. *Why:* the version shown in the app must not disagree with the tag. The label marks a release and does not change the code version.

The file names use the whole tag without the `v` (`0.1.0-rc.1`), so the downloads say which release they are from.

### Downloads

Each release carries these files, with `VERSION` as the tag without the `v`.

| File | Contents |
|---|---|
| `Kudelma-VERSION-macos-arm64.dmg` | A disk image with `Kudelma.app` for Apple Silicon, with `LICENSE` inside the app, and a shortcut to the Applications folder |
| `Kudelma-VERSION-linux-x86_64.tar.gz` | `kudelma-app`, `kudelma`, `patch-library/patches/`, `LICENSE`, `README.txt` |
| `Kudelma-VERSION-windows-x86_64.zip` | `kudelma-app.exe`, `kudelma.exe`, `patch-library/patches/`, `LICENSE`, `README.txt` |
| `SHA256SUMS.txt` | One SHA-256 line per file above |

The Windows download is **experimental** (ADR-0102). The project has no Windows certificate and no Windows computer. So the website, the release's Downloads section, the README, and the getting-started guide all say that it is experimental and unsigned, and ask for reports. The word goes away when a person has passed the manual checks below on a Windows computer.

The Windows binaries hold Microsoft's C runtime, so they start on a computer that never installed it. A double-click on `kudelma-app.exe` opens the app with no console window beside it. If the app cannot start, or stops on a fault, a message box gives the reason and the address for reports. *Why:* without a console the player would otherwise see nothing. The box shows only when standard error leads nowhere, so a script or a CI run never waits for a click. The file shows the app's icon, `packaging/windows/kudelma.ico`, which `scripts/make-windows-icon.py` packs from the same pictures as the macOS icon.

Intel Macs get no download: the project has no Intel Mac to check a release on (ADR-0097). It can come back with one line in the workflow.

The macOS disk image opens as one Finder window, the install window: the app on the left, the Applications folder on the right, and a background picture between them that shows the player to drag the app across. The window is 640 × 400 points with icons at 128 points, laid out by `packaging/macos/dmg-settings.py`. The background, `packaging/macos/dmg-background.tiff` at 1x and 2x, is dark like the canvas: a gold cable runs from the app to Applications, with the words "Drag Kudelma to Applications". Grey pills sit under Finder's icon labels, so the label text reads in both Light Mode (black) and Dark Mode (white). *Why a cable:* dragging the app across is patching it into the Mac.

The app's icon is the canvas in one picture: modules woven together by cables, as in woven cloth. Kudelma is Finnish for something woven. `scripts/bundle-macos.sh` builds `AppIcon.icns` from `packaging/macos/AppIcon.iconset`, whose 16, 32, and 64 pixel sizes are drawn by hand rather than scaled down from the master. The SVG sources of the icon and the background are in `packaging/macos/source`. [dmgbuild](https://github.com/dmgbuild/dmgbuild) (MIT) writes the layout into the image, run at a pinned version through `uvx` or `pipx`. *Why a disk image:* it is how Mac players expect to install an app, and dragging to Applications puts Kudelma where Launchpad, Spotlight, and updates find it. *Why dmgbuild:* it writes the window's layout directly, while the usual way scripts Finder, which needs a screen and is unreliable on a CI machine. The disk image holds no patches, no `README.txt`, and no loose `LICENSE`: the window explains itself, the player copies only the app, and the app bundles no library patches ([patch library](patch-library.md), rule 12). Players get patches from the patch library.

The `README.txt` in the Linux and Windows archives is short and plain. It says how to open the app (see "First launch") and links to the [getting-started guide](../guide/getting-started.md). Their `patch-library/patches` folder holds the [library patches](patch-library.md) until the app's patch library browser can download them. It has a `.kudelma-bundled-library` marker, so the app recognizes a library patch opened from the download folder.

The release notes are the changelog. The maintainer writes them in the GitHub interface: GitHub generates the list from the titles of the pull requests merged since a previous tag, grouped by the type in each Conventional Commits title (`.github/release.yml`), and the maintainer adds to **Breaking changes** how to move each patch. The workflow then adds a **Downloads** section at the end (see Workflow, step 9). `scripts/release_version.py` names the previous tag to pick:

- A pre-release starts after the newest earlier release tag of any kind, so rc.2 lists what changed since rc.1.
- A full release starts after the newest earlier full release, so 0.2.0 lists everything since 0.1.0.
- With no such tag (the first rc, and 0.1.0), it names none. *Why:* a list from the start of the project would hold over a thousand pull requests, so the maintainer writes a short summary instead.

### Workflow

1. **Trigger.** A release is published in the GitHub interface (`release: published`), as a pre-release or a full release. Saving a draft fires only `created`, so a draft never builds. A manual run (`workflow_dispatch`) is a dry run.
2. **Check.** `scripts/release_version.py` checks the release's tag: its form, that it matches the `Cargo.toml` version (see above), and that the pre-release box agrees with its label. The tag's commit must be on `main`. Any failure stops the run before it builds or signs. A manual run uses the `Cargo.toml` version.
3. **Build.** One job per target builds `kudelma-app` and `kudelma` in release mode, without debug info and with debug sections stripped, keeping symbol names. *Why:* the release profile keeps line tables for local profiling, and on Linux they stay inside the binaries.
4. **Smoke test.** Each job runs the binary it just built, with no audio device and no window:
   - `kudelma-app patch-library/patches/subtractive.ron --dump-ui --frames 4800` exits with code 0 and prints JSON.
   - `kudelma render patch-library/patches/subtractive.ron -o smoke.wav --note 60` writes a non-empty file.
5. **Sign** (macOS, published releases only). With the six signing secrets set, fill a temporary keychain and name it for the packaging script (see Signing). With none set, note that the build is unsigned and go on. With only some set, fail.
6. **Package.** Pack the files in the table, using `scripts/package-release.sh`.
7. **Check signature** (macOS, when signed). Check the disk image's signature, its stapled ticket, and Gatekeeper's verdict; then mount it and check the same for the app inside. Fail if any check fails.
8. **Keep.** Upload each archive as a workflow artifact.
9. **Upload** (published releases only). One final job downloads the artifacts, writes `SHA256SUMS.txt`, and uploads all files to the release that started the run, replacing any with the same name. It then adds a **Downloads** section to the end of the notes: the systems, whether the macOS app is signed, and what the release promises about patches (a pre-release, a 0.x beta release, or from 1.0.0 the full promise). A re-run replaces the section and keeps the notes above it.

A manual run stops after step 8. It builds unsigned, never reaches the signing secrets, uploads artifacts so a maintainer can download and test them, and changes no release.

### Downloads on the website

The front page offers the highest full version with downloads. Until the first full release, it offers the highest published pre-release. It compares version numbers and the dotted label number as numbers. The page labels a candidate, alpha or beta, and explains what that version promises about patches.

The Pages build reads the GitHub releases list. A release must have a valid tag, a matching pre-release flag, an uploaded checksum file and an uploaded package for at least one supported system. Drafts and releases still waiting for files do not replace a working download. The page shows only packages present on that release. It gives the platform, processor, file type and size, links to the notes and checksums, and reports macOS signing only when the release workflow states it. No release notes are rendered as HTML.

The section links to installation help and the source build. With no usable data it points to GitHub Releases. The visitor needs no JavaScript and makes no request to GitHub until they follow a link.

A successful Release run for a published release triggers a Pages build from the default branch. The release event itself arrives before the packages exist. Dry runs and failed builds do not trigger deployment.

### Release checklist

Before publishing, the maintainer generates the notes in the GitHub interface and fills **Breaking changes** from the descriptions of the pull requests in the list (AGENTS.md requires each one to list its breaks). *Why:* the generated notes list pull request titles only, so the breaks would be lost without this step, and a downloaded pre-release can stop opening old patches.

After the upload, the maintainer downloads and opens each file.

The release is public without downloads while it builds, for 20 to 30 minutes, and stays so if the build fails. A failed build of a flaky step is re-run; a fault in the code means deleting that release and its tag, and publishing the next rc number.

The steps, and how to pull a bad release, are in [Releasing](../dev/releasing.md).

### Signing

The macOS app is signed with a Developer ID certificate and notarised by Apple when the six signing secrets are set in the `release` environment. The workflow imports the certificate into a keychain that lives only for the job, stores the notarisation API key there as a `notarytool` profile, and sets the names `KUDELMA_SIGN_IDENTITY`, `KUDELMA_NOTARY_PROFILE`, and `KUDELMA_NOTARY_KEYCHAIN`. `scripts/package-release.sh` then runs `scripts/sign-macos.sh`, which signs, notarises, and staples the app, and again on the disk image once the app is in it. **Check signature** then checks the disk image, and the app inside it. *Why both:* the stapled image opens with no network check, and the stapled app passes Gatekeeper on its own once it is in Applications, even offline. The secrets, and the commands that set them, are in [Releasing](../dev/releasing.md#set-up-once-on-github).

With no secrets set, the build is unsigned, and the workflow and the release notes say so. *Why:* the path without a certificate must keep working, for a dry run from a branch and before the secrets exist.

A local build on the maintainer's Mac is signed the same way. With `KUDELMA_SIGN_IDENTITY` set, `scripts/sign-macos.sh` signs with the Developer ID certificate and the hardened runtime, using the entitlements in `scripts/macos-entitlements.plist`. With `KUDELMA_NOTARY_PROFILE` set too, it notarises the app with `notarytool` and staples the ticket. Both settings are names: the key and the password stay in the keychain. With neither set, it says so and leaves the ad hoc signature. The steps for the certificate and the profile are in [macOS signing](../dev/macos-signing.md). *Why a script of its own:* the same step serves a build on the maintainer's Mac and the workflow, so the workflow only has to fill a temporary keychain and set the names.

Without a certificate, `scripts/bundle-macos.sh` signs the bundle ad hoc, which needs no certificate. *Why:* the linker signs only the bare binary, and that signature does not cover `Info.plist`. A bundle signed that way fails `codesign --verify`, and a downloaded copy can be reported as damaged, with no way to open it from System Settings. An ad hoc signature over the whole bundle is valid, so the player meets the ordinary first-launch check in the table below.

| System | Needs | Where it goes |
|---|---|---|
| macOS | Developer ID certificate and a notarisation API key, as GitHub secrets | The workflow fills a temporary keychain and sets the names. `scripts/package-release.sh` signs, notarises, and staples `Kudelma.app`, then the disk image that holds it, as it does locally. |
| Windows | A signing certificate, or a signing service account | Not yet: the Windows download is unsigned (ADR-0102). |

### First launch

Builds without a certificate make the operating system warn. The project README and the getting-started guide give these steps, and on Linux and Windows the archive's `README.txt` too. A notarised macOS build only asks once whether to open an app downloaded from the internet, and the release notes say whether a release is signed.

| System | What happens | What to do |
|---|---|---|
| macOS | The app is not opened, because Apple cannot check it | Close the message. In System Settings, Privacy & Security, choose **Open Anyway** beside Kudelma, and confirm with **Open Anyway** and the password when asked. On macOS 14 or older, right-click the app and choose **Open**. Since macOS 15, that right-click no longer passes the check. |
| Linux | No warning | Run `chmod +x kudelma-app` if the file is not executable, then `./kudelma-app`. |
| Windows | **Windows protected your PC** may appear. Smart App Control, where it is on, can block the app. | Choose **More info**, then **Run anyway**. Smart App Control has no exception for one app: leave it on, and wait for a signed build. |

Each page says why the warning appears (the build is not signed yet) and how to check the download: compare its SHA-256 with `SHA256SUMS.txt`.

## Rules

1. **One tag, one release.** The files come only from the tagged commit. *Why:* anyone can rebuild the same release from source.
2. **Checksums are published.** *Why:* people can check that a download is the file we built.
3. **A manual run never changes a release and never signs.** *Why:* a dry run must be safe to start at any time.
4. **Permissions are minimal.** Build jobs have read access. Only the final job can write releases, and it holds no signing secrets. The signing secrets live in a `release` environment that only `v*` tags can use, and reach only the step that fills the keychain. A tag ruleset lets only the maintainer create, move, or delete a `v*` tag. *Why:* a compromised build step must not be able to change releases, and nothing but a published release must be able to read the certificate.
5. **The workflow never creates a release.** It only adds files to the one a person published. *Why:* the release, its tag, and its notes are one decision made in one place.
6. **Actions are pinned** to versions, as in `ci.yml`. *Why:* the release workflow runs with write access, so it must not change under us.
7. **The Linux build uses the oldest Ubuntu runner we support.** *Why:* a binary built against a newer C library does not start on older systems.

## Acceptance criteria

- The website selects a published version with downloads, prefers a full release and labels pre-releases. It skips drafts, invalid tags, missing checksums and incomplete uploads.
- Download links match the files on that release. The page gives their size and format and links to the installation guide, release notes, checksums and source build.
- The download section works without JavaScript and still leads to GitHub when the release list is unavailable.
- Pages refreshes after a successful published release build and ignores dry runs and failures.

- [ ] Given a published release whose tag matches `Cargo.toml`, when the workflow ends, then the release has the four files in the table and a **Downloads** section.
- [x] Given a tag that does not match `Cargo.toml`, one written `rc1`, or a pre-release box that disagrees with the label, then the workflow fails before building (`scripts/tests/test_release_version.py`).
- [ ] Given a tag whose commit is not on `main`, then the workflow fails before building.
- [x] Given an rc tag after another, `scripts/release_version.py` names the previous tag as the notes' start; given a full release, the previous full release (`scripts/tests/test_release_version.py`).
- [ ] Given a saved draft, then no workflow runs.
- [ ] Given all six signing secrets and a published release, then the macOS disk image, and the app inside it, pass `codesign --verify`, `stapler validate`, and `spctl --assess`, and the Downloads section says it is signed.
- [ ] Given no signing secrets, when the workflow runs, then it notes that the build is unsigned, and the Downloads section says so.
- [ ] Given only some signing secrets, when the workflow runs, then the macOS build fails and names the missing ones.
- [ ] Given a manual run, when it ends, then artifacts exist, the app is unsigned, and no release changed.
- [ ] Given a re-run of a published release, then the files and the Downloads section are replaced, and the notes above it are kept.
- [ ] Given a built binary, when the smoke test runs, then it exits with code 0 on each system.
- [x] Given `fnox.toml` and the release workflow, then they name the same six CI signing secrets (`scripts/tests/test_release_version.py`).
- [ ] Manual, on each system: download the release, check the checksum, install and open the app as the getting-started guide says, play `subtractive.ron` with a MIDI keyboard or **Hold note**, and hear sound.
- [ ] Manual: the macOS disk image opens as the install window, with the app on the left, Applications on the right, and the background between them; dragging the app to Applications installs it.
- [ ] Manual: `kudelma --help` runs from the unpacked Linux archive.
- [x] Given no usable graphics system, when `kudelma-app.exe` starts with no console, then a box headed "Kudelma could not start" opens (the release workflow's Windows build).
- [ ] Manual, on a Windows computer: `kudelma-app.exe` shows the app's icon, and a double-click opens the app with no console window.
- [x] Given a release with a Windows zip, then the website offers it as experimental and unsigned; given one without, the page still works (`site/scripts/releases.test.mjs`).

### macOS signing

- [x] Given a bundle from `scripts/bundle-macos.sh`, when it is checked with `codesign --verify --deep --strict`, then it is valid (it is signed ad hoc over the whole bundle).
- [x] Given no `KUDELMA_SIGN_IDENTITY`, when `scripts/package-release.sh macos arm64` runs, then `scripts/sign-macos.sh` says the app keeps its ad hoc signature and the disk image is left unsigned, exits 0, and the disk image is written.
- [x] Given `KUDELMA_SIGN_IDENTITY=-` (an ad hoc stand-in for a certificate), when `scripts/sign-macos.sh` runs, then the app is signed with the hardened runtime and the audio input entitlement, and it starts.
- [ ] Manual: with Brylie's Developer ID and notary profile set, the script signs, notarises, and staples; on a second Mac, `spctl --assess` answers `source=Notarized Developer ID` and `xcrun stapler validate` succeeds ([macOS signing](../dev/macos-signing.md)).
- [ ] Manual: the notarised app plays `subtractive.ron` with sound from a MIDI keyboard, so the hardened runtime blocks neither audio nor MIDI.
- [ ] Manual: on macOS 15 or later, a downloaded build without a Developer ID opens after Open Anyway in System Settings, as the getting-started guide says.

## Out of scope

- Windows signing, and getting a Windows certificate (see Signing above).
- A download for Intel Macs, until it can be checked by hand (ADR-0097).
- Installers for Windows and Linux: a Windows MSI, a Linux AppImage.
- Package managers (Homebrew, winget, Flathub).
- Linux on ARM, and Windows on ARM.
- Automatic updates inside the app.
- Plugin and standalone export of patches (ADR-0004, roadmap "Later").

## Open points

- **Which Ubuntu runner is the oldest we support?** The leaning is the oldest hosted runner that still gets the ALSA and graphics packages the build needs. Decide when the workflow is first run.
- **Intel macOS.** If Intel downloads come back, they build on the `macos-15-intel` runner while it exists. Once GitHub retires it, the only path is cross-compiling on Apple Silicon, with no smoke test.
