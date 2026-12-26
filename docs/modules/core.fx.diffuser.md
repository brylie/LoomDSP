# Diffuser

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

An all-pass filter made with a delay: it passes every frequency at the same level but smears their timing. Chains of them build reverbs and diffusers.

| | |
|---|---|
| ID | `core.fx.diffuser` |
| Version | 1 |
| Family | Filters and effects |
| Category | Effect |
| Fills roles | [Effect](core.role.effect.md) |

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
| **Feedback** (`feedback`) | -0.95 to 0.95 (shown as −95% to 95%) | 50% | How much of the loop comes back, as a share that may be negative. It is fed forward too, so 0 is a plain delay. |
| **Quality** (`quality`) | Standard or High | Standard | How finely the all-pass reads between samples. High keeps a little more treble when the time moves, and costs more CPU. Standard is fine for a fixed time. |

## Panel

12 by 12 grid units.

- Taps face, with handles on **Time** (`time`), **Feedback** (`feedback`)
- Two-way box: **Quality** (`quality`)
- Knob: **Time** (`time`)
- Knob: **Feedback** (`feedback`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use Diffuser to blur the timing of a sound without changing its tone. It passes every frequency at the same level, but delays some more than others.

One Diffuser is subtle. Several in a chain, with different times, spread a short sound into a dense wash, which is how many reverbs start. Gain sets how strong the effect is; at 0 it is a plain delay.

Quality High helps when the time sweeps and the treble matters, as in a phaser-like wash. Standard is fine for a fixed time, as in most reverb chains, and uses less CPU.

## Example patch

Smears the phase of a pulse tone through an all-pass filter.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Allpass Diffuser"),
    modules: [
        PatchModule(id: 1, kind: "core.osc.oscillator@1", label: Some("Pulse"), params: {"shape": "Pulse", "width": 0.1}),
        PatchModule(id: 2, kind: "core.fx.diffuser@1", params: {"time": 0.02, "feedback": 0.6}),
        PatchModule(id: 3, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "out"), to: (2, "in")),
        PatchCable(from: (2, "out"), to: (3, "in")),
    ],
)
```

## See also

- [Delays and interpolation](../learn/delays-and-interpolation.md)
- [Delay](core.fx.simple-delay.md)
