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

Use the Biquad to build a filter from five numbers that you computed or found in a book. For everyday work the [Multimode Filter](core.filter.multimode.md) or the [Slope Filter](core.filter.slope.md) is easier, because it has a cutoff knob.

The knobs are the five numbers of one formula. `x` is the input and `y` the output, now and one or two samples ago:

```text
y[n] = b0 x[n] + b1 x[n-1] + b2 x[n-2] - a1 y[n-1] - a2 y[n-2]
```

Forward 0 to Forward 2 are `b0` to `b2`, and Back 1 and Back 2 are `a1` and `a2`. The defaults pass the input unchanged.

**Try this:** play a full sound through it and set Forward 1 to -1. Each output is now the difference between two samples in a row, so the bass almost goes away. Keep the sound quiet, because the highest parts get twice as loud.

## Example patch

A saw through a 1 kHz low-pass, with numbers computed for 48 kHz.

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

## Why it works this way

- **A recipe goes in as it is.** Most books subtract the back numbers, and so does the module. If the recipe has an `a0`, divide every number by it first.
- **The cutoff moves with the sample rate.** The formula counts samples, not seconds. The numbers of a 1 kHz low-pass at 48 kHz make a 919 Hz one at 44.1 kHz. [The explainer](../learn/poles-and-zeros.md#why-the-numbers-ignore-the-sample-rate) has a recipe to compute them for your own rate.
- **It can get very loud, but it never runs away.** Some numbers would make the filter grow without end. The module holds them back, and the inspector shows "Held stable". The filter can still ring or swell loudly, so turn the level down before you experiment.
- **A cable acts at once.** A knob glides over 10 ms, but a cable can change the filter as fast as sound moves.

[Poles, zeros, and the biquad](../learn/poles-and-zeros.md) explains the ideas, and the [design](../design/filters.md#biquad-mt-filter-11) has every rule.

## See also

- [Multimode Filter](core.filter.multimode.md)
- [Slope Filter](core.filter.slope.md)
