# ADR-0062: A port can show the type of the signal it carries

- **Status:** Accepted
- **Date:** 2026-12-03
- **Related requirements:** FR-SIG-02 (a type per port), FR-SIG-03 (patch anything to anything), NFR-UX-03 (colour is never the only cue)
- **Specification:** [Visual system, Signal colours and shapes](../design/visual-system.md#signal-colours-and-shapes), which gets the details once this is accepted
- **Refines:** [ADR-0007](0007-polymorphic-signal-model.md), which gives each port one type and does not say what a port shows when its module treats every type alike; and [ADR-0052](0052-signal-colour-and-shape.md), which gives each of the five types a colour and a shape, and has no mark for a port with no type of its own

## Context

A jack's colour and shape answer a player's first question: what kind of signal is this? Each port declares one type, fixed in the module's descriptor. For most ports that is right. A filter's input expects audio. An envelope's output is always modulation.

Some modules have no such answer. Multiply scales whatever arrives. Scope passes it on. Selector picks one of eight signals. Their ports still declare one type, so the jacks often claim the wrong one. In `subtractive.ron`, an envelope goes into Multiply's A, and both A and Out are drawn as audio circles. The cable from Out to the filter's cutoff is drawn in the audio colour, but it carries an envelope. The designer reported this on 2026-12-02: "a shape should never claim a type the signal doesn't have".

The code already gives four different answers to "what does this port really carry?":

| Where | What it does |
|---|---|
| Cable fades (`compile/fades.rs`, `Carried`) | Looks past the mixers the editor adds, to the first source upstream |
| A Scope's line (`scope_signal` in the app) | Takes the type of the output cabled in, one step back. Its jacks and its output cable do not |
| A sub-patch's port tiles (the app's scene) | Take the type behind the port |
| [Polyphony](../design/polyphony.md) | Says "any type" for the inputs of three modules, which declare Audio or Modulation |

**Types also change sound.** ADR-0007 calls a type metadata, and it never blocks a cable. But a declared type picks how a stereo signal becomes mono, whether a changed cable fades or switches, how stacked copies add up, how a select or a swap fades, and, through the port's range, the polarity of an assignment. So "follow the cable" could mean two things: only what the player sees, or also what the player hears. Two agreed specs pull apart here. [Port ranges](../design/port-ranges.md) (rules 5, 7, and 13) keeps the sound free of what propagates through cables. [Live patching](../design/live-patching.md) (rule 9) lets a hidden mixer's fade follow its source.

## Options considered

**What a port of such a module shows:**

1. **Keep one declared type.** No work. The jack keeps claiming a type the signal may not have.
2. **Always a neutral mark.** Never wrong, and it needs no walk through the graph. But after one Multiply, the cable no longer tells the player anything, and reading the patch gets harder with each such module.
3. **The type of what is cabled in; a neutral mark when nothing is.** The patch reads correctly through any number of such modules. But a module's look depends on what feeds it, and one new cable can recolour jacks and cables further on.
4. **A copy of the module per type,** such as an audio Multiply and a pitch Multiply. No new rule. But it multiplies the library, and the player must convert between copies, against FR-SIG-03.

**How far the followed type reaches:**

- **A. What the player sees.** The engine keeps the declared type. Every sound stays the same, sample for sample. But what is drawn and what the engine does can differ: a gate through Multiply looks like a gate and still fades like audio when its cable changes.
- **B. What the player hears too.** What is drawn and what plays agree. But a cable far upstream then changes a downmix or a fade further on, reference renders change, and the rule that sound does not depend on propagation needs an exception.

**Where the rule lives:**

- **I. Declared in the descriptor,** on each port. The module's author knows which ports treat every type alike. Help, the app, and the command line read one answer.
- **II. Worked out in the app,** for example "one input and one output". No new field. But it is a guess: Slew fits the pattern, and so does Wrap, whose output is always a phase. This is what `scope_signal` does today.

## Decision

Options 3, A, and I.

A port can declare that it carries any signal. An input that does shows the type of the output cabled into it. An output that does names the inputs it passes on, and shows the type that reaches it through them, through any number of such modules. When no type reaches a port, it shows a neutral mark that is none of the five types. This changes what the player sees, hears from a screen reader, and reads in words. It never changes the sound.

*Why 3:* a player reads a patch by its cables, so a cable must stay true after a Multiply. Neutral everywhere is never wrong, but it says nothing.

*Why A* (Brylie, 2026-12-03): a player can then trust that a change of colour is not a change of sound, and no patch or reference render changes. The cases where the two differ are there today, and this makes none of them worse. If one proves audible, a later ADR can change it, with renders to compare.

*Why I:* only the author knows that Slew passes its signal on and Wrap makes a new one.

## Consequences

- **Five types stay** (ADR-0007, ADR-0052). "Any" is not a sixth type: it is a port with no type of its own. No cable is ever blocked.
- **Each such port keeps its declared type for the engine.** Downmix, fades, stacking, ranges, polarity, and role checks read it, as now.
- **The type shown is never saved.** It follows from the graph, so undo and loading need nothing. It is worked out on the control side, when the graph changes, in time linear in the cables.
- **One answer instead of two in the app.** `scope_signal` and the sub-patch port tiles read the same walk. `Carried` stays the engine's own.
- **The neutral mark needs a design.** It is a sixth shape beside the five. An unknown module's port already draws a hollow grey circle, and the two must not be confused.
- **A cable that carries no known type is neutral too.** It must stay 3:1 against the canvas and the tile, and apart from the twelve roles.
- **Words follow the mark.** The accessible name, hover text, inspector, outline, and patch map say the type shown, or "any signal". Help pages say "any signal" for the port, since help has no patch.
- **FR-SIG-02 says every port has a type.** Its wording changes in the pull request that builds this.
- **The built-in modules must be sorted,** and so must new ones: which ports carry any signal, and which expect one type.
- **Colours move when a cable moves.** A new cable can recolour a chain. The shapes change with the colours, so colour is never the only cue.

**Left to the specification,** because each can change without changing this decision:

1. Which input an output shows when it passes on several and more than one has a type.
2. What Selector and Crossfade show when their inputs differ.
3. Loops with no type anywhere in them.
4. The neutral mark's shape and colour, and the neutral cable's.
5. Which built-in ports carry any signal.
6. The range the inspector shows beside a followed type.
