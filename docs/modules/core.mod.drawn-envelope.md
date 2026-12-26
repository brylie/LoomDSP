# Drawn Envelope

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

An envelope you draw, segment by segment, that a gate plays over a set length, holding at a point or looping between two while the gate is high.

| | |
|---|---|
| ID | `core.mod.drawn-envelope` |
| Version | 1 |
| Family | Modulation |
| Category | Modulation source |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **Gate** (`gate`) | gate | 0 | Going high starts the curve from the present level; going low moves on past the hold point or the loop. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Out** (`out`) | modulation | bipolar | The curve's level, from 0 to 1 as drawn. |
| **End** (`end`) | gate | unipolar | One short pulse when the reading reaches the end of the curve. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Length** (`length`) | 0.001 to 60 s, logarithmic | 1 s | The time the whole curve takes, from its first point to its last. |
| **Length note** (`length_note`) | 4 bars, 4 bars dotted, 4 bars triplet, 2 bars, 2 bars dotted, 2 bars triplet, 1 bar, 1 bar dotted, 1 bar triplet, 1/2, 1/2 dotted, 1/2 triplet, 1/4, 1/4 dotted, 1/4 triplet, 1/8, 1/8 dotted, 1/8 triplet, 1/16, 1/16 dotted, 1/16 triplet, 1/32, 1/32 dotted, or 1/32 triplet | 1 bar | The time the whole curve takes, as a note at the tempo. |
| **Time mode** (`time_mode`) | Seconds or Notes | Seconds | Whether the length is set in seconds or as a note at the tempo. |

## Panel

15 by 10 grid units.

- Curve: the points of **Shape** (`shape`), read as time and level
- Two-way box: **Time mode** (`time_mode`)
- Number: **Length** (`length`)
- Select: **Length note** (`length_note`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use the Segment envelope when an envelope's shape matters more than its four stages: a pluck with a second bump, a swell that dips before it opens, or any shape you draw. The curve's time runs over Length, in seconds or as a note at the tempo, so the shape stays put while the length is modulated or synced.

A gate starts the curve. Put the `hold` marker on a point and the envelope stops there while the gate is high, then plays the rest of the curve when the gate falls, as a sustain and release do. Put `loop_start` and `loop_end` on two points instead and it cycles between them while the gate is high; a loop wins over a hold. With no marker, one gate plays the whole curve once. A new gate, or a release before the hold point, starts from where the level is, so it never clicks. End fires one pulse when the curve reaches its last point, which can start another envelope or step a counter.

A new module holds a familiar shape: a rise to 1, a fall to 0.6 where it holds, and a fall to 0. Draw your own on the tile: click an empty place to add a point, drag a point to move it, and drag a line up or down to bend it. Right-click a point to move a marker to it, or to turn it **Smooth**. The two ends are pinned at 0, so the envelope always starts and ends in silence. To move them, right-click one and pick **Unpin ends**. See [Envelopes](../learn/envelopes.md) for envelopes in general.

## Example patch

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Segment envelope"),
    modules: [
        PatchModule(id: 1, kind: "core.clock.transport@1"),
        PatchModule(id: 2, kind: "core.clock.clock@2", params: {"width": 0.3}),
        PatchModule(id: 3, kind: "core.mod.drawn-envelope@1", params: {"length": 0.8}),
        PatchModule(id: 4, kind: "core.osc.oscillator@1", label: Some("Saw"), params: {"shape": "Saw"}),
        PatchModule(id: 5, kind: "core.level.amplifier@1", params: {"gain": 0.5}),
        PatchModule(id: 6, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (2, "gate"), to: (3, "gate")),
        PatchCable(from: (4, "out"), to: (5, "in")),
        PatchCable(from: (3, "out"), to: (5, "level")),
        PatchCable(from: (5, "out"), to: (6, "in")),
    ],
)
```
