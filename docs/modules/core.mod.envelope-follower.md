# Envelope Follower

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Follows how loud a sound is and gives the level out as a control signal, with a gate while it is above a threshold.

| | |
|---|---|
| ID | `core.mod.envelope-follower` |
| Version | 1 |
| Family | Modulation |
| Category | Modulation source |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **In** (`in`) | audio, stereo | 0 | The sound to follow. A stereo cable is followed by its louder side. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Out** (`out`) | modulation | unipolar | The level: 0 to 1 for a sound up to full scale at 0 dB Gain, higher for a louder sound or more Gain. A full-scale sine reads 1 in Peak with a short attack. |
| **Gate** (`gate`) | gate | unipolar | High while the level is above the threshold. It stays high until the level drops a little below it (6 dB). |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Detect** (`detect`) | Peak or RMS | Peak | Peak follows each sample's size; RMS follows the power, closer to how loud it sounds. |
| **Attack** (`attack`) | 0.0001 to 1 s, logarithmic | 0.01 s | How fast the level rises: the time to cover 63% of a step up. In RMS the times apply to the power. |
| **Release** (`release`) | 0.001 to 5 s, logarithmic | 0.15 s | How fast the level falls: the time to cover 63% of a step down. In RMS the times apply to the power. |
| **Gain** (`gain`) | 0 to 15.848932 (shown as −∞ to +24.0 dB) | 0.0 dB | Turns the sound up or down before it is followed. |
| **Filter** (`filter`) | Off, Low-pass, Band-pass, or High-pass | Off | Chooses what part of the sound is followed: cut the highs to follow a bass, the lows to follow cymbals. |
| **Cutoff** (`cutoff`) | 20 to 20000 Hz, logarithmic | 1000 Hz | The filter's frequency. |
| **Threshold** (`threshold`) | -60 to 0 dB | -30 dB | The level above which the gate is high. |

## Panel

21 by 6 grid units.

- Select: **Filter** (`filter`)
- Two-way box: **Detect** (`detect`)
- Knob: **Cutoff** (`cutoff`)
- Knob: **Gain** (`gain`)
- Knob: **Attack** (`attack`)
- Knob: **Release** (`release`)
- Knob: **Threshold** (`threshold`)
- Light: **Gate** (`gate`): Lit while the level is above the threshold.
- Level meter: **Out** (`out`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use the Envelope follower to let one sound move another. Cable a drum loop in and its level opens a filter on a pad, so the pad breathes with the drums. The level comes out from 0 to 1 for a sound up to full scale at 0 dB Gain, and higher for a louder sound or as you turn Gain up, and the gate goes high while the level is over the threshold, so a loud passage can switch something on.

Peak follows each sample, so it catches a sharp hit. RMS follows the power, which is closer to how loud a sound seems. A short attack and release follow every hit; a long release gives a slow swell that follows a phrase. Turn the filter on to listen to only part of the sound: Low-pass follows a bass line, High-pass follows the cymbals. See [Following a level](../learn/dynamics-detection.md#following-a-level).

## Example patch

The level of the audio input opens a filter on a saw played from MIDI. Depth and Offset scales the level, so a loud input opens the filter about three octaves.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Envelope follower"),
    modules: [
        PatchModule(id: 1, kind: "core.io.audio-in@1"),
        PatchModule(id: 2, kind: "core.mod.envelope-follower@1", params: {"attack": 0.005, "release": 0.2}),
        PatchModule(id: 3, kind: "core.level.depth-offset@1", params: {"depth": 0.6}),
        PatchModule(id: 4, kind: "core.io.midi-note@1"),
        PatchModule(id: 5, kind: "core.osc.oscillator@1", label: Some("Saw"), params: {"shape": "Saw"}),
        PatchModule(id: 6, kind: "core.filter.multimode@2", params: {"cutoff": 200.0, "resonance": 0.109482}),
        PatchModule(id: 7, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "out"), to: (2, "in")),
        PatchCable(from: (2, "out"), to: (3, "in")),
        PatchCable(from: (3, "out"), to: (6, "cutoff")),
        PatchCable(from: (4, "pitch"), to: (5, "pitch")),
        PatchCable(from: (5, "out"), to: (6, "in")),
        PatchCable(from: (6, "low_pass"), to: (7, "in")),
    ],
)
```

## See also

- [Dynamics detection](../learn/dynamics-detection.md)
- [Modulation sources specification](../design/modulation-sources.md#envelope-follower-mt-env-04)
