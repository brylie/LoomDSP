# Clock

<!-- Generated from the module's descriptor by `loom modules --markdown`. Edit the descriptor, not this part. -->

A phase, trigger, and gates at musical rates, locked to the transport's bar 1.

| | |
|---|---|
| ID | `loom.clock.clock` |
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
| **Gate 2** (`gate2`) | gate | unipolar | A gate at Ratio 2 and Swing 2. It rises at the start of each cycle. |
| **Gate 3** (`gate3`) | gate | unipolar | A gate at Ratio 3 and Swing 3. It rises at the start of each cycle. |
| **Gate 4** (`gate4`) | gate | unipolar | A gate at Ratio 4 and Swing 4. It rises at the start of each cycle. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Note length** (`note`) | 4 bars, 4 bars dotted, 4 bars triplet, 2 bars, 2 bars dotted, 2 bars triplet, 1 bar, 1 bar dotted, 1 bar triplet, 1/2, 1/2 dotted, 1/2 triplet, 1/4, 1/4 dotted, 1/4 triplet, 1/8, 1/8 dotted, 1/8 triplet, 1/16, 1/16 dotted, 1/16 triplet, 1/32, 1/32 dotted, or 1/32 triplet | 1/4 | The length of one cycle: 4 bars to 1/32, straight, dotted, or triplet. |
| **Width** (`width`) | 0.01 to 0.99 (shown as 1% to 99%) | 50% | How much of each cycle every gate is high. |
| **Swing** (`swing`) | 0.5 to 0.8 (shown as 50% to 80%) | 50% | How late the second cycle of each pair starts: 50% is even, about 67% gives a triplet feel. Cycles of a bar or longer are not swung. |
| **Ratio 2** (`ratio2`) | 1/16, 1/15, 1/14, 1/13, 1/12, 1/11, 1/10, 1/9, 1/8, 1/7, 1/6, 1/5, 1/4, 1/3, 1/2, Same, 2 times, 3 times, 4 times, 5 times, 6 times, 7 times, 8 times, 9 times, 10 times, 11 times, 12 times, 13 times, 14 times, 15 times, or 16 times | Same | How fast Gate 2 runs compared with Note length. From 1/16 (slower) to 16 times (faster). Same follows Note length. |
| **Swing 2** (`swing2`) | 0.5 to 0.8 (shown as 50% to 80%) | 50% | How late the second cycle of each pair starts on Gate 2: 50% is even, about 67% gives a triplet feel. Cycles of a bar or longer are not swung. |
| **Ratio 3** (`ratio3`) | 1/16, 1/15, 1/14, 1/13, 1/12, 1/11, 1/10, 1/9, 1/8, 1/7, 1/6, 1/5, 1/4, 1/3, 1/2, Same, 2 times, 3 times, 4 times, 5 times, 6 times, 7 times, 8 times, 9 times, 10 times, 11 times, 12 times, 13 times, 14 times, 15 times, or 16 times | Same | How fast Gate 3 runs compared with Note length. From 1/16 (slower) to 16 times (faster). Same follows Note length. |
| **Swing 3** (`swing3`) | 0.5 to 0.8 (shown as 50% to 80%) | 50% | How late the second cycle of each pair starts on Gate 3: 50% is even, about 67% gives a triplet feel. Cycles of a bar or longer are not swung. |
| **Ratio 4** (`ratio4`) | 1/16, 1/15, 1/14, 1/13, 1/12, 1/11, 1/10, 1/9, 1/8, 1/7, 1/6, 1/5, 1/4, 1/3, 1/2, Same, 2 times, 3 times, 4 times, 5 times, 6 times, 7 times, 8 times, 9 times, 10 times, 11 times, 12 times, 13 times, 14 times, 15 times, or 16 times | Same | How fast Gate 4 runs compared with Note length. From 1/16 (slower) to 16 times (faster). Same follows Note length. |
| **Swing 4** (`swing4`) | 0.5 to 0.8 (shown as 50% to 80%) | 50% | How late the second cycle of each pair starts on Gate 4: 50% is even, about 67% gives a triplet feel. Cycles of a bar or longer are not swung. |

## Panel

12 by 16 grid units.

- Phase ring face
- Knob: **Note length** (`note`)
- Knob: **Width** (`width`)
- Knob: **Swing** (`swing`)
- Light: **Fired** (`fired`): Flashes on each trigger.
- Knob: **Ratio 2** (`ratio2`)
- Knob: **Swing 2** (`swing2`)
- Light: **Fired 2** (`fired2`): Flashes when Gate 2 rises.
- Knob: **Ratio 3** (`ratio3`)
- Knob: **Swing 3** (`swing3`)
- Light: **Fired 3** (`fired3`): Flashes when Gate 3 rises.
- Knob: **Ratio 4** (`ratio4`)
- Knob: **Swing 4** (`swing4`)
- Light: **Fired 4** (`fired4`): Flashes when Gate 4 rises.

<!-- Hand-written notes go below this line. `loom modules --markdown` keeps them. -->

## When to use it

Use Clock when something should happen at a musical rate: a beat for an envelope, a step for a sequencer, a gate for a hi-hat. It needs no cables in. It reads the patch transport, so it follows the tempo and stays in line with bar 1.

- **Phase** is the cycle itself. Patch it into a phase-driven module, such as an LFO in synced mode, to move it in time.
- **Trigger** fires one sample at the start of each cycle. A cycle that starts on bar 1 fires too.
- **Gate** is high for the first part of each cycle. A width of 50 % gives an even on and off; a short width gives a short pulse.

Note lengths in bars follow the time signature: in 7/8, 1 bar is 3.5 beats. Shorter note lengths do not: 1/4 is always one quarter note. Dotted is one and a half times as long, triplet two thirds as long.

Stop works as a note-off: every gate goes low, the phase holds where it stopped, and the trigger does not fire. Start again from bar 1 and every gate rises on the first frame, so an envelope plays a new note. Start from the middle of a cycle and a gate waits for its next cycle. A reset to bar 1 fires once. Turning Note length moves the phase at once, but never fires a trigger or raises a gate by itself.

## Swing and more gates

Swing makes the second cycle of each pair start late. At 50 % the cycles are even; at about 67 % the second one starts two thirds of the way through the pair, a triplet feel; 80 % is the most. Pairs start again at each bar line, so bar 1 stays on the grid. Cycles of a bar or longer are not swung, so at a note length of 1 bar the Swing knob does nothing.

Gates 2 to 4 each run at their own speed and swing. The controls in one row of the tile go together: **Ratio 2**, **Swing 2**, and **Fired 2** set and show the output **Gate 2**, and the same for 3 and 4. A ratio of "3 times" plays three cycles for each main cycle, "1/3" one cycle for every three, and "Same" follows Note length. Every gate meets the main cycle on bar 1. All four gates share the Width knob.

## Example patch

Plays a short noise burst on every eighth note.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Eighth Notes"),
    modules: [
        PatchModule(id: 1, kind: "loom.clock.clock@2", params: {"note": 15, "width": 0.1}),
        PatchModule(id: 2, kind: "loom.mod.envelope@1", params: {"attack": 0.001, "decay": 0.05, "sustain": 0, "release": 0.05}),
        PatchModule(id: 3, kind: "loom.osc.noise@1"),
        PatchModule(id: 4, kind: "loom.level.amplifier@1"),
        PatchModule(id: 5, kind: "loom.io.audio-out@1"),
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
- [Phase Trigger](loom.phase.trigger.md)
- [Clock Divide](loom.clock.divide.md)
- [Reading a module face](../learn/reading-a-module-face.md)
