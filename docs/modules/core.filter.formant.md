# Formant

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

A few resonant peaks spread evenly around a centre frequency, for the coloured, vowel-like body of a voice. The centre input adds pitch: each +0.1 raises every peak one octave.

| | |
|---|---|
| ID | `core.filter.formant` |
| Version | 1 |
| Family | Filters and effects |
| Category | Filter |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **In** (`in`) | audio | 0 | The audio to colour. A bright sound, such as a saw or noise, shows the peaks best. |
| **Centre** (`centre`) | pitch | 0 | Moves every peak as pitch: each +0.1 raises them one octave. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Out** (`out`) | audio | bipolar | The coloured audio. Its loudest frequency is never louder than the input. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Centre** (`centre`) | 100 to 5000 Hz, logarithmic | 1400 Hz | The middle of the peaks. |
| **Spacing** (`spacing`) | 0.25 to 2 oct | 0.85 oct | The distance between neighbouring peaks. |
| **Peaks** (`peaks`) | 1 to 5, whole numbers | 3 | How many peaks. Peaks that come or go fade over 10 ms. |
| **Depth** (`depth`) | 0 to 24 dB | 12 dB | How far the peaks stand above the rest. At 0 dB the sound passes unchanged. |
| **Resonance** (`resonance`) | 0 to 1 | 0.4 | Narrows every peak, from a Q of 1 to 20. High settings sound more like speech. |

## Panel

16 by 9 grid units.

- Response curve face, with handles on **Centre** (`centre`), **Resonance** (`resonance`)
- Number: **Peaks** (`peaks`)
- Knob: **Centre** (`centre`)
- Knob: **Spacing** (`spacing`)
- Knob: **Depth** (`depth`)
- Knob: **Resonance** (`resonance`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use Formant to give a sound the body of a voice. It raises a few peaks, spread evenly around **Centre** on a log scale, and passes the rest. A bright sound with many harmonics, such as a saw, a pulse, or noise, shows the peaks best: they lift the harmonics that fall near them, and that colour reads as a vowel-like "ah", "oo", or "aw".

- **Centre** is the middle of the peaks. The centre input moves every peak as pitch, 0.1 per octave, so an LFO or an envelope into it gives a "wah" or a "yah".
- **Spacing** is the distance between neighbouring peaks in octaves: a small Spacing sounds like a small mouth, a large one like a big, open mouth.
- **Peaks** is how many there are, 1 to 5. Peaks that come or go fade over 10 ms, and the others slide to their new places.
- **Depth** is how far the peaks stand above the rest. At 0 dB the sound passes unchanged.
- **Resonance** narrows every peak, from a Q of 1 to 20. Higher settings sound more like speech, and more nasal.

The pitch of the sound and the peaks are separate. A note moves its harmonics, but the peaks stay where they are, so a melody keeps its vowel colour on every note. This is how a voice works: the vocal cords set the pitch, and the shape of the mouth sets the vowel ([formants](../learn/formants.md)).

## The level

The peaks boost, and close peaks add up: at Resonance 0, five peaks at 24 dB a quarter octave apart would sum to about +92 dB. So the module turns its output down by the height of its own highest point. **The loudest frequency comes out at the level it went in**, and the rest comes out quieter. Depth is therefore a shape control and not a volume control. A sound whose energy sits between the peaks comes out quieter as Depth rises; add a Level after the module if you want it louder.

A peak placed at or above 0.45 of the sample rate fades out over 10 ms, so a high Centre with wide Spacing has fewer peaks than its count.

## Vowel colours

Evenly spaced peaks fit the back vowels well. These settings, with 3 peaks, put each peak within about a semitone of the average first three formants of men's voices in the Hillenbrand study (1995):

- "hod", as in "father" (the default): Centre 1.4 kHz, Spacing 0.85.
- "hood": Centre 1.1 kHz, Spacing 1.2.
- "who'd": Centre 1.0 kHz, Spacing 1.3.
- "hud": Centre 1.2 kHz, Spacing 1.0.

Front vowels such as "heed" fit badly, because their second and third formants sit close together, far above the first. Even spacing cannot place them. Formant gives a vowel-like colour, not an exact vowel. For a woman's voice, raise Centre by 2 to 3 semitones, and further for a child's.

## Example patch

A saw that sings "ah": the default peaks, with a slow LFO moving Centre a third of an octave each way.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Singing Saw"),
    modules: [
        PatchModule(id: 1, kind: "core.io.midi-note@1"),
        PatchModule(id: 2, kind: "core.osc.oscillator@1", label: Some("Saw"), params: {"shape": "Saw"}),
        PatchModule(id: 3, kind: "core.filter.formant@1"),
        PatchModule(id: 4, kind: "core.io.audio-out@1"),
        PatchModule(id: 5, kind: "core.mod.lfo@1", params: {"sync": "Free", "rate": 0.3, "shape": "Sine"}),
        PatchModule(id: 6, kind: "core.level.depth-offset@1", params: {"depth": 0.033}),
    ],
    cables: [
        PatchCable(from: (1, "pitch"), to: (2, "pitch")),
        PatchCable(from: (2, "out"), to: (3, "in")),
        PatchCable(from: (5, "out"), to: (6, "in")),
        PatchCable(from: (6, "out"), to: (3, "centre")),
        PatchCable(from: (3, "out"), to: (4, "in")),
    ],
)
```

## See also

- [Formants: why a vowel keeps its colour](../learn/formants.md)
- [Filter Bank](core.filter.bank.md)
- [EQ](core.filter.eq.md)
