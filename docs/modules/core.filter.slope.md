# Slope Filter

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

A low-pass, high-pass, or all-pass filter with a steepness from 6 to 48 dB per octave and no resonance peak. The cutoff input adds pitch: each +0.1 raises the cutoff one octave.

| | |
|---|---|
| ID | `core.filter.slope` |
| Version | 1 |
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
| **Out** (`out`) | audio | bipolar | The filtered audio. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Response** (`response`) | Low-pass, High-pass, or All-pass | Low-pass | What the filter passes: below the cutoff, above it, or everything with the phase turned. |
| **Slope** (`slope`) | 6 dB/oct, 12 dB/oct, 18 dB/oct, 24 dB/oct, 36 dB/oct, or 48 dB/oct | 24 dB/oct | How steeply the filter cuts past the cutoff. At 6 dB per octave the level about halves for each octave beyond it; at 24 dB it falls to about a sixteenth. |
| **Cutoff** (`cutoff`) | 20 to 20000 Hz, logarithmic | 1000 Hz | The frequency where the output is 3 dB down, or where the all-pass is half way round. |
| **Key track** (`key_track`) | Off or On | Off | Moves the cutoff with the note on Pitch, so high and low notes keep the same tone. |
| **Key track amount** (`key_track_amount`) | 0 to 2 (shown as 0% to 200%) | 100% | How far the cutoff follows the note while Key track is on. At 100% it moves one octave for each octave of the note. |

## Panel

13 by 12 grid units.

- Response curve face, with handles on **Cutoff** (`cutoff`)
- Select: **Response** (`response`)
- Select: **Slope** (`slope`)
- Knob: **Cutoff** (`cutoff`)
- Toggle: **Key track** (`key_track`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use the Slope Filter when you want a plain, steep cut with no character of its own. Pick Low-pass or High-pass, then the steepness. "dB per octave" says how fast the level falls past the cutoff: at 6 dB per octave the level halves for each octave further away, so a low-pass at 1 kHz lets 2 kHz through at about half level; at 24 dB per octave 2 kHz is down to about a sixteenth. 6 dB per octave is gentle, 48 dB per octave is close to a wall. The cutoff is where the level is 3 dB down, at every slope, and there is no resonance peak, so it suits clean jobs such as taking the rumble out of a bass or the fizz off a distorted sound.

All-pass leaves every frequency at the same level and only delays them by different amounts. Mixed with the dry signal it gives a phaser's notches; on its own it softens the edges of a click. Each 6 dB of Slope turns the phase a further 90 degrees at the cutoff, so 24 dB turns it a whole cycle there.

The cutoff input adds pitch at 0.1 per octave. To open the filter with an envelope, drag the envelope's output onto the Cutoff knob, then set how far it goes in the inspector.

## Following the note

Higher notes have brighter harmonics. Turn Key track on, and the filter opens as the note rises, so every note keeps the same tone. It finds the note that plays this sound and patches it into Pitch. Turn it off to hear the difference. For half the effect, set Key track amount in the inspector to 50%.

## Example patch

A saw through a 48 dB low-pass, with a slow LFO sweeping the cutoff one and a half octaves either way. A Depth and Offset sets the depth: a depth of 0.15 gives ±1.5 octaves.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Steep Sweep"),
    modules: [
        PatchModule(id: 1, kind: "core.io.midi-note@1"),
        PatchModule(id: 2, kind: "core.osc.oscillator@1", label: Some("Saw"), params: {"shape": "Saw"}),
        PatchModule(id: 3, kind: "core.filter.slope@1", params: {"slope": "48 dB/oct", "cutoff": 800}),
        PatchModule(id: 4, kind: "core.mod.lfo@1", params: {"rate": 0.2}),
        PatchModule(id: 5, kind: "core.level.depth-offset@1", params: {"depth": 0.15}),
        PatchModule(id: 6, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "pitch"), to: (2, "pitch")),
        PatchCable(from: (2, "out"), to: (3, "in")),
        PatchCable(from: (4, "out"), to: (5, "in")),
        PatchCable(from: (5, "out"), to: (3, "cutoff")),
        PatchCable(from: (3, "out"), to: (6, "in")),
    ],
)
```

## See also

- [Filters near half the sample rate](../learn/filters-near-half-the-sample-rate.md)
- [Multimode Filter](core.filter.multimode.md)
- [All-Pass Stage](core.filter.all-pass-stage.md)
