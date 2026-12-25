# Slew

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Limits how fast a signal can rise and fall. Times are per 1.0 of change: the same speed on any signal; a larger jump takes longer.

| | |
|---|---|
| ID | `core.level.slew` |
| Version | 1 |
| Family | Level and routing |
| Category | Level |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **In** (`in`) | modulation | 0 | The signal to slow down. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Out** (`out`) | modulation | bipolar | The input, moving toward it at a limited speed. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Rise** (`rise`) | 0.0005 to 10 s, logarithmic | 0.05 s | The time to go up by 1.0. |
| **Fall** (`fall`) | 0.0005 to 10 s, logarithmic | 0.05 s | The time to go down by 1.0. |

## Panel

11 by 8 grid units.

- Time trace face
- Number: **Rise** (`rise`)
- Number: **Fall** (`fall`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use Slew to slow down changes. On a pitch it makes a glide between notes. On a stepped control it smooths the steps, and on a gate it softens the edges.

Rise and Fall are the times to move up or down by 1.0. That is the same speed on any signal, so a larger jump takes longer: on a pitch, a glide of one octave (0.1) takes a tenth of the time. Set them apart for a slow rise and a fast fall, or the other way round.

## Example patch

Adds pitch glide between incoming MIDI notes. At rise and fall 1.0, an octave glides in 100 ms.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Portamento"),
    modules: [
        PatchModule(id: 1, kind: "core.io.midi-note@1"),
        PatchModule(id: 2, kind: "core.level.slew@1", params: {"rise": 1.0, "fall": 1.0}),
        PatchModule(id: 3, kind: "core.osc.oscillator@1", label: Some("Triangle"), params: {"shape": "Triangle"}),
        PatchModule(id: 4, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "pitch"), to: (2, "in")),
        PatchCable(from: (2, "out"), to: (3, "pitch")),
        PatchCable(from: (3, "out"), to: (4, "in")),
    ],
)
```

## See also

- [Pitch at 0.1 per octave](../learn/pitch.md)
- [Gentle Filter](core.filter.gentle.md)
