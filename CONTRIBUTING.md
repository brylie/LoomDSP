# Contributing to Kudelma

This guide explains how to build, test, and send changes. The maintainer and the AI agent sessions they direct use it every day.

**Kudelma does not accept pull requests from outside the project.** Since 2026-12-19, the maintainer and the agents they direct write all of its code and docs, while the design is still changing fast. Please do not open a pull request. Issues are still welcome: tell us about a bug, what felt good, what got in the way, or which modules you want next. Ideas and questions are welcome in [Discussions](https://github.com/brylie/Kudelma/discussions). You are free to fork the project under its licence.

## Before you start

- Look for an issue first. If none exists, open one and describe the change.
- Issues reference requirement IDs from [docs/product/requirements.md](docs/product/requirements.md), for example `FR-MIDI-02`. Mention the ID in your pull request too. This links code to the reason it exists.
- New features start with a [specification](docs/design/README.md#spec-first): what the user sees, the rules, acceptance criteria, and what is out of scope. Agree on the spec, then build to it, and update it in the same pull request when the code teaches you something.
- Big design changes need an [ADR](docs/adr/README.md) first. The ADR records the decision only, and it merges only once it is decided (Accepted, Deferred, Rejected, or Superseded), not while it is Proposed. Details that will change (ports, parameters, examples) go in a [design specification](docs/design/README.md), which you update with the code. See [kinds of documents](docs/README.md#kinds-of-documents).

Pick an issue without `needs spec agreed`: the others still have open questions ([ready to build](docs/design/README.md#ready-to-build)). The current phase's work is in the [M3 milestone](https://github.com/brylie/Kudelma/milestone/3), roughly in priority order.

To understand the code first, read [docs/dev/architecture.md](docs/dev/architecture.md). To run the checks that need audio or MIDI hardware, see [docs/dev/test-devices.md](docs/dev/test-devices.md).

### Labels

| Kind | Labels |
|---|---|
| Type | `feature`, `bug`, `docs`, `research`, `adr`, `chore` |
| Area | `area:engine`, `area:modules`, `area:ui`, `area:midi`, `area:crates`, `area:infra`, `area:export` |
| Priority | `must`, `should`, `could` (same as the requirement priority) |
| Readiness | `needs spec agreed`: not ready to build yet (see [Ready to build](docs/design/README.md#ready-to-build)) |

Assign yourself to an issue before you start, so two sessions do not do the same work.

## Build and test

You need Rust 1.100 or newer. On Linux, install the ALSA development package (`libasound2-dev`).

The tools come from [mise](https://mise.jdx.dev), at the versions in `mise.toml`. CI installs them the same way, so your machine and CI run the same versions. Once per clone:

```sh
mise trust      # let mise read mise.toml (it asks once per folder)
mise install    # Rust with clippy, rustfmt, llvm-tools, and the wasm target; prek, typos, cargo-deny, cargo-llvm-cov, cargo-nextest
```

If you use git worktrees, each new worktree is a new folder, and mise asks to trust it again. To trust every worktree under one folder, add it to your global mise settings once:

```sh
mise settings add trusted_config_paths ~/path/to/your/worktrees
```

To let worktrees build at the same time, choose an existing directory on a drive with enough free space and run this once in each worktree:

```sh
scripts/setup-worktree-target.sh /path/to/target-root
```

`mise install` also installs mr-boxington (mbx), and mise runs every Cargo command through it. mbx keeps one store of compiled work for the machine, so a worktree reuses what another worktree already built, the workspace's own crates included. Where nothing stops it, the setup command lets mbx manage the worktree's target too: the store and every target go in a folder named `mbx` beside the target root, under one budget, and a target that no build used for a day is emptied. The setup command keeps a target of the worktree's own, as below, when `KUDELMA_MBX=0` is set, on Windows, or when a Cargo config the worktree inherits sets `target-dir`; it then warns and names that config. [Build performance](docs/dev/build-performance.md) has the details and the numbers.

For an external drive, create the target root on that drive first and keep it mounted while Cargo runs. Without mbx, the command writes an ignored `.cargo/config.toml` that points to a unique, stable folder under the chosen root. It also marks that folder as managed by this repository. Cargo uses it for normal builds and `mise` tasks. Run `cargo clean` in a live worktree to remove its build output, then rerun the setup command to restore the marker before building again. Other worktrees continue using their existing Cargo settings until you run the command there.

The local config takes precedence over a shared global target directory. If your global Cargo config (`~/.cargo/config.toml`) sets `build.target-dir`, every worktree that never ran the script shares that one folder, so run the script before the first build. A worktree inside the main checkout's folder (such as `.claude/worktrees/`) that never ran the script reads the main checkout's `.cargo/config.toml`, because Cargo reads config from parent folders too, and so builds in the main checkout's target folder. There Cargo can take another tree's build as fresh, so a test binary runs without your new modules. `scripts/rustc-wrapper.sh` stops such a build and prints the commands that set the worktree up. Without a global setting, each worktree uses its own `target` folder. Keep the folder the script gives you, for incremental builds. Do not set `CARGO_TARGET_DIR` or pass `--target-dir` for individual commands: each new folder can use 5 GB or more.

The script also sets `[build] jobs` to half the cores, rounded up, so several agents building on one machine leave each other room (`mise run check` runs the tests on every core while it holds the test queue's slot, and on half of them with the queue off). It routes every build through sccache (`scripts/rustc-wrapper.sh`), one compile cache for the machine, so a new worktree reuses the others' builds of the dependencies. Run the script again after `mise install` upgrades sccache. To leave the desktop responsive while agents build, start long builds and checks with `nice`, for example `nice -n 10 mise run check`.

Run `scripts/setup-worktree-target.sh /path/to/target-root --all` to configure all existing worktrees at once. To inspect space used by active and removed worktrees, run from any worktree of this repository:

```sh
scripts/worktree-targets.sh /path/to/target-root          # list sizes and show what could be pruned
scripts/worktree-targets.sh /path/to/target-root --prune  # delete marked targets that no worktree uses
```

The first command is a dry-run and changes nothing. A target is in use while the Cargo config of its worktree, or of any registered worktree, still names it. A worktree that is still on disk but now builds elsewhere, for example because mbx took its target over, leaves its old target unused, so the prune removes it. The prune command checks the ownership marker and the configs again before each deletion, and keeps a target in which a build holds Cargo's lock (`busy`). It renames a target to `.deleting-<key>` before it removes it, so a prune cut off partway leaves a folder that says what it is: the dry run lists it as `would finish`, and the next prune removes the rest. It never deletes active, unmarked, or unrelated directories. Targets created before the marker was added are adopted when setup runs again in their live worktree. Old targets whose worktree is already gone show as `unknown`; review those paths manually before removing them. Do not assume a hash-shaped folder belongs to this tool.

A live target also grows over time, for two reasons:

- Cargo never deletes the output of an old configuration. Each toolchain update (`mise.toml` asks for the latest Rust), `Cargo.lock` change, feature set, or flag change leaves a full copy beside the new one.
- On macOS, debug info is "unpacked" by default. It stays in object files (`*.rcgu.o`) beside each binary, and the binary only holds a map that names them. Each incremental rebuild gives every object a new name and never removes the old one. One `kudelma-app` test binary, rebuilt about 90 times, kept 23,000 objects (10 GB), of which it used 256. The setup command stops this for new builds: on macOS it writes `split-debuginfo = "packed"` and `debug = "line-tables-only"` into the local config, so each link gathers the debug info into a `.dSYM` and leaves no objects, and a panic's backtrace still names the file and line. The `.dSYM` costs time at each link: in one measurement, a rebuild of `kudelma-ui`'s unit tests went from 4 s to 7 or 8 s, and a relink of every test binary after an edit in `kudelma-core` from about 36 s to 43 s. With full debug info the cost is several times larger, which is why the two lines go together. For a debugging session, `CARGO_PROFILE_DEV_DEBUG=true` gives full debug info. After you update this repository, run `scripts/setup-worktree-target.sh /path/to/target-root --all` once, so existing worktrees get the setting.

To find and remove the stale output:

```sh
scripts/worktree-targets.sh /path/to/target-root --sweep                  # list what would go, with sizes
scripts/worktree-targets.sh /path/to/target-root --sweep --delete         # remove exactly that
scripts/worktree-targets.sh /path/to/target-root --sweep --days 30        # count a folder as stale only after 30 days (default 14)
scripts/worktree-targets.sh /path/to/target-root --sweep --idle-days 30   # also empty targets no build used for 30 days
```

In every profile folder of a live target (`debug`, `release`, `llvm-cov-target/debug`, `wasm32-unknown-unknown/debug`, and so on), the sweep lists four kinds of stale output:

- `unit`: `build/<crate>/<hash>/`, one unit of the build folder layout of Cargo 1.100 and later, when nothing inside it changed for the given number of days.
- `incremental`: `incremental/<crate>-<id>/`, rustc's incremental state, on the same age rule.
- `old-layout`: `deps/`, `.fingerprint/`, and `build/<crate>-<hash>/` from the layout before Cargo 1.100, on the same age rule. These are listed only when the same profile folder already holds units of the new layout, since an older Cargo would still read them.
- `objects`: in each unit it keeps, the object files in `out/` that nothing there still uses, whatever their age. An object is still used when an `.rlib` in that folder holds it as a member (`ar t`), or a binary there names it in its debug map (`nm -ap`). The line shows the `out` folder; only those files go. Age cannot decide this: a hard link keeps the time of its first write, so the objects a binary uses are older than the binary. A folder with no `.rlib` or binary, a binary with no debug map (Linux and Windows builds), or a failed `nm` or `ar` leaves the folder alone (`scripts/unused-objects.pl`).

The age rule judges a folder by the files inside it, never by the folder alone, because Cargo rewrites files in a unit without touching its folder. Sizes are upper bounds: units of one build share files through hard links, and an object also linked from `incremental/` frees its space only when rustc drops that session. The sweep never touches orphan or unknown targets (prune those as above), symlinks, lock files, or the ownership marker.

With `--idle-days N`, a live target in which no file changed for N days is emptied whole, as `cargo clean` would, instead of swept: the line says `would clean` or `cleaned`. Its ownership marker stays, so the worktree builds into it again with no setup, mostly from the sccache cache. The worktree itself is never touched. This is for worktrees that tools keep for reuse long after their last build. A target that holds only its marker is left alone.

The sweep is safe to run while other worktrees build. Before it reads or removes anything in a target, it takes Cargo's own lock files there (`.cargo-lock`, `.cargo-build-lock`, `.cargo-artifact-lock`) with `flock`, without waiting, and holds them until it is done. If a build holds one, the target shows as `busy` and is skipped. A build that starts during the sweep waits for it, with Cargo's "Blocking waiting for file lock" message. The lock needs `perl`, which macOS and the common Linux systems ship.

The age rule has one cost. A dependency that has not changed for the given number of days, but is still used, can be swept too, and the next build compiles it again, mostly from the sccache cache. A longer `--days` makes that rarer.

`scripts/clean-targets.sh /path/to/target-root` runs all of it in one go: the prune of removed worktrees' targets, the sweep, and the clean of targets idle for 8 days (`--idle-days N` and `--days N` change them). Eight days, because tools keep worktrees for reuse long after their last build, and a cleaned target rebuilds mostly from the sccache cache. Without `--delete` it only lists what it would remove. To run it every week, schedule the delete run. It is safe unattended, because it skips busy targets and never touches a worktree's own files.

A scheduled job must run the scripts of the newest `main`, not those of the checkout it starts in, which may be weeks behind and lack a flag. The job below fetches `main` and runs the scripts from it, unpacked into a temporary folder, while it works in your checkout. If the fetch fails (no network), the job logs it and skips the run, so it never runs an old copy of the scripts. On macOS, save this as `~/Library/LaunchAgents/local.kudelma.sweep-targets.plist`, with your own paths, and load it with `launchctl bootstrap gui/$(id -u) ~/Library/LaunchAgents/local.kudelma.sweep-targets.plist`. Create the log folder first.

```xml
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>Label</key>
    <string>local.kudelma.sweep-targets</string>
    <key>ProgramArguments</key>
    <array>
        <string>/bin/sh</string>
        <string>-c</string>
        <string>date; git fetch -q origin main || { echo "fetch failed: skipped, run again when online"; exit 1; }; d=$(mktemp -d) &amp;&amp; git archive origin/main scripts | tar -x -C "$d" &amp;&amp; sh "$d/scripts/clean-targets.sh" /path/to/target-root --delete; s=$?; rm -rf "$d"; exit $s</string>
    </array>
    <!-- The scripts must run inside a checkout of the repository. -->
    <key>WorkingDirectory</key>
    <string>/path/to/Kudelma</string>
    <!-- Sundays at 03:00. A Mac asleep then runs it when it wakes. -->
    <key>StartCalendarInterval</key>
    <dict>
        <key>Weekday</key>
        <integer>0</integer>
        <key>Hour</key>
        <integer>3</integer>
        <key>Minute</key>
        <integer>0</integer>
    </dict>
    <key>Nice</key>
    <integer>10</integer>
    <key>LowPriorityIO</key>
    <true/>
    <key>ProcessType</key>
    <string>Background</string>
    <key>StandardOutPath</key>
    <string>/path/to/logs/sweep-targets.log</string>
    <key>StandardErrorPath</key>
    <string>/path/to/logs/sweep-targets.log</string>
</dict>
</plist>
```

`launchctl kickstart gui/$(id -u)/local.kudelma.sweep-targets` runs it once now; read the log after. macOS privacy controls may keep a launchd job from reading an external drive, even though your terminal can. The log then says "Cannot read the target root", and the job ends with an error and changes nothing. A job runs as `/bin/sh`, so it needs that access itself: in System Settings, Privacy & Security, Full Disk Access. Full Disk Access for `/bin/sh` reaches every shell script that launchd starts, so weigh that before you grant it. Running the job from a program that already has access to the drive avoids the grant. To try it first without removing anything, leave out `--delete`. On Linux, a weekly cron line does the same: `0 3 * * 0 cd /path/to/Kudelma && git fetch -q origin main && d=$(mktemp -d) && git archive origin/main scripts | tar -x -C "$d" && nice -n 10 sh "$d/scripts/clean-targets.sh" /path/to/target-root --delete >> /path/to/logs/sweep-targets.log 2>&1; rm -rf "$d"`. If the drive is not mounted, the run stops with "Target root does not exist" and changes nothing.

`mise run worktree-targets` tests the prune, the sweep, the idle clean, and the weekly job on fake target folders, with stand-ins for `nm` and `ar`, so it runs on every OS (`scripts/test-worktree-targets.sh`, `scripts/test-sweep-targets.sh`).

Then build and run the checks:

```sh
cargo build --workspace
mise run check        # the local check: the quick checks through prek, and the tests the change can reach, with no coverage build
mise run check-full   # every check CI runs, coverage included, except the minimum Rust version and the tests on the other systems
mise run test         # just the tests
mise run coverage     # tests with line coverage; fails under the minimum
mise run coverage-html   # browse which lines the tests reach
cargo bench -p kudelma-modules          # optional, takes a few minutes
```

`mise tasks` lists every check.

### Test runs on a shared machine

Several agents often work at once, each in its own worktree on one machine. Two full test runs at once take longer than the same runs one after the other, so test runs share a machine-wide queue ([spec](docs/dev/test-runs.md), ADR-0050):

- The test runs of `mise run check`, `mise run test`, and `mise run coverage` wait for a slot. There is one slot by default (`KUDELMA_TEST_SLOTS`). The run that holds it uses every core.
- A waiting run prints which worktree and branch hold the slot, and since when. It builds its tests before it waits (coverage excepted), so only the run itself waits.
- The slot is a `flock` on a file in `~/.local/share/kudelma/test-queue` (`KUDELMA_TEST_QUEUE_DIR`). The system frees it when the run ends, however it ends, Ctrl-C and crashes included.
- `KUDELMA_TEST_QUEUE=0` skips the queue. It is off in CI, and on systems without `flock` (Windows).

`mise run check` also runs only the tests a change can reach (ADR-0051): the crates with files changed since the merge base with `origin/main` (committed or not), and every crate that depends on them. A change to docs or scripts only runs no Rust tests. A change to `Cargo.lock`, the root `Cargo.toml`, `mise.toml`, `.config/`, `examples/`, `docs/modules/`, or any file the spec does not list runs every test. The check prints what it runs and skips, and why. `mise run check -- --all` or `KUDELMA_TEST_ALL=1` runs every test, and `python3 scripts/test_run.py --explain` prints the choice without running anything. CI always runs every test.

### Where tests live

Tests live in their own files, never inline in a code module. Why: a code file then shows only the code, so it is shorter to read and review, and a change to the tests does not show up as a change to the code.

- Unit tests for `foo.rs` go in `foo/tests.rs`, declared at the end of `foo.rs` with `#[cfg(test)] mod tests;`. For `lib.rs`, `main.rs`, or `mod.rs`, the file is `tests.rs` in the same folder.
- Test fakes and helpers follow the same rule, for example `#[cfg(test)] pub mod fake;` in `devices.rs` with the code in `devices/fake.rs`.
- A test file can use private items through `use super::*;`, as an inline module can.
- Integration tests go in the crate's `tests/` folder. When a crate has two or more test files that install no global allocator, they build as one test binary: each file is a module of `tests/main.rs`, declared with `mod name;`. The crate sets `autotests = false` in its `[package]` section and lists its binaries as `[[test]]` targets, with the merged one named `integration`. Why: every test binary links the whole crate graph again, so after an edit, `kudelma-modules` took about 6.9 s to rebuild its 41 test binaries and takes about 2.4 s for the 4 left ([build-time benchmark](docs/benchmarks/2026-11-26-build-times.md)).
- A file that installs a global allocator, such as `no_alloc.rs`, stays a binary of its own, because an allocator applies to every test in its binary. List it as its own `[[test]]` target.
- A crate with one plain test file, such as `kudelma-dsp` (`purity.rs`, beside `no_alloc.rs`), needs no `tests/main.rs`: it keeps Cargo's default, one binary per file. Add `tests/main.rs` when it gets a second plain file.
- Shared helpers in a folder, such as `tests/common/mod.rs`, are declared once in `tests/main.rs`. A file that uses them writes `use crate::common;`.
- Run one file's tests by its module path: `cargo test -p kudelma-modules --test integration reference::`. The filter matches any part of a test's path, so `patches::` also runs `subpatches::`.

`mise run test-placement` checks this (`scripts/check-test-placement.sh` and `scripts/check-test-targets.sh`, tested by `scripts/test-check-test-placement.sh` and `scripts/test-check-test-targets.sh`). It fails on an inline `#[cfg(test)] mod name { ... }`, and on a `#[test]` in a file that is not a test file. It also fails on a file in `tests/` that is neither declared in `tests/main.rs` nor a `[[test]]` target, since Cargo then builds and runs none of its tests, and on two or more plain files that each build a binary. The commit hook and CI run it.

Count work in regression tests and use benchmarks to measure speed. Advance a simulated clock by fixed steps at known events. A real timeout can guard against a hang while waiting for an event.

### Lists Git can merge

Many pull requests add to the same lists: the module registry, test exception lists, word lists, index rows, exports. When two of them change the same line, or both add at the end of a list, Git stops with a conflict even though the changes do not clash, and every open pull request must merge `main` again and rerun the checks. These rules let Git merge such changes by itself.

- **One item per line.** `rustfmt.toml` sets `short_array_element_width_threshold = 0`, so an array that does not fit on one line has one element per line, never several short items packed on a line. Two additions on different lines merge cleanly.
- **Sorted, not appended.** A list of names whose order means nothing stays sorted, so two pull requests insert at different places instead of both at the end. Mark it for [keep-sorted](https://github.com/google/keep-sorted): a comment line with the words keep-sorted and start just above the list, and one with keep-sorted and end just below it, in any language (`// ...` in Rust and RON, `<!-- ... -->` in Markdown). The commit hook sorts marked lists in place, and CI fails on an unsorted one (`mise run keep-sorted`; `sh scripts/keep-sorted.sh fix` sorts them). A comment line goes with the item below it, so give each item its own comment, not one comment above a group.
- **Lists by set.** A list that holds entries for many modules, such as the registry or an exception list, is split into one slice per module set, kept next to that set, and joined in one place with one line per set. A new module then touches only its own set's files. Where order means something, as in the registry, the set split keeps edits apart instead of sorting.
- **Generated, not edited.** A file that can be written from the code, such as the help pages, their index, the ADR index (`sh scripts/adr-index.sh fix`), and the module catalogue's summary (`sh scripts/catalogue-summary.sh fix`), is written by a command and checked by a test or CI. A conflict in it is fixed by writing it again, never by hand. A generated file that only people look at, such as `examples/dev/all-modules.ron`, is not committed at all: tests build it in memory, and `mise run all-modules-patch` writes it when you want to open it.
- **One file per category** for long documents that every module adds to, such as the [module catalogue](docs/product/module-catalogue.md): an entry goes in its category's file, and the page links them.
- **Keys, not shared numbers.** A random module takes its streams from its own key, made from its ID ([P2 modules](docs/design/p2-modules.md), rule 1), never from a numbering space that every random module shares.
- **Trailing commas** on every line of a vertical list, so adding an item changes one line, not the one before it too. rustfmt does this for Rust.
- **One `pub use` per line** for a crate's exports, never one `pub use x::{a, b, c}` that every pull request edits.
- **Slices, not fixed-length arrays,** for lists that grow: `const LIST: &[T] = &[...]`, not `[T; 15]`, whose length every addition changes.
- **No `merge=union`.** Git's union merge keeps both sides with no conflict, so two pull requests that add the same entry leave a duplicate. In a TOML file such as `_typos.toml`, a duplicate key breaks the file on `main` with nothing shown at merge time. Use it only for a list of lines where a duplicate is harmless; no file in the repository is such a list today, so none uses it. A real conflict in a short list is cheap to resolve.

Why: during M3, nearly every module pull request conflicted with every other one in these central files, and each conflict cost a merge, a full local check, and a CI run, with no real disagreement behind it.

### Test speed and health

nextest runs every test in a process of its own, so setup that runs once per process is paid once per test. CI cannot show every cost: its runners start with an empty temp folder, so a test that gets slower as a machine fills up looks fine there. `mise run test-health` measures the suite: CI's per-test times, coverage per crate and file from CI's report, sleeps, ignored tests, and how long agents wait on tests each week. Add `-- --probe` to time one test process per binary here, user against kernel time, with the shared temp folder and with an empty one. It prints the load beside each number, because times taken on a busy machine do not compare. The `review-tests` agent skill (`.agents/skills/review-tests`) turns the numbers into a dated research snapshot in `docs/research/`. Run it about once a month, and after a large change to the test setup. The `speed-up-tests` skill (`.agents/skills/speed-up-tests`) is the fixing half: it profiles a slow test, fixes the cause or splits it into parts that run side by side, shows with a mutant that it still fails, and measures before and after. The `review-ci` skill (`.agents/skills/review-ci`) looks at the CI jobs themselves: it times a run from push to the last job, finds the critical path, and lists what each job costs and what it catches that no other job does.

Run the desktop app and the command-line tool:

```sh
cargo run --release -p kudelma-app -- patch-library/patches/fm-feedback.ron
cargo run --release -p kudelma-cli -- play patch-library/patches/subtractive.ron
```

### Git hooks (recommended)

The repository uses [prek](https://prek.j178.dev) to run the quick checks before each commit and push, so you hear about problems while the change is fresh, not minutes later from CI:

```sh
prek install    # installs the pre-commit, pre-push, and post-* hooks
```

| When | Checks |
|---|---|
| Every commit and push (a few seconds) | Whitespace, line endings, TOML/YAML syntax, large files, private keys, `cargo fmt`, `mise run clippy`, `typos` on the changed files, ADR status lines, tests in their own files, every integration test file built, and no direct commits to `main` |
| By hand (manual stage) | `mise run coverage` (every test, and the coverage minimum), `mise run doctest` (examples in the API docs, which coverage does not run), `mise run docs`, `mise run wasm`, `mise run deny` |

The quick checks run again before push, because commits made by a rebase or a merge never ran the commit hooks. The slow checks (coverage, doc tests, docs, the WebAssembly build, the same bits under WebAssembly, and cargo-deny) do not run on push: CI checks every one of them on the pull request, and `mise run check-full` runs them all locally. Why: several agent sessions on one machine each ran the full check and then ran it again in the push hook, and parallel full checks starve the CPU.

The `post-commit`, `post-checkout`, `post-merge`, and `post-rewrite` hooks, and one hook before push, only record git events for the [development telemetry](docs/dev/devtel.md), in the background. They never fail. Each check runs through `scripts/devtel/run.sh`, which records how long it took and otherwise runs it unchanged.

A quick check that already passed on exactly the same tree, tool versions, and settings is not run again: the hook prints `reused: passed on this tree 4 min ago` instead ([check reuse](docs/dev/check-reuse.md), ADR-0049). `mise run check` runs the quick checks through prek, so a commit right after it reuses them. Set `KUDELMA_CHECK_REUSE=0` to run every check, or run `mise run check-reuse-clear` to forget every recorded pass. CI never reuses a pass. Run `prek install` again when `default_install_hook_types` in `prek.toml` changes.

`cargo fmt` and the whitespace hooks fix files for you. When they do, the commit stops: review the changes, stage them, and commit again. Run the quick checks by hand with `prek run --all-files`, and the slow ones with `prek run --hook-stage manual --all-files`. The configuration is in `prek.toml`.

Every coverage run builds the workspace and its dependencies again with coverage instrumentation, which takes a few minutes, because the task starts by removing earlier instrumented builds (see [Coverage gate](#coverage-gate)).

### What CI checks

Every pull request runs these checks. All must pass before merging: the main branch ruleset requires the "CI success" check, which passes only when every job passed. Each check runs a task from `mise.toml`, so the local command is exactly what CI runs.

Checks that share their setup run as steps of one job, each step also after a failed one, so one push shows every failure. **Lint and policy** runs Format, Spelling, Sorted lists, Catalogue summary, ADR status, Test placement, Portable crates, Worktree target scripts, Licences, and Security advisories; it builds nothing. **Build checks** runs Clippy, Docs, WebAssembly, UI runtime without a toolkit, and MSRV, with one cache.

A pull request that changes only docs skips every job that builds Rust, and CI success passes with Lint and policy alone ([how it decides](docs/dev/test-runs.md#docs-only-pull-requests-in-ci)). Every job runs after the merge, on `main`.

CI tests on Linux only during the early alpha, to keep each run near 10 minutes. The macOS test job comes back at 1.0.0; until then, the maintainer's `mise run check` on a Mac covers macOS before each release (ADR-0097). The Windows test job comes back with a Windows download. Until then, the macOS-only paths (Metal drawing, reduced motion through objc2-app-kit, CoreMIDI and CoreAudio) are tested only by `mise run check` on a Mac, and the Windows-only paths not at all. The shards test the pull request's head commit, not the merge commit, and the ruleset does not require a branch to be up to date with `main`. So two pull requests that pass alone can break `main` together. Every push to `main` runs the full suite, so that shows there at once; if it happens, turn on "Require branches to be up to date before merging" in the ruleset. The weekly run also writes the code metrics report for the architecture review (`mise run metrics`). It has its own concurrency group, so a merge to `main` does not cancel it.

| Check | What it checks | Run it locally |
|---|---|---|
| Format | `rustfmt` style | `mise run fmt` |
| Clippy | Lint groups set in the workspace `Cargo.toml`: correctness, suspicious, complexity, perf, style, cargo | `mise run clippy` |
| Coverage tests (modules, app, rest) | All tests on Linux but the module sweeps, run with [nextest](https://nexte.st) with line coverage, in five shards side by side. Each shard builds only the crates it tests: `modules` is `kudelma-modules`, `app` is `kudelma-app`, `kudelma-canvas`, and `kudelma-ui`, and `rest` is every other crate. `modules` and `app` have two shards each (`--partition slice:K/2`). Each writes its lcov report, also after a failed test | `mise run coverage-tests` with `KUDELMA_COVERAGE_PACKAGES="-p kudelma-modules"`, `KUDELMA_COVERAGE_PARTITION=slice:1/2`, and `KUDELMA_COVERAGE_SKIP_SWEEPS=1`, then `mise run coverage-lcov` |
| Module sweeps | The tests that run every module through bad, huge, reset, and copied input (`KUDELMA_SWEEPS` in `mise.toml`), without line coverage, because counting lines makes them several times slower | `mise run sweeps` |
| Coverage | Merges the shards' reports (`scripts/coverage_merge.py`), fails under the minimum or when a shard's report is missing or differs from another of its group, and sends coverage and test results to Codecov, also after a failed test, and coverage to GitHub when every shard passed | `mise run coverage` (one run, no shards) |
| Doc tests and benchmarks | The doc tests, and the benchmarks build | `mise run doctest`, `cargo bench -p kudelma-modules -p kudelma-codecs --no-run` |
| Docs | API docs build without warnings | `mise run docs` |
| MSRV | Still builds with Rust 1.100 | `mise run msrv` |
| WebAssembly | Engine crates, the audio codecs, and the style definition build for `wasm32-unknown-unknown` | `mise run wasm` |
| Same bits under WebAssembly | The golden bits of the exact functions, the decibel and pitch conversions, and the parameter mappings (the `same_bits` modules of the integration tests of `kudelma-dsp` and `kudelma-core`) pass when built for `wasm32-wasip1` and run by wasmtime. `mise run check` leaves it out, because a cold build for `wasm32-wasip1` in every worktree costs too much on a shared machine; `check-full` runs it | `mise run same-bits` |
| Licences | Only permissive licences, no banned crates, only crates.io as a source | `mise run deny-policy` |
| Security advisories | No dependency has a RustSec advisory. On a pull request, only when it changes `Cargo.toml`, `Cargo.lock`, or `deny.toml`; always on `main` and in the weekly run | `mise run deny-advisories` |
| Spelling | Typos in code and docs | `mise run typos` |
| Portable crates | The portable crates use no files, processes, threads, or clocks (hard rule 6) | `mise run portable` |
| Worktree target scripts | The tests of the scripts that prune and sweep worktree build output, with stand-ins for macOS tools | `mise run worktree-targets` |
| ADR status | Every ADR has one allowed status that matches the index, and none is Proposed. Agent instruction files (`AGENTS.md`, `CLAUDE.md`, and the skills under `.agents/` and `.claude/`) cite no superseded or missing ADR | `mise run adr-status` |
| Sorted lists | Every keep-sorted block is sorted ([Lists Git can merge](#lists-git-can-merge)) | `mise run keep-sorted` |
| Catalogue summary | The module catalogue's summary matches its category files | `mise run catalogue-summary` |
| Test placement | Tests are in their own files, not inline in code modules, and every integration test file is built, in one binary per crate ([Where tests live](#where-tests-live)) | `mise run test-placement` |
| Style export and gallery | The token export `docs/design/style-tokens.json` is the one the definition writes, and each gallery view draws what its reference says, within 1/64 px and one colour step ([visual system](docs/design/visual-system.md#token-export-and-gallery)). A change that is meant is accepted by writing them again: `KUDELMA_UPDATE_TOKENS=1 cargo test -p kudelma-style the_export_is_current` and `KUDELMA_UPDATE_GALLERY=1 cargo test -p kudelma-app gallery_tests`. To look at the views: `mise run gallery-pictures` draws them as PNG files in `target/gallery`; they are never compared, and CI does not draw them | `cargo test -p kudelma-style the_export_is_current`, `cargo test -p kudelma-app gallery_tests` |
| Wave Shaper match rows | The shapers' match rows in `crates/kudelma-dsp/src/shaper/match_table/rows.rs` are the ones `build_row` writes, within 1e-5 dB ([shapers, rule 12](docs/design/shapers.md#wave-shaper-rules)). A change that is meant is accepted by writing them again: `KUDELMA_UPDATE_MATCH=1 cargo test -p kudelma-dsp match_table` | `cargo test -p kudelma-dsp match_table` |
| UI runtime without a toolkit | `kudelma-ui` builds and passes its tests without its window shell, so the runtime needs no window toolkit | `mise run ui-no-toolkit` |

To change a check, change its task in `mise.toml`. The hooks and CI both pick it up.

`mise run deny` runs both cargo-deny checks at once, as `mise run check-full` and the manual `cargo-deny` hook do.

**When the advisories check fails.** A new advisory is published against the RustSec database, not against your change, so CI checks advisories only where fixing one is part of the work: on `main`, in the weekly run, and in a pull request that changes the dependencies. Why: otherwise one new advisory fails every open pull request, docs-only ones too (#143). To fix a failure:

1. Upgrade the crate to a version without the advisory (`cargo update -p <crate>`), or remove it, or replace it with a maintained one.
2. If none of these is possible yet, add the advisory to `[advisories] ignore` in `deny.toml` as `{ id = "RUSTSEC-...", reason = "..." }`. The reason says why it does not affect Kudelma, or what we wait for. Open an issue to remove the entry later.

Why warnings fail CI but not your local build: a warning while you are still editing is noise, but a warning on `main` is a problem someone else inherits. `mise run clippy`, `docs`, and `wasm` treat warnings as errors, as CI does, so the checks catch them before you push.

### Coverage gate

Besides "CI success", the main branch ruleset has a coverage gate from [GitHub Code Quality](https://docs.github.com/en/code-security/concepts/code-quality/code-quality).

**Line coverage.** A pull request is blocked when its line coverage is under 80%, or more than 1 percentage point below `main`. The Coverage job uploads a Cobertura report (`target/coverage/cobertura.xml`) with [`actions/upload-code-coverage`](https://github.com/actions/upload-code-coverage), and a bot comments on the pull request with the total and the files that changed. It also sends the coverage (`target/coverage/lines.info`, lines only, with very large hit counts capped) and the test results to [Codecov](https://codecov.io/gh/brylie/Kudelma), which comments on the pull request too. Codecov adds two statuses: the lines a pull request changes need 80% coverage (`codecov/patch`), and total coverage may not fall by more than 5% (`codecov/project`).

- The Coverage job itself fails under 80%, so the minimum holds even when the upload does not happen. *Open point:* GitHub Code Quality is only on GitHub Team and Enterprise Cloud plans. On this repository's plan the upload returns "404 Not Found", so the step only warns, and the "1 point below `main`" rule and the pull request comment do not work yet.
- CI enforces the minimum: the Coverage job runs on every pull request and fails under it. `mise run check` does not measure coverage, because an instrumented build of the workspace costs far more CPU than the plain test run. `mise run coverage`, or `mise run check-full`, checks the minimum on your machine when you want it before pushing. It starts with `cargo llvm-cov clean`, because test binaries that older trees left in a reused target folder would otherwise count as unrun code and lower the total. CI sets `KUDELMA_COVERAGE_CLEAN=workspace`, which cleans only the workspace's own builds: its cache holds dependency builds only, so it has no old test binaries, and a full clean would rebuild every dependency. The minimum is `KUDELMA_COVERAGE_MIN` in `mise.toml`. It must stay equal to the ruleset's value.
- The task is two steps: `mise run coverage-tests` runs the tests, and `mise run coverage-report` writes the reports and checks the minimum. The report step is two tasks: `coverage-lcov` writes the run's lcov report, and `coverage-merge` merges lcov reports into `target/coverage` and checks the minimum. CI runs the tests in five shards, each with `KUDELMA_COVERAGE_PACKAGES`, `KUDELMA_COVERAGE_PARTITION`, and `coverage-lcov`, and the Coverage job runs `coverage-merge` on their reports. Shards of one group must list the same files and lines. Groups build different crates, so the merge takes every line that any group lists. The shards leave out the module sweeps (`KUDELMA_COVERAGE_SKIP_SWEEPS=1`), which the Module sweeps job runs without coverage, so CI's total can be a little lower than that of `mise run coverage`, which runs every test. A line counts as covered when any shard ran it, as in one run. The shards write their report after a failed test too, so Codecov still gets it and posts its statuses. The failed test still fails its shard, and GitHub gets the report only when every shard passed (doc tests are not measured), so a failed run on `main` never becomes the baseline.
- The total counts each line with code once, as Codecov and GitHub count it. `cargo llvm-cov report` prints a different TOTAL, from llvm's own line summary, which counts some lines more than once; on 8 December 2026 it was 0.4 points lower.
- The "no more than 1 point below `main`" rule is checked only on GitHub, because it needs the coverage of `main` to compare with. If your change adds code, add tests for it in the same pull request.
- Code that needs audio or MIDI hardware cannot be reached by tests. Keep it thin, and put the logic it calls where tests can reach it, as the app does with the `devices::Host` trait.

**Pull requests from forks.** GitHub gives a fork's workflow a read-only token, so the Coverage job cannot upload its report. It still measures coverage, fails under the minimum, and attaches the report as the `coverage` artifact, so the minimum is still checked. A maintainer checks the rest when reviewing. *Open point:* GitHub's documentation does not yet say whether the coverage rule blocks a pull request with no uploaded report or lets it through. We will record what it does on the next pull request from a fork.

**Lints.** The ruleset has no CodeQL gate: CodeQL does not analyse Rust, so its checks were slow and found nothing in Kudelma's code. Clippy is the lint gate instead. CI runs it with warnings as errors, and the hooks run the same task.

Dependabot opens weekly pull requests for dependency updates.

### Fuzzing

`fuzz/` holds the fuzz targets: patches, audio files, tunings, and the engine with live edits. They need a nightly compiler, so `fuzz/` is a workspace of its own and pull request CI does not run them. Run one with `mise run fuzz <target>` after a change to what it reads. [Fuzzing](docs/dev/fuzzing.md) lists the targets and says how to turn a crash into a test.

## Rules for audio code

The audio thread has a hard deadline. At 48 kHz with 128-frame buffers, each buffer must finish in 2.67 ms, every time. So code that runs inside `Module::process` or `Engine::process` must not:

- allocate or free memory (no `Vec::push` past capacity, no `Box::new`, no `String`),
- take a lock or wait on another thread,
- make system calls (no printing, logging, or file access).

Why: each of these can take an unpredictable amount of time, and one late buffer is an audible dropout. The engine crates deny `unwrap`, `expect`, `panic!`, and printing outside tests, and the `realtime-blocking` ast-grep rule bans locks, sleeps, and I/O in their sources ([quality harness](docs/dev/quality-harness.md#the-real-time-bans)). Code on the control thread, or a check that runs when the crate builds, opts out with `#[expect(lint, reason = "...")]`. On the audio thread, a broken invariant falls back to silence or skips the event instead of panicking. The test `crates/kudelma-modules/tests/no_alloc.rs` aborts if the audio path allocates, and on Linux it also fails on a read or write system call, a sleep, or a wait on a held lock (`kudelma_test::assert_no_blocking`). It runs every module in `kudelma_modules::ALL`. An abort stops the whole test binary, so no test result names the module: run `KUDELMA_TRACE_NO_ALLOC=1 cargo test -p kudelma-modules --test no_alloc`, and the last module ID it prints is the one that allocated.

Modules must also give the same output whether they process 1 frame or 128 frames at a time. Inside feedback loops the engine calls them one frame at a time (ADR-0002). The test `output_does_not_depend_on_host_buffer_size` checks this for whole patches, and the module test harness checks it for each module.

## Adding a module

Start from the module's entry in the [module catalogue](docs/product/module-catalogue.md), in its category's file, and name its catalogue ID (such as `MT-FILTER-02`) in the issue and pull request. If the module has no entry, propose one first. Design the module in a clean room ([ADR-0018](docs/adr/0018-clean-room-module-development.md)): work from its purpose and from textbooks, papers, and standards, and cite them. [Reading for module authors](docs/learn/README.md#reading-for-module-authors) lists free ones to start from. Do not read other audio projects' source code, except the source code of a dependency accepted under ADR-0006 when using that dependency. Do not copy their help text, control names, or panel layouts. Why: Kudelma's modules must be its own, so every patch can be shared under a permissive licence without doubt.

**The design checklist.** Before you draw anything, answer these, in the issue and in the pull request, so the module gets the design system by default ([visual system, Checklist for a new module](docs/design/visual-system.md#checklist-for-a-new-module)). The new-module issue form asks each one.

- **Its anatomy:** header, ports, face, controls, in that order; which ports, with their signal types, and which controls.
- **Its face archetype,** chosen as [module faces](docs/design/module-faces.md#choosing-a-face-for-a-new-module) says, or "none yet" with the archetype it will take.
- **Its traits and family,** from its catalogue entry; the family gives the icon in its header, and the module needs a drawing of its own for pictures of patches.
- **Its spoken line, written first:** what a screen reader hears from its face, name first.
- **Every handle's keyboard path:** its knob twin and its keys, which are the twin's.
- **Its reduced-motion form:** what steps, and what becomes a still picture or text.
- **Its tokens:** the tokens it uses, and any new one, by path, with its kind and the floor it meets. No value is written in its code.

Why: the spoken line, the keys, and the reduced-motion form are the parts a module most often gets late or never, and each is cheaper to write before the picture than to fit to it after.

1. Add a `static` `ModuleDescriptor` and a struct implementing `Module` in `crates/kudelma-modules/src/`. If it has an algorithm useful outside a patch, such as a filter or a compressor, write that in `crates/kudelma-dsp` first, using the [checklist in its specification](docs/design/dsp-algorithms.md#adding-an-algorithm), and keep ports, parameter mapping, smoothing, and guards in the module (ADR-0035). Music theory it needs, such as a scale step or a chord, goes in `crates/kudelma-theory` ([theory catalogue](docs/product/theory-catalogue.md), ADR-0067). An algorithm in `kudelma-dsp` has tests against its theory and cites its sources. A wave shaper driven by a phase follows the band-limiting rules in [Two layers for band-limited shapes](docs/design/dsp-algorithms.md#two-layers-for-band-limited-shapes).
2. Add it to its set's `MODULES` in the set's file, such as `crates/kudelma-modules/src/filter.rs`. `lib.rs` joins the sets into `ALL`, one line per set; touch that line only for a new set ([Lists Git can merge](#lists-git-can-merge)). Give it a row in `crates/kudelma-modules/src/search_words.rs` too, with the words a player may type that its name and description do not say, or none ([search words](docs/design/module-browser.md#search-words)).
3. Give it a stable, namespaced ID (`core.<slug>.<name>`, with the slug of its category from the [table of categories](docs/design/port-and-parameter-text.md#module-ids-and-categories)) and version 1. Never rename a released ID, port, or parameter. Add a new version instead. Before 1.0.0, renames are allowed when they improve the design ([AGENTS.md](AGENTS.md#project-stage-before-10)).
4. Write each port and parameter as a struct literal, with a short `label` and a one-sentence `description`. These are text for people, not IDs, so you can reword them later. The crate does not compile if one is empty ([port and parameter text](docs/design/port-and-parameter-text.md)).

   ```rust
   inputs: &[PortSpec {
       name: "reset",
       label: "Reset",
       signal: SignalType::Gate,
       description: "Starts the count again.",
       default: PortDefault::Value(0.0),
       range: PortRange::Signal,
       channels: Channels::Downmix,
   }],
   params: &[
       ParamSpec {
           name: "n",
           label: "Division",
           description: "Fires on every Nth trigger.",
           min: 1.0,
           max: 64.0,
           default: 2.0,
           unit: "",
           options: ParamOptions::DEFAULT,
       }
       .integer(),
   ],
   ```

   Every port names its `range` ([port ranges](docs/design/port-ranges.md)): `PortRange::Signal` for the usual range of its signal type, or `PortRange::Span(min, max)` when it differs. Its polarity comes from the range. It also names what it does with stereo, its `channels` ([stereo cables](docs/design/stereo.md#declaring-stereo-behaviour)). Most modules write mono code and need no more than the usual choice: audio inputs are `Channels::PerChannel`, so the engine runs the module once per side when stereo arrives; other inputs are `Channels::Downmix`; outputs are `Channels::PerChannel`. Use `Channels::Stereo` only for a module that must see both sides at once, such as a panner.
   Mark whole-number parameters (channels, counts, seeds) with `.integer()` on their `ParamSpec`, so they round and the inspector snaps to whole values.
   A module that draws random numbers takes the `seed` parameter (`rand::seed_param`), declares its streams beside its descriptor with `rand::Streams::of(&DESCRIPTOR, lanes)`, takes every stream from them, and adds them to its set's `STREAMS` in `crates/kudelma-modules/src/tests/lists/`. A test then checks that its streams never start like another module's at default seeds ([P2 modules](docs/design/p2-modules.md), rule 1).
   Mark frequencies and times with `.logarithmic()`, so equal steps of the control give equal ratios. Controls and modulation both use this mapping ([parameter mapping](docs/design/modulation.md#parameter-mapping)).
5. Choose what each input reads while no cable is connected: its `default`. `PortDefault::Value(x)` is a fixed number, and `PortDefault::Value(0.0)` is silence. An input can also follow the patch transport with `PortDefault::BarPhase`, `PortDefault::BeatPhase`, or `PortDefault::Playing`, so a phase-driven module runs in time with no cable. To share one port definition with a different default, use `PortSpec::with_default`. In `process`, `io.is_connected(i)` tells you whether a cable is there, for example to fall back to a parameter. When a copy needs its own voice of an input, as for an alternate source such as a sidechain or the lane above, use `!io.uses_default(i)`. `io.uses_default(i)` is also true for a voice past a narrower cable, so that copy falls back as it does with no cable. Value inputs keep their port default when padded. Rules: [clock and transport](docs/design/clock.md), [polyphony](docs/design/polyphony.md), ADR-0015.

   **Unpatched means normalled** (ADR-0043, [explainer](docs/learn/normals.md)). An input with no cable plays its declared `default`. The module never makes some other value in code when the cable is missing; the switched inputs ADR-0043 lists are the only exceptions. An empty Filter, Wave Shaper, or Effect slot is a thru. Never add a hidden module to fake an absence. `tests/normals.rs` checks every module.

   **Own phase.** A phase input whose default is `PortDefault::OwnPhase` reads zeros from the engine, so the module runs its own phase while that input `io.uses_default`, with the shared code in `crates/kudelma-modules/src/own_phase.rs` ([oscillators](docs/design/oscillators.md), ADR-0042). `tests/own_phase.rs` checks every module that declares one.
6. Name every index. The engine passes parameters and ports by position, so look each one up in the descriptor by name, at compile time, as an associated constant of the module. Parameters take their own name, inputs end in `_IN`, and outputs in `_OUT`, because a parameter and a port often share a name:

   ```rust
   impl Svf {
       const CUTOFF: usize = param_index!(SVF, "cutoff");
       const CUTOFF_IN: usize = input_index!(SVF, "cutoff");
   }
   ```

   Use them in `set_param`, `param_glide`, `io.param`, `io.is_connected`, `SVF.params[...]`, and a tile preview's `params[...]`; never write a bare number or a slice pattern over the parameters. Why: a wrong name is a build error, and reordering the descriptor moves every index with it. A module that reads a run of parameters by offset, like the Mixer's four levels, checks the run's order in a `const` block, so a reorder that breaks it fails the build too.

   One binding is still positional: `io.split::<N, M>()` gives the ports in descriptor order, and the names in its pattern are only names. Keep them the same as the port names, and when you reorder ports, reorder every `split` pattern of that module by hand. Nothing checks this: swapping the `a` and `b` inputs of Subtract without its pattern would compute `b - a`.
7. To read the transport inside `process`, use `ctx.transport()`. Take the position at frame `i` with `TransportInfo::position_at(i)`, or use `beat_phase_at(i)` and `bar_phase_at(i)`. Do not add a step per frame to the position yourself: it rounds differently at different block sizes, and the module would break block-size invariance. A module whose `scale` setting is Patch reads `ctx.tuning()` and `ctx.scale_at(i)`; one set to Own reads `ctx.own_scale(&scale)` ([following the scale](docs/design/scale-and-tuning.md#following-the-scale)).
8. Give it a panel: a `Panel` in its descriptor with a knob for each parameter a performer would turn, and lights for display values. The registry refuses a panel that does not fit (see [module panels on tiles](docs/design/panels.md#module-panels-on-tiles-m1)). Draw its icon, which pictures of patches show: one file, `crates/kudelma-style/icons/<module ID>.svg`, with no version in its name, in the form [module icons](docs/design/visual-system.md#module-icons) gives. It shows what the module does and looks like no other module's. A file in another form stops the build, and a test fails for a module with no icon or with another's. A module whose choice changes what it does in a patch, as the Oscillator's Shape does, may have an icon for each choice ([ADR-0110](docs/adr/0110-a-choice-may-pick-a-modules-icon.md)).
9. Add a reference test to its set's file in `crates/kudelma-modules/tests/reference/`, such as `filter_set.rs`, with the [module test harness](docs/design/module-test-harness.md) (`kudelma-test`). It checks that block size does not change the output and compares with a short reference render. Create the file with `KUDELMA_UPDATE_REFERENCES=1 cargo test -p kudelma-modules --test integration reference::`, listen to it, and commit it. Reviewers can listen to it too. The harness renders at block sizes 1, 77, and 512. A test that compares exact output values sets output safety Off and plays past the fade-in, so it checks the module and not the limiter. For smaller checks, write unit tests with `kudelma_core::testing::run`. Once the module is in `kudelma_modules::ALL`, `tests/no_alloc.rs` checks that its `process` never allocates, `tests/non_finite.rs` checks that a NaN or infinite input does not stay in its state: replace a non-finite input with a safe value, or clear the state, rather than keep it. `tests/reset.rs` checks that `reset()` clears the state and snaps parameter smoothing to its targets, `tests/copy_state.rs` checks that a module with state hands all of it over in `Module::copy_state_from` (stereo spec, rules 25 to 27, ADR-0022), and `tests/param_glide.rs` checks that a module that smooths a continuous parameter reports its glide in `Module::param_glide` ([modulation](docs/design/modulation.md)). For a module whose fields are plain values, derive `Clone` and call `kudelma_core::copy_state(self, other)`; copy buffers into the ones the module already has, never allocate.
10. Generate its help page with `mise run help-pages` (or `cargo run -p kudelma-cli -- modules --markdown docs/modules`), and commit the new page in [`docs/modules/`](docs/modules/README.md). Write its notes and an example patch below the marker line, in [the shape of a page](docs/design/help-pages.md#the-shape-of-a-page); regenerating keeps them. Fence the example with the info string `ron example` (` ```ron example `), the one marker the app and the tests read ([help pages, rule 8](docs/design/help-pages.md)). A test fails while a page is out of date, so run it again whenever you change a descriptor ([help pages](docs/design/help-pages.md)). The all-modules patch picks up the new module by itself: its tests build it from the registry. An entry the module needs in a test's exception list goes in its set's file in that test's `lists/` folder, such as `crates/kudelma-modules/tests/extreme/lists/filter.rs`.
11. Run the full test suite, then try the module in the app: `cargo run --release -p kudelma-app`, press **A** with the pointer over the canvas (or click **Add module** in the toolbar), type part of its name, and press Enter ([module browser](docs/design/module-browser.md)).
12. Look at it alone. `cargo run --release -p kudelma-app -- --module core.filter.multimode --module-sheet /tmp/svf.png` (with your module's ID) draws its states in one picture (needs a GPU): each zoom, focus, the extremes, modulation, signals, and colour vision. Check that no text is cut, nothing overlaps, and each state looks finished, and attach the picture to the pull request. [Looking at one module](docs/dev/module-view.md) says what to look for, and what to check by hand.

## Working on the canvas and app

The canvas (`crates/kudelma-canvas`) must stay fast on high-resolution displays. Its cost should follow the number of things drawn, not the number of pixels. So:

- Do not rebuild GPU data every frame. It is rebuilt only when the scene's generation or the style changes; pan and zoom change one uniform.
- Take every colour from the style definition (`crates/kudelma-style`, ADR-0054), never write one. A size goes in the definition too: no file outside it holds one in a size call, field, or constant. A number constant that is not style, such as a gesture or a threshold, joins the behaviour list in `crates/kudelma-app/src/style/tests/behaviour.rs` with its reason. `no_style_is_written_outside_the_definition` checks all three. A new token goes in the export with `KUDELMA_UPDATE_TOKENS=1 cargo test -p kudelma-style`; a new colour token also gets its use in `crates/kudelma-style/src/uses.rs`.
- Do not add shaders that run over the whole window for each shape.
- A new kind of element in `kudelma-ui` is one module with its parts and one line in the `kinds!` registry in `crates/kudelma-ui/src/kind.rs`, in its family's section: widgets, which the runtime runs itself, or blocks, which lay out or hold others ([The kind registry](docs/dev/architecture.md#the-kind-registry), ADR-0073). Do not add a field to the layout record, an arm to a `match` in `layout.rs`, or a step to the runtime's key route for it: its parts say how it arranges its children, which node the layout adds, at which of the two key steps a widget takes keys, and what the runtime does for it, through `Effect`s.
- Give every button a role ([button roles](docs/design/visual-system.md#button-roles)).
- No nested updates in the app: post a message for the next turn with `App::post`. A new field goes on `PatchSession` or on `App`, by how long it lives ([How the app handles a message](docs/dev/architecture.md#how-the-app-handles-a-message)).
- Test the app through the headless `Ui` harness (`crates/kudelma-app/src/ui_test.rs`) and `App::ui_snapshot()`. Set up state with `ui.app_mut()`, and move focus with a focus effect or a click, never by setting the app's copy of focus ([Tests](docs/dev/architecture.md#tests)).
- In `canvas.wgsl`, avoid names that are reserved in Metal or HLSL (`half`, `in`, `out`, `sample`, and others). The `shader_names` test checks the list.

To check the app without a person at the screen, `kudelma-app` has these options (see `kudelma-app --help`):

- **Performance.** `cargo run --release -p kudelma-app -- --generate 300 --bench` measures the frame rate with the camera moving; read the bottom bar. `--measure` does the same with the camera still. Both print the numbers to stdout once a second, with counts of scene and control rebuilds. `--bench-seconds N` exits after N seconds with a final line, so a script can run the check. `--measure-idle` prints the same without forcing a redraw, to check that an idle patch draws nothing. Results and the method are in [docs/benchmarks/p1-canvas.md](docs/benchmarks/p1-canvas.md).
- **No audio device.** `--fake-audio` runs the engine from a timer, so live values, lights, and meters move on a machine without audio. `--record out.wav` saves what the app plays until it quits, and `kudelma analyze out.wav` measures it: peak, clipping, the largest step between samples, and DC ([audio QA spec](docs/design/audio-qa.md)).
- **Driving the running app.** `--control SOCKET` lets a script drive the app by name, one JSON command per line: select, set a parameter, play a note, read the UI snapshot, find a control in the window, or save a window screenshot. `--control-script FILE` runs the same commands from a file. See [docs/design/control-channel.md](docs/design/control-channel.md).
- **macOS automation.** `scripts/bundle-macos.sh` wraps the release build in `Kudelma.app`, which desktop automation tools can attach to (development only, not signed).
- **Screenshots.** For UI changes, add a screenshot to the pull request. `kudelma-app <patch> --screenshot out.png` saves one without a window. `--zoom`, `--center`, `--scale`, and `--focus` set what it shows. Other options show a state that would need a person at the screen: `--pointer` puts the pointer on a point or a named control or port, `--hover-text` shows its hover text at once, `--pin` pins an output's modulation badge, `--wire` shows a cable being dragged to the pointer, and `--depth` shows a knob's range arc being dragged. `--screenshot-window out.png --select 4` saves the whole window instead: toolbar, canvas, inspector rows for the selected module, and stats bar, at 1440x900 unless `--size` says otherwise. The canvas options apply to the canvas inside it.
- **GPU smoke test.** `crates/kudelma-app/tests/screenshot.rs` draws the canvas through a headless GPU device, so `canvas.wgsl` compiles for the platform backend. It skips where no GPU adapter is found. Set `KUDELMA_REQUIRE_GPU=1` to make that a failure instead; the macOS and Windows CI test jobs set it.
- **What the UI shows.** `kudelma-app <patch> --dump-ui --select 4` prints it as JSON: tiles with their control values, the inspector rows for the selected module, the status bar, the undo steps, and the window title. `--frames 4800` first runs the engine for that many frames on silent input, so knobs show their live values, and lights and meters show where the engine left them; it works with `--screenshot-window` too. In app tests, `App::ui_snapshot()` returns the same data, and `App::process(frames)` runs the engine by hand, so live values, lights, and meters can be tested without an audio device.

## Dependencies

Only permissively licensed dependencies are allowed (MIT, Apache-2.0, BSD, ISC, Zlib, and similar). No GPL, LGPL, AGPL, or other copyleft licences. See [ADR-0006](docs/adr/0006-dependency-and-licence-policy.md). Add a short dependency review to the pull request for any new dependency.

## Pull requests

- One feature or fix per pull request, reviewed as it grows. Open it as ready once the check passes (see below); an early draft is only for a long feature that wants early comments. Split work only into parts that do not depend on each other, and avoid stacked pull requests ([how work becomes pull requests](docs/dev/pull-requests.md)). Over 2,500 code lines or 50 files, the pull request job warns: check whether a part stands alone (a spec, a refactor, an unrelated fix) and can go first. Over 8,000 lines or 150 files it fails, unless the pull request has the `large-ok` label and the description says why the change is mechanical, such as a rename ([quality harness](docs/dev/quality-harness.md#pull-request-title-and-size)).
- **Title.** Main is squash-only, so the title becomes the one commit on `main`. Write it as a [Conventional Commits](https://www.conventionalcommits.org/en/v1.0.0/) message: `type(scope): summary`, for example `fix(app): keep focus on the knob after undo`. Types: `feat`, `fix`, `docs`, `refactor`, `perf`, `test`, `build`, `ci`, `chore`, `revert`. The scope is optional: a crate or area, such as `dsp`, `core`, `modules`, `app`, `patch`, `ui`, or `harness`. Mark a breaking change with `!` after the type or scope (`feat(patch)!: ...`), or a `BREAKING CHANGE:` line in the description. During 0.x a break is allowed but must be marked. The "Title and size" check fails on any other title, and sets the label (`feat`, `fix`, `perf`, `docs`, `breaking`) that groups the release notes. Commits on the branch are squashed away, so their messages are free.
- Include tests.
- Add `///` doc comments to new structs, functions, and tests.
- Before you ask for review, run `mise run check` once, from the start, on the exact tree you push. Do not also run `prek run --all-files` by hand: the check runs it. Then commit with `git add -A` (or `git commit -a`), so the hook sees the same tree and reuses the passes ([check reuse](docs/dev/check-reuse.md)). Never skip a hook with `--no-verify`; fix the cause instead.
- When the check passes, push the branch and open the pull request as ready for review, so CodeRabbit reviews it while CI runs ([how work becomes pull requests](docs/dev/pull-requests.md)). CI is the coverage gate ([Coverage gate](#coverage-gate)), so the local check builds no coverage. Fix what CI or the review finds in the same pull request.
- For a feature, link its specification and say which acceptance criteria the change meets. If the change differs from the spec, update the spec in the same pull request.
- Explain what changed and why, in plain language. List the breaking changes this pull request makes, if any.
- If you changed a module descriptor's text, ports, or parameters, run `mise run help-pages` and commit the pages in `docs/modules/`. A test fails while they are out of date.
- CI must pass.

## Writing style for docs

Short, direct sentences. Plain words. Explain the reason behind a rule, not only the rule. Many contributors read English as a second language.

## Licence

Kudelma is licensed under Apache-2.0. Code and docs added to it are under the same licence.
