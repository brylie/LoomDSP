# Multimode Filter

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

A resonant state-variable filter (SVF) with low-pass, band-pass, high-pass, and notch outputs, all four running at once. The cutoff input adds pitch: each +0.1 raises the cutoff one octave.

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

## Panel

11 by 11 grid units.

- Response curve face, with handles on **Cutoff** (`cutoff`), **Resonance** (`resonance`)
- Knob: **Cutoff** (`cutoff`)
- Knob: **Resonance** (`resonance`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use Multimode Filter when you want a resonant filter with several outputs. Low-pass, Band-pass, High-pass, and Notch all run at once and follow the same cutoff and resonance, so you can blend them or switch between them by moving one cable.

It cuts 12 dB per octave. Raise the resonance to boost the frequencies near the cutoff; high values ring, and at the top the ringing still fades. For a filter that goes on whistling by itself, use [Ladder](core.filter.ladder.md) at 24 dB. The cutoff input tracks pitch at 0.1 per octave, so an envelope or the note's pitch can move it. To open the filter with an envelope, drag the envelope's output onto the Cutoff knob, then set how far it goes in the inspector.

## Example patch

Filters a sawtooth wave with resonance, controlled by a MIDI note.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Resonant Filter"),
    modules: [
        PatchModule(id: 1, kind: "core.io.midi-note@1"),
        PatchModule(id: 2, kind: "core.osc.oscillator@1", label: Some("Saw"), params: {"shape": "Saw"}),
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
- [Gentle Filter](core.filter.gentle.md)
