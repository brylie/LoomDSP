# Chords and voicings

What inversion and spread do to a chord, why a chord change keeps the notes it shares with the chord before, why a stolen note stays silent, and how a Rest differs from an empty step. For musicians who write a progression in the Chord Sequencer, and developers who work on it.

- **Kind:** explainer.
- **Decision:** [ADR-0067](../adr/0067-music-theory-lives-in-loom-theory.md) (music theory lives in `kudelma-theory`).
- **Used by:** [P2 modules](../design/p2-modules.md#chord-sequencer-mt-seq-07) (the Chord Sequencer), [polyphony](../design/polyphony.md#a-chord-sequencer-into-the-same-synth-m3).
- **Related:** [Notes and chords in a patch](notes-and-chords.md), [Voices and polyphony](voices-and-polyphony.md), [Equal divisions and just intonation](equal-divisions-and-just-intonation.md).
- **Code:** `crates/kudelma-theory/src/chord.rs` (from a symbol to pitches), `crates/kudelma-theory/src/chord/lead.rs` (voice leading), `crates/kudelma-modules/src/note/chord.rs` (the module), `crates/kudelma-modules/src/steps.rs` (which step plays).

## A chord and its voicing

A chord symbol such as C major names a set of pitch classes: C, E, and G. It does not say which C, or which note is at the bottom. The voicing says that: which octave each note is in, and their order from low to high.

Two chords with the same symbol can sound quite different. C4 E4 G4 is close and dark. C4 G4 E5 is open and wide. Both are C major.

## Inversion: another note at the bottom

A chord in root position has its root as the lowest note: C4 E4 G4. Move the lowest note up an octave and you get the first inversion: E4 G4 C5. Do it again for the second inversion: G4 C5 E5. A seventh chord has four notes, so it has a third inversion too.

The notes are the same pitch classes. What changes is the bass, and how far the chord sits from the chords around it.

## Spread: open voicings

A close voicing puts every note as near the next as it can. An open voicing moves some notes up an octave, so the chord covers more of the keyboard. A common open voicing of a triad moves the middle note up: C4 G4 E5.

The Chord Sequencer's `spread` does this in steps. Spread 0 is close. Spread 1 moves every second note up an octave, the open voicing above. Spreads 2 and 3 open the chord further. The lowest note never moves, so the bass stays where the inversion put it.

## Keeping the shared notes

Play C major, then A minor. C major is C E G; A minor is A C E. Two notes are in both.

Written in root position, the two chords sit in different places: C4 E4 G4, then A4 C5 E5. Every note jumps, and every voice of the synth starts a new note. It sounds like two separate chords.

Invert C major to G4 C5 E5, and the change to A4 C5 E5 moves one note: G4 to A4. C5 and E5 stay. This is a basic rule of part writing: keep the common tones, and move the other voices by the smallest step. Each part then sounds like a line, not a series of jumps.

The Chord Sequencer keeps the common tones in the sound too. On a change it sends note-offs only for the pitches that left and note-ons only for the pitches that arrived. A pitch that stays keeps its voice, and its envelope does not start again. So the inversion is how a progression moves smoothly, and the module is what makes it sound smooth.

## Voice leading: the inversion chosen for you

Working out each inversion by hand is slow. With Voice leading on, the Chord Sequencer chooses it. For each chord after the first, it tries every inversion, places each one near the first chord of the lane, and measures how far its notes move from the chord before: for each note, the distance to the nearest note of the other chord, added up both ways. A shared note costs nothing. The inversion that moves least wins.

C, A minor, F, and G7, all written in root position, come out as C4 E4 G4, then C4 E4 A4, then C4 F4 A4, then B3 D4 F4 G4. Each change moves one or two notes by a step or two, and C4 stays through the first three chords.

Two choices keep this steady. Every chord stays within half an octave of the first one, so a long row of chords does not slowly climb or fall. And each chord is voiced from the chord before it in the lane, not from what played last, so jumping to a step gives the same notes every time.

## Voices and stolen notes

A synth has a fixed number of voices. A seventh chord into three voices has one note too many, so one voice is taken from a note that is already sounding: the note is stolen. In Oldest mode, the note that started first goes. Chord sends its note-ons from the highest pitch to the lowest, so with fewer voices than notes the top note is often the one stolen, often the 7th.

A stolen note sounds again at the next gate, or when it leaves the chord and comes back. It does not come back on its own when a voice is free. If it did, a note the player never struck again would start in the middle of a step, and it would sound like a mistake.

With one voice in Legato, the voice goes back to a held note when the sounding one leaves, as a mono keyboard does.

## Rest and an empty step

A chord lane has two ways to say nothing new. A Rest plays nothing until the next chord, and empty steps after it stay silent. An empty step after a chord goes on with that chord.

So four chords in eight steps need only four entries, as on a chord chart: write a chord where it changes, and leave the steps between empty. Write a Rest where the music stops.

## Writing a progression

Write a chord only where the harmony changes. Pick a root first: the new chord takes the shape of the chord before it, so a run of minor chords needs one Shape pick. Then try a few inversions by ear, and keep the one that shares the most notes with the chord before and moves the others least; that is the common-tone rule above, done by hand. Listen to the top note too: it is the line a listener hears best, so a top note that moves little sounds smooth. Leave Inversion on Auto where the module's Invert number should decide, so one change of the number revoices every such step. A root written as a scale step ("Scale step 4") follows a key change, and a root written by name does not: use scale steps for a progression you want to move to another key. A name alone does not hold the whole chord still, because Scale triad and Scale seventh take their other notes from the scale. For a chord that must stay put, use a name with a fixed shape, such as Minor 7.

## Sources

- E. Aldwell, C. Schachter, A. Cadwallader, *Harmony and Voice Leading*, 5th edition, Cengage, 2019. Triad and seventh-chord qualities, inversion, close and open position, and keeping common tones.
- S. Kostka, D. Payne, B. Almén, *Tonal Harmony*, 8th edition, McGraw-Hill, 2018. Chapter 3, "Introduction to Triads and Seventh Chords": inversions and chord symbols.

The spread formula, the snap to the nearest note in a tuning without 12 notes, the count from the scale note below a root that is not in the scale, the fold into the pitch range, and the merge of notes that land on one pitch are Kudelma's own; the [spec](../design/p2-modules.md#resolving-a-chord) gives them.
