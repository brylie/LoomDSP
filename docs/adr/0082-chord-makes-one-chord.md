# ADR-0082: Chord makes one chord, and Chord Sequencer plays a row of them

- **Status:** Accepted
- **Date:** 2026-12-24
- **Related requirements:** FR-LIB-13, FR-LIB-29, FR-VOICE-01, UC10
- **Builds on:** [ADR-0017](0017-primitives-traits-and-abstractions.md) (small modules do one job each) and [ADR-0081](0081-a-module-does-its-job-once.md) (a module does its job once)
- **Related decisions:** [ADR-0033](0033-one-scale-and-tuning-per-patch.md) (one scale and tuning per patch), [ADR-0038](0038-notes-travel-as-per-voice-signals.md) (notes travel as per-voice signals), [ADR-0067](0067-music-theory-lives-in-loom-theory.md) (music theory lives in `kudelma-theory`), [ADR-0075](0075-one-set-of-rules-for-module-ids-categories-and-names.md) (module IDs and names), [ADR-0097](0097-versions-and-what-a-release-promises.md) (what may change before 1.0)
- **Specification:** [Chord Sequencer](../design/p2-modules.md#chord-sequencer-mt-seq-07)

## Context

The Chord module (`core.note.chord`, MT-NOTE-02) plays a progression: a lane of up to 64 chords, read by phase, clock, or select. Its name says one chord. A player who looks for one chord finds a sequencer, and a player who looks for a chord sequencer does not find this module. Its cells also hide each chord's length, its shape, and the key a scale step counts from.

On 2026-12-12 Brylie chose to make Chord one chord, and to leave sequencing to other modules such as a Selector. That version of this ADR never reached `main`.

On 2026-12-24, in the module design audit, Brylie asked for both a Chord and a chord sequencer, with another name for the present module. The reason is voice leading: how each note of one chord moves to a note of the next. With single chords, the player has to work out every inversion by hand. A sequencer can work it out, because it knows the chords on both sides.

## Options considered

1. **Keep one module named Chord, and fix its cells.** Nothing breaks. The name still says one chord, and there is no small module for one.
2. **One chord per module, sequenced by a Selector.** This was the choice of 2026-12-12. Each part is small. But a Chord does not know which chord came before it, so nothing in the patch can choose a smooth voicing. Up to eight chords fit one Selector, and a progression is spread over many tiles.
3. **Two modules: one for a single chord, one for a row of them.** The present module keeps its lane and takes a name that says so. A new, small module makes one chord. Two modules then turn a root and a shape into notes, so that code has to be shared.

## Decision

Option 3.

1. **The present module stays a sequencer and is renamed.** It keeps its lane, its timing, and its place as a note source with its own voices. A chord in the lane can still be written by name or as a step of the patch scale.
2. **Voice leading between the chords of a lane is this module's job.** The player can always set a chord's inversion by hand instead.
3. **Chord is a new module that makes one chord:** a root, a shape, and a voicing. It has no lane and no timing, does not read the key, and gives out pitches, not notes.
4. **Both build their chords with the same code in `kudelma-theory`,** so a chord has the same notes in both.

*Why the sequencer is not a set of copies:* [ADR-0081](0081-a-module-does-its-job-once.md) allows a module with several parts where the parts work together in a way copies cannot. Here each chord's voicing depends on the chord before it.

## Consequences

- **The names say what the modules do.** A search for "chord" finds both, and the player picks by the number of chords.
- **Smooth progressions need less theory.** A newcomer can write chord names and hear them connect.
- **Voicing follows the row, not what played last.** A chord is voiced from the one before it in the lane. So a jump, a loop, or a phase that runs backward gives the same notes each time (determinism, AGENTS.md hard rule 3). *The cost:* a change to one chord can change the voicing of those after it.
- **The rename breaks patches.** The built-in library item, six patches in the patch library, the website's listening list, and the tests that name `core.note.chord` change in the same pull request. It lists the break for the release notes, with the edit that moves a patch by hand.
- **The lane, its file format, and its picker stay.** The version of 2026-12-12 removed them.
- **Showing the key becomes more useful.** A scale step means little until the player can see which key it counts from. Scale and Tuning names no key today.
- **A map of related chords can feed the sequencer later.** The Tonnetz ([#1039](https://github.com/brylie/LoomDSP/issues/1039)) finds chords that share notes. It is a separate module with its own design.
- **Splitting a chord into parts is separate.** Taking out the bass or an inner note is useful for any chord, also one played on a keyboard, so it does not belong to the sequencer.

## Settled for the specification

These points are agreed, and the specification follows them. On 25 December 2026 Brylie decided the names Chord Sequencer and Chord, the name Chord Parts for the module that splits a chord, and that voice leading starts on.

| Question | Answer |
|---|---|
| Name and ID of the sequencer | **Chord Sequencer**, `core.seq.chords`. It matches Multi-Lane Sequencer, and the Sequencer category is for modules that step through stored values. |
| What happens to the library item "Chord sequencer" (MT-SEQ-07)? | It goes, because its name would be the module's. Its four chords stay in the example patch. |
| Is voice leading on by default? | On for a new module. A patch from before the change keeps the inversions it was saved with once its edit by hand turns voice leading off. |
| Where does a loop start? | The first chord is the anchor, in its own inversion, and each later chord follows from the one before. The step from the last chord back to the first is not smoothed, because a circle has no first chord to begin from. |
| What stops the chords from drifting up or down? | A window that the notes stay in: each chord's mean pitch stays within half an octave of the first chord's. |
| How does Chord give out its notes? | As accepted on 2026-12-12: one pitch cable, always as wide as the largest shape, with a second output that is high on the voices in use. A held chord changes with no new attack. Its ID is `core.pitch.chord`. |
| Is a separate Scale chord module still needed? | Not now. The sequencer keeps scale steps, which is what UC10 asks for. |

## Prior art

Tonal harmony writes a chord as a root and a quality, and teaches voice leading as keeping common tones and moving the other voices by small steps (E. Aldwell, C. Schachter, and A. Cadwallader, *Harmony and Voice Leading*, 5th edition, 2019). We take the ideas, not any product's design ([ADR-0018](0018-clean-room-module-development.md)).
