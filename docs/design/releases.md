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
| `Kudelma-VERSION-linux-x86_64.tar.gz` | `kudelma-app`, `kudelma`, `install.sh`, `desktop/` (the menu entry and the icons), `patch-library/patches/`, `LICENSE`, `README.txt` |
| `Kudelma-VERSION-windows-x86_64.zip` | `kudelma-app.exe`, `kudelma.exe`, `patch-library/patches/`, `LICENSE`, `README.txt` |
| `SHA256SUMS.txt` | One SHA-256 line per file above |

The Windows download is **experimental** (ADR-0102). The project has no Windows certificate and no Windows computer. So the website, the release's Downloads section, the README, and the getting-started guide all say that it is experimental and unsigned, and ask for reports. The word goes away when a person has passed the manual checks below on a Windows computer.

The Windows binaries hold Microsoft's C runtime, so they start on a computer that never installed it. A double-click on `kudelma-app.exe` opens the app with no console window beside it. If the app cannot start, or stops on a fault, a message box gives the reason and the address for reports. *Why:* without a console the player would otherwise see nothing. The box shows only when standard error leads nowhere, so a script or a CI run never waits for a click. The file shows the app's icon, `packaging/windows/kudelma.ico`, which `scripts/make-windows-icon.py` packs from the same pictures as the macOS icon.

On Linux, `install.sh` puts Kudelma in the applications menu, for the current user only. It writes a menu entry (`io.github.brylie.kudelma.desktop`) and the icon in seven sizes under `XDG_DATA_HOME`, or `~/.local/share` when that is not set, and a link to the app in `~/.local/bin`. `install.sh --uninstall` removes those files. *Why no sudo:* a player can see everything it changes, and undo it.

- The app stays in the unpacked folder, and the entry names it there. After moving the folder, or unpacking a newer version, the player runs `install.sh` again. If the folder is deleted, `TryExec` lets the desktop hide the entry. *Why not copy it:* one copy of the app is easier to understand and to remove.
- The entry's name, its `StartupWMClass`, and the window's own ID (the Wayland app ID and the X11 window class, set in `kudelma-app`) are the same. *Why:* otherwise the desktop shows the open window as a second app with no icon.
- The script leaves a file at `~/.local/bin/kudelma-app` alone when it is not a link to a Kudelma app. It refuses to run with sudo, and in a folder whose name has a character the entry cannot hold.
- The entry opens no file type. *Why:* `.ron` is a general format that other programs use too, so taking it over would surprise people.
- The icon is the one from macOS. `packaging/linux/icon-48.png` is the small drawing, `icon-16-32.svg`, at 48 pixels, a size many Linux desktops use and macOS does not.

`scripts/check-linux-install.sh` checks the packed download in the workflow. It cannot show a real desktop's menu or dock, Wayland, sound, or MIDI, so those stay manual checks.

Intel Macs get no download: the project has no Intel Mac to check a release on (ADR-0097). It can come back with one line in the workflow.

The macOS disk image opens as one Finder window, the install window: the app on the left, the Applications folder on the right, and a background picture between them that shows the player to drag the app across. The window is 640 × 400 points with icons at 128 points, laid out by `packaging/macos/dmg-settings.py`. The background, `packaging/macos/dmg-background.tiff` at 1x and 2x, is dark like the canvas: a gold cable runs from the app to Applications, with the words "Drag Kudelma to Applications". Grey pills sit under Finder's icon labels, so the label text reads in both Light Mode (black) and Dark Mode (white). *Why a cable:* dragging the app across is patching it into the Mac.

