# Simple Delay

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

A delay line: it plays its input back after a set time, for echoes, chorus, and feedback. The time is set in seconds or as a note at the tempo, and the time input adds seconds to it.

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
| **Time mode** (`time_mode`) | Seconds or Notes | Seconds | Whether the time is set in seconds or as a note at the tempo. |
| **Time** (`time`) | 0.0001 to 2 s, logarithmic | 0.2 s | How long the signal is delayed. |
| **Note length** (`note`) | 4 bars, 4 bars dotted, 4 bars triplet, 2 bars, 2 bars dotted, 2 bars triplet, 1 bar, 1 bar dotted, 1 bar triplet, 1/2, 1/2 dotted, 1/2 triplet, 1/4, 1/4 dotted, 1/4 triplet, 1/8, 1/8 dotted, 1/8 triplet, 1/16, 1/16 dotted, 1/16 triplet, 1/32, 1/32 dotted, or 1/32 triplet | 1/8 dotted | How long the signal is delayed, as a note at the tempo, up to 2 seconds. |
| **Quality** (`quality`) | Standard or High | Standard | How finely the delay reads between samples. High keeps a little more treble when the delay time moves, as in a chorus, flanger, or vibrato, and costs more CPU. Standard is fine for a fixed delay or a feedback loop. |

## Panel

13 by 11 grid units.

- Taps face, with handles on **Time** (`time`), **Note length** (`note`)
- Two-way box: **Time mode** (`time_mode`)
- Two-way box: **Quality** (`quality`)
- Knob: **Time** (`time`)
- Select: **Note length** (`note`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use Simple Delay to play a signal back later: an echo, a short slapback, or with a slow LFO on the time input, a chorus.

For repeating echoes, mix the output back into the input through a Mixer. The time input adds seconds to the Time knob.

For an echo in time with the music, set Time mode to Notes and pick a Note length: dotted, triplet, and plain notes, from 4 bars to 1/32. The echo then follows the tempo. The line keeps 2 seconds, so a longer note is held at 2 seconds. For longer echoes, use the [Delay](core.fx.delay.md). The time input adds seconds in both modes.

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
