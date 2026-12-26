# Mid/Side Split

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Turns a stereo cable into its mid part, what both sides share, and its side part, how they differ.

| | |
|---|---|
| ID | `core.mix.mid-side-split` |
| Version | 1 |
| Family | Level and routing |
| Category | Mix |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **In** (`in`) | audio, stereo | 0 | The stereo signal to split. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Mid** (`mid`) | audio | bipolar | Half the sum of the sides: the same mean a stereo cable downmixes to. |
| **Side** (`side`) | audio | bipolar | Half the difference of the sides, left minus right. |

## Parameters

None.

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use it to work on what the two sides of a stereo sound share, the mid, apart from how they differ, the side. Process either part with any module, then put them back together with [Mid/Side Join](core.mix.mid-side-join.md). The mid is the same mean a stereo cable downmixes to, so the mid of a mono sound is the sound itself and its side is 0.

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

- [Mid/Side Join](core.mix.mid-side-join.md)
- [Width](core.mix.width.md)
- [Stereo cables](../learn/stereo-cables.md)
