# XY Pad

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

A point on a square: its X and Y, and four corner levels that blend at a steady loudness.

| | |
|---|---|
| ID | `core.control.xy-pad` |
| Version | 1 |
| Family | Interface |
| Category | Control |

## Inputs

None.

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **X** (`x`) | modulation | unipolar | The point's place from left to right, from 0 to 1. |
| **Y** (`y`) | modulation | unipolar | The point's place from bottom to top, from 0 to 1. |
| **Top left** (`top_left`) | modulation | unipolar | Loudest with the point in the top left corner. The four corners always blend to the same power. |
| **Top right** (`top_right`) | modulation | unipolar | Loudest with the point in the top right corner. The four corners always blend to the same power. |
| **Bottom left** (`bottom_left`) | modulation | unipolar | Loudest with the point in the bottom left corner. The four corners always blend to the same power. |
| **Bottom right** (`bottom_right`) | modulation | unipolar | Loudest with the point in the bottom right corner. The four corners always blend to the same power. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **X** (`x`) | 0 to 1 | 0.5 | The point's place from left to right. |
| **Y** (`y`) | 0 to 1 | 0.5 | The point's place from bottom to top. |

## Panel

10 by 10 grid units.

- XY pad: **X** (`x`), **Y** (`y`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use the XY Pad when one hand should move two things at once. Drag the point: X follows it from left to right, and Y from bottom to top.

It can also blend four sounds, one for each corner. The nearer the point is to a corner, the louder that corner's sound.

**Try this:** in the example patch, drag the point slowly round the edge. The sound goes from one oscillator to the next. In the middle you hear all four.

## Example patch

Four oscillators, one in each corner. Drag the point to blend them.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Four Corner Blend"),
    modules: [
        PatchModule(id: 1, kind: "core.control.xy-pad@1"),
        PatchModule(id: 2, kind: "core.osc.oscillator@1", label: Some("Saw"), params: {"shape": "Saw"}),
        PatchModule(id: 3, kind: "core.osc.oscillator@1", label: Some("Sine")),
        PatchModule(id: 4, kind: "core.osc.oscillator@1", label: Some("Pulse"), params: {"shape": "Pulse"}),
        PatchModule(id: 5, kind: "core.osc.oscillator@1", label: Some("Triangle"), params: {"shape": "Triangle"}),
        PatchModule(id: 6, kind: "core.level.amplifier@1"),
        PatchModule(id: 7, kind: "core.level.amplifier@1"),
        PatchModule(id: 8, kind: "core.level.amplifier@1"),
        PatchModule(id: 9, kind: "core.level.amplifier@1"),
        PatchModule(id: 10, kind: "core.mix.mixer@1", params: {"level1": 0.25, "level2": 0.25, "level3": 0.25, "level4": 0.25}),
        PatchModule(id: 11, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (2, "out"), to: (6, "in")),
        PatchCable(from: (3, "out"), to: (7, "in")),
        PatchCable(from: (4, "out"), to: (8, "in")),
        PatchCable(from: (5, "out"), to: (9, "in")),
        PatchCable(from: (1, "top_left"), to: (6, "level")),
        PatchCable(from: (1, "top_right"), to: (7, "level")),
        PatchCable(from: (1, "bottom_left"), to: (8, "level")),
        PatchCable(from: (1, "bottom_right"), to: (9, "level")),
        PatchCable(from: (6, "out"), to: (10, "in1")),
        PatchCable(from: (7, "out"), to: (10, "in2")),
        PatchCable(from: (8, "out"), to: (10, "in3")),
        PatchCable(from: (9, "out"), to: (10, "in4")),
        PatchCable(from: (10, "out"), to: (11, "in")),
    ],
)
```

## Why it works this way

- **The blend stays equally loud.** In the middle each corner is at 0.5 and not 0.25, because four different sounds together do not get four times as loud. Four copies of the same sound do add up, and get louder in the middle.
- **In a corner you hear only that corner.** The other three are at 0.
- **Fast drags do not click.** Both directions take 5 ms to follow the point.

The [design](../design/note-effects.md#xy-pad-mt-ui-03) has every rule.

## See also

- [Macro](core.control.macro.md), for one knob that moves many things
- [Crossfade](core.mix.crossfade.md), to blend two sounds
- [Mixer](core.mix.mixer.md)
