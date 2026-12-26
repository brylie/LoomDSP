# XY Scope

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Shows one signal against another. Passes both inputs through unchanged.

| | |
|---|---|
| ID | `core.display.xy` |
| Version | 1 |
| Family | Interface |
| Category | Display |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **X** (`x`) | audio | 0 | The signal that moves the trace left and right. |
| **Y** (`y`) | audio | 0 | The signal that moves the trace up and down. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **X** (`x`) | audio | bipolar | The X input, unchanged. |
| **Y** (`y`) | audio | bipolar | The Y input, unchanged. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Range** (`range`) | ±0.1, ±1, or ±10 | ±1 | The value at each edge of the frame. A point beyond it stays at the edge. |
| **Window** (`window`) | 0.001 to 0.1 s, logarithmic | 0.02 s | How much history the trace shows. |
| **Rotate** (`rotate`) | Off or On | Off | Turns the trace by 45 degrees, so a mono signal is a vertical line. |

## Panel

11 by 11 grid units.

- XY scope: **X** (`x`) across, **Y** (`y`) up
- Select: **Range** (`range`)
- Knob: **Window** (`window`)
- Toggle: **Rotate** (`rotate`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use the XY Scope to see how two signals move together. X moves the light left and right, and Y moves it up and down. Older parts fade, so the newest is the brightest.

**Try this:** patch a stereo sound into X and leave Y empty. The left side moves the light across, and the right side moves it up. A thin line means that the two sides are almost the same. A wide cloud means a wide sound.

## Example patch

Draws a circle from an LFO's two outputs, a quarter of a cycle apart.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "XY Circle"),
    modules: [
        PatchModule(id: 1, kind: "core.mod.lfo@1", params: {"rate": 50.0}),
        PatchModule(id: 2, kind: "core.display.xy@1"),
    ],
    cables: [
        PatchCable(from: (1, "out"), to: (2, "x")),
        PatchCable(from: (1, "out90"), to: (2, "y")),
    ],
)
```

## Why it works this way

- **Two equal signals draw a diagonal line.** They go right and up by the same amount.
- **Rotate turns that line upright.** A mono sound is then a vertical line, and everything beside it is what makes the sound wide.
- **A flat line across, with Rotate on, is a warning.** The two sides are opposites, and they cancel when the sound is played in mono.
- **A point outside Range stays at the edge.** If the picture is pressed against the frame, pick a larger Range.
- **Both signals pass through unchanged,** so the scope can stay in the middle of a chain.

[Reading an XY scope](../learn/reading-an-xy-scope.md) shows more shapes and what they mean.

## See also

- [Scope](core.display.scope.md), to see a wave over time
- [Stereo cables](../learn/stereo-cables.md)
