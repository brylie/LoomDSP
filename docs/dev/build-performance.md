# Build performance on a shared machine

Many agent sessions build and test Kudelma at once on one Mac, each in its own worktree. This page covers three things: where their time and disk go, what the repository does about it, and what the machine's owner can do. The numbers come from one machine, an M1 Pro with 10 cores and 32 GB of memory, measured on 2026-12-19. Measure again before you rely on them: the load changes from minute to minute.

The test queue and test selection have their own page: [Test runs on a shared machine](test-runs.md).

## What each session does

After this change reaches a worktree (a new worktree, or a merge of `main`), run these two commands once in it:

```sh
mise install
scripts/setup-worktree-target.sh /Volumes/External/Kudelma/targets
```

The first command installs mr-boxington (mbx). The second lets mbx manage the worktree's target, or warns and says why it cannot. Then build as before. `cargo` and every `mise` task run through mbx.

Run the setup once in the main checkout too, because every worktree under `.claude/worktrees/` inherits its Cargo config:

```sh
cd ~/code/Kudelma && scripts/setup-worktree-target.sh /Volumes/External/Kudelma/targets
```

If `~/.cargo/config.toml` sets `target-dir`, remove that line first. Otherwise setup warns and keeps a target of the worktree's own.

## Where a check spends its time

devtel records each step of `mise run check` ([devtel](devtel.md)). 556 checks ran in the week to 2026-12-19. Per check:

| Step | Median | 90th percentile | Total for the week |
|---|---|---|---|
| clippy (through prek) | 19 s | 100 s | 6.5 h |
| Build of the test binaries | 149 s | 502 s | 45 h |
| Wait for the test queue | 0 s | 640 s | 31 h |
| Test run | 191 s | | 33 h |

The build time runs from the end of clippy to the start of the queue wait, so it includes a few seconds of small checks. The build is the largest share. It runs outside the queue, beside the other sessions' builds.

## What builds cost

A clean build of every test binary in a new worktree (`cargo nextest run --workspace --no-run`, `jobs = 5`) took 16 min 41 s. The load average rose from 32 to 193 during it, so this was a slow run. Its `--timings` report shows:

- The workspace's own crates took 76% of the compile time (3102 of 4062 unit seconds). The unit tests of kudelma-app alone took 623 s, of kudelma-ui 396 s, and of kudelma-patch 281 s.
- Dependencies took the other 24%. sccache serves dependencies only. It never caches incremental builds, proc-macro crates or binaries.

So a cache of dependencies alone saves at most a quarter of a clean build. Most of a build is the workspace itself, and before mbx every worktree compiled that for itself.

The linker is already fast: Xcode's ld-prime (`ld -v` gives `ld-27037`).

## The shared compile store (mbx)

