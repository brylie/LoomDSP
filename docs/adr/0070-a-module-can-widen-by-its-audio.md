# ADR-0070: A module can widen by its audio

- **Status:** Accepted
- **Date:** 2026-12-05
- **Related requirements:** FR-SIG-07, FR-LIB-15, FR-LIB-19
- **Specification:** [Stereo cables](../design/stereo.md) (rules 2, 5, 6, 8, and 10), [Buffer Reader](../design/buffer-reader.md) (rule 15), [Module data](../design/module-data.md) (In the patch file)
- **Refines:** [ADR-0020](0020-inferred-channel-count.md), in its Decision: "Widths are inferred at compile time, on the control thread, and never stored in a patch. A cable is stereo only when a module that declares a stereo output feeds it, directly or through modules that pass stereo on." A slot that widens is a third way a cable becomes stereo, and its channel count is stored in the patch as the slot's data. Cable widths are still inferred and never stored. Everything else in ADR-0020 still holds.
- **Decided by:** the navigator, for the maintainer, as ADR-0068 was.

## Context

The Buffer Reader plays a recording from its own audio slot ([ADR-0069](0069-a-buffer-reader-owns-its-audio.md)). A recording can be mono or stereo. A player who loads a stereo loop and patches the reader to Audio Out expects to hear stereo.

ADR-0020 infers each cable's width from ports and cables alone: a cable is stereo only when a module that declares a `Stereo` output feeds it, or a module that runs as two copies because a stereo cable reaches one of its `PerChannel` inputs. A reader has no stereo cable in, so it would always be mono.

What the slot holds can change while a patch is open: a load, a clear, a file that is missing, audio that is still loading, or audio the patch does not keep. If the width followed the audio there now, opening a patch would play mono until the audio landed, and then widen the chain in the middle of a set.

## Options considered

1. **The width follows the slot's data.** A slot can widen its module. The patch entry of such a slot says how many channels it holds, and the compiler runs the module as two copies when it says two, as it does for a stereo cable into a `PerChannel` input. The count comes from the patch, so it does not wait for the audio, and it changes only when the player loads or clears the slot.
2. **The reader declares a `Stereo` output and is always stereo.** A mono recording plays the same on both sides. Width follows from ports alone, as today. But [stereo](../design/stereo.md) rule 4 keeps generators mono unless their sides differ by design, so that mono patches pay nothing: every mono reader would cost a stereo cable and a stereo chain after it, and a module with a `Stereo` port is never copied, so the reader would read both channels itself in one instance.
3. **The reader is mono only.** A stereo file is mixed to mono, or plays one side. Nothing changes in the compiler, but a stereo loop loses its stereo, which is what a player loads it for.

## Decision

Option 1.

- **A buffer slot can be declared to widen** its module. The registry refuses it on a slot of more than 2 channels, on a module with a `Stereo` port, and on a module with more than one slot that widens.
- **The width is the channel count written in the slot's patch entry,** not the audio that is there now. It stays while the audio is unkept, missing, loading, or cannot be read. So opening a patch never changes a width.
- **It changes only when the player loads or clears the slot.** That is an edit, one undo step, and the status bar says when the width changes.
- **A module whose slot that widens holds two channels runs as two copies,** as for a stereo cable into a `PerChannel` input. Copy 0 reads channel 0 and copy 1 channel 1 of the same shared audio. Its `PerChannel` outputs are stereo, and stereo flows on from them by the rules of ADR-0020.

## Consequences

- A stereo loop plays in stereo with nothing else patched, and a mono reader costs no more than an oscillator.
- Width still follows from the patch alone, but no longer from ports and cables alone: the inference pass reads each slot that widens, and starts from those modules as it starts from `Stereo` outputs.
- The patch format gains `channels` on the entry of a slot that widens. A file whose channels differ from its entry's is not loaded when the patch opens, as any file that changed since the patch was saved: it is silent, and the width stays.
- A load can widen or narrow a chain while a patch plays. It is one edit that the player chose, the status bar says so, and copy 1 takes copy 0's state when it starts ([ADR-0022](0022-copies-take-state-from-the-running-instance.md)).
- Inputs keep their usual channel choices. A stereo cable into the reader's `Downmix` inputs does not widen it, so both sides of a stereo reader play at one pitch and one phase.
