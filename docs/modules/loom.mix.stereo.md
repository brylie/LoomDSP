# Stereo Mixer

<!-- Generated from the module's descriptor by `loom modules --markdown`. Edit the descriptor, not this part. -->

Adds four signals into a stereo mix, each with its own level, mute, and pan, which balances a stereo input. For a mono mix, use Mixer.

| | |
|---|---|
| ID | `loom.mix.stereo` |
| Version | 1 |
| Family | Level and routing |
| Category | Mix |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **In 1** (`in1`) | audio, stereo | 0 | A signal to mix, mono or stereo. A mono cable is panned and a stereo cable is balanced. |
| **In 2** (`in2`) | audio, stereo | 0 | A signal to mix, mono or stereo. A mono cable is panned and a stereo cable is balanced. |
| **In 3** (`in3`) | audio, stereo | 0 | A signal to mix, mono or stereo. A mono cable is panned and a stereo cable is balanced. |
| **In 4** (`in4`) | audio, stereo | 0 | A signal to mix, mono or stereo. A mono cable is panned and a stereo cable is balanced. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Out** (`out`) | audio, stereo | bipolar | The stereo sum of the inputs, each times its level and placed by its pan, muted inputs silent. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Level 1** (`level1`) | −∞ to +6.0 dB | 0.0 dB | How loud this input is in the mix. |
| **Level 2** (`level2`) | −∞ to +6.0 dB | 0.0 dB | How loud this input is in the mix. |
| **Level 3** (`level3`) | −∞ to +6.0 dB | 0.0 dB | How loud this input is in the mix. |
| **Level 4** (`level4`) | −∞ to +6.0 dB | 0.0 dB | How loud this input is in the mix. |
| **Mute 1** (`mute1`) | Off or On | Off | Silences this input. The input fades out over 5 ms. |
| **Mute 2** (`mute2`) | Off or On | Off | Silences this input. The input fades out over 5 ms. |
| **Mute 3** (`mute3`) | Off or On | Off | Silences this input. The input fades out over 5 ms. |
| **Mute 4** (`mute4`) | Off or On | Off | Silences this input. The input fades out over 5 ms. |
| **Pan 1** (`pan1`) | L 100% to R 100% | Centre | Where this input sits between left and right. Pan for a mono cable, balance for a stereo cable. |
| **Pan 2** (`pan2`) | L 100% to R 100% | Centre | Where this input sits between left and right. Pan for a mono cable, balance for a stereo cable. |
| **Pan 3** (`pan3`) | L 100% to R 100% | Centre | Where this input sits between left and right. Pan for a mono cable, balance for a stereo cable. |
| **Pan 4** (`pan4`) | L 100% to R 100% | Centre | Where this input sits between left and right. Pan for a mono cable, balance for a stereo cable. |

## Panel

12 by 11 grid units.

- Fader: **Level 1** (`level1`)
- Fader: **Level 2** (`level2`)
- Fader: **Level 3** (`level3`)
- Fader: **Level 4** (`level4`)
- Toggle: **Mute 1** (`mute1`)
- Toggle: **Mute 2** (`mute2`)
- Toggle: **Mute 3** (`mute3`)
- Toggle: **Mute 4** (`mute4`)
- Knob: **Pan 1** (`pan1`)
- Knob: **Pan 2** (`pan2`)
- Knob: **Pan 3** (`pan3`)
- Knob: **Pan 4** (`pan4`)

<!-- Hand-written notes go below this line. `loom modules --markdown` keeps them. -->

## When to use it

Use Stereo Mixer to add up to four signals into a stereo mix and place each one between left and right. Level and Mute work as on the Mixer.

A mono input is panned with a constant-power law, so it keeps its loudness as it moves. In the centre it is 3 dB lower on each side than through the Mixer: raise its level by 3 dB to match. If the stereo mix is later summed to mono, a centred source is 3 dB louder than one panned hard to a side.

A stereo input is balanced instead. In the centre both sides pass at unity; turning the knob lowers only the side it turns away from. When a cable changes between mono and stereo, the input glides from one law to the other over 5 ms.

## Example patch

Places three drums across the stereo field: the kick centred and raised 3 dB, the snare a little left, and the hat to the right.

```ron
Patch(
    version: 1,
    metadata: Metadata(name: "Panned Drums"),
    modules: [
        PatchModule(id: 1, kind: "loom.clock.transport@1"),
        PatchModule(id: 2, kind: "loom.gate.euclid@1", params: {"hits": 4.0}),
        PatchModule(id: 3, kind: "loom.env.envelope@1", params: {"mode": 1.0, "attack": 0.0005, "decay": 0.3}),
        PatchModule(id: 4, kind: "loom.osc.sine@1", params: {"octave": -2.0}),
        PatchModule(id: 5, kind: "loom.level.amp@1"),
        PatchModule(id: 6, kind: "loom.gate.euclid@1", params: {"hits": 2.0, "rotation": 4.0}),
        PatchModule(id: 7, kind: "loom.env.envelope@1", params: {"mode": 1.0, "attack": 0.0005, "decay": 0.14}),
        PatchModule(id: 8, kind: "loom.osc.noise@1"),
        PatchModule(id: 9, kind: "loom.level.amp@1"),
        PatchModule(id: 10, kind: "loom.mix.stereo@1", params: {"level1": 1.41, "pan2": -0.3}),
        PatchModule(id: 11, kind: "loom.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (2, "trigger"), to: (3, "gate")),
        PatchCable(from: (4, "out"), to: (5, "in")),
        PatchCable(from: (3, "out"), to: (5, "level")),
        PatchCable(from: (6, "trigger"), to: (7, "gate")),
        PatchCable(from: (8, "out"), to: (9, "in")),
        PatchCable(from: (7, "out"), to: (9, "level")),
        PatchCable(from: (5, "out"), to: (10, "in1")),
        PatchCable(from: (9, "out"), to: (10, "in2")),
        PatchCable(from: (10, "out"), to: (11, "in")),
    ],
)
```

## See also

- [Mixer](loom.mix.mixer.md)
- [Stereo cables](../learn/stereo-cables.md)