[mr-boxington](https://mr-boxington.jdx.dev/) (mbx, MIT) is a compile cache and build scheduler for Cargo. mise turns it on with the rust tool's `mr_boxington` option in `mise.toml`, which needs mise 2026.9.2 or newer (`min_version`). After that, plain `cargo` runs through it:

- **Workspace crates are shared too.** mbx caches each compile by its inputs, in one store for the machine. When another worktree already compiled the same crate from the same sources, mbx restores the result instead of compiling it. On APFS the restore is a clone of the file, which costs no space until one copy changes. This needs the store and the target on the same volume.
- **One machine-wide limit on compilers.** mbx admits each compile against the cores and the memory of the whole machine, across every build.
- **Our wrapper stays.** `scripts/rustc-wrapper.sh` refuses a worktree that borrowed another checkout's config. mbx by default steps aside for an existing wrapper, so `MBX_WRAP_EXISTING_WRAPPER=1` in `mise.toml` makes it run inside ours, and the wrapper hands mbx's compiles straight on. sccache then serves only builds that do not run through mbx, such as a Cargo that mise did not start.
- **Off in CI.** Every CI run starts with an empty store, so mbx could only add work there. `MBX_DISABLE=1` in `.github/workflows/ci.yml` turns it off.

mbx reports each build in one line at its end, and `mbx stats` sums them up.

To build without mbx in a worktree whose target mbx manages, run setup with `KUDELMA_MBX=0` first, so the worktree gets a target of its own on the chosen disk. `MBX_DISABLE=1` alone would make Cargo build into the checkout's `target` folder, on the internal disk, since that config sets no `target-dir`.

## Disk: one place, one budget

`scripts/setup-worktree-target.sh <target-root>` puts mbx's store, and the targets it manages, in a folder named `mbx` beside the target root (`/Volumes/External/Kudelma/mbx` for `/Volumes/External/Kudelma/targets`). The target root is the one setting that says where builds go. To move builds to another disk, run setup with a target root there. Setup writes three mbx settings, each only when it differs. mbx keeps them in its own configuration file, for the whole machine (`mbx settings ls`):

| Setting | Value | Override | What it does |
|---|---|---|---|
| `cache_dir` | `mbx` beside the target root | the target root | Where the store and the managed targets live. |
| `gc.max_total_size` | `300GiB` | `KUDELMA_BUILD_BUDGET` | One budget for the store, the managed targets, and incremental state together. |
| `target.max_age` | `1d` | `KUDELMA_TARGET_MAX_AGE` | A managed target that no build used for a day is emptied. |

The maintainer chose these values on 2026-12-19: 300 GiB of the external drive's 1.8 TB, so the drive keeps room for everything else, and one day, because a target rebuilds from the store in minutes. `gc.min_free_size` keeps mbx's default, 10% of the disk and at most 50 GiB, which is 50 GiB on the external drive.

mbx collects every hour (`gc.interval`), oldest first, and keeps what a running build holds. It does not refuse a build at the budget. It collects back down to the budget afterwards. When a disk has less free space than `gc.min_free_size` (by default 10% of the disk, at most 50 GiB), it also frees space past the budget. `mbx gc --dry-run` shows what a collection would remove.

mbx manages a target only when no Cargo config sets `target-dir`. Cargo reads the config of every folder above the checkout, and the one in Cargo's home (`~/.cargo/config.toml`). If either sets `target-dir`, setup warns, names the file, and keeps a target of the worktree's own as before. `KUDELMA_MBX=0` asks for that on purpose. mbx still caches compiles in that case, but the budget and the idle age do not cover the target.

## Stale targets: what fell through the cracks

Before this change, four things let targets pile up on the drive (79 targets, about 1.08 TB, on 2026-12-19):

1. **A prune removed a target only when its worktree was gone.** Worktrees are kept long after their pull request merges, so their targets stayed. Now a target counts as in use only while the Cargo config of a worktree still names it. When mbx takes a worktree over, the old target is unused, and `--prune` removes it. A merged branch whose worktree still builds into its own target is still in use. Under mbx, the one-day idle age empties it. Without mbx, `--sweep --idle-days N --delete` does.
2. **No automatic job removed whole targets.** The weekly launchd job in [CONTRIBUTING.md](../../CONTRIBUTING.md#build-and-test) runs `--sweep --delete`, which removes stale folders inside live targets but never a whole target. mbx's hourly collection now covers the targets it manages.
3. **Every checkout got a full target of its own,** including checkouts outside `.claude/worktrees/`. Under mbx, each still has a target, but the files in it are clones from the store.
4. **The sweep never emptied a big idle target** unless `--idle-days` was given, and no job gave it.

## The external drive

The targets live on the external drive (`/Volumes/External`, a Samsung T7 2 TB USB SSD on a 10 Gb/s link). Spotlight indexed the build output there. Its index held 26,563 `.rlib` files from the target folders. Over 54 days, `mds` used 31 h of CPU time and `fseventsd` 86 h. While it indexed, writes to the drive slowed to a crawl, and many processes sat in disk wait (state `U`): `mds`, `mds_stores`, the sccache server, `ld`, `dsymutil`, `rustc`, and `cargo`.

Writes with `dd`, before and after Spotlight indexing was turned off for the drive (`sudo mdutil -i off /Volumes/External`):

| Disk | Spotlight | Load average | Written | Speed |
|---|---|---|---|---|
| Internal | | about 60 | 1 GB | 617 MB/s |
| External | on | about 60 | 1 GB | 7.8 MB/s |
| External | on | 16 | 512 MB | 21 MB/s |
| External | off | 121 | 512 MB | 141 MB/s |

With indexing off, the drive writes 18 times faster than before, at a load about twice as high.

## Choosing internal or external

The internal disk has 460 GB, of which about 46 GB was free on 2026-12-19. The worktree folders themselves take only about 4 GB. The build output is the problem.

To build on the internal disk, run setup in every worktree with an internal target root and a budget that fits, for example:

```sh
KUDELMA_BUILD_BUDGET=60GiB scripts/setup-worktree-target.sh ~/Kudelma-build/targets --all
```

The budget must leave room for the operating system and swap. With mbx's default `gc.min_free_size`, mbx starts freeing space when the internal disk has less than about 46 GB free.

## What the repository does

- **mbx shares compiled crates and limits compilers machine-wide** (above).
- **Test selection reads generated files by crate.** A file outside the crates that only some crates read selects those crates and their dependents, not every test ([Test runs](test-runs.md#what-a-file-reaches)).
- **Each build runs with half the cores** (`jobs = 5`).
- **On macOS, dev builds have line tables only, packed into a `.dSYM`,** so incremental rebuilds leave no old object files behind.

## Ideas weighed and left out

- **A compiler limit of our own in the rustc wrapper.** A slot like the test queue's was built and tested, then removed. Sampled every 30 s, 10 to 24 compilers ran at once across 4 to 8 builds, while the load average swung from 24 to 210. The load followed short bursts of many threads in one process (`ld`, and a few `rustc` runs with up to 10 runnable threads each), not the number of compilers. A limit at the core count would almost never have applied. mbx's scheduler weighs memory as well as cores, and it comes with the shared store.
- **`CARGO_INCREMENTAL=0`**, so that sccache could cache the workspace's crates. Every warm rebuild would then compile whole crates again. mbx gives a crate that is being edited its own incremental state and caches the rest.
- **Raising the number of test slots.** The test queue's own measurements show that two runs at once take longer than the same two in turn ([ADR-0050](../adr/0050-a-machine-wide-queue-for-test-runs.md)).

## Measuring again

- `mbx stats` shows hits, misses, and the compiler time avoided. `mbx doctor` checks that the store can clone into the targets.
- `mise run devtel-report` shows test runs by selection and the queue waits.
- `cargo nextest run --workspace --no-run --timings` writes a report of each crate's compile time to the target folder.
- `iostat -d -w 2 disk4` and `ps -axo stat,comm | awk '$1 ~ /U/'` show the drive's traffic and what waits for it.
