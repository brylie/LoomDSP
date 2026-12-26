# Telemetry Specification

How meter and scope data travels from the audio thread to the UI.

- **Kind:** living specification. It changes as the views that use it are built.
- **Decision behind it:** [ADR-0001](../adr/0001-lock-free-control-audio-boundary.md) (lock-free boundary between control and audio threads).
- **Requirements:** FR-VIS-04, NFR-RT-01, NFR-RT-07. It serves FR-VIS-01 (live values on ports) and FR-VIS-02 (scope on any cable).
- **Issues:** [#6](https://github.com/brylie/LoomDSP/issues/6), [#619](https://github.com/brylie/LoomDSP/issues/619) (the monitor drains early when its watch list changes), [#637](https://github.com/brylie/LoomDSP/issues/637) (non-finite samples, clip news by meter), [#730](https://github.com/brylie/LoomDSP/issues/730) (the scope's wake rule and drawn size).
- **Code:** `crates/kudelma-core/src/telemetry.rs`, `crates/kudelma-core/src/state_probe.rs`, `Engine::send_telemetry` and `Engine::send_states` in `engine.rs`, probes in `compile/build.rs`. App side: `crates/kudelma-app/src/live.rs` (probes and levels) and `monitor.rs` (the telemetry thread).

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
2. **Compile.** The next `Controller::commit` compiles the probe list into the schedule. Each probe becomes a pointer to the output port's buffer, or the transport phase's buffer.
3. **Measure.** After each internal block (at most `max_block` frames), the engine reads every probed buffer.
   - **A meter** gets one `MeterReading` with the peak and RMS of the block, including a separate right-channel measurement for stereo. The reading also carries `last`, the block's last sample, signed, voice 1 or the left side, so a face can place a dot or a hand with no scope probe ([module faces](module-faces.md#a-face-as-a-panel-widget)). It is one sample copied into the message the engine already sends, so a face costs the queue no more than a meter, and nothing allocates (`tests/transport_no_alloc.rs`); probes never change the sound (`probes_leave_the_output_bit_identical`). The telemetry thread counts a move of 1/1024 in `last` as a change only for a probe a face reads (`WatchList::lasts`), so a moving dot or hand reaches the app though its level holds, and a plain meter on a steady tone sends nothing.
   - **A transport phase** (`BarPhase` or `BeatPhase`) names the buffer the engine fills for the inputs whose normal it is. While a probe names one, the compiler keeps that buffer (`Inputs::keep_probed`), so the probe reads exactly what an unpatched input reads. The app asks for the bar phase's probe while a phase ring on screen reads it, and for the beat phase's only while motion is reduced and a ring the transport drives is on screen, to step that ring once per beat ([module faces](module-faces.md#the-phase-ring-as-built)).
   - **A scope** gets mono samples, or the mean of the stereo sides, in `ScopeChunk`s of 64 samples (`SCOPE_CHUNK`).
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

The app hands the `Telemetry` handle from `create_engine` to a telemetry thread (`crates/kudelma-app/src/monitor.rs`). The thread also works out the image behind Escape-Time Fractal's face, for at most about 4 ms between two reads ([The shape form](module-faces.md#the-shape-form)). The thread drains the queues every 33 ms, or every 16 ms while a scope, a spectrum, or an XY scope is on screen, so they never fill. It also drains early when the UI changes what it watches (Implemented, [#619](https://github.com/brylie/LoomDSP/issues/619)): it waits on the watch list for up to its interval, so a clip reset, a change to a scope's settings, or a zoom that changes a scope's drawn size wakes it at once ([panels](panels.md#redraw-68), the light watcher's wait). It sends the UI a message only when a meter level visibly changes. A scope's trace is sent only when its line moved by more than half a pixel at the size the UI says it is drawn, which the UI sends in the scope's `ScopeWant` (Implemented, [#730](https://github.com/brylie/LoomDSP/issues/730); [panels](panels.md#drawing-the-scope-trace), Redraw). Until the UI knows that size, any change is sent. Clip news goes by meter, not by probe, so two meters on one output keep their own (Implemented, [#637](https://github.com/brylie/LoomDSP/issues/637); [panels](panels.md#meter-widget)). *Why a thread:* every message to the app wakes the UI and runs an update ([architecture](../dev/architecture.md#live-data-from-the-engine)), so draining on a UI timer would wake it even when every meter is silent. `crates/kudelma-app/src/live.rs` holds the parts:

- **`Live::sync`** runs before every `Controller::commit` and whenever the meters on screen change. It keeps a `Meter` probe on the output of every meter widget on screen ([panels](panels.md#level-meters-and-audio-load-m1)), and forgets probes of removed modules. With signal activity on, every output with a cable gets one too; activity is off.
- **`Levels`**, on the telemetry thread, turns readings into levels from 0 to 1: -60 dB and below is 0, 0 dB (1.0, or 10 V) and above is 1. The peak is the highest since the last drain. The RMS is taken over every frame since the last drain, weighted by block length, because a block can be shorter than one cycle of the signal. Both rise at once and fall by 1.0 per second, using the time since the last drain, so the drain rate does not change them. The peak is never below the RMS.
- **`ScopeTrace`** turns the chunks of one scope probe into a stable trace:
  1. It keeps one second of samples. If the frame stamps show a gap, it clears the history first. *Why:* drawing across lost samples would show a step that is not in the signal.
  2. It finds the latest edge of the chosen slope, rising by default, that still has a full window after it. The trigger level is halfway between the lowest and highest sample in the history, so signals with an offset, such as envelopes and pitch, trigger too. An edge counts only if the signal was on the far side of the level by a tenth of its swing before it, so noise on a slow edge cannot trigger twice. A flat signal falls back to the latest samples ("free run"). A scope module with Auto off sets a fixed level instead, and the trace runs free when nothing crosses it ([panels](panels.md#trigger)).
  3. It finds the crossing to a fraction of a sample (`offset`). *Why:* a period is rarely a whole number of samples. Drawing shifted by the fraction keeps the wave still instead of jittering by up to one sample per frame.
  4. It picks a vertical range from 0.01, 0.02, 0.05, ... 10. The range grows at once and shrinks only when the trace uses less than 40% of it, so it does not flicker.
  5. It leaves a NaN sample out of the drawn trace, and pins an infinite one to the frame's edge (Implemented, [#637](https://github.com/brylie/LoomDSP/issues/637); [panels](panels.md#drawing-the-scope-trace), Values that are not finite). The trigger search and the range already ignore a NaN. A trigger whose sub-sample fraction is not finite counts as none, and the trace runs free, so every point it draws has a finite x and y. A triggered trace takes `window + 2` samples, so its line reaches past both edges of the frame (Implemented, #730).

- **`LevelHistory`** (`crates/kudelma-app/src/history.rs`) files a meter probe's readings into columns by their frame stamps, for a level history on screen ([panel widgets](panel-widgets.md#level-history)).

- **`SpectrumAnalyser`** (`crates/kudelma-app/src/spectrum.rs`) runs the FFT on the chunks of one scope probe, for a spectrum on screen ([panel widgets](panel-widgets.md#spectrum)). A scope and a spectrum on one output share a probe, so their results travel apart in the `Update`.

- **`XyTrace`** (`crates/kudelma-app/src/xy.rs`) keeps the last pairs of one paired probe and turns them into the points an XY scope draws ([panel widgets](panel-widgets.md#xy-scope)).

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
- **What a chunk holds.** `PairChunk::kind` is `PairKind::Ports` for a paired probe, or `PairKind::State { first }` for a [state probe](#state-probes). A reader matches on it, so it never takes a point number for a frame.

## State probes

**Status:** Implemented (2026-12-14), for the [Chaotic source](oscillators.md#chaotic-source)'s scope. Code: `crates/kudelma-core/src/state_probe.rs`, `Engine::send_states`.

An XY scope of a module's own state draws the system itself, not its outputs. The outputs of a sound source are shaped for the ear: band limited, with the mean taken off. Those shapes are not in the system, so a scope of the outputs shows a picture that is not the system's: a map's points joined by the band limit's in-between samples, or a held value sliding toward zero.

- **The module.** `Module::state_points(&mut self, sink: &mut StateSink)` gives the points of its state made since the last call, oldest first. It does nothing by default. A map gives one point per step, a flow one per integration step or one per frame. The points are the system's values, before anything that shapes the sound.
- **The buffer.** The module owns it: a `StateRing<N>`, a fixed ring sized when the module is made, so nothing allocates on the audio thread. The module pushes into it in `process` and drains it in `state_points`. A module that is never probed keeps overwriting its ring.
- **A picture at a time.** A module whose face draws a [live picture](module-faces.md#the-shape-form) needs no ring: it gives one whole picture, always the same number of points, and no more than about 60 a second. A point it has no use for is not a number. The reader finds a picture's first point by its number, so a lost chunk never mixes two pictures.
- **Reading only.** `state_points` only drains the ring. It never changes the module's DSP state, so a module plays the same, bit for bit, with a state probe and without one (`a_state_probe_reads_and_never_changes_the_sound`).
- **A full ring.** A block that makes more points than `N` loses the oldest. The ring counts them, and `StateSink` passes the count with the next point. The engine numbers past them, so the reader sees a gap, and counts the block in `EngineStats::dropped_pairs`, as a queue drop. The engine runs internal blocks of at most `EngineConfig::max_block` frames, 128 by default, and drains after each. A module that makes at most one point per frame sizes its ring to 1,024 points, eight default blocks, so it never loses points at the default. *Why a counted gap and not a ring sized to the setting:* the module is made without knowing the engine's setting, and a fixed ring keeps the module free of allocation. A larger setting loses points visibly, never silently.
- **Which voice.** The first voice and left side: the module's original instance, as its [display values](polyphony.md) show voice 1. *Why:* one picture per module, and the same copy every other view reads.
- **Probe.** `Controller::add_state_probe(module)` returns a `ProbeId` from the same count as every probe, so `Controller::remove_probe` removes it. It keeps its module scheduled, as a pair does, and goes with its module. `has_probe_pair` is true for both kinds.
- **Engine.** After each block, after the pairs, the engine asks each probed module for its points, from the slot of its first voice, and packs them into `PairChunk`s of kind `PairKind::State { first }`, up to 32 points each, on the pair queue. `first` counts the probe's points from 0 and carries over a schedule swap, so an edit elsewhere shows no gap. `frame` is the first frame of the block that made the points, so a reader can age them. A full queue drops the chunk and counts it in `dropped_pairs`, and its points stay numbered.
- **Feedback loops.** A module in a loop runs one frame at a time. Its ring collects every frame's points, and the engine drains it after the block, so no point is lost.
- **App side.** `XyTrace` keeps a state probe's last 2048 points by count, each with its block's frame. A gap in `first` clears them, as a lost chunk does for pairs. It draws those made within the scope's window, 60 s back from the newest point's block.

## Module read-outs

**Status:** Agreed with the navigator on Brylie's handover of 2026-12-13, for Melody Chain's face ([generators](generators.md#melody-chain-mt-seq-10)).

A display value is one number ([panels](panels.md), Display values), and a module has at most four. A face that draws what a module has built up, such as Melody Chain's register and the chances of its next note, needs more: a fixed block of numbers that only the module knows. A **read-out** is that block.

1. **The face says how large it is.** A face that reads one names its size in 32-bit words, as Melody Chain's `FaceDraw::Chain { words }` and Voice Merge's `FaceDraw::Voices` do, and `ModuleDescriptor::readout_words` reads it from the panel, 0 for most modules. *Why from the face:* only a face reads a read-out, so the face that needs it says so, as a face names its display values. The registry refuses more than `MAX_READOUT` (1024 words, 4 KB). *Why a fixed size:* the store is allocated once, on the control thread, and the audio thread never allocates (hard rule 1).
2. **The store is a triple buffer**, as ADR-0001 decides for large telemetry where only the latest value matters. It is three buffers of atomic words and one atomic index. The engine writes the back buffer and swaps it with the middle one; the reader swaps the middle one with its own when a new one is there, and reads its own. *Why:* neither side waits, and a reader never sees half of one write and half of another, because the two sides never hold the same buffer. The words are atomics, so the store needs no `unsafe`.
3. **The module says when it changed.** `Module::readout_version` returns a number that changes whenever the read-out would change, and `Module::readout` writes the words. After each block the engine compares the version with the last one it published for that slot, and only then copies. *Why:* a read-out that changes a few times a bar, as Melody Chain's does at each step, costs nothing in the blocks between. Both methods take `&self`, like `displays`, so the read-out is the same at any block size (hard rule 2).
4. **A new module always publishes once.** The engine forgets the version it published when a module enters a slot. So a module that a schedule swap brings in with its state handed over ([live patching](live-patching.md)) shows its table at once, and a face that comes on screen late reads the latest one.
5. **The store lives with the module.** The controller makes it with the module and sends it with `InsertModule`. It goes back through the garbage queue with the module, so the audio thread frees nothing. The controller keeps its own handle and reads through it, keyed by module, so no slot owner check is needed. A copy of the module (a voice, a side, a stack member) does not publish: the module's slot is voice 1, as for display values ([module faces](module-faces.md#one-voice)).
6. **Probes never change the sound** (rule 6) holds here too: reading is after the block, and `readout` takes `&self`.
7. **Panic** resets the module ([module test harness](module-test-harness.md), reset contract), which changes its version, so the face shows the reset state after the next block.

The UI reads a read-out only while a face that needs it is on screen, and only when it changed. The store counts its writes. The light thread compares that count about 30 times a second, as it reads lights, and wakes the UI in two cases:

- **It moved.** The count changed, so the UI reads the words and draws the face again. With reduced motion this is at most every 250 ms, and the last change is never lost.
- **It settled.** Nothing changed for 120 ms, or 250 ms with reduced motion, since the last wake. The UI then takes off the marks that show only for a moment, such as the ring on a new note ([the voice cells](module-faces.md#the-voice-cells)). *Why the light thread says so:* a still patch sends the UI nothing else, so a mark would stay until something moved.

A module that sees every voice, such as Voice Merge, reads them all out this way: the number of voices, which of them go to its output, and two words for each voice, with its pitch, whether it is held, and how often it has started. *Why a count of starts:* a short note can start and end between two readings, and the count moves all the same.

## Voice values

**Status:** Agreed (Brylie, 2026-12-18; design with the navigator, 2026-12-19), for a face that shows every voice ([module faces](module-faces.md#one-voice)) ([#950](https://github.com/brylie/LoomDSP/issues/950)). Code: `crates/kudelma-core/src/display.rs`, `Engine::publish_voices`.

A display value comes from voice 1 ([polyphony](polyphony.md), rule 9). A face that shows every playing voice, as the Envelope's face does with one dot per voice, needs one value from each voice. A **voice value** is that: one display value, published for each voice of a module that a face on screen watches.

1. **The module marks one display.** A display of kind `DisplayKind::Voices` is a latest value, as `Level` is, that each voice can publish. A module has at most one. *Why one:* a dot needs one number per voice, and one keeps the table small.
2. **Only what is on screen is watched.** `Controller::watch_voices(module, true)` asks for a module's voice values from the next commit on; `false` stops it. At each commit the controller lists each watched module's slot and its voice copies' slots in voice order, the first side only, and sends the list with the schedule. Watches are view state, as probes are: not part of the graph, not saved. *Why:* the cost grows with the voices on screen, not with every voice of every module.
3. **The store is a latest-value table,** as display values use ([panels](panels.md#display-values-69)): 16 cells and a voice count for each slot, allocated once with the engine, read with the slot's owner check. The engine writes after each block; the reader reads whenever it draws. *Why not a queue:* only the latest value matters, and a table never fills and never waits.
4. **16 voices, and the true count.** The engine stores the first 16 voices' values and how many voices the module has, so a face that draws fewer can say "+N". A voice at rest still has a value (the Envelope's place is 0 at idle), so the face, not the engine, decides which voices count as playing. *Why 16:* the most voices a cable carries ([polyphony](polyphony.md), rule 1). Should that limit grow, the count still says every voice and the cells keep the first 16.
5. **Voice 1 is the display value.** The engine copies voice 1's value from the display table it just wrote, and asks each other voice's copy for its displays. *Why:* asking the first instance twice in a block would take its trigger values twice.
6. **Reading only.** `Module::displays` takes `&self`, so voice values never change the sound (rule 6). A test checks bit-identical output with and without a watch.
7. **A width change.** The count is written each block, so a narrower width shows fewer voices at once. A module no longer watched has its count set to 0 at the swap, so a stale count never shows.
8. **Stack mode** ([ADR-0040](../adr/0040-stack-copies-and-mode-modules-are-implied.md)): the copies of a stacked sub-patch are not voices. Copies 1 and up are implied modules, each with its own module ID and its own voice copies, and the editor holds only copy 0's IDs. So a face, which watches the module its tile shows, reads copy 0's voices by construction.
9. **Reading.** `Controller::voice_source(module)` gives the slot and owner, and `DisplayReader::voices` fills an array of 16 and returns the count, 0 while the slot belongs to another module. The app's light thread reads each voice as one light: `DisplaySource::voice(n)` reads voice `n`'s cell, 0 past the count, and `DisplaySource::voice(16)` reads the count. So voice values wake the window and step under reduced motion as any light does ([module faces](module-faces.md#one-voice)).

## Gate values

**Status:** Agreed (navigator, 2026-12-24), with batch 7b of the module overhaul ([#951](https://github.com/brylie/LoomDSP/issues/951)). Code: `Cell` and `Latches` in `crates/kudelma-core/src/display.rs`, `BlockFlag` for modules.

A **Gate** display value (`DisplayKind::Gate`) is for up to 16 gates that can each be high for a very short time, as a mask: bit k stands for gate k. A single gate is a mask of one. The UI reads it as "high now, or high since the last read". *Why:* a pad can send note-off a few milliseconds after note-on, so a gate can open and close inside one block. The latest value would never show it, and a trigger's latch would show a held gate as one flash.

1. **The module records every frame.** It publishes a whole number whose bit k is set if gate k was high at any frame of the block, so a single gate publishes 1.0 or 0.0. It records each frame with `BlockFlag::record` in `process` and takes the flag in `displays`, as a trigger does. It decides "high" when it records, by the threshold it uses for the gate itself, so it only publishes a whole number from 0 to 65535. Any other value (NaN, negative, infinite, past 65535, or not whole) is a module bug: a debug build stops on it, and a release build publishes 0. For a module that is polyphonic inside, such as MIDI Note, Voice Assigner, or the Arpeggiator, any voice counts. A polyphonic copy of a module shows voice 1, as every display does. Recording changes no output sample, so the audio is the same at every block size.
2. **The cell holds two bits for each gate.** A Gate cell is one atomic word. Its low 16 bits are each gate's **high** bit, the latest published mask, and its high 16 bits each gate's **latch** bit, "high since the last read". A publish sets high and the latch of each gate in the mask, then clears high of each gate not in it. A read clears the latches only, and its value is the mask of the gates whose high bit or latch was set. *Why:* clearing a latch never clears "high now", so a held gate stays lit when the screen draws twice between two publishes.
3. **No order loses a short gate.** Every publish and every read is a read-modify-write on the same atomic word, so they fall in one total order. A publish is two of them, an OR and then an AND. The OR sets each high gate's latch, only a read clears it, and that read returns the latch it cleared, so it reads lit. The AND clears high bits only, never a latch. The worst case is one extra lit read, when a read falls just before a gate goes low or between a publish's two writes, which is allowed. This holds while the slot keeps its owner: a read that began for the old owner when the slot changes hands can take the new module's first latch, as it can a trigger's.
4. **One path by kind.** A Gate cell holds bits, not a float. The table picks each value's storage path from its kind in one place (`Cell::of`), for the engine's writes and the reader's reads alike, so no Gate cell goes through the float path. A Gate value reads only ever as a whole number from 0 to 65535.
5. **One reader for each gate.** As for a trigger, reading clears the latch, so only the UI's light watcher takes it. A mask of more than one gate is read one gate at a time (`DisplaySource::gate`), each by its own light, and a read clears only that gate's latch, so a lamp column's cells each see their own short gate. A whole mask is never read by a light. Every check that a value is read elsewhere (a readout, a ring, a grid lane, a curve's position, a face's band) refuses a Gate as it refuses a Trigger (`DisplayKind::latches`). A module's own texts, such as its spoken line, read a Gate only as its last published value, the mask of the gates high at any frame of the last block: that read loads the cell and leaves the latch. So a gate that ends inside a block reads as high until the next block publishes, at most one block late, while a gate shorter than a text's read can light the lamp and not reach the text.
6. **A reset, a swap, a new owner.** A module that resets clears its flag, so it publishes nothing from before the reset. The clear is defensive: the engine takes the flag after each block, so it is almost always empty by then. A latch already in the table from the last publish before the reset may light the lamp once more: that gate really happened. On a swap the flag goes with the module, so a gate recorded and not yet taken is published by the first block of the new schedule. A new module in a slot starts with every cell at 0, so it never shows the old module's latch.
7. **The display says how many gates it holds.** Its range is from 0 to 2ⁿ − 1 for n gates, `DisplayRange::gates(n)`, so a single gate's range is `DisplayRange::UNIT`. The registry refuses a Gate display with any other range, a lamp column with more cells than the display has gates, and a single lamp or a light's words bound to a display of more than one gate. *Why:* a face that reads a bit nobody publishes would stay dark with no error.

## Tests

- `crates/kudelma-modules/tests/engine.rs` (and, for paired probes, a test that every `PairChunk` frame has the `x` and `y` of the same engine frame, with the queue both drained and full): the scope reproduces the probed signal sample for sample, meters match each block, probes inside feedback loops see every sample, full queues drop telemetry but not audio, and removed probes stop sending.
- `crates/kudelma-modules/tests/no_alloc.rs`: every output probed while the graph is edited, with queues both drained and full.
- `crates/kudelma-core/tests/state_probe.rs`, a binary of its own for its allocator: points arrive in order with no gap at block sizes 1, 77, and 512 and in a feedback loop; a polyphonic module's points come from voice 1; points past the ring are lost, numbered past, and counted; a full queue drops and counts; the count carries over a swap; a module plays the same with and without a state probe; and adding, reading, and removing state probes never allocates on the audio thread. `crates/kudelma-app/src/xy/tests.rs`: a state trace keeps the last 2048 points by count, clears on a gap, and drops points older than its window.
- `crates/kudelma-core/tests/voice_values.rs`, with its own allocator: each voice's value reaches its cell in voice order, up to all 16; an unwatched module publishes nothing; a narrower width lowers the count; unwatching sets the count to 0; the sound is bit-identical with and without a watch; and watching, reading, and unwatching never allocate on the audio thread. A voice's own display source reads one cell, and the count's place the count, so the light thread reads each voice as one light.
- `crates/kudelma-modules/benches/engine.rs`, the `voice-values` group: 300 modules, 40 of them Envelopes of 16 voices, played with none, one, and all 40 watched, so the cost of publishing is measured, not guessed. Measured on 2026-12-19 (Apple M1 Pro, one 128-frame block, 48 kHz, criterion medians): none watched 560 µs, one 555 µs, all 40 watched 574 µs. That is 21.0%, 20.8%, and 21.5% of one core. Watching all 640 voices adds about 14 µs a block, 0.5% of one core, which criterion puts within its noise threshold. The whole 300-module patch stays under the 25% of one core that NFR-PERF-01 sets for a reference patch.
- `crates/kudelma-app/src/live.rs`: no probes until something asks; meters on screen get probes and lose them off screen; RMS over every frame since the last drain; silent probes are forgotten; telemetry from a running engine reaches meter levels and a triggered trace; probes follow removed modules and the activity switch. Trigger: rising edges, the same phase across frames with a period that is not a whole number of samples, signals with an offset, noise on the edge, flat signals. Gaps clear the history. Range steps.

## Open points

- The app draws meters (the level meter module and meter widgets), scopes (FR-VIS-02, [panels](panels.md#drawing-the-scope-trace)), and steady signal activity on ports (FR-VIS-01, [panels](panels.md#signal-activity-on-ports)). The telemetry thread keeps a `ScopeTrace` per scope on screen and drains every 16 ms while one is shown. Meters must not brighten cables: pulsing cables are tiring and hide the hover focus in large patches.
- Probes on one port are independent in the engine's API: two probes on the same port each send its data. The desktop app keeps one probe of each kind per output (`Live`), so two views of one output, such as two meters, share its readings, and the telemetry thread sorts out what each view needs. Clip news is kept per meter for this reason (Implemented, [#637](https://github.com/brylie/LoomDSP/issues/637); [panels](panels.md#meter-widget)).
