# Width

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Makes a stereo sound narrower or wider, keeping what both sides share where it is. A mono cable passes unchanged.

| | |
|---|---|
| ID | `core.mix.width` |
| Version | 1 |
| Family | Level and routing |
| Category | Mix |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **In** (`in`) | audio, stereo | 0 | The stereo signal. A mono cable has no side part, so it passes unchanged. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Out** (`out`) | audio, stereo | bipolar | The narrowed or widened signal. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Width** (`width`) | 0 to 2 (shown as 0% to 200%) | 100% | How much of the difference between the sides is kept: 0% is mono, 100% as it came in, 200% twice as wide. |

## Panel

3 by 3 grid units.

- Knob: **Width** (`width`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use it to make a stereo sound narrower or wider. At 100% the sound passes as it came in, at 0% it is mono, and above 100% the difference between the sides grows. What both sides share, such as a centred lead, stays where it is.

A mono cable has no difference between its sides, so Width passes it unchanged at any setting. Widening has no loudness correction: a very wide setting on a sound with a large side part can get louder.

## Example patch

Two slightly detuned saws joined into a stereo pair, then widened.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Wider Saws"),
    modules: [
        PatchModule(id: 1, kind: "core.osc.oscillator@1", label: Some("Saw"), params: {"shape": "Saw"}),
        PatchModule(id: 2, kind: "core.osc.oscillator@1", label: Some("Saw"), params: {"shape": "Saw", "tune": 0.1}),
        PatchModule(id: 3, kind: "core.mix.stereo-join@1"),
        PatchModule(id: 4, kind: "core.mix.width@1", params: {"width": 1.5}),
        PatchModule(id: 5, kind: "core.level.amplifier@1", params: {"gain": 0.25}),
        PatchModule(id: 6, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "out"), to: (3, "left")),
        PatchCable(from: (2, "out"), to: (3, "right")),
        PatchCable(from: (3, "out"), to: (4, "in")),
        PatchCable(from: (4, "out"), to: (5, "in")),
        PatchCable(from: (5, "out"), to: (6, "in")),
    ],
)
```

## See also

- [Mid/Side Split](core.mix.mid-side-split.md)
- [Pan](core.mix.pan.md)
- [Stereo cables](../learn/stereo-cables.md)
