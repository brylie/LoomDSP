# Crossover

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Splits a signal into two or three frequency bands that sum to a flat level.

| | |
|---|---|
| ID | `core.filter.crossover` |
| Version | 1 |
| Family | Filters and effects |
| Category | Filter |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **In** (`in`) | audio | 0 | The signal to split. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Low** (`low`) | audio | bipolar | The frequencies below the lower split. |
| **Mid** (`mid`) | audio | bipolar | The frequencies between the splits. Silent with two bands. |
| **High** (`high`) | audio | bipolar | The frequencies above the upper split. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Bands** (`bands`) | Two or Three | Three | How many bands it makes. |
| **Low split** (`low_split`) | 20 to 16000 Hz, logarithmic | 200 Hz | Where the low band ends. |
| **High split** (`high_split`) | 40 to 20000 Hz, logarithmic | 2000 Hz | Where the high band starts. It stays at or above the low split. |

## Panel

11 by 15 grid units.

- Response curve face, with handles on **Low split** (`low_split`), **High split** (`high_split`)
- Two-way box: **Bands** (`bands`)
- Knob: **Low split** (`low_split`)
- Knob: **High split** (`high_split`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use the Crossover to treat the lows, the middle, and the highs of a sound in different ways. Compress only the bass, or add echoes only to the highs. Send each band through its own effect, and then mix them together again.

**Try this:** patch High through a [Delay](core.fx.delay.md), and mix it with Low and Mid. The highs echo, and the bass stays clear.

## Example patch

Noise split in three, with only the low and high bands sent on, so the middle is gone.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Noise Without Its Middle"),
    modules: [
        PatchModule(id: 1, kind: "core.osc.noise@1"),
        PatchModule(id: 2, kind: "core.filter.crossover@1", params: {"low_split": 300, "high_split": 3000}),
        PatchModule(id: 3, kind: "core.mix.crossfade@1"),
        PatchModule(id: 4, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "out"), to: (2, "in")),
        PatchCable(from: (2, "low"), to: (3, "a")),
        PatchCable(from: (2, "high"), to: (3, "b")),
        PatchCable(from: (3, "out"), to: (4, "in")),
    ],
)
```

## Why it works this way

- **Mix the bands together, and the sound is balanced as before.** No frequency gets louder or quieter.
- **But do not mix them with the dry sound.** The splits turn the phase, so the two would cancel in places and leave dips.
- **With two bands, only Low split works.** The Mid output is then silent.
- **The splits cannot cross.** If you put High split below Low split, both use Low split.

The [design](../design/dynamics-eq-crossover.md#crossover-mt-filter-07) has every rule.

## See also

- [Dynamics](core.fx.dynamics.md), to compress one band
- [EQ](core.filter.eq.md), when a change of level is enough
- [Mixer](core.mix.mixer.md), to put the bands together
