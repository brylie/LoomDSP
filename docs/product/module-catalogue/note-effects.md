# Note effects

Part of the [module catalogue](../module-catalogue.md), which says how to read an entry and how to change one.

Notes travel as per-voice signals ([ADR-0038](../../adr/0038-notes-travel-as-per-voice-signals.md)): a gate, a pitch, a velocity, and expression, one value per voice in a polyphonic bundle. Every type here gives notes in that form, and every one but Chord, a source, takes them too. Each allocates voices with the shared allocator ([polyphony](../../design/polyphony.md#allocation)).

| ID | Type | What it does | Traits | Phase | Req. | Status |
|---|---|---|---|---|---|---|
| MT-NOTE-01 | Arpeggiator | Plays held notes one at a time in a pattern. | Timebase, Seed | M3 | FR-LIB-13 | Built (`core.note.arpeggiator`, [spec](../../design/note-effects.md#arpeggiator-mt-note-01)) |
| MT-NOTE-02 | Chord | Makes one chord from a pitch: a root from a keyboard, a sequencer, or a knob, a shape, and a voicing, as pitches on several voices with their gates. The row of chords in a lane of its own is the Chord Sequencer (MT-SEQ-07). | Scale awareness | M3 | FR-LIB-13 | Built (`core.pitch.chord`, [ADR-0082](../../adr/0082-chord-makes-one-chord.md)) |
| MT-NOTE-03 | Strum | Spreads the notes of a chord in time. | Seed | M3 | FR-LIB-13 | Built (`core.note.strum`, [spec](../../design/note-effects.md#strum-mt-note-03)) |
| MT-NOTE-04 | Note repeat | Repeats notes: as fading echoes, at a steady rate while held, or speeding up or slowing down like a bouncing ball. It repeats the notes it is given; Bounce (MT-MOD-05) makes the triggers and a height value itself. | Timebase, Scale awareness | M3 | FR-LIB-13 | Built (`core.note.repeat`, [spec](../../design/note-effects.md#note-repeat-mt-note-04)) |
| MT-NOTE-05 | Note variation | Small random changes to timing, velocity, and pitch, and a chance that a note plays at all. | Seed, Scale awareness | M3 | FR-LIB-13 | Built (`core.note.variation`, [spec](../../design/note-effects.md#note-variation-mt-note-05)) |
| MT-NOTE-06 | Note hold | Sets or scales note lengths, or holds notes after the keys are released. | Timebase | M3 | FR-LIB-13 | Built (`core.note.hold`, [spec](../../design/note-effects.md#note-hold-mt-note-06)) |
| MT-NOTE-07 | Note filter and split | Passes or routes notes by pitch or velocity. A voice's MIDI channel is not on a note bundle, so one Note input per channel routes by channel. Proposed: dropping a note that repeats one still sounding. | | M3 | New | Built (`core.note.split`, [spec](../../design/note-effects.md#note-filter-mt-note-07)) |
| MT-NOTE-08 | Chord Extend | Finds the root of a chord and stacks a chosen 7th, 9th, 11th, or 13th on it, from the patch scale or from that scale mirrored, with the root on an output of its own for a bass. It reads the chord as a whole, where the later mode of Chord (MT-NOTE-02) adds notes to each note. | Scale awareness | M3 | New | Idea |
| MT-NOTE-09 | Note join | Puts the notes of two sources on one set of voices, so a player can play over a running phrase on one synth. | | M3 | New | Specified ([Note Join](../../design/note-join.md)) |
