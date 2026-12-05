# Buffer Reader Specification

How a player loads a recording into a module and plays it: looped by a phase, or once from a trigger.

- **Kind:** living specification.
- **Status:** Agreed, 2026-12-05. Not built yet. Every criterion left unticked is not built yet.
- **Decision behind it:** [ADR-0069](../adr/0069-a-buffer-reader-owns-its-audio.md) (a reader owns its audio; a Buffer module that readers name comes with recording). It builds on [ADR-0042](../adr/0042-unpatched-phase-inputs-are-wired-for-the-player.md) (the own phase), [ADR-0066](../adr/0066-a-patched-phase-cable-always-wins.md) (a patched phase cable always wins), [ADR-0032](../adr/0032-module-data-in-typed-slots.md) and [ADR-0060](../adr/0060-loaded-audio-keeps-its-original.md) (audio in typed slots, which keeps its original), [ADR-0063](../adr/0063-audio-in-a-patch-is-flac.md) (FLAC), [ADR-0064](../adr/0064-audio-in-a-patch-has-hard-limits.md) (hard limits), [ADR-0043](../adr/0043-unpatched-means-normalled.md) (unpatched means normalled), and [ADR-0035](../adr/0035-pure-dsp-algorithms-in-loom-dsp.md) (pure algorithms).
- **Use case and requirements:** FR-LIB-15 (a sampler), FR-LIB-19 (module data), FR-FILE-11 (sizes). Catalogue entries [MT-SAMPLE-01 and MT-SAMPLE-02](../product/module-catalogue.md); the reader fills the Sound source role (`loom.role.source`).
- **Builds on:** [Module data](module-data.md) (buffer slots, files, limits, the look before a patch opens, undo, the clipboard), [Oscillators](oscillators.md) (the own phase and the pitch rules), [Stereo cables](stereo.md) (copies per side), [Panel widgets: Waveform](panel-widgets.md#waveform), [Live patching](live-patching.md) (rule 9, the 5 ms ramp).
- **Background:** [Playing recorded audio](../learn/playing-recorded-audio.md) explains reading by phase, why a loop on a clock changes pitch, why the seam clicks and what a crossfade does, and why a recording played faster aliases. [Audio in a patch](../learn/audio-in-patches.md) explains where the audio is kept.
- **Prior art:** hardware and software samplers play a recording from a start to an end, loop it with a crossfade, and start it from a key or a trigger. Some modular systems drive a sampler from a phase input, so a clock's phase plays it in time. We take these conventions, not any product's design, names, or panel.
- **Issues:** [#836](https://github.com/brylie/LoomDSP/issues/836). The waveform on the tile is [#288](https://github.com/brylie/LoomDSP/issues/288). Recording into a buffer is [#311](https://github.com/brylie/LoomDSP/issues/311).
- **Code:** not built yet. The module goes in `crates/loom-modules/src/sample.rs`; the read, the loop crossfade, and the one-shot in `crates/loom-dsp/src/sample_read.rs`, beside the delay line's 4-point cubic in `delay.rs`, which it shares.

## Goal

> I add a Buffer Reader, press Load in the inspector, and pick a drum loop. I patch the bar phase of a Clock into its phase and its output to Audio Out: the loop plays in time, and when I change the tempo it follows. I drag the end marker to cut the loop to two beats, and the seam stays smooth. I save the patch, open it the next day, and hear the same loop.

> On another reader I pick One shot, load a snare, and patch a trigger from a step sequencer. Each step plays the snare once. A pitch cable from the sequencer tunes each hit.

## Behaviour

### The module

`loom.sample.reader` ("Buffer Reader") is in the category Samples, in the Sources family. It fills the Sound source role, so it can stand in an instrument's Source slot in place of an oscillator.

Its description is: "A simple sampler: plays a recording loaded from a file, looped by a phase or once from a trigger." The module browser matches every word of a query against the name, ID, category, and family first, and then against the description ([`search`](../../crates/loom-app/src/browser.rs)). So "sample" finds the reader by its ID and category, and ranks it with those matches. "sampler" is in none of those fields, so it finds the reader by its description, ranked after the modules that match in a field. *Why:* the first play test searched for "sampler" and found nothing. Search words of their own are not needed for this.

| | Name | Signal | With no cable | What it does |
|---|---|---|---|---|
| Input | `pitch` | pitch | 0, the recording's own speed | Sets the speed and pitch of the own phase, at 0.1 per octave. |
| Input | `phase` | phase | own phase | Where to read, from 0 at `start` to 1 at `end`. A cable replaces the own phase, in every mode. |
| Input | `trigger` | trigger | 0 | A rising edge starts the own phase again from `start`: in Loop, the loop; in One shot, one play. |
| Output | `out` | audio | | The recording, as read, times `level`. |

| Knob | Range | Default | What it does |
|---|---|---|---|
| `mode` | Loop, One shot | Loop | What the reader plays while `phase` is unplugged (below). A select list. |
| `start` | 0 to 1 | 0 | Where the read starts, as a share of the recording. |
| `end` | 0 to 1 | 1 | Where the read ends. |
| `crossfade` | 0 to 100 ms | 10 ms | In Loop, the fade across the seam. In One shot, the fade out before `end`. |
| `tune` | -48 to 48 semitones | 0 | As on an oscillator. |
| `octave` | -10 to 10 octaves | 0 | As on an oscillator. |
| `level` | -60 to +6 dB, and off | 0 dB | The output level. |

The panel shows them in that order, under the waveform.

| Data slot | Label | Kind | What it holds |
|---|---|---|---|
| `audio` | Audio | buffer, 1 or 2 channels, up to 60 s | The recording. Empty by default, and then the reader is silent. |

| Display | What it shows |
|---|---|
| `playhead` | Where the read is now, as a share of the recording, from 0 to 1. While nothing plays (One shot, before a trigger or after its end) it reads -1, and the playhead is hidden. |

### Loop

| What is connected | The read follows |
|---|---|
| Nothing | Its own phase, which plays the recording at its own speed, from `start` to `end`, again and again. |
| `pitch` | Its own phase, faster or slower: at pitch 0.1 an octave higher and twice as fast. |
| `phase` | The cable. `pitch`, `tune`, and `octave` do nothing, as on an oscillator. A Clock's bar phase plays the loop once per bar, so it follows the tempo, and its pitch follows too. |

- The own phase rises at a step of $2^{10v} / L$ per sample, where $v$ is `pitch + tune / 120 + octave / 10` and $L$ is the loop's length in samples at the engine's rate. At $v = 0$ the recording plays at its own speed, whatever the engine's rate, because the slot holds the audio converted to that rate ([module data](module-data.md#another-sample-rate)).
- The read place is $p = s + \varphi\,(e - s)$, in samples, between samples by the 4-point cubic (rule 6).
- A trigger starts the own phase again from 0. With a phase cable, a trigger does nothing.
- These are switched inputs ([ADR-0043](../adr/0043-unpatched-means-normalled.md), [ADR-0066](../adr/0066-a-patched-phase-cable-always-wins.md)): `mode` says, for each choice, what the unplugged `phase` plays (`ParamSpec::unplugged`), and the module tells a cable from the default with `io.uses_default`. The normals test lists the reader.

### One shot

While `phase` is unplugged:

- Nothing plays until a trigger. Then the read goes from `start` to `end` once, at the speed of the own phase, and stops. After it, the output is 0.
- `pitch`, `tune`, and `octave` set the speed, as in Loop. A pitch cable tunes each hit.
- Over the last `crossfade` of the play, the read fades out, so a sound cut before its end does not click. At 0 ms it stops at `end` with no fade.
- A trigger while a play sounds starts a new play from `start`. The old play fades out over 5 ms while the new one starts, so the restart does not click (rule 9).

A phase cable drives the reader in One shot too, as in Loop ([ADR-0066](../adr/0066-a-patched-phase-cable-always-wins.md)): the mode picks only what plays while `phase` is unplugged. A cable that keeps wrapping loops the sound, and one that rises once and holds at 1 plays it once.

### The loop seam

Over the last `crossfade` of each cycle, the reader plays two places at once and fades from one to the other, so the jump from `end` back to `start` continues the same sound (rules 7 and 8).

- **Audio before `start`.** When the recording has at least one fade's length of audio before `start`, the fade is at the end of the loop: the audio before `end` fades out while the audio before `start` fades in. At `end` the reader plays only the audio that leads into `start`, so the jump back is smooth.
- **Audio after `end`.** Otherwise, when it has at least one fade's length after `end`, the fade is at the start of the loop: the audio after `end` fades out while the audio after `start` fades in.
- **Neither.** When the loop is the whole recording, or nearly, the tail fades out and the head fades in, each over the fade's length. The level dips at the seam instead of clicking.
- The fade is at most half the loop, so a short loop never fades over itself.
- With a phase cable, the fade is placed by the phase, as with the own phase: the last share of the cycle that the fade takes at the loop's own speed.

### In the inspector

- The `audio` row has **Load** and **Clear**, and says the file's name, length, channels, and rate, as every buffer slot does ([module data](module-data.md#loading-audio-into-a-slot)). A missing file says `Missing: name`, and one that cannot be read says `Could not read: name` with its reason; **Load** fixes either. Nothing about these is new for the reader.
- Below it, a **Keep with patch** switch, on by default (rule 13).

### Words

| Where | Text |
|---|---|
| Keep with patch, its description | Saves the audio with the patch. Turn it off for audio you may not share: the patch then keeps the reader's settings and not its sound. |
| The `audio` row, Keep with patch off, after the patch opens | Not kept with the patch: load the file again to hear it. |
| The `phase` port, unplugged, in Loop | Not connected, runs at its own rate, looped. |
| The `phase` port, unplugged, in One shot | Not connected, plays once from each trigger. |
| The `phase` port, with a cable | Drives the module in every mode. |
| `trigger`, `pitch`, `tune`, `octave`, and `mode`, while a phase cable is connected | Not used while a phase cable is connected. |
| Spoken by a screen reader on the waveform | Buffer Reader audio, drum loop, 2.0 seconds, stereo. Loop from 25% to 75%. |

### The waveform

The tile shows the slot's audio on a Waveform ([panel widgets](panel-widgets.md#waveform)), above the knobs. What the reader gives it:

- **Two markers,** `start` and `end`, bound to those parameters. Each has a twin, the parameter's own knob on the same panel, so a keyboard and a screen reader reach each value in one place with typing (panel widgets, rule 10).
- **A playhead,** from the `playhead` display value. Hidden while it reads -1.
- **The crossfade as a band,** where the fade is (the seam rules above): at the end of the loop, or at its start. In One shot, at the end of the play.
- No loop points apart from `start` and `end`, and no slice points.

### Channels

A mono or stereo recording. A stereo recording makes the reader stereo: it runs as two copies, as when a stereo cable reaches it, and each copy reads its own channel. A mono recording reads the same into every copy. *Why:* a stereo file must give a stereo cable with nothing else patched (rule 11).

### In the patch file

The slot is written as any buffer slot is ([module data](module-data.md#in-the-patch-file)). With Keep with patch off, it is written with `kept: false` and no file, so the patch keeps the slot's limits and the reader's markers, and nothing that needs the audio's rights:

```ron
PatchModule(id: 4, kind: "loom.sample.reader@1", params: {"start": 0.25, "end": 0.75}, data: {
    "audio": Buffer(file: "Loops.audio/a-4-audio.1.flac"),
}),
PatchModule(id: 5, kind: "loom.sample.reader@1", data: {"audio": Buffer(kept: false)}),
```

## Rules

### Owning the audio

1. **A reader owns its audio.** The `audio` slot holds it, and nothing else names it. Two readers that load one file share its memory by `Arc`, as places that name one file already do, and the count counts it once for each place ([module data](module-data.md#one-count)). *Why:* one module that loads and plays is what a player needs to hear a sound; a Buffer module that readers name needs rules for delete, undo, paste, and sub-patches that are best made with recording in view (ADR-0069).
2. **No new path reaches the engine.** The reader reads its slot with `PortIo::buffer`, lent for one call. Loading, converting, and freeing stay off the audio thread, as for every buffer slot ([module data](module-data.md#reaching-the-audio-thread)).

### Reading

3. **The own phase follows the oscillator rules** ([oscillators](oscillators.md#rules), rules 1 to 6): one step per sample from the pitch, no smoothing of `tune` or `octave`, held while a cable is connected, and started from 0 by a reset. A wild pitch runs the phase at its largest step and the read comes back with a normal pitch. *Why:* the same rules everywhere a phase runs.
4. **`start` and `end` are read every sample, smoothed over 10 ms.** The read place follows the phase, so moving a marker moves the read with no jump. *Why:* a step in `end` while the read passes it would otherwise jump.
5. **`start` stays below `end`.** When the two knobs cross or meet, the loop is the one sample at the lower of the two. The module holds this in code, and the knobs move freely. *Why:* a range that is empty or upside down must still play something defined, and a knob that refuses to move is worse.
6. **Between samples, the 4-point cubic** (Catmull-Rom) that the delay line uses ([delays and interpolation](../learn/delays-and-interpolation.md)). It reads one sample before the place and two after. Past either end of the recording it reads 0; inside a loop's seam, the other side of the seam. There is no band limit: played above its own speed, a recording with treble aliases. The explainer says why and what to expect. *Why:* the usual default for samplers, cheap, smooth, and already in `loom-dsp`. A choice of a better interpolator comes with the catalogue's Quality trait.

### The seam and fades

7. **The loop crossfade is equal-power.** The audio that fades out is weighted by $\cos(\tfrac{\pi}{2} t)$ and the audio that fades in by $\sin(\tfrac{\pi}{2} t)$, for $t$ from 0 to 1 over the fade. Their squares add to 1. *Why:* the two sides of a loop seam are usually not correlated, and two uncorrelated signals add as power: equal gain, whose weights add to 1, dips by about 3 dB in the middle of such a fade, while equal power keeps the level even (Fink, Holters, and Zölzer, 2016). On two sides that are alike, equal power swells by up to 3 dB in the middle. Equal power is the common choice when the correlation is not known (same source).
8. **The fade's length is `crossfade`, held to half the loop,** and to the audio there is on the side the seam rules choose. A `crossfade` of 0 ms is no fade: the read jumps from `end` to `start`.
9. **Restarts fade.** A trigger that restarts a read that sounds fades the old read out over 5 ms, equal-power, while the new one starts. The jump of a phase cable is not faded: the cable's own phase rules hold ([live patching](live-patching.md), rule 9, fades what a changed phase drives). *Why:* a restart is a jump in the read, and a jump clicks.
10. **The output is the read times `level`.** `level` is smoothed over 10 ms. The output is not clipped, as on any module (ADR-0007); a recording that is louder than 1 stays louder.

### Channels and data

11. **A stereo recording makes the reader stereo.** The `audio` slot is a slot that widens: when it holds two channels, the compiler runs the reader as two copies, as it does for a stereo cable into a per-channel input ([stereo](stereo.md), rule 2, which this extends). Copy 0 reads channel 0 and copy 1 channel 1. A stereo cable into `pitch` or `trigger` makes the reader stereo too, and a mono recording then plays the same in both copies, each at its own side's pitch. *Why:* width must still follow from the patch alone, and a slot is part of the patch.
12. **The slot holds up to 60 seconds and 2 channels, within the patch's limits.** The smaller bound wins: a minute of stereo audio at 48 kHz in 24 bits is about 17 MB before FLAC, so a patch's 10 MB of audio files ([limits](module-data.md#limits)) may refuse a long file before the slot does. Both refusals use the words of [adding past a limit](module-data.md#adding-past-a-limit). Longer recordings are for the File streamer (MT-SAMPLE-08). *Why:* the limits are hard, with no question and no override ([ADR-0064](../adr/0064-audio-in-a-patch-has-hard-limits.md)), so every patch the app makes opens on every computer.
13. **Keep with patch** is a switch in the inspector's `audio` row, not a parameter: it cannot be modulated or mapped. On, the slot is saved as any buffer slot is: as FLAC in the patch's `.audio` folder ([module data](module-data.md#saving), ADR-0063). Off, the audio is not written, and the slot is written with `kept: false`. The audio still plays and counts toward memory while the patch is open, but not toward the files of the patch. Turning it on or off is one undo step. *Why:* a player may use a sound they may not share; the patch can still be shared, without it.
14. **Rights.** The reader needs each audio file to state its own title, author, licence, and source, which [module data](module-data.md) does not hold yet. Until it does, no module a player can add has an audio slot (`no_shipped_module_has_an_audio_slot`), so the reader is built and tested with `--test-modules` and offered to players only once that work lands. *Why:* a patch's licence never covers the audio in it, and a player must see what they may do with a sound before they share it.
15. **Before a patch with audio opens,** the app looks at its files and refuses one past a limit, before the old patch goes ([before a patch opens](module-data.md#before-a-patch-opens)). Nothing about this is new for the reader.

### Tests

16. **The reference harness checks the reader** at block sizes 1, 77, and 512 ([module test harness](module-test-harness.md)), in Loop with no cable, with a phase cable, and with a pitch cable, and in One shot with triggers, one of them while a play sounds.
17. **The seam check.** For a loop cut where the recording jumps, the largest step from one output sample to the next, through the seam and the fade, is at most $\sqrt{2}$ times the largest step of the recording itself within one fade's length of `start` and of `end`. The same at block sizes 1, 77, and 512. *Why $\sqrt{2}$:* equal power may swell by that much on alike material (rule 7); a click is many times larger.
18. **The usual module tests hold:** no allocation in `process` (`no_alloc.rs`), `param_glide`, `copy_state_from`, normals, the own phase (`own_phase.rs`), and a help page and a module sheet.

## Acceptance criteria

- [ ] A reader with a WAV file and no cables plays it at its own speed, looped, at any engine rate (rule 3).
- [ ] A Clock's bar phase into `phase` plays the loop once per bar, and a tempo change follows (Loop).
- [ ] One shot: a trigger plays the sound once, a second trigger mid-play restarts it with no click, and a pitch cable tunes each hit (One shot, rule 9).
- [ ] A phase cable drives the reader in both modes, and the port and the inspector say what the unplugged input plays in each (ADR-0066).
- [ ] The seam check passes at block sizes 1, 77, and 512, for audio before `start`, after `end`, and neither (rules 7, 8, and 17).
- [ ] A stereo file gives a stereo cable with nothing patched, each side its own channel (rule 11).
- [ ] Save and reopen: the same audio plays. Keep with patch off: the reopened slot is empty and says so, and the markers are kept (rule 13).
- [ ] A missing file and an unreadable one say so in the inspector, and Load fixes them (In the inspector).
- [ ] A search for "sampler" and one for "sample" find the reader (The module).
- [ ] The waveform shows the two markers with knob twins, the playhead, and the crossfade band (The waveform).
- [ ] No allocation in `process`, and the tests of rule 18 pass.
- [ ] An example patch, `examples/patches/loop-from-a-file.ron`, plays a loop rendered from one of our own patches, with how it was made in its credit, and wiring notes in its description and help page.

## Out of scope

- A Buffer module that readers name, and sharing one buffer between modules that write it: with recording ([#311](https://github.com/brylie/LoomDSP/issues/311), ADR-0069).
- A band limit or a choice of interpolator: with the Quality trait.
- Position in seconds, slices (MT-SAMPLE-04), zones (MT-SAMPLE-05), time stretch (MT-SAMPLE-07), and playing from disk (MT-SAMPLE-08).
- Reading backwards, and ping-pong loops.
- A crossfade curve that the player picks.
- Editing audio: the waveform only sets markers ([module data](module-data.md#out-of-scope)).

## Sources

- M. Fink, M. Holters, and U. Zölzer, "Signal-Matched Power-Complementary Cross-Fading and Dry-Wet Mixing", *Proceedings of the 19th International Conference on Digital Audio Effects (DAFx-16)*, Brno, 2016: equal-power fades for uncorrelated signals and equal-gain fades for correlated ones, and why each is a rule of thumb.
- E. Catmull and R. Rom, "A Class of Local Interpolating Splines", in *Computer Aided Geometric Design*, Academic Press, 1974: the 4-point cubic.
- O. Niemitalo, *Polynomial Interpolators for High-Quality Resampling of Oversampled Audio*, 2001: the error of the 4-point cubic.
- C. Roads, *The Computer Music Tutorial*, MIT Press, 1996: sampling and looping.
