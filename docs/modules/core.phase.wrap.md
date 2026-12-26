# Phase Wrap and Fold

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Brings any signal into the phase range, 0 to 1. Wrap goes round the edge; fold turns back at the edges.

| | |
|---|---|
| ID | `core.phase.wrap` |
| Version | 1 |
| Family | Time and rhythm |
| Category | Phase |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **In** (`in`) | modulation | 0 | The signal to bring into the phase range. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Out** (`out`) | phase | unipolar | A phase from 0 to 1. |
| **Trigger** (`trigger`) | gate | unipolar | Fires each time the input passes a whole number, which is where Wrap jumps and Fold turns back. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Mode** (`mode`) | Wrap or Fold | Wrap | Wrap goes round the edge. Fold turns back at the edges. |

## Panel

11 by 8 grid units.

- Number line face
- Two-way box: **Mode** (`mode`)
- Light: **Fired** (`fired`): Flashes each time the trigger fires.

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use Phase Wrap and Fold to bring any signal into the phase range, 0 to 1, so it can drive a wave shaper.

Wrap goes round the edge, like a clock. Fold turns back at 0 and 1, which on an oscillator makes new harmonics as the signal grows.

**Trigger** fires each time the input passes a whole number, up or down: where Wrap jumps, and where Fold turns back.

## Example patch

Folds an amplified sine wave to generate wavefolded distortion harmonics.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Wavefolder"),
    modules: [
        PatchModule(id: 1, kind: "core.osc.oscillator@1", label: Some("Sine")),
        PatchModule(id: 2, kind: "core.level.amplifier@1", params: {"gain": 2}),
        PatchModule(id: 3, kind: "core.phase.wrap@1", params: {"mode": "Fold"}),
        PatchModule(id: 4, kind: "core.osc.oscillator@1", label: Some("Sine")),
        PatchModule(id: 5, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "out"), to: (2, "in")),
        PatchCable(from: (2, "out"), to: (3, "in")),
        PatchCable(from: (3, "out"), to: (4, "phase")),
        PatchCable(from: (4, "out"), to: (5, "in")),
    ],
)
```

## See also

- [Phase and cycles](../learn/phase-and-cycles.md)
- [Why feedback FM turns to noise](../learn/feedback-fm.md)
- [Reading a module face](../learn/reading-a-module-face.md)