The app's icon is the canvas in one picture: modules woven together by cables, as in woven cloth. Kudelma is Finnish for something woven. `scripts/bundle-macos.sh` builds `AppIcon.icns` from `packaging/macos/AppIcon.iconset`, whose 16, 32, and 64 pixel sizes are drawn by hand rather than scaled down from the master. The SVG sources of the icon and the background are in `packaging/macos/source`. [dmgbuild](https://github.com/dmgbuild/dmgbuild) (MIT) writes the layout into the image, run at a pinned version through `uvx` or `pipx`. *Why a disk image:* it is how Mac players expect to install an app, and dragging to Applications puts Kudelma where Launchpad, Spotlight, and updates find it. *Why dmgbuild:* it writes the window's layout directly, while the usual way scripts Finder, which needs a screen and is unreliable on a CI machine. The disk image holds no patches, no `README.txt`, and no loose `LICENSE`: the window explains itself, the player copies only the app, and the app bundles no library patches ([patch library](patch-library.md), rule 12). Players get patches from the patch library.

The `README.txt` in the Linux and Windows archives is short and plain. It says how to open the app (see "First launch") and links to the [getting-started guide](../guide/getting-started.md). Their `patch-library/patches` folder holds the [library patches](patch-library.md) until the app's patch library browser can download them. It has a `.kudelma-bundled-library` marker, so the app recognizes a library patch opened from the download folder.

The release notes are the changelog. The maintainer writes them in the GitHub interface: GitHub generates the list from the titles of the pull requests merged since a previous tag, grouped by the type in each Conventional Commits title (`.github/release.yml`), and the maintainer adds to **Breaking changes** how to move each patch. The workflow then adds a **Downloads** section at the end (see Workflow, step 10). `scripts/release_version.py` names the previous tag to pick:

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
7. **Check the Linux install.** `scripts/check-linux-install.sh` unpacks the download into a folder with a space and other awkward characters in its name, installs it into a temporary home, validates the menu entry, starts the app from it on a virtual X screen, checks the window's ID, and uninstalls.
8. **Check signature** (macOS, when signed). Check the disk image's signature, its stapled ticket, and Gatekeeper's verdict; then mount it and check the same for the app inside. Fail if any check fails.
9. **Keep.** Upload each archive as a workflow artifact.
10. **Attest and upload** (published releases only). One final job downloads the artifacts, writes `SHA256SUMS.txt`, attests every file in the table (see Attestations), and uploads all files to the release that started the run, replacing any with the same name. It then adds a **Downloads** section to the end of the notes: the systems, how to check a file, whether the macOS app is signed, and what the release promises about patches (a pre-release, a 0.x beta release, or from 1.0.0 the full promise). A re-run replaces the section and keeps the notes above it.

A manual run stops after step 9. It builds unsigned, never reaches the signing secrets, uploads artifacts so a maintainer can download and test them, and changes no release.

### Downloads on the website

The front page offers the highest full version with downloads. Until the first full release, it offers the highest published pre-release. It compares version numbers and the dotted label number as numbers. The page labels a candidate, alpha or beta, and explains what that version promises about patches.

The Pages build reads the GitHub releases list. A release must have a valid tag, a matching pre-release flag, an uploaded checksum file and an uploaded package for at least one supported system. Drafts and releases still waiting for files do not replace a working download. The page offers only packages present on that release. It gives the platform, the processor in plain words ("64-bit Intel or AMD", not "x86_64"), file type and size, links to the notes and checksums, and reports macOS signing only when the release workflow states it. No release notes are rendered as HTML.

The section always has one entry each for macOS, Linux and Windows, in that order, and Windows is marked **Experimental**. An entry without a file has no button and says why: **Not in this release**, **Coming with 0.1** when the release list is empty, or **See the releases page** when the list cannot be read. *Why:* a visitor on Linux must see at once that Kudelma is for them, also before the first release, and a button that does nothing breaks trust. A list that cannot be read is not an empty one, so a failed read never announces a release that is already out.

The front page says near its top, before any scrolling, which systems Kudelma runs on. The main menu on every page has **Download**, which leads to this section.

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

### Attestations

