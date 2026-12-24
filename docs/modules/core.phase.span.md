# Span Phase

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

A phase that runs once across a number of bars, counted from bar 1, so it has the same value at the same place in the song after any stop, jump, or reset.

| | |
|---|---|
| ID | `core.phase.span` |
| Version | 1 |
| Family | Time and rhythm |
| Category | Phase |

## Inputs

None.

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Phase** (`phase`) | phase | unipolar | From 0 at the start of each span to 1 at its end. |
| **Trigger** (`trigger`) | gate | unipolar | Fires at the start of each span while the transport runs. |
| **Bar number** (`bar_number`) | phase | unipolar | The bar inside the span as a count: 0 in the first, then up by 1 / Bars for each. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Bars** (`bars`) | 1 to 64, whole numbers | 4 | How many bars one cycle covers. |

## Panel

13 by 7 grid units.

- Phase ring face
- Number: **Bars** (`bars`)
- Light: **Fired** (`fired`): Flashes at the start of each span.

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use Span Phase for anything that should take a number of bars: a filter sweep over 8 bars, a pattern that changes every 4. Its phase is counted from bar 1, so it has the same value at the same place in the song after any stop, jump, or reset.

Trigger fires at the start of each span, and Bar number says which bar of the span plays now, as a count Step Select can read.

## Example patch

A noise hit at the start of every four bars.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Every Four Bars"),
    modules: [
        PatchModule(id: 1, kind: "core.clock.transport@1"),
        PatchModule(id: 2, kind: "core.phase.span@1", params: {"bars": 4}),
        PatchModule(id: 3, kind: "core.mod.envelope@1", params: {"mode": "AD", "attack": 0.001, "decay": 0.08}),
        PatchModule(id: 4, kind: "core.osc.noise@1"),
        PatchModule(id: 5, kind: "core.level.amplifier@1", params: {"gain": 0.3}),
        PatchModule(id: 6, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (2, "trigger"), to: (3, "gate")),
        PatchCable(from: (4, "out"), to: (5, "in")),
        PatchCable(from: (3, "out"), to: (5, "level")),
        PatchCable(from: (5, "out"), to: (6, "in")),
    ],
)
```

## See also

- [Phase and cycles](../learn/phase-and-cycles.md)
- [Clock](core.clock.clock.md)
