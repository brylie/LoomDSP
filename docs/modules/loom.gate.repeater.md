# Repeater

<!-- Generated from the module's descriptor by `loom modules --markdown`. Edit the descriptor, not this part. -->

Repeats a gate at a set spacing while it is high, or fires a burst of a set count from each rising edge. The first repeat fires on the edge itself.

| | |
|---|---|
| ID | `loom.gate.repeater` |
| Version | 1 |
| Family | Time and rhythm |
| Category | Gate |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **Gate** (`gate`) | gate | 0 | Each rising edge starts the repeats again. In While high mode they stop when it falls. |
| **Reset** (`reset`) | gate | 0 | A rising edge stops the repeats and ends the gate. End does not fire. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Trigger** (`trigger`) | gate | unipolar | Fires on each repeat. |
| **Gate** (`gate`) | gate | unipolar | High for Width of each spacing, from each repeat. |
| **End** (`end`) | gate | unipolar | Fires with the last repeat of a burst, or when the input falls after a repeat in While high mode. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Mode** (`mode`) | While high or Burst | While high | While high: repeats while the input is high. Burst: Count repeats from each rising edge, whatever the input does after it. |
| **Time mode** (`time_mode`) | Seconds or Notes | Seconds | Seconds: Time sets the spacing. Notes: Note length does, at the tempo. |
| **Time** (`time`) | 0.001 to 2 s, logarithmic | 0.125 s | The time from one repeat to the next. It is read at each repeat, so a turn changes the next gap. |
| **Note length** (`note`) | 4 bars, 4 bars dotted, 4 bars triplet, 2 bars, 2 bars dotted, 2 bars triplet, 1 bar, 1 bar dotted, 1 bar triplet, 1/2, 1/2 dotted, 1/2 triplet, 1/4, 1/4 dotted, 1/4 triplet, 1/8, 1/8 dotted, 1/8 triplet, 1/16, 1/16 dotted, 1/16 triplet, 1/32, 1/32 dotted, or 1/32 triplet | 1/16 | The time from one repeat to the next, as a note length at the tempo of each repeat. |
| **Count** (`count`) | 1 to 64, whole numbers | 4 | How many repeats a burst fires, the first on the edge. |
| **Width** (`width`) | 0 to 1 (shown as 0% to 100%) | 50% | How much of each spacing the gate output is high. It is always high for at least one frame and low for at least one before the next repeat, except that a new rising edge while it is high keeps it high. |

## Panel

14 by 9 grid units.

- Select: **Mode** (`mode`)
- Light: **Fired** (`fired`): Flashes on each repeat.
- Select: **Time mode** (`time_mode`)
- Number: **Count** (`count`)
- Knob: **Time** (`time`)
- Knob: **Note length** (`note`)
- Knob: **Width** (`width`)

<!-- Hand-written notes go below this line. `loom modules --markdown` keeps them. -->

## When to use it

Use Repeater for rolls, ratchets, and stutters. In While high mode it repeats while its input gate is high, so a held button or a long gate becomes a stream of hits. In Burst mode each rising edge fires Count repeats, whatever the input does after it, and End fires with the last one.

The first repeat fires on the edge itself, with no delay. Time sets the spacing in seconds, or Note length sets it at the tempo, so a roll keeps time with the patch. A new edge starts the repeats again. Width sets how long the Gate output stays high in each repeat. Reset stops the repeats.

## Example patch

A Euclidean rhythm whose every hit becomes a fast roll of three thirty-second notes.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Rolls"),
    modules: [
        PatchModule(id: 1, kind: "loom.clock.transport@1"),
        PatchModule(id: 2, kind: "loom.gate.euclidean@1", params: {"hits": 5}),
        PatchModule(id: 3, kind: "loom.gate.repeater@1", params: {"mode": 1, "time_mode": 1, "note": 21, "count": 3}),
        PatchModule(id: 4, kind: "loom.mod.envelope@1", params: {"mode": 1, "attack": 0.001, "decay": 0.05}),
        PatchModule(id: 5, kind: "loom.osc.noise@1"),
        PatchModule(id: 6, kind: "loom.level.amplifier@1", params: {"gain": 0.3}),
        PatchModule(id: 7, kind: "loom.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (2, "trigger"), to: (3, "gate")),
        PatchCable(from: (3, "trigger"), to: (4, "gate")),
        PatchCable(from: (5, "out"), to: (6, "in")),
        PatchCable(from: (4, "out"), to: (6, "level")),
        PatchCable(from: (6, "out"), to: (7, "in")),
    ],
)
```

## See also

- [Triggers and gates](../learn/triggers-and-gates.md)
- [Gate Shaper](loom.gate.shaper.md)
