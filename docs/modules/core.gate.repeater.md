# Repeater

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Repeats a gate while it is high, or splits one gate into a quick run, a ratchet. The first repeat fires on the gate itself.

| | |
|---|---|
| ID | `core.gate.repeater` |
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
| **Time mode** (`time_mode`) | Seconds, Notes, or Fit | Seconds | Seconds: Time sets the spacing. Notes: Note length does, at the tempo. Fit: Count repeats fill the time from one gate to the next, measured from the last two gates. The first gate uses Time. |
| **Time** (`time`) | 0.001 to 2 s, logarithmic | 0.125 s | The time from one repeat to the next. It is read at each repeat, so a turn changes the next gap. |
| **Note length** (`note`) | 4 bars, 4 bars dotted, 4 bars triplet, 2 bars, 2 bars dotted, 2 bars triplet, 1 bar, 1 bar dotted, 1 bar triplet, 1/2, 1/2 dotted, 1/2 triplet, 1/4, 1/4 dotted, 1/4 triplet, 1/8, 1/8 dotted, 1/8 triplet, 1/16, 1/16 dotted, 1/16 triplet, 1/32, 1/32 dotted, or 1/32 triplet | 1/16 | The time from one repeat to the next, as a note length at the tempo of each repeat. |
| **Count** (`count`) | 1 to 64, whole numbers | 4 | How many repeats a burst fires, the first on the edge. In Fit, how many repeats share the time between gates, in both modes. |
| **Width** (`width`) | 0 to 1 (shown as 0% to 100%) | 50% | How much of each spacing the gate output is high. It is always high for at least one frame and low for at least one before the next repeat, except that a new rising edge while it is high keeps it high. |

## Panel

14 by 6 grid units.

- Two-way box: **Mode** (`mode`)
- Select: **Time mode** (`time_mode`)
- Knob: **Time** (`time`)
- Knob: **Note length** (`note`)
- Number: **Count** (`count`)
- Knob: **Width** (`width`)
- Light: **Fired** (`fired`): Flashes on each repeat.

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use Repeater for rolls, ratchets, and stutters. In While high mode it repeats while its input gate is high, so a held button or a long gate becomes a stream of hits. In Burst mode each rising edge fires Count repeats, whatever the input does after it, and End fires with the last one.

The first repeat fires on the edge itself, with no delay. Time sets the spacing in seconds, or Note length sets it at the tempo, so a roll keeps time with the patch. A new edge starts the repeats again. Width sets how long the Gate output stays high in each repeat. Reset stops the repeats.

## Ratchets that fit

Set **Time mode** to Fit, and **Count** repeats fill the time from one gate to the next, at any tempo. With Count at 3, each step of a sequence becomes three even hits.

Repeater cannot know when the next gate will come, so it uses the time between the last two. The first gate uses **Time**, and after a change of tempo one gate still uses the old time. A long pause is left out, so the first gate after it plays as the ones before it did. Use Burst to hear every repeat: in While high mode a short gate ends its run early.

## Example patch

A Euclidean rhythm whose every hit becomes a fast roll of three thirty-second notes.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Rolls"),
    modules: [
        PatchModule(id: 1, kind: "core.clock.transport@1"),
        PatchModule(id: 2, kind: "core.gate.euclidean@1", params: {"hits": 5}),
        PatchModule(id: 3, kind: "core.gate.repeater@1", params: {"mode": "Burst", "time_mode": "Notes", "note": "1/32", "count": 3}),
        PatchModule(id: 4, kind: "core.mod.envelope@1", params: {"mode": "AD", "attack": 0.001, "decay": 0.05}),
        PatchModule(id: 5, kind: "core.osc.noise@1"),
        PatchModule(id: 6, kind: "core.level.amplifier@1", params: {"gain": 0.3}),
        PatchModule(id: 7, kind: "core.io.audio-out@1"),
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
- [Gate Shaper](core.gate.shaper.md)
