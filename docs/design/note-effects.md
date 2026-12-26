# Note Effects and Players Specification

Modules that change notes on their way to a synth, and modules a player plays or reads to check a setup: pitch math, note filters, random variation, and the shared rules they follow.

- **Kind:** living specification.
- **Status:** Implemented: the shared rules, the rules for sources, the shared halves of a note source, Pitch math, Note filter, Note variation, Note hold, Strum, Arpeggiator, Note repeat, XY pad, Keyboard, Key state, and Note monitor. Agreed with the M3 navigator on 2026-12-08, and the players and monitors on 2026-12-13 ([#997](https://github.com/brylie/LoomDSP/issues/997), [#1003](https://github.com/brylie/LoomDSP/issues/1003)).
- **Decision behind it:** [ADR-0038](../adr/0038-notes-travel-as-per-voice-signals.md) (notes are per-voice signals), [ADR-0068](../adr/0068-gate-inputs-switch-with-hysteresis.md) (gate thresholds), [ADR-0043](../adr/0043-unpatched-means-normalled.md) (normals).
- **Use case and requirements:** UC2 (live play), UC10 (sequence chords and note clips). FR-LIB-13, FR-VOICE-02 to FR-VOICE-04.
- **Background:** [Voices and polyphony](../learn/voices-and-polyphony.md), [Notes and chords](../learn/notes-and-chords.md), [Pitch](../learn/pitch.md), [Repeatable randomness](../learn/repeatable-randomness.md).
- **Prior art:** none needed. Transposing by scale steps and random humanising are common ideas in music software; the rules and names here are our own.
- **Issues:** [#997](https://github.com/brylie/LoomDSP/issues/997) (note effects), [#1003](https://github.com/brylie/LoomDSP/issues/1003) (players and monitors).
- **Code:** `crates/kudelma-modules/src/note/` (`stream.rs`: the input and output halves every note source shares; `variation.rs`, `filter.rs`, `hold.rs`, `strum.rs`, `arpeggiator.rs`, `repeat.rs`), `crates/kudelma-modules/src/pitch/math.rs`, and `kudelma_theory::snap::steps_from` (`crates/kudelma-theory/src/snap.rs`). Tests are in `crates/kudelma-modules/tests/pitch_math.rs`, `note_filter.rs`, `note_variation.rs`, `note_hold.rs`, `strum.rs`, `arpeggiator.rs`, and `note_repeat.rs`, with reference renders in `tests/reference/`.

## Goal

> I play chords on my keyboard into an 8-voice synth. I put Pitch math after Note input and set it to 2 scale steps, so every chord is a third higher and stays in key. I add Note filter to send my low notes to a bass and the rest to a pad. Then Note variation makes the pad a little loose: some notes start a few milliseconds late and some a little softer, and the same patch plays the same way each time it loads. For a second part I latch the chord with Note hold, arpeggiate it in time with the bar, strum the pad's chords, and let Note repeat echo the lead in scale steps.

## Which modules see every voice

A note effect is one of two kinds. The question that sorts them: does it need to see other voices, move a note to another voice, or make more notes than arrive?

| Kind | Ports | What it costs |
|---|---|---|
| **Per voice.** No. | Its note inputs are `Downmix`, so a bundle makes it run once per voice ([polyphony](polyphony.md), rule 4). Each copy changes the note on its own voice. | Nothing new: the engine copies it, and it allocates no voice. |
| **Source.** Yes. | `Channels::Voices` note inputs, the shared allocator, the five outputs, and `voices`, `mode`, and `level` ([polyphony](polyphony.md), rules 12, 18 to 28). | It runs as one instance and hands its notes to its own voices. |

Pitch math, Note filter, and Note variation are per voice. Note hold, Strum, Arpeggiator, and Note repeat are sources ([rules for sources](#rules-for-sources)).

## Rules

These hold for every module in this specification, unless its own section says otherwise.

1. **The polyphony rules apply.** A note is a gate with a pitch and a velocity on sibling cables of one width ([polyphony](polyphony.md)). *Why:* a note effect is not a new kind of module, so a filter or an envelope after it needs nothing.
2. **Gates switch with hysteresis:** high above 0.2, low again below 0.1, and NaN is low ([ADR-0068](../adr/0068-gate-inputs-switch-with-hysteresis.md)). A rising edge is a note-on and a falling edge its note-off. A voice that a source upstream steals is low for one sample and rises again ([polyphony](polyphony.md), rule 21), so it is a note-off and a new note-on here too. *Why:* the module cannot tell a steal from a new key, and both start a new note on the synth.
3. **A note keeps its settings.** What a module decides about a note (a chance, a delay, an offset, a range test) is decided on the frame of its rise and kept until the note ends. Later changes reach the next note. *Why:* a turned knob never cuts or moves a note that sounds, as on [Gate shaper](p2-modules.md#gate-shaper-mt-gate-01).
4. **Times are whole samples,** rounded once, when the note is decided. A module counts its own frames, so the same input gives the same output at every block size (hard rule 2).
5. **Scale steps are scale-aware** as every pitch module is (TR-08, [scale and tuning](scale-and-tuning.md#following-the-scale)): a `scale` setting, 0 Patch (default) or 1 Own, with a one-lane `scale` data slot of one cell per class of the tuning, which a slot never set fills with every class. Patch reads the patch scale on that frame (`ctx.scale_at(i)`); Own reads the slot over the patch tuning. Either way the steps use the tuning's classes and period, and a scale with no notes in counts as chromatic. There is no `root`: a step here is counted from the note itself, not numbered from the scale's root, so a root would change nothing. *Why the same setting as Chord and the Quantiser:* there is one way to be scale-aware, so a player who knows one module knows them all.
6. **A non-finite note value keeps its last finite value.** A parameter is never non-finite: the engine reads NaN as its default and clamps infinity ([module test harness](module-test-harness.md), rule 8).
7. **A seeded module** follows the [rules for random modules](p2-modules.md#rules-for-all-modules-here) (rules 1 and 2): a `seed` parameter, and a `reset` trigger that restarts the sequence. Each copy mixes its voice and side into its streams ([polyphony](polyphony.md), rule 16), so eight voices vary apart.

### Moving a pitch by scale steps

Pitch math and Note variation move a pitch by `n` scale steps with one shared function, `kudelma_theory::snap::steps_from`:

1. The pitch's **anchor** is the scale note at or below it (in cents, with the tuning's classes and period). A scale note up to 0.01 cent above the pitch also counts as at it, when it is nearer than the scale note at or below, so a scale note always anchors on itself, even in a tuning with two classes closer than 0.01 cent. A pitch carried as an `f32` can land a hair under its own note (F5 reads about 0.00001 cent low), and without this slack it would anchor on the note below.
2. The anchor moves `n` notes along the scale: up for positive `n`, down for negative, on into the next or the last period.
3. The result keeps the pitch's distance from its anchor, in cents. So a pitch bent 20 cents above E stays 20 cents above the note it lands on.

`n` of 0 returns the pitch unchanged, to the last bit. *Why the note at or below:* it is the rule [Chord](p2-modules.md#resolving-a-chord) uses to count scale steps from a root that is not in the scale, so the two agree. *Why keep the distance:* a bend or a vibrato on the input survives the move, and a pitch on a scale note lands on a scale note.

## Pitch math (MT-PITCH-01)

`core.pitch.math`: moves a pitch by scale steps, octaves, semitones, and a frequency ratio, adds a second pitch, and gives a pair spread around the result. Per voice.

| | |
|---|---|
| Inputs | `pitch` (pitch, default 0), `add` (pitch, default 0). Both `Downmix`. |
| Outputs | `pitch`, `low`, `high` (pitch). |
| Parameters | `scale_steps`: whole −24 to 24, default 0. `octave`: whole −4 to 4, unit `oct`, default 0. `semitones`: whole −12 to 12, unit `st`, default 0. `ratio_top` and `ratio_bottom`: whole 1 to 16, default 1. `spread`: 0 to 1,200 cents, default 0, 5 ms glide. `scale`: 0 Patch (default), 1 Own (rule 5). |
| Data | `scale`: a one-lane gate pattern, one cell per pitch class (Own only, rule 5). |
| Panel | The [pitch line](module-faces.md#the-pitch-line) across the top, 15 × 4. Under it numbers for `scale_steps`, `octave`, and `semitones` in a row; numbers for `ratio_top` and `ratio_bottom` below them, with a knob for `spread` after them, the row centred. The numbers are 6 units wide, as on Chord, so a modulation dot clears their captions. 15 × 10. `scale` in the inspector, as on Chord. |

- **The order:** `pitch = steps(input, scale_steps) + octave × 0.1 + semitones × 0.1 / 12 + log2(top / bottom) / 10 + add`. `low` is `pitch − spread / 24,000` and `high` is `pitch + spread / 24,000`, so the two are `spread` cents apart, centred on `pitch`. *Why scale steps first:* a scale step is counted on the input's own note. After a move by semitones the note would sit between scale notes and count from another anchor.
- **Scale steps** follow rule 5, read on every frame, so a scale switch moves the output on its sample.
- **The ratio** is a frequency ratio, `ratio_top / ratio_bottom`: 3 and 2 give a just fifth (+702 cents), 2 and 1 an octave. *Why two whole numbers:* the ratios a player means are small whole-number ratios, and two counts say them exactly.
- **`add`** is a second pitch summed in, 0.1 per octave, so a Pitch constant or an LFO patched there moves every voice.
- **`spread`** glides over 5 ms, as a continuous control does; the whole-number parameters do not.
- A non-finite `pitch` or `add` reads as 0 for that frame (rule 6 for a per-voice module with no note to keep).
- **Words** (ADR-0016): module "Moves a pitch by scale steps, octaves, semitones, or a ratio, adds a second pitch, and gives a pair spread around it." `scale_steps` "Moves the pitch along the scale by this many notes." `ratio_top` "The top of a frequency ratio: 3 over 2 is a fifth." `spread` "How far apart the Low and High outputs are, centred on the pitch."

*Not a duplicate:* Pitch quantiser snaps a pitch to a scale; Pitch constant makes a pitch; Add sums two signals but knows no scale or ratio.

## Note filter (MT-NOTE-07)

`core.note.split`, named Note Split: passes the notes inside a pitch and velocity range on one gate, and the rest on another. Per voice.

| | |
|---|---|
| Inputs | `pitch` (pitch, default 0), `gate` (gate, default 0), `velocity` (modulation, 0 to 1, default 1). All `Downmix`. |
| Outputs | `gate` (gate): the notes in range. `rest` (gate): the notes out of range. |
| Parameters | `lowest_note`, `highest_note`: −60 to 67 semitones from middle C, unit `st`, defaults −60 and 67 (MIDI notes 0 to 127). Both read as note names, C-1 to G9 ([parameter text](port-and-parameter-text.md#rules), rule 7). `lowest_velocity`, `highest_velocity`: 0 to 1, shown as a percent, defaults 0 and 1. |
| Panel | A range widget for the notes, captioned "Notes", and one for the velocities, captioned "Velocity", one above the other. 11 × 6. |

- **A note is in range** when its pitch, in semitones from middle C (pitch × 120), is from `lowest_note` to `highest_note`, and its velocity is from `lowest_velocity` to `highest_velocity`, both ends included. Where a low end is above its high end (modulation can do it), the lower value is the low end ([range widget](panel-widgets.md#range)). Both note ends have a slack of 1e-4 semitone, because a note's `f32` pitch can land a hair outside its own semitone (note 63 reads 62.999996), and without it a range of one note could miss that note.
- **The test is made on the note's rise** (rule 3), with the pitch and velocity of that frame. While the gate stays high, the note stays on the output it took, so a glide or a turned range never moves a note that sounds. The other output stays low.
- **The pitch and velocity are not sent on.** Patch them from the source, as with any gate split. *Why:* a thru output would only copy a cable the player already has.
- **No routing by MIDI channel.** A voice's channel is not on a note bundle ([polyphony](polyphony.md#out-of-scope)), so Note input's `channel` picks a channel: one Note input per channel. *Why:* the channel would be a sixth signal on every source for one module.
- **Words:** module "Passes notes inside a pitch and velocity range on one gate, and the rest on another." `gate` output "High for each note inside both ranges." `rest` "High for each note outside a range."

*Not a duplicate:* Compare tests one signal against a level; this tests a note once, at its start, against two ranges.

## Note variation (MT-NOTE-05)

`core.note.variation`: small random changes to each note: whether it plays, how late it starts, its velocity, and its pitch in scale steps. Per voice, seeded.

| | |
|---|---|
| Inputs | `pitch` (pitch, default 0), `gate` (gate, default 0), `velocity` (modulation, 0 to 1, default 1), `reset` (trigger, default **transport reset**). All `Downmix`. |
| Outputs | `pitch`, `gate`, `velocity`. |
| Parameters | `chance`: 0 to 1, shown as a percent, default 1. `delay`: 0 to 0.25 s on the [time mapping](modulation.md#parameter-mapping), default 0. `velocity`: 0 to 1, shown as a percent, default 0.25. `scale_steps`: whole 0 to 7, default 0. `seed` ([rule 7](#rules)). `scale`: 0 Patch (default), 1 Own (rule 5). |
| Data | `scale`: a one-lane gate pattern, one cell per pitch class (Own only, rule 5). |
| Panel | The [note picture](module-faces.md#the-note-picture) across the top, 19 × 6. Under it one row: knobs for `chance`, `delay`, and `velocity`, then `scale_steps` and `seed` as numbers, 5 units wide each. 19 × 9. `scale` in the inspector, as on Chord. |

- **Each rise draws four numbers,** one from each of four streams, in the order chance, delay, velocity, pitch, on every rise, whether the note plays or not. *Why every draw every time:* the sequence stays in step with the notes, so lowering `chance` does not reshuffle the pitches and delays of the notes that still play.
- **`chance`:** the note plays when its draw is below `chance`. At 1 every note plays; at 0 none does. A note that does not play changes no output: its gate stays low and its fall does nothing.
- **`delay`:** the note starts `draw × delay` later, rounded to whole samples, and ends the same time after its input ends, so it keeps its length. If the output was high on the frame before the note starts (an earlier late note still sounding), that earlier note ends at the new note's rise, and the new note starts no earlier than the next frame, so the gate has its low sample ([polyphony](polyphony.md), rule 21). A note always lasts at least one sample. Notes start in the order they arrived: a note due before an earlier late note has started waits for it, and then starts after its low sample. Two effects follow, and both are intended. A late note still sounding when the next rise arrives takes that rise's pitch offset and velocity factor from the rise frame on, because the outputs carry the newest rise's draws (see *Before a note plays*). A late note whose successor is already due when it starts sounds for one sample only. *Why accept them:* both happen only when notes follow each other faster than `delay`, where the notes blur anyway, and avoiding them would mean keeping a pitch offset and a velocity factor for every waiting note. At most 32 notes wait at once; a rise that would be one more does not play, though it still draws its four numbers. *Why only later:* a module cannot play a note before it arrives. *Why a limit:* the notes wait in a fixed list, so nothing is allocated while the module runs, and 32 notes inside a quarter of a second on one voice is far past any played part.
- **The gate output** is 1 while a note that plays sounds and 0 otherwise, as Note filter's are.
- **`velocity`:** the output velocity is the input's, frame by frame, times `1 − velocity × draw`, with the draw made at the rise, clamped to 0 to 1. A factor of exactly 1 passes the input as it is. *Why only softer:* a loud note pushed louder would stop at 1, so the variation would not be even.
- **`scale_steps`:** the note moves by a whole number of scale steps from −`scale_steps` to +`scale_steps`, each equally likely, with the scale of the rise frame (rule 5). The move is kept as an offset for the whole note: the `pitch` output is the input pitch plus that offset, so a glide on the input still glides.
- **Before a note plays,** the `pitch` output already carries the new note's offset from its rise frame, so an envelope that starts late reads the right pitch. After the note ends, the outputs hold (rule 24 of [polyphony](polyphony.md)).
- **`reset`** restarts the four streams from the seed, before any rise on the same frame (M2 rule 2). It does not end a note.
- **As added,** it plays every note on time, each up to 25% softer. *Why velocity:* a new module changes something the player hears, and a line stays steady. *Why no delay:* a late note makes a single line sound unsteady. For a loose chord, [Strum](#strum-mt-note-03) before it spreads the notes that start together and never delays a single note.
- **With chance 1 and every amount at 0,** the outputs are the inputs, sample for sample. *Why say it:* a player can leave the module in a patch and turn it up during a set.
- **Seeds:** lanes 0 to 3 of its own streams ([P2 modules](p2-modules.md), rule 1): chance, delay, velocity, and pitch.
- **Words:** module "Small random changes to each note: whether it plays, how late it starts, its velocity, and its pitch." `chance` "How likely each note is to play." `delay` "Each note starts up to this much later." `velocity` "Lowers each note's velocity by up to this share." `scale_steps` "Moves each note by up to this many notes of the scale, up or down."

*Not a duplicate:* Chance passes triggers, and Random makes values; this changes a note as a note, so its pitch, gate, and velocity stay together.

## Rules for sources

Note hold, Strum, Arpeggiator, and Note repeat are sources. These rules add to the ones above.

1. **Order in a frame,** unless its section says otherwise (Arpeggiator): `reset` where there is one; the input's note-offs; the notes the module scheduled that fall due on this frame, ends before starts; the input's note-ons; then each held input note's latest values reach the voice that plays it. The outputs are written last. *Why ends first:* an ending note frees its voice for a new one on the same frame, as on Voice assigner.
2. **A scheduled note is a note-on later,** through the same allocator as every other note, so it steals and takes a one-sample low by the polyphony rules (rules 20 and 21). *Why:* this is the per-voice model of [ADR-0038](../adr/0038-notes-travel-as-per-voice-signals.md) under load (risk R-12). A note effect that delays or adds notes needs no event cable: it keeps a fixed list of future note-ons and note-offs in frames.
3. **A fixed list.** Each source keeps its future notes in a list of fixed size, stated in its section, ordered by frame and then by the order they were added. Its section says what is dropped when the list is full. Nothing is allocated while the module runs (hard rule 1).
4. **`Module::reset`** clears the list and the held notes. A transport stop or jump clears neither the list nor the held notes. The Arpeggiator's section says what a stop does to the note it plays.
5. **The voice count** starts at 8 on Note hold, Strum, and Note repeat, which play several notes at once, and at 1 on Arpeggiator, which plays one at a time ([polyphony](polyphony.md), rule 12). `mode` starts at Oldest with 8 voices and Legato with 1.
6. **Pressure and timbre** follow the input note while its key is held, as on Voice assigner. A note that outlives its key, or a copy the module makes, keeps the values it had when its key was released or it was made.

## Note hold (MT-NOTE-06)

`core.note.hold`: sets or scales how long notes last, or keeps them sounding after the keys are released. A source.

| | |
|---|---|
| Inputs | `pitch`, `gate`, `velocity`, `pressure`, `timbre`, `level` (`Voices`), as Voice assigner's. `hold` (gate, `Downmix`, default 0). |
| Outputs | The five note outputs. |
| Parameters | `length_mode`: 0 From input (default), 1 Seconds, 2 Notes, 3 Scaled. `length`: 0.001 to 10 s, logarithmic, default 0.25 (Seconds only). `note`: one of the Clock's note lengths ([clock](clock.md)), default 1/4 (Notes only). `factor`: 1 to 8, default 2 (Scaled only). `latch`: 0 Off (default), 1 On. `voices` default 8, `mode` default Oldest. |
| Panel | The [note picture](module-faces.md#the-note-picture) across the top, 16 × 4. Under it `length_mode` and `mode` as selects. On the last row `length` and `factor` as knobs or `note` (captioned "Length") as a select, of which one shows by the mode, then `voices` as a number and `latch` as a switch. 16 × 10. |

- **A note is keyed by its pitch,** not by its input voice: its `NoteId` is the pitch's bits, as on Chord. *Why:* a held note outlives its key, and the source upstream gives that input voice to the next key. A key pressed again on a pitch that still sounds retriggers its voice (polyphony, rule 22) and does not play it twice. Two keys down on one pitch hand the note to the later key: the note follows that key, and the earlier key's release does nothing.
- **How long a note lasts,** by `length_mode`, decided on its rise (rule 3):
  - **From input:** it ends when its key is released.
  - **Seconds** and **Notes:** it ends `length`, or `note` at the tempo of its rise frame, after its rise, whether the key is still down or not.
  - **Scaled:** it ends at rise + `factor` × (release − rise), so a factor of 2 doubles each note. *Why at least 1:* a note's length is known only when its key is released, and a factor below 1 would need to end the note before that.
- **`hold`** is a sustain pedal. A note whose end comes while `hold` is high keeps sounding, and every such note ends on the frame `hold` falls, in the order they were held. A note that has not reached its end goes on as it would.
- **`latch`:** while On, a note whose end comes keeps sounding. The latched notes end on the frame of the next key press after every key was up, before the new note starts. Turning `latch` Off ends them on that frame, unless `hold` keeps them. *Why:* the usual latch for chords and arpeggios. An Arpeggiator after Note hold with `latch` On keeps playing a chord after the hands leave the keys.
- **The list** holds up to 32 sounding notes with their ends. When it is full, the note that started first ends to make room. A note that the allocator steals stays in the list until its end, which then changes nothing.
- **Words:** module "Sets or scales how long notes last, or keeps them sounding after the keys are released." `length_mode` "From input: notes end with their keys. Seconds and Notes: each lasts the set length. Scaled: each lasts Factor times its key's length." `length` "How long each note lasts." `note` "How long each note lasts, as a note length at the tempo when it starts." `factor` "How many times longer than its key each note lasts." `latch` "On: notes keep sounding after their keys are released, until the next key is pressed." `hold` "While high, notes keep sounding after they end, until it falls."

*Not a duplicate:* Gate shaper sets the length of one gate per voice copy. It cannot keep a note after the source upstream reuses its voice, and it has no sustain or latch.

## Strum (MT-NOTE-03)

`core.note.strum`: spreads the notes of a chord in time, from low to high or high to low. A source.

| | |
|---|---|
| Inputs | `pitch`, `gate`, `velocity`, `pressure`, `timbre`, `level` (`Voices`), as Voice assigner's. `reset` (trigger, `Downmix`, default **transport reset**). |
| Outputs | The five note outputs. |
| Parameters | `time`: 0 to 0.25 s on the [time mapping](modulation.md#parameter-mapping), default 0.03. `direction`: 0 Up (default), 1 Down, 2 Alternate, 3 Random. `seed` (rule 7, Random only). `voices` default 8, `mode` default Oldest. |
| Panel | The [note picture](module-faces.md#the-note-picture) across the top, 12 × 6. Under it `direction` and `mode` as selects in a row, then `time` as a knob and `seed` and `voices` as numbers, `seed` shown for Random. 12 × 12. |

- **A chord is the notes whose keys rise on one frame.** *Why one frame:* Chord, a sequencer, and a step source send a chord on one frame, and a chord played by hand is already spread by the hand. Notes that rise on later frames start a chord of their own. A single note is a chord too, so it turns Alternate.
- **Each note is its input voice's note,** as on Voice assigner ([polyphony](polyphony.md), rule 22): a key pressed again on its voice retriggers that note.
- **The order** is by pitch, low first for Up and high first for Down, with equal pitches in input voice order. Alternate plays Up, then Down, then Up again, one chord each. Random shuffles the Up order with one draw per note (lane 0 of its own streams, [P2 modules](p2-modules.md), rule 1). Starts due on one frame keep the order they were queued in, across chords as well as inside one (rule 3 for sources).
- **Note `k` of the order** starts `k × time` after the rise, rounded to whole samples once. The first starts on the rise frame, so a single note is not delayed. A delayed note starts with its key's values on its start frame.
- **A note ends with its key.** A key released before its note starts never plays.
- **`reset`** restarts the Random stream from the seed and sets Alternate back to Up, before any rise on the same frame, so a chord struck with a reset plays as the first after it. A change of `seed` does the same.
- **The list** holds 16 starts, one per input voice, so nothing is dropped.
- **Words:** module "Spreads the notes of a chord in time, from low to high or high to low." `time` "Time between two notes of a strum." `direction` "Up: from the lowest note. Down: from the highest. Alternate: up, then down. Random: a new order for each chord." `reset` "A rising edge starts the random order again from the seed, and Alternate again from Up."

## Arpeggiator (MT-NOTE-01)

`core.note.arpeggiator`: plays the held notes one at a time, in a pattern, at a rate. A source.

| | |
|---|---|
| Inputs | `pitch`, `gate`, `velocity`, `level` (`Voices`), as Voice assigner's. `phase` (phase, default the bar phase), `clock` (trigger, default 0), `reset` (trigger, default **transport reset**), all `Downmix`, as Chord's. |
| Outputs | The five note outputs. `pressure` and `timbre` are always 0, as on Chord. |
| Parameters | `read`: 0 Phase (default), 1 Clock, as Chord's step reader. `division`: whole 1 to 64, default 16 (Phase). `pattern`: 0 Up (default), 1 Down, 2 Up and down, 3 As played, 4 Random. `octaves`: whole 1 to 4, default 1. `gate_length`: 0.05 to 1, shown as a percent, default 0.5. `seed` (rule 7, Random only). `voices` default 1, `mode` default Legato. |
| Panel | `pattern`, `read`, and `mode` as selects on the top row; `division`, `octaves`, and `voices` as numbers 6 units wide below; `seed` as a number shown for Random, `gate_length` as a knob on the last row, and a [gate lamp](module-faces.md#a-lamp-beside-one-jack) beside the `gate` jack. Above them its [note picture](module-faces.md#the-note-picture), 18 × 6, with a handle on `gate_length`. 18 × 15. |
| Displays | `gate`, lit while a note plays. `changes`, a count that moves on each step and each change of the held notes, so the picture follows them. |

- **The held set** is every input voice whose key is down, with its pitch and its velocity at its rise, in the order the keys rose (input voice order on one frame).
- **The sequence** plays the held set once per octave, `octaves` passes, each pass a period of the tuning higher than the last. Up sorts the held set by pitch, low first, equal pitches in key order, and plays it pass by pass, so held C4 and D5 over two octaves play C4 D5 C5 D6. Down is Up reversed. Up and down plays Up, then Up reversed without its two ends (C E G E, then C again). As played keeps the key order, octave by octave. Random picks any note of the sequence with one draw per step (stream 76).
- **A step** comes from the step reader, as on Chord. Phase: `division` steps per cycle of the phase, so the default plays sixteenth notes over a 4/4 bar. Clock: one step per rising clock. On each step the next note of the sequence starts, with its velocity, and then the note that plays ends. With no key down, a step starts nothing. With Phase, the first frame and a `reset` enter a step, as on Chord. With Clock, the first clock after the start or a `reset` is the first step, and nothing plays before it.
- **Each step is a new note** ([polyphony](polyphony.md), rule 22), so a key that plays on several steps plays a note on each.
- **A key pressed between steps waits for the next step.** *Why:* the notes stay on the grid of the phase or the clock, which is what a synced arpeggio is for.
- **When no key is down** after the frame's note-offs and note-ons, the note that plays ends on that frame. *Why:* with every key up, a note that waits for its gate length or the next step would drone on while the transport is stopped, or before a second clock.
- **With nothing on `phase`,** stopping the transport ends the note that plays on the stop frame, and no step plays until the transport runs again, as on Chord: with Phase not the first frame nor a `reset`, and with Clock no clock. A clock while stopped still measures the interval between clocks. So with the transport stopped an outside clock does not drive the Arpeggiator; to play from one, patch a phase made from that clock into `phase`. *Why:* there is no play gate input, and the transport is what says the patch is playing.
- **The place in the sequence** is a count that moves one on each step that plays, read modulo the sequence's length. *Why a count:* adding or releasing a key moves on from where the pattern is, not from its start.
- **`gate_length` and `division`** are read on the step and kept for its note (rule 3). With Phase, a note ends when how far the phase is from where the note started, in steps, either way, reaches `gate_length`. A note entered inside a step, on the first frame or after a `reset`, counts the part of the step already passed in the direction the phase moves: its place in the step if the phase runs forward, 1 minus its place if it runs back. One entered exactly at its gate length ends on the first frame the phase moves; one entered past it lasts to the next step. A note timed by the phase ends when `read` turns to Clock or Select, since its phase no longer counts. With Clock, a note ends `gate_length` × the frames between the last two clocks after its start; until two clocks have come it lasts the whole step, so under Legato the first note ties into the second. A `reset` forgets the interval, and this happens again. At 1 a note has no end of its own: it lasts until the next step starts, in Phase and in Clock, whatever the clock's interval.
- **`mode` at one voice:** in Legato a note that lasts to the next step ties into it: the gate stays high and the pitch moves, a slide. In Retrigger the next note rises after the one-sample low of polyphony rule 21. With more voices each step's note takes the voice free the longest ([polyphony](polyphony.md), rule 19), and a note that lasts to the next step ends on the frame the next one starts, so neighbouring notes overlap by nothing and need no low sample.
- **Order in a frame:** `reset`, the keys' note-offs and note-ons, the end of a note whose gate length has passed (never at a gate length of 1), then the step, so a chord struck on a step's frame plays on that step. *Why keys first:* a player who strikes a chord on the beat means it for that beat. With the step first, the step would find no key down and play nothing, and the chord would wait a whole step, so a chord sent on the beat by a sequencer would always sound one step late.
- **`reset`** goes back to the first note of the sequence, restarts the Random stream, and resets the step reader, as on Chord.
- **Latch** is Note hold's job. *Why:* there is one way to latch, before any note effect.
- **Words:** module "Plays the held notes one at a time, in a pattern, at a rate." `read` "Where the step comes from: the phase, or each clock, with a phase cable overriding both." `division` "Steps per phase cycle." `pattern` "The order the held notes play in." `octaves` "How many octaves the pattern climbs before it turns." `gate_length` "How much of each step a note lasts."

## Note repeat (MT-NOTE-04)

`core.note.repeat`: repeats notes as fading echoes, at a steady rate while held, or faster or slower each time like a bouncing ball. A source.

| | |
|---|---|
| Inputs | `pitch`, `gate`, `velocity`, `pressure`, `timbre`, `level` (`Voices`), as Voice assigner's. |
| Outputs | The five note outputs. |
| Parameters | `pattern`: 0 Echo (default), 1 Roll, 2 Bounce. `time_mode`: 0 Seconds (default), 1 Notes. `time`: 0.01 to 2 s, logarithmic, default 0.25 (Seconds). `note`: one of the Clock's note lengths ([clock](clock.md)), default 1/8 (Notes). `repeats`: whole 1 to 16, default 4 (Echo and Bounce). `velocity`: 0 to 1, shown as a percent, default 0.7. `ratio`: 0.5 to 2, default 0.75 (Bounce). `scale_steps`: whole −7 to 7, default 0. `gate_length`: 0.05 to 1, shown as a percent, default 0.5. `scale`: 0 Patch (default), 1 Own (rule 5). `voices` default 8, `mode` default Oldest. |
| Data | `scale`: as on Pitch math (Own only). |
| Panel | The [note picture](module-faces.md#the-note-picture) across the top, 18 × 6. Under it `pattern`, `time_mode`, and `mode` as selects in a row; `repeats`, `scale_steps`, and `voices` as numbers 6 units wide; and on the last row `time` as a knob or `note` (captioned "Time") as a select, one shown by the mode, then `velocity`, `ratio`, and `gate_length` as knobs. 18 × 15. `scale` in the inspector. |

- **Every setting is read on the input note's rise** (rule 3), so a repeat's times, pitch, and velocity are fixed when its note starts. The gap is `time`, or `note` at the tempo of the rise frame.
- **Echo:** the input note plays as it is. Then `repeats` copies start at 1, 2, ... gaps after its rise.
- **Roll:** while the key is down, a copy starts every gap after the rise, and the input note itself lasts only `gate_length` of a gap, or to its key's release if that comes first. Releasing the key ends the roll: no copy starts after it, and a copy that has started still lasts its length. The input note's waiting end is taken out of the list, so it does not hold a place. With `scale_steps`, each copy climbs on from the one before, up to 1,000 steps from the input's pitch either way.
- **Bounce:** like Echo, but each gap is the last one times `ratio`: below 1 the copies come faster and settle, above 1 they slow down. Copy `k` starts at `gap × (1 + ratio + … + ratio^(k−1))` after the rise. Every copy lasts `gate_length` of the first gap, `time` or `note`. Copies whose starts round onto one frame start there in copy order.
- **Copy `k`** (from 1) has the input's velocity at its rise times `velocity^k` (Roll: no fade), and its pitch moved `k × scale_steps` steps from the input's pitch at its rise ([moving a pitch by scale steps](#moving-a-pitch-by-scale-steps)). It lasts `gate_length` of a gap, at least one sample. Its pressure and timbre are the input's at its rise. Each time is rounded to whole samples once.
- **Each copy is a note of its own,** with its own `NoteId`, so copies overlap and steal by `mode`. The input note is a note of its own too, which follows its key ([polyphony](polyphony.md), rule 22).
- **The list** holds 256 future starts and ends. When it is full, the start due last is dropped, and an end is never dropped while a start is in the list, so a copy that starts also ends. When the list holds only ends and one more comes, the end due last is taken now: that note ends on this frame. *Why 256:* 16 keys with 16 copies each, rare in play.
- **Words:** module "Repeats notes as fading echoes, at a steady rate while held, or faster or slower each time like a bouncing ball." `pattern` "Echo: a set number of repeats. Roll: repeats while the key is held. Bounce: each gap is Ratio times the last." `time_mode` "Seconds: Time sets the gap. Notes: Note does, at the tempo." `time` "The gap between repeats." `note` "The gap between repeats, as a note length at the tempo when the key is pressed." `repeats` "How many repeats each note gets." `velocity` "Each repeat's velocity, as a share of the one before." `ratio` "Each gap is this many times the last." `scale_steps` "How many notes of the scale each repeat moves from the one before." `gate_length` "How much of a gap each repeat lasts."

*Not a duplicate:* Bounce (MT-MOD-05) makes triggers and a height from nothing; Repeater (MT-GATE-03) repeats one gate per voice copy. Note repeat repeats the notes it is given, with their pitch and velocity, as new notes.

## The shared halves of a note source

Every source that reads a note bundle shares two pieces of `crates/kudelma-modules/src/note/stream.rs` with Voice assigner, so the sources agree on what a note is:

- **The input half (`NoteReader`)** reads the note inputs of every input voice up to the widest of them, with one gate reader per input voice, and gives each frame's rises, falls, and latest finite values. On the first frame of a call, input voices past a narrower cable are released. This is Voice assigner's input, moved and named, with no change in behaviour.
- **The output half (`NoteWriter`)** holds the allocator, begins its frame with the `level` input when it has a cable, and writes the five outputs, with a voice that never had a note writing Note input's unused pitch.

Voice assigner uses both, and its reference renders are unchanged by the move.

## Players and monitors

Modules a player plays by hand, or reads to check what a MIDI device sends. XY pad and the Keyboard are controls on the tile; Key state and Note monitor read the MIDI input, as MIDI Note does ([polyphony](polyphony.md)) does, and listen to one channel or all (`channel`: 0 every channel, 1 to 16 one).

## XY pad (MT-UI-03)

`core.control.xy-pad`, named XY Pad: a point on a square. Its X and Y, and four corner levels that blend at a steady loudness.

| | |
|---|---|
| Inputs | none. |
| Outputs | `x`, `y` (modulation, 0 to 1). `top_left`, `top_right`, `bottom_left`, `bottom_right` (modulation, 0 to 1). |
| Parameters | `x`, `y`: 0 to 1, default 0.5, 5 ms glide. Both take modulation and MIDI learn, one per axis. |
| Panel | The [XY pad](panel-widgets.md#xy-pad) widget, captioned "Point", given the tile's full width of 11 and square ([A given size](panels.md#a-given-size)), with a tick in each corner for the output it names ([corner ticks](panel-widgets.md#xy-pad)). 10 × 10. The pad is the instrument, so it is as large as the tile allows. The six outputs stand above it, as every tile's ports stand above its panel. |

- **`x` and `y` outputs** are the glided parameters, so a cable or a modulation assignment from them moves as the point does. 0 is the left and the bottom edge.
- **The corner levels** are the equal-power blend over the square: `bottom_left = √((1 − x)(1 − y))`, `bottom_right = √(x(1 − y))`, `top_left = √((1 − x)y)`, `top_right = √(xy)`, with `x` and `y` clamped to 0 to 1 first. The squares of the four sum to 1 at every point, so four sources each scaled by one corner keep a steady power as the point moves. At a corner that corner is 1 and the others 0; at the centre each is 0.5. *Why the square root:* it is the equal-power (constant-power) pan law in each axis (C. Roads, *The Computer Music Tutorial*, MIT Press, 1996, the chapter on sound spatialisation), and the product of two equal-power pairs is again equal-power.
- **One job** (ADR-0081): there is no one-axis crossfader view. A crossfade between two sources is [Crossfade](p1-modules.md#mixing-and-shaping-mt-mix-01-mt-mix-02-mt-level-02-mt-level-03-mt-level-05); along the bottom edge the pad's `bottom_left` and `bottom_right` are an equal-power pair.
- **Spoken line:** "XY Pad, Point, X 0.50, Y 0.50".
- **Words:** module "A point on a square: its X and Y, and four corner levels that blend at a steady loudness." `top_left` "Loudest with the point in the top left corner. The four corners always blend to the same power."

*Not a duplicate:* Macro is one value; XY scope draws two signals and takes no input from the player.

## Key state (MT-IO-08)

`core.io.key-state`, named Key State: whether one key is held on the MIDI input, whether any is, and how many are.

| | |
|---|---|
| Inputs | none. It reads the MIDI input. |
| Outputs | `held` (gate): the chosen key is held. `any` (gate): at least one key is held. `count` (modulation, 0 to 128): how many keys are held. |
| Parameters | `key`: whole −60 to 67 semitones from middle C, unit `st`, default 0 (MIDI notes 0 to 127, as on [Note filter](#note-filter-mt-note-07)), read as a note name, "C4". `channel`: whole 0 to 16, default 0, read as "All" at 0 ([parameter text](port-and-parameter-text.md#rules), rules 7 and 8). |
| Panel | Numbers for `key` and `channel` in a row, and a readout of the count centred in a row below, one grid row lower so the readout's caption clears the boxes above. It says the count as "3 held", since the count is how many keys light Any. A [gate lamp](module-faces.md#a-lamp-beside-one-jack) beside each of the `held` and `any` jacks. 12 × 6. |

- **A key is held** from its note-on to its note-off. A note-on of velocity 0 is a note-off. A key is counted once per MIDI input, channel, and number, as MIDI Note tells notes apart, so a second note-on for a key already held changes nothing, and one note-off releases it. Messages on a channel `channel` does not accept are ignored. The sustain pedal holds no key.
- **Every key counts,** however many voices a synth has: `count` reaches 128 on one channel of one input, and more across channels and inputs. *Why:* the count is of keys, not voices.
- **Messages land on their frame,** as on [Controller input](p1-modules.md#controller-input-mt-io-04): every message at or before a frame is read before that frame is written, so the outputs are the same at any block size.
- **`channel` changes** count again from the keys held now on the channels it accepts. **`reset`** releases every key. A MIDI device that goes away sends the note-offs for what it held ([device changes](device-changes.md)), so its keys are released too.
- **Displays:** `held` and `any` (Gate, 0 or 1, for the lamps, so a key held for less than a block still lights them; [telemetry, Gate values](telemetry.md#gate-values)), `count` (Level, 0 to 128, a whole number).
- **Spoken line:** "Key State, Key C4, Channel all, held, 3 keys".
- **Words:** module "Reports whether one key is held on the MIDI input, whether any key is, and how many are." `count` "How many keys are held, on the channels it listens to."

*Not a duplicate:* Note values counts the voices of a note cable, up to 16, and knows no key number.

## Note monitor (MT-VIEW-04)

`core.display.note-monitor`, named Note Monitor: the last note and the last controller the MIDI input sent, to check a setup.

| | |
|---|---|
| Inputs, outputs | none. It reads the MIDI input. |
| Parameters | `channel`: whole 0 to 16, default 0, read as "All" at 0. |
| Displays | `note` (the last note-on's pitch, 0.1 per octave from middle C, shown as a note name such as "C4"), `velocity` (its velocity, 0 to 127), `controller` (the last controller: 0 to 127 a controller number, 128 pitch bend, 129 channel pressure), `value` (its value: 0 to 127, or −8,192 to 8,191 for pitch bend). All Level. |
| Panel | A row with a readout of the note and one of its velocity, and a row with a readout of the controller and one of its value, one grid row lower so its captions clear the boxes above. 12 × 6. `channel` in the inspector. |

- **Before the first message** the first box of each row says "None yet" under its caption, dim, with the second box blank ([readout words for no value yet](panel-widgets.md#readout)), so a player sees nothing has arrived yet. The spoken line says the same: "Note Monitor, No notes yet, No controllers yet".
- **The controller line** reads "CC 74" for a controller, "Pitch bend" or "Pressure" for the others. Each message replaces the last; a note-off changes nothing. *Why bend and pressure here:* a player checking a keyboard moves its wheels and presses its keys, and wants to see that they arrive.
- **No light, no list, and no channel line.** A module has at most four display values, and the four lines use them. *Why:* a list of past messages needs a widget the baseline does not have ([panel widgets](panel-widgets.md#out-of-scope)).
- **Spoken line:** "Note Monitor, Note C4, Velocity 100, CC 74, Value 64".
- **Words:** module "Shows the last note and the last controller the MIDI input sent, to check a setup."

*Not a duplicate:* Number display shows a signal; this reads MIDI before any module.

## Keyboard (MT-UI-04)

`core.control.keyboard`, named Keyboard: a piano keyboard on the tile. Pressing keys plays notes on its own voices. A source ([rules for sources](#rules-for-sources)).

| | |
|---|---|
| Inputs | `level` (modulation, `Voices`, default 0), for Quietest, as on MIDI Note. |
| Outputs | `pitch`, `gate`, `velocity`, `pressure`, `timbre`, per voice, as on MIDI Note. `pressure` and `timbre` are always 0. |
| Parameters | `octave`: whole −4 to 4, default 0, so the keys play C4 to B4 moved by `octave` octaves, from C0 to B8. `velocity`: 0.01 to 1, shown as a percent, default 0.8. `voices`: default 1. `mode`: default Legato. Transient: `key1` to `key12`, whole 0 to 1, default 0, each the hold of one key in pitch order from C ([transient parameters](transient-params.md)). |
| Panel | The [Keys](panel-widgets.md#keys) widget, 14 × 5, one unit in from each side, first. Under it one row: `octave` as a number and `velocity` as a knob. 14 × 8. `voices` and `mode` are in the inspector. *Why:* the keys and what changes how they play come first; voices and mode are set once per patch, not while playing (module designer, 2026-12-13). |

- **A key's rise is a note-on, its fall a note-off.** The note-on takes the key's pitch under `octave` and `velocity` on that frame, and keeps both until the note ends (rule 3), so turning `octave` while a key is held or latched never bends it. Every press plays at the one `velocity`, 80% unless the player turns it: the widget has no way to play softer or harder per key.
- **The voices** are handed out as on MIDI Note: `voices`, `mode`, and `level` follow [polyphony](polyphony.md), rules 12 and 18 to 28. *Why the default of one voice in Legato:* as on MIDI Note, a monophonic synth is the most common thing to play first.
- **A tap is at least 10 ms long.** A press and a release before the same buffer reach the module in order before it ([transient parameters](transient-params.md), rule 4), so the module keeps a latch for each key and a tap is never lost. Its gate then stays high for 10 ms, counted in samples, or until the key's next press. *Why 10 ms:* a gate one sample long is too short for an envelope to rise. *Why not one buffer:* a buffer's length changes with the audio settings, and the output must not (block-size invariance).
- **Keys are applied in pitch order** when several change before one buffer, so the same presses give the same voices at any block size.
- **Latched keys** are holds the widget keeps after the pointer or key lets go ([Keys](panel-widgets.md#keys)). The module sees them as held keys, so they follow every rule above. Backspace or Delete in the widget, or Panic, releases them.
- **`reset`** ends every note. The holds stay as the app set them; a key still held starts again at the next buffer.
- **Spoken line:** "Keyboard, C4 to B4, 2 keys held". Each key speaks for itself as the [Keys](panel-widgets.md#keys) widget says: "C4, held", "C4, latched".
- **Words:** module "A piano keyboard on the tile. Pressing keys plays notes on its own voices." `octave` "Moves the keys up or down by octaves: 0 plays C4 to B4." `velocity` "How hard every key plays, from 1% to 100%."

*Not a duplicate:* MIDI Note plays a device's keys; Chord makes a chord from a pitch. The Keyboard is the only source a player plays on the tile itself.

## Acceptance criteria

- [x] Pitch math: 2 scale steps in C major move E4 to G4, and E4 bent 20 cents up to G4 plus 20 cents. 0 steps leaves any pitch unchanged to the last bit (`two_scale_steps_move_e_to_g_and_keep_a_bend`, `no_moves_leave_the_pitch_unchanged_to_the_bit`).
- [x] Moving by scale steps: a scale note anchors on itself even beside a class of the tuning less than 0.01 cent above it, and a pitch a hair under a note anchors on that note (`a_scale_note_anchors_on_itself_beside_a_close_class` in `crates/kudelma-theory/src/snap/tests.rs`).
- [x] Pitch math: ratio 3 over 2 adds log2(1.5) / 10; `spread` 100 gives `low` and `high` 100 cents apart around `pitch` (`a_ratio_of_three_over_two_adds_a_just_fifth`, `spread_sets_low_and_high_apart_around_the_pitch`).
- [x] Pitch math and Note variation: a patch scale switch reaches both on its sample; with `scale` Own, the slot's scale is used and the patch scale is not (`a_key_change_reaches_pitch_math_on_its_sample`, `a_key_change_reaches_note_variation_on_its_sample`, and `own_uses_the_slot_and_not_the_patch_scale` in each module's tests).
- [x] Note filter: a note decided in range stays on `gate` while its pitch glides out of range; the next note goes to `rest` (`a_note_keeps_its_output_while_it_glides`).
- [x] Note filter: a crossed range reads the lower value as the low end (`a_crossed_range_reads_the_lower_end_as_low`).
- [x] Note variation: chance 1 with every amount at 0 is the input, bit for bit, for a gate of 0 and 1 (`every_amount_at_zero_passes_the_notes_through`).
- [x] Note variation: with its defaults, every note plays on time at its own pitch, up to 25% softer (`the_defaults_only_soften_the_notes`).
- [x] Note variation: chance 0 plays nothing; changing `chance` keeps the delays and pitches of the notes that still play (`chance_zero_plays_nothing`, `a_lower_chance_keeps_the_notes_that_still_play`).
- [x] Note variation: a late note keeps its length; a new rise while a late note sounds gives a one-sample low first (`a_late_note_keeps_its_length`, `a_note_due_while_a_late_one_sounds_gets_a_low_sample`).
- [x] Note variation: the same seed gives the same notes at block sizes 1, 77, and 512, and two voices of one bundle vary apart (`two_voices_vary_apart`, and every test at three block sizes).
- [x] Voice assigner's reference renders are bit-identical after the move to the shared halves (checked at tolerance 0 in the commit that moved them).
- [x] Note hold: From input passes notes through; Seconds and Notes set every length; Scaled 2 doubles each note (`from_input_ends_each_note_with_its_key`, `seconds_sets_every_length`, `notes_sets_the_length_at_the_tempo`, `scaled_doubles_each_note`).
- [x] Note hold: `hold` keeps released notes until it falls; `latch` keeps a chord until the next one, and turning it Off ends them; a held pitch pressed again retriggers its voice (`hold_keeps_notes_until_it_falls`, `latch_keeps_a_chord_until_the_next_one`, `turning_latch_off_ends_the_latched_notes`, `a_held_pitch_pressed_again_retriggers_its_voice`).
- [x] Strum: C E G on one frame start `time` apart, low first for Up and high first for Down, and each ends with its key; a single note is not delayed; a key released before its start never plays (`up_spreads_the_chord_from_the_lowest_note`, `down_spreads_the_chord_from_the_highest_note`, `each_note_ends_with_its_key`, `a_single_note_starts_on_its_rise`, `a_key_released_before_its_start_never_plays`).
- [x] Strum: Alternate turns on each chord; Random repeats from the seed and after `reset`; a `reset` on a rise frame acts before the chord (`alternate_turns_on_each_chord`, `random_orders_repeat_from_the_seed_and_after_a_reset`, `a_reset_on_a_rise_frame_acts_before_the_chord`).
- [x] Arpeggiator: Up, Down, Up and down (C E G E C), As played, and two octaves play the sequences of the spec; Random picks from the set by the seed (one test each in `arpeggiator.rs`).
- [x] Arpeggiator: Gate length follows the clock and the phase; a chord struck on a step's frame plays on that step; `reset` goes back to the first note (`clock_gate_length_follows_the_clock`, `phase_steps_follow_the_bar`, `a_chord_on_a_step_frame_plays_on_that_step`, `reset_goes_back_to_the_first_note`).
- [x] Note repeat: Echo velocities fall by `velocity` per copy; Bounce gaps shrink by `ratio`; Roll repeats while the key is down, and a copy that has started keeps its length; copies climb by scale steps; a note keeps its settings (one test each in `note_repeat.rs`). A released Roll note frees its place in the list (`a_released_roll_note_frees_its_place_in_the_list`).
- [x] Note repeat: a full list drops the start due last and keeps every end; a list full of ends ends the note due last now (`a_full_list_drops_the_start_due_last`, `a_list_full_of_ends_gives_back_the_end_due_last`).
- [x] Sources, at block sizes 1, 77, and 512 (every harness test in `note_hold.rs`, `strum.rs`, `arpeggiator.rs`, and `note_repeat.rs`): `Module::reset` returns each to its start (rule 4; `module_reset_returns_to_the_start` in each file); a note past its key or a copy keeps the pressure and timbre of its release or its rise (rule 6; `a_note_past_its_key_keeps_its_pressure_and_timbre`, `a_copy_keeps_the_pressure_and_timbre_of_the_rise`); a scheduled note steals with a one-sample low (rule 2; `a_scheduled_note_steals_with_a_one_sample_low`).
- [x] Note hold: a full list ends the note that started first; two keys on one pitch hand the note to the later key; `hold` keeps latched notes when `latch` turns Off (`a_full_list_ends_the_note_that_started_first`, `a_second_key_on_a_pitch_takes_the_note`, `hold_keeps_latched_notes_when_latch_turns_off`).
- [x] Strum: a single note turns Alternate; a `seed` change sets Alternate back to Up; a delayed note starts with its key's values on its start frame (`a_single_note_turns_alternate`, `a_seed_change_sets_alternate_back_to_up`, `a_delayed_note_starts_with_its_keys_values_then`).
- [x] Arpeggiator: the last release ends the note after one clock; a transport stop ends it under the bar phase; Legato at full gate length ties the steps and Retrigger gives a one-sample low; a note entered past its gate length lasts to the next step; a key pressed between steps waits; an added key keeps the place; a Clock-mode `reset` forgets the interval (`the_last_release_ends_the_note_after_one_clock`, `a_transport_stop_ends_the_note_under_the_bar_phase`, `legato_at_full_gate_length_ties_the_steps`, `a_note_entered_past_its_gate_length_lasts_to_the_next_step`, `a_key_pressed_between_steps_waits_for_the_next_step`, `an_added_key_keeps_the_place_in_the_pattern`, `a_clock_reset_forgets_the_interval`).
- [x] Note repeat: every Bounce copy lasts Gate length of the first gap (`bounce_copies_last_gate_length_of_the_first_gap`).
- [x] Arpeggiator, at block sizes 1, 77, and 512: a `reset` while a note plays gives the next step a new note that sounds, in Clock and in Phase at gate length 1; under Legato the first Clock note ties into the second, again after a `reset`; with Clock, a transport stop ends the note and holds back the steps until it runs; a note entered on a phase that runs back counts the part passed the way the phase moves; a note entered exactly at its gate length ends when the phase moves; a phase note ends when `read` turns to Clock (`a_reset_while_a_note_plays_gives_the_next_step_a_new_note`, `a_reset_inside_a_full_length_note_plays_a_new_one`, `the_first_clock_note_ties_under_legato`, `a_transport_stop_holds_back_clock_steps`, `a_backward_entry_counts_the_part_passed_the_way_the_phase_moves`, `a_note_entered_at_its_gate_length_ends_when_the_phase_moves`, `a_phase_note_ends_when_read_turns_to_clock`).
- [x] Arpeggiator: with nothing on `phase` and the transport stopped, Phase mode plays no step, on the first frame or a `reset`; the clocks while stopped still measure the interval; octaves play the held set pass by pass for Up and Down (`a_stopped_transport_holds_back_phase_steps`, `a_transport_stop_holds_back_clock_steps`, `octaves_play_the_held_set_pass_by_pass`).
- [x] Strum: `time` reads NaN as its default and +inf as its top (`time_reads_nan_as_the_default_and_infinity_as_the_top`); starts due on one frame keep the order they were queued in (`starts_due_together_keep_the_order_they_were_queued_in`). Note hold: a key past a narrowed cable does not keep the latch (`a_key_past_a_narrowed_cable_does_not_keep_the_latch`).
- [x] Strum: equal pitches keep input voice order under Up and Down (`equal_pitches_keep_voice_order_both_ways`). Note repeat: a copy steals a voice with a one-sample low (rule 2; `a_copy_steals_with_a_one_sample_low`).
- [x] Sources never allocate with many keys and full lists: a 16-key Arpeggiator over four octaves, 16-note strums, a full Note repeat list, and a full Note hold list (`note_sources_never_allocate_with_full_lists` in `no_alloc.rs`). Each recovers from huge inputs once clean notes follow (`every_note_source_recovers_after_clean_notes` in `extreme.rs`), and a voice past the first drops a huge note once a clean one takes it again (`a_note_source_reusing_a_voice_drops_its_huge_note`).
- [x] Each module has a reference render, a help page, a module sheet, and its catalogue status (`reference::note_set::note_filter`, `reference::pitch_set::pitch_math`, `reference::note_set::note_variation`, `reference::note_set::note_hold`, `reference::note_set::strum`, `reference::note_set::arpeggiator`, `reference::note_set::note_repeat`; `docs/modules/`; the sheets were drawn and looked at for review).

- [x] XY pad: the squares of the four corners sum to 1 on an 11 × 11 grid, each corner is 1 at its own corner and all are 0.5 at the centre; a moved point glides over about 5 ms (`the_corners_keep_a_steady_power`, `the_point_glides` in `players.rs`).
- [x] Key state: a key is held from note-on to note-off, a repeated note-on counts once, velocity 0 is a note-off, messages land on their frame at block sizes 1, 77, and 300, `channel` filters and recounts at once, `reset` releases (`key_state_follows_note_on_and_off`, `key_state_is_block_size_invariant`, `key_state_listens_to_its_channel`, `key_state_watches_its_key`).
- [x] Note monitor: "None yet" on each row before any message, and "No notes yet, No controllers yet" in the spoken line (`a_readout_says_its_words_before_a_value_arrives`), then the last note, controller, pitch bend, or pressure; a note-off changes nothing; `channel` filters; `reset` forgets (`note_monitor_shows_the_last_note_and_controller`, `note_monitor_listens_to_its_channel`).
- [x] XY pad and Key state have reference renders (`reference::ui_set::xy_pad`, `reference::midi_set::key_state`). Note monitor has no outputs, so it has no render. All three have help pages, module sheets, and their catalogue status.

## Out of scope

- **Keeping a pitch inside a register** (Pitch math, proposed in the catalogue).
- **Dropping a note that repeats one still sounding** (Note filter, proposed in the catalogue).
- **Routing by MIDI channel** (Note filter, above).
- **Accents, ratchets, and a step lane on the Arpeggiator.** A sequencer does those.
- **A gather window on Strum** for chords played by hand: a hand already spreads its notes.
