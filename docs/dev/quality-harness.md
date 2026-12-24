# The quality harness

The quality harness checks the rules that a build does not check: how big a file or function is, how many lints are turned off, how big a pull request is, which crate may depend on which, and who may change the rules themselves. It runs after each edit an agent makes, when the agent stops, in `mise run check`, and in CI.

Nothing in it builds Rust. The build is the slowest part of the machine, and several agents share it, so the harness only reads text. Clippy and the tests still run in `mise run check`, the commit hook, and CI.

## How it works

The harness has two parts, collectors and policies.

- **Collectors** in `scripts/collect/` are small shell scripts that read the code with `git`, `jq`, `awk`, and `ast-grep`, and print JSON. Each one has a usage line at its top.
- **Policies** in `policy/` are rules written in Rego, run by [Conftest](https://www.conftest.dev/) over the collectors' JSON. A rule says what is wrong, why it matters, and how to fix it.

`scripts/harness.sh` runs them. It knows nothing about any one agent. An adapter turns its result into what the agent reads: for Claude Code that is `scripts/claude/hook-check.sh`.

| Collector | What it prints |
|---|---|
| `sizes.sh [FILE...]` | Lines in each file, and each function's lines and nesting depth |
| `suppressions.sh [FILE...]` | Every `#[expect]` and `#[allow]`, per crate, with its lints and reason |
| `diff.sh` | Lines added and deleted per file since the branch started |
| `crates.sh` | Each crate's dependencies, from `cargo metadata` (no build) |
| `protected.sh` | Changes to protected files, lint tables, and baselines |
| `pr.sh` | The pull request's title, description, base, and labels, from `PR_*` variables |

| Policy | It fails when | It warns when |
|---|---|---|
| `sizes` | A file or function grows past its fail level or baseline | An edited file is over a warn level |
| `suppressions` | A suppression has no reason, uses `allow`, or a crate has more than its baseline | |
| `footprint` | A pull request is over 8,000 code lines or 150 files, without the `large-ok` label | It is over 2,500 lines or 50 files, or is stacked on another branch |
| `title` | A pull request title is not Conventional Commits, or names an unknown type | |
| `layering` | An engine crate depends on a UI crate, or a portable crate gets a new dependency | |
| `protected` | | A protected file, a lint table, or a baseline changes |

Each policy has a test file next to it (`*_test.rego`) with a passing and a failing case for each rule. `mise run policy-test` runs them with `conftest verify`, and also tests the ast-grep rules, the collectors, and the Claude Code adapter.

## Levels and the ratchet

The levels live in one file, `.config/harness/limits.yaml`. Brylie sets them by hand.

Each size measure has three levels:

- **warn**: an edited file over it gets a warning after each edit and when the agent stops. It never fails. The agent refactors that file as part of its change if the change allows, and says so in its pull request if it does not. Split by responsibility, not into helpers that only move lines.
- **fail**: new code stays at or under it. A file over it today is listed in `.config/harness/size-baseline.json` and may only get better. Only the files a change touches are judged (the diff against the merge base): a file that main grew and the change does not touch is a warning, never a failure.
- **target**: where both levels are heading.

| Measure | warn | fail | target |
|---|---|---|---|
| Lines in a file | 1000 | 1500 | 500 |
| Lines in a function | 80 | 150 | 50 |
| Nesting depth in a function | 6 | 8 | 4 |

The schedule, written in `limits.yaml` too: every few weeks, run `mise run ratchet-report`. When 90% of files are under `warn`, lower `warn` by about 10% of the gap to `target`. After `warn` has moved twice, lower `fail` one step after it, and record the baseline again (`sh scripts/harness.sh init sizes --force`).

The suppression count works the same way, per crate, against `.config/harness/suppression-baseline.json`. `mise run ratchet-tighten` lowers both baselines to today's numbers when code gets better. It never raises one. Only a person raises a baseline, by hand, and the `protected` policy flags it in CI.

## Pull request title and size

Main is squash-only, so a pull request's title becomes the commit on `main`. The `Pull request` workflow (`.github/workflows/pull-request.yml`) runs `harness.sh pr` on every change to a pull request, its title, or its labels. The main branch ruleset requires its "Title and size" check.

- **Title**: [Conventional Commits 1.0.0](https://www.conventionalcommits.org/en/v1.0.0/), as [CONTRIBUTING](../../CONTRIBUTING.md#pull-requests) says. A failing title gets an example built from it. The same job sets the label for the title's type (`feat`, `fix`, `perf`, `docs`), plus `breaking`, and removes one the title no longer gives. `.github/release.yml` groups the release notes by these labels. `harness.sh labels` prints the changes it makes.
- **Size**: from 298 merged pull requests (smaller-prs session, 2026-12-19), a pull request's CI cost is nearly fixed, and stacked pull requests were the slowest to merge. So the levels push towards one pull request per feature: warn near the 75th percentile (2,500 code lines or 50 files), fail near the 95th (8,000 lines or 150 files). The `large-ok` label lets a mechanical change pass; say why in the description.

There is no commit-message hook. Branch commits are squashed away, so a check on them would only add friction; the title check is the one gate. Try a title locally with `PR_TITLE='fix: ...' sh scripts/harness.sh pr`.

Left out of every size count: code a program writes (a file whose first lines say "Generated" or "@generated", and the files listed under `exclude`). Left out of the pull request size: Markdown, `Cargo.lock`, gallery pictures, reference renders, and the baselines.

## Suppressions need a reason

Turning a lint off is written `#[expect(lint, reason = "...")]`, never `#[allow(...)]`. Clippy's `allow_attributes` and `allow_attributes_without_reason` lints enforce it, from the workspace `Cargo.toml`.

- `expect` fails once the lint no longer fires, so a stale suppression cannot stay.
- The reason tells the reviewer why the lint is wrong here. "Needed" is not a reason; say what is true about this code.
- A broad exception goes in `clippy.toml`, such as `allow-unwrap-in-tests`.

## The real-time bans

Hard rule 1 says the audio path must not allocate, lock, wait, print, or do I/O. Three checks hold it:

- **Lints.** `kudelma-core`, `kudelma-modules`, `kudelma-rt`, and `kudelma-midi` deny `unwrap`, `expect`, `panic!`, `todo!`, `unimplemented!`, printing, and `dbg!` outside tests, as `kudelma-dsp`, `kudelma-theory`, and `kudelma-codecs` already did. Control-thread code and checks that run when the crate builds opt out with `#[expect]` and a reason. On the audio thread, a broken invariant falls back to silence or skips the event instead.
- **The `realtime-blocking` ast-grep rule** bans `Mutex`, `RwLock`, `Condvar`, `Barrier`, `std::fs`, `std::net`, `std::process`, `std::thread`, and the console streams in the engine crates' sources. A lock-free queue (`rtrb`) or an atomic passes data between threads instead.
- **At run time,** the no-allocation tests in `crates/kudelma-modules/tests/no_alloc.rs` run every audio-thread region under both `assert_no_alloc` and `kudelma_test::assert_no_blocking`. The second reads the thread's counters in Linux's `/proc/thread-self`: read and write system calls, and the times the thread gave up the processor. So a file read, a console write, a sleep, or a wait on a lock another thread holds fails the test. A page fault that had to read the disk also makes the thread wait, so a region with one (`majflt` in `stat`) is judged on its reads and writes only. It checks on Linux, where CI runs; elsewhere, or where `/proc` cannot be read, it only runs the region, and its own tests fail on a Linux that cannot be checked.

A lock that nobody else holds makes no system call, so no runtime check can see it. The ast-grep rule covers that case.

## The agent hooks

`.claude/settings.json` runs the adapter on two Claude Code events.

- **After each Edit or Write** of a Rust file (`edit`): rustfmt formats the file, the ast-grep rules check it, and the `sizes` and `suppressions` policies run on it. A failure goes back to the agent at once (exit code 2). Warnings go back as context the agent reads.
- **When the agent stops** (`stop`): every policy on the branch's changes. The quick checks with mise tasks (`fmt`, `names`, `typos`, and so on) are left to the commit hook, which runs them on what is committed. A stop on the same tree, base, and rules as the last passing stop does nothing: an agent's turn often ends with no edit since the last one. A failure sends the agent back to work, with the instruction never to weaken a check. If the stop hook already sent it back once (`stop_hook_active`), it lets the agent stop, so it can never trap it in a loop.

Both hooks run through devtel's runner (`scripts/devtel/run.sh`), as spans named `agent-edit` and `agent-stop`, so their cost can be measured ([devtel](devtel.md)). The edit hook enters mise once and skips devtel's tree hash, which would cost more than the check.

What they cost, measured on 2026-12-19 with a load average between 100 and 200 on the shared machine:

| Hook | Before | After |
|---|---|---|
| After an edit | none | about 0.5 s of CPU and 0.5 s of wall time, for `kudelma-core` too |
| When the agent stops | none | about 7 s of CPU on a branch with about 190 changed files (6 s of wall time at a load of 5, 19 s at a load of 156); 0.3 s when the tree has not changed since the last pass |

The hooks fail open: with no mise, an untrusted `mise.toml`, or a missing tool, they let the agent go on. The commit hook and CI check again.

## Protected files

Some files hold the rules themselves. Agents cannot edit them: `permissions.deny` in `.claude/settings.json` blocks it. The `protected` policy flags any pull request that changes one, so a person sees it in CI.

The list is in `limits.yaml`: every `clippy.toml`, `deny.toml`, `prek.toml`, `.claude/settings.json`, `.github/workflows/`, `.config/harness/`, `policy/`, the collectors, `scripts/harness.sh`, and the Claude Code adapter. The lint tables in `Cargo.toml` and each crate's `#![deny]` lines are flagged too. Agents may still edit `Cargo.toml` and the CI workflows, which are flagged but not blocked: agents are often asked to change CI, for example to make it faster.

Brylie changes protected files by hand.

## Why some checks stay as scripts

`scripts/check-portable.sh` and `scripts/check-test-placement.sh` stay as they are. Each already says what is wrong, why, and how to fix it, has its own test, and runs as a mise task that the stop hook calls. Turning them into a collector and a policy would add a second copy of the same rule and change nothing a reader sees. The `layering` policy covers what they do not: the direction between the engine and UI crates, and new dependencies of the portable crates.

## Commands

```sh
mise run policy            # every policy on every file, as CI runs it (after policy-test)
mise run policy-test       # the harness's own tests
mise run ratchet-report    # how many files are under each warn level
mise run ratchet-tighten   # lower the baselines to today's numbers
mise run edit-check FILE   # the edit hook's checks on one file
mise run stop-check        # the stop hook's checks on the branch
```
