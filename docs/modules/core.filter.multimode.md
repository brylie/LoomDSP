# SVF

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

A resonant multimode filter with low-pass, band-pass, high-pass, and notch outputs, all four running at once. The cutoff input adds pitch: each +0.1 raises the cutoff one octave.

| | |
|---|---|
| ID | `core.filter.multimode` |
| Version | 2 |
| Family | Filters and effects |
| Category | Filter |
| Fills roles | [Filter](core.role.filter.md) |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **In** (`in`) | audio | 0 | The audio to filter. |
| **Cutoff** (`cutoff`) | pitch | 0 | Moves the cutoff as pitch: each +0.1 raises it one octave. |
| **Pitch** (`pitch`) | pitch | 0 | The note the cutoff follows while Key track is on. 0 is middle C. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Low-pass** (`low_pass`) | audio | bipolar | Keeps the frequencies below the cutoff. |
| **Band-pass** (`band_pass`) | audio | bipolar | Keeps the frequencies near the cutoff. |
| **High-pass** (`high_pass`) | audio | bipolar | Keeps the frequencies above the cutoff. |
| **Notch** (`notch`) | audio | bipolar | Cuts a narrow band around the cutoff and passes the rest. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Cutoff** (`cutoff`) | 20 to 20000 Hz, logarithmic | 1000 Hz | The frequency where the filter starts to cut. |
| **Resonance** (`resonance`) | 0 to 1 | 0.2 | Boosts the frequencies near the cutoff. High values ring. |
| **Key track** (`key_track`) | Off or On | Off | Moves the cutoff with the note on Pitch, so high and low notes keep the same tone. |
| **Key track amount** (`key_track_amount`) | 0 to 2 (shown as 0% to 200%) | 100% | How far the cutoff follows the note while Key track is on. At 100% it moves one octave for each octave of the note. |

## Panel

11 by 11 grid units.

- Response curve face, with handles on **Cutoff** (`cutoff`), **Resonance** (`resonance`)
- Knob: **Cutoff** (`cutoff`)
- Knob: **Resonance** (`resonance`)
- Toggle: **Key track** (`key_track`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use SVF when you want a resonant filter with several outputs. Low-pass, Band-pass, High-pass, and Notch all run at once and follow the same cutoff and resonance, so you can blend them or switch between them by moving one cable.

It cuts 12 dB per octave. Raise the resonance to boost the frequencies near the cutoff; high values ring. The cutoff input tracks pitch at 0.1 per octave, so an envelope or the note's pitch can move it.

## Following the note

Higher notes have brighter harmonics. Turn Key track on, and the filter opens as the note rises, so every note keeps the same tone. It finds the note that plays this sound and patches it into Pitch. Turn it off to hear the difference. For half the effect, set Key track amount in the inspector to 50%.

## Example patch

Filters a sawtooth wave with resonance, controlled by a MIDI note.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Resonant Filter"),
    modules: [
        PatchModule(id: 1, kind: "core.io.midi-note@1"),
        PatchModule(id: 2, kind: "core.osc.saw@1"),
        PatchModule(id: 3, kind: "core.filter.multimode@2", params: {"cutoff": 600, "resonance": 0.109482}),
        PatchModule(id: 4, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "pitch"), to: (2, "pitch")),
        PatchCable(from: (2, "out"), to: (3, "in")),
        PatchCable(from: (3, "low_pass"), to: (4, "in")),
    ],
)
```

## See also

- [Subtractive patch](../../patch-library/patches/subtractive.ron)
- [One-Pole](core.filter.one-pole.md)
