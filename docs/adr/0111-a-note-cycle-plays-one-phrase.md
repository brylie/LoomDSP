# ADR-0111: A Note Cycle plays one phrase, and a Phrase Sequencer plays several

- **Status:** Accepted
- **Date:** 2026-12-26
- **Related requirements:** FR-LIB-19 to FR-LIB-22, FR-LIB-24
- **Related decisions:** [ADR-0002](0002-graph-execution-and-feedback.md) (feedback), [ADR-0081](0081-a-module-does-its-job-once.md) (a module does its job once), [ADR-0082](0082-chord-makes-one-chord.md) (Chord makes one chord)
- **Supersedes:** [ADR-0012](0012-arrangement-from-phase-driven-primitives.md) in part: "that read the clock's bar phase", for notes. A Note Cycle runs its own phase, in time with the song. This also adds a second module, for phrases that take turns. Everything else in it still holds.
- **Supersedes:** [ADR-0079](0079-data-editors-live-in-an-editor-host-with-two-placements.md) in part: "Automation's lanes build this placement (ADR-0077)." and "Automation builds it, on this contract." The first editor that needs the dock builds it. Everything else in it still holds.
- **Refines:** [ADR-0077](0077-a-modules-lanes-over-song-time-edited-in-a-bottom-dock.md). The same dock also shows the notes of one module, in place of the lanes.
- **Specification:** [Note Cycle](../design/note-cycle.md), [Phrase Sequencer](../design/phrase-sequencer.md), [note editor](../design/note-editor.md), [Arrangement](../design/arrangement.md)

## Context

ADR-0012 builds arrangements from loop players and logic, with one module for each loop. For phrases that take turns on one synth, that has three problems. Each module has its own voices, so pitch, gate, and velocity must be switched, and a switch on pitch retunes notes that still ring. No module knows which phrase comes next, so none can show it. And the phrases share no place in time, so the music cannot jump from the middle of one to the middle of another.

A single phrase is useful by itself too: played by a trigger, or read by a phase.

## Options considered

1. **One module for each phrase, and logic around them.** Every part is open, but the three problems stay.
2. **One module with several phrases, for every use.** It solves them. But a player who wants one phrase gets a large tile, with controls that do nothing for one phrase.
3. **A group module with a list of rules for what comes next.** ADR-0012 rejected it: every new rule needs a new mode.
4. **Two modules, as Chord and Chord Sequencer are.** A small one plays one phrase. A larger one holds several, takes requests for the next, and says when a loop starts. The rules stay in the patch.

## Decision

Option 4.

- **Note Cycle** plays one phrase.
- **Phrase Sequencer** holds up to eight phrases and plays one at a time.
- Both use the same kind of data, the same editor, and the same player in the engine.
- With no cable, a Note Cycle runs its own phase, one turn for the whole phrase, so any phase can sweep the phrase.
- The editor opens in the dock along the bottom, so the patch stays in reach while the notes play.

**Why ADR-0081 allows the second one.** The one-phrase primitive always exists, and the sequencer is an addition on top of it (rule 4). Copies of the primitive could not do its job, because its phrases share state: one set of voices, one place in time, and one mark for what comes next.

**Why it is not the group module that ADR-0012 rejected.** It can move to the next, the previous, another, or a chosen phrase. When it moves is patched: "each one twice" is a Clock Divide.

## Consequences

- **Phrases that sound together** each get a Note Cycle.
- **Nothing is built twice.** The editor and the player come with the Note Cycle, and the sequencer uses them.
- **The dock has two kinds of content,** notes and Automation's lanes, and shows one at a time.
- **Eight phrases is a limit,** because a module holds at most eight data slots.
- **The arrangement specification changes in two rules and its worked example.** Rule 1: a note loop runs its own phase. Rule 2: to join in the middle is a cable or a switch, and not a mode. The worked example uses Note Cycles. The catalogue has an entry for the second module.
