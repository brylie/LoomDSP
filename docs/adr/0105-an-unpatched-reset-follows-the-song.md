# ADR-0105: An unpatched Reset follows the song

- **Status:** Accepted
- **Date:** 2026-12-24
- **Related requirements:** FR-FILE-02, FR-LIB-01, TR-07
- **Refines:** [ADR-0043](0043-unpatched-means-normalled.md). It gives more inputs a transport signal as their normal, and does not change what a normal is.
- **Specification:** [Clock and transport, An unpatched Reset follows the song](../design/clock.md#an-unpatched-reset-follows-the-song)
- **Explainer:** [Normals: what an input reads when nothing is patched](../learn/normals.md)
- **Decided by:** Brylie, 2026-12-24.

## Context

A patch goes back to bar 1 when the player presses Reset, when a cable resets the transport, or when a MIDI clock sends Start. Modules that read the transport's position follow at once. Modules that count events or draw random numbers do not: a Counter goes on from its count, and a random source from its place in the sequence. So the same song starts in a different way each time, unless the player cables the Transport's Reset into every such module.

Most of these modules have a `reset` input that does the right thing. Its normal was 0, so with no cable it did nothing. Attractor, Chaos Steps, and the Start and Reset Hub already had the transport reset as their normal.

## Options considered

1. **Keep the normal at 0.** Nothing changes for old patches. The player cables each module, and a module that is forgotten is heard only on the second start.
2. **Every `reset` input follows the transport.** One rule with no exceptions. But a restart in the middle of a wave clicks, and in a module that holds an event it drops the event.
3. **The `reset` input of each module that keeps a place in a pattern follows the transport.** Modules where a restart clicks or loses an event stay as they are. (Chosen.)

## Decision

- An unpatched `reset` input reads the transport reset: a trigger on the first frame after a return to bar 1. This holds for each module that steps through a pattern, counts, or draws from a seeded sequence:
  - **Counting and logic:** Counter, Clock Divide, Shift Register, State Machine.
  - **Rhythm and phase:** Euclidean Rhythm, Chance, Phase Ratio, Coupled Phases, Growing Pattern, Melody Chain.
  - **Random and fields:** Random, Fractal Noise, Wandering Particle, Drifting Cells.
  - **Notes:** Arpeggiator, Chord Sequencer, Strum, Note Variation, Scale and Tuning, Multi-Lane Sequencer.
  - **Routing:** Selector, Distributor, Matrix.
- Five modules keep a normal of 0:
  - **Phase Generator and LFO.** Each one is heard as it moves, so a restart in the middle of a cycle clicks. An LFO that follows the bar starts again with it already.
  - **Clock Quantise, Repeater, and Gate Shaper.** Each one holds events, and a restart drops them. A launch made while the song is stopped must still play on bar 1.
- A cable in `reset` replaces the normal, as for every input (ADR-0043). To make a module ignore the song, patch a Constant at 0 into its `reset`.
- The Transport module's own `reset` stays as it is: a cable takes over from its button.
- A new module with a `reset` input follows this rule. Its spec gives the reason when it does not.

## Consequences

- A song that starts from the top plays the same each time, with no cables for it.
- A patch that let one of the 23 modules run on over a return to bar 1 sounds different there. This is a break, and it is in the release notes with the way to get the old sound.
- A jump that is not a return to bar 1, such as a new time signature or a song position, resets nothing.
- The clock mark shows on these inputs, so a player sees what they follow.
- No module changes its code: the engine fills the input from the port's default.
