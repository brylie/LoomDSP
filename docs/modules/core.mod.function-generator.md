# Function Generator

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

A rise to 1 and a fall back to its input, started by a trigger or looped, that smooths its input while nothing runs.

| | |
|---|---|
| ID | `core.mod.function-generator` |
| Version | 1 |
| Family | Modulation |
| Category | Modulation source |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **Trigger** (`trigger`) | gate | 0 | Going high starts a rise from the present level; held high, the level stays at the top. |
| **In** (`in`) | modulation | 0 | Where a fall goes, and what the output follows, smoothed, while nothing runs. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Out** (`out`) | modulation | bipolar | The level. |
| **Rising** (`rising`) | gate | unipolar | High during a rise and while the level holds the top. |
| **End** (`end`) | gate | unipolar | One short pulse when a fall reaches its target. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Rise** (`rise`) | 0.0005 to 10 s, logarithmic | 0.01 s | Time to rise to 1 from where the level is. |
| **Fall** (`fall`) | 0.0005 to 10 s, logarithmic | 0.2 s | Time to fall from 1 to the input; while nothing runs, the time the output takes to fall by 1. |
| **Rise note** (`rise_note`) | 4 bars, 4 bars dotted, 4 bars triplet, 2 bars, 2 bars dotted, 2 bars triplet, 1 bar, 1 bar dotted, 1 bar triplet, 1/2, 1/2 dotted, 1/2 triplet, 1/4, 1/4 dotted, 1/4 triplet, 1/8, 1/8 dotted, 1/8 triplet, 1/16, 1/16 dotted, 1/16 triplet, 1/32, 1/32 dotted, or 1/32 triplet | 1/16 | The rise time as a note at the tempo. |
| **Fall note** (`fall_note`) | 4 bars, 4 bars dotted, 4 bars triplet, 2 bars, 2 bars dotted, 2 bars triplet, 1 bar, 1 bar dotted, 1 bar triplet, 1/2, 1/2 dotted, 1/2 triplet, 1/4, 1/4 dotted, 1/4 triplet, 1/8, 1/8 dotted, 1/8 triplet, 1/16, 1/16 dotted, 1/16 triplet, 1/32, 1/32 dotted, or 1/32 triplet | 1/4 | The fall time as a note at the tempo. |
| **Time mode** (`time_mode`) | Seconds or Notes | Seconds | Whether the rise and fall are set in seconds or as notes at the tempo. |
| **Curve** (`curve`) | -1 to 1 | 0 | Bends the rise and the fall. 0 is straight, above 0 starts fast with a slow tail, below 0 starts slow. |
| **After** (`after`) | Fall or Hold | Fall | What follows the top: Fall goes back to the input; Hold stays at 1 while Hold is chosen. |
| **Loop** (`loop`) | Off or On | Off | Starts a new rise whenever nothing runs, so the level cycles between the input and 1. An assignment on Rise and Fall makes each cycle a different length. |

## Panel

17 by 12 grid units.

- Shape preview: **Shape** (`out`) (read-only)
- Select: **Time mode** (`time_mode`)
- Select: **After** (`after`)
- Toggle: **Loop** (`loop`)
- Number: **Rise** (`rise`)
- Number: **Fall** (`fall`)
- Select: **Rise note** (`rise_note`)
- Select: **Fall note** (`fall_note`)
- Number: **Curve** (`curve`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use the Function generator for a rise and a fall you start with a trigger, such as a pluck on a filter or a swell on a volume. It rises to 1, then falls back to whatever its input sits at, so a fall can end on a level that another module sets. A held trigger holds the top; Hold keeps the top for as long as Hold is chosen, and a new trigger does not bring it down.

Turn Loop on and it starts a new rise each time a fall ends: an LFO whose rise and fall you set apart, such as a slow rise and a fast fall. In Notes the two times follow the tempo. While nothing runs, the output slides toward its input at one unit per rise or fall time, so it also smooths a jumpy control. A trigger during a fall starts the rise from where the level is, so it never jumps. See [Envelopes](../learn/envelopes.md) for the curve.

## Example patch

A clock plays a short pluck on a saw: each trigger rises in 5 ms and falls in 300 ms.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Function generator"),
    modules: [
        PatchModule(id: 1, kind: "core.clock.transport@1"),
        PatchModule(id: 2, kind: "core.clock.clock@2"),
        PatchModule(id: 3, kind: "core.mod.function-generator@1", params: {"rise": 0.005, "fall": 0.3, "curve": 0.5}),
        PatchModule(id: 4, kind: "core.osc.oscillator@1", label: Some("Saw"), params: {"shape": "Saw"}),
        PatchModule(id: 5, kind: "core.level.amplifier@1", params: {"gain": 0.5}),
        PatchModule(id: 6, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (2, "trigger"), to: (3, "trigger")),
        PatchCable(from: (4, "out"), to: (5, "in")),
        PatchCable(from: (3, "out"), to: (5, "level")),
        PatchCable(from: (5, "out"), to: (6, "in")),
    ],
)
```

## See also

- [Envelope](core.mod.envelope.md)
- [Modulation sources specification](../design/modulation-sources.md#function-generator-mt-env-03)
