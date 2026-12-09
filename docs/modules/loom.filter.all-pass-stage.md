# All-Pass Stage

<!-- Generated from the module's descriptor by `loom modules --markdown`. Edit the descriptor, not this part. -->

Passes every frequency at the same level and shifts their phase around a chosen frequency, which pitch can move. Chain several and mix with the dry signal for a phaser.

| | |
|---|---|
| ID | `loom.filter.all-pass-stage` |
| Version | 1 |
| Family | Filters and effects |
| Category | Filter |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **In** (`in`) | audio | 0 | The audio to shift in phase. |
| **Frequency** (`frequency`) | pitch | 0 | Moves the frequency as pitch: each +0.1 raises it one octave. An LFO here sweeps a phaser. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Out** (`out`) | audio | bipolar | The input at the same level, with its phase shifted. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Order** (`order`) | First or Second | First | First turns the phase up to half a cycle, Second up to a whole cycle. |
| **Frequency** (`frequency`) | 20 to 20000 Hz, logarithmic | 1000 Hz | Where the phase shift is half its total: 90 degrees in First, 180 in Second. |
| **Resonance** (`resonance`) | 0 to 1 | 0.2 | Narrows the range of frequencies over which the phase turns. |

## Panel

7 by 5 grid units.

- Select: **Order** (`order`)
- Knob: **Frequency** (`frequency`)
- Knob: **Resonance** (`resonance`)

<!-- Hand-written notes go below this line. `loom modules --markdown` keeps them. -->

## When to use it

The All-Pass Stage passes every frequency at the same level and shifts their timing: low frequencies pass first, high ones later, with the change centred on a frequency you choose, which pitch can move. On its own you hear little. Its use is in combination.

Mix a chain of stages with the dry signal and the shifted copy cancels the dry one where the two are opposite in phase: a phaser's notches. Each first-order stage adds 90 degrees at Frequency; each second-order stage adds 180, and Resonance makes that turn sharper, so its notch is narrower. Several stages in series disperse a click into a chirp.

The frequency input adds pitch at 0.1 per octave.

## Example patch

A four-stage phaser: a saw through four first-order stages, all swept by one slow LFO, then mixed with the dry saw by an Add. Four stages give two notches.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Four-Stage Phaser"),
    modules: [
        PatchModule(id: 1, kind: "loom.io.midi-note@1"),
        PatchModule(id: 2, kind: "loom.osc.saw@1"),
        PatchModule(id: 3, kind: "loom.filter.all-pass-stage@1", params: {"frequency": 400}),
        PatchModule(id: 4, kind: "loom.filter.all-pass-stage@1", params: {"frequency": 400}),
        PatchModule(id: 5, kind: "loom.filter.all-pass-stage@1", params: {"frequency": 400}),
        PatchModule(id: 6, kind: "loom.filter.all-pass-stage@1", params: {"frequency": 400}),
        PatchModule(id: 7, kind: "loom.mod.lfo@1", params: {"rate": 0.3}),
        PatchModule(id: 8, kind: "loom.level.factor-offset@1", params: {"factor": 0.15}),
        PatchModule(id: 9, kind: "loom.math.add@1"),
        PatchModule(id: 10, kind: "loom.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "pitch"), to: (2, "pitch")),
        PatchCable(from: (2, "out"), to: (3, "in")),
        PatchCable(from: (3, "out"), to: (4, "in")),
        PatchCable(from: (4, "out"), to: (5, "in")),
        PatchCable(from: (5, "out"), to: (6, "in")),
        PatchCable(from: (7, "out"), to: (8, "in")),
        PatchCable(from: (8, "out"), to: (3, "frequency")),
        PatchCable(from: (8, "out"), to: (4, "frequency")),
        PatchCable(from: (8, "out"), to: (5, "frequency")),
        PatchCable(from: (8, "out"), to: (6, "frequency")),
        PatchCable(from: (2, "out"), to: (9, "a")),
        PatchCable(from: (6, "out"), to: (9, "b")),
        PatchCable(from: (9, "out"), to: (10, "in")),
    ],
)
```

## See also

- [Slope Filter](loom.filter.slope.md)
- [All-Pass Delay](loom.filter.all-pass.md)
- [Phase and cycles](../learn/phase-and-cycles.md)
