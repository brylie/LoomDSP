---
name: review-ci
description: Find the waste in LoomDSP's CI and report, for every job, what it costs and what it catches that no other job does. Reads recent runs with gh, times the whole run from push to the last job, each job, and each step, finds the critical path, and checks each job for setup paid twice (checkout, mise, apt, cache), cache misses, output nobody reads, checks another job already makes, and runners on systems the project does not need yet. Checks the required checks in the branch ruleset before suggesting any cut, and never drops a check that guards an AGENTS.md hard rule. Writes a research snapshot with a table of every job (kept, merged, scheduled, removed) and its minutes before and after. Use whenever the user runs /review-ci, or says "CI is slow", "CI takes too long", "cut CI time", "CI waste", "too many CI jobs", "why does CI take 20 minutes", "what does this job catch", "can we drop this job", or asks to speed up or trim the workflow, even if they don't say "review". Accepts a CI run ID, a job name, or nothing for the latest run on main. Not for slow tests inside a job (speed-up-tests) and not for test health in general (review-tests).
argument-hint: "[a CI run ID, a job name, or nothing for the latest run on main]"
---

# CI waste review

Every push waits for CI, and every agent waits with it, many times a day. In December 2026 a run took 22 minutes and 60 runner minutes. Its long pole was one Coverage job that ran every test, then the reports, then the doc tests, one after another. Beside it ran a Windows test job of 11 minutes that nobody needed during the alpha, a Gallery job of 8 minutes whose PNG files nobody looked at, and twelve small jobs that each paid about 30 s of setup to run 20 s of checks. This review finds that kind of waste and says what to do with each job.

**The target:** about 10 minutes from push to the last job. Less is better.

## Scope

$ARGUMENTS

- **A run ID:** that run.
- **A job name:** that job, with the run around it for the critical path.
- **Nothing:** the latest finished run of `ci.yml` on `main`, and the latest pull request run for comparison.

## Sibling skills

- **review-tests:** the health of the test suite: slow, flaky, blind, or duplicated tests, and coverage. Use it when the time is inside the test step.
- **speed-up-tests:** makes named slow tests fast, with a pull request. Use it when one test or a few hold up a shard.
- **review-ci** (this one): the jobs themselves, their setup, and what each catches.

## Rules

- **Never drop a check that guards an AGENTS.md hard rule:** real-time safety (the no-allocation test, which needs a debug build), WebAssembly portability (the wasm build and the portable crates check), licences and advisories (cargo-deny), test placement, and the coverage minimum. Merging them into another job is fine.
- **Output nobody reads is waste.** A report, an artifact, or a picture that no person opens and no test compares is a cost with no catch. The Gallery pictures job is the worked example: its PNG files were never compared, so the job went, and the gate stayed in the tests. Before cutting such a job, ask who reads it: search the skills and docs for its artifact's name.
- **Linux only during the alpha.** The tests run on Linux in CI. macOS is tested by `mise run check` on the maintainer's Mac. macOS and Windows jobs come back before the first release build. Say which platform-only paths go untested in CI.
- **Read the required checks first.** `gh api repos/{owner}/{repo}/rulesets` and each ruleset's `rules`: the `required_status_checks` and the `code_coverage` rule. A job a ruleset names cannot be renamed or removed without changing the ruleset, which is the user's call.
- **The mise tasks stay the single source.** CI runs `mise run <task>`; a merged job runs the same tasks as steps. `mise run check-full` must still run everything CI runs.
- **Recommend, then fix only when asked.** The output is a snapshot. Fixes go in one pull request when the user asks for them.

## Steps

### 1. Time the run

```sh
python3 .claude/skills/review-ci/scripts/ci_times.py [RUN_ID]
```

It prints the run's wall time (created to the end of its last job), the runner minutes, every job slowest first with its long steps, and the setup minutes summed over all jobs. Run it on two or three recent runs, of main and of pull requests: one run can have a cold cache or a slow apt mirror. The apt step took between 16 s and 3.2 min in the same week.

### 2. Find the critical path

The run ends when its slowest chain of jobs ends (`needs:` makes chains). Inside the slowest job, list its steps in order: steps that do not depend on each other can move to a job of their own and run beside it. In December 2026 the doc tests and the benchmark build ran after the coverage run for 2.3 minutes, with no need to.

For a job that runs tests, read where the time goes: build, tests, report. The tests can be split over runners with nextest's `--partition count:K/N`; each shard pays the build again (about 2 minutes), so more shards save less each.

### 3. Check every job

For each job, write one row:

| Column | How to find it |
|---|---|
| Minutes | `ci_times.py` |
| What it catches that no other job does | Read its steps and the tasks they run in `mise.toml`. If another job runs the same check (same tests, another OS; same build, another flag), say so |
| Who reads its output | Artifacts and summaries: search `.claude/skills`, `docs`, and `CONTRIBUTING.md` for the artifact's name. No reader and no test means waste |
| Setup paid | Checkout, mise, apt, cache restore and save. A job whose checks take less time than its setup should share a job |
| Cache | rust-cache's "Cache hit" or "full match: false" lines in the log. A job with its own key per matrix entry starts cold more often; a shared key (`shared-key`) with one writer (`save-if`) helps |
| Runner | An OS the project does not need yet during the alpha |
| Hard rule | Which AGENTS.md rule it guards, if any |
| Proposal | Keep, merge (into which), move to the weekly schedule, or remove, with the minutes it saves |

Candidates that came up before:

- Cheap checks with no Rust build (fmt, typos, ADR status, test placement, portable, script tests, cargo-deny) share one job.
- Checks that build without testing (clippy, docs, wasm, a no-default-features test, MSRV `cargo check`) share one job and one cache. Run each step `if: ${{ !cancelled() }}` so one push shows every failure.
- Informational reports (code metrics) move to the weekly run, when the skill that reads them runs the same script itself.

### 4. Write the snapshot

Draft `docs/research/YYYY-MM-ci-review.md`. It starts with the run IDs, the date, and the wall time and runner minutes of each. Then:

1. **The table:** every job before and after, with its minutes and its fate (kept, merged, scheduled, removed), and the whole run's wall time before and after.
2. **What blocks the target:** the critical path after the proposals, step by step.
3. **What goes uncaught:** each check that leaves CI, and the paths only a local run now tests.
4. **Not proposed:** jobs kept on purpose, and why.

## What not to do

- Do not drop a check to reach the target. Merge it, move it beside the long pole, or make the long pole shorter.
- Do not count a skipped job as free: `CI success` treats a skipped needed job as a failure unless its check says otherwise. Read the `ci-success` job's script.
- Do not compare a cold-cache run with a warm one. Say which each was.
