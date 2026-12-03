# ADR-0060: Loaded audio keeps its original, and reserves only what it holds

- **Status:** Accepted
- **Date:** 2026-12-03
- **Related requirements:** FR-LIB-19, FR-LIB-02, NFR-RT-01
- **Related decisions:** [ADR-0032](0032-module-data-in-typed-slots.md) (module data lives in typed slots), [ADR-0001](0001-lock-free-control-audio-boundary.md) (lock-free boundary), [ADR-0006](0006-dependency-and-licence-policy.md) (licences), [ADR-0018](0018-clean-room-module-development.md) (clean room), [ADR-0035](0035-pure-dsp-algorithms-in-loom-dsp.md) (the crate of pure algorithms)
- **Supersedes:** [ADR-0032](0032-module-data-in-typed-slots.md) in part: in Decision, the sentence "Buffers are fixed-size storage, allocated at the module's declared maximum, which the audio thread writes and the control thread reads without locks", for buffers that no module records into. Everything else in ADR-0032 still holds.
- **Specification:** [Module data](../design/module-data.md)

## Context

ADR-0032 gives every buffer fixed storage at the module's declared maximum, because a module may record into it. A sample player or a wavetable reader never writes: its audio comes whole from a file. A player with a 60 second stereo slot would reserve 23 MB at 48 kHz to hold a 0.2 second drum hit.

Audio in a file also has a sample rate of its own. The engine plays at the device's rate, which can change while the app runs.

## Options considered

**What a buffer that is only loaded reserves.**

1. **Its declared maximum,** as ADR-0032 says. One kind of storage, but most of it is empty.
2. **What it holds.** A load builds new storage of the right length and swaps it in.

**What is kept after resampling.**

1. **Only the converted audio.** Less memory, but a save writes the converted audio, so each change of device loses a little more.
2. **The original and the converted audio.** Up to twice the memory while the rates differ. Nothing is ever lost.
3. **The file only,** read again at each change. Audio that was never saved has no file, and a file can be gone.

**Which resampler.**

1. **A permissive crate.** Less code to write. `rubato` is the closest fit. It brings dependencies to a crate (`loom-dsp`) that has none.
2. **Our own,** a windowed sinc in `loom-dsp`. One more algorithm to test and keep.

## Decision

Option 2 in each (Brylie, 2026-12-03).

- **A buffer that is only loaded reserves what it holds.** It never changes after it is built. A buffer that a module records into keeps ADR-0032's fixed storage.
- **A buffer keeps its original** at its own sample rate, beside what the engine plays. When the rates are the same, both are one block of memory. Saving writes the original. A slot with a frame length is never resampled.
- **The resampler is ours,** in `loom-dsp`, built from published theory (ADR-0018; the sources, and what was read of them, are in the [algorithms specification](../design/dsp-algorithms.md)). *Why:* a load converts one whole buffer, off the audio thread, so a short windowed sinc is enough, and the crate stays free of dependencies (AGENTS.md rule 6).

This ADR does not decide whether modules may share storage. [#836](https://github.com/brylie/LoomDSP/issues/836) decides that.

## Consequences

- **Short sounds cost little.** A patch may declare long slots and fill them with short files.
- **A save loses nothing.** Audio leaves at the rate it came in, and going to another device and back gives the same samples.
- **Memory can double** while the engine's rate differs from the files'. The 1 GB limit of a patch counts both ([Limits](../design/module-data.md#limits)). So a patch near the limit may open whole on one device and lose some audio on another. The audio keeps its name, and a message says so.
- **A conversion takes time.** It runs off the UI thread and off the audio thread. A buffer is silent until it is done.
- **We own the resampler's quality.** Tests check its pass band, stop band, length, and delay against theory.
