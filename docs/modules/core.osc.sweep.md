# Swept Sine

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

A sine whose frequency moves from Start to End over a set time, for test signals, risers, and effects.

| | |
|---|---|
| ID | `core.osc.sweep` |
| Version | 1 |
| Family | Sources |
| Category | Oscillator |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **Trigger** (`trigger`) | gate | 0 | A rising edge starts the sweep again from Start. |
| **Phase** (`phase`) | phase | own phase | The position in the sweep, from 0 at Start to 1 at End. A cable replaces the own position, so a bar phase gives a sweep a bar long. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Out** (`out`) | audio | bipolar | The sine, from -1 to 1. |
| **Done** (`done`) | gate | unipolar | Fires when the sweep reaches End. |
| **Pitch** (`pitch`) | pitch | bipolar | The frequency the sine plays now, so a filter can follow the sweep. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Start** (`start`) | 1 to 20000 Hz, logarithmic | 20 Hz | The frequency at the start of the sweep. |
| **End** (`end`) | 1 to 20000 Hz, logarithmic | 20000 Hz | The frequency at the end of the sweep. Below Start, it sweeps down. |
| **Time** (`time`) | 0.01 to 60 s, logarithmic | 2 s | How long one sweep takes, when no cable sets the position. |
| **Curve** (`curve`) | Exponential or Linear | Exponential | Exponential spends the same time on each octave. Linear spends the same time on each hertz. |
| **Loop** (`loop`) | Off or On | On | On: starts again from Start. Off: sweeps once, then falls silent until a trigger. |

## Panel

15 by 13 grid units.

- Frequency path face, with handles on **Start** (`start`), **End** (`end`)
- Two-way box: **Curve** (`curve`)
- Toggle: **Loop** (`loop`)
- Light: **Swept** (`swept`): Flashes each time the sweep reaches End.
- Number: **Start** (`start`)
- Number: **End** (`end`)
- Number: **Time** (`time`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## The picture

The face shows the path of the frequency through one sweep: time goes across, and frequency goes up. **Exponential** is a straight line, and **Linear** bends. The one you did not choose is faint behind it. Drag the bar at the left end for **Start** and the one at the right for **End**. The white dot is where the sweep is now.

## How it moves

With nothing patched, the sweep runs from the first frame, from **Start** to **End** over **Time**. With **Loop** on it starts again from Start each time. With it off it sweeps one time and then falls silent at the sine's next zero crossing, until a rising edge on **Trigger**. **Done** fires each time the sweep reaches End.

The wave never jumps: a loop, a trigger, or a turn of a knob changes only the frequency, so the sweep has no click, and it has no fade at its ends. To shape its level, patch it through an envelope.

For a sweep in time with the music, patch a phase into **Phase**: a bar phase gives a sweep one bar long, and **Done** fires at each bar line. **Time**, **Loop**, and **Trigger** then do nothing.

**Pitch** follows the sweep at 0.1 per octave, so a filter or another oscillator can track it.

A sweep up to 20 kHz is loud at the top, where speakers and ears are sensitive. Start with the level down.

## Example patch

A riser from 110 Hz to 1760 Hz, four octaves in four seconds, that starts again each time.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Riser"),
    modules: [
        PatchModule(id: 1, kind: "core.osc.sweep@1", params: {"start": 110, "end": 1760, "time": 4}),
        PatchModule(id: 2, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "out"), to: (2, "in")),
    ],
)
```

## See also

- [Oscillator](core.osc.oscillator.md)
- [Noise](core.osc.noise.md)
