# Phase Ratio

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Scales a phase: runs it at a ratio of its speed, multiply / divide, locked to the input. With no cable it follows the bar.

| | |
|---|---|
| ID | `core.phase.ratio` |
| Version | 1 |
| Family | Time and rhythm |
| Category | Phase |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **Phase** (`phase`) | phase | bar phase | The phase to scale. With no cable it follows the bar, and Divide counts bars. |
| **Reset** (`reset`) | gate | transport reset | A rising edge starts counting the input's wraps again from zero. With no cable, the transport's return to bar 1 resets it. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Phase** (`phase`) | phase | unipolar | The scaled phase, from 0 to 1. |
| **Trigger** (`trigger`) | gate | unipolar | Fires at the start of each cycle of the scaled phase. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Multiply** (`multiply`) | 1 to 16, whole numbers | 1 | How many times faster the output runs. |
| **Divide** (`divide`) | 1 to 16, whole numbers | 1 | How many times slower the output runs: it wraps once every this many input wraps. |

## Panel

11 by 9 grid units.

- Phase ring face, with handles on **Multiply** (`multiply`)
- Number: **Multiply** (`multiply`)
- Number: **Divide** (`divide`)
- Light: **Fired** (`fired`): Flashes each time the trigger fires.

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use Phase Ratio to make a phase that runs faster or slower than another but stays locked to it. Multiply runs it faster, for example to play notes that are octaves above. Divide runs it slower, for example to get a phase that wraps once every four bars. Divide counts the input's wraps from the first cycle or the last reset. With no cable it follows the bar and counts bars.

**Trigger** fires at the start of each cycle of the phase it makes. So this module multiplies a clock: with no cable and **Multiply** at 8, it gives eight even triggers in each bar.

Reset starts counting wraps again.

## Example patch

Generates a sub-octave phase ramp by dividing the master phase by 2.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Sub Octave Phase"),
    modules: [
        PatchModule(id: 1, kind: "core.phase.generator@1"),
        PatchModule(id: 2, kind: "core.phase.ratio@1", params: {"multiply": 1, "divide": 2}),
        PatchModule(id: 3, kind: "core.osc.oscillator@1", label: Some("Saw"), params: {"shape": "Saw"}),
        PatchModule(id: 4, kind: "core.osc.oscillator@1", label: Some("Pulse"), params: {"shape": "Pulse", "width": 0.5}),
        PatchModule(id: 5, kind: "core.mix.crossfade@1", params: {"mix": 0.3}),
        PatchModule(id: 6, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "phase"), to: (2, "phase")),
        PatchCable(from: (1, "phase"), to: (3, "phase")),
        PatchCable(from: (2, "phase"), to: (4, "phase")),
        PatchCable(from: (3, "out"), to: (5, "a")),
        PatchCable(from: (4, "out"), to: (5, "b")),
        PatchCable(from: (5, "out"), to: (6, "in")),
    ],
)
```

## See also

- [Phase and cycles](../learn/phase-and-cycles.md)
- [Phase Generator](core.phase.generator.md)
- [Reading a module face](../learn/reading-a-module-face.md)
