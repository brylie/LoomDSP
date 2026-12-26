# Mid/Side Join

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Makes a stereo cable from a mid part and a side part: left is mid plus side, right is mid minus side.

| | |
|---|---|
| ID | `core.mix.mid-side-join` |
| Version | 1 |
| Family | Level and routing |
| Category | Mix |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **Mid** (`mid`) | audio | 0 | What both sides share, as Mid/Side Split gives it. |
| **Side** (`side`) | audio | 0 | How the sides differ, as Mid/Side Split gives it. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Out** (`out`) | audio, stereo | bipolar | The stereo signal: mid plus side on the left, mid minus side on the right. |

## Parameters

None.

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use it after [Mid/Side Split](core.mix.mid-side-split.md), to turn a mid and a side part back into left and right. Split then Join gives the stereo cable back. A mid alone, with nothing on **Side**, gives the same signal on both sides.

## Example patch

A stereo pair whose side part is turned down, which narrows it, then joined again.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Quieter Sides"),
    modules: [
        PatchModule(id: 1, kind: "core.osc.oscillator@1", label: Some("Saw"), params: {"shape": "Saw"}),
        PatchModule(id: 2, kind: "core.osc.oscillator@1", label: Some("Saw"), params: {"shape": "Saw", "tune": 0.1}),
        PatchModule(id: 3, kind: "core.mix.stereo-join@1"),
        PatchModule(id: 4, kind: "core.mix.mid-side-split@1"),
        PatchModule(id: 5, kind: "core.level.amplifier@1", params: {"gain": 0.5}),
        PatchModule(id: 6, kind: "core.mix.mid-side-join@1"),
        PatchModule(id: 7, kind: "core.level.amplifier@1", params: {"gain": 0.25}),
        PatchModule(id: 8, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "out"), to: (3, "left")),
        PatchCable(from: (2, "out"), to: (3, "right")),
        PatchCable(from: (3, "out"), to: (4, "in")),
        PatchCable(from: (4, "mid"), to: (6, "mid")),
        PatchCable(from: (4, "side"), to: (5, "in")),
        PatchCable(from: (5, "out"), to: (6, "side")),
        PatchCable(from: (6, "out"), to: (7, "in")),
        PatchCable(from: (7, "out"), to: (8, "in")),
    ],
)
```

## See also

- [Mid/Side Split](core.mix.mid-side-split.md)
- [Width](core.mix.width.md)
- [Stereo cables](../learn/stereo-cables.md)
