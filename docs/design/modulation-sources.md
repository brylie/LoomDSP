# Modulation Sources Specification

How the Envelope follower, the Function generator, and Note values turn a sound, a trigger, or the notes being played into control signals, and how the built-in Vibrato puts an LFO, an envelope, and a depth together.

- **Kind:** living specification.
- **Status:** Implemented, M3 (agreed by the navigator on plan round 1 for [#994](https://github.com/brylie/LoomDSP/issues/994), 2026-12-08).
- **Decision behind it:** none of its own. It builds on [ADR-0035](../adr/0035-pure-dsp-algorithms-in-loom-dsp.md) (algorithms in `loom-dsp`), [ADR-0038](../adr/0038-notes-travel-as-per-voice-signals.md) (notes as per-voice signals), [ADR-0067](../adr/0067-music-theory-lives-in-loom-theory.md) (music theory in `loom-theory`), and [ADR-0068](../adr/0068-gate-inputs-switch-with-hysteresis.md) (gate thresholds).
- **Use case and requirements:** FR-LIB-12. Catalogue entries [MT-ENV-03, MT-ENV-04, MT-MOD-03, and MT-MOD-04](../product/module-catalogue.md).
- **Background:** [Dynamics detection](../learn/dynamics-detection.md), section [Following a level](../learn/dynamics-detection.md#following-a-level), for the follower. [Envelopes](../learn/envelopes.md) for the stages and the curve. [Triggers and gates](../learn/triggers-and-gates.md). [Pitch](../learn/pitch.md) for pitch units.
- **Prior art:** envelope followers, slope or function generators, and key tracking are common in hardware and software synthesizers. We use the ideas and our own names, not any product's design.
- **Issues:** [#994](https://github.com/brylie/LoomDSP/issues/994).
- **Code:** `crates/loom-dsp/src/dynamics/follower.rs`; the modules in `crates/loom-modules/src/env/follower.rs`, `crates/loom-modules/src/env/function.rs`, and `crates/loom-modules/src/note/values.rs`; the pitch class in `crates/loom-theory/src/pitch.rs`; the Vibrato in `crates/loom-app/library/Vibrato.ron` and its twin `examples/patches/vibrato.ron`.

## Goal

> I cable a drum loop into an Envelope follower and let its level open a filter on a pad, so the pad breathes with the drums. A Function generator rises when I hit a pad and falls back to wherever its input sits, or loops on its own as an LFO with a slow rise and a fast fall. Note values tells me how many keys I hold and gives a gate for each note name I play, so a chord can switch things on.

## Envelope follower (MT-ENV-04)

`loom.mod.envelope-follower`, category Modulation source.

| | |
|---|---|
| Input | `in` (audio, `Channels::Stereo`, default 0) |
| Outputs | `out` (modulation, unipolar): the level as a linear amplitude. `gate` (gate): high while the level is above the threshold. |
| Display | `gate`: 1 while the gate is high, for its light and the spoken line |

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
2. **The filter** is the state variable filter (`loom_dsp::filter::svf`) at a Q of 0.707, the output named by `filter`. Off skips it. *Why:* a bass drum's level opens a filter better with the highs cut away, and a hi-hat's with the lows cut away.
3. **The detector.** Peak reads `|x|`. RMS reads `x²`, smooths that, and takes the square root after the smoother. *Why the root after:* the smoother then averages power, so RMS reads the level that sets loudness, and a full-scale sine reads 1/√2.
4. **The smoother branches.** Each frame, `y = a·y + (1 − a)·x`, where `a` is the attack's share while the detected value is above `y`, and the release's otherwise. The share is `exp(−1 / (time × rate))`, Dynamics' own function (`loom_dsp::dynamics::pole`). *Why:* a step reaches 63% of its height in one attack time and falls to 37% in one release time, the same meaning the times have on Dynamics ([what an attack time measures](../learn/dynamics-detection.md#what-an-attack-time-measures)). The state is an `f64`, as in Dynamics, so a slow release does not stall. In RMS the times apply to the power, which is smoothed before the root. A change of `detect` converts the state, squared going to RMS and rooted going to Peak, so a steady level reads the same after the switch.
5. **The two sides.** A stereo cable is detected side by side, each side with its own detector and smoother, and the level is the larger of the two levels. *Why:* the mean of an out-of-phase pair is silent, so a downmix would miss a loud signal ([one gain for both sides](../learn/dynamics-detection.md#one-gain-for-both-sides)).
6. **`out` is linear,** so a full-scale sine reads 1 in Peak. The gate compares the level in dB, floored at −120 dB, as Dynamics' detector does.
7. **`gate` has two thresholds,** as a gate input does (ADR-0068): it goes high when the level rises above `threshold` and low when it falls below `threshold − 6 dB`. *Why:* a level that hovers near one threshold would make the gate chatter.
8. **Times are not smoothed.** A modulated attack or release takes effect on the frame it arrives, as Envelope's times do. `gain` and `cutoff` glide over 5 ms and report their glide. When the filter turns on, it starts at rest, not from what it held when it last ran.
9. **A non-finite input reads as 0,** and a non-finite state is cleared, so a NaN never stays. A sample past +24 dB after Gain, the most Gain gives a full-scale sound, is held at +24 dB, so a huge peak leaves a level the release brings down.

**The Sidechain trait** (TR-09) is the module itself: it only detects, so whatever is cabled to `in` is its sidechain. It has no second input.

### Panel

A light on `gate`, a meter on `out` (an output meter, so it reads the level in dB from the bottom), select lists for Detect and Filter, knobs for Attack, Release, Gain, Threshold, and Cutoff, which hides while Filter is Off ([ADR-0030](../adr/0030-panels-hide-controls-a-mode-does-not-use.md)). Face: none yet; it takes the Time trace archetype ([module faces](module-faces.md#the-archetypes)), input faint, output bright, the threshold dashed. Spoken line: "Envelope follower. Peak, attack 10 ms, release 150 ms. Gate open." Reduced motion: the meter keeps its ballistics, as every meter does.

## Function generator (MT-ENV-03)

`loom.mod.function-generator`, category Modulation source.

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
7. **While nothing runs, `out` follows `in`, smoothed by a slew,** linear, rising by 1 per rise time and falling by 1 per fall time (`loom_dsp::slew::Slew`). `curve` does not apply. *Why:* a curve needs a start and an end, and a moving input has neither.
8. **The curve** bends the rise and the fall with Envelope's rule ([envelope, curve](envelope.md#curve)): `k = 2^(3·curve)`, a fast start with a slow tail above 0, the mirror below 0, straight at 0.
9. **Times.** In Seconds, a stage reads its time on every frame, as Envelope does. In Notes, a stage time is the note length in seconds at the transport's tempo, read every frame, so it follows a tempo change and holds its length while the transport is stopped, as Delay's Notes does ([delay, time](delay-effect.md#time)).
10. **Each timed stage takes its time from where it starts,** as on Envelope: progress runs from 0 to 1 at one step per frame of the stage time.
11. **A non-finite `in`** reads as 0.

### Panel

A shape preview from the parameters, as Envelope's ([panel widgets](panel-widgets.md#read-only-shape-preview)): the rise, a short hold at the top, then the fall, or a flat top in Hold. Select lists for Time, After, and the toggle Loop; knobs for Rise, Fall, and Curve, or Rise note and Fall note in Notes. Face: none yet; it takes the Transfer curve archetype. Spoken line: "Function generator. Rise 10 ms, fall 200 ms, falls after the rise. Rising." In Notes the times are note lengths, Hold says "holds at the top", Loop adds "loops", and the last word is the stage. Reduced motion: no change needed, the preview is still.

## Note values (MT-MOD-03)

`loom.mod.note-values`, category Modulation source. It reads the whole chord: how many keys are held, and which note names they are on.

| | |
|---|---|
| Inputs | `pitch` (pitch, `Channels::Voices`, default 0). `gate` (gate, `Channels::Voices`, default 0). |
| Outputs | `count` (modulation): how many voices are held. `c`, `c_sharp`, `d`, `d_sharp`, `e`, `f`, `f_sharp`, `g`, `g_sharp`, `a`, `a_sharp`, `b` (gates): one per note name. |
| Parameters | None. |

### Rules

1. **The module reads every voice.** Its inputs are `Channels::Voices`, so it is not copied per voice ([polyphony](polyphony.md#rules), rules 3 and 4). The wider of the two cables sets how many voices there are. A mono cable feeds every voice, so three pitches under one mono gate are three held notes, and a voice past a narrower cable reads its port's normal (ADR-0043), so a voice with no gate is low ([polyphony](polyphony.md#rules), rule 6). Every output is one value for the whole chord.
2. **`count`** is the number of voices whose gate is high, a whole number from 0 to 16. A gate reads through the gate thresholds (ADR-0068).
3. **A note name's gate is high while any held voice is on that name.** The name is the nearest note of 12-note equal temperament, `floor(pitch × 120 + 0.5) mod 12`, with 0 at C (`loom_theory::pitch::class_12`). A pitch half way between two names takes the upper one, as a note name on a knob does from C-1 up. In a tuning that does not have 12 notes, a note lights the name nearest it. *Why:* chord names follow the same rule in other tunings ([chords](module-data.md#chords)), so the names mean the same thing across the app.
4. **A non-finite pitch** reads as 0, so it lights C.
5. **Keytracking is not this module's job.** Keytracking runs once per voice, and this module reads all voices at once. For keytracking, patch the pitch through Factor and Offset (`loom.level.factor-offset`) into the cutoff jack: Factor is the amount, and Offset is minus the centre pitch times the amount. The pitch cable straight into the cutoff jack is full tracking centred on middle C. The help page says so. *Why no `key` output:* a per-voice output needs a structural voice count ([polyphony](polyphony.md#rules)), and Factor and Offset already does the job in each voice.

### Panel

A readout of the note names held, such as "C E G" (or "None"), and under it a readout of `count`, both 12 units wide. *Why 12 wide and spaces:* all 12 names, "C C# D D# E F F# G G# A A# B", fit one 12-unit line, the size a readout with its own text may take ([panel widgets](panel-widgets.md#readout)); commas would not fit. *Why not twelve lamps:* a module publishes at most four display values ([telemetry](telemetry.md)), so the names travel as one value with a bit for each name, C in bit 0, and the readout writes them as words. The engine stores a display value's exact bits and the app passes a module's text values on whole, with no averaging, so the mask is never blended between two chords. The names are spelled with sharps, as the app's note readouts are; a patch has no spelling of its own, and Chord keeps each name as written. Face: none yet; it takes the step grid's keys layout, read-only ([panel widgets](panel-widgets.md#step-grid)). Spoken line: "Note values. 3 notes: C, E, G." With nothing held: "Note values. No notes."

## Vibrato (MT-MOD-04)

A built-in abstraction: a sub-patch shipped with the app, listed first in the module browser and inserted as a copy, like the Synth voice ([built-in abstractions](sub-patches.md#built-in-abstractions-agreed-2026-11-14)). It is a patch of existing modules, not a module, so a player can open it and learn how it is made.

- **Ports:** inputs `gate` and `depth`; output `out`, a pitch offset to add to a note's pitch.
- **Inside:**

| Module | Kind | Values | Wiring |
|---|---|---|---|
| Delay and fade | `loom.mod.envelope` | mode AR, delay 0.3 s, attack 0.5 s, release 0.05 s | Patch input `gate` into `gate`; out to Fade `level` |
| LFO | `loom.mod.lfo` | rate 5.5 Hz, sine | out to Fade `in` |
| Fade | `loom.level.amplifier` | gain 1 | out to Depth `in` |
| Depth | `loom.level.amplifier` | gain 1 | Patch input `depth` into `level` (normal 1: full depth unpatched); out to Width `a` |
| Span | `loom.pitch.constant` | 1 semitone (1/120 in pitch units) | out to Amount `in` |
| Amount | `loom.level.factor-offset` | factor 0.25 | out to Width `b` |
| Width | `loom.math.multiply` | | out to Patch output `out` |

- **Surface, in order:** `rate` (range 2 to 10 Hz), `amount` (range 0 to 1, a share of one semitone each way), `delay` (0 to 2 s), `fade in` (0.001 to 3 s).
- **Defaults and why:** a sung or bowed vibrato moves at about 5 to 7 cycles a second, so the rate is 5.5 Hz, and its width ranges from about a tenth of a semitone on a string instrument to about a semitone in opera singing, so the default swings a quarter of a semitone each way (J. Sundberg, *The Science of the Singing Voice*, 1987, ch. 8; E. Prame, "Measurements of the vibrato rate of ten singers", JASA 96(4), 1994). A player adds vibrato to a note that is already sounding, so it waits 0.3 s and fades in over 0.5 s. A short release lets the wobble stop with the note.
- **Depth:** a mod wheel or pressure into `depth` scales the width from 0 to the full Amount. The example patch cables the mod wheel (MIDI Controller, CC 1), so the vibrato is silent until the wheel moves.
- **Use:** add `out` to the note's pitch with an Add before the oscillator, as in `examples/patches/vibrato.ron`. For a chord, feed it the polyphonic gate, and each voice gets its own delay and fade ([polyphony](polyphony.md)).

## Acceptance criteria

- [x] Follower: a step reaches 1 − 1/e of its height one attack time after it starts, and falls to 1/e one release time after it stops, within one frame (`a_step_reaches_its_time_constant_after_one_attack_time`, `a_stopped_step_falls_to_its_time_constant_after_one_release_time` in `loom-dsp`).
- [x] Follower: in RMS, a full-scale sine settles at 1/√2; in Peak, at 1 (`a_sine_reads_its_rms_and_its_peak`, `a_sine_reads_one_in_peak_and_its_rms_in_rms`).
- [x] Follower: the gate rises above the threshold, stays high 5.5 dB below it, and falls 6.5 dB below it (`the_gate_closes_six_db_below_the_threshold`).
- [x] Follower: an out-of-phase stereo pair reads as loud as one side (`an_out_of_phase_pair_reads_as_loud_as_one_side`).
- [x] Follower: in RMS, a sine on the left and a cosine on the right read 1/√2, and a sound on the right alone reads as on the left alone (`rms_follows_each_side_on_its_own`, `the_right_side_reads_as_the_left`).
- [x] Follower: a filter turned on after it was off starts at rest, so silence reads exactly 0 (`the_filter_starts_at_rest_when_it_turns_on`).
- [x] Follower: switching Detect at a steady level moves `out` by less than 0.001 (`switching_detect_keeps_the_level`, `switching_the_detection_keeps_the_level` in `loom-dsp`).
- [x] Follower: the filter at High-pass 1 kHz lowers a 100 Hz tone's level by at least 30 dB at steady state (`the_high_pass_filter_hides_a_low_tone`).
- [x] Function generator: a rise from 0 reaches 1 on frame `round(rise × rate)` after the trigger, within one frame (`a_trigger_rises_then_falls_to_the_input`).
- [x] Function generator: the level holds 1 while the trigger is high, then falls to `in` (`a_held_trigger_holds_the_top`).
- [x] Function generator: in Hold, the level stays at 1 after the trigger falls, and a new trigger does not move it (`hold_stays_at_the_top`).
- [x] Function generator: a retrigger during a fall starts the rise from the present level, with no jump (`a_retrigger_rises_from_the_present_level`).
- [x] Function generator: with Loop on and `in` at 0, the period is rise plus fall, within two frames (`loop_cycles_with_a_period_of_rise_plus_fall`).
- [x] Function generator: with nothing running, `out` follows a step on `in`, rising by 1 per rise time and falling by 1 per fall time (`the_input_is_slewed_while_nothing_runs`).
- [x] Function generator: in Notes, the time follows the tempo, and a tempo change part way through a rise changes the rest of it (`notes_follow_the_tempo`, `a_tempo_change_mid_rise_changes_the_rest`).
- [x] Function generator: a rise from an input of 2 takes no step larger than 1 / rise frames (0.1 for a 10-frame rise) (`a_rise_from_above_one_does_not_jump`).
- [x] Note values: a held C major triad gives a count of 3 and lights C, E, and G only (`a_c_major_triad_counts_three_and_lights_c_e_g`).
- [x] Note values: the readout and the spoken line name no notes, one note, and all 12 with sharps (`the_words_name_the_notes`).
- [x] Note values: a note in 19-note equal temperament lights the nearest name (`a_note_in_another_tuning_lights_the_nearest_name`).
- [x] Note values: a quarter tone names the same as a knob's note name in every octave (`a_quarter_tone_takes_the_upper_name_in_every_octave` in `loom-theory`).
- [x] Vibrato: nothing moves for the delay, then the wobble fades in to a quarter of a semitone each way at the defaults (`the_vibrato_waits_then_fades_in`).
- [x] Vibrato: Amount sets the width, and a depth input of 0 stops it (`amount_and_depth_set_the_width`).
- [x] Vibrato: the built-in file and the example's sub-patch are the same (`loom-app` built-in tests).
- [x] Each module: a reference render, a help page, a module sheet looked at before review, and its catalogue status (`reference::envelope_follower`, `envelope_follower_peak_high_pass`, `function_generator`, `function_generator_notes_hold`, `note_values`; `docs/modules/`; sheets looked at; catalogue rows Built).

## Out of scope

- A face for any of the three. Each panel ships with its knobs, lists, and lamps; the faces come with the face archetypes they name.
- A second, sidechain input on the follower (the follower is the detector).
- A curve on the Function generator's slew (rule 7).
- One gate per pitch class of a tuning that is not 12 notes (rule 4).
- The Segment envelope (MT-ENV-02), which waits for the curve editor ([#281](https://github.com/brylie/LoomDSP/issues/281)), and the Parameter sequencer (MT-SEQ-02), which goes with the multi-lane sequencer (MT-SEQ-01).

## Open points

None.
