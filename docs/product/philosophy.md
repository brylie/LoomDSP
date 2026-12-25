# Design philosophy

The [vision](vision.md) lists product principles: rules with reasons, which a change can be checked against. This page holds what sits under them: the leanings that shape a design when no rule decides it. They are harder to measure, so they are written down here, with an example of each in the design today.

Use this page in three ways:

- **When a specification is silent,** ask which way these ideas lean, and say so in the proposal.
- **When two good ideas pull apart,** read [Tensions](#tensions). It says how we usually settle them.
- **When a design seems to break one of them,** it may still be right, but it needs a reason in its ADR.

Each idea has three parts: what it means, where it shows in the design, and what it costs.

## Living systems

A Kudelma patch is meant to play, change, and respond on its own, not only to play back what was written. Its models come from natural systems: growth, decay, drift, populations, weather, and the rules of cellular automata and chaos. The player sets up the conditions and steers. The system does the rest.

- **Where it shows:** Chance and the random sources vary a pattern without repeating it. In the [Wandering in Key](../../patch-library/patches/wandering-in-key.ron) example, a random walk drifts inside a scale. Growing Pattern, built for M3, grows rows of cells from a rule. The arrangement is made of counters and logic in the grid, not a fixed timeline ([ADR-0011](../adr/0011-everything-is-a-module.md), [ADR-0012](../adr/0012-arrangement-from-phase-driven-primitives.md)). M3 is named after this idea.
- **What it costs:** a system that runs itself is harder to predict. That is why the canvas must [show the system](#show-the-system), and why its surprises must be [repeatable](#repeatable-surprise).

## Creativity by constraint

A limit is part of the instrument. A short recording, a fixed number of steps, or a capped gain asks the player to make more from less, and many musicians find their best ideas inside such walls. Kudelma chooses its limits on purpose, states them plainly, and keeps them few.

- **Where it shows:**
  - A patch holds at most 10 MB of audio, with no override ([ADR-0064](../adr/0064-audio-in-a-patch-has-hard-limits.md), [limits](../design/module-data.md#limits)). A short field recording, sliced and triggered by chance, can carry a whole piece.
  - Auto make-up gain stops at +24 dB, the same ceiling the detector reads. A Gain module after it covers the rare patch that needs more.
  - Signals have one format and one rate ([principle 2](vision.md#product-principles)).
- **What it costs:** some patches need a workaround. Each limit therefore has a reason in its specification, and the workaround is an ordinary patch, never a hidden setting.
- **What it is not:** an excuse for a limit that comes only from the engine as it is today. That is the engine's to-do list (see [Ideas lead, the engine grows](#ideas-lead-the-engine-grows)).

## Phase is life

Time in a patch comes from phase: a ramp from 0 to 1 that repeats. Phase sources make it, phase manipulators bend it, and oscillators, sequencers, and arrangement all read it. One language describes a waveform, a rhythm, and the shape of a song.

- **Where it shows:** the Phase Generator needs no input. An oscillator or a sequencer with nothing in its phase input runs its own phase or the transport's ([ADR-0042](../adr/0042-unpatched-phase-inputs-are-wired-for-the-player.md)). A cable replaces that phase; it never adds to it. The explainer [Phase and cycles](../learn/phase-and-cycles.md) gives the theory.
- **What it costs:** phase is a new idea for many players. The defaults hide it until the player wants to bend it.

## One job, many copies

A module does one job, once. More of something comes from more copies, or from a sub-patch that holds them ([ADR-0017](../adr/0017-primitives-traits-and-abstractions.md), [ADR-0072](../adr/0072-math-modules-are-single-purpose.md), [ADR-0081](../adr/0081-a-module-does-its-job-once.md)). A familiar device, such as a drum machine or a four-lane rhythm generator, ships as an open sub-patch of small modules, which the player can open and change.

- **Where it shows:** Chance has one input and two outputs, not four lanes. Euclidean Rings is four Euclidean Rhythm modules on one phase, in a built-in sub-patch.
- **Small parts first:** we test the small modules in many patches before we design the larger ones on top. A higher-order module may join later, beside the primitives it is built from, never in their place. This is why Scene and the conductor modules wait for M4.
- **What it costs:** more tiles on the canvas. Encapsulation ([principle 3](vision.md#product-principles)) is the answer, not bigger modules.

## Defaults that play

A module plays a sensible sound from its defaults, and an input with nothing connected still means something. An empty input reads its stated default, the way a normalled jack does on a hardware module ([ADR-0043](../adr/0043-unpatched-means-normalled.md)). A module never makes up its own value in code, and nothing hidden stands in for an absence.

- **Where it shows:** an oscillator with no phase cable runs its own phase. An empty Filter slot passes the signal through. A newly placed module makes sound before any knob is turned. The explainer [Normals](../learn/normals.md) gives the theory.
- **What it costs:** every input needs a chosen default, and the choice must be right for most patches.

## Repeatable surprise

Randomness in Kudelma is seeded. The same patch with the same input gives the same output, bit for bit, at any block size. A surprise comes from the system the player built, not from the computer it runs on.

- **Where it shows:** every random source takes a seed ([Repeatable randomness](../learn/repeatable-randomness.md)). A shared patch sounds the same on another computer, so a listener hears what the maker heard.
- **What it costs:** variation that never repeats needs an outside source, such as a live input. A seed that changes for each performance is the player's choice, made in the patch.

## Show the system

A system that plays itself must show what it is doing. The canvas and the module faces show state, not only settings: every voice that sounds, the cell that is alive, the gain that is taken away now. A player should be able to read a patch at a glance and predict what an edit will do.

- **Where it shows:** module faces draw every voice of a polyphonic cable, live readouts sit on the tiles, and a light marks a firing gate ([ADR-0013](../adr/0013-modules-carry-their-own-panel.md), [principle 13](vision.md#product-principles)). Motion follows the system's reduced-motion setting ([Reduced motion](../learn/reduced-motion.md)).
- **What it costs:** drawing live state costs frame time, so faces share a frame budget.

## Accessible from day one

A musician who uses a screen reader can build, read, and play a patch. Every control has a name, a role, and a keyboard path from the day it is built, not in a later pass. A patch can be traced by ear ([UC11](personas-and-use-cases.md)).

- **Where it shows:** Kudelma has its own UI layer so that every target can be accessible ([ADR-0041](../adr/0041-own-ui-layer.md)). Colours are checked for contrast and for colour vision. Where a behaviour is in doubt, we follow the WAI-ARIA Authoring Practices.
- **What it costs:** every new view and widget takes longer to build. We accept that cost: a feature that leaves someone out is not finished.

## Learn by patching

Kudelma is also a way to learn modular sound design. A built-in device is an open sub-patch, so its inside is a lesson. Every decision comes with its theory in an explainer ([principle 11](vision.md#product-principles)). Names and help text use plain words, because many players read English as a second language.

- **Where it shows:** [`docs/learn/`](../learn/README.md), linked from specifications and from the code. Abstractions such as Euclidean Rings open to show their parts.
- **What it costs:** writing the explainer is part of the work, not extra.

## Familiar where it helps, our own where it matters

Players arrive with habits from hardware and software: 1 V per octave, a gate is high, a VCO has a tune knob. Where such a convention exists and serves the player, Kudelma follows it, and its DSP follows the published literature. Where no convention exists, or where one would limit the idea, we design our own from the theory and from our use cases.

- **Where it shows:** pitch is 0.1 per octave, so 1.0 is 10 V for a Eurorack user. Filters follow textbook designs, with citations. Modules, names, panels, and words are our own ([ADR-0018](../adr/0018-clean-room-module-development.md)).
- **Our own voice:** we learn from practitioners and from theory, never by copying another product's module list, panel, or manual. The clean-room rule protects the project legally, and it also keeps Kudelma original in what it offers.
- **What it costs:** a design from first principles takes longer than a copy. It also needs a check against convention, so that a difference is a choice and not an accident.

## Ideas lead, the engine grows

The project exists to build these ideas. When an idea needs something the engine cannot do today, that need goes on the engine's plan. It is not a reason to drop the idea. The hard rules still bind every design: real-time safety, block-size invariance, determinism, permissive licences, and the clean room.

- **Where it shows:** module faces are designed to show every voice of a polyphonic cable. The engine reported one voice when that was decided, so per-voice display data went on the engine's plan, and the design stayed.
- **What it costs:** a plan can run ahead of the code. Specifications keep the two apart: only Agreed sections are built.

## Trust at first sight

A player who opens Kudelma, or sees a screenshot, should trust at once that it is a reliable creative tool and worth their time. It should feel familiar, tactile, polished, elegant, and inspiring, and help them into flow. Parts look solid enough to touch, so a hardware player feels at home, without trying to look real. A module's face shows how it works, simply and at once, so it needs almost no help page; and a playing patch moves where the work happens, so it looks alive. Like a tapestry, a patch should look better as it grows.

- **Where it shows:** controls share one set of measures, raised to touch and sunk to read ([ADR-0093](../adr/0093-controls-share-one-set-of-measures.md)); a value with its unit and a symbol stands in for a knob where the number matters ([ADR-0094](../adr/0094-a-plain-value-may-be-played-and-modulated.md)); nothing is drawn where nothing is. The working rules are in the [design guidelines](../dev/design-guidelines.md).
- **What it costs:** a module is designed as a whole, with its face drawn and reviewed, not patched one part at a time. Modules grow larger, and busy ones need a new arrangement.

## Tensions

These ideas sometimes pull against each other. This is how we usually settle them.

| Tension | How we usually settle it |
|---|---|
| Constraint against freedom | A limit is chosen and stated, and its workaround is an ordinary patch. A limit that exists only because the engine cannot do more yet is not a constraint; it is work to plan. |
| Living against repeatable | The system surprises; the computer does not. Randomness is seeded, and a new seed is the player's choice. |
| Small modules against a crowded canvas | Encapsulation, not bigger modules. A familiar device ships as an open sub-patch. |
| Convention against our own voice | Follow a convention the player already knows when it serves them. Design our own when none exists or when it would limit the idea. Say which one we chose. |
| Showing everything against calm | Show state that helps the player predict and follow. Respect reduced motion. Hide what helps only the developer. |
