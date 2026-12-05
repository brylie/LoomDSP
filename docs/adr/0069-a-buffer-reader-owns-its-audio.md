# ADR-0069: A buffer reader owns its audio

- **Status:** Accepted
- **Date:** 2026-12-05
- **Related requirements:** FR-LIB-15, FR-LIB-19, FR-LIB-20
- **Related decisions:** [ADR-0032](0032-module-data-in-typed-slots.md) (module data lives in typed slots), [ADR-0060](0060-loaded-audio-keeps-its-original.md) (loaded audio keeps its original), [ADR-0064](0064-audio-in-a-patch-has-hard-limits.md) (audio in a patch has hard limits), [ADR-0070](0070-a-module-can-widen-by-its-audio.md) (a module can widen by its audio)
- **Specification:** [Buffer Reader](../design/buffer-reader.md), [Module data](../design/module-data.md)

## Context

A player wants to load a recording and play it. The catalogue plans two modules for that: a Buffer (MT-SAMPLE-01), which holds audio, and a Buffer reader (MT-SAMPLE-02), which plays it. A writer (MT-SAMPLE-03), a grain engine, and loopers that record will read and write buffers too.

Module data today belongs to one module: a slot is declared in its module's descriptor, and nothing in a descriptor names another module. [Module data](../design/module-data.md) left sharing between modules to this decision, because it needs rules for who owns the audio and who writes it.

Places that load one file already share its memory, and the count counts it once for each place.

## Options considered

1. **The reader owns its audio.** The reader has a buffer slot, loads into it, and plays it. Two readers of one file share its memory, as places that name one file do now. The waveform and its markers sit on one tile. Nothing new reaches the graph, the engine, or sub-patches. A recording that several modules play must be loaded into each, and a looper that writes and reads one buffer needs another answer.
2. **A Buffer module owns the audio, and readers name it.** A reader chooses one of the Buffer modules at its own level of the patch, and the controller hands the Buffer's audio to each reader that names it, on the control thread. This is the shape a writer, live granulation, and loopers need. It is a reference that is not a cable, so it needs rules for delete, undo, paste, sub-patches, and what a reader shows when its Buffer is gone.

## Decision

Option 1, now.

- **The Buffer Reader owns its audio,** in a buffer slot of its own. "Buffer" in the catalogue is that slot until a writer needs a module of its own.
- **A Buffer module that readers name comes with recording** ([#311](https://github.com/brylie/LoomDSP/issues/311)), with its rules for delete, undo, paste, and sub-patches. It is decided then, with the writer in view.

## Consequences

- A player hears a loaded sound with one module, and the reader needs no new engine path.
- Two readers of one sound each load it. Their memory is shared while the patch is open, but each place counts the file once against the patch's audio files, as each has its own file when the patch is saved ([one count](../design/module-data.md#one-count)). So two readers of a 6 MB loop count 12 MB against a 10 MB limit.
- When recording comes, a reader may gain a way to name a Buffer module. Its own slot stays, so patches made before then still open.
