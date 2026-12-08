# All-Pass

<!-- Generated from the module's descriptor by `loom modules --markdown`. Edit the descriptor, not this part. -->

A delay-based filter that passes every frequency at the same level but smears their timing. Chains of them build reverbs and diffusers.

| | |
|---|---|
| ID | `loom.filter.allpass` |
| Version | 1 |
| Family | Filters and effects |
| Category | Filter |
| Fills roles | [Effect](loom.role.effect.md) |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **In** (`in`) | audio | 0 | The signal to pass through the filter. |
| **Time** (`time`) | modulation | 0 | Adds to the delay time, in seconds. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Out** (`out`) | audio | bipolar | The all-pass filtered signal. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Time** (`time`) | 0.0001 to 0.2 s, logarithmic | 0.01 s | Delay time of the all-pass loop. |
| **Gain** (`gain`) | -0.95 to 0.95 | 0.5 | Feedback and feed-forward coefficient. 0 is a plain delay. |

## Panel

9 by 9 grid units.

- Taps face, with handles on **Time** (`time`)
- Knob: **Time** (`time`)
- Knob: **Gain** (`gain`)

<!-- Hand-written notes go below this line. `loom modules --markdown` keeps them. -->

## When to use it

Use All-Pass to blur the timing of a sound without changing its tone. It passes every frequency at the same level, but delays some more than others.

One All-Pass is subtle. Several in a chain, with different times, spread a short sound into a dense wash, which is how many reverbs start. Gain sets how strong the effect is; at 0 it is a plain delay.

## Example patch

Smears the phase of a pulse tone through an all-pass filter.

```ron
Patch(
    version: 1,
    metadata: Metadata(name: "Allpass Diffuser"),
    modules: [
        PatchModule(id: 1, kind: "loom.osc.pulse@1", params: {"width": 0.1}),
        PatchModule(id: 2, kind: "loom.filter.allpass@1", params: {"time": 0.02, "gain": 0.6}),
        PatchModule(id: 3, kind: "loom.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "out"), to: (2, "in")),
        PatchCable(from: (2, "out"), to: (3, "in")),
    ],
)
```

## See also

- [Delays and interpolation](../learn/delays-and-interpolation.md)
- [Delay](loom.fx.delay-line.md)
