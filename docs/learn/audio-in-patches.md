# Audio in a patch

Why audio sits in a folder beside the patch, what its 24 bits can hold, why it keeps the sample rate of its file, why a wavetable is never resampled, why a save never writes over audio, why a patch's audio has hard limits, and why undo can run out of it. For developers who work on samples and files, and for anyone who wonders what is in the `.audio` folder.

- **Kind:** explainer.
- **Used by:** [module data specification](../design/module-data.md), [undo](../design/undo.md#memory), [ADR-0060](../adr/0060-loaded-audio-keeps-its-original.md), [ADR-0063](../adr/0063-audio-in-a-patch-is-flac.md), [ADR-0064](../adr/0064-audio-in-a-patch-has-hard-limits.md).
- **Related:** [Wavetables](wavetables.md), [How FLAC works](how-flac-works.md), [Real-time safety](real-time-safety.md), [Filters near half the sample rate](filters-near-half-the-sample-rate.md).
- **Code:** `data/buffer.rs` and `data/scale.rs` in `kudelma-core`, `resample.rs` in `kudelma-dsp`, `audio_file.rs` and `audio_folder.rs` in `kudelma-host-desktop`.

## Why a folder

A patch file is text. A knob is one line in it. One second of stereo audio at 48 kHz is 96,000 numbers. Written as text, a short drum loop would fill many pages, and no one could read what changed between two versions.

So the patch names its audio, and the audio sits next to it:

```text
Song.ron
Song.audio/
  a-6-table.1.flac
  a-voice.3-audio.2.flac
```

This is what audio workstations do: a project file, and a folder of recordings. Both can move together, because the name in the patch is relative. The files are FLAC. [FLAC](how-flac-works.md) makes audio smaller without losing any of it, and most audio programs open it.

## What 24 bits can hold

A FLAC file holds whole numbers. With 24 bits they go from -8,388,608 to 8,388,607, so the loudest sound is about 144 dB above the smallest step. That is more than any converter can do.

The app computes with 32-bit floats. A float also has about 24 bits of digits, but it has an exponent too, which moves them. So a float can hold a very quiet sound with all of its 24 bits, and a sound that is louder than full scale. A whole number cannot: with full scale at 1, a sound at -100 dB uses only the last 7 of the 24 bits, and a sound at +6 dB does not fit.

So the patch states a **scale** beside the file: what full scale stands for. For a sound with a loudest sample of 0.0003, the scale is 2^-11, or 0.00048828125. All 24 bits are then used for what is there.

The scale is always a power of two. To multiply a float by a power of two only changes its exponent, and no digit is lost. So a sample that goes to the file and comes back is the same sample, bit for bit. With a scale of 0.0003 that would not hold: the product would be rounded, and each save could change the audio a little.

Most audio needs none of this. A file of 16 or 24 bits has scale 1, and the patch does not say it.

Another program that opens the file does not know the scale, so it plays that audio too loud or too quiet. All of the sound is there.

## A number is not a pitch until it has a rate

Audio is a list of numbers. Here is a sine of 1,000 Hz, recorded at 48,000 samples per second. One cycle takes 48 samples.

An engine that runs at 44,100 samples per second reads those 48 samples in 48 / 44,100 of a second. One cycle now takes 1.088 ms and not 1 ms. The pitch is 919 Hz, about a semitone and a half too low, and the sound lasts 9% longer.

So the audio has to be **resampled**: for each moment of the new rate, work out what the sound was then, between the samples we have.

| Way | What goes wrong |
|---|---|
| Take the nearest sample | Adds a buzz. Each sample is up to half a step early or late, in a pattern. |
| Draw a straight line between two samples | Dulls the top, and adds tones that were not there. |
| Add up many samples around the moment, each weighed by a **sinc** curve | Right, if enough samples are added. This is the curve that rebuilds a sound from its samples. |

The sinc curve goes on for ever, so it is cut short with a window that fades it out on both sides. Ours is a Kaiser window, whose one setting trades length against how much is let through that should not be.

Going to a *lower* rate needs one more thing. At 44.1 kHz nothing above 22.05 kHz can exist. Whatever was up there would fold down and sound as a wrong tone. So the curve is made wider, and takes the top away first.

## Why the original is kept

It is tempting to resample once and throw the first version away. Then:

1. You load a 48 kHz file at home, on a 48 kHz interface.
2. On stage the interface runs at 44.1 kHz. The audio is converted.
3. You save. The file is now 44.1 kHz, and the top of the sound is gone.
4. At home it is converted back. The top does not come back.

Each trip loses a little. So a buffer holds two versions: the original, and the one the engine plays. A save writes the original. Back at 48 kHz, the samples are the same as at first, bit for bit. When the rates match, both versions are the same memory, so nothing is spent.

## Why a wavetable is different

A wavetable is a row of single cycles. Each has, say, 2,048 samples. An oscillator reads one cycle 440 times a second to play 440 Hz, whatever the engine's rate is.

So its samples are points along a *shape*, not moments in time. Resampling it to 44.1 kHz would make each cycle 1,881.6 samples long. The frames would no longer line up, and the oscillator would read across the seams. That is why a slot with a **frame length** is never resampled. A frame of another length is brought to 2,048 samples through its spectrum. That changes no rate, and no harmonic that both lengths can hold: only the harmonic at two samples per cycle of the frame is dropped, and, from a longer frame, every harmonic above 1,023 ([wavetables](wavetables.md#the-frame-length)).

## Why a save never writes over audio

Suppose a save wrote new audio over the old file, and then the patch. If the power goes between the two, the old patch is still there, and it plays the *new* audio. The work of the last save is gone.

A save here goes in this order:

1. write the new audio under a new name, with the next number: `a-6-table.2.flac`;
2. write the patch, which names the new file;
3. delete the old file.

Each step waits until the disk really holds the one before. Without that, the disk may do them in another order, and delete the old file while the new one is still only in memory.

Stop it anywhere. Before step 2 the old patch has its old audio. After step 2 the new patch has its new audio. The worst that is left over is a file nobody names.

Step 3 is careful. The folder is in the player's own files, and the player may put things there. A file goes only if its name is one this app makes, this session wrote it or the patch used it, and it has not changed since. When in doubt, it stays.

## Why a name is checked so often

A patch can come from anyone. A name in it could be `../../somebody/notes.wav`, a link to another folder, or a pipe that never answers. So a name is one folder that ends in `.audio`, and one file in it that ends in `.flac`, and nothing else. It is checked when the patch is read, and again before each read, write, and delete. The file is opened without following a link, and must be an ordinary file.

What is *inside* a file is checked too. A FLAC file has a checksum for each short part, and one over all of its samples, so damage is found and not played. One sample that is "not a number" goes through a filter's feedback and stays there: every later sample is not a number either, and the filter is silent until it is reset. So such samples become 0 when the file is read.

## Why a small file can be large

Silence takes almost no room in FLAC. The file says "4,096 samples, all 0" in a few bytes, and again for the next 4,096. So 2 MB can hold hours. Decoded, every sample takes 4 bytes again, and hours of stereo fill the memory.

Audio at a low rate grows too. One second at 8 kHz is 8,000 samples, and on a device at 192 kHz it becomes 192,000.

So the number of minutes says little about memory, and the limits count memory instead.

The size of a file says little too. What says it all is at the file's start: how many samples, how many channels, and at what rate. Three multiplications give the memory, and no sample has to be decoded. The app does this for each file before it opens a patch, and refuses a patch past a limit ([module data](../design/module-data.md#before-a-patch-opens)).

Could a file lie there? If it states too little, the reader stops at what it states. If it states too much, the app only refuses too early. And when the file changes between the look and the load, the app compares its size, rate, channels, bits, and number of samples with what the look found. When one of them differs, the file is not what was counted, so it stays silent. A file with new samples and all of these the same still loads, as it takes the memory that was counted.

## Why the limits are hard

An app could ask "This patch is large. Open it anyway?" But the question comes at the worst moment: on stage, with a set that must start now. The player then has to choose between a patch that may stop the computer and no patch at all.

So the app makes sure that the question never comes up. Every way that audio comes in is counted before the patch changes: a file you load, a paste, a library item. When the audio would go past a limit, nothing changes, and the status bar says why. A patch that the app saved is therefore always within the limits, and it opens on any computer.

A patch can still come from somewhere else, written by hand or by another program. The app looks at it before it opens, and refuses it past a limit. That refusal is only a safety net.

One amount depends on the computer: the audio converted to the rate of the sound card. A patch must not open on one computer and fail on the next, so this audio is silent where it does not fit, and the status bar names it. On a computer whose rate is no higher than the lowest rate of its audio, nothing in the same patch is silent.

Audio too large for a patch is for a module that plays it from disk (the File streamer, MT-SAMPLE-08).

## Why undo can run out of audio

Undo of a load needs the audio from before. A knob step takes a few bytes. A minute of stereo takes 23 MB, and 200 steps of those would fill the memory of most machines.

The history shares audio with the patch, so what still plays costs nothing. What only the history holds is counted, each block once, and may reach 256 MB. Past that, the audio that was needed longest ago goes first, and the newest step always keeps its own.

A dropped step is not always a lost one. When a file still holds the audio, undo reads it again. Only audio that no file holds is gone, and the app says so: on the status line when it goes, in the hover text of Undo, and again when you undo.

The history keeps audio as it was loaded, at the rate of its file. When the device runs at another rate, audio that comes back by undo must be converted again first, and it is silent for that short time. Keeping a converted copy in every step would take twice the memory.

## Compare

| System | Where audio goes |
|---|---|
| Eurorack samplers | Files on a memory card, chosen on the module. |
| VCV Rack | A sampler module keeps the path of a file, or a copy in the storage of the patch. |
| Bitwig Studio | The project's folder, with a command to gather files from elsewhere. |