Every file in the table, `SHA256SUMS.txt` included, gets a GitHub artifact attestation when a release is published. It is a signed, public statement of the file's SHA-256, the workflow, the commit, and the run that made it. Check a file with the [GitHub CLI](https://cli.github.com), signed in to any GitHub account:

```bash
gh attestation verify <file> -R brylie/Kudelma
```

- **What it proves:** a workflow in this repository built the file from our source, and nobody has changed it since. *Why beside the checksum:* somebody who can replace a file on the release can replace `SHA256SUMS.txt` too, but cannot make an attestation for the new file.
- **What it does not prove:** that the code is free of faults, or who the publisher is. It is not a Windows or macOS signature. Windows does not read it, so SmartScreen still warns about the Windows download.

It needs no certificate and no secret, because GitHub vouches for the run. The attestation goes into a public log and cannot be taken back, so a dry run makes none. When the step fails, nothing is uploaded, and the job can be run again. *Why:* a release must not have some files with an attestation and some without.

### First launch

Builds without a certificate make the operating system warn. The project README and the getting-started guide give these steps, and on Linux and Windows the archive's `README.txt` too. A notarised macOS build only asks once whether to open an app downloaded from the internet, and the release notes say whether a release is signed.

| System | What happens | What to do |
|---|---|---|
| macOS | The app is not opened, because Apple cannot check it | Close the message. In System Settings, Privacy & Security, choose **Open Anyway** beside Kudelma, and confirm with **Open Anyway** and the password when asked. On macOS 14 or older, right-click the app and choose **Open**. Since macOS 15, that right-click no longer passes the check. |
| Linux | No warning | Run `./install.sh` in the unpacked folder, then open Kudelma from the applications menu. To start it without installing, run `./kudelma-app`. If a file is not executable, run `chmod +x kudelma-app install.sh`. |
| Windows | **Windows protected your PC** may appear. Smart App Control, where it is on, can block the app. | Choose **More info**, then **Run anyway**. Smart App Control has no exception for one app: leave it on, and wait for a signed build. |

Each page says why the warning appears (the build is not signed yet) and how to check the download: compare its SHA-256 with `SHA256SUMS.txt`, or verify its attestation.

## Rules

1. **One tag, one release.** The files come only from the tagged commit. *Why:* anyone can rebuild the same release from source.
2. **Checksums are published.** *Why:* people can check that a download is the file we built. Attestations let them check it without trusting the release page.
3. **A manual run never changes a release and never signs.** *Why:* a dry run must be safe to start at any time.
4. **Permissions are minimal.** Build jobs have read access. Only the final job can write releases and make attestations, and it holds no signing secrets. The signing secrets live in a `release` environment that only `v*` tags can use, and reach only the step that fills the keychain. A tag ruleset lets only the maintainer create, move, or delete a `v*` tag. *Why:* a compromised build step must not be able to change releases, and nothing but a published release must be able to read the certificate.
5. **The workflow never creates a release.** It only adds files to the one a person published. *Why:* the release, its tag, and its notes are one decision made in one place.
6. **Actions are pinned** to versions, as in `ci.yml`. *Why:* the release workflow runs with write access, so it must not change under us. The action that attests is pinned to a commit, because a tag can be moved and this action signs in Kudelma's name.
7. **The Linux build uses the oldest Ubuntu runner we support.** *Why:* a binary built against a newer C library does not start on older systems.

## Acceptance criteria

- The website selects a published version with downloads, prefers a full release and labels pre-releases. It skips drafts, invalid tags, missing checksums and incomplete uploads.
- Download links match the files on that release. The page gives their size and format and links to the installation guide, release notes, checksums and source build.
- The download section works without JavaScript and still leads to GitHub when the release list is unavailable.
- Pages refreshes after a successful published release build and ignores dry runs and failures.
- [x] Given any release list, also an empty or unreadable one, then the download section names macOS, Linux and Windows in that order, marks Windows as experimental, and shows a button only where there is a file (`site/scripts/releases.test.mjs`).
- [x] Given an empty release list, then each entry says "Coming with 0.1"; given one that cannot be read, none does (`site/scripts/releases.test.mjs`).
- [x] Given any page, then the main menu links to the downloads, and the front page's first section names the systems (`site/scripts/releases.test.mjs`).

