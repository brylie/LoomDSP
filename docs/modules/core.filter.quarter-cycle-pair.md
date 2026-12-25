# Quarter-Cycle Pair

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

A Hilbert pair: splits a signal into two outputs with the same level and a phase 90 degrees apart, for frequency shifting and for an envelope that does not ripple.

| | |
|---|---|
| ID | `core.filter.quarter-cycle-pair` |
| Version | 1 |
| Family | Filters and effects |
| Category | Filter |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **In** (`in`) | audio | 0 | The audio to split. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **0°** (`out0`) | audio | bipolar | The input, with its phase moved. |
| **90°** (`out90`) | audio | bipolar | The same, 90 degrees behind the 0° output at every frequency in the band. |
| **Envelope** (`envelope`) | modulation | unipolar | The input's amplitude, the length of the 0° and 90° outputs together, without the ripple of a rectifier. |

## Parameters

None.

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

The Quarter-Cycle Pair turns one signal into two that are the same in level and a quarter cycle apart at every frequency in its band. Together they are the signal's analytic pair, which makes two things possible:

- **A frequency shifter.** Multiply the **0°** output by a cosine and the **90°** output by a sine at the shift frequency, and subtract: every frequency in the sound moves up by the same number of hertz. Unlike a pitch shift, this breaks the harmonic spacing, so a tone turns bell-like or metallic. Add instead of subtracting to shift down.
- **A smooth envelope.** Envelope is the length of the pair, `sqrt(real² + imaginary²)`: the input's amplitude, without the ripple a rectifier leaves at twice the input's frequency.

The quarter cycle holds within 0.501 degree from about 5 Hz at 48 kHz (20 Hz at 192 kHz) up to 0.45 of the sample rate. Outside that band the difference drifts from 90 degrees, and a frequency shifter then lets some of the mirror image through: a faint copy that moves the other way. Inside the band the mirror image is about 47 dB down.

Neither output is the input delayed: both have their phase moved, by amounts that change with frequency. Mixed back with the dry input, either output colours it like a phaser. The pair has no latency.

The pair holds its input to ±1000 (+60 dB) inside the module, far above any real signal, so a runaway value from a feedback patch rings away in about a second instead of staying huge. Below that it is exactly linear, and the cable itself is never clipped.

## Example patch

A frequency shifter: a saw moved up by 3 Hz, so its harmonics beat against each other. The LFO's Out and Out +90° are the sine and cosine. An Amplifier takes the result down 6 dB, since the shifted saw's peaks no longer line up.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Frequency Shifter"),
    modules: [
        PatchModule(id: 1, kind: "core.osc.oscillator@1", label: Some("Saw"), params: {"shape": "Saw", "octave": -1}),
        PatchModule(id: 2, kind: "core.filter.quarter-cycle-pair@1"),
        PatchModule(id: 3, kind: "core.mod.lfo@1", params: {"rate": 3}),
        PatchModule(id: 4, kind: "core.math.multiply@1"),
        PatchModule(id: 5, kind: "core.math.multiply@1"),
        PatchModule(id: 6, kind: "core.math.subtract@1"),
        PatchModule(id: 7, kind: "core.level.amplifier@1", params: {"gain": 0.5}),
        PatchModule(id: 8, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "out"), to: (2, "in")),
        PatchCable(from: (2, "out0"), to: (4, "a")),
        PatchCable(from: (3, "out90"), to: (4, "b")),
        PatchCable(from: (2, "out90"), to: (5, "a")),
        PatchCable(from: (3, "out"), to: (5, "b")),
        PatchCable(from: (4, "out"), to: (6, "a")),
        PatchCable(from: (5, "out"), to: (6, "b")),
        PatchCable(from: (6, "out"), to: (7, "in")),
        PatchCable(from: (7, "out"), to: (8, "in")),
    ],
)
```

## See also

- [Phase and cycles](../learn/phase-and-cycles.md)
- [LFO](core.mod.lfo.md)
- [All-Pass Stage](core.filter.all-pass-stage.md)
