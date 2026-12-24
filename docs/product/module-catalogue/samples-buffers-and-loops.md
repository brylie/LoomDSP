# Samples, buffers, and loops

Part of the [module catalogue](../module-catalogue.md), which says how to read an entry and how to change one.

Sampling is built from small parts, so one set of primitives covers one-shot playback, multi-samples, slicing, and granular sound.

| ID | Type | What it does | Traits | Phase | Req. | Status |
|---|---|---|---|---|---|---|
| MT-SAMPLE-01 | Buffer | Holds audio in memory. It can be loaded from a file, recorded into, and shared by readers. Saved with the patch, within its sizes (FR-FILE-11). Every cable carries the same kind of signal, so a buffer can also hold a recorded control signal. | | M3 | FR-LIB-19 | Specified ([Buffer Reader](../../design/buffer-reader.md)): the reader's own slot, until recording needs a module (ADR-0069) |
| MT-SAMPLE-02 | Buffer reader | Reads a buffer by phase or by position, at a pitch, with loop points and a crossfade at the loop. | Timebase, Retrigger, Quality | M3 | FR-LIB-15 | Specified ([Buffer Reader](../../design/buffer-reader.md)) |
| MT-SAMPLE-03 | Buffer writer | Records a signal into a buffer, with overdub and clear, into memory allocated before recording starts. | | M4 | FR-LIB-20 | Planned |
| MT-SAMPLE-04 | Slice map | Turns a slice number into the start and end of a slice, so a reader plays one slice per trigger. | | M3 | New | Built (`core.math.slices`, a test module beside the Buffer Reader until each audio file states its rights; [Sampling](../../design/sampling.md)) |
| MT-SAMPLE-05 | Zone map | Picks a buffer by pitch and velocity range, for multi-sampled instruments. | | M4 | FR-LIB-15 | Planned |
| MT-SAMPLE-06 | Grain engine | Plays many short, overlapping, windowed reads of one buffer, with control over size, position, density, spread, and pitch. Reading a buffer that is still recording gives live granulation. Its face shows the recent audio and the zone the grains read from (working name on the design canvas: Grain buffer). | Seed, Quality | M4 | FR-LIB-15 | Planned |
| MT-SAMPLE-07 | Time stretch | Changes speed and pitch of a buffer independently. | Quality | M4 | New | Planned |
| MT-SAMPLE-08 | File streamer | Streams a long audio file from disk in step with the transport, through a buffer filled on a control thread. It is the way to play audio that is too large for a patch. | | M4 | New | Planned |
| MT-SAMPLE-09 | Recorder | Captures a signal to a file while it passes through, without risk to the audio thread. | | M4 | FR-SHARE-03 | Planned |
| MT-SAMPLE-10 | Sampler (abstraction) | A playable sampler with slots for a zone or slice map, a reader or grain engine, a filter, and an envelope. | | M4 | FR-LIB-15 | Planned |