- [ ] Given a published release whose tag matches `Cargo.toml`, when the workflow ends, then the release has the four files in the table and a **Downloads** section.
- [x] Given a tag that does not match `Cargo.toml`, one written `rc1`, or a pre-release box that disagrees with the label, then the workflow fails before building (`scripts/tests/test_release_version.py`).
- [ ] Given a tag whose commit is not on `main`, then the workflow fails before building.
- [x] Given an rc tag after another, `scripts/release_version.py` names the previous tag as the notes' start; given a full release, the previous full release (`scripts/tests/test_release_version.py`).
- [ ] Given a published release, when `gh attestation verify` checks each of its four files, then each one passes, and a file with one changed byte fails.
- [ ] Given a saved draft, then no workflow runs.
- [ ] Given all six signing secrets and a published release, then the macOS disk image, and the app inside it, pass `codesign --verify`, `stapler validate`, and `spctl --assess`, and the Downloads section says it is signed.
- [ ] Given no signing secrets, when the workflow runs, then it notes that the build is unsigned, and the Downloads section says so.
- [ ] Given only some signing secrets, when the workflow runs, then the macOS build fails and names the missing ones.
- [ ] Given a manual run, when it ends, then artifacts exist, the app is unsigned, and there is no attestation and no change to a release.
- [ ] Given a re-run of a published release, then the files and the Downloads section are replaced, and the notes above it are kept.
- [ ] Given a built binary, when the smoke test runs, then it exits with code 0 on each system.
- [x] Given `fnox.toml` and the release workflow, then they name the same six CI signing secrets (`scripts/tests/test_release_version.py`).
- [ ] Manual, on each system: download the release, check the checksum, install and open the app as the getting-started guide says, play `subtractive.ron` with a MIDI keyboard or **Hold note**, and hear sound.
- [ ] Manual: the macOS disk image opens as the install window, with the app on the left, Applications on the right, and the background between them; dragging the app to Applications installs it.
- [ ] Manual: `kudelma --help` runs from the unpacked Linux archive.
- [x] Given any folder name that a menu entry can hold, when `install.sh` runs, then the entry starts the app in that folder; given one it cannot hold, the script says so and writes nothing (`scripts/tests/test_linux_install.py`).
- [x] Given an install, when `install.sh --uninstall` runs, then every file it wrote is gone (`scripts/tests/test_linux_install.py`).
- [x] Given the packed Linux download, when its menu entry is started, then a window opens whose ID is the entry's name (the release workflow, `scripts/check-linux-install.sh`).
- [ ] Manual, on a real Linux desktop, on Wayland and on X11: after `install.sh`, Kudelma is in the applications menu with its icon; the open window shows the same icon in the dock or taskbar, as one app; after `--uninstall`, the entry is gone.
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
- Installers for Windows and Linux: a Windows MSI, a Linux AppImage. `install.sh` only adds the unpacked download to the menu.
- Package managers (Homebrew, winget, Flathub).
- Linux on ARM, and Windows on ARM.
- Automatic updates inside the app.
- Suggesting the download for the visitor's own system on the website. It can come later.
- Plugin and standalone export of patches (ADR-0004, roadmap "Later").

## Open points

- **Which Ubuntu runner is the oldest we support?** The leaning is the oldest hosted runner that still gets the ALSA and graphics packages the build needs. Decide when the workflow is first run.
- **Intel macOS.** If Intel downloads come back, they build on the `macos-15-intel` runner while it exists. Once GitHub retires it, the only path is cross-compiling on Apple Silicon, with no smoke test.
