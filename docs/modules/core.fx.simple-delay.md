# Simple Delay

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

A delay line: it plays its input back after a set time, for echoes, chorus, and feedback. The time input adds seconds to the time knob.

| | |
|---|---|
| ID | `core.fx.simple-delay` |
| Version | 1 |
| Family | Filters and effects |
| Category | Effect |
| Fills roles | [Effect](core.role.effect.md) |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **In** (`in`) | audio | 0 | The signal to delay. |
| **Time** (`time`) | modulation | 0 | Adds to the delay time, in seconds. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Out** (`out`) | audio | bipolar | The delayed signal. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Time** (`time`) | 0.0001 to 2 s, logarithmic | 0.2 s | How long the signal is delayed. |
| **Quality** (`quality`) | Standard or High | Standard | How finely the delay reads between samples. High keeps a little more treble when the delay time moves, as in a chorus, flanger, or vibrato, and costs more CPU. Standard is fine for a fixed delay or a feedback loop. |

## Panel

11 by 11 grid units.

- Taps face, with handles on **Time** (`time`)
- Select: **Quality** (`quality`)
- Knob: **Time** (`time`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use Simple Delay to play a signal back later: an echo, a short slapback, or with a slow LFO on the time input, a chorus.

For repeating echoes, mix the output back into the input through a Mixer. The time input adds seconds to the Time knob.

Quality High helps on a sweeping or modulated delay where the treble matters, such as a chorus, a flanger, or a vibrato. Standard is fine for a fixed delay or a feedback comb, and uses less CPU.

## Example patch

Applies an echo delay to an envelope-shaped oscillator pulse.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Echo Delay"),
    modules: [
        PatchModule(id: 1, kind: "core.io.midi-note@1"),
        PatchModule(id: 2, kind: "core.osc.oscillator@1", label: Some("Triangle"), params: {"shape": "Triangle"}),
        PatchModule(id: 3, kind: "core.mod.envelope@1", params: {"attack": 0.01, "decay": 0.1, "sustain": 0, "release": 0.1}),
        PatchModule(id: 4, kind: "core.level.amplifier@1"),
        PatchModule(id: 5, kind: "core.fx.simple-delay@1", params: {"time": 0.25}),
        PatchModule(id: 6, kind: "core.mix.crossfade@1", params: {"mix": 0.4}),
        PatchModule(id: 7, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "pitch"), to: (2, "pitch")),
        PatchCable(from: (1, "gate"), to: (3, "gate")),
        PatchCable(from: (2, "out"), to: (4, "in")),
        PatchCable(from: (3, "out"), to: (4, "level")),
        PatchCable(from: (4, "out"), to: (5, "in")),
        PatchCable(from: (4, "out"), to: (6, "a")),
        PatchCable(from: (5, "out"), to: (6, "b")),
        PatchCable(from: (6, "out"), to: (7, "in")),
    ],
)
```

## See also

- [Delays and interpolation](../learn/delays-and-interpolation.md)
- [Feedback loops and the unit delay](../learn/feedback-loops.md)
