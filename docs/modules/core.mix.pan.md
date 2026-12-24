# Pan

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Places a sound between left and right, keeping its loudness. A stereo cable is balanced instead.

| | |
|---|---|
| ID | `core.mix.pan` |
| Version | 1 |
| Family | Level and routing |
| Category | Mix |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **In** (`in`) | audio, stereo | 0 | The signal to place, mono or stereo. A mono cable is panned and a stereo cable is balanced. |
| **Pan** (`pan`) | modulation | 0 | Added to the Pan knob: -1 is a full turn left and 1 a full turn right. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Out** (`out`) | audio, stereo | bipolar | The placed signal, on a stereo cable. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Pan** (`pan`) | -1 to 1 (shown as L 100% to R 100%) | Centre | Where the sound sits between left and right. Pan for a mono cable, balance for a stereo cable. |

## Panel

3 by 3 grid units.

- Knob: **Pan** (`pan`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use it to place a mono sound between left and right. It keeps the sound's loudness as it moves, so a sound swept across does not dip in the middle. On a stereo cable it works as a balance instead: at the centre both sides pass unchanged.

The **Pan** jack adds to the knob, so an LFO there sweeps the sound around where the knob sets it. The sum stops at the ends.

## Example patch

Noise swept slowly from side to side by an LFO.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Slow Auto-Pan"),
    modules: [
        PatchModule(id: 1, kind: "core.osc.noise@1"),
        PatchModule(id: 2, kind: "core.level.amplifier@1", params: {"gain": 0.125}),
        PatchModule(id: 3, kind: "core.mod.lfo@1", params: {"rate": 0.25}),
        PatchModule(id: 4, kind: "core.mix.pan@1"),
        PatchModule(id: 5, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "out"), to: (2, "in")),
        PatchCable(from: (2, "out"), to: (4, "in")),
        PatchCable(from: (3, "out"), to: (4, "pan")),
        PatchCable(from: (4, "out"), to: (5, "in")),
    ],
)
```

## See also

- [Stereo Mixer](core.mix.stereo.md)
- [Width](core.mix.width.md)
- [Stereo cables](../learn/stereo-cables.md)
