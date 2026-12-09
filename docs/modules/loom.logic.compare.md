# Compare

<!-- Generated from the module's descriptor by `loom modules --markdown`. Edit the descriptor, not this part. -->

Compares signals A and B: a gate while A is above, below, equal to, or near B, or one short pulse when A crosses B, with hysteresis to stop chatter.

| | |
|---|---|
| ID | `loom.logic.compare` |
| Version | 1 |
| Family | Logic and math |
| Category | Logic |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **A** (`a`) | modulation | 0 | The signal to test. |
| **B** (`b`) | modulation | 0 | The threshold A is compared with, or the window's centre. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Gate** (`gate`) | gate | unipolar | High while the test is true; in Rises and Falls it gives one short pulse instead, when A crosses B. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Mode** (`mode`) | Above, Below, Equal, Window, Rises, or Falls | Above | Above, Below, Equal, or Window give a gate while the test is true; Rises and Falls give one short pulse when A crosses B. |
| **Hysteresis** (`hysteresis`) | 0 to 1 | 0 | A dead band against chatter: once a test is true, A must move this far back past its edge to end it, so Rises and Falls give one pulse per crossing. |
| **Width** (`width`) | 0 to 10. Control ranges 0 to 0.1, 0 to 1, 0 to 10 (default 0 to 1) | 0.1 | How far A may be from B and still be inside the window: the half-width, so the window is B plus or minus this. |

## Panel

14 by 3 grid units.

- Select: **Mode** (`mode`)
- Knob: **Hysteresis** (`hysteresis`)
- Knob: **Width** (`width`)

<!-- Hand-written notes go below this line. `loom modules --markdown` keeps them. -->

## When to use it

Use Compare to turn a changing signal into a gate. Leave B unconnected to compare with 0.

- **Above** and **Below** are high while A is above B, or below it.
- **Equal** is high while A and B are the same value, within 0.00001, so a step that a Counter makes and the same value typed into a knob still match.
- **Window** is high while A is within Width of B: B is the centre, and the window reaches Width to each side. Width's range switch picks a fine window (0 to 0.1), a normal one (0 to 1), or a wide one (0 to 10).
- **Rises** gives one short pulse when A crosses above B, and **Falls** one when A crosses below B. Use them to start an envelope at a crossing, not for as long as the signal stays past B.

Hysteresis adds a small dead band, so a noisy signal near the threshold does not flicker the gate on and off. In Rises and Falls it means one pulse for each crossing, however noisy the signal.

## Example patch

Triggers an envelope whenever an LFO rises above a fixed threshold.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "LFO Comparator"),
    modules: [
        PatchModule(id: 1, kind: "loom.mod.lfo@1", params: {"rate": 2}),
        PatchModule(id: 2, kind: "loom.math.constant@1", params: {"value": 0.5}),
        PatchModule(id: 3, kind: "loom.logic.compare@1", params: {"mode": 0, "hysteresis": 0.05}),
        PatchModule(id: 4, kind: "loom.mod.envelope@1"),
        PatchModule(id: 5, kind: "loom.osc.noise@1"),
        PatchModule(id: 6, kind: "loom.level.amplifier@1"),
        PatchModule(id: 7, kind: "loom.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "out"), to: (3, "a")),
        PatchCable(from: (2, "out"), to: (3, "b")),
        PatchCable(from: (3, "gate"), to: (4, "gate")),
        PatchCable(from: (5, "out"), to: (6, "in")),
        PatchCable(from: (4, "out"), to: (6, "level")),
        PatchCable(from: (6, "out"), to: (7, "in")),
    ],
)
```

## See also

- [Triggers and gates](../learn/triggers-and-gates.md)
- [Logic](loom.logic.logic.md)
