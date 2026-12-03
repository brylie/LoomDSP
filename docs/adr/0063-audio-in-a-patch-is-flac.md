# ADR-0063: Audio in a patch is FLAC, 16 or 24 bits for now

- **Status:** Accepted
- **Date:** 2026-12-03
- **Related requirements:** FR-FILE-06, FR-LIB-19, NFR-SEC-02
- **Related decisions:** [ADR-0032](0032-module-data-in-typed-slots.md) (module data lives in typed slots), [ADR-0060](0060-loaded-audio-keeps-its-original.md) (loaded audio keeps its original), [ADR-0061](0061-our-own-audio-codecs.md) (our own audio codecs)
- **Supersedes:** [ADR-0032](0032-module-data-in-typed-slots.md) in part: in Decision, the word "WAV" in "Buffer data is written as WAV files", and in Consequences, the sentence "Audio is in ordinary WAV files any editor can open". Everything else in ADR-0032 that ADR-0060 did not replace still holds.
- **Specification:** [Module data](../design/module-data.md)

## Context

ADR-0032 writes the audio of a patch as WAV files in a folder beside it. They were 32-bit float, so a minute of stereo at 48 kHz took 23 MB. People share patches, and each copy of a patch carries its audio.

Audio files hold whole numbers of 16 or 24 bits, whole numbers of 32 bits, or 32-bit floats. The engine plays 32-bit floats. A float holds 24 bits exactly, at any level that is a power of two.

## Options considered

**The format.**

1. **WAV, 32-bit float.** Every sample the app holds, exactly. The largest files.
2. **FLAC.** Nothing is lost, files are smaller than WAV with the same samples, and most audio programs read it. It holds whole numbers only, up to 32 bits.
3. **A lossy format,** such as Opus. The smallest files. But each edit and save would lose a little more, and a wavetable's frames would not come back as they were.
4. **The player's own file, as it is.** No work. But the patch would hold whatever format came in, with every reader open to strangers' files for good.

**What to do with more than 24 bits.**

1. **Keep 32 bits.** FLAC holds them, but few programs read such a file, and floats still do not fit.
2. **Round to 24 bits of full scale.** Simple. Quiet float audio would lose most of its bits, and audio louder than full scale would clip.
3. **Round to 24 bits of the audio's own level,** and state that level in the patch.

## Decision

Option 2 for the format, and option 3 for the bits.

- **A patch's own audio files are FLAC,** with 16 bits when those hold every sample and 24 when not, at the audio's own sample rate. The file's header says how many bits it has, and the patch does not.
- **A scale in the patch** says what full scale in the file stands for: the smallest power of two that is not below the loudest sample. It is 1 for most audio, and then the patch does not state it.
- **Audio is rounded once, when it is loaded,** and not again. No noise (dither) is added.
- **A file that a patch names is FLAC,** and nothing else. A player may load FLAC or WAV.

*Why a power of two:* 24 bits times a power of two is exact in 32-bit float, so saving and opening again changes nothing. *Why at load:* the player then hears what will be saved. *Why no dither:* 24-bit files stay exact, and wavetables stay clean. The error of rounding is at least 138 dB below the loudest sample, unless that is itself below -144 dBFS.

*Why "for now":* a later version may write 32 bits. The reader takes them already, so that would change the writer and no patch.

## Consequences

- **Patches with audio are smaller,** and the audio is still in files that most audio programs open.
- **A program that opens one of these files does not know the scale.** It plays audio with a scale other than 1 too loud or too quiet, but whole.
- **A file of floats or of 32 bits loses what 24 bits cannot hold.** The status bar says `kept as 24 bits`.
- **Saving and loading take more time** than copying numbers does. Most of it happens once for each piece of audio.
- **A FLAC file tells that it is whole only at its end,** by a checksum over all samples. A check of a file reads all of it.
- **The WAV reader is still needed,** for files the player loads. It moves to `loom-codecs`, under the same rules.
