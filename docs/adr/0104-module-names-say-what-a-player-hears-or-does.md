# ADR-0104: Module names say what a player hears or does

- **Status:** Accepted
- **Date:** 2026-12-24
- **Related requirements:** FR-LIB-11, FR-CANVAS-03, NFR-UX-04
- **Supersedes:** [ADR-0075](0075-one-set-of-rules-for-module-ids-categories-and-names.md) in part: "An input that moves a position one step on is `clock`. An input that makes one thing happen is `trigger`." Everything else in it still holds.
- **Specification:** [Port and parameter text](../design/port-and-parameter-text.md#module-ids-and-categories)
- **Decided by:** Brylie, 2026-12-24.

## Context

A review of every built module found two kinds of names that hold a player back. Some mislead: Scale is not a musical scale, and Note Filter loses no notes. Others need a textbook: a pole, an automaton, a Markov chain. The names are saved in patches, and all of them can still change at no cost to players before the first release.

ADR-0075 calls an input `clock` when it moves a position one step on. Players read Clock as "this module keeps time from these pulses". A Selector or a Counter does not: any trigger moves it on.

## Options considered

1. **Leave the names, and explain them in the help.** No change. Each newcomer meets the same wrong reading first.
2. **Rename everything that has a technical name.** Consistent, but it also takes away words that modular players know and look for, such as Slew.
3. **Rename a module when its name misleads, or needs a textbook and few players know it.** Each name is judged on its own.

## Decision

Option 3.

- **A name says what the player hears or does.** When it cannot, it uses the word that modular players know. So Slew, Function Generator, and the Phaser's Phase jack stay.
- **Two modules never share a word that means two things.** Scale is for musical scales.
- **The old word stays in the module's description,** so search still finds it.
- **The ID follows the name,** as ADR-0075 says.
- **An input is `clock` when the module takes its timing from the pulses.** An input that moves a position on, or makes one thing happen, is `trigger`.
- **A jack whose job changes with a mode has a label for each mode.** Its saved name stays the same.
- **A renamed module keeps its random numbers.** It states the name its random stream had.

The names themselves are in the module catalogue and in each module's help page.

## Consequences

- Patches saved before this change need their names replaced. The release notes list them.
- No module changes its sound, and no reference render changes.
- "Clock" and "Trigger" now need a judgement for each new module, where the old rule was mechanical.
- A label that follows a mode needs an addition to the module descriptor.
