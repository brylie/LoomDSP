# Releasing

The steps to make a release candidate, promote it to a final release, and pull a bad one, and to set up signing once. Only the maintainer publishes a release. Agents never create a tag or a release.

What a release promises, and how versions are written, is in [ADR-0097](../adr/0097-versions-and-what-a-release-promises.md). What the workflow builds is in the [release downloads spec](../design/releases.md).

## How a release is made

The maintainer creates and publishes the release in the GitHub interface. Publishing starts the release workflow. It builds, signs, and notarises, attests every file to its build, then uploads the downloads and `SHA256SUMS.txt` to that release and adds a **Downloads** section to the end of its notes. A saved draft starts nothing.

## Versions and tags

- The workspace `Cargo.toml` holds the version without a label: `0.1.0`.
- A tag is that version with a `v`, and an optional dotted label: `v0.1.0-rc.1`, `v0.1.0-rc.2`, then `v0.1.0`.
- Write `rc.1`, never `rc1`. SemVer sorts `rc.10` after `rc.9`, but `rc10` before `rc2`.

Before publishing, check a tag, and see which earlier tag the notes should start from:

```bash
python3 scripts/release_version.py v0.1.0-rc.1 --prerelease true
```

It prints `notes_start=`, the tag to pick as **Previous tag** when GitHub generates the notes. An empty value means there is none to pick.

The workflow stops before building, and signs nothing, when:

- the tag is not a release tag, or differs from the `Cargo.toml` version;
- an rc is not marked as a pre-release, or a final release is;
- the tag's commit is not on `main`.

## Make a release candidate

1. Check that `main` is green and `Cargo.toml` has the version you want. If not, fix it in a pull request first. Before the first candidate of a version, run the [Tasks check](../../.agents/skills/review-modules/references/tasks.md) of the `review-modules` skill, and decide which gaps can wait. *Why:* a missing basic, or a common word the module browser does not know, is what an experienced player meets first.
2. Optional: a dry run of the build, from `main`. It builds unsigned and uploads artifacts only.

   ```bash
   gh workflow run release.yml --ref main
   ```

3. On GitHub, open **Releases**, then **Draft a new release**.
4. **Choose a tag:** type `v0.1.0-rc.1` and choose **Create new tag on publish**. Target: `main`.
5. **Previous tag:** the `notes_start` tag from above, then press **Generate release notes**. When `notes_start` is empty (the first rc, and 0.1.0), do not generate notes: the list would hold every pull request since the project began. Write a short summary of what Kudelma can do instead.
6. Edit the notes:
   - Add a short **Highlights** paragraph at the top if there is something new to try.
   - Read the description of each pull request in the list. Copy every break under **Breaking changes**, with how to move a patch by hand, or which release still opens it.
7. Tick **Set as a pre-release**.
8. Press **Publish release**.

The release is public at once, with only GitHub's source archives, for the 20 to 30 minutes the build and notarisation take. Then the downloads appear, with the **Downloads** section at the end of the notes. The section says whether the macOS app is signed. No "downloads coming" line is needed.

## Check it

Watch the run:

```bash
gh run watch "$(gh run list --workflow release.yml --limit 1 --json databaseId -q '.[0].databaseId')"
```

Then:

