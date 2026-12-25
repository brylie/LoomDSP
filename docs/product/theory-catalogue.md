# Theory Catalogue

The theory catalogue lists the music theory Kudelma plans to hold in its `kudelma-theory` crate, in our own words. It is the long list of what the crate can grow into, so each idea has a home before anyone designs it. The [module catalogue](module-catalogue.md) says which modules a player gets; this catalogue says which pieces of theory those modules can share.

Status: **Draft** (2026-12-04). Open for discussion.

- **Decision behind it:** [ADR-0067](../adr/0067-music-theory-lives-in-loom-theory.md) (music theory lives in `kudelma-theory`).
- **How it is written:** [ADR-0018](../adr/0018-clean-room-module-development.md) (clean room). Entries name ideas from music theory, not from other products.

## How to read it

Each entry is one **capability**: a piece of theory that code can compute, check, or generate. It is not a module and not a design.

- **IDs** look like `TH-CHORD-03` (TH for "theory"). They are stable, like module type IDs: if an entry is dropped, mark it **Withdrawn** instead of reusing the ID.
- **Used by** names the module types (`MT-`), use cases (`UC`), or requirements (`FR-`) that would call it. "None yet" means the theory is listed for later.
- **Status** is **Built** (with the crate that holds it), **Planned (batch G)** (being built for M3's scale, quantiser, sequencer, and Chord), **Planned** (promised, with no batch yet), or **Idea** (named, not designed, nothing promised).
- **Source** is the kind of work the entry rests on: a **textbook** (harmony, counterpoint, tuning, or set theory texts), a **paper**, or a **standard** (such as the MIDI Tuning Standard). A pull request that builds an entry cites the specific work it used.
- Entries hold no design. Its specification is written when an entry is built.

## Changing the catalogue

- Add or change an entry in a pull request, in the same style: a plain name and one sentence.
- Describe the theory, not another product's feature (ADR-0018).
- When an entry is built, set its status to Built, name the crate that holds it, and add the modules that use it to **Used by**.

---

## Pitch and tuning

| ID | Capability | What it is | Used by | Status | Source |
|---|---|---|---|---|---|
| TH-PITCH-01 | Equal divisions | Divides an interval, usually the octave, into any number of equal steps, and gives the pitch of each step. | MT-PITCH-03, FR-LIB-29 | Built (`kudelma-theory`) | Textbook |
| TH-PITCH-02 | Just ratios | Steps given as whole-number frequency ratios, such as 3/2 and 5/4, and their pitches. | MT-PITCH-03, FR-LIB-29 | Built (`kudelma-theory`) | Textbook |
| TH-PITCH-03 | Cents | Converts a frequency ratio to cents, and cents to Kudelma's pitch units (0.1 per octave). | MT-PITCH-03, MT-PITCH-01 | Built (`kudelma-theory`) | Textbook |
| TH-PITCH-04 | Scale step pitch | The pitch of any step of a tuning, counted from a root, across octaves or other repeat intervals. | MT-PITCH-02, MT-SEQ-01, MT-NOTE-02 | Built (`kudelma-theory`) | Textbook |
| TH-PITCH-05 | Scala scale files | Reads a `.scl` scale description from text into a tuning, with no file access. | MT-PITCH-03, FR-LIB-29 | Built (`kudelma-theory`) | Standard |
| TH-PITCH-06 | Scala keyboard maps | Reads a `.kbm` keyboard map: which key plays which step, and the reference key and pitch. | MT-PITCH-03 | Idea | Standard |
| TH-PITCH-07 | MIDI Tuning Standard | Reads and writes tuning messages, so outside instruments can share a tuning. | MT-PITCH-03, FR-LIB-29 | Idea | Standard |
| TH-PITCH-08 | Reference pitch | The pitch of a reference note, such as A at 440 Hz, and the move of a whole tuning to another reference. | MT-PITCH-03 | Idea | Standard |
| TH-PITCH-09 | Microtonal steps | Steps smaller than a semitone, and their names, in tunings with many divisions. | MT-PITCH-03, MT-PITCH-02 | Idea | Textbook |
| TH-PITCH-10 | Nearest step | Finds the step of a scale nearest to a pitch, with a margin so a pitch near the middle does not flicker between two steps. | MT-PITCH-02, MT-FX-17 | Planned (batch G) | Textbook |
| TH-PITCH-11 | Move by scale steps | Moves a pitch a whole number of notes along a scale, counted from the scale note at or below it, keeping its distance from that note. | MT-PITCH-01, MT-NOTE-05, MT-NOTE-04 | Built (`kudelma-theory`, `snap::steps_from`) | Textbook |

## Intervals and spelling

| ID | Capability | What it is | Used by | Status | Source |
|---|---|---|---|---|---|
| TH-INT-01 | Note names | Names a pitch class and octave, such as C4 or F♯3, and reads such names back. | MT-PITCH-03, MT-SEQ-01, UC10 | Planned (batch G) | Textbook |
| TH-INT-02 | Interval names | Names the interval between two notes by its number and quality, such as a minor third or a perfect fifth. | MT-NOTE-02 | Idea | Textbook |
| TH-INT-03 | Spelling in a key | Picks the letter name of a note from the key, so the same pitch reads as F♯ in one key and G♭ in another. | MT-NOTE-02, UC10 | Idea | Textbook |
| TH-INT-04 | Naming systems | Note names in more than one system, such as letter names, fixed solfège, and movable solfège. | None yet | Idea | Textbook |

## Scales and modes

| ID | Capability | What it is | Used by | Status | Source |
|---|---|---|---|---|---|
| TH-SCALE-01 | Built-in scales | A table of named scales as sets of steps over a tuning, with a root. | MT-PITCH-03, TR-08 | Idea | Textbook |
| TH-SCALE-02 | Modes | The scales made by starting one scale on each of its own steps. | MT-PITCH-03 | Idea | Textbook |
| TH-SCALE-03 | Pitch-class sets | A set of pitch classes, its transpositions and inversions, and its prime form. | TH-SCALE-05, TH-SER-01 | Idea | Textbook |
| TH-SCALE-04 | Scale relations | How two scales relate: shared notes, which one is a mode of the other, and the distance between them. | None yet | Idea | Textbook |
| TH-SCALE-05 | Scale finder | Names the scales that hold a given group of notes, best match first. | MT-PITCH-03, UC10 | Idea | Paper |

## Chords

| ID | Capability | What it is | Used by | Status | Source |
|---|---|---|---|---|---|
| TH-CHORD-01 | Chord symbols | Reads a chord symbol, such as Am7 or C/G, into its root, quality, and added notes, and writes one back. | MT-NOTE-02, MT-SEQ-07, UC10 | Planned | Textbook |
| TH-CHORD-02 | Chord resolution | Turns a chord into the notes it holds, in a scale or as fixed intervals. | MT-NOTE-02, MT-SEQ-07 | Built (`kudelma-theory`) | Textbook |
| TH-CHORD-03 | Quality, extensions, and alterations | Triad qualities, sevenths, ninths and beyond, and raised or lowered notes. | MT-NOTE-02 | Idea | Textbook |
| TH-CHORD-04 | Inversions | Which chord note is lowest: root position, first inversion, and so on. | MT-NOTE-02 | Built (`kudelma-theory`) | Textbook |
| TH-CHORD-05 | Slash chords | A chord over a named bass note that may not belong to it. | MT-NOTE-02, UC10 | Idea | Textbook |
| TH-CHORD-06 | Voicings | How a chord's notes are spread over octaves: close, open, and wide spreads. | MT-NOTE-02, MT-NOTE-03 | Built (`kudelma-theory`) | Textbook |
| TH-CHORD-07 | Chord finder | Names the chord a group of notes makes, best match first. | UC10 | Idea | Paper |

## Harmony

| ID | Capability | What it is | Used by | Status | Source |
|---|---|---|---|---|---|
| TH-HARM-01 | Keys | A key's tonic and mode, its scale, and its chords on each step. | MT-NOTE-02, MT-SEQ-07 | Idea | Textbook |
| TH-HARM-02 | Roman numerals | Names a chord by its step in a key, such as ii or V7, and turns a numeral back into a chord. | MT-SEQ-07, UC10 | Idea | Textbook |
| TH-HARM-03 | Harmonic function | Groups chords by the role they play in a key: tonic, subdominant, and dominant. | TH-HARM-11 | Idea | Textbook |
| TH-HARM-04 | Secondary dominants | The dominant of a chord other than the tonic, such as the chord that leads to ii. | MT-SEQ-07 | Idea | Textbook |
| TH-HARM-05 | Modulation | A move from one key to another, and the chords the two keys share. | MT-SEQ-07 | Idea | Textbook |
| TH-HARM-06 | Circle of fifths | Keys and chords ordered by fifths, and the distance between two keys. | TH-HARM-05 | Idea | Textbook |
| TH-HARM-07 | Neo-Riemannian moves | The P, L, and R moves, each of which changes one note of a triad to reach a related triad. | TH-HARM-08 | Idea | Paper |
| TH-HARM-08 | Tonnetz | The lattice of fifths and thirds: triads as its triangles, the P, L, and R moves as paths, the distance between two triads, and the place of a note on it. An interactive Tonnetz module would use it. | None yet | Idea | Paper |
| TH-HARM-09 | Colour harmony | Moves that stay tonal but surprise: chromatic mediants (two major chords a third apart, such as F to D♭, or C to E♭), modal mixture, and added-note chords (maj7, 6, add9). | MT-SEQ-07, MT-SEQ-06 | Idea | Textbook |
| TH-HARM-10 | Semi-random progressions | A next chord chosen by weighted rules, from strict to free. | MT-SEQ-06, MT-SEQ-04 | Idea | Textbook |
| TH-HARM-11 | Melody Chain chord chain | A next chord drawn from a chance table, for diatonic, chromatic, or modal harmony, or from a table learned from played chords. | MT-SEQ-06, MT-SEQ-04 | Idea | Paper |
| TH-HARM-12 | Progression walker | Steps through a progression given as chords or numerals, and can move it to another key. | MT-SEQ-07, UC10 | Idea | Textbook |
| TH-HARM-13 | Key finder | Names the keys that best fit a group of notes or chords, best match first. | UC10 | Idea | Paper |

## Voice leading

| ID | Capability | What it is | Used by | Status | Source |
|---|---|---|---|---|---|
| TH-VL-01 | Nearest voicing | Moves each voice to the nearest note of the next chord, so common notes stay and the others move least. | MT-NOTE-02 (polyphony rule 23) | Planned | Textbook |
| TH-VL-02 | Voice leader | Voices a whole progression smoothly, with each voice kept in its range. | MT-SEQ-07, MT-NOTE-02 | Idea | Paper |
| TH-VL-03 | Parsimonious moves | Moves between chords that change as few notes as possible, by as little as possible. | TH-HARM-07 | Idea | Paper |
| TH-VL-04 | Voice ranges | The range of each voice, such as bass or soprano, and checks that a voice stays in it. | TH-VL-02, TH-CPT-01 | Idea | Textbook |
| TH-VL-05 | Voice leading checks | Finds parallel fifths and octaves, hidden fifths, crossed voices, and large leaps between two chords. | TH-VL-02 | Idea | Textbook |

## Counterpoint

| ID | Capability | What it is | Used by | Status | Source |
|---|---|---|---|---|---|
| TH-CPT-01 | Species rules as checks | Checks a line against a given line by the species rules: consonance, parallel motion, leaps and their recovery, and the resolution of dissonance. | MT-SEQ-08 | Idea | Textbook |
| TH-CPT-02 | Species rules as generators | Writes a line against a given line that follows the species rules, seeded. | MT-SEQ-08, MT-SEQ-04 | Idea | Textbook |

## Melody

| ID | Capability | What it is | Used by | Status | Source |
|---|---|---|---|---|---|
| TH-MEL-01 | Contour | The up and down shape of a line, and a comparison of two shapes. | MT-SEQ-04 | Idea | Paper |
| TH-MEL-02 | Motif transforms | Transposes, inverts, plays backward, stretches, or shrinks a short phrase. | MT-SEQ-04, MT-SEQ-08, MT-SEQ-17, MT-PITCH-05 | Idea | Textbook |
| TH-MEL-03 | In-scale transposition | Moves a phrase by scale steps, so it stays in the key. | MT-PITCH-01, MT-SEQ-04 | Idea | Textbook |

## Rhythm and metre

| ID | Capability | What it is | Used by | Status | Source |
|---|---|---|---|---|---|
| TH-RHY-01 | Metre and accent | Strong and weak beats from a time signature, and their weight. | MT-SEQ-04, MT-NOTE-05 | Idea | Textbook |
| TH-RHY-02 | Euclidean rhythms | Spreads a number of hits as evenly as possible over a number of steps. It stays in `kudelma-dsp`, where it is built. | MT-GATE-02 | Built (`kudelma-dsp`) | Paper |
| TH-RHY-03 | Necklace rhythms | Rhythms counted the same under rotation, and how to list or choose them. | MT-GATE-02, MT-SEQ-04 | Idea | Paper |
| TH-RHY-04 | Polyrhythm and polymeter | Two or more pulses against each other, and lanes of different lengths, and where they meet again. The lanes' meeting point is built in `core.seq.lanes` ([polymeter](../learn/polymeter.md)). | MT-SEQ-01, FR-LIB-14 | Built (`kudelma-modules`) | Textbook |
| TH-RHY-05 | Swing and groove | Moves off-beats later, or each step by its own amount, from a stored shape. | MT-SEQ-01, MT-NOTE-05 | Idea | Paper |
| TH-RHY-06 | Subdivision | Splits a beat into equal parts, tuplets included. | MT-SEQ-01 | Idea | Textbook |

## Twelve-tone and serial

| ID | Capability | What it is | Used by | Status | Source |
|---|---|---|---|---|---|
| TH-SER-01 | Rows and the row matrix | A row of all twelve pitch classes, its transpositions, inversions, and retrogrades, and the matrix that holds them. | MT-SEQ-04 | Idea | Textbook |

## Arpeggios and patterns

| ID | Capability | What it is | Used by | Status | Source |
|---|---|---|---|---|---|
| TH-ARP-01 | Arpeggio orders | The orders a group of notes can be played in: up, down, up and down, as played, and seeded random. | MT-NOTE-01 | Idea | Textbook |
| TH-ARP-02 | Octave ranges | Repeats an arpeggio over a number of octaves. | MT-NOTE-01 | Idea | Textbook |
| TH-ARP-03 | Strum | Spreads a chord's notes in time, up or down, by a set time between notes. | MT-NOTE-03 | Idea | Textbook |
