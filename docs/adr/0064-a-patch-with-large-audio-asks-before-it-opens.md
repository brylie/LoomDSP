# ADR-0064: A patch with large audio asks before it opens

- **Status:** Accepted
- **Date:** 2026-12-04
- **Related requirements:** FR-FILE-11, FR-LIB-19, NFR-SEC-02
- **Related decisions:** [ADR-0032](0032-module-data-in-typed-slots.md) (module data lives in typed slots), [ADR-0060](0060-loaded-audio-keeps-its-original.md) (loaded audio keeps its original), [ADR-0063](0063-audio-in-a-patch-is-flac.md) (audio in a patch is FLAC)
- **Specification:** [Module data](../design/module-data.md), [Open, Save, and Save As](../design/files.md)

## Context

A patch can come from anyone, and its audio comes with it. FLAC stores silence in almost no space, so a file of 2 MB can state hours. Audio at 8 kHz grows 24 times on a device at 192 kHz. A patch that takes all of the memory stops the music and can stop the computer.

A player's own patches are sometimes large too. So a limit alone either stops real work or protects no one.

A FLAC file states its length, channels, and bits at its start.

## Options considered

**When to find out the size.**

1. **While audio is decoded,** and stop in the middle. A patch is then half open when the question comes.
2. **From the patch text.** It could state sizes, but anyone can write a wrong number there.
3. **From the size and the header of each real file,** before anything is decoded. A reader that stops at the stated count makes the header a true upper limit.

**What to do with a large patch.**

1. **Refuse it.** Safe, but a player's own large set cannot open.
2. **Open part of it.** The set is then wrong without a word, or with a long list of what is missing.
3. **Ask,** with the amounts, and refuse only past hard limits.

**Audio that fits in the files but not at the device's rate.**

1. **Refuse the patch.** A shared patch would then open or not by the other person's sound card.
2. **Let it be silent at that rate,** as when the rate changes under an open patch, and say so in the question.

## Decision

Options 3, 3, and 2.

- **The app looks before it opens.** It reads the size and the header of each audio file that the patch names, and decodes nothing.
- **It asks** when the files are more than 64 MB, when the audio needs more than 512 MB of memory, or when some audio will be silent at the device's rate. One question states all that applies. Cancel comes first and has the focus, and the open patch plays on.
- **It refuses to open** a patch past limits that are the same on every computer: 512 MB of files, 1 GB of originals in memory, 30 minutes, and 4,096 places with audio. They have no override.
- **Converted audio** has 1 GB of memory. What does not fit is silent at this rate, and only at this rate.
- **The yes is for what the look found.** A file whose size or header is not the same when it is loaded stays silent, and a reader stops at the stated count.
- **It asks each time.** No answer is stored.
- **Adding asks too,** at the same points, once in the time a patch is open. What is added and does not fit, also at this device's rate, is refused.
- **One count** serves opening, adding, and the open patch, so what the app saves, it opens.
- **Where nobody can ask,** such as `loom render`, such a patch is refused, unless the person who starts it passes `--large-audio`.

*Why no stored answer:* an answer in the patch could be forged, and one on the machine would go on to say yes after the file changed.

*Why 64 MB:* about 10 minutes of 16-bit stereo at 44.1 kHz, which is more than most patches hold. *Why 512 MB of memory:* those 10 minutes need about 440 MB on a 48 kHz device, so an ordinary patch under 64 MB does not ask there.

## Consequences

- **A player's own large set asks each time it opens.** The old patch plays until the answer.
- **"Large" depends on the device,** as converted audio counts. At 192 kHz a patch asks from about 29 MB of 16-bit stereo.
- **One way to open a patch is left:** the code that swaps a patch in takes a value that only the look makes. A new way in cannot forget the question.
- **Copies that share memory count in full,** as each has its own file once the patch is saved. A player with many copies of one sound is asked, or refused, earlier than memory alone would need.
- **Audio too large for a patch has no place in it.** The File streamer (MT-SAMPLE-08) plays such audio from disk.
- **Opening a patch with audio takes a little longer,** by the time to read the headers.
