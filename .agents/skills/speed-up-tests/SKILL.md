---
name: speed-up-tests
description: Make the slowest Kudelma tests fast without weakening what they prove, and deliver one pull request with a before and after table. Finds the slow tests from CI's per-test times (the Coverage job most of all) and a local run, measures each one alone with the load beside it, profiles the slowest, fixes the cause (a slow harness, a quadratic in the code under test, a render longer than the theory needs, a real sleep, an unoptimised dependency), splits what is left into parts that nextest runs side by side, checks that each test still fails a mutant, updates any spec line that names the test's numbers, and measures again. Use whenever the user runs /speed-up-tests, or asks to "make the tests faster", "fix the slow tests", "shorten this test", "cut the coverage job's time", "split this test", or names a test that takes too long, even if they don't say "speed up". Accepts test names, a crate, a CI run, or nothing for the slowest in the latest CI run. Not for a report without fixes (that is review-tests).
argument-hint: "[test names, a crate, a CI run ID, or nothing]"
---

# Speed up slow tests

A slow test costs every agent and every CI run, many times a day. In December 2026 this workflow took the Coverage job's slowest test from 192 s to under 10 s, and found two quadratics in patch loading along the way (#1119). The rule: **a test gets faster only by doing less useless work, or by running beside others. It never gets faster by proving less.**

## Scope

$ARGUMENTS

- **Tests named:** those, plus any other test over the budget that turns up.
- **A crate:** its tests over the budget.
- **Nothing:** every test over the budget in the latest green CI run on `main`.

**The budget:** about 5 to 10 s in CI's Coverage tests shards, which run 3 to 10 times slower than a local run (Reverb renders about 10 times, UI tests about 2.5 times). So a heavy DSP test should take about 1 s locally, and a UI test about 3 s.

## Ground rules

- **Keep every claim.** If a test checks N cases, the new tests check the same N, or a set that theory shows is equivalent, and you say why in the PR.
- **Spec first.** If a spec's acceptance criterion names the test or its numbers (durations, counts), rewrite the criterion in the same PR to match the new test exactly.
- **Never run coverage locally** (AGENTS.md). CI's Coverage tests shards are the measure of record.
- **Measure alone, with the load.** Run each test alone with its own binary, and write the load next to every time. Do not compare times taken at very different loads. Do not rebuild while a timing run is going.
- **Never kill by pattern** on this shared machine. Stop only your own processes, by ID.
- AGENTS.md's hard rules hold: real-time safety, determinism (seeded random), clean room, tests in their own files with `///` docs.

## Steps

### 1. Find the slow tests

- CI: read the nextest lines of the Coverage tests shards (`gh run view RUN --log` once the run is done, or the API's job log while it runs), and list every test over the budget. `mise run test-health` gives the per-OS times.
- Locally: write the candidates to a file, one `BINARY-ID TEST-NAME` per line (`cargo nextest list --workspace`), build the tests, and take the baseline:

```sh
nice -n 10 mise exec -- cargo nextest run --workspace --no-run
python3 .agents/skills/speed-up-tests/scripts/time_tests.py before tests.txt before.tsv
```

Keep `before.tsv` in the scratchpad and a copy in the session's notes folder.

### 2. Profile before you change anything

On macOS, run the test binary alone and sample it (`$BIN NAME --exact --test-threads 1 & sample $! 5 -file out.sample`). Run tests that read example files from their crate folder. Read the call tree, not only the top of the stack. Ask what share of the time is the code under test.

### 3. Fix causes, in this order

| Cause | Sign in the profile | Fix |
|---|---|---|
| **Harness overhead** | `malloc`, `free`, `memmove`, setup per block, outside the module's `process` | Reuse buffers and tables across blocks; walk sorted changes by index (`kudelma_core::testing::Runner`, `kudelma-test`'s `run_span`) |
| **Quadratic in the code under test** | A scan per item: `iter().any`, `find` over all, `contains_key` inside a loop over all | Fix the production code. Use the one-pass helper if one exists. Add a test that compares the new code with the plain scan on random inputs, and check that a mutant fails it |
| **Unoptimised dependency** | Time in a third-party crate's bounds or precondition checks | Third-party crates build at level 2 in tests. For one that is still hot, `[profile.dev.package.NAME] opt-level = 3` in the root `Cargo.toml`, as `rtrb`, `ron`, `serde_core`, and `spdx` have |
| **Real sleep or timeout** | Wall time with no CPU | Inject the limit or the clock (as `Clipboard::with_read_limit` does) |
| **Longer render than the theory needs** | The time is the module's own work | Shorten it with a reason from theory, and show the reason with numbers. For example, a 60 s decay holds 99% of its steady energy after 20 s, and a tail's T60 comes from its slope over 10 s |
| **More cases than the claim needs** | A count far above what proves the claim | Keep the claim's shape. A step counter that proves linear work proves it at 2,000 as well as at 20,000 |

### 4. Split what is left

nextest runs each test in its own process, side by side, so a sweep split into parts finishes in the time of its slowest part.

- Turn the test into a module with the old name, holding `part_1` to `part_N`, each running the items whose index leaves `part` over when divided by N. `tests/common/mod.rs` in `kudelma-modules` has `in_part` and the `in_parts!` macro. Elsewhere, write the parts by hand with a `const _: () = assert!(PARTS == N)`.
- Give each part its own seed from the item (for example the item's index), so its cases do not depend on how the items are split.
- An assertion over the whole sweep, such as "every kind was seen", becomes a test of its own that stops as soon as it has seen everything.
- If one item dominates, spread that item's cases over the parts instead (as the inspector test does with the large example patch).
- The parts keep the old name as their module, so `NAME` in a spec or a filter still finds them. Search the repository for the name (`git grep`), including `mise.toml` and the CI workflows.

### 5. Show the test still fails

For each shortened or reworked test, make a scratch mutant in the code under test (a decay 1.9 times too long, a wrong tie-break, a missing limit), run the test, check that it fails, and restore the file. Give the mutant and its result in the PR. A random sweep that was resampled: count each kind of change and refusal before and after (temporary `eprintln!`), and say what changed.

### 6. Measure again and ship

```sh
python3 .agents/skills/speed-up-tests/scripts/time_tests.py after before.tsv after.tsv
```

Then run `mise run check` in the background with `nice`, save the log and its exit code, commit with `git add -A`, and open a draft PR. The PR body has:

- a table per test: before, after (slowest part), parts, CPU before and after, and the load;
- the CI Coverage times before and after, once the PR's run is done;
- one sentence per test on why its claim still holds, and each mutant;
- every spec line changed, and any change to a test API (the harness is shared by every module test).

## What not to do

- Do not lower a bound, a tolerance, or a count only to save time.
- Do not move a test behind `#[ignore]`, or into a release-only run.
- Do not file follow-up issues for what you find. Fix it in the PR, or list it in the PR body as not done.
