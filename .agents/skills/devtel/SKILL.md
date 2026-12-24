---
name: devtel
description: Measure Kudelma's development process with devtel, the local development telemetry, instead of guessing. Says when to reach for it (before claiming something is slow or fast, when weighing a process change, when adding a check, hook, or CI step, and in a retro), which command or view answers which question (where a session's time went, checks run again on an unchanged tree, test queue waits, CI time per branch, tool calls and tokens), and gives tested DuckDB queries for the common ones. Keeps everything local and writes reports with key numbers first. Use whenever someone says "this is slow", "how long does CI take", "where did the time go", "is this hook worth it", "did that change help", "how many tokens", asks for a retro with numbers, or adds or removes a check, hook, or CI step, even if they don't say "devtel". Not for the test suite's health (review-tests) or the CI jobs themselves (review-ci), though both read devtel.
argument-hint: "[a question about time, cost, re-runs, or CI]"
---

# Devtel

Devtel records Claude Code sessions, the checks git hooks run, git events, test runs, and CI runs, in a local store. [docs/dev/devtel.md](../../../docs/dev/devtel.md) says how it works, and every view and column. This skill says when to use it, and how to answer the common questions quickly.

## When to reach for it

- **Before you claim that something is slow or fast.** Give the number and where it came from.
- **When you weigh a process change**, such as a new hook, a skill, or a different model for sub-agents.
- **When you add or change a check, a hook, or a CI step.** Measure before and after, over the same number of days, and compare like with like ([Measuring efficiency](../../../docs/dev/devtel.md#measuring-efficiency)).
- **In a retro.** Time by kind of work, re-runs, loops, and waits show where a batch lost time.

## Which command answers which question

| Question | Command or view |
|---|---|
| Where did time go, over the last days? | `mise run devtel-report` (`-- --days N`) |
| Where did one session's time go? | `devtel_tools` by `category` (query 1) |
| Which checks ran again on an unchanged tree? | The report's re-runs, or `devtel_reruns` (query 2) |
| Did a check reuse a pass? | The report's "reused a pass" ([check reuse](../../../docs/dev/check-reuse.md)) |
| How long did test runs wait for the queue? | `devtel_spans` where `service = 'tests'` (query 3; [test runs](../../../docs/dev/test-runs.md)) |
| How long does CI take, on one branch? | `mise run devtel-ci-import`, then `mise run devtel-ci-report -- --branch NAME` (query 4) |
| What do tool calls and tokens cost? | `devtel_turns` and `devtel_tools` (queries 5 and 6). Count tokens per response, never per transcript record |
| Is an agent stuck in a loop? | `devtel_loops` |
| What did the work on a pull request take? | `devtel_prs` joined to `devtel_sessions` (query 7) |
| A waterfall of one session | `mise run devtel` |

Counters for build cache hits and misses are coming in a separate change. Until then, devtel does not say how often a build reused the cache.

## Queries

Open the store read-only. DuckDB allows many readers or one writer. While the shell is open, an import skips its run, so close the shell before you import. If an import holds the store, opening the shell fails with a lock error: wait for the import to finish and try again. The first two lines find the store the way devtel does, from `KUDELMA_DEVTEL_DIR` (with a leading `~` expanded), then `XDG_DATA_HOME`:

```sh
STORE="${KUDELMA_DEVTEL_DIR:-${XDG_DATA_HOME:-$HOME/.local/share}/kudelma/devtel}/devtel.duckdb"
case $STORE in "~/"*) STORE="$HOME/${STORE#\~/}" ;; esac
mise exec github:duckdb/duckdb@2.0.1 -- duckdb -readonly "$STORE"
```

The `mise run devtel*` reports import first, but the DuckDB shell reads only what was imported last, so run `mise run devtel-import` before it for the latest data. Each query was run against a real store on 2026-12-19.

1. Where one session's time went (`SESSION` is its UUID):

   ```sql
   select category, count(*) as calls,
          round(sum(date_diff('millisecond', start_ts, end_ts)) / 60000, 1) as minutes
   from devtel_tools where session_id = 'SESSION'
   group by category order by minutes desc;
   ```

2. Checks run again with nothing changed, last 14 days:

   ```sql
   select kind, count(*) as reruns, round(sum(ms) / 60000, 1) as minutes
   from devtel_reruns where start_ts > now() - interval 14 day
   group by kind order by minutes desc;
   ```

3. Test queue waits by day, last 7 days:

   ```sql
   select date_trunc('day', start_ts) as day, count(*) as waits,
          round(median(cast(attributes['loom.test.wait_ms'] as double)) / 1000, 1) as median_s,
          round(max(cast(attributes['loom.test.wait_ms'] as double)) / 1000, 1) as max_s
   from devtel_spans
   where service = 'tests' and attributes['loom.test.wait_ms'] is not null
     and start_ts > now() - interval 7 day
   group by day order by day;
   ```

4. CI minutes by branch, whole runs that passed, last 14 days:

   ```sql
   select branch, count(*) as runs, round(median(minutes), 1) as median_min,
          round(quantile_cont(minutes, 0.9), 1) as p90_min
   from devtel_ci_runs
   where result = 'success' and not partial and start_ts > now() - interval 14 day
   group by branch having count(*) >= 3 order by runs desc;
   ```

5. Tokens by model, last 14 days:

   ```sql
   select model, count(distinct session_id) as sessions, count(*) as responses,
          round(sum(output_tokens) / 1e6, 2) as output_mtok,
          round(sum(cache_read_tokens) / 1e6, 1) as cache_read_mtok
   from devtel_turns where ts > now() - interval 14 day
   group by model order by output_mtok desc;
   ```

6. The costliest kinds of tool call, last 14 days:

   ```sql
   select tool, category, count(*) as calls,
          round(sum(date_diff('millisecond', start_ts, end_ts)) / 60000, 1) as minutes,
          count(*) filter (where error) as errors
   from devtel_tools where start_ts > now() - interval 14 day
   group by all order by minutes desc limit 10;
   ```

7. The sessions that worked on one pull request (`N` is its number):

   ```sql
   select s.title, s.wall_min, s.tool_calls, s.checking_min, s.commits
   from devtel_sessions s join devtel_prs p using (session_id)
   where p.pr_number = N;
   ```

## Reading the numbers

- **Compare like with like.** Two periods of the same length, the same branch, and runs that passed. A CI median moves when the jobs change, so start `--days` after the change ([CI runs](../../../docs/dev/devtel.md#ci-runs)).
- **Re-runs are partly estimates.** "same tree" is exact; "no change" and "hook after check" are estimates ([Re-runs and loops](../../../docs/dev/devtel.md#re-runs-and-loops)).
- **Say what the data cannot see:** commands typed outside git hooks and agent sessions. The time a CI job waited for a runner is not part of its own time, but it is in the data: `queue_s` in `devtel_ci_jobs`, and it counts in the whole run's minutes.

## Privacy

- Everything stays on the machine. Only `mise run devtel-ci-import` uses the network, to ask GitHub for CI run times, and only when someone runs it.
- Never paste raw transcripts, command lines, session titles, or private paths (home folders, scratch folders, notes folders) into a pull request, an issue, or a committed file. Report numbers and kinds of work. Query results can hold all of these, so read them before you quote them.

## Reports

Follow the devtel dashboard style: key numbers first, then actions, each with what to do, then details for those who want them. Give each number its period and source. No money figures: cost is shown as time and tokens.

## In Claude Code

The SessionStart hook in `.claude/settings.json` sets `KUDELMA_DEVTEL_SESSION` to the session's UUID in every Bash command, so `echo $KUDELMA_DEVTEL_SESSION` in the shell gives the current session's UUID to put in query 1 in place of `SESSION`. Inside DuckDB, `'$KUDELMA_DEVTEL_SESSION'` is only text. To run query 1 for the current session in one step, let the shell fill it in: with `STORE` set as above, `mise exec github:duckdb/duckdb@2.0.1 -- duckdb -readonly "$STORE" -c "select category, count(*) as calls, round(sum(date_diff('millisecond', start_ts, end_ts)) / 60000, 1) as minutes from devtel_tools where session_id = '$KUDELMA_DEVTEL_SESSION' group by category order by minutes desc"`. Other agents are not recorded as sessions yet; their git hooks and checks are.
