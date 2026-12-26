# Buffer Reader Specification

How a player loads a recording into a module and plays it: looped by a phase, or once from a trigger.

- **Kind:** living specification.
- **Status:** Agreed, 2026-12-05. Being built: the read in `kudelma-dsp` is built, and so is the module in Loop, mono, as a test module (rule 18). One shot, stereo, and the app's parts are not. Until stereo is built, a stereo recording plays its left channel, and the `audio` row says so ("1.00 s, stereo, left channel plays"). Every criterion left unticked is not built yet.
- **Decisions behind it:** [ADR-0069](../adr/0069-a-buffer-reader-owns-its-audio.md) (a reader owns its audio; a Buffer module that readers name comes with recording) and [ADR-0070](../adr/0070-a-module-can-widen-by-its-audio.md) (a stereo recording makes its module stereo). It builds on [ADR-0042](../adr/0042-unpatched-phase-inputs-are-wired-for-the-player.md) (the own phase), [ADR-0066](../adr/0066-a-patched-phase-cable-always-wins.md) (a patched phase cable always wins), [ADR-0032](../adr/0032-module-data-in-typed-slots.md) and [ADR-0060](../adr/0060-loaded-audio-keeps-its-original.md) (audio in typed slots, which keeps its original), [ADR-0063](../adr/0063-audio-in-a-patch-is-flac.md) (FLAC), [ADR-0064](../adr/0064-audio-in-a-patch-has-hard-limits.md) (hard limits on a patch's audio), [ADR-0020](../adr/0020-inferred-channel-count.md) (inferred widths), [ADR-0043](../adr/0043-unpatched-means-normalled.md) (unpatched means normalled), and [ADR-0035](../adr/0035-pure-dsp-algorithms-in-loom-dsp.md) (pure algorithms).
- **Use case and requirements:** FR-LIB-15 (a sampler), FR-LIB-19 (module data), FR-FILE-11 (sizes). Catalogue entries [MT-SAMPLE-01 and MT-SAMPLE-02](../product/module-catalogue.md); the reader fills the Sound source role (`core.role.source`).
- **Builds on:** [Module data](module-data.md) (buffer slots, files, limits, the look before a patch opens, undo, the clipboard), the plain buffer path that every voice and stereo copy shares ([#1055](https://github.com/brylie/LoomDSP/pull/1055), `Controller::copy_data`), [Oscillators](oscillators.md) (the own phase and the pitch rules), [Stereo cables](stereo.md) (copies per side, rule 6), [Polyphony](polyphony.md) (voices), [Panel widgets: Waveform](panel-widgets.md#waveform), [Live patching](live-patching.md) (rule 9, the 5 ms ramp).
- **Background:** [Playing recorded audio](../learn/playing-recorded-audio.md) explains reading by phase, why a loop on a clock changes pitch, why the seam clicks and what a crossfade does, and why a recording played faster aliases. [Audio in a patch](../learn/audio-in-patches.md) explains where the audio is kept.
- **Prior art:** hardware and software samplers play a recording from a start to an end, loop it with a crossfade, and start it from a key or a trigger. Some modular systems drive a sampler from a phase input, so a clock's phase plays it in time. We take these conventions, not any product's design, names, or panel.
- **Issues:** [#836](https://github.com/brylie/LoomDSP/issues/836). The waveform on the tile is [#288](https://github.com/brylie/LoomDSP/issues/288). Recording into a buffer is [#311](https://github.com/brylie/LoomDSP/issues/311). The rights of each audio file are A4b.
- **Code:** the read, the seam, and the fades are `SampleRead` in [`crates/kudelma-dsp/src/sample_read.rs`](../../crates/kudelma-dsp/src/sample_read.rs), with the 4-point cubic `interpolate::catmull_rom`, which the delay line also uses. The module is `READER` in [`crates/kudelma-modules/src/sample.rs`](../../crates/kudelma-modules/src/sample.rs), with the markers' hold (rule 4); its smoothers are `Smoothed64` in `kudelma-rt`. Its tests are in `crates/kudelma-modules/tests/buffer_reader.rs` and `src/sample/tests.rs`. Still to build:
  - One shot, in the module and in `sample_read.rs`, and the module's stereo;
  - in `kudelma-patch`, `Written::Buffer` and `PatchBuffer` with `file` made optional, and `name`, `channels`, and `kept`;
  - the per-place Keep flag, the controller's edit that turns it, and its place in the count;
  - in the registry, the checks for a slot that widens and for the Keep switch;
  - in `kudelma-core`'s compile, width inference that reads a slot's `channels` (ADR-0070).

## Goal

> I add a Buffer Reader, press Load audio file in the inspector, and pick a drum loop. I patch the bar phase of a Clock into its phase and its output to Audio Out: the loop plays in time, and when I change the tempo it follows. I drag the end marker to cut the loop to two beats, and the seam stays smooth. I save the patch, open it the next day, and hear the same loop.

> On another reader I pick One shot, load a snare, and patch a trigger from a step sequencer. Each step plays the snare once. A pitch cable from the sequencer tunes each hit.

## Behaviour

### The module

`core.sample.reader` ("Buffer Reader") is in the category Sample, in the Sources family. It fills the Sound source role, so it can stand in an instrument's Source slot in place of an oscillator.

Its description is: "A simple sampler: plays a recording loaded from a file, looped by a phase or once from a trigger." The module browser matches every word of a query against the name, ID, category, and family first, and then against the description ([`search`](../../crates/kudelma-app/src/browser.rs)). So "sample" finds the reader by its ID and category, and ranks it with those matches. "sampler" is in none of those fields, so it finds the reader by its description, ranked after the modules that match in a field. *Why:* the first play test searched for "sampler" and found nothing. Search words of their own are not needed for this.

| | Name | Signal | Channels | With no cable | What it does |
|---|---|---|---|---|---|
| Input | `pitch` | pitch | `Downmix` | 0, the recording's own speed | Sets the speed and pitch of the own phase, at 0.1 per octave. |
| Input | `phase` | phase | `Downmix` | own phase | Where to read, from 0 at `start` to 1 at `end`. A cable replaces the own phase, in every mode. |
| Input | `trigger` | trigger | `Downmix` | 0 | A rising edge starts the own phase again from `start`: in Loop, the loop; in One shot, one play. Its description leads with this, then "Ignored while Phase has a cable." |
| Output | `out` | audio | `PerChannel` | | The recording, at the set level. Mono or stereo as the recording is (rule 15). |

The inputs follow [stereo](stereo.md) rule 4: none is `PerChannel`, so a stereo cable never makes the reader stereo, and both sides of a stereo reader play at one pitch and one phase. A voice bundle into any input runs the reader once per voice ([polyphony](polyphony.md), rule 4).

| Knob | Range | Default | Shown as | What it does |
|---|---|---|---|---|
| `mode` | Loop, One shot | Loop | its choice | What the reader plays while `phase` is unplugged (below). A select list. |
| `start` | 0 to 1 | 0 | `25%` | Where the read starts, as a percent of the recording length. At or past `end`, the loop is the one sample at the lower of the two (rule 6). |
| `end` | 0 to 1 | 1 | `75%` | Where the read ends, as a percent of the recording length. |
| `crossfade` | 0 to 100 ms | 10 ms | `10 ms` | In Loop, the fade across the seam. In One shot, the fade out before `end`. Its one description covers both modes (Words). |
| `tune` | -48 to 48 semitones | 0 | `+3 st` | As on an oscillator. |
| `octave` | -10 to 10 octaves | 0 | `-1 oct` | As on an oscillator. |
| `level` | Off, then -60 to +6 dB | 0 dB | `-12 dB`, `Off` | The output level. At the lowest setting it is Off: silence, shown and spoken as `Off`. |

The panel shows them in that order, under the waveform.

| Data slot | Label | Kind | What it holds |
|---|---|---|---|
| `audio` | Audio | buffer, 1 or 2 channels, up to 60 s, widens (rule 15), with a Keep with patch switch (rule 17) | The recording. Empty by default, and then the reader is silent. |

| Display | What it shows |
|---|---|
| `playhead` | Where the read is now, as a share of the recording, from 0 to 1. While nothing plays (an empty slot, or One shot before a trigger or after its end) it reads -1, and the playhead is hidden. |

### Loop

| What is connected | The read follows |
|---|---|
| Nothing | Its own phase, which plays the recording at its own speed, from `start` to `end`, again and again. |
| `pitch` | Its own phase, faster or slower: at pitch 0.1 an octave higher and twice as fast. |
| `phase` | The cable. `pitch`, `tune`, `octave`, `trigger`, and `mode` do nothing, as on an oscillator. A Clock's bar phase plays the loop once per bar, so it follows the tempo, and its pitch follows too. |

- The read place is $p = s + \varphi L$, in samples, where $s$ is the lower of the two markers' places, $e$ is `end`'s, and $L = \max(e - s,\ 1)$ is the loop's length (rules 4 and 6). With the markers in order, $s$ is `start`'s place. It is read between samples by the 4-point cubic (rule 8).
- The own phase rises at a step of $2^{10v} / L$ per sample, where $v$ is `pitch + tune / 120 + octave / 10`. So the read moves $2^{10v}$ samples each sample, whatever the markers. At $v = 0$ the recording plays at its own speed, whatever the engine's rate, because the slot holds the audio converted to that rate ([module data](module-data.md#another-sample-rate)).
- A trigger starts the own phase again from 0, and the old read fades out (rule 12). With a phase cable, a trigger does nothing.
- These are switched inputs ([ADR-0043](../adr/0043-unpatched-means-normalled.md), [ADR-0066](../adr/0066-a-patched-phase-cable-always-wins.md)): `mode` says, for each choice, what the unplugged `phase` plays (`ParamSpec::unplugged`), and the module tells a cable from the default with `io.uses_default`. The normals test lists the reader.

### One shot

While `phase` is unplugged:

- Nothing plays until a trigger. Then the read goes from `start` to `end` once, at the speed of the own phase, and stops. After it, the output is 0.
- The play starts at full level, so a hit keeps its attack.
- `pitch`, `tune`, and `octave` set the speed, as in Loop. A pitch cable tunes each hit.
- Over the last `crossfade` of the play, the read fades out with the weight $\cos(\tfrac{\pi}{2} t)$, so a sound cut before its end does not click. The fade is at most half the play. At 0 ms the play stops at `end` with no fade.
- A trigger while a play sounds starts a new play from `start`, and the old play fades out (rule 12).

With a phase cable, `mode` does nothing: the cable drives the reader as in Loop, with the loop's seam (rule 9), in both modes ([ADR-0066](../adr/0066-a-patched-phase-cable-always-wins.md)). A cable that keeps wrapping loops the sound. A cable that rises once and then holds plays it once and then holds one sample's value (rule 13). For a sound that ends in silence, use One shot with a trigger.

### The loop seam

Over the last `crossfade` of each cycle, or the first, the reader plays two places at once and fades from one to the other, so the jump from `end` back to `start` continues the same sound. Rule 9 gives the whole algorithm. In short:

- **The fade needs audio on one side of the loop:** before `start`, or after `end`. The side with more room, up to one `crossfade`, takes it. With audio before `start`, the fade is at the end of the loop: the audio before `end` fades out while the audio before `start` fades in. With audio after `end`, the fade is at the start of the loop: the audio after `end` fades out while the audio after `start` fades in.
- **Less room makes a shorter fade.** With no room on either side, the loop wraps hard, with no fade. So the default markers, 0 and 1, wrap hard: a drum loop trimmed in another program keeps its downbeat whole.
- The fade is at most half the loop, so a short loop never fades over itself.
- The first pass from `start`, after a reset or a trigger, is not faded in.
- With a phase cable, the fade is placed by the phase, as with the own phase.

### In the inspector

- The `audio` row has **Load audio file** and **Clear audio**. Their accessible names add the module's name as its tile shows it: `Load audio file, Buffer Reader`. The row says the file's name, length, channels, and rate, as every buffer slot does ([module data](module-data.md#loading-audio-into-a-slot)). The file dialog shows WAV and FLAC files.
- Below it, a **Keep with patch** switch, on by default (rule 17).
- Under the rows, the amount line, as on every module with an audio slot: `Patch audio: 3.2 MB of 10 MB`.
- While a phase cable is connected, `mode` is greyed. It still shows its choice, and its hover text says why.
- Load audio file, Clear audio, Keep with patch, and each drag of a marker are one undo step each.

### Words

| Where | Text |
|---|---|
| The `audio` row, empty | No audio. Press Load audio file to choose one. |
| The `audio` row, Keep with patch off, after the patch opens | Not kept with the patch: load "drums.wav" again to hear it. With no name: Not kept with the patch: load the file again to hear it. |
| The `audio` row, a missing file | Missing: drums.wav. Press Load audio file to choose it again. |
| The `audio` row, a file that cannot be read | Could not read: drums.wav (its reason). Press Load audio file to choose another. |
| Keep with patch, its description | Saves the audio with the patch. Turn it off for audio you may not share: the patch then keeps the reader's settings and the file's name, and the audio is not saved. You can turn it on again before you save. |
| The status bar, on opening a patch with a reader whose audio is not kept | Buffer Reader "Loop": its audio "drums.wav" is not kept with this patch. Load it again to hear it. With no name, it leaves out the name. For several: 3 Buffer Readers keep no audio with this patch. Load their audio again to hear them. |
| The status bar, when Load audio file or Clear audio changes the width | Buffer Reader is now stereo. / Buffer Reader is now mono. |
| `crossfade`, its description | Fades the join where the loop ends and starts again. In One shot, it fades out before the end. |
| The `phase` port, unplugged, in Loop | Not connected, runs at its own speed, looped. |
| The `phase` port, unplugged, in One shot | Not connected, plays once from each trigger. |
| The `phase` port, with a cable | Drives the module in every mode. |
| `trigger`, `pitch`, `tune`, `octave`, and `mode`, while a phase cable is connected | Not used while a phase cable is connected. |
| Spoken on the waveform, in Loop | Buffer Reader audio, drum loop, 2.0 seconds, stereo. Loop from 25% to 75%. |
| Spoken on the waveform, in One shot | Buffer Reader audio, snare, 0.4 seconds, mono. Plays once from 0% to 100%. |
| Spoken on the waveform, empty | Buffer Reader audio, empty. |
| Spoken on the waveform, Keep with patch off and no audio | Buffer Reader audio, not kept with the patch: drums.wav. With no name: Buffer Reader audio, not kept with the patch. |
| Spoken on the waveform, `start` not below `end` | Loop is empty: start is not below end. |

- "Buffer Reader" in these words is the module's name as its tile shows it, and "Loop" the tile's own name.
- "drum loop" and "snare" are the slot's `name`, the file the audio came from, without its extension, cleaned and cut as [a name in a message](module-data.md#names) is. With no `name`, as in a patch from another program, they are the name of the file the patch names.
- "drums.wav" in the row is the slot's `name` too, and a missing file names that file in its hover text.
- Every place that names the speed says "own speed".

### The waveform

The tile shows the slot's audio on a Waveform ([panel widgets](panel-widgets.md#waveform)), above the knobs. What the reader gives it:

- **Two markers,** `start` and `end`, bound to those parameters. Each has a twin, the parameter's own knob on the same panel, so a keyboard and a screen reader reach each value in one place with typing (panel widgets, rule 10). When `start` is not below `end`, both markers draw in the warning role.
- **A playhead,** from the `playhead` display value. Hidden while it reads -1.
- **The crossfade as a band,** where the fade is (rule 9): at the end of the loop, or at its start. In One shot, at the end of the play. With no fade, or a `crossfade` of 0 ms, no band.
- **Empty,** the waveform draws a flat line with the row's words, and hides the markers and the playhead. **With Keep with patch off and no audio,** it shows the line `Not kept with the patch: drums.wav`, or `Not kept with the patch` with no name, so a silent reader says why without being selected.
- No loop points apart from `start` and `end`, and no slice points.
- **Until the Waveform is built** ([#288](https://github.com/brylie/LoomDSP/issues/288)), the tile shows the file's name, length, and channels in its place, as `drums.wav, 2.0 s, stereo`, and the empty and unkept lines above.

### Channels

A mono or stereo recording. A stereo recording makes the reader stereo: it runs as two copies, and each copy reads its own channel, at one pitch and one phase. The width comes from the patch, not from the audio as it loads, so opening a patch never changes a width (rule 15).

### In the patch file

The slot is written as any buffer slot is ([module data](module-data.md#in-the-patch-file)), with `channels: 2` when it holds stereo, and `name`, the name of the file the audio came from, so the row and a screen reader can say it after the patch opens again. `name` is text to show, never a path. With Keep with patch off, the slot is written with `kept: false`, `name`, and its channels, and with no audio:

```ron
PatchModule(id: 4, kind: "core.sample.reader@1", params: {"start": 0.25, "end": 0.75}, data: {
    "audio": Buffer(file: "Loops.audio/a-4-audio.1.flac", name: "drum loop.wav", channels: 2),
}),
PatchModule(id: 5, kind: "core.sample.reader@1", data: {"audio": Buffer(kept: false, name: "snare.wav")}),
```

## Rules

### Owning the audio

1. **A reader owns its audio.** The `audio` slot holds it, and nothing else names it. Two readers that load one file share its memory by `Arc`, as places that name one file already do. The count still counts the file once for each place, so two readers of a 6 MB loop count 12 MB against the patch's files ([one count](module-data.md#one-count)). *Why:* one module that loads and plays is what a player needs to hear a sound; a Buffer module that readers name needs rules for delete, undo, paste, and sub-patches that are best made with recording in view (ADR-0069).
2. **The slot takes the plain buffer path.** It is no wavetable slot, so nothing is noted or built for it. `Controller::engine_value` and `copy_data` hand every voice and stereo copy the slot's `Arc`, `SwapData` swaps a new one in at a block's edge, and the old buffer goes back to the control thread to be freed ([module data](module-data.md#reaching-the-audio-thread)). The reader reads it with `PortIo::buffer`, lent for one call. *Why:* no new path reaches the engine.

### Reading

3. **The own phase follows the oscillator rules 2 to 6** ([oscillators](oscillators.md#rules)): a cable replaces it, it holds while a cable is connected, the knobs are read every sample with no smoothing, a wild pitch runs it at its largest step and the read comes back with a normal pitch, and a reset starts it from 0. It is a `Phasor`, read as `f64` with `Phasor::phase` and moved with `advance` (its `tick` gives `f32`, rule 7). Its step is limited to `MAX_STEP`, 0.49 of the loop per sample. Oscillator rule 1 does not hold: the reader's step is $2^{10v} / L$, not a Phase Generator's. As oscillator rule 5 says, a pitch that is not a number also runs at the largest step: the module maps it so before the read, whose own guard stops on a speed that is not a number. *Why:* the same rules everywhere a phase runs.

   **A departure from [ADR-0042](../adr/0042-unpatched-phase-inputs-are-wired-for-the-player.md), checklist item 2,** which asks every module with an own phase to run the shared code in `own_phase.rs` and write no second phasor. The reader runs its own `Phasor`. *Why:* item 2 exists so an own phase matches a Phase Generator in front, bit for bit, and a step of $2^{10v} / L$ cannot match one; the shared `PitchedPhase` and `split` step by a frequency in Hz. The reader still reuses `PITCH_PORT`, `PHASE_PORT`, `TUNE_PARAM`, and `OCTAVE_PARAM` from `own_phase.rs`, and tells a cable from the own phase with `io.uses_default`, as `split` does. `own_phase.rs` still checks it (rule 22).
4. **The markers are whole samples, smoothed over 10 ms.** `start`'s target is $\mathrm{round}(\mathtt{start} \cdot N)$ and `end`'s is $\mathrm{round}(\mathtt{end} \cdot N)$, where $N$ is the slot's frames; $s$ and $e$ follow their targets over 10 ms, read every sample. The module smooths them itself: `start`, `end`, and `crossfade` set no `smooth` in the descriptor, so the engine does not glide an assigned base, and a large move still reaches the jump test as one step ([modulation](modulation.md), rule 7). A target that moves by more than 10 ms of the recording in one sample ($\mathrm{rate} / 100$ samples) is not smoothed: the marker jumps to it. *Why whole:* at pitch 0 the read then starts on a whole sample and moves one sample each sample, so it stays on whole samples to within `f64` rounding (rule 7), where the cubic's loss of treble, largest halfway between samples, is negligible. *Why the jump:* smoothing a large move would sweep the read through the recording, a scratch of up to 90 times the speed; a jump with a fade (rule 12) is quieter.
   - **The jump test** compares a new target with last sample's target.
   - **A marker jump or a move outside the loop starts a fade at most once in each 5 ms** (rule 12); new audio, a trigger, and a falling cable's first wrap are never held. A jump that must wait leaves the marker gliding to its old target, and the new target waits. At the first sample the 5 ms allow, the marker jumps only if the latest target is still more than 10 ms of the recording from the marker's place then; otherwise it glides to it. A trigger releases a waiting jump: the markers move to their targets under the trigger's own fade.
   - **A limit:** a wrap during a glide (rule 5) leaves the read off whole samples, so the cubic softens the treble a little until a trigger, a reset, or a jump puts it back on them.
5. **A marker move keeps the read where it is.** With the own phase, each sample where $s$ or $e$ changed, the phase is set again so that $p$ stays put: $\varphi' = (p - s') / L'$. $p$ moves only when it is now outside the loop: in Loop it wraps into it; in One shot, a $p$ past `end` ends the play, and one before `start` goes to `start`. Each such move, and each marker jump (rule 4), with the own phase or a cable, fades from the old read to the new (rule 12). A wrap that must wait plays on in the loop it was in, and moves into the new loop with one fade at the next allowed sample. With a phase cable, a smoothed marker move sweeps the read, as a phase-driven read means. *Why:* a phase that stays a share of the loop would move the read with every marker, and the player would hear a scratch.
6. **`start` stays below `end`.** When the two knobs cross or meet, $L$ is 1: the loop is the one sample at the lower of the two, as $s$ is the lower marker's place in the read, the rebase (rule 5), and the seam (rule 9). The loop's top is $s + L$ wherever the rules say $e$, so crossed markers play the sample at the lower one. It stays continuous as smoothed markers cross. The module holds this in code, and the knobs move freely. The waveform and a screen reader say so (Words). An empty slot has $N = 0$ and plays silence. *Why:* a range that is empty or upside down must still play something defined, and a knob that refuses to move is worse.
7. **The read place is `f64`.** $p$, $s$, $e$, and the own phase are `f64`, so a read 60 s into a recording at 192 kHz is still exact to far below a sample. A phase cable is `f32`: its read place is exact to $2^{-24} L$, which is 0.17 samples at 60 s and 48 kHz, and 0.69 at 192 kHz. A long recording driven by a cable gets that much jitter, heard as faint noise on a pure tone; the own phase has none. Moving the own phase rounds it by at most half an `f64` step of $\varphi$ each sample, so a 60 s loop at 192 kHz drifts by at most about 0.4 samples an hour. *Why:* an `f32` place resolves only a quarter sample 60 s in.
8. **Between samples, Catmull-Rom,** the 4-point cubic Hermite with central-difference slopes, as `kudelma-dsp`'s delay line reads ([`interpolate.rs`](../../crates/kudelma-dsp/src/interpolate.rs), [delays and interpolation](../learn/delays-and-interpolation.md)). It reads one sample before the place and two after. Which samples:
   - **With a fade, or away from the seam,** each read takes its real neighbours in the recording, and 0 past either end of it.
   - **With no fade,** the neighbours wrap within the loop's whole samples, those at or after $s$ and below $s + L$: a neighbour past either end reads the one a whole cycle of those samples away. With whole markers, that is the sample $L$ before or after it. So a hard wrap reads one cycle with no edge in its stencil, and a glide that leaves the markers off whole samples reads nothing outside the loop.

   There is no band limit: played above its own speed, a recording with treble aliases, and played at any speed other than its own, the cubic leaves faint images of the audio's highs. The explainer says why and what to expect. *Why:* the usual default for samplers, cheap, smooth, and already in `kudelma-dsp`. A choice of a better interpolator comes with the catalogue's Quality trait: when it is built, it follows [DSP algorithms, Quality](dsp-algorithms.md#quality), Standard this cubic and High the 6-point Lagrange read the delay line uses.

### The seam and fades

9. **The seam.** The output is a function of $\varphi$, $s$, $e$, and the fade's length, with two pieces of state that follow from $\varphi$ alone: the side of the fade, and whether the read has wrapped since it started. So the own phase and a phase cable that give the same $\varphi$ give the same output, at every block size. Each sample:
   1. $C$ is `crossfade` in samples of the recording (rule 11). Each side has a fade of its own length: before `start`, $F_b = \min(C,\ L/2,\ s)$; after `end`, $F_a = \min(C,\ L/2,\ N - e)$.
   2. **The side** is chosen again only while $\varphi$ is in neither side's window: $\varphi \ge F_a / L$ and $\varphi < 1 - F_b / L$. It is the side with the longer fade, and before `start` when they are equal. A reset, a trigger, new audio, and a change of source choose it at once. A jump, a move outside the loop, and a held release choose the side at once for the read that fades in. *Why:* a side that changes in the middle of a fade steps the output.
   3. $F$ is the chosen side's fade, worked out again each sample, so it follows the smoothed markers with no step. Below one sample there is no fade, and the loop wraps hard.
   4. **Before `start`:** where $u = e - p < F$, with $t = 1 - u / F$, the output is $\cos(\tfrac{\pi}{2} t)\,R(p) + \sin(\tfrac{\pi}{2} t)\,R(p - L)$.
   5. **After `end`:** where $u = p - s < F$ and the read has wrapped since it started, with $t = u / F$, the output is $\cos(\tfrac{\pi}{2} t)\,R(p + L) + \sin(\tfrac{\pi}{2} t)\,R(p)$. A read that has not wrapped yet plays $R(p)$ there: the first pass is not faded in. A falling read's first wrap, from `start` back round to `end`, before it has wrapped forward, would step from the audio at `start` to the fade at `end`: it is a jump, and fades as rule 12 says, while the old read goes on below `start` into the real audio there.
   6. Everywhere else, the output is $R(p)$.

   $R$ is the read of rule 8. A wrap is a step of $\varphi$ across 1, either way, as the phase helpers in `kudelma-dsp` find it. A reset, a trigger, and a new phase cable start a read that has not wrapped. *Why the room on one side:* the audio that leads into `start`, or follows `end`, is what makes the seam continue the same sound. *Why a hard wrap with no room:* a fade into silence takes the attack off a loop's downbeat at every pass.

   **A limit:** inside a seam window, the read that fades in sits at the other marker, so a marker that moves fast sweeps it, as a phase cable would.
10. **The loop crossfade is equal-power.** The audio that fades out is weighted by $\cos(\tfrac{\pi}{2} t)$ and the audio that fades in by $\sin(\tfrac{\pi}{2} t)$, for $t$ from 0 to 1 over the fade. Their squares add to 1. *Why:* the two sides of a loop seam are usually not correlated, and two uncorrelated signals add as power: equal gain, whose weights add to 1, dips by about 3 dB in the middle of such a fade, while equal power keeps the level even. On two sides that are alike, equal power swells by up to 3 dB in the middle. Equal power is the common choice when the correlation is not known (Fink, Holters, and Zölzer, 2016).
11. **The fade's length is recording time.** `crossfade` is a length of the recording, $C = \mathtt{crossfade} / 1000 \cdot \mathrm{rate}$ samples at the engine's rate, with `crossfade` in ms, smoothed over 10 ms like the markers. Played an octave up, a 10 ms fade passes in 5 ms. `crossfade` is always smoothed, never jumped: a jump in it moves no read, and would only step the fade. *Why:* the seam is a place in the recording, so a phase cable and the own phase place it alike, at any pitch.
12. **Restarts and jumps fade the old read out over 5 ms.** The old read fades with the weight $w = \tfrac{1}{2}(1 + \cos \pi t)$, for $t$ from 0 to 1 over 5 ms of output. It goes on at its own place and step, and keeps the markers, the fade, and the side it had when it began to fade, so the jump that started the fade does not move it too. It plays on in its own loop, with its own seam, and wraps in it. The one exception is the old read of a falling cable's first wrap (rule 9), which goes on below `start` into the real audio there.
    - **A trigger** that restarts a sounding read starts the new read at full level, so a hit keeps its attack. *Why:* a fade on the new read would soften every hit after the first.
    - **A marker** that jumps (rule 4), or moves the own phase's read outside the loop (rule 5), fades the new read in with $1 - w$ while the old fades out: a complementary crossfade, whose weights add to 1. *Why:* both reads play the same sound, often at the same place, so they are alike, and alike signals cross with equal gain (rule 10); a new read at full level would add the two and double the level for a moment. Only a trigger starts a new sound, whose attack must stay whole.

    - **New audio** in the slot drops the fading reads, as the old audio is gone, and fades the read in from silence with $1 - w$. With a trigger on the same sample, the new sound starts from `start` at full level. **A limit:** on a Load, an undo, or a Clear, the old audio steps to silence, as the engine hands it back at the swap and it is never freed on the audio thread.

    **Nested fades.** A fade that starts multiplies everything already sounding, the read so far and each fading read, by its own $w$. So a fading read's gain is its own fade-in, which goes on, times the $w$ of each fade since it was pushed, and the weights of a run of jumps still add to 1.

    **One fade at a time.** At most one fade starts on a sample, by this order: new audio, a trigger, a marker jump, a falling cable's first wrap (rule 9), then a move outside the loop (rule 5). A jump and a move outside the loop start one only once 5 ms have passed since the last; new audio, a trigger, and a falling cable's first wrap are never held.

    The reader holds at most two fading reads; one more drops the older, which ends at once with a step of the weight it had left. *Why:* a jump in the read clicks. *Why two:* the state stays fixed in size, and a third restart within 5 ms is rare.
13. **A phase cable's own jumps are not faded.** A cable that jumps, as a clock that resets, jumps the read, and that can click, as on an oscillator. [Live patching](live-patching.md) rule 9 fades a change of the patch, not a cable's signal. Because the output is a function of $\varphi$ (rule 9):
    - A falling cable plays the loop backward, smoothly through the seam. Its first wrap down, on the side after `end`, fades as a jump (rule 9). "Reading backwards" in Out of scope means the own phase.
    - A cable that holds still reads one place: a constant, at the value of the sample there. A cable that holds at 1 reads the place of 0, as a phase wraps, so it holds the sample at `start`.
14. **The output is the read times `level`.** `level` is smoothed over 10 ms, and Off is silence. The output is not clipped, as on any module (ADR-0007); a recording that is louder than 1 stays louder.

### Channels and data

15. **A stereo recording makes the reader stereo** ([ADR-0070](../adr/0070-a-module-can-widen-by-its-audio.md), [stereo](stereo.md) rule 6). The `audio` slot widens: when the patch says it holds two channels, the compiler runs the reader as two copies. Copy 0 reads channel 0 and copy 1 channel 1, both from the same `Arc`, at the same phase; copy 1 takes copy 0's state when it starts (stereo rule 25).
    - **The width is the channel count written in the slot's patch entry,** not the audio that is there now. It stays while the audio is unkept, missing, loading, or cannot be read, so opening a patch never changes a width.
    - **It changes only on Load audio file and Clear audio,** each an edit and one undo step, and the status bar says so (Words). A mono file makes the reader mono, and Clear audio makes it mono.
    - **A file whose channels differ from its entry's** is not loaded when the patch opens, as any file that [changed](module-data.md#what-the-look-found-is-what-opens): it is silent, and the width stays.
    - In an instrument's Source slot, a voice bundle runs the reader once per voice, and each voice is stereo inside as the slot says ([polyphony](polyphony.md), rule 4). Each voice has its own phase, fades, and playhead, and all share the slot's audio; the count counts the place once. The playhead shows voice 1 ([polyphony](polyphony.md), rule 9).
16. **The slot holds up to 60 seconds and 1 or 2 channels.** The checks of a load run in this order, as for every buffer slot ([module data](module-data.md#loading-audio-into-a-slot)):
    1. **Whether the file can be read:** its format, its channels, and its rate. A file with more than 2 channels cannot be read: `Could not load "drums.wav": it has 6 channels; use mono or stereo`.
    2. **The slot's length.** A longer file keeps its first 60 s, and the status bar says so as a warning, so a screen reader hears it: `Loaded "drums.wav" into "Buffer Reader": 60.00 s, stereo, kept the first 60.0 s of 95.0 s` ([limits](module-data.md#limits)). These are the words every buffer slot uses ([loading audio](module-data.md#loading-audio-into-a-slot)).
    3. **The patch's limits,** which refuse, with the words of [adding past a limit](module-data.md#adding-past-a-limit). A minute of stereo at 48 kHz is about 17 MB before FLAC, so a patch's audio files may refuse a long file that the slot would keep.

    A refused load changes nothing: the old audio stays, and it is no undo step. Longer recordings are for the File streamer (MT-SAMPLE-08). *Why:* the slot's length is the module's own limit, as for every buffer slot; ADR-0064's limits count bytes and memory, not length.
17. **Keep with patch** is a switch in the inspector's `audio` row, not a parameter: it cannot be modulated or mapped. It is on for a new reader. It belongs to the place, and a new Load audio file does not change it.
    - **On,** the slot is saved as any buffer slot is: as FLAC in the patch's `.audio` folder ([module data](module-data.md#saving), ADR-0063).
    - **Off,** the slot is written with `kept: false`, the name of the file the audio came from, and its channels, and with no audio, title, author, or licence ([module data](module-data.md#in-the-patch-file)). The audio is never written anywhere: not by a save, a recovery copy, or a save to the library. It still plays while the patch is open, and Duplicate, Copy and Paste, and the undo history carry it in memory within the session.
    - **The count:** unkept audio counts toward memory and places, and not toward the patch's files. **Turning Keep on** counts the audio as files first, and is refused past the limit ([adding past a limit](module-data.md#adding-past-a-limit)).
    - **Opening** a patch with unkept audio leaves the slot empty, says so in the row, on the tile, and in the status bar (Words), and keeps the markers and the width.

    *Why:* a player may use a sound they may not share; the patch can still be shared, without it, and the name lets them find the file again.
18. **Rights.** The reader needs each audio file to state its own title, author, licence, and source, which [module data](module-data.md) does not hold yet (A4b). Until it does, no module a player can add takes an audio file (`no_shipped_module_takes_an_audio_file` stays, and the shipped wavetable slots hold [built-in tables only](module-data.md#built-in-tables-only)), so the reader is registered with the test modules (`--test-modules`) and offered to players only once A4b lands. *Why:* a patch's licence never covers the audio in it, and a player must see what they may do with a sound before they share it.
19. **Before a patch with audio opens,** the app looks at its files and refuses one past a limit, before the old patch goes ([before a patch opens](module-data.md#before-a-patch-opens)). Nothing about this is new for the reader.

### Tests

20. **The reference harness checks the reader** at block sizes 1, 77, and 512 ([module test harness](module-test-harness.md)), in Loop with no cable, with a phase cable, and with a pitch cable, and in One shot with triggers, one of them while a play sounds and one within 5 ms of two others.
21. **The seam check.** For a loop with a fade, cut where the recording jumps, at pitch 0, the step from one output sample to the next, through the seam and the fade, holds $|\Delta y| \le \sqrt{2}\,D + \frac{\pi}{F}\,A + 10^{-6}$. $D$ is the largest step of the recording, and $A$ its largest absolute sample, within one fade's length of `start` and of `end`; $F$ is the fade in samples.
    - **The fixture** is a 440 Hz tone at 0.5 plus seeded uniform noise with a peak of 0.001, 54 dB below it, so the tone is well above $1/(4\,\mathtt{crossfade})$ for a 10 ms fade and the noise adds at most 0.002 to $D$. The loop is cut at the tone's opposite peaks: the last sample of the loop near +0.5 and the first near -0.5, so a hard wrap steps by about 1.0.
    - **The cases:** audio before `start`, audio after `end`, and a short room on one side. Each at block sizes 1, 77, and 512.
    - **A control:** the same cut with `crossfade` at 0 breaks the bound worked out for a 10 ms fade, so the check can fail.
    - **A hard wrap** has no fade and no bound: with the default markers, the output across the wrap is the recording read as a cycle, sample for sample.

    *Why this bound:* the step of $c\,a + s\,b$ is at most $(|c| + |s|)\,D \le \sqrt{2}\,D$ from the audio, plus $A(|\Delta c| + |\Delta s|)$ from the fade's own slope. The slope gives $\pi\sqrt{2} / (2F)$, and one sample's step adds up to $(\pi / 2F)^2$ more, so $\pi / F$ covers both. A click is many times larger: the control steps by about 1.0, against a bound of about 0.05.
22. **The shared module tests reach the reader.** While the reader is a test module (rule 18), `own_phase.rs`, `normals.rs`, `param_glide.rs`, `reset.rs`, `copy_state.rs`, and `no_alloc.rs` each add it by its ID, `core.sample.reader`, to the modules they walk; they do not walk the other test modules. Each gives a module with an audio slot a buffer made in code before it runs: one second of seeded noise plus a 440 Hz tone, mono and stereo, at the engine's rate. `copy_state.rs` uses the stereo buffer, as a stereo cable cannot widen the reader. A walk that meets an audio slot with no buffer fails, so no test skips the reader without a word.

## Acceptance criteria

- [x] A reader with a WAV file and no cables plays it at its own speed, looped, at any engine rate, and at pitch 0 its output is the recording to within rounding (rules 3 and 4). Test: `it_plays_the_recording_at_its_own_speed`, at 44.1, 48, and 96 kHz.
- [x] A Clock's bar phase into `phase` plays the loop once per bar, and a tempo change follows (Loop). Test: `a_bar_phase_plays_one_loop_per_bar`.
- [ ] One shot: a trigger plays the sound once at full level from its first sample, a second trigger mid-play restarts it with no click and keeps its attack, a third within 5 ms keeps the state fixed in size, and a pitch cable tunes each hit (One shot, rule 12).
- [ ] A phase cable drives the reader in both modes, and the port and the inspector say what the unplugged input plays in each (ADR-0066). The read in `kudelma-dsp` takes $\varphi$ as `f64` from either source, and a cable that carries the own phase's values, rounded to `f32`, plays the own phase's output to within the limit of rule 7 (rule 9).
- [x] Moving `end` with the own phase leaves the read where it is; a marker jump past 10 ms of recording fades from the old read to the new with no step in level, with the own phase and with a cable (rules 4, 5, and 12). Tests: `a_small_marker_move_keeps_the_read_in_place`, `a_marker_jump_fades`, `an_assigned_marker_still_jumps`, and the hold's tests in `sample/tests.rs`.
- [x] The seam check passes at block sizes 1, 77, and 512, for audio before `start`, after `end`, short room, and the default markers, which wrap hard (rules 9 and 21). Tests: `the_seam_holds_through_the_module` and `the_default_markers_wrap_hard`.
- [ ] A stereo file gives a stereo cable with nothing patched, each side its own channel. Load audio file and Clear audio change the width as one undo step each, with the status line; opening the patch with its audio missing or unkept keeps the width (rule 15).
- [ ] A file over 60 s keeps its first 60 s with the status line, one with 6 channels cannot be read, and a refused load keeps the old audio (rule 16).
- [ ] Save and reopen: the same audio plays. Keep with patch off: no audio is written by a save, a recovery copy, or a save to the library; the reopened slot is empty, names the file, says so in the row, on the tile, and in the status bar, and keeps the markers and the width. Turning Keep on past the patch's files limit is refused (rule 17).
- [ ] A missing file and an unreadable one say so in the inspector with what to do, and Load audio file fixes them; an empty slot says so in the row, on the tile, and to a screen reader (Words).
- [ ] The waveform shows the two markers with knob twins, the playhead, and the crossfade band, and crossed markers in the warning role (The waveform). Until [#288](https://github.com/brylie/LoomDSP/issues/288) lands, the tile shows `drums.wav, 2.0 s, stereo` in its place.
- [x] No allocation in `process`, and the tests of rule 22 pass with the reader in them. Tests: `every_module_never_allocates`, and the walks. `reset.rs`, `copy_state.rs`, and `normals.rs` put `start` at 25% and `end` at 75% and fail if the reader's output is constant. `own_phase.rs` keeps the default markers and checks that the own phase moves the output and that a phase cable replaces it. `param_glide.rs` walks `level`, the one parameter the engine glides.
- [ ] A search for "sampler" and one for "sample" find the reader (The module). Waits for A4b.
- [ ] The reader has a help page from `kudelma modules --markdown`. Waits for A4b.
- [ ] An example patch, `patch-library/patches/loop-from-a-file.ron`, plays a loop rendered from one of our own patches, with how it was made in its credit, and wiring notes in its description and help page, and loads with the shipped registry. Waits for A4b.

## Out of scope

- A Buffer module that readers name, and sharing one buffer between modules that write it: with recording ([#311](https://github.com/brylie/LoomDSP/issues/311), ADR-0069).
- A band limit or a choice of interpolator: with the Quality trait, which follows [DSP algorithms, Quality](dsp-algorithms.md#quality) when it is built.
- Position in seconds, slices (MT-SAMPLE-04), zones (MT-SAMPLE-05), time stretch (MT-SAMPLE-07), and playing from disk (MT-SAMPLE-08).
- Reading backwards with the own phase, and ping-pong loops. A falling phase cable plays backward already (rule 13).
- A crossfade curve that the player picks.
- Editing audio: the waveform only sets markers ([module data](module-data.md#out-of-scope)).

## Sources

- M. Fink, M. Holters, and U. Zölzer, "Signal-Matched Power-Complementary Cross-Fading and Dry-Wet Mixing", *Proceedings of the 19th International Conference on Digital Audio Effects (DAFx-16)*, Brno, Czech Republic, 2016, in the [DAFx paper archive](https://dafx.de/paper-archive/details/gUO-U6xEDk0Z_m4S-PivJQ). Equal-power fades for uncorrelated signals and equal-gain fades for correlated ones, and why each is a rule of thumb.
- E. Catmull and R. Rom, "A Class of Local Interpolating Splines", in *Computer Aided Geometric Design*, Academic Press, 1974: the 4-point cubic.
- O. Niemitalo, *Polynomial Interpolators for High-Quality Resampling of Oversampled Audio*, 2001: the error and the images of the 4-point cubic.
- C. Roads, *The Computer Music Tutorial*, MIT Press, 1996: sampling and looping.
