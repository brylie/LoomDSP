# Sampling Specification

How a player cuts a recording into slices and plays one slice at a time.

- **Kind:** living specification.
- **Status:** Slice Map: Agreed with the navigator on Brylie's answers of 2026-12-13, and built as a test module (rule 8). Its help page waits with the reader's for the rights of each audio file.
- **Decisions behind it:** [ADR-0069](../adr/0069-a-buffer-reader-owns-its-audio.md) (a reader owns its audio), [ADR-0081](../adr/0081-a-module-does-its-job-once.md) (one job per module), [ADR-0043](../adr/0043-unpatched-means-normalled.md) (unpatched means normalled), [ADR-0014](../adr/0014-modulation-without-cables.md) (modulation without cables).
- **Use case and requirements:** FR-LIB-15 (a sampler). Catalogue entry MT-SAMPLE-04, [Slice map](../product/module-catalogue/samples-buffers-and-loops.md).
- **Builds on:** [Buffer Reader](buffer-reader.md) (its Start and End markers, rules 4 to 6, and its fades, rule 12), [Modulation](modulation.md) (assignments run per sample, rule 6, and in graph order, rule 8).
- **Background:** [Playing recorded audio](../learn/playing-recorded-audio.md).
- **Prior art:** samplers split a recording into equal slices and play one slice per key or per step. We take that idea, not any product's design, names, or panel.
- **Issues:** [#1001](https://github.com/brylie/LoomDSP/issues/1001) (Slice Map).
- **Code:** `SLICES` in [`crates/kudelma-modules/src/sample/slices.rs`](../../crates/kudelma-modules/src/sample/slices.rs), registered with the test modules. Its tests are in `src/sample/slices/tests.rs` and `crates/kudelma-modules/tests/slice_map.rs`; the shared walks reach it through `WAITING` in `tests/common/mod.rs`.

## Goal

> I load a short street recording into a Buffer Reader and cut it into 8 slices. On each step of a clock, a Random module picks a slice and the reader plays it from its start. The recording turns into a rhythm I did not plan.

## Slice Map

`core.math.slices` ("Slice Map", MT-SAMPLE-04). Turns a choice of slice into the start and the end of that slice, as shares of a recording. Assigned to a Buffer Reader's Start and End, it makes the reader play only that slice.

| | Name | Label | Signal | With no cable | What it does |
|---|---|---|---|---|---|
| Input | `slice` | Slice | modulation, 0 to 1 | 0 | Which slice, as a share: 0 is the first, and each slice takes an equal part of the range. |
| Output | `start` | Start | modulation, 0 to 1 | | Where the slice starts, as a share of the recording. |
| Output | `end` | End | modulation, 0 to 1 | | Where the slice ends, as a share of the recording. |

| Parameter | Label | Range | Default | What it does |
|---|---|---|---|---|
| `count` | Slices | whole number, 1 to 64 | 8 | How many equal slices the recording has. |

**Panel.** 11 by 2 grid units: a number for `count`, and a readout of the slice chosen now, "3 of 8". **Display values:** `slice`, the slice number counted from 1, and `slices` ("Slices in use"), the count the last frame used, so a modulated count moves the readout with the outputs. **Category:** Math, as it turns a value into two values and makes no sound. **Channels:** `slice` is per channel, so each voice of a polyphonic cable chooses its own slice.

### Rules

1. **The slice is a share, read as Step Select reads a phase.** The slice number is $k = \lfloor s \cdot n \rfloor$, where $s$ is `slice` clamped to 0 to 1 and $n$ is `count`. The product is in `f64`, so a share just below a slice's edge does not round up to it. A share of exactly 1 is the last slice, $k = n - 1$. *Why a share:* the Counter's phase, Phase Split's part number, and a Random value in a 0 to 1 range are all shares from 0 to 1, so any of them picks a slice with no scaling. *Why clamp, not wrap:* `slice` is a value, not a phase, and a knob turned fully up should give the last slice, not the first.
2. **The outputs are the slice's edges.** `start` is $k / n$ and `end` is $(k + 1) / n$. The last slice ends at exactly 1.
3. **A bad input holds the slice.** A `slice` that is not a number, or is infinite, keeps the last slice. A held slice past the last, after `count` is turned down, is the last slice. *Why:* the outputs must always name a slice that exists.
4. **No smoothing.** The outputs change on the sample the input changes. The Buffer Reader handles the move: a marker that moves by more than 10 ms of the recording jumps, with a 5 ms fade from the old read ([buffer reader](buffer-reader.md) rules 4 and 12). *Why:* the reader already owns the rules that keep a marker move free of clicks, and a second smoother here would only blur the slice edges.
5. **The output is the same at every block size.** The only state is the held slice of rule 3, so the module gives the same output whether it runs one frame or many at a time.
6. **One job.** A Slice Map makes one pair of edges. A player who needs two slice choices places two Slice Maps ([ADR-0081](../adr/0081-a-module-does-its-job-once.md) rule 1).
7. **Equal slices only.** Every slice has the same length. Slice points stored with a recording need a Buffer that readers share, which this spec does not cover (Out of scope).
8. **Offered with the reader.** The Slice Map holds no audio, but its only partner is the Buffer Reader, which players can add only once each audio file states its rights ([buffer reader](buffer-reader.md) rule 18). Until then the Slice Map is registered with the test modules too. *Why:* a module in the library that no shipped module can use would only confuse a player.

### Using it with a Buffer Reader

Assign the Slice Map's `start` to the reader's Start and its `end` to the reader's End, each at depth 100 %, with both knobs at 0. A trigger into the reader's `trigger` starts the slice from its start. A slice change and a trigger on the same sample work together: the assignment runs before the reader (modulation rule 8), so the trigger restarts the read inside the new slice. A slice change while a slice plays fades as any marker jump does.

## Acceptance criteria

- [x] For `slice` values across 0 to 1 and each `count` from 1 to 64, `start` and `end` are $k / n$ and $(k + 1) / n$, with $k$ as rule 1 says, at block sizes 1, 77, and 512, checked by the module test harness against a reference render.
- [x] A `slice` of exactly 1 gives the last slice, one below 0 gives the first, and NaN or infinity holds the slice before it (rule 3).
- [x] With a Buffer Reader from the test modules, a recording that is a ramp, and the assignments of "Using it with a Buffer Reader", a trigger plays exactly the samples of slice $k$.
- [x] Never allocates in `process`.
- [x] The module has a module sheet and its catalogue status.
- [ ] The module has a help page from `kudelma modules --markdown`. Waits for the rights of each audio file, with the reader's.

## Out of scope

- Slice points stored with a recording, set by the player or found by onset detection. They need a Buffer that readers share.
- Recording into a buffer, a shared Buffer, and the Buffer Writer ([#311](https://github.com/brylie/LoomDSP/issues/311)).
- The Recorder ([#1001](https://github.com/brylie/LoomDSP/issues/1001)).
- The Zone Map, Grain Engine, Time Stretch, File Streamer, and the Sampler abstraction ([#1007](https://github.com/brylie/LoomDSP/issues/1007)).
