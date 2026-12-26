# Arrangement Specification

How Kudelma builds arrangements inside the grid: loops that rotate, parts that follow each other, and songs that play themselves, all from ordinary modules.

- **Kind:** living specification. It changes as modules are built and tested.
- **Decision behind it:** [ADR-0012](../adr/0012-arrangement-from-phase-driven-primitives.md) (arrangement from phase-driven primitives). Builds on [ADR-0007](../adr/0007-polymorphic-signal-model.md) (signals) and [ADR-0011](../adr/0011-everything-is-a-module.md) (everything is a module).
- **Use cases:** [UC8](../product/personas-and-use-cases.md) (Ilmari, the generative musician), and [UC10](../product/personas-and-use-cases.md) for polyphonic note cycles.
- **Requirements:** FR-LIB-16, FR-LIB-19 to FR-LIB-22, FR-LIB-24.
- **Issues:** [#47](https://github.com/brylie/LoomDSP/issues/47) to [#55](https://github.com/brylie/LoomDSP/issues/55), and [#39](https://github.com/brylie/LoomDSP/issues/39).

## The goal

> Play the loops of group A round robin, each loop twice. When group A has done this twice, play group B the same way. Then return to A, or go somewhere else.

A fixed clip launcher cannot express this. In Kudelma it is ordinary patching, and any other rule can be patched the same way: a random part, part B only every third time, a MIDI pad that forces the next part.

## Primitives

All primitives follow the signal model: timing is **phase**, events are **gates** and **triggers** (one sample high; inputs count rising edges: [ADR-0007](../adr/0007-polymorphic-signal-model.md#triggers)).

| Module | Inputs | Outputs | Behaviour |
|---|---|---|---|
| **Note Cycle** | phase, play (gate), reset | pitch, gate, velocity, end (trigger) | Plays one phrase of [stored notes](module-data.md#notes), *length* bars long: in a loop, once for each trigger, or along a phase. With nothing patched it is a plain sequencer. [Its specification](note-cycle.md). |
| **Phrase Sequencer** | bar phase, play (gate), reset, next, previous, random, select | pitch, gate, velocity, start, done (triggers) | Holds up to eight phrases and plays one at a time, on one set of voices. [Its specification](phrase-sequencer.md). |
| **Audio Cycle** | bar phase, play (gate) | left, right, end (trigger) | Plays a stored audio loop that is *length* bars long. Fades over a few milliseconds when play changes, to avoid clicks. Recording follows OQ-15. |
| **Clock Divide** | trigger, reset | trigger | With Offset 0 it fires on the first trigger after the start or a reset, then on every Nth. With Offset N minus 1 it fires on the Nth instead: "loop twice, then move on." |
| **Counter** | trigger, reset | phase, wrap (trigger) | Counts triggers from 0 to N-1. The first trigger after the start or a reset plays step 1 (count 0). The phase output is count ÷ N, so any phase-reading module can follow it. Wrap fires when the count returns to 0. |
| **Step Select** | phase, enable (gate) | N gates | Exactly one output is high: the step that the phase points at (step = floor(phase × N)). All outputs are low while enable is low. Enable counts as high when not connected. |

**Status:** the Counter and Step Select rows are Implemented (details below), and Clock Divide is ([clock](clock.md#clock-divide-details)). The Note Cycle and the Phrase Sequencer are Agreed and not built. The Audio Cycle is Draft.

Logic modules (OR, AND, compare, probability) come from FR-LIB-05 and FR-LIB-22.

### Counter details

**Status:** Implemented ([#175](https://github.com/brylie/LoomDSP/issues/175)). Code: `core.clock.counter` in `kudelma-modules/src/logic/counter.rs`.

| | |
|---|---|
| ID | `core.clock.counter` (MT-LOGIC-04) |
| Inputs | `trigger` (trigger, default 0), `reset` (trigger, default **transport reset**) |
| Outputs | `phase` (phase), `wrap` (trigger) |
| Parameters | `steps`, 1 to 64, default 4 |
| Panel | The bar face across the top ([module faces](module-faces.md#counting-steps)), then a number for `steps` under it, and a lamp beside Wrap ([A lamp beside one jack](module-faces.md#a-lamp-beside-one-jack)) |

- **The phase,** with N for `steps`, is the smallest `f32` that is not below count ÷ N (`kudelma_dsp::phase::fraction`). *Why rounded up:* rounded to the nearest, a reader with N steps can be one step early. Rounded up, a reader with any number of steps from 1 to 64 is on the right step, and 1/2 is still exactly 1/2 ([why a count is rounded up](../learn/phase-and-cycles.md#a-count-read-back-from-a-phase)).
- **The first trigger plays step 1.** The first trigger after the start or a reset stays on the first step, and the one after it moves. *Why:* it is the rule of every module a clock moves one step at a time ([clock](clock.md#clock-divide-details)): after a reset, the first clock plays the first step, so a clock on the beat plays step 1 on the downbeat. A patch whose triggers mean "this one is done", such as the ends of loops, makes its start the first clock too (rule 4).
- **Wrap** fires only when a trigger moves from the last step to the first. A reset never fires it. The first wrap comes on trigger N + 1, because the first trigger only plays the first step. After that, it comes every N triggers. *Why:* a wrap means every step has had its turn, which is what "after N times" counts.
- **Reset and trigger on the same frame.** The reset comes first, so the trigger is the first one after it, and the count is 0. With one step, the count stays 0 and `wrap` does not fire. It is the rule of [Clock Divide](clock.md#clock-divide-details), which fires on that trigger.
- **Turning `steps` down below the count** shows the last step, and the next trigger wraps. Turning it up again goes on from the count.
- **At N = 2, neither the trigger of a phase module nor Phase Ratio sees the wrap,** because the phase jumps by exactly half a cycle and a wrap is a jump of more. At N = 1 the phase is always 0. Use `wrap` in both cases.
- **The face** counts steps from 1, as a musician counts: the bar form in rows of 16, with "Step 3" and "of 16" under the cells ([module faces](module-faces.md#counting-steps)). *Why the words stay:* they say the exact step, which a small drawing of up to 64 steps does not.
- **No latency.** The outputs change on the frame of the trigger.

Acceptance criteria:

- [x] N triggers give the steps in order. The first wrap comes on trigger N + 1, and after that one every N triggers. A reset alone gives the first step and no wrap. With one step, a trigger on the same frame as a reset does not wrap (test).
- [x] For N and readers from 1 to 64, a reader of the phase is on the right step (test).
- [x] The first trigger does not move, at the start and after a reset (test).
- [x] At N = 2, a wrap detector stays low after its first frame, and Phase Ratio counts no wraps (test).
- [x] The output is the same at block sizes 1, 77, and 512 (reference test).

### Step Select details

**Status:** Implemented ([#49](https://github.com/brylie/LoomDSP/issues/49)). Code: `core.gate.step-select` in `kudelma-modules/src/logic/step_select.rs`.

| | |
|---|---|
| ID | `core.gate.step-select` (MT-LOGIC-05) |
| Inputs | `phase` (default bar phase), `enable` (gate, default high) |
| Outputs | `gate1` to `gate8` (gates) |
| Parameters | `steps`, 2 to 8, default 4 |
| Panel | Number `steps`, and the lamp column beside the gates ([module faces](module-faces.md#the-lamp-column)) |

- **The step** is floor(phase × steps), from 0, with the phase wrapped to 0 to 1 first. Step 0 is `gate1`. The product is in `f64`, so a phase just below a step does not round up to it.
- **Exactly one gate is high** while `enable` is high, and none while it is low. `enable` defaults to 1 on the port, so an unpatched Step Select is enabled. *Why on the port:* unpatched means normalled (ADR-0043).
- **The step follows the phase while not enabled.** Enabling it again gives the step the phase is on then. *Why:* the phase is the one place that says where a part is. Rule 6 is the Counter's reset.
- **With no cable on `phase`, a stopped transport leaves one gate high,** because the bar phase holds still. Transport's `playing` gate into `enable` turns the gates off with it.
- **A bad phase** (NaN or infinity) holds the last step. A held step past the end, after `steps` is turned down, is the last step. *Why:* the gate that is high must always be one of the steps.
- **Eight gates, and longer selections chain.** Sixteen steps are two Step Selects on a phase at twice the speed, enabled in turn by a third. *Why not more:* eight gates are a tall tile already, and chaining is the arrangement's own idea.
- **After a phase is run backward,** as Phase Mirror does at a Turn of 0%, a count can read one step low. A count is the smallest phase on its step, and reversing puts it on the top edge of the step below.
- **The lamp column** shows the step: a cell beside each gate up to `steps`, lit for the gate that is high, and none lit while not enabled ([module faces](module-faces.md#the-lamp-column)). The gates draw no names; each keeps its name as hover text. The `step` display, counted from 1 and 0 while not enabled, feeds it. It replaced the step readout. *Why:* the lit cell stands by the gate it names, so a player needs no number to find it.
- **Spoken:** "Step Select. 4 steps. Gate 3 high." While not enabled: "Step Select. 4 steps. Off: Enable is low."
- **No latency.** A gate changes on the frame the phase does.

Acceptance criteria:

- [x] At every phase, exactly one gate is high while enabled, the one at floor(phase × steps), and none while not enabled (test).
- [x] A count k of n, as Counter's phase, is on step k for n from 2 to 8 (test).
- [x] A bad phase holds the step, and a held step past the end is the last step (test).
- [x] Three steps follow each other in a loop through Gate Shaper's `end` and a Counter, each on its exact frame (`steps_follow_each_other_in_a_loop`).
- [x] Two parts of two loops, each loop twice and each part two rounds, take turns: A, B, A, with exactly one gate high on every frame (`two_parts_take_turns`, FR-LIB-22). A bar trigger stands in for a loop's end, until the cycles are built.
- [x] The Transport's Reset sends the song to part A's first loop one frame after the reset, running on B, stopped on B and then Run, and during A2, with no frame of the old loop after it and no frame of B2 when B comes back; one gate is high on every later frame, at block sizes 1, 77, and 512 (`a_reset_sends_the_song_to_the_top`).
- [x] The output is the same at block sizes 1, 77, and 512 (reference test).

## Rules

Each rule has a reason, so later changes can be judged against it.

1. **Cycles follow the song's position, not a clock of their own.** A Note Cycle runs its own phase, counted from that position. An Audio Cycle reads the bar phase. Length in bars is a parameter. *Why:* every cycle follows the same clock, so loops stay in sync, change tempo together, and never drift.
2. **Restart or join.** For notes, a rise of Play restarts the phrase. To join in the middle, patch a Phase Span into a Note Cycle's Phase, or turn on Keep place in a Phrase Sequencer. An Audio Cycle counts bar wraps internally to know where it is in its loop. In *restart* mode (the default), it starts from its beginning when play goes high. In *join* mode, it keeps counting while stopped and enters in step with the global position. *Why:* rotation needs each loop to start from its beginning; layered loops need to stay aligned with each other.
3. **End fires only while playing.** *Why:* the end outputs of a whole group can then be combined with one OR, and only the playing cycle advances the count.
4. **Switches happen on loop boundaries.** Patched logic is driven by end triggers, which come at loop ends, so no separate quantise step is needed. The first switch is the start: a part's restart, or the song's start, also goes to its Counter's `trigger`, and plays step 1, as every first clock after a reset does. Each end after that moves one step. Manual triggers (a pad, a button) go through a clock quantiser first (FR-LIB-16). *Why:* musical changes land on the beat by construction.
5. **Location does not matter.** Play inputs are ordinary gates. *Why:* loopers can sit anywhere on the canvas, or inside different sub-patches, and still rotate.
6. **A part restarts from its first loop.** When a part's enable rises, its Counter and Clock Divides reset, and the restart is the Counter's first clock (rule 4). *Why:* a part should sound the same each time it comes back.

## Worked example

Part A has four Note Cycles, plays each loop twice, and is done after two rounds. Part B is set up the same way. A song level alternates between them.

```mermaid
flowchart LR
    subgraph partA[Part A]
        A1[Note Cycle A1] & A2[A2] & A3[A3] & A4[A4] -- end --> orA[OR]
        orA --> delayA[1-Sample Delay] --> divA[Clock Divide<br/>N=2, Offset 1: loops each] --> stepA[OR]
        restartA[1-Sample Delay<br/>restart] --> startA[Gate Shaper] -- start --> stepA
        startA -- start --> resetA[OR] -- reset --> divA & cntA & roundsA
        stepA --> cntA[Counter<br/>N=4]
        cntA -- phase --> selA[Step Select<br/>4 steps]
        selA -- play --> A1 & A2 & A3 & A4
        cntA -- wrap --> roundsA[Clock Divide<br/>N=2, Offset 1: rounds]
    end

    subgraph partB[Part B]
        B1[Note Cycle B1] & B2[B2] -- end --> orB[OR] --> delayB[1-Sample Delay] --> divB[Clock Divide] --> cntB[Counter] -- phase --> selB[Step Select]
        selB -- play --> B1 & B2
        cntB -- wrap --> roundsB[Clock Divide<br/>rounds]
    end

    roundsA -- done --> orParts[OR]
    roundsB -- done --> orParts
    start[song start] -- first clock --> orParts
    resetT[Transport reset] & playing[Transport playing] --> andReset[AND] -- first clock while running --> orParts
    resetT -- reset --> song
    resetT --> notReset[NOT] -- enable --> parts
    resetT -- reset --> resetA
    orParts --> song[Counter<br/>N=2: parts] -- phase --> parts[Step Select<br/>parts]
    parts -- enable --> selA
    parts -- enable --> selB
```

The Note Cycles need no cable from the clock: each runs its own phase, in time with the song (rule 1). An Audio Cycle in the same place reads the bar phase. When a cycle's last loop ends, its Play falls one frame after its End. A Note Cycle waits 0.2 ms before it starts a new loop ([Note Cycle](note-cycle.md#rules), rule 5), so no first note is struck twice.

**Each part has two 1-Sample Delays: one after the OR of its ends, and one on its restart.** They are all the delays the loops need, so the compiler adds none, and the path from an End to a Play has one. *Why by hand:* a delay that the compiler places can fall between a part's Counter and its enable. When the part is done, its first cycle then gets a Play gate one frame long, and a Note Cycle takes that for a trigger and plays its phrase over the next part.

For phrases that take turns on one synth, a [Phrase Sequencer](phrase-sequencer.md) does the work of a part in one tile. The example uses separate cycles, because each can then have a synth of its own.

The song level uses the same two primitives as the part level: a counter driving a step select. Arrangement is a step sequencer of step sequencers.

Each Counter's first clock plays its step 1 (rule 4). A part's restart, which comes when its enable rises, resets its Clock Divides and Counter and is also the Counter's first clock, so the part starts on its first loop. The song's start, the Transport's `playing` made a trigger by a Gate Shaper's `start`, is the song Counter's first clock, so part A plays first. Both Clock Divides take Offset 1, so each fires after two triggers, on the second: the loop changes after two plays, and "done" comes after two rounds, after each loop has played twice in each round (16 loop plays).

A stop and a start move the song on to its next part.

The Transport's Reset sends the song back to the top, to part A's first loop, one frame after the reset, running or stopped. Its `reset` trigger fires only on a reset or a MIDI Start, never on a new time signature ([clock](clock.md#transport-details)). Four cables do it:

- It resets the song Counter, so the song is on part A.
- An AND of it and the Transport's `playing` goes into the song Counter's clock OR. While the transport runs, the reset is then also the Counter's first clock, and the next "done" moves on to part B. While stopped, the start on Run is that first clock, as at the beginning.
- A NOT of it goes into the parts Step Select's `enable`, so every part's gate is low for that one frame. The part that stays enabled then restarts through its own restart, and so do its cycles.
- In each part, an OR of the restart's start and the reset goes into the resets of both Clock Divides and the Counter. The part is then on its first loop from the reset's own frame. Without it, the part would show its old loop for one frame while its restart is on its way, and that frame could start a cycle.

The automated version of this example is the M3 exit test ([#55](https://github.com/brylie/LoomDSP/issues/55)).

## Built-in abstractions

Working with only primitives is powerful but slow, as Pure Data shows. Kudelma keeps three layers, all made of the same stuff:

1. **Primitives:** the modules above, plus logic. For people who want their own rules.
2. **Built-in abstractions,** shipped as patches made from primitives (FR-LIB-24). They work as one module, show a small view of what is playing, and open up to learn from or change.
3. **Panels** on top, for performance (FR-PANEL-*).

| Abstraction | Made from | Ports |
|---|---|---|
| **Looper Group** | N cycles, an OR of their ends, Clock Divide (loops per cycle, Offset one less), an OR of its output and the restart as a trigger, Counter, Step Select, and an OR of the restart and the reset into the resets of the Clock Divides and the Counter | bar phase (for audio), enable, reset; round done (trigger); mixed audio or notes |
| **Part** | A Looper Group plus a rounds counter | bar phase (for audio), start; done (trigger) |
| **Song Sequencer** | Counter and Step Select over parts, with the reset into the Counter's reset, an AND of the reset and playing into its clock, and a NOT of the reset into the Step Select's `enable` | done triggers, reset, playing in; enable gates out |

Rule options for Looper Group: round robin, random, or chosen by an input. Users' own saved abstractions use the same format, which is how the shared library grows (FR-SHARE-*).

### Fade (MT-ARR-06)

**Status:** Implemented. Agreed with Brylie on 2026-12-13, as a built-in sub-patch with its own panel. Code: `crates/kudelma-app/library/Fade.ron`; behaviour tests in `crates/kudelma-modules/tests/fade_builtin.rs`.

A built-in abstraction that fades a signal, usually the whole patch before Audio Out, in and out.

| Module | Kind | Values | Wiring |
|---|---|---|---|
| Fade button | `core.control.button` | Momentary | gate into Cue or press `b` |
| Cue or press | `core.logic.logic` | Or | Sub-patch Input `cue` into `a`; out into Faded out `a` |
| Faded out | `core.logic.memory` | Toggle | out into Faded in `a` |
| Faded in | `core.logic.logic` | Or, Invert on | out into Fade level `gate` |
| Fade level | `core.mod.envelope` | AR, attack 4 s, release 8 s | into Fader `level` and Sounding `a` |
| Fader | `core.level.amplifier` | Exponential | Sub-patch Input `in` into `in`; out into Sub-patch Output `out` |
| Silence | `core.math.constant` | 0.0001 | into Sounding `b` |
| Sounding | `core.logic.compare` | Above | into Sub-patch Output `recording` |

- **Ports:** inputs `in` (mono or stereo, as every cable is) and `cue`; outputs `out` and `recording`.
- **Surface, in order:** `fade in` (In, 0.01 to 10 s, default 4 s), `fade out` (Out, 0.01 to 10 s, default 8 s), `fade` (the Fade button), the `faded out` light, and a meter on the sound. In and Out are numbers, so the panel shows their times. *Why two times:* a set often opens with a short fade in and closes with a long fade out.
- **One place holds the state.** Each press of Fade, and each trigger in `cue`, flips the Memory toggle, and its light, Faded out, is lit while the sound is faded out or fading out. The button does an action and holds no state of its own, so it is a plain button, not a toggle button, and its name does not change (WAI-ARIA APG, Button pattern). *Why:* a button that held the state could disagree with a cue.
- **It fades in when the patch opens.** The toggle starts low, so the fade starts in. *Why:* a generative patch that opens silent looks broken.
- **A flip during a fade turns it round** from where it is, with no jump, as an AR envelope does.
- **The fade is even in decibels:** the level moves in a straight line, and the Amplifier's exponential response maps it over 60 dB. It reaches silence at the end of a fade out.
- **`recording` is high while any sound comes through,** from the start of a fade in until a fade out has ended. A recorder that follows it records from silence to silence, with the whole tail. No recorder exists yet ([#311](https://github.com/brylie/LoomDSP/issues/311)); until then the output is ready for one.
- **The longest fade is 10 s,** the Envelope's longest time, and the browser's description says so. Longer fades come with the slower ranges of [#507](https://github.com/brylie/LoomDSP/issues/507).

#### Acceptance criteria

- [x] It reads, flattens, and equals its example patch; nothing overlaps and no caption is cut (`builtin/tests.rs`).
- [x] A cue fades both sides of a stereo signal in to full level, and the next out to silence, with no step larger than 1% of full scale from one sample to the next (`fade_builtin.rs`: `the_fade_goes_in_on_one_cue_and_out_on_the_next`).
- [x] A cue during a fade turns it round from where it is, with no jump (`a_cue_during_a_fade_turns_it_round`).
- [x] With no cue and no press it fades in when the patch opens (`the_fade_fades_in_when_the_patch_opens`).
- [x] `recording` is low while faded out, and high from the start of a fade in until a fade out has ended (`recording_covers_the_whole_fade`).

## Dependencies

| Needs | Why | Where |
|---|---|---|
| Module data (FR-LIB-19, OQ-17) | Cycles store patterns and audio. | [#50](https://github.com/brylie/LoomDSP/issues/50), M3 |
| Sub-patches (FR-ENCAP-*) | Without them the example is about 30 tiles; with them each part is one tile. | [#51](https://github.com/brylie/LoomDSP/issues/51), M2 |
| Trigger convention (OQ-19) | Counters and dividers count triggers. | Decided in [ADR-0007](../adr/0007-polymorphic-signal-model.md#triggers) ([#47](https://github.com/brylie/LoomDSP/issues/47)) |
| Clock and transport (FR-LIB-16, [clock specification](clock.md)) | Cycles follow the transport's position with no cable. | [#41](https://github.com/brylie/Kudelma/issues/41) |

## Performance note

End → counter → select → play is a cycle in the graph. The compiler inserts a one-sample delay and runs the loop one sample at a time (ADR-0002). The logic modules are cheap, but an Audio Cycle inside such a loop also runs per sample. Measure this with the M3 exit test, and consider giving end outputs a one-block delay if it costs too much.

## Open points

- Whether Looper Group's "random" rule avoids repeating the same loop twice in a row. For notes it is settled: Random in a Phrase Sequencer never picks the phrase that plays.
- How a Looper Group's view shows which loop is next.
