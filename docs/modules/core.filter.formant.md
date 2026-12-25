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

Use Formant to give a sound the colour of a voice. It raises a few peaks in the sound, as a mouth does, and the ear hears something like "ah", "oo", or "aw". It works best on a bright sound, such as a saw, a pulse, or noise.

**Try this:** play a saw through it and move Centre slowly. The sound says "wah" and "yah". Then turn Resonance up, and it sounds more like speech, and more through the nose.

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

## Why it works this way

- **The vowel stays the same on every note.** A note moves the harmonics, but the peaks stay where they are. A voice works like this too: the vocal cords make the pitch, and the shape of the mouth makes the vowel.
- **Centre is the size of the speaker, and Spacing is the vowel.** Raise Centre for a smaller speaker, such as a child. Widen Spacing, and an open "ah" closes towards "oo", because the lowest peak moves down.
- **More Depth can sound quieter.** Close peaks add up and would become very loud. So the module turns itself down until its highest peak is at the level of the input. Depth changes the shape and not the volume. Put an [Amplifier](core.level.amplifier.md) after it to get the level back.
- **Not every vowel is possible.** The peaks are evenly spaced, which fits "ah" and "oo" well. The "ee" in "heed" needs two peaks close together.

[Formants](../learn/formants.md) explains the ideas and has settings for four vowels. The [design](../design/filters.md#formant-mt-filter-08) has every rule.

## See also

- [Filter Bank](core.filter.bank.md)
- [EQ](core.filter.eq.md)
