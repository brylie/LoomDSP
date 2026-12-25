# Mixer

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Adds four signals, each with its own level, mute, and solo. For pan, use Stereo Mixer.

| | |
|---|---|
| ID | `core.mix.mixer` |
| Version | 1 |
| Family | Level and routing |
| Category | Mix |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **In 1** (`in1`) | audio | 0 | A signal to mix. Each side of a stereo cable is mixed on its own. |
| **In 2** (`in2`) | audio | 0 | A signal to mix. Each side of a stereo cable is mixed on its own. |
| **In 3** (`in3`) | audio | 0 | A signal to mix. Each side of a stereo cable is mixed on its own. |
| **In 4** (`in4`) | audio | 0 | A signal to mix. Each side of a stereo cable is mixed on its own. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Out** (`out`) | audio | bipolar | The sum of the inputs, each times its level, muted inputs silent. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Level 1** (`level1`) | 0 to 2 (shown as −∞ to +6.0 dB), fader taper | 0.0 dB | How loud this input is in the mix. |
| **Level 2** (`level2`) | 0 to 2 (shown as −∞ to +6.0 dB), fader taper | 0.0 dB | How loud this input is in the mix. |
| **Level 3** (`level3`) | 0 to 2 (shown as −∞ to +6.0 dB), fader taper | 0.0 dB | How loud this input is in the mix. |
| **Level 4** (`level4`) | 0 to 2 (shown as −∞ to +6.0 dB), fader taper | 0.0 dB | How loud this input is in the mix. |
| **Mute 1** (`mute1`) | Off or On | Off | Silences this input. The input fades out over 5 ms. |
| **Mute 2** (`mute2`) | Off or On | Off | Silences this input. The input fades out over 5 ms. |
| **Mute 3** (`mute3`) | Off or On | Off | Silences this input. The input fades out over 5 ms. |
| **Mute 4** (`mute4`) | Off or On | Off | Silences this input. The input fades out over 5 ms. |
| **Solo 1** (`solo1`) | Off or On | Off | While any input is soloed, only soloed inputs are heard. Mute still wins. Fades over 5 ms, as a mute does. |
| **Solo 2** (`solo2`) | Off or On | Off | While any input is soloed, only soloed inputs are heard. Mute still wins. Fades over 5 ms, as a mute does. |
| **Solo 3** (`solo3`) | Off or On | Off | While any input is soloed, only soloed inputs are heard. Mute still wins. Fades over 5 ms, as a mute does. |
| **Solo 4** (`solo4`) | Off or On | Off | While any input is soloed, only soloed inputs are heard. Mute still wins. Fades over 5 ms, as a mute does. |

## Panel

15 by 12 grid units.

- Fader: **Level 1** (`level1`)
- Fader: **Level 2** (`level2`)
- Fader: **Level 3** (`level3`)
- Fader: **Level 4** (`level4`)
- Toggle: **Mute 1** (`mute1`)
- Toggle: **Mute 2** (`mute2`)
- Toggle: **Mute 3** (`mute3`)
- Toggle: **Mute 4** (`mute4`)
- Toggle: **Solo 1** (`solo1`)
- Toggle: **Solo 2** (`solo2`)
- Toggle: **Solo 3** (`solo3`)
- Toggle: **Solo 4** (`solo4`)
- Level meter: **Out** (`out`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use Mixer to add up to four signals, each with its own level. Mute silences an input with a 5 ms fade, so it does not click.

Each side of a stereo cable is mixed on its own. For more than four inputs, feed one mixer into another. To place inputs between left and right, use Stereo Mixer.

## Example patch

Mixes three oscillator waveforms into a composite voice.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Four Channel Mix"),
    modules: [
        PatchModule(id: 1, kind: "core.phase.generator@1"),
        PatchModule(id: 2, kind: "core.osc.oscillator@1", label: Some("Saw"), params: {"shape": "Saw"}),
        PatchModule(id: 3, kind: "core.osc.oscillator@1", label: Some("Pulse"), params: {"shape": "Pulse"}),
        PatchModule(id: 4, kind: "core.osc.oscillator@1", label: Some("Triangle"), params: {"shape": "Triangle"}),
        PatchModule(id: 5, kind: "core.mix.mixer@1", params: {"level1": 0.7, "level2": 0.5, "level3": 0.6, "level4": 0}),
        PatchModule(id: 6, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "phase"), to: (2, "phase")),
        PatchCable(from: (1, "phase"), to: (3, "phase")),
        PatchCable(from: (1, "phase"), to: (4, "phase")),
        PatchCable(from: (2, "out"), to: (5, "in1")),
        PatchCable(from: (3, "out"), to: (5, "in2")),
        PatchCable(from: (4, "out"), to: (5, "in3")),
        PatchCable(from: (5, "out"), to: (6, "in")),
    ],
)
```

## See also

- [Crossfade](core.mix.crossfade.md)
- [Stereo Mixer](core.mix.stereo.md)
- [Stereo cables](../learn/stereo-cables.md)
