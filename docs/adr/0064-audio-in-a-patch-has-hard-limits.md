# ADR-0064: Audio in a patch has hard limits

- **Status:** Accepted
- **Date:** 2026-12-04
- **Related requirements:** FR-FILE-11, FR-LIB-19, NFR-SEC-02
- **Related decisions:** [ADR-0032](0032-module-data-in-typed-slots.md) (module data lives in typed slots), [ADR-0060](0060-loaded-audio-keeps-its-original.md) (loaded audio keeps its original), [ADR-0063](0063-audio-in-a-patch-is-flac.md) (audio in a patch is FLAC)
- **Specification:** [Module data](../design/module-data.md#limits), [Open, Save, and Save As](../design/files.md)

## Context

A patch can come from anyone, and its audio comes with it. FLAC stores silence in almost no space, so a file of 2 MB can state hours. Audio at 8 kHz grows 24 times on a device at 192 kHz. A patch that takes all of the memory stops the music and can stop the computer.

A FLAC file states its length, channels, and bits at its start.

A player on stage must never have to choose between a patch that may crash the app and a set that does not open.

## Options considered

**When to find out the size of a patch that opens.**

1. **While audio is decoded,** and stop in the middle. The patch is then half open.
2. **From the patch text.** It could state sizes, but anyone can write a wrong number there.
3. **From the size and the header of each real file,** before anything is decoded. A reader that stops at the stated count makes the header a true upper limit.

**What to do with a large patch.**

1. **Ask** past a smaller size, with the amounts, and refuse only past larger hard limits. A player's own large set opens, but each open asks, and a question on stage is a hazard of its own.
2. **Open part of it.** The set is then wrong without a word, or with a long list of what is missing.
3. **Hard limits that the app never passes.** Every way that audio comes in is counted before the patch changes. A patch file past a limit was made elsewhere, and is refused when it opens.

**Audio that fits in the files but not at the device's rate.**

1. **Refuse the patch.** A shared patch would then open or not by the other person's sound card.
2. **Let it be silent at that rate,** as when the rate changes under an open patch, and say which sounds are silent.

## Decision

Options 3, 3, and 2.

- **The limits are hard.** A patch has a limit for the size of its audio files, for the memory of its originals, and for its places with audio. It has none for its length, as memory is what runs out. The [specification](../design/module-data.md#limits) gives the values. Each is one constant in the code. There is no question and no override.
- **The app never makes a patch past a limit.** A file that the player loads, a paste, a duplicate, a library item, a library part, and Add member are counted before the patch changes, and refused past a limit. Undo and redo leave out the audio that does not fit.
- **The app looks before it opens.** It reads the size and the header of each audio file that the patch names, and decodes nothing. A patch past a limit is refused, and the words say that this app never makes such a patch. The open patch plays on.
- **What the look found is what opens.** A file whose size or header is not the same when it is loaded stays silent, and a reader stops at the stated count.
- **Converted audio** has a memory limit of its own. What does not fit is silent at this rate, and only at this rate, and the status bar names it.
- **Tools with no window,** such as `loom render`, refuse the same patches, and open every other one.

*Why no question:* a question for a size that the app could have prevented moves the risk to the player at the worst moment. Prevention is the main layer, and the refusal on open is only a safety net for files from elsewhere.

*Why the files are counted as FLAC:* the limit counts what a save writes, so a patch that the app saves always opens again.

## Consequences

- **A patch that the app made always opens,** on every computer and at every rate. It plays whole when the engine runs at the lowest rate of its audio, or lower. At a higher rate some audio can be silent, with a message.
- **Large audio has no place in a patch.** The File streamer (MT-SAMPLE-08) plays such audio from disk.
- **One way to open a patch is left:** the code that swaps a patch in takes a value that only the look makes. A new way in cannot forget the limits.
- **A limit can change in one small commit:** its constant, the line of the specification, and the values of its tests.
- **Opening a patch with audio takes a little longer,** by the time to read the headers.
