# EQ

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Shapes the balance of frequencies with two cuts, two shelves, and a mid band.

| | |
|---|---|
| ID | `core.filter.eq` |
| Version | 1 |
| Family | Filters and effects |
| Category | Filter |
| Fills roles | [Effect](core.role.effect.md) |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **In** (`in`) | audio | 0 | The signal to shape. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Out** (`out`) | audio | bipolar | The shaped signal. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Low cut** (`low_cut`) | 10 to 1000 Hz, logarithmic | 40 Hz | Removes what is below this frequency. |
| **Low slope** (`low_slope`) | Off, 12, or 24 | Off | How steep the low cut is, or Off. |
| **Low freq** (`low_freq`) | 20 to 2000 Hz, logarithmic | 120 Hz | The low shelf changes what is below this frequency. |
| **Low gain** (`low_gain`) | -24 to 24 dB | 0 dB | How much the low shelf raises or lowers. |
| **Mid freq** (`mid_freq`) | 40 to 16000 Hz, logarithmic | 1000 Hz | The centre of the mid band. |
| **Mid gain** (`mid_gain`) | -24 to 24 dB | 0 dB | How much the mid band raises or lowers at its centre. |
| **Mid Q** (`mid_q`) | 0.1 to 10, logarithmic | 1 | How narrow the mid band is. |
| **High freq** (`high_freq`) | 1000 to 20000 Hz, logarithmic | 8000 Hz | The high shelf changes what is above this frequency. |
| **High gain** (`high_gain`) | -24 to 24 dB | 0 dB | How much the high shelf raises or lowers. |
| **High cut** (`high_cut`) | 1000 to 20000 Hz, logarithmic | 16000 Hz | Removes what is above this frequency. |
| **High slope** (`high_slope`) | Off, 12, or 24 | Off | How steep the high cut is, or Off. |

## Panel

17 by 15 grid units.

- Response curve face, with handles on **Low cut** (`low_cut`), **Low freq** (`low_freq`), **Low gain** (`low_gain`), **Mid freq** (`mid_freq`), **Mid gain** (`mid_gain`), **High freq** (`high_freq`), **High gain** (`high_gain`), **High cut** (`high_cut`)
- Number: **Low cut** (`low_cut`)
- Number: **Low freq** (`low_freq`)
- Number: **Mid freq** (`mid_freq`)
- Number: **High freq** (`high_freq`)
- Number: **High cut** (`high_cut`)
- Select: **Low slope** (`low_slope`)
- Knob: **Low gain** (`low_gain`)
- Knob: **Mid gain** (`mid_gain`)
- Knob: **High gain** (`high_gain`)
- Select: **High slope** (`high_slope`)
- Knob: **Mid Q** (`mid_q`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use the EQ to clean a sound up, or to make room for another one. The sound goes through five sections:

- **Low cut** removes what is below it, such as rumble.
- **Low shelf** raises or lowers all the lows.
- **Mid** makes a bump or a dip around one frequency. Mid Q makes it narrower.
- **High shelf** raises or lowers all the highs.
- **High cut** removes what is above it, such as hiss.

**Try this:** set Mid gain to +12 dB, and move Mid freq until the part you do not like is at its worst. Then turn Mid gain down below 0, to take that part out.

## Example patch

A saw with its rumble cut, a dip in the middle, and a little more air.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "EQ on a Saw"),
    modules: [
        PatchModule(id: 1, kind: "core.io.midi-note@1"),
        PatchModule(id: 2, kind: "core.osc.oscillator@1", label: Some("Saw"), params: {"shape": "Saw"}),
        PatchModule(id: 3, kind: "core.filter.eq@1", params: {"low_slope": "24", "low_cut": 80, "mid_freq": 500, "mid_gain": -6, "high_gain": 4}),
        PatchModule(id: 4, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "pitch"), to: (2, "pitch")),
        PatchCable(from: (2, "out"), to: (3, "in")),
        PatchCable(from: (3, "out"), to: (4, "in")),
    ],
)
```

## Why it works this way

- **The cuts are off until you pick a slope.** So a new EQ changes nothing. With every gain at 0 and both cuts off, the sound passes through exactly.
- **A shelf has done half its work at its frequency.** The full gain comes a little further out.
- **There is one mid band.** For a second one, put another EQ after this one.
- **The curve shows what you hear.** Many digital filters are squeezed near the top of hearing. The mid band here keeps its shape, and the picture is drawn from the real filters.

[Filters near half the sample rate](../learn/filters-near-half-the-sample-rate.md) explains that squeeze, and the [design](../design/dynamics-eq-crossover.md#eq-mt-eq-01) has every rule.

## See also

- [Multimode Filter](core.filter.multimode.md), for a filter to play
- [Crossover](core.filter.crossover.md), to send the lows and the highs to different places
