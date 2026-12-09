# Note Effects and Players Specification

Modules that change notes on their way to a synth, and modules a player plays or reads to check a setup: pitch math, note filters, random variation, and the shared rules they follow.

- **Kind:** living specification.
- **Status:** Implemented: the shared rules, the shared halves of a note source, Pitch math, Note filter, and Note variation. Agreed with the M3 navigator on 2026-12-08 ([#997](https://github.com/brylie/LoomDSP/issues/997), [#1003](https://github.com/brylie/LoomDSP/issues/1003)).
- **Decision behind it:** [ADR-0038](../adr/0038-notes-travel-as-per-voice-signals.md) (notes are per-voice signals), [ADR-0068](../adr/0068-gate-inputs-switch-with-hysteresis.md) (gate thresholds), [ADR-0043](../adr/0043-unpatched-means-normalled.md) (normals).
- **Use case and requirements:** UC2 (live play), UC10 (sequence chords and note clips). FR-LIB-13, FR-VOICE-02 to FR-VOICE-04.
- **Background:** [Voices and polyphony](../learn/voices-and-polyphony.md), [Notes and chords](../learn/notes-and-chords.md), [Pitch](../learn/pitch.md), [Repeatable randomness](../learn/repeatable-randomness.md).
- **Prior art:** none needed. Transposing by scale steps and random humanising are common ideas in music software; the rules and names here are our own.
- **Issues:** [#997](https://github.com/brylie/LoomDSP/issues/997) (note effects), [#1003](https://github.com/brylie/LoomDSP/issues/1003) (players and monitors).
- **Code:** `crates/loom-modules/src/note/` (`stream.rs`: the input and output halves every note source shares; `variation.rs`, `filter.rs`), `crates/loom-modules/src/pitch/math.rs`, and `loom_theory::snap::steps_from` (`crates/loom-theory/src/snap.rs`). Tests are in `crates/loom-modules/tests/pitch_math.rs`, `note_filter.rs`, and `note_variation.rs`, with reference renders in `tests/reference.rs`.

## Goal

> I play chords on my keyboard into an 8-voice synth. I put Pitch math after Note input and set it to 2 scale steps, so every chord is a third higher and stays in key. I add Note filter to send my low notes to a bass and the rest to a pad. Then Note variation makes the pad a little loose: some notes start a few milliseconds late and some a little softer, and the same patch plays the same way each time it loads.

## Which modules see every voice

A note effect is one of two kinds. The question that sorts them: does it need to see other voices, move a note to another voice, or make more notes than arrive?

| Kind | Ports | What it costs |
|---|---|---|
| **Per voice.** No. | Its note inputs are `Downmix`, so a bundle makes it run once per voice ([polyphony](polyphony.md), rule 4). Each copy changes the note on its own voice. | Nothing new: the engine copies it, and it allocates no voice. |
| **Source.** Yes. | `Channels::Voices` note inputs, the shared allocator, the five outputs, and `voices`, `mode`, and `level` ([polyphony](polyphony.md), rules 12, 18 to 28). | It runs as one instance and hands its notes to its own voices. |

Pitch math, Note filter, and Note variation are per voice.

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

Pitch math and Note variation move a pitch by `n` scale steps with one shared function, `loom_theory::snap::steps_from`:

1. The pitch's **anchor** is the scale note at or below it (in cents, with the tuning's classes and period). A scale note up to 0.01 cent above the pitch also counts as at it. A pitch carried as an `f32` can land a hair under its own note (F5 reads about 0.00001 cent low), and without this slack it would anchor on the note below.
2. The anchor moves `n` notes along the scale: up for positive `n`, down for negative, on into the next or the last period.
3. The result keeps the pitch's distance from its anchor, in cents. So a pitch bent 20 cents above E stays 20 cents above the note it lands on.

`n` of 0 returns the pitch unchanged, to the last bit. *Why the note at or below:* it is the rule [Chord](p2-modules.md#resolving-a-chord) uses to count scale steps from a root that is not in the scale, so the two agree. *Why keep the distance:* a bend or a vibrato on the input survives the move, and a pitch on a scale note lands on a scale note.

## Pitch math (MT-PITCH-01)

`loom.pitch.math`: moves a pitch by scale steps, octaves, semitones, and a frequency ratio, adds a second pitch, and gives a pair spread around the result. Per voice.

| | |
|---|---|
| Inputs | `pitch` (pitch, default 0), `add` (pitch, default 0). Both `Downmix`. |
| Outputs | `pitch`, `low`, `high` (pitch). |
| Parameters | `scale_steps`: whole −24 to 24, default 0. `octave`: whole −4 to 4, unit `oct`, default 0. `semitones`: whole −12 to 12, unit `st`, default 0. `ratio_top` and `ratio_bottom`: whole 1 to 16, default 1. `spread`: 0 to 1,200 cents, default 0, 5 ms glide. `scale`: 0 Patch (default), 1 Own (rule 5). |
| Data | `scale`: a one-lane gate pattern, one cell per pitch class (Own only, rule 5). |
| Panel | Numbers for `scale_steps`, `octave`, and `semitones` in a row; numbers for `ratio_top` and `ratio_bottom` below them, with a knob for `spread` after them, the row centred. The numbers are 6 units wide, as on Chord, so a modulation dot clears their captions. 18 × 5. `scale` in the inspector, as on Chord. |

- **The order:** `pitch = steps(input, scale_steps) + octave × 0.1 + semitones × 0.1 / 12 + log2(top / bottom) / 10 + add`. `low` is `pitch − spread / 24,000` and `high` is `pitch + spread / 24,000`, so the two are `spread` cents apart, centred on `pitch`. *Why scale steps first:* a scale step is counted on the input's own note. After a move by semitones the note would sit between scale notes and count from another anchor.
- **Scale steps** follow rule 5, read on every frame, so a scale switch moves the output on its sample.
- **The ratio** is a frequency ratio, `ratio_top / ratio_bottom`: 3 and 2 give a just fifth (+702 cents), 2 and 1 an octave. *Why two whole numbers:* the ratios a player means are small whole-number ratios, and two counts say them exactly.
- **`add`** is a second pitch summed in, 0.1 per octave, so a Pitch constant or an LFO patched there moves every voice.
- **`spread`** glides over 5 ms, as a continuous control does; the whole-number parameters do not.
- A non-finite `pitch` or `add` reads as 0 for that frame (rule 6 for a per-voice module with no note to keep).
- **Words** (ADR-0016): module "Moves a pitch by scale steps, octaves, semitones, or a ratio, adds a second pitch, and gives a pair spread around it." `scale_steps` "Moves the pitch along the scale by this many notes." `ratio_top` "The top of a frequency ratio: 3 over 2 is a fifth." `spread` "How far apart the Low and High outputs are, centred on the pitch."

*Not a duplicate:* Pitch quantiser snaps a pitch to a scale; Pitch constant makes a pitch; Add sums two signals but knows no scale or ratio.

## Note filter (MT-NOTE-07)

`loom.note.filter`, named Note Filter: passes the notes inside a pitch and velocity range on one gate, and the rest on another. Per voice.

| | |
|---|---|
| Inputs | `pitch` (pitch, default 0), `gate` (gate, default 0), `velocity` (modulation, 0 to 1, default 1). All `Downmix`. |
| Outputs | `gate` (gate): the notes in range. `rest` (gate): the notes out of range. |
| Parameters | `lowest_note`, `highest_note`: −60 to 67 semitones from middle C, unit `st`, defaults −60 and 67 (MIDI notes 0 to 127). `lowest_velocity`, `highest_velocity`: 0 to 1, shown as a percent, defaults 0 and 1. |
| Panel | A range widget for the notes, captioned "Notes", and one for the velocities, captioned "Velocity", one above the other. 6 × 4. |

- **A note is in range** when its pitch, in semitones from middle C (pitch × 120), is from `lowest_note` to `highest_note`, and its velocity is from `lowest_velocity` to `highest_velocity`, both ends included. Where a low end is above its high end (modulation can do it), the lower value is the low end ([range widget](panel-widgets.md#range)). Both note ends have a slack of 1e-4 semitone, because a note's `f32` pitch can land a hair outside its own semitone (note 63 reads 62.999996), and without it a range of one note could miss that note.
- **The test is made on the note's rise** (rule 3), with the pitch and velocity of that frame. While the gate stays high, the note stays on the output it took, so a glide or a turned range never moves a note that sounds. The other output stays low.
- **The pitch and velocity are not sent on.** Patch them from the source, as with any gate split. *Why:* a thru output would only copy a cable the player already has.
- **No routing by MIDI channel.** A voice's channel is not on a note bundle ([polyphony](polyphony.md#out-of-scope)), so Note input's `channel` picks a channel: one Note input per channel. *Why:* the channel would be a sixth signal on every source for one module.
- **Words:** module "Passes notes inside a pitch and velocity range on one gate, and the rest on another." `gate` output "High for each note inside both ranges." `rest` "High for each note outside a range."

*Not a duplicate:* Compare tests one signal against a level; this tests a note once, at its start, against two ranges.

## Note variation (MT-NOTE-05)

`loom.note.variation`: small random changes to each note: whether it plays, how late it starts, its velocity, and its pitch in scale steps. Per voice, seeded.

| | |
|---|---|
| Inputs | `pitch` (pitch, default 0), `gate` (gate, default 0), `velocity` (modulation, 0 to 1, default 1), `reset` (trigger, default 0). All `Downmix`. |
| Outputs | `pitch`, `gate`, `velocity`. |
| Parameters | `chance`: 0 to 1, shown as a percent, default 1. `delay`: 0 to 0.25 s on the [time mapping](modulation.md#parameter-mapping), default 0. `velocity`: 0 to 1, shown as a percent, default 0. `scale_steps`: whole 0 to 7, default 0. `seed` ([rule 7](#rules)). `scale`: 0 Patch (default), 1 Own (rule 5). |
| Data | `scale`: a one-lane gate pattern, one cell per pitch class (Own only, rule 5). |
| Panel | Knobs for `chance`, `delay`, and `velocity` in a row; `scale_steps` and `seed` as numbers 6 units wide below, a row apart so their captions do not run into the knobs'. 12 × 6. `scale` in the inspector, as on Chord. |

- **Each rise draws four numbers,** one from each of four streams, in the order chance, delay, velocity, pitch, on every rise, whether the note plays or not. *Why every draw every time:* the sequence stays in step with the notes, so lowering `chance` does not reshuffle the pitches and delays of the notes that still play.
- **`chance`:** the note plays when its draw is below `chance`. At 1 every note plays; at 0 none does. A note that does not play changes no output: its gate stays low and its fall does nothing.
- **`delay`:** the note starts `draw × delay` later, rounded to whole samples, and ends the same time after its input ends, so it keeps its length. If the output was high on the frame before the note starts (an earlier late note still sounding), that earlier note ends at the new note's rise, and the new note starts no earlier than the next frame, so the gate has its low sample ([polyphony](polyphony.md), rule 21). A note always lasts at least one sample. Notes start in the order they arrived: a note due before an earlier late note has started waits for it, and then starts after its low sample. Two effects follow, and both are intended. A late note still sounding when the next rise arrives takes that rise's pitch offset and velocity factor from the rise frame on, because the outputs carry the newest rise's draws (see *Before a note plays*). A late note whose successor is already due when it starts sounds for one sample only. *Why accept them:* both happen only when notes follow each other faster than `delay`, where the notes blur anyway, and avoiding them would mean keeping a pitch offset and a velocity factor for every waiting note. At most 32 notes wait at once; a rise that would be one more does not play, though it still draws its four numbers. *Why only later:* a module cannot play a note before it arrives. *Why a limit:* the notes wait in a fixed list, so nothing is allocated while the module runs, and 32 notes inside a quarter of a second on one voice is far past any played part.
- **The gate output** is 1 while a note that plays sounds and 0 otherwise, as Note filter's are.
- **`velocity`:** the output velocity is the input's, frame by frame, times `1 − velocity × draw`, with the draw made at the rise, clamped to 0 to 1. A factor of exactly 1 passes the input as it is. *Why only softer:* a loud note pushed louder would stop at 1, so the variation would not be even.
- **`scale_steps`:** the note moves by a whole number of scale steps from −`scale_steps` to +`scale_steps`, each equally likely, with the scale of the rise frame (rule 5). The move is kept as an offset for the whole note: the `pitch` output is the input pitch plus that offset, so a glide on the input still glides.
- **Before a note plays,** the `pitch` output already carries the new note's offset from its rise frame, so an envelope that starts late reads the right pitch. After the note ends, the outputs hold (rule 24 of [polyphony](polyphony.md)).
- **`reset`** restarts the four streams from the seed, before any rise on the same frame (M2 rule 2). It does not end a note.
- **With every amount at its default,** chance 1 and the rest 0, the outputs are the inputs, sample for sample. *Why say it:* a player can leave the module in a patch and turn it up during a set.
- **Seeds:** stream numbers 71 to 74 of `crate::rand::stream`, listed with the others there.
- **Words:** module "Small random changes to each note: whether it plays, how late it starts, its velocity, and its pitch." `chance` "How likely each note is to play." `delay` "Each note starts up to this much later." `velocity` "Lowers each note's velocity by up to this share." `scale_steps` "Moves each note by up to this many notes of the scale, up or down."

*Not a duplicate:* Chance passes triggers, and Random makes values; this changes a note as a note, so its pitch, gate, and velocity stay together.

## The shared halves of a note source

Every source that reads a note bundle shares two pieces of `crates/loom-modules/src/note/stream.rs` with Voice assigner, so the sources agree on what a note is:

- **The input half (`NoteReader`)** reads the note inputs of every input voice up to the widest of them, with one gate reader per input voice, and gives each frame's rises, falls, and latest finite values. On the first frame of a call, input voices past a narrower cable are released. This is Voice assigner's input, moved and named, with no change in behaviour.
- **The output half (`NoteWriter`)** holds the allocator, begins its frame with the `level` input when it has a cable, and writes the five outputs, with a voice that never had a note writing Note input's unused pitch.

Voice assigner uses both, and its reference renders are unchanged by the move.

## Acceptance criteria

- [x] Pitch math: 2 scale steps in C major move E4 to G4, and E4 bent 20 cents up to G4 plus 20 cents. 0 steps leaves any pitch unchanged to the last bit (`two_scale_steps_move_e_to_g_and_keep_a_bend`, `no_moves_leave_the_pitch_unchanged_to_the_bit`).
- [x] Pitch math: ratio 3 over 2 adds log2(1.5) / 10; `spread` 100 gives `low` and `high` 100 cents apart around `pitch` (`a_ratio_of_three_over_two_adds_a_just_fifth`, `spread_sets_low_and_high_apart_around_the_pitch`).
- [x] Pitch math and Note variation: a patch scale switch reaches both on its sample; with `scale` Own, the slot's scale is used and the patch scale is not (`a_key_change_reaches_pitch_math_on_its_sample`, `a_key_change_reaches_note_variation_on_its_sample`, and `own_uses_the_slot_and_not_the_patch_scale` in each module's tests).
- [x] Note filter: a note decided in range stays on `gate` while its pitch glides out of range; the next note goes to `rest` (`a_note_keeps_its_output_while_it_glides`).
- [x] Note filter: a crossed range reads the lower value as the low end (`a_crossed_range_reads_the_lower_end_as_low`).
- [x] Note variation: chance 1 with every amount at 0 is the input, bit for bit, for a gate of 0 and 1 (`every_amount_at_its_default_passes_the_notes_through`).
- [x] Note variation: chance 0 plays nothing; changing `chance` keeps the delays and pitches of the notes that still play (`chance_zero_plays_nothing`, `a_lower_chance_keeps_the_notes_that_still_play`).
- [x] Note variation: a late note keeps its length; a new rise while a late note sounds gives a one-sample low first (`a_late_note_keeps_its_length`, `a_note_due_while_a_late_one_sounds_gets_a_low_sample`).
- [x] Note variation: the same seed gives the same notes at block sizes 1, 77, and 512, and two voices of one bundle vary apart (`two_voices_vary_apart`, and every test at three block sizes).
- [x] Voice assigner's reference renders are bit-identical after the move to the shared halves (checked at tolerance 0 in the commit that moved them).
- [x] Each module has a reference render, a help page, a module sheet, and its catalogue status (`reference::note_filter`, `reference::pitch_math`, `reference::note_variation`; `docs/modules/`; the sheets were drawn and looked at for review).

## Out of scope

- **Keeping a pitch inside a register** (Pitch math, proposed in the catalogue).
- **Dropping a note that repeats one still sounding** (Note filter, proposed in the catalogue).
- **Routing by MIDI channel** (Note filter, above).
