# Modulation Sources Specification

How the Envelope follower, the Function generator, the Segment envelope, Note values, and Curve turn a sound, a trigger, the notes being played, or a drawn curve into control signals, and how the built-in Vibrato puts an LFO, an envelope, and a depth together.

- **Kind:** living specification.
- **Status:** Implemented, M3 (agreed by the navigator on plan round 1 for [#994](https://github.com/brylie/LoomDSP/issues/994), 2026-12-08). Curve: Implemented, M3 (agreed by the navigator for [#952](https://github.com/brylie/LoomDSP/issues/952), 2026-12-13).
- **Decision behind it:** none of its own. It builds on [ADR-0035](../adr/0035-pure-dsp-algorithms-in-loom-dsp.md) (algorithms in `kudelma-dsp`), [ADR-0038](../adr/0038-notes-travel-as-per-voice-signals.md) (notes as per-voice signals), [ADR-0067](../adr/0067-music-theory-lives-in-loom-theory.md) (music theory in `kudelma-theory`), and [ADR-0068](../adr/0068-gate-inputs-switch-with-hysteresis.md) (gate thresholds).
- **Use case and requirements:** FR-LIB-12. Catalogue entries [MT-ENV-02, MT-ENV-03, MT-ENV-04, MT-MOD-02, MT-MOD-03, and MT-MOD-04](../product/module-catalogue.md).
- **Background:** [Dynamics detection](../learn/dynamics-detection.md), section [Following a level](../learn/dynamics-detection.md#following-a-level), for the follower. [Envelopes](../learn/envelopes.md) for the stages and the curve. [Triggers and gates](../learn/triggers-and-gates.md). [Pitch](../learn/pitch.md) for pitch units.
- **Prior art:** envelope followers, slope or function generators, and key tracking are common in hardware and software synthesizers. We use the ideas and our own names, not any product's design.
- **Issues:** [#994](https://github.com/brylie/LoomDSP/issues/994), [#952](https://github.com/brylie/LoomDSP/issues/952).
- **Code:** `crates/kudelma-dsp/src/dynamics/follower.rs`; the modules in `crates/kudelma-modules/src/env/follower.rs`, `crates/kudelma-modules/src/env/function.rs`, `crates/kudelma-modules/src/env/segment.rs`, and `crates/kudelma-modules/src/note/values.rs`; the pitch class in `crates/kudelma-theory/src/pitch.rs`; the Vibrato in `crates/kudelma-app/library/Vibrato.ron` and its twin `patch-library/patches/vibrato.ron`.

## Goal

> I cable a drum loop into an Envelope follower and let its level open a filter on a pad, so the pad breathes with the drums. A Function generator rises when I hit a pad and falls back to wherever its input sits, or loops on its own as an LFO with a slow rise and a fast fall. Note values tells me how many keys I hold and gives a gate for each note name I play, so a chord can switch things on.

## Envelope follower (MT-ENV-04)

`core.mod.envelope-follower`, category Modulation source.

| | |
|---|---|
| Input | `in` (audio, `Channels::Stereo`, default 0) |
| Outputs | `out` (modulation, unipolar): the level as a linear amplitude. `gate` (gate): high while the level is above the threshold. |
| Display | `gate` (Gate): 1 for a block in which the gate was high, for its lamp and the spoken line |

| Parameter | Range | Default | Shown |
|---|---|---|---|
| `detect` | Peak, RMS | Peak | always |
| `attack` | 0.1 ms to 1 s, logarithmic | 10 ms | always |
| `release` | 1 ms to 5 s, logarithmic | 150 ms | always |
| `gain` | 0 to 15.85 (shown as −∞ to +24.0 dB) | 1 (0 dB) | always |
| `filter` | Off, Low-pass, Band-pass, High-pass | Off | always |
| `cutoff` | 20 Hz to 20 kHz, logarithmic | 1 kHz | when `filter` is not Off |
| `threshold` | −60 to 0 dB | −30 dB | always |

### Rules

1. **The signal path:** `in` times `gain`, then the filter, then the detector, then the smoother. *Why gain first:* it sets how hard a quiet source drives the output and the gate, as a trim before a meter does.
2. **The filter** is the state variable filter (`kudelma_dsp::filter::svf`) at a Q of 0.707, the output named by `filter`. Off skips it. *Why:* a bass drum's level opens a filter better with the highs cut away, and a hi-hat's with the lows cut away.
3. **The detector.** Peak reads `|x|`. RMS reads `x²`, smooths that, and takes the square root after the smoother. *Why the root after:* the smoother then averages power, so RMS reads the level that sets loudness, and a full-scale sine reads 1/√2.
4. **The smoother branches.** Each frame, `y = a·y + (1 − a)·x`, where `a` is the attack's share while the detected value is above `y`, and the release's otherwise. The share is `exp(−1 / (time × rate))`, Dynamics' own function (`kudelma_dsp::dynamics::pole`). *Why:* a step reaches 63% of its height in one attack time and falls to 37% in one release time, the same meaning the times have on Dynamics ([what an attack time measures](../learn/dynamics-detection.md#what-an-attack-time-measures)). The state is an `f64`, as in Dynamics, so a slow release does not stall. In RMS the times apply to the power, which is smoothed before the root. A change of `detect` converts the state, squared going to RMS and rooted going to Peak, so a steady level reads the same after the switch.
5. **The two sides.** A stereo cable is detected side by side, each side with its own detector and smoother, and the level is the larger of the two levels. *Why:* the mean of an out-of-phase pair is silent, so a downmix would miss a loud signal ([one gain for both sides](../learn/dynamics-detection.md#one-gain-for-both-sides)).
6. **`out` is linear,** so a full-scale sine reads 1 in Peak. The gate compares the level in dB, floored at −120 dB, as Dynamics' detector does.
7. **`gate` has two thresholds,** as a gate input does (ADR-0068): it goes high when the level rises above `threshold` and low when it falls below `threshold − 6 dB`. *Why:* a level that hovers near one threshold would make the gate chatter.
8. **Times are not smoothed.** A modulated attack or release takes effect on the frame it arrives, as Envelope's times do. `gain` and `cutoff` glide over 5 ms and report their glide. When the filter turns on, it starts at rest, not from what it held when it last ran.
9. **A non-finite input reads as 0,** and a non-finite state is cleared, so a NaN never stays. A sample past +24 dB after Gain, the most Gain gives a full-scale sound, is held at +24 dB, so a huge peak leaves a level the release brings down.

**The Sidechain trait** (TR-09) is the module itself: it only detects, so whatever is cabled to `in` is its sidechain. It has no second input.

### Panel

A [gate lamp](module-faces.md#a-lamp-beside-one-jack) beside the `gate` jack, a meter on `out` (an output meter, so it reads the level in dB from the bottom), select lists for Detect and Filter, knobs for Attack, Release, Gain, Threshold, and Cutoff, which hides while Filter is Off ([ADR-0030](../adr/0030-panels-hide-controls-a-mode-does-not-use.md)). Face: none yet; it takes the Time trace archetype ([module faces](module-faces.md#the-archetypes)), input faint, output bright, the threshold dashed. Spoken line: "Envelope follower. Peak, attack 10 ms, release 150 ms. Gate open." Reduced motion: the meter keeps its ballistics, as every meter does.

## Function generator (MT-ENV-03)

`core.mod.function-generator`, category Modulation source.

| | |
|---|---|
| Inputs | `trigger` (gate, default 0). `in` (modulation, default 0): where a fall goes, and what the output follows while nothing runs. |
| Outputs | `out` (modulation): the level. `rising` (gate): high during a rise and while it holds the top. `end` (trigger): one frame when a fall reaches its target. |
| Display | `stage`: At rest, Rising (a rise or the top), or Falling, for the spoken line |

| Parameter | Range | Default | Shown |
|---|---|---|---|
| `rise` | 0.5 ms to 10 s, logarithmic | 10 ms | Seconds |
| `fall` | 0.5 ms to 10 s, logarithmic | 200 ms | Seconds |
| `rise_note` | the note lengths, 4 bars to 1/16 triplet | 1/16 | Notes |
| `fall_note` | the note lengths | 1/4 | Notes |
| `time_mode` | Seconds, Notes | Seconds | always |
| `curve` | −1 to 1 | 0 | always |
| `after` | Fall, Hold | Fall | always |
| `loop` | Off, On | Off | always |

### Rules

1. **A rising edge on `trigger` starts a rise** from the present level to 1, over the full rise time. It reads through the gate thresholds (ADR-0068). A rise that starts at 1 ends on its first frame. A rise that starts above 1, from an input above 1, moves down to 1 over the rise time, as a jump would click.
2. **At the top, while `trigger` is still high,** the level holds 1 and `rising` stays high. *Why:* a held key sustains, as on Envelope's AR.
3. **After the top,** with `after` set to Fall, a fall starts from 1 towards the present value of `in`, over the fall time. With `after` set to Hold, the level stays at 1 until a trigger starts a new rise.
4. **A retrigger starts a rise from the present level,** during a rise, a fall, or the slew. In Hold, a trigger at the top therefore starts nothing new: the rise ends at once and the level holds. *Why:* a jump down to 0 would click on an amplitude path, and Envelope retriggers the same way (navigator, plan round 1, ruling 6).
5. **The fall's target moves with `in`.** Each frame it is `in`'s value then, so a fall towards a moving input still ends on it.
6. **A fall that reaches its target fires `end`** for one frame. With `loop` on, a new rise starts whenever nothing runs: on the frame a fall ends, and on the first frame after Loop turns on. So the module cycles between `in` and 1 with no trigger: an LFO whose up and down times differ. With `after` set to Hold, a loop rises once and holds.
7. **While nothing runs, `out` follows `in`, smoothed by a slew,** linear, rising by 1 per rise time and falling by 1 per fall time (`kudelma_dsp::slew::Slew`). `curve` does not apply. *Why:* a curve needs a start and an end, and a moving input has neither.
8. **The curve** bends the rise and the fall with Envelope's rule ([envelope, curve](envelope.md#curve)): `k = 2^(3·curve)`, a fast start with a slow tail above 0, the mirror below 0, straight at 0.
9. **Times.** In Seconds, a stage reads its time on every frame, as Envelope does. In Notes, a stage time is the note length in seconds at the transport's tempo, read every frame, so it follows a tempo change and holds its length while the transport is stopped, as Delay's Notes does ([delay, time](delay-effect.md#time)).
10. **Each timed stage takes its time from where it starts,** as on Envelope: progress runs from 0 to 1 at one step per frame of the stage time.
11. **A non-finite `in`** reads as 0.

### Panel

A shape preview from the parameters, as Envelope's ([panel widgets](panel-widgets.md#read-only-shape-preview)): the rise, a short hold at the top, then the fall, or a flat top in Hold. Select lists for Time, After, and the toggle Loop; knobs for Rise, Fall, and Curve, or Rise note and Fall note in Notes. Face: none yet; it takes the Transfer curve archetype. Spoken line: "Function generator. Rise 10 ms, fall 200 ms, falls after the rise. Rising." In Notes the times are note lengths, Hold says "holds at the top", Loop adds "loops", and the last word is the stage. Reduced motion: no change needed, the preview is still.

## Segment envelope (MT-ENV-02)

**Status:** Agreed with the navigator on Brylie's handover, 2026-12-13. Implemented, except editing the curve, which comes with the curve editor ([#281](https://github.com/brylie/LoomDSP/issues/281)); until then the curve shows as a picture and the module plays its default shape or one from a patch file.

`core.mod.drawn-envelope`, category Modulation source. An envelope drawn as a curve of up to 64 points ([the curve data kind](panel-widgets.md#curve)), with a hold point, or a loop between two points, that a gate reads.

| | |
|---|---|
| Inputs | `gate` (gate, default 0). |
| Outputs | `out` (modulation): the curve's level, 0 to 1 as drawn. `end` (trigger): one frame when the reading reaches the end of the curve. |
| Display | `position` (0 to 1): where on the curve the module reads now, for the curve's live position line. `stage` for the spoken line: At rest, Running, Holding, Looping, or Releasing |
| Data slot | `shape` (curve, not wrapping, markers `hold`, `loop_start`, `loop_end`). Default: the points (0, 0), (0.1, 1), (0.3, 0.6), (1, 0), straight, with `hold` on the third point, declared as a curve default with markers ([module data](module-data.md#curves)). *Why:* a new module plays a familiar attack, decay, sustain, and release with nothing drawn. |

| Parameter | Range | Default | Shown |
|---|---|---|---|
| `length` | 1 ms to 60 s, logarithmic | 1 s | Seconds |
| `length_note` | the note lengths, 4 bars to 1/16 triplet | 1 bar | Notes |
| `time_mode` | Seconds, Notes | Seconds | always |

### Rules

1. **Time.** The curve's `x` runs from 0 to 1 over `length`: each frame it moves by `1 / (length × rate)`. In Notes the length is the note length in seconds at the transport's tempo, read each frame, as on the Function generator (rule 9). The length is read on every frame, so a modulated length changes the speed and never jumps the level. A length that is not a finite time above zero, such as a NaN from a cable, keeps the last good one. The position is kept in `f64`, so the output is the same at any block size.
2. **A rising edge on `gate` starts the curve** at `x = 0`. It reads through the gate thresholds (ADR-0068). A high gate on the first frame counts as an edge.
3. **A start from the present level.** The first segment runs from the level the output has when the edge arrives to the curve's second point, not from the first point's value. The difference fades out linearly over the first segment. *Why:* a retrigger does not click, as on Envelope ([envelope, retrigger](envelope.md#retrigger)). From rest at the first point's value the difference is 0 and the curve plays as drawn.
4. **Hold.** With a `hold` marker and no loop, `x` stops at the hold point while `gate` is high, and the output holds the point's value. A hold on the first point holds its value from the start, ending the fade of rule 3 there. *Why:* a held key sustains.
5. **Loop.** With both `loop_start` and `loop_end` set, and `loop_start` before `loop_end`, `x` goes back to `loop_start` each time it reaches `loop_end` while `gate` is high. The level jumps if the two points differ in height; the player draws them level for a smooth loop. A loop wins over a hold: with both, `hold` is not read. A loop marker set alone, or a pair in the wrong order, is not read.
6. **Release.** When `gate` falls before or at the hold point, or in the loop, `x` moves to the hold point (or `loop_end`) and the curve plays on from there to its end, starting from the present level with the fade of rule 3 over the segment after that point. When `gate` falls after the hold point or after `loop_end`, nothing changes. A hold or `loop_end` on the last point has nothing after it: the reading plays the present pass on to the end, unlooped, with no jump. With no hold and no loop, a falling gate changes nothing: the curve plays to its end once per rising edge.
7. **At the end** the output holds the last point's value until the next rising edge, and `end` fires on the frame the reading reaches it. Before the first edge the module is at rest at the last point's value. *Why the last point:* at rest the module reads as if a run had ended, so the default curve rests at 0.
8. **`end` fires only at the end of the curve,** once per run: after a release, or after a run with no hold and no loop. A loop's wrap does not fire it. *Why:* one meaning per output. A chain of envelopes, or a counter that advances, waits for the end of a whole run; a pulse at each wrap would fire it while the note is still held. A pulse per loop cycle comes from a Compare on `out` or from the loop's own shape.
9. **Reading.** The module reads with `Curve::value_from` and keeps its hint, so it takes no memory on the audio thread. A jump (two points at one `x`) takes the right point's value, as the curve data kind says.
10. **An edited curve while it plays.** The module reads the new curve at the present `x`. A hold point or loop end moved behind the present `x` is not read until the next start; `x` never moves back by itself except at a loop.
11. **Voices.** A polyphonic `gate` runs one copy per voice, each with its own position, as Envelope does ([polyphony](polyphony.md)).
12. **Swap.** `copy_state` hands over the position, the stage, the fade, and the edge state ([ADR-0022](../adr/0022-copies-take-state-from-the-running-instance.md)). No parameter is smoothed, so there is no glide to report.

### Panel

The curve widget bound to `shape`, with both its ends [pinned](panel-widgets.md#pinned-ends) at 0 until a player unpins them, with `position` as its live position and the axis words "time" and "level", in the colour of the Out output, as Curve's is; a select list for Time; a knob for Length, or for Length note in Notes. Spoken line: "Segment envelope. Length 1.0 s. Running." In Notes the length is a note name. The last word is the stage: At rest, Running, Holding, Looping, or Releasing. The curve's own text names its points ([panel widgets, Curve](panel-widgets.md#curve)). *Why not the points here:* the spoken line reads parameters and display values only, and the curve already speaks for itself. Reduced motion: the position line follows the curve widget's rule. Face: none yet.

It does not take the Envelope role. *Why:* the role requires `attack` and `release`, which a drawn curve does not have.

### Sources

The curve's reading and bend come from the curve data kind ([panel widgets, Curve](panel-widgets.md#curve)). Drawn multi-segment envelopes with a sustain point and a loop are a common design in synthesizers since the 1970s; the rules here are our own, from Envelope's retrigger and release rules ([envelope](envelope.md)). C. Roads, *The Computer Music Tutorial*, MIT Press, 1996, chapter 3, describes envelopes as breakpoint functions.

## Note values (MT-MOD-03)

`core.note.to-gates`, category Modulation source. It reads the whole chord: how many keys are held, and which note names they are on.

| | |
|---|---|
| Inputs | `pitch` (pitch, `Channels::Voices`, default 0). `gate` (gate, `Channels::Voices`, default 0). |
| Outputs | `count` (modulation): how many voices are held. `c`, `c_sharp`, `d`, `d_sharp`, `e`, `f`, `f_sharp`, `g`, `g_sharp`, `a`, `a_sharp`, `b` (gates): one per note name. |
| Parameters | None. |

### Rules

1. **The module reads every voice.** Its inputs are `Channels::Voices`, so it is not copied per voice ([polyphony](polyphony.md#rules), rules 3 and 4). The wider of the two cables sets how many voices there are. A mono cable feeds every voice, so three pitches under one mono gate are three held notes, and a voice past a narrower cable reads its port's normal (ADR-0043), so a voice with no gate is low ([polyphony](polyphony.md#rules), rule 6). Every output is one value for the whole chord.
2. **`count`** is the number of voices whose gate is high, a whole number from 0 to 16. A gate reads through the gate thresholds (ADR-0068).
3. **A note name's gate is high while any held voice is on that name.** The name is the nearest note of 12-note equal temperament, `floor(pitch × 120 + 0.5) mod 12`, with 0 at C (`kudelma_theory::pitch::class_12`). A pitch half way between two names takes the upper one, as a note name on a knob does from C-1 up. In a tuning that does not have 12 notes, a note lights the name nearest it. *Why:* chord names follow the same rule in other tunings ([chords](module-data.md#chords)), so the names mean the same thing across the app.
4. **A non-finite pitch** reads as 0, so it lights C.
5. **Keytracking is not this module's job.** Keytracking runs once per voice, and this module reads all voices at once. For keytracking, patch the pitch through Depth and Offset (`core.level.depth-offset`) into the cutoff jack: Depth is the amount, and Offset is minus the centre pitch times the amount. The pitch cable straight into the cutoff jack is full tracking centred on middle C. The help page says so. *Why no `key` output:* a per-voice output needs a structural voice count ([polyphony](polyphony.md#rules)), and Depth and Offset already does the job in each voice.

### Panel

A key column beside the twelve gates, one key a row, lit for each note name held ([module faces](module-faces.md#the-lamp-column)), and a readout of `count`, 6 units wide, in words: "3 notes", "1 note", or "No notes", one note a voice held. *Why words:* the number stands away from its jack, so it says what it counts. *Why a column and not a strip of keys:* each key stays next to the gate it lights, on its jack's row, which a strip across the tile cannot do. *Why one display value for twelve keys:* a module publishes at most four display values ([telemetry](telemetry.md)), so the names travel as one value with a bit for each name, C in bit 0, and the key column lights a key for each bit set, as the Bits pair's lamps do. The `notes` display also writes them as words, "C E G", where a display is shown as text. The engine stores a display value's exact bits and the app passes a module's text values on whole, with no averaging, so the mask is never blended between two chords. The names are spelled with sharps, as the app's note readouts are; a patch has no spelling of its own, and Chord keeps each name as written. The key column's spoken line names the keys lit: "Notes to Gates. Held: C, E, G." With nothing held: "Notes to Gates. Nothing held." It has no number, since the Count readout counts voices: C3 and C4 are "2 notes" on one key.

## Vibrato (MT-MOD-04)

A built-in abstraction: a sub-patch shipped with the app, listed first in the module browser and inserted as a copy, like the Synth voice ([built-in abstractions](sub-patches.md#built-in-abstractions-agreed-2026-11-14)). It is a patch of existing modules, not a module, so a player can open it and learn how it is made.

- **Ports:** inputs `gate` and `depth`; output `out`, a pitch offset to add to a note's pitch.
- **Inside:**

| Module | Kind | Values | Wiring |
|---|---|---|---|
| Delay and fade | `core.mod.envelope` | mode AR, delay 0.3 s, attack 0.5 s, release 0.05 s | Sub-patch Input `gate` into `gate`; out to Fade `level` |
| LFO | `core.mod.lfo` | rate 5.5 Hz, sine | out to Fade `in` |
| Fade | `core.level.amplifier` | gain 1 | out to Depth `in` |
| Depth | `core.level.amplifier` | gain 1 | Sub-patch Input `depth` into `level` (normal 1: full depth unpatched); out to Width `a` |
| Span | `core.pitch.constant` | 1 semitone (1/120 in pitch units) | out to Amount `in` |
| Amount | `core.level.depth-offset` | factor 0.25 | out to Width `b` |
| Width | `core.math.multiply` | | out to Sub-patch Output `out` |

- **Surface, in order:** `rate` (range 2 to 10 Hz), `amount` (range 0 to 1, a share of one semitone each way), `delay` (0 to 2 s), `fade in` (0.001 to 3 s).
- **Defaults and why:** a sung or bowed vibrato moves at about 5 to 7 cycles a second, so the rate is 5.5 Hz, and its width ranges from about a tenth of a semitone on a string instrument to about a semitone in opera singing, so the default swings a quarter of a semitone each way (J. Sundberg, *The Science of the Singing Voice*, 1987, ch. 8; E. Prame, "Measurements of the vibrato rate of ten singers", JASA 96(4), 1994). A player adds vibrato to a note that is already sounding, so it waits 0.3 s and fades in over 0.5 s. A short release lets the wobble stop with the note.
- **Depth:** a mod wheel or pressure into `depth` scales the width from 0 to the full Amount. The example patch cables the mod wheel (MIDI Controller, CC 1), so the vibrato is silent until the wheel moves.
- **Use:** add `out` to the note's pitch with an Add before the oscillator, as in `patch-library/patches/vibrato.ron`. For a chord, feed it the polyphonic gate, and each voice gets its own delay and fade ([polyphony](polyphony.md)).

## Curve (MT-MOD-02)

`core.mod.curve`, category Modulation source. It reads one drawn curve by a phase: a drawn LFO shape, or a rise and fall over a bar or a section. One curve and one output; more curves are more Curve modules ([ADR-0081](../adr/0081-a-module-does-its-job-once.md), decided by Brylie on 2026-12-13).

| | |
|---|---|
| Input | `phase` (phase, `Channels::PerChannel`, default the bar's phase) |
| Output | `out` (modulation, 0 to 1): the curve's value at the phase |
| Data | `curve` (curve, no wrap, no markers), default a straight rise from (0, 0) to (1, 1) |
| Display | `position`: where the curve is read, from 0 to 1, for its live position line |
| Parameters | None |

### Rules

1. **`x` is the phase,** wrapped to 0 to 1, so the curve repeats once a cycle. `out` is `Curve::value_at(x)` (read with `value_from` and a hint, which gives the same bits), so a jump takes the right point's value ([the curve data kind](panel-widgets.md#curve)). Unpatched, the phase is the bar's, so the curve runs once a bar in time with the transport. A slower phase, such as Span's, stretches it over many bars; an LFO's `phase` output makes it a drawn LFO.
2. **A restart is another module's job,** so Curve has no reset input: it is phase in, curve out (decided by the navigator for #952, 2026-12-14). To start the curve again on a trigger, patch the phase through the Phase Generator (`core.phase.generator`), which restarts its copy, for example the Transport's bar phase through Phase Generator into Curve. An offset or a scale on `out` is Depth and Offset's. *Why:* a module does its job once ([ADR-0081](../adr/0081-a-module-does-its-job-once.md)), and each of these is one cable away. The help page says so.
3. **Each voice reads its own phase.** `phase` is per channel, so a polyphonic phase gives one copy of the module, and one `out`, per voice ([polyphony](polyphony.md#rules)).
4. **No wrap.** The curve's ends are free, so a section curve may end high and fall back as the next bar starts. A player who wants a smooth loop draws the ends at one height. *Why not wrap:* wrap ties the two ends together, which a drawn LFO wants and a section curve does not, and the module cannot tell which the player means.
5. **A non-finite phase reads as 0,** and the module keeps nothing from it.
6. **An edit to the curve** takes effect on the next frame, through the module data path ([module data](module-data.md)): it is read whole on the audio thread, never half old and half new.

### Panel

The curve widget, 17 by 9 units, editable on the tile, with its live position from `position` ([panel widgets](panel-widgets.md#curve)). Its line takes the colour of `out`'s signal, modulation, and its points are drawn as handles, so it reads as the curve the module plays. Its axis words are "phase" and "level". Face: none of its own; the curve is the face. The screen reader reads the curve's group: its sliders, and its description with the summary of the shape. The larger view and its corner mark come with [#281](https://github.com/brylie/LoomDSP/issues/281)'s larger view.

## Acceptance criteria

- [x] Follower: a step reaches 1 − 1/e of its height one attack time after it starts, and falls to 1/e one release time after it stops, within one frame (`a_step_reaches_its_time_constant_after_one_attack_time`, `a_stopped_step_falls_to_its_time_constant_after_one_release_time` in `kudelma-dsp`).
- [x] Follower: in RMS, a full-scale sine settles at 1/√2; in Peak, at 1 (`a_sine_reads_its_rms_and_its_peak`, `a_sine_reads_one_in_peak_and_its_rms_in_rms`).
- [x] Follower: the gate rises above the threshold, stays high 5.5 dB below it, and falls 6.5 dB below it (`the_gate_closes_six_db_below_the_threshold`).
- [x] Follower: an out-of-phase stereo pair reads as loud as one side (`an_out_of_phase_pair_reads_as_loud_as_one_side`).
- [x] Follower: in RMS, a sine on the left and a cosine on the right read 1/√2, and a sound on the right alone reads as on the left alone (`rms_follows_each_side_on_its_own`, `the_right_side_reads_as_the_left`).
- [x] Follower: a filter turned on after it was off starts at rest, so silence reads exactly 0 (`the_filter_starts_at_rest_when_it_turns_on`).
- [x] Follower: switching Detect at a steady level moves `out` by less than 0.001 (`switching_detect_keeps_the_level`, `switching_the_detection_keeps_the_level` in `kudelma-dsp`).
- [x] Follower: the filter at High-pass 1 kHz lowers a 100 Hz tone's level by at least 30 dB at steady state (`the_high_pass_filter_hides_a_low_tone`).
- [x] Function generator: a rise from 0 reaches 1 on frame `round(rise × rate)` after the trigger, within one frame (`a_trigger_rises_then_falls_to_the_input`).
- [x] Function generator: the level holds 1 while the trigger is high, then falls to `in` (`a_held_trigger_holds_the_top`).
- [x] Function generator: in Hold, the level stays at 1 after the trigger falls, and a new trigger does not move it (`hold_stays_at_the_top`).
- [x] Function generator: a retrigger during a fall starts the rise from the present level, with no jump (`a_retrigger_rises_from_the_present_level`).
- [x] Function generator: with Loop on and `in` at 0, the period is rise plus fall, within two frames (`loop_cycles_with_a_period_of_rise_plus_fall`).
- [x] Function generator: with nothing running, `out` follows a step on `in`, rising by 1 per rise time and falling by 1 per fall time (`the_input_is_slewed_while_nothing_runs`).
- [x] Function generator: in Notes, the time follows the tempo, and a tempo change part way through a rise changes the rest of it (`notes_follow_the_tempo`, `a_tempo_change_mid_rise_changes_the_rest`).
- [x] Function generator: a rise from an input of 2 takes no step larger than 1 / rise frames (0.1 for a 10-frame rise) (`a_rise_from_above_one_does_not_jump`).
- [x] Segment envelope: the default shape rises to 1, holds at 0.6 while the gate is high, then falls to 0 and fires `end` once (`the_default_shape_rises_holds_and_releases`).
- [x] Segment envelope: before the first gate and at the end it rests at the last point's value (`it_rests_at_the_last_point`).
- [x] Segment envelope: with no markers, one edge plays the whole curve whatever the gate's length (`with_no_markers_one_edge_plays_the_whole_curve`).
- [x] Segment envelope: a retrigger and an early release start from the present level, with no jump, and a hold on the first point or a loop to the last point behaves (`a_retrigger_starts_from_the_present_level`, `an_early_release_starts_at_the_hold_point_from_the_present_level`, `a_hold_on_the_first_point_holds_its_value`, `a_loop_ending_on_the_last_point_releases_without_a_jump`).
- [x] Segment envelope: a loop cycles while the gate is high, wins over a hold, fires `end` only after the release, and a lone or backward loop is not read (`a_loop_cycles_until_the_gate_falls`, `a_loop_wins_over_a_hold`, `a_lone_or_backward_loop_is_not_read`).
- [x] Segment envelope: the output is the same at block sizes 1, 7, and 512, and Notes sets the length at the tempo (`block_size_changes_nothing`, `notes_set_the_length_at_the_tempo`).
- [x] Segment envelope: a default with markers sets them, and the registry refuses markers the slot does not declare (`kudelma-core`: `a_marked_default_sets_its_markers`, `curve_slots_need_sensible_limits`).
- [x] Segment envelope: editing the curve on the panel (`the_segment_envelope_s_panel_curve_is_editable`).
- [x] Note values: a held C major triad gives a count of 3 and lights C, E, and G only (`a_c_major_triad_counts_three_and_lights_c_e_g`).
- [x] Note values: the spoken line names no notes, one note, and all 12 with sharps (`the_words_name_the_notes`); the count readout says "12 notes", "1 note", and "No notes" (`the_names_and_count_read_as_text`).
- [x] Note values: a note in 19-note equal temperament lights the nearest name (`a_note_in_another_tuning_lights_the_nearest_name`).
- [x] Note values: a quarter tone names the same as a knob's note name in every octave (`a_quarter_tone_takes_the_upper_name_in_every_octave` in `kudelma-theory`).
- [x] Vibrato: nothing moves for the delay, then the wobble fades in to a quarter of a semitone each way at the defaults (`the_vibrato_waits_then_fades_in`).
- [x] Vibrato: Amount sets the width, and a depth input of 0 stops it (`amount_and_depth_set_the_width`).
- [x] Vibrato: the built-in file and the example's sub-patch are the same (`kudelma-app` built-in tests).
- [x] Curve: at block sizes 1, 77, and 512, `out` follows the drawn curve read by the phase, and a jump takes the right point's value (`reference::env_set::curve`, `a_curve_reads_its_points_by_phase`).
- [x] Curve: unpatched, it reads the bar's phase, and a phase past 1 or below 0 wraps (`an_unpatched_curve_follows_the_bar`, `a_phase_outside_one_cycle_wraps`).
- [x] Curve: a non-finite phase reads as 0 (`a_non_finite_phase_reads_as_zero`, and `tests/non_finite.rs` over every module).
- [x] Curve: its line takes `out`'s modulation colour and its points are handles; a curve that names no output keeps the text colour (`a_curve_takes_its_colour_from_its_signal`).
- [x] Curve: an LFO's phase into a Curve that modulates a filter makes the example `patch-library/patches/lfo-drawn-curve.ron`, with its reference render (`patches::every_example_patch_matches_its_reference`).
- [x] Each module: a reference render, a help page, a module sheet looked at before review, and its catalogue status (`reference::env_set::envelope_follower`, `envelope_follower_peak_high_pass`, `function_generator`, `function_generator_notes_hold`, `segment_envelope`, `segment_envelope_loop`, `note_values`, `curve`; `docs/modules/`; sheets looked at; catalogue rows Built).

## Out of scope

- A face for any of the three. Each panel ships with its knobs, lists, and lamps; the faces come with the face archetypes they name.
- A second, sidechain input on the follower (the follower is the detector).
- A curve on the Function generator's slew (rule 7).
- One gate per pitch class of a tuning that is not 12 notes (rule 4).
- Reading a curve by value (MT-MOD-02's second way), where an input from 0 to 1 is held at its ends, not wrapped, so a velocity of 1 reads the curve's end. Curve reads by phase only, and takes no parameter to switch. *Why:* a held input read as `x` is a transfer curve, which is a shaper's job, not a modulation source's (decided by the navigator for #952, 2026-12-14).
- A Segment envelope that maps its curve's axes into seconds and levels of its own: `x` reads through `length` and `y` from 0 to 1 (panel widgets, open point on a curve's units).
- The Parameter sequencer (MT-SEQ-02), moved to M4 beside Scene ([#1004](https://github.com/brylie/LoomDSP/issues/1004)): setting groups of values in other modules is the mechanism Scene needs.

## Open points

None.
