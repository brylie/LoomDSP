# Telemetry Specification

How meter and scope data travels from the audio thread to the UI.

- **Kind:** living specification. It changes as the views that use it are built.
- **Decision behind it:** [ADR-0001](../adr/0001-lock-free-control-audio-boundary.md) (lock-free boundary between control and audio threads).
- **Requirements:** FR-VIS-04, NFR-RT-01, NFR-RT-07. It serves FR-VIS-01 (live values on ports) and FR-VIS-02 (scope on any cable).
- **Issues:** [#6](https://github.com/brylie/LoomDSP/issues/6), [#619](https://github.com/brylie/LoomDSP/issues/619) (the monitor drains early when its watch list changes), [#637](https://github.com/brylie/LoomDSP/issues/637) (non-finite samples, clip news by meter), [#730](https://github.com/brylie/LoomDSP/issues/730) (the scope's wake rule and drawn size).
- **Code:** `crates/loom-core/src/telemetry.rs`, `Engine::send_telemetry` in `engine.rs`, probes in `compile/build.rs`. App side: `crates/loom-app/src/live.rs` (probes and levels) and `monitor.rs` (the telemetry thread).

## How it works

```mermaid
flowchart LR
    ui[UI] -- "add_probe(target, kind)<br/>commit()" --> controller[Controller]
    controller -- "schedule with probe list" --> engine[Engine]
    engine -- "MeterReading queue" --> telemetry[Telemetry]
    engine -- "ScopeChunk queue" --> telemetry
    telemetry -- "meters(), scope()" --> ui
```

1. **Probe.** The UI calls `Controller::add_probe(target, kind)` and gets a `ProbeId`. The target is a `ProbeTarget`: an output port (an `OutputRef` converts into one), or the transport's bar or beat phase. The kind is `Meter`, `Scope`, or `MeterAndScope`.
2. **Compile.** The next `Controller::commit` compiles the probe list into the schedule. Each probe becomes a pointer to the output port's buffer.
3. **Measure.** After each internal block (at most `max_block` frames), the engine reads every probed buffer. For a meter it pushes one `MeterReading` with the peak and RMS of the block, including a separate right-channel measurement for stereo. The reading also carries `last`, the block's last sample, signed, voice 1 or the left side, so a face can place a dot or a hand with no scope probe ([module faces](module-faces.md#a-face-as-a-panel-widget)); and a probe may name the transport's bar-phase or beat-phase buffer, which the engine fills for the inputs whose normal it is, instead of an output, so a face shows the bar phase an unpatched phase input reads. `Controller::add_probe` takes a `ProbeTarget`: an output (an `OutputRef` converts into one), `BarPhase`, or `BeatPhase`. While a probe names a phase, the compiler keeps its buffer (`Inputs::keep_probed`), so the engine fills it as it does for an input, and the probe reads exactly what an unpatched input reads. The new reading is one sample copied into the message the engine already sends, so a face costs the queue no more than a meter, and nothing allocates (`tests/transport_no_alloc.rs`); probes never change the sound (`probes_leave_the_output_bit_identical`). The app asks for the bar phase's probe while a phase ring on screen reads it, and for the beat phase's only while motion is reduced and a ring the transport drives is on screen, to step that ring once per beat ([module faces](module-faces.md#the-phase-ring-as-built)). A probe's last sample moving by 1/1024 counts as a change the telemetry thread sends, so a moving dot or hand reaches the app though its level holds. Implemented with [#947](https://github.com/brylie/LoomDSP/issues/947). For a scope it copies mono samples, or the mean of the stereo sides, into `ScopeChunk`s of 64 samples (`SCOPE_CHUNK`) and pushes them.
4. **Read.** The control thread drains the queues through the `Telemetry` handle that `create_engine` returns. `meters()` and `scope()` take every waiting message, oldest first.

Every message carries the probe ID and an engine frame number (frames since the engine started). A gap between two scope chunks of the same probe means chunks were dropped.

## Rules

1. **The audio thread never waits for the UI.** All queues are bounded `rtrb` queues of fixed-size `Copy` messages, allocated when the engine is created. *Why:* NFR-RT-01. A push into a full queue fails at once instead of blocking.
2. **Full queue: drop the newest telemetry.** The engine counts drops in `EngineStats::dropped_meters`, `EngineStats::dropped_scope`, and `EngineStats::dropped_pairs`. *Why:* NFR-RT-07. Visual data can be lost safely. Edits travel on a different queue and are never dropped.
3. **Meters and scopes have separate queues.** *Why:* scopes send about 750 chunks per second per probe at 48 kHz. If they shared a queue with meters, a busy scope could starve every meter.
4. **Probes take effect at commit, like structural edits.** *Why:* a probe needs a pointer into the schedule's buffers, and only the compiler knows them. Recompiling is cheap, and module state survives the swap.
5. **Probes are view state.** They live in the `Controller`, not in the `Graph`, and are not saved in patches. Removing a module removes its probes. *Why:* what the UI is looking at is not part of the sound.
6. **Probes never change the sound.** The engine only reads the buffers after the block has run. *Why:* opening a scope must not change what the user hears (NFR-SND-02). A test checks that output with probes is bit-identical to output without.
7. **Telemetry is per internal block.** A host buffer of 1024 frames with `max_block` 128 gives eight meter readings per probe. *Why:* the block is the smallest unit the engine runs, so readings arrive at a steady rate whatever the host buffer size.

## Why queues and not triple buffers for scopes

ADR-0001 suggests triple buffering for large telemetry. A triple buffer shows only the latest snapshot. A scope needs every sample in order, so it can find a trigger point and draw a stable wave, and so the UI can see when samples were lost. A queue of fixed-size chunks does both. Triple buffering stays the better fit for data where only the latest value matters. A spectrum (FR-VIS-03) does not use one: its FFT needs every sample too, so it reads the same scope chunks, on the telemetry thread.

## Sizes

| Setting | Default | Holds |
|---|---|---|
| `EngineConfig::meter_capacity` | 1024 readings | About 2.7 s of one meter at 48 kHz with 128-frame blocks |
| `EngineConfig::scope_capacity` | 1024 chunks | About 1.4 s of one scope at 48 kHz, about 280 KB |
| `EngineConfig::pair_capacity` | 1024 chunks | About 0.7 s of one pair at 48 kHz, about 280 KB |

Drain the queues once per UI frame. At 60 frames per second, one scope fills about 13 chunks per frame, so the defaults leave plenty of room for several probes.

## In the desktop app

The app hands the `Telemetry` handle from `create_engine` to a telemetry thread (`crates/loom-app/src/monitor.rs`). The thread drains the queues every 33 ms, or every 16 ms while a scope, a spectrum, or an XY scope is on screen, so they never fill. It also drains early when the UI changes what it watches (Implemented, [#619](https://github.com/brylie/LoomDSP/issues/619)): it waits on the watch list for up to its interval, so a clip reset, a change to a scope's settings, or a zoom that changes a scope's drawn size wakes it at once ([panels](panels.md#redraw-68), the light watcher's wait). It sends the UI a message only when a meter level visibly changes. A scope's trace is sent only when its line moved by more than half a pixel at the size the UI says it is drawn, which the UI sends in the scope's `ScopeWant` (Implemented, [#730](https://github.com/brylie/LoomDSP/issues/730); [panels](panels.md#drawing-the-scope-trace), Redraw). Until the UI knows that size, any change is sent. Clip news goes by meter, not by probe, so two meters on one output keep their own (Implemented, [#637](https://github.com/brylie/LoomDSP/issues/637); [panels](panels.md#meter-widget)). *Why a thread:* every message to the app wakes the UI and runs an update ([architecture](../dev/architecture.md#live-data-from-the-engine)), so draining on a UI timer would wake it even when every meter is silent. `crates/loom-app/src/live.rs` holds the parts:

- **`Live::sync`** runs before every `Controller::commit` and whenever the meters on screen change. It keeps a `Meter` probe on the output of every meter widget on screen ([panels](panels.md#level-meters-and-audio-load-m1)), and forgets probes of removed modules. With signal activity on, every output with a cable gets one too; activity is off.
- **`Levels`**, on the telemetry thread, turns readings into levels from 0 to 1: -60 dB and below is 0, 0 dB (1.0, or 10 V) and above is 1. The peak is the highest since the last drain. The RMS is taken over every frame since the last drain, weighted by block length, because a block can be shorter than one cycle of the signal. Both rise at once and fall by 1.0 per second, using the time since the last drain, so the drain rate does not change them. The peak is never below the RMS.
- **`ScopeTrace`** turns the chunks of one scope probe into a stable trace:
  1. It keeps one second of samples. If the frame stamps show a gap, it clears the history first. *Why:* drawing across lost samples would show a step that is not in the signal.
  2. It finds the latest edge of the chosen slope, rising by default, that still has a full window after it. The trigger level is halfway between the lowest and highest sample in the history, so signals with an offset, such as envelopes and pitch, trigger too. An edge counts only if the signal was on the far side of the level by a tenth of its swing before it, so noise on a slow edge cannot trigger twice. A flat signal falls back to the latest samples ("free run"). A scope module with Auto off sets a fixed level instead, and the trace runs free when nothing crosses it ([panels](panels.md#trigger)).
  3. It finds the crossing to a fraction of a sample (`offset`). *Why:* a period is rarely a whole number of samples. Drawing shifted by the fraction keeps the wave still instead of jittering by up to one sample per frame.
  4. It picks a vertical range from 0.01, 0.02, 0.05, ... 10. The range grows at once and shrinks only when the trace uses less than 40% of it, so it does not flicker.
  5. It leaves a NaN sample out of the drawn trace, and pins an infinite one to the frame's edge (Implemented, [#637](https://github.com/brylie/LoomDSP/issues/637); [panels](panels.md#drawing-the-scope-trace), Values that are not finite). The trigger search and the range already ignore a NaN. A trigger whose sub-sample fraction is not finite counts as none, and the trace runs free, so every point it draws has a finite x and y. A triggered trace takes `window + 2` samples, so its line reaches past both edges of the frame (Implemented, #730).

- **`LevelHistory`** (`crates/loom-app/src/history.rs`) files a meter probe's readings into columns by their frame stamps, for a level history on screen ([panel widgets](panel-widgets.md#level-history)).

- **`SpectrumAnalyser`** (`crates/loom-app/src/spectrum.rs`) runs the FFT on the chunks of one scope probe, for a spectrum on screen ([panel widgets](panel-widgets.md#spectrum)). A scope and a spectrum on one output share a probe, so their results travel apart in the `Update`.

- **`XyTrace`** (`crates/loom-app/src/xy.rs`) keeps the last pairs of one paired probe and turns them into the points an XY scope draws ([panel widgets](panel-widgets.md#xy-scope)).

The planned direction for displays: signal displays are modules in the grid, not views laid over the canvas (ADR-0011, everything is a module). A scope module saves with the patch, sits next to the signal it shows, travels inside sub-patches, and can go on a front panel. It animates only while its tile is visible and large enough to read.

Module display values, such as the brightness of a light, do not use these queues. Only the latest value matters for them, so they use a latest-value table instead ([panels](panels.md#display-values-69)).

## Paired probes

**Status:** Implemented ([#280](https://github.com/brylie/LoomDSP/issues/280)).

The XY scope ([panel widgets](panel-widgets.md#xy-scope)) draws one signal against another. Two scope probes cannot do this: each queue drops chunks on its own when full, so a sample of `x` could be paired with a sample of `y` from another block, and the trace would show shapes that are not in the signal.

- **Probe.** `Controller::add_probe_pair(x_output, y_output, y_input)` returns a `ProbeId`. It is one probe in the schedule with a left and an optional right buffer pointer for each side, so four pointers at most. `y_input` is the input that feeds `y_output`, or `None`: with no cable in it and a stereo `x_output`, the pair reads the left side of `x_output` as `x` and its right side as `y`.
- **Stereo.** Otherwise a stereo output reads as the mean of its sides, as a scope does ([stereo](stereo.md), rule 22).
- **Roots.** A pair keeps its modules scheduled, as any probe does, so a module with no path to the output still sends pairs.
- **Chunk.** After each internal block, the engine copies the block into `PairChunk`s: up to 32 frames each, `x` and `y` interleaved (64 values), with the probe ID and the frame number of the first frame, like `ScopeChunk`. Both values of a frame always come from the same block, the same chunk, and the same push. *Why 32 frames:* the same byte size as a 64-sample scope chunk.
- **Queue.** A third bounded queue, `pair_capacity` (default 1024 chunks, about 0.7 s of one pair at 48 kHz). Full queue: drop the newest chunk and count it in `EngineStats::dropped_pairs` (rule 2). *Why separate:* rule 3.
- **Read.** `Telemetry::pairs()` takes every waiting chunk, oldest first. A gap in frame numbers means chunks were dropped; the UI clears its history, as `ScopeTrace` does.
- **Feedback loops.** A pair inside a loop sees every frame, like a scope, because loop modules run one frame at a time and the copy happens after the block.
- **Both ports must exist.** The controller refuses an output the graph does not have. If `x_output` and `y_output` are the same port, the trace is a diagonal line. A sub-patch's outputs follow the same rule when sub-patches come.
- No sound change (rule 6); a test checks bit-identical output with and without a pair. The `no_alloc` test covers adding and removing a pair.
- App side: `XyTrace` keeps 0.1 s of pairs, the longest `time`, and draws the last `time` seconds. It draws at most 2048 points, keeping every Nth pair when there are more ([XY scope](panel-widgets.md#xy-scope)).

## Tests

- `crates/loom-modules/tests/engine.rs` (and, for paired probes, a test that every `PairChunk` frame has the `x` and `y` of the same engine frame, with the queue both drained and full): the scope reproduces the probed signal sample for sample, meters match each block, probes inside feedback loops see every sample, full queues drop telemetry but not audio, and removed probes stop sending.
- `crates/loom-modules/tests/no_alloc.rs`: every output probed while the graph is edited, with queues both drained and full.
- `crates/loom-app/src/live.rs`: no probes until something asks; meters on screen get probes and lose them off screen; RMS over every frame since the last drain; silent probes are forgotten; telemetry from a running engine reaches meter levels and a triggered trace; probes follow removed modules and the activity switch. Trigger: rising edges, the same phase across frames with a period that is not a whole number of samples, signals with an offset, noise on the edge, flat signals. Gaps clear the history. Range steps.

## Open points

- The app draws meters (the level meter module and meter widgets), scopes (FR-VIS-02, [panels](panels.md#drawing-the-scope-trace)), and steady signal activity on ports (FR-VIS-01, [panels](panels.md#signal-activity-on-ports)). The telemetry thread keeps a `ScopeTrace` per scope on screen and drains every 16 ms while one is shown. Meters must not brighten cables: pulsing cables are tiring and hide the hover focus in large patches.
- Probes on one port are independent in the engine's API: two probes on the same port each send its data. The desktop app keeps one probe of each kind per output (`Live`), so two views of one output, such as two meters, share its readings, and the telemetry thread sorts out what each view needs. Clip news is kept per meter for this reason (Implemented, [#637](https://github.com/brylie/LoomDSP/issues/637); [panels](panels.md#meter-widget)).
