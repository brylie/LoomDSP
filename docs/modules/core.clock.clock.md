# Clock

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

A phase, trigger, and gate at a musical rate, locked to the transport's bar 1. For a gate at another rate, patch the trigger into Clock Divide, or add a second Clock: every Clock counts from the same bar 1.

| | |
|---|---|
| ID | `core.clock.clock` |
| Version | 2 |
| Family | Time and rhythm |
| Category | Clock |

## Inputs

None.

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Phase** (`phase`) | phase | unipolar | Rises from 0 to 1 once per note length, counted from bar 1. |
| **Trigger** (`trigger`) | gate | unipolar | Fires once at the start of each cycle while the transport runs. |
| **Gate** (`gate`) | gate | unipolar | High for the first part of each cycle, as long as the gate width says; it rises only at the start of a cycle. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Note length** (`note`) | 4 bars, 4 bars dotted, 4 bars triplet, 2 bars, 2 bars dotted, 2 bars triplet, 1 bar, 1 bar dotted, 1 bar triplet, 1/2, 1/2 dotted, 1/2 triplet, 1/4, 1/4 dotted, 1/4 triplet, 1/8, 1/8 dotted, 1/8 triplet, 1/16, 1/16 dotted, 1/16 triplet, 1/32, 1/32 dotted, or 1/32 triplet | 1/4 | The length of one cycle: 4 bars to 1/32, straight, dotted, or triplet. |
| **Width** (`width`) | 0.01 to 0.99 (shown as 1% to 99%) | 50% | How much of each cycle the gate is high. |
| **Swing** (`swing`) | 0.5 to 0.8 (shown as 50% to 80%) | 50% | How late the second cycle of each pair starts: 50% is even, about 67% gives a triplet feel. Cycles of a bar or longer are not swung. |

## Panel

12 by 7 grid units.

- Phase ring face
- Knob: **Note length** (`note`)
- Knob: **Width** (`width`)
- Knob: **Swing** (`swing`)
- Light: **Fired** (`fired`): Flashes on each trigger.

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use Clock when something should happen at a musical rate: a beat for an envelope, a step for a sequencer, a gate for a hi-hat. It needs no cables in. It reads the patch transport, so it follows the tempo and stays in line with bar 1.

- **Phase** is the cycle itself. Patch it into a phase-driven module, such as an LFO in synced mode, to move it in time.
- **Trigger** fires one sample at the start of each cycle. A cycle that starts on bar 1 fires too.
- **Gate** is high for the first part of each cycle. A width of 50 % gives an even on and off; a short width gives a short pulse.

Note lengths in bars follow the time signature: in 7/8, 1 bar is 3.5 beats. Shorter note lengths do not: 1/4 is always one quarter note. Dotted is one and a half times as long, triplet two thirds as long.

Stop works as a note-off: the gate goes low, the phase holds where it stopped, and the trigger does not fire. Start again from bar 1 and the gate rises on the first frame, so an envelope plays a new note. Start from the middle of a cycle and the gate waits for its next cycle. A reset to bar 1 fires once. Turning Note length moves the phase at once, but never fires a trigger or raises a gate by itself.

## Swing

Swing makes the second cycle of each pair start late. At 50 % the cycles are even; at about 67 % the second one starts two thirds of the way through the pair, a triplet feel; 80 % is the most. Pairs start again at each bar line, so bar 1 stays on the grid. Cycles of a bar or longer are not swung, so at a note length of 1 bar the Swing knob does nothing.

Swing changes this Clock's own outputs only. To swing a sequencer, set its Source to Clock, patch this Clock's Trigger into its Clock input, and set Note length to the length of one step, such as 1/16.

## Other rates

Each output can feed as many cables as you like. For a gate at another rate, use another module. Every Clock counts from the same bar 1, so they all stay in step:

- **Slower,** a gate every few beats: patch Trigger into [Clock Divide](core.clock.divide.md).
- **Faster,** or with its own swing: add a second Clock at a shorter Note length.
- **Any ratio,** such as 5 against 4: patch Phase into [Phase Ratio](core.phase.ratio.md), and take its Trigger.

## Example patch

Plays a short noise burst on every eighth note.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Eighth Notes"),
    modules: [
        PatchModule(id: 1, kind: "core.clock.clock@2", params: {"note": "1/8", "width": 0.1}),
        PatchModule(id: 2, kind: "core.mod.envelope@1", params: {"attack": 0.001, "decay": 0.05, "sustain": 0, "release": 0.05}),
        PatchModule(id: 3, kind: "core.osc.noise@1"),
        PatchModule(id: 4, kind: "core.level.amplifier@1"),
        PatchModule(id: 5, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "gate"), to: (2, "gate")),
        PatchCable(from: (3, "out"), to: (4, "in")),
        PatchCable(from: (2, "out"), to: (4, "level")),
        PatchCable(from: (4, "out"), to: (5, "in")),
    ],
)
```

## See also

- [Clock and transport](../design/clock.md)
- [Phase and cycles](../learn/phase-and-cycles.md)
- [Triggers and gates](../learn/triggers-and-gates.md)
- [Phase Ratio](core.phase.ratio.md)
- [Clock Divide](core.clock.divide.md)
- [Reading a module face](../learn/reading-a-module-face.md)
