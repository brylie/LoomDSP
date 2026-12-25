# 1-Sample Delay

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Delays the input by one sample. Marks where a feedback loop is broken.

| | |
|---|---|
| ID | `core.route.one-sample-delay` |
| Version | 1 |
| Family | Level and routing |
| Category | Route |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **In** (`in`) | audio | 0 | The signal to delay. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Out** (`out`) | audio | bipolar | The input, one sample later. |

## Parameters

None.

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use 1-Sample Delay to choose where a feedback loop is broken. Every loop needs at least one sample of delay; without one, Kudelma adds it for you. Placing this module yourself decides exactly where it goes.

## Example patch

Feedback FM oscillator loop broken by a 1-sample delay.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Feedback Loop"),
    modules: [
        PatchModule(id: 1, kind: "core.osc.oscillator@1", label: Some("Sine")),
        PatchModule(id: 2, kind: "core.level.depth-offset@1", params: {"depth": 0.15}),
        PatchModule(id: 3, kind: "core.route.one-sample-delay@1"),
        PatchModule(id: 4, kind: "core.math.add@1"),
        PatchModule(id: 5, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "out"), to: (2, "in")),
        PatchCable(from: (2, "out"), to: (3, "in")),
        PatchCable(from: (3, "out"), to: (4, "b")),
        PatchCable(from: (4, "out"), to: (1, "pitch")),
        PatchCable(from: (1, "out"), to: (5, "in")),
    ],
)
```

## See also

- [Feedback loops and the unit delay](../learn/feedback-loops.md)
- [Why feedback FM turns to noise](../learn/feedback-fm.md)
- [FM feedback patch](../../patch-library/patches/fm-feedback-delay1.ron)
