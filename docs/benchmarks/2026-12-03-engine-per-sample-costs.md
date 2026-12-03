# Per-Sample Costs: Parameter Mapping, Finite Holds, and State Keys

- **Date:** 2026-12-03
- **Machine:** Apple M1 Pro (10 cores), macOS 27.0.1. No build ran during the timing; the load average was 1.4 to 3.0.
- **Build:** release, Rust 1.100.0
- **Settings:** 48 kHz, 128-frame blocks. The real-time budget is **20,833 ns per sample**.
- **Issues:** [#387](https://github.com/brylie/LoomDSP/issues/387), [#634](https://github.com/brylie/LoomDSP/issues/634), [#452](https://github.com/brylie/LoomDSP/issues/452)

## Questions

1. How much does a cheaper logarithmic mapping save on a modulated parameter, and is an assigned filter cutoff now close to a cabled one (#387)?
2. What does holding an overflow at the largest finite value cost (#634, [ADR-0037](../adr/0037-finite-inputs-hold-at-the-largest-finite-value.md))?
3. Do the typed state keys change the cost of a mono chain (#452)?

## Method

The cases are in `crates/loom-modules/benches/engine.rs`. `LOOM_BENCH_BLOCKS=N` plays one case for N blocks after a warm-up and prints the mean time per sample:

```sh
cargo bench -p loom-modules --bench engine --no-run
LOOM_BENCH_BLOCKS=100000 PATH_OF_THE_BENCH_BINARY modulation/svf_cutoff/assigned
```

Each pair of binaries was built before the timing. A case ran in the order A, B, B, A five times, which gives 10 pairs, each run about 0.4 s long. The tables give medians. A first run of each binary was thrown away.

Instructions retired per sample (`/usr/bin/time -l`, a run of 4,000 blocks less one of 2,000) are supporting evidence, because load does not change them.

The finite cases are chains of 50 modules, whose other inputs are cabled to a constant, so every hold runs.

## Parameter mapping (#387)

Before is fe46f3f2, after is c3624e09, with the same bench file.

| Case | Before (ns) | After (ns) | Change | Instructions per sample |
|---|---:|---:|---:|---:|
| svf_cutoff / still | 34.14 | 34.15 | 0.0% | +1 |
| svf_cutoff / cable | 34.99 | 35.02 | +0.1% | +1 |
| svf_cutoff / assigned | 48.93 | 46.30 | -5.4% | -61 |
| assignments / 1 | 45.16 | 42.49 | -5.9% | -55 |
| assignments / 4 | 62.11 | 58.64 | -5.6% | -62 |
| assignments / 16 | 134.50 | 124.80 | -7.2% | -57 |
| mixer_level / still | 33.84 | 33.84 | 0.0% | 0 |
| mixer_level / assigned | 44.05 | 40.83 | -7.3% | -58 |
| mixer_level / gliding | 45.00 | 42.09 | -6.5% | -55 |
| delay_time / still | 37.28 | 33.55 | -10.0% | -32 |
| delay_time / assigned | 42.41 | 37.39 | -11.8% | -94 |
| delay_time / gliding | 42.79 | 38.41 | -10.2% | -87 |
| patch / modulation.ron | 94.52 | 92.22 | -2.4% | -55 |
| patch / polysynth-large.ron | 3,761.5 | 3,704.7 | -1.5% | -573 |

The timed `delay_time` and `polysynth-large.ron` rows are from before the next change. It was made after the quiet window closed, so it has instruction counts only.

### A Delay or All-pass at rest (after the timing)

A Delay and an All-pass at rest now play the knob's exact time, so they no longer work out the mapping for each sample. Before is c3624e09. Each count is the median of three runs, and a change is the difference of the two medians. Other work ran meanwhile (load 12 to 15). The runs of one `delay_time` case differ by less than 2 per sample.

| Case | Before (instructions per sample) | After | Change |
|---|---:|---:|---:|
| delay_time / still | 549 | 481 | -68 (-12%) |
| delay_time / assigned | 694 | 626 | -68 (-10%) |
| delay_time / gliding | 708 | 709 | +1 (0%) |
| patch / polysynth-large.ron | 56,763 | 55,805 | -958 (-1.7%) |

### What is left

**The target is missed.** An assigned cutoff costs 11.3 ns per sample more than a cabled one. It was 13.9 ns, and the target was 5 ns. About 4 ns of that is the fill itself, with its own `exp2`: that is what an assigned Delay cost over a still one, when both also worked out one mapping of their own. The change above takes the same 68 instructions from both, so the fill did not change. The other 7 ns is an estimate (11.3 - 4), not a measurement. It is most likely the filter's `log2` back to pitch. Skipping that needs a parameter that a module reads as a pitch, and would save at most 0.03% of the budget for each modulated cutoff.

## Holding a finite result (#634)

"No hold" is c3624e09 with `hold_finite` returning its input. The old pair is ad9a8575 and ea759cdd, the commit that added the holds.

| Case | No hold (ns) | Hold (ns) | Change | Instructions per sample | Old: before (ns) | Old: after (ns) |
|---|---:|---:|---:|---:|---:|---:|
| finite / add | 156.0 | 187.8 | +20% | +851 (+93%) | 153.4 | 182.8 |
| finite / multiply | 155.9 | 177.4 | +14% | +850 (+93%) | 168.5 | 186.3 |
| finite / mixer | 270.1 | 613.1 | +127% | +4,001 (+73%) | 278.2 | 626.3 |
| patch / polysynth-large.ron | 3,550.0 | 3,698.7 | +4.2% | +4,545 (+8.7%) | | |

A hold costs about 0.4 to 0.6 ns for each Add or Multiply, and about 6.9 ns for each Mixer with four inputs. In `polysynth-large.ron` all the holds together cost 148.7 ns per sample, 0.71% of the budget. The old pair's first run landed in two speed groups; the table has the rerun, and the gaps were the same.

**Decision: the holds stay as they are.** The rule was to change the code only if holding costs more than 10% of a module's time **and** more than 1% of the budget in `polysynth-large.ron`. All three modules pass the first limit. The second is not reached. The Mixer is where to start if a larger patch crosses it.

## State keys (#452)

Before is e7b6f406, after is c840fa21, with the same bench file.

| Case | Before (ns) | After (ns) | Change | Instructions per sample |
|---|---:|---:|---:|---:|
| feedback / add / chain / 1 | 19.61 | 19.65 | +0.2% | -1 |
| feedback / add / chain / 10 | 49.64 | 49.50 | -0.3% | 0 |
| feedback / add / chain / 50 | 181.87 | 182.04 | +0.1% | 0 |
| patch / modulation.ron | 93.99 | 93.99 | 0.0% | -1 |
| patch / polysynth-large.ron | 3,758.3 | 3,757.9 | 0.0% | +17 (0.03%) |

No difference beyond the noise. The keys are compared only at a schedule swap.
