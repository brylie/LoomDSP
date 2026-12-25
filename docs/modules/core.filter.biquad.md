# Biquad

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

A general two-pole, two-zero filter set by its five coefficients, for filters you design yourself or read from a book.

| | |
|---|---|
| ID | `core.filter.biquad` |
| Version | 1 |
| Family | Filters and effects |
| Category | Filter |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **In** (`in`) | audio | 0 | The audio to filter. |
| **Forward 0** (`forward0`) | modulation | 0 | Adds to Forward 0 (b0). Not smoothed, so it can move at audio rate. |
| **Forward 1** (`forward1`) | modulation | 0 | Adds to Forward 1 (b1). Not smoothed, so it can move at audio rate. |
| **Forward 2** (`forward2`) | modulation | 0 | Adds to Forward 2 (b2). Not smoothed, so it can move at audio rate. |
| **Back 1** (`back1`) | modulation | 0 | Adds to Back 1 (a1). Not smoothed, so it can move at audio rate. |
| **Back 2** (`back2`) | modulation | 0 | Adds to Back 2 (a2). Not smoothed, so it can move at audio rate. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Out** (`out`) | audio | bipolar | The filtered audio. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Forward 0** (`forward0`) | -4 to 4 | 1 | b0 in the formula: how much of the input passes now. |
| **Forward 1** (`forward1`) | -4 to 4 | 0 | b1 in the formula: how much of the input one sample ago. |
| **Forward 2** (`forward2`) | -4 to 4 | 0 | b2 in the formula: how much of the input two samples ago. |
| **Back 1** (`back1`) | -2 to 2 | 0 | a1 in the formula, subtracted: how much of the output one sample ago. |
| **Back 2** (`back2`) | -1 to 1 | 0 | a2 in the formula, subtracted: how much of the output two samples ago. |

## Panel

15 by 6 grid units.

- Number: **Forward 0** (`forward0`)
- Number: **Forward 1** (`forward1`)
- Number: **Forward 2** (`forward2`)
- Number: **Back 1** (`back1`)
- Number: **Back 2** (`back2`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use the Biquad to build a filter from numbers you computed or found in a book: a recipe from a filter cookbook, a filter you designed with a calculator, or an experiment with poles and zeros. For an everyday low-pass or high-pass, the Multimode Filter or the Slope Filter is easier, because their knobs are a cutoff and a resonance.

The five knobs are the five numbers of one formula:

```text
y[n] = b0 x[n] + b1 x[n-1] + b2 x[n-2] - a1 y[n-1] - a2 y[n-2]
```

- **Forward 0** is `b0`: it weighs the input now.
- **Forward 1** is `b1`: the input one sample ago.
- **Forward 2** is `b2`: the input two samples ago.
- **Back 1** is `a1`: the output one sample ago, subtracted.
- **Back 2** is `a2`: the output two samples ago, subtracted.

The back numbers are subtracted, as most books write them, so a recipe's `a1` and `a2` go in as they are once every number is divided by the recipe's `a0`. The defaults pass the input unchanged.

**The numbers do not follow the sample rate.** The same five numbers give a different filter at 44.1 kHz than at 48 kHz: the cutoff moves in proportion to the sample rate. To get a cutoff in hertz, compute the numbers for your sample rate. For a low-pass at frequency `f` and quality `Q`, with `fs` the sample rate, the Audio EQ Cookbook gives:

```text
w = 2π f / fs    α = sin(w) / (2 Q)    a0 = 1 + α
Forward 0 = (1 - cos w) / 2 / a0     Back 1 = -2 cos w / a0
Forward 1 = (1 - cos w) / a0         Back 2 = (1 - α) / a0
Forward 2 = (1 - cos w) / 2 / a0
```

**Stability.** Some settings would make the filter grow without limit. The module keeps both poles within a radius of 0.9999 every sample, and the inspector shows Held stable while it does. A held filter still rings or swells, often loudly, for about 10,000 samples, but it never runs away. [Poles, zeros, and the biquad](../learn/poles-and-zeros.md) explains why.

Turning a knob glides over 10 ms. A cable into a coefficient's input is not smoothed, so it can change the filter at audio rate: small moves of Back 1 sweep the poles' frequency.

## Example patch

A saw through the cookbook's 1 kHz low-pass at Q 0.707, computed for 48 kHz, and down 6 dB, since a low-pass rounds the saw's edges into peaks above its own.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Cookbook Low-Pass"),
    modules: [
        PatchModule(id: 1, kind: "core.osc.oscillator@1", label: Some("Saw"), params: {"shape": "Saw", "octave": -2}),
        PatchModule(id: 2, kind: "core.filter.biquad@1", params: {"forward0": 0.00392, "forward1": 0.00783, "forward2": 0.00392, "back1": -1.81534, "back2": 0.831}),
        PatchModule(id: 3, kind: "core.level.amplifier@1", params: {"gain": 0.5}),
        PatchModule(id: 4, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "out"), to: (2, "in")),
        PatchCable(from: (2, "out"), to: (3, "in")),
        PatchCable(from: (3, "out"), to: (4, "in")),
    ],
)
```

## See also

- [Poles, zeros, and the biquad](../learn/poles-and-zeros.md)
- [Multimode Filter](core.filter.multimode.md)
- [Slope Filter](core.filter.slope.md)
