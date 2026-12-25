# Slope Detector

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Says whether a signal is rising, falling, or still, with a gate for each, and how fast it moves.

| | |
|---|---|
| ID | `core.mod.slope` |
| Version | 1 |
| Family | Modulation |
| Category | Modulation source |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **In** (`in`) | modulation | 0 | The signal to watch. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Rising** (`rising`) | gate | unipolar | High while the input rises faster than the threshold. |
| **Falling** (`falling`) | gate | unipolar | High while the input falls faster than the threshold. |
| **Still** (`still`) | gate | unipolar | High while the input neither rises nor falls. Exactly one gate is high. |
| **Slope** (`slope`) | modulation | bipolar | How fast the input moves, in units per second, smoothed. Positive while it rises. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Threshold** (`threshold`) | 0.001 to 100 /s, logarithmic | 0.1 /s | The slowest change, in units per second, that counts as rising or falling. A signal that goes from 0 to 1 in one second has a slope of 1 /s. |
| **Smoothing** (`smoothing`) | 0, or 1 ms to 1 s, logarithmic | 0.01 s | How long a change must last to count. Longer ignores noise and ripple. At 0 every sample counts. |

## Panel

7 by 3 grid units.

- Knob: **Threshold** (`threshold`)
- Knob: **Smoothing** (`smoothing`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use it to act on the way a signal moves rather than where it is. **Rising** is high while the input goes up, **Falling** while it goes down, and **Still** while it does neither; exactly one of the three is high at a time. So the attack and the release of an envelope can each start a sound, or an LFO can open one gate on its way up and another on its way down.

**Threshold** is the slowest change that counts as moving, in units per second. A gate opens when the slope passes it, and closes only when the slope falls below half of it, so a slope near the threshold does not make the gate flicker. **Smoothing** ignores ripple and noise shorter than its time. The **Slope** output gives the speed itself, in units per second.

## Example patch

A tone that sounds only while a slow LFO rises.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "On the Way Up"),
    modules: [
        PatchModule(id: 1, kind: "core.mod.lfo@1", params: {"rate": 0.5}),
        PatchModule(id: 2, kind: "core.mod.slope@1"),
        PatchModule(id: 3, kind: "core.osc.oscillator@1", label: Some("Sine")),
        PatchModule(id: 4, kind: "core.level.amplifier@1", params: {"gain": 0.25}),
        PatchModule(id: 5, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "out"), to: (2, "in")),
        PatchCable(from: (2, "rising"), to: (4, "level")),
        PatchCable(from: (3, "out"), to: (4, "in")),
        PatchCable(from: (4, "out"), to: (5, "in")),
    ],
)
```

## See also

- [Envelope](core.mod.envelope.md)
- [Compare](core.logic.compare.md)
- [Triggers and gates](../learn/triggers-and-gates.md)