1. Download each file and check it against `SHA256SUMS.txt`:

   ```bash
   shasum -a 256 -c SHA256SUMS.txt --ignore-missing
   ```

   Then check that it was built in this repository. Do this for all four files, `SHA256SUMS.txt` too:

   ```bash
   gh attestation verify <file> -R brylie/Kudelma
   ```

   [Attestations](../design/releases.md#attestations) says what this proves.

2. On a Mac, open the `.dmg`. Check that the install window shows Kudelma, the Applications folder, and the background between them. Drag Kudelma to Applications and open it from there. A signed build opens after one question. An unsigned one needs the steps in the [getting-started guide](../guide/getting-started.md).
3. Open `subtractive.ron` (from the [patch library](https://brylie.github.io/Kudelma/library/), or the Linux download's `patch-library/patches`), play it with a MIDI keyboard or **Hold note**, and hear sound.
4. On Linux, run `./kudelma-app` and `./kudelma --help` from the unpacked folder.

### If the build fails

The release stays published without downloads.

- **A flaky step** (a network error, a slow runner, the attestation service not answering): open the run and choose **Re-run failed jobs**. It builds the same commit, and the upload replaces any files and the **Downloads** section.
- **A fault in the code:** a re-run builds the same broken commit, so it cannot help. Nobody has downloaded anything, so delete the release and its tag, fix it on `main`, and publish the next rc number. Never use the same tag again.

  ```bash
  gh release delete v0.1.0-rc.1 --cleanup-tag --yes
  ```

## Promote to a final release

A final release is a new tag and a new build, never a renamed rc.

1. Draft a new release as above, with tag `v0.1.0`, targeting the commit of the last good rc. If you target a later commit, the pull requests merged after that rc appear in no notes for 0.1.0, so add them by hand.
2. Generate the notes from the `notes_start` tag. For the first final release there is none, so write a short summary, or paste the rc notes.
3. Leave **Set as a pre-release** unticked, and keep **Set as the latest release** ticked.
4. Publish, and check it as above.
5. Bump `Cargo.toml` to the next version in a pull request.

## Pull a bad release

GitHub has no "yank". To pull a release that is broken or unsafe:

1. Mark it as a pre-release, so it stops being the latest one. Put a line at the top of its notes that says why, and which release to use instead. Use **Edit** on the release page, or:

   ```bash
   gh release edit v0.1.0 --prerelease
   ```

2. If the downloads are harmful, first cancel every release run that is running or queued, and wait until each has stopped, so none can upload the files again. Then delete the files, and keep the release page with its explanation:

   ```bash
   gh run list --workflow release.yml --event release --status in_progress
   gh run list --workflow release.yml --event release --status queued
   gh run cancel <run-id>    # for each run listed
   gh run watch <run-id>     # until each has stopped
   gh release delete-asset v0.1.0 Kudelma-0.1.0-macos-arm64.dmg
   ```

3. Publish a fixed release with a new version (0.1.1), never the same tag again. People and tools may already have the old files under that name.

## Release notes

The release notes are the changelog. There is no `CHANGELOG.md`.

- GitHub writes the list from the titles of the pull requests merged since the previous tag. `main` is squash-only, so each pull request is one commit with its title. A good title says what changed for a player.
- `.github/release.yml` groups the list by the type in each Conventional Commits title: breaking changes, new features, fixes, performance, documentation, dependencies, then the rest. The pull request workflow sets those labels from the title, and Dependabot sets `dependencies`, so this needs no labels by hand.
- Under **Breaking changes**, the maintainer adds what each break means for a player, from the pull request descriptions. During 0.x, each break says how to move a patch by hand, or which release still opens it.
- The workflow adds the **Downloads** section at the end. A re-run replaces it, and keeps everything above it.
- A tool that writes more descriptive notes from the same pull requests may come later (ADR-0097).

## Signing

The signing secrets are named in one file, [`fnox.toml`](../../fnox.toml). It holds names and descriptions only, never a value. [fnox](https://fnox.jdx.dev) (MIT, installed by `mise install`) reads the values and runs a command with them set. How to make the certificate and the API key is in [macOS signing](macos-signing.md).

| Where | Secrets | Kept in |
|---|---|---|
| The maintainer's Mac | `KUDELMA_SIGN_IDENTITY`, `KUDELMA_NOTARY_PROFILE` (two names; the keys stay in the keychain) | The login keychain, service `kudelma`, through fnox |
| CI, on a published release | The six below | GitHub secrets in the `release` environment |

| CI secret | What it holds |
|---|---|
| `MACOS_CERTIFICATE_P12_BASE64` | The Developer ID Application certificate and its private key, exported as a `.p12` file, in base64 |
| `MACOS_CERTIFICATE_PASSWORD` | The password chosen when the `.p12` was exported |
| `APPLE_TEAM_ID` | The ten-character team ID from the Apple Developer account |
| `APPLE_NOTARY_KEY_ID` | The App Store Connect API key ID, for notarisation |
| `APPLE_NOTARY_ISSUER_ID` | The issuer ID shown above the list of API keys |
| `APPLE_NOTARY_KEY_P8_BASE64` | The API key's `.p8` file, in base64 |

The workflow reads the CI secrets from its environment and does not run fnox. *Why:* a GitHub secret is already the safe store there, and fnox would only pass the same values through. A test checks that `fnox.toml` and the workflow name the same six.

With none of the six set, the macOS build is unsigned and the **Downloads** section says so. With only some set, the build fails and names the missing ones.

### Set up once: on your Mac

1. Install fnox with the other tools:

   ```bash
   mise install
   ```

2. Import the Developer ID Application certificate into your login keychain, and make the notarytool profile, as [macOS signing](macos-signing.md) says. Name the profile `kudelma-notary`.
3. Store the two names through fnox. Each command asks for the value at a hidden prompt:

   ```bash
   fnox set KUDELMA_SIGN_IDENTITY --provider keychain
   ```

   Enter the certificate name exactly as `security find-identity -v -p codesigning` shows it: `Developer ID Application: Your Name (TEAMID)`.

   ```bash
   fnox set KUDELMA_NOTARY_PROFILE --provider keychain
   ```

   Enter `kudelma-notary`.
   If `fnox set` changes `fnox.toml`, look at `git diff`: the file must still hold names only.
4. Check that fnox finds both:

   ```bash
   fnox list
   ```

5. Build, sign, notarise, and pack a download locally:

   ```bash
   mise run package-macos-signed
   ```

### Set up once: on GitHub

1. Make the `release` environment, and let only `v*` tags use it. Dry runs, and every branch, then cannot reach the secrets:

   ```bash
   gh api -X PUT repos/brylie/Kudelma/environments/release -F 'deployment_branch_policy[protected_branches]=false' -F 'deployment_branch_policy[custom_branch_policies]=true'
   ```

   ```bash
   gh api -X POST repos/brylie/Kudelma/environments/release/deployment-branch-policies -f name='v*' -f type=tag
   ```

2. Set the six secrets in it. Each `gh secret set` reads the value from standard input or a hidden prompt, so it never appears in your shell history. Delete the exported `.p12` and `.p8` files afterwards.

   ```bash
   base64 -i DeveloperID.p12 | gh secret set MACOS_CERTIFICATE_P12_BASE64 --env release
   ```

   ```bash
   gh secret set MACOS_CERTIFICATE_PASSWORD --env release
   ```

   ```bash
   gh secret set APPLE_TEAM_ID --env release
   ```

   ```bash
   gh secret set APPLE_NOTARY_KEY_ID --env release
   ```

   ```bash
   gh secret set APPLE_NOTARY_ISSUER_ID --env release
   ```

   ```bash
   base64 -i AuthKey_XXXXXXXXXX.p8 | gh secret set APPLE_NOTARY_KEY_P8_BASE64 --env release
   ```

3. Check that all six are listed:

   ```bash
   gh secret list --env release
   ```

4. Protect the release tags, so only you can create, move, or delete a `v*` tag. Pushing a tag, or publishing a release that creates one, is then your decision alone:

   ```bash
   gh api -X POST repos/brylie/Kudelma/rulesets --input - <<EOF
   {"name": "Release tags", "target": "tag", "enforcement": "active",
    "bypass_actors": [{"actor_id": $(gh api user -q .id), "actor_type": "User", "bypass_mode": "always"}],
    "conditions": {"ref_name": {"include": ["refs/tags/v*"], "exclude": []}},
    "rules": [{"type": "creation"}, {"type": "update", "parameters": {"update_allows_fetch_and_merge": false}}, {"type": "deletion"}]}
   EOF
   ```

   If GitHub refuses the `User` bypass, make the same ruleset under **Settings**, **Rules**, **Rulesets**, **New tag ruleset**, with **Repository admin** in the bypass list.

The ruleset stops other people and other apps. It cannot tell you from an agent that uses your own `gh` login. Two guards close that gap: add yourself as a **Required reviewer** on the `release` environment, so a signing job waits for your click on GitHub; and deny tag pushes and release creation in your Claude Code permission settings.

### How the workflow signs

1. The macOS build job of a published release imports the certificate into a keychain that lives only for that job, with a random password.
2. It stores the API key as the `kudelma-notary` profile in that keychain.
3. It sets `KUDELMA_SIGN_IDENTITY`, `KUDELMA_NOTARY_PROFILE`, and `KUDELMA_NOTARY_KEYCHAIN`. `scripts/package-release.sh` then signs, notarises, and staples the app and then the disk image, as it does on your Mac.
4. **Check signature** checks the disk image's signature, stapled ticket, and Gatekeeper's verdict, then mounts it and checks the same for the app inside.
5. The keychain and the key files are deleted, even when a step fails.

The job that writes to the release holds no secrets. The build jobs cannot write releases.

## Check a workflow change

```bash
mise run workflows
```

This runs `actionlint`. If `shellcheck` is installed, actionlint also checks each step's script with it. shellcheck is GPL, so it is not in `mise.toml`; install it yourself if you want that check. The workflow cannot run on a laptop, because its macOS job needs a GitHub runner. Test a change with a dry run from its branch, which builds unsigned. A dry run skips the final job, so **Attest** and the upload run for the first time on a real release.
