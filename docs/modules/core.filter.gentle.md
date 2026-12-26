# Gentle Filter

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

A one-pole filter, with a gentle slope of 6 dB per octave and low-pass and high-pass outputs; low cutoffs smooth control signals. The cutoff input adds pitch: each +0.1 raises the cutoff one octave.

| | |
|---|---|
| ID | `core.filter.gentle` |
| Version | 1 |
| Family | Filters and effects |
| Category | Filter |
| Fills roles | [Filter](core.role.filter.md) |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **In** (`in`) | audio | 0 | The signal to filter. |
| **Cutoff** (`cutoff`) | pitch | 0 | Moves the cutoff as pitch: each +0.1 raises it one octave. |
| **Pitch** (`pitch`) | pitch | 0 | The note the cutoff follows while Key track is on. 0 is middle C. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Low-pass** (`low_pass`) | audio | bipolar | Keeps the frequencies below the cutoff. |
| **High-pass** (`high_pass`) | audio | bipolar | Keeps the frequencies above the cutoff. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Cutoff** (`cutoff`) | 1 to 20000 Hz, logarithmic | 1000 Hz | The frequency where the output is 3 dB down. |
| **Key track** (`key_track`) | Off or On | Off | Moves the cutoff with the note on Pitch, so high and low notes keep the same tone. |
| **Key track amount** (`key_track_amount`) | 0 to 2 (shown as 0% to 200%) | 100% | How far the cutoff follows the note while Key track is on. At 100% it moves one octave for each octave of the note. |

## Panel

11 by 9 grid units.

- Response curve face, with handles on **Cutoff** (`cutoff`)
- Knob: **Cutoff** (`cutoff`)
- Toggle: **Key track** (`key_track`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use Gentle Filter for a gentle slope: soften a bright sound, take away some low end, or smooth a stepped control signal. It cuts 6 dB per octave and has no resonance, so it never rings.

Low-pass and High-pass come from the same cutoff, so together they split a signal into a low part and a high part. The cutoff input tracks pitch at 0.1 per octave.

## Following the note

Higher notes have brighter harmonics. Turn Key track on, and the filter opens as the note rises, so every note keeps the same tone. It finds the note that plays this sound and patches it into Pitch. Turn it off to hear the difference. For half the effect, set Key track amount in the inspector to 50%.

## Example patch

Smooths white noise through a low-pass filter.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Filtered Noise"),
    modules: [
        PatchModule(id: 1, kind: "core.osc.noise@1"),
        PatchModule(id: 2, kind: "core.filter.gentle@1", params: {"cutoff": 800}),
        PatchModule(id: 3, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "out"), to: (2, "in")),
        PatchCable(from: (2, "low_pass"), to: (3, "in")),
    ],
)
```

## See also

- [Pitch at 0.1 per octave](../learn/pitch.md)
- [Multimode Filter](core.filter.multimode.md)
