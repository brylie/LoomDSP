# Note Join Specification

A module that puts the notes of two sources on one set of voices.

- **Kind:** living specification.
- **Status:** Agreed. Not built.
- **Decision behind it:** None (builds on [ADR-0038](../adr/0038-notes-travel-as-per-voice-signals.md)).
- **Use cases and requirements:** UC2, UC10. It has no requirement of its own.
- **Related:** [polyphony](polyphony.md), [Phrase Sequencer](phrase-sequencer.md).

## Goal

> I play the keyboard over a running phrase, on the same synth.

## The module

| | |
|---|---|
| ID | `core.note.join` |
| Inputs | `pitch1`, `gate1`, `velocity1`, `pitch2`, `gate2`, `velocity2` (bundles; pitch and gate default 0, velocity defaults 1) |
| Outputs | `pitch`, `gate`, `velocity` (bundles) |
| Parameters | `voices`: 1 to 16, default 8. In the inspector: `mode`, shown at 1 voice: Legato (default), Retrigger |
| Panel | Voices (Number), centred under the ports |

## Rules

1. **It uses the shared allocator** ([polyphony](polyphony.md#allocation), rule 18). With more notes than voices, the oldest gives way, whichever side it came from.
2. **A note is known by its side and its input voice,** as in [Voice Assigner](polyphony.md#voice-assigner-mt-voice-04). The same pitch from both sides is two notes on two voices. *Why:* the end of one side's note must not end the other's.
3. **On one frame, ends come before starts,** on both sides, so a note that ends frees its voice first. Side 1 starts before side 2.
4. **A side that is silent takes no voice.** So it needs no choice of side.
5. **The pitch of a sounding note follows its input,** so a bend is heard. After the note ends, its voice keeps the pitch, and the tail stays in tune.
6. **A stolen note stays silent** until its side strikes again, as in Voice Assigner.

**Why not a module that exists:**

- **Voice Merge** turns voices into one signal, so a chord does not stay a chord.
- **Voice Assigner** has one set of inputs, and an input takes the notes of one source.
- **Selectors** play one side at a time. They also switch the pitch of a voice whose note still rings, so a tail jumps to another pitch.

**A second use:** two Phrase Sequencers that take turns on one synth. The tails of the first keep their pitch while the second starts.

## Acceptance criteria

- [ ] A chord on side 1 and a note on side 2 sound together, each at its own pitch (test).
- [ ] The same pitch on both sides sounds on two voices, and the end of one leaves the other (test).
- [ ] With two sides of 16 voices into 16, no note hangs after both sides have ended (test).
- [ ] A tail of side 1 keeps its pitch while side 2 starts, with a voice free (test).
- [ ] With one side unplugged, the notes are those of a Voice Assigner with the same voices (test).
- [ ] The output is the same at block sizes 1, 77, and 512 (reference test).

## Out of scope

- Pressure and timbre. *Why:* they would make ten inputs, and stored notes have neither. The keyboard's own pressure and timbre do not pass through.
- More than two sides. A second Note Join adds a third.
