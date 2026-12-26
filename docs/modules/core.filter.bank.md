# Filter Bank

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Many band-pass filters in parallel, spaced evenly, on a harmonic series, or on the notes of the patch scale. With high resonance it rings as a bank of resonators.

| | |
|---|---|
| ID | `core.filter.bank` |
| Version | 1 |
| Family | Filters and effects |
| Category | Filter |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **In** (`in`) | audio | 0 | The audio to filter. Noise or a short click makes the bank ring. |
| **Frequency** (`frequency`) | pitch | 0 | Moves the whole bank as pitch: each +0.1 raises it one octave. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Out** (`out`) | audio | bipolar | The sum of the bands. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Tuning** (`tuning`) | Spaced, Harmonic, or Scale | Spaced | Spaced puts the bands an even distance apart, Harmonic on the harmonics of the frequency, and Scale on the notes of the patch scale upward from it. |
| **Frequency** (`frequency`) | 20 to 5000 Hz, logarithmic | 110 Hz | The lowest band. |
| **Spacing** (`spacing`) | 0.05 to 2 oct | 0.5 oct | Spaced only. The distance between neighbouring bands. |
| **Bands** (`bands`) | 1 to 16, whole numbers | 8 | How many bands. Bands that come or go fade over 10 ms. |
| **Resonance** (`resonance`) | 0 to 1 (shown as 0% to 100%) | 30% | Narrows every band, from a Q of 1 to 500. High settings ring for seconds after a click. |

## Panel

15 by 12 grid units.

- Response curve face, with handles on **Frequency** (`frequency`), **Spacing** (`spacing`)
- Select: **Tuning** (`tuning`)
- Knob: **Frequency** (`frequency`)
- Knob: **Spacing** (`spacing`)
- Knob: **Resonance** (`resonance`)
- Number: **Bands** (`bands`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use the Filter Bank to pick a set of frequencies out of a sound. Each band is a band-pass filter, and all of them listen to the same input:

- **Spaced** puts the bands an even distance apart, set by Spacing in octaves: at 0.5 they are half an octave apart, at 1 an octave.
- **Harmonic** puts them on the harmonics of Frequency: 1, 2, 3, and so on times it. A bright sound through it takes on that note.
- **Scale** puts them on the notes of the patch scale, from the note at or below Frequency upward. With a pentatonic scale, eight bands span about an octave and a half of it. When the patch's Scale and Tuning module changes key, the bands follow on the same sample. A patch with no Scale and Tuning module has every note of 12 equal in, so the bands sit a semitone apart.

The frequency input moves the whole bank as pitch, 0.1 per octave.

**Resonance** narrows every band, from a Q of 1 to 500. At high settings the bank rings like a set of tuned bars: a click into it gives a chord of decaying sines, each ringing for about `Q / (π f)` seconds per neper, so the low bands ring longest. A click carries little energy at any one frequency, so a narrow bank is quiet with clicks; noise or a bright, sustained sound drives it harder.

The bank holds its input to ±1000 (+60 dB) inside the module, far above any real signal, so a runaway value from a feedback patch rings away quickly instead of staying huge. Below that it is exactly linear, and the cable itself is never clipped.

The output is the sum of the bands times `1 / sqrt(bands)`, so one band and sixteen sound about as loud on noise. A band above 0.45 of the sample rate is silent, so the top bands of a high Harmonic bank drop out instead of piling up at the top. Changing the count fades the bands that come or go over 10 ms.

## Example patch

A drone ringing in a pentatonic scale: noise through a narrow bank of eight bands from 110 Hz, raised 6 dB, since narrow bands pass little of the noise.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Scale Drone"),
    modules: [
        PatchModule(id: 1, kind: "core.pitch.scale@1", data: {
            "scales": Pattern(lanes: [
                Steps(on: [0, 2, 4, 7, 9]),
            ]),
        }),
        PatchModule(id: 2, kind: "core.osc.noise@1"),
        PatchModule(id: 3, kind: "core.filter.bank@1", params: {"tuning": "Scale", "frequency": 110, "bands": 8, "resonance": 0.5}),
        PatchModule(id: 4, kind: "core.level.amplifier@1", params: {"gain": 2}),
        PatchModule(id: 5, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (2, "out"), to: (3, "in")),
        PatchCable(from: (3, "out"), to: (4, "in")),
        PatchCable(from: (4, "out"), to: (5, "in")),
    ],
)
```

## See also

- [Scale and Tuning](core.pitch.scale.md)
- [Comb Filter](core.filter.comb.md)
- [Multimode Filter](core.filter.multimode.md)
