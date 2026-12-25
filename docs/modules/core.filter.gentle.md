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

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Low-pass** (`low_pass`) | audio | bipolar | Keeps the frequencies below the cutoff. |
| **High-pass** (`high_pass`) | audio | bipolar | Keeps the frequencies above the cutoff. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Cutoff** (`cutoff`) | 1 to 20000 Hz, logarithmic | 1000 Hz | The frequency where the output is 3 dB down. |

## Panel

11 by 9 grid units.

- Response curve face, with handles on **Cutoff** (`cutoff`)
- Knob: **Cutoff** (`cutoff`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use Gentle Filter for a gentle slope: soften a bright sound, take away some low end, or smooth a stepped control signal. It cuts 6 dB per octave and has no resonance, so it never rings.

Low-pass and High-pass come from the same cutoff, so together they split a signal into a low part and a high part. The cutoff input tracks pitch at 0.1 per octave.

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
