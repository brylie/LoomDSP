# Dynamics

<!-- Generated from the module's descriptor by `loom modules --markdown`. Edit the descriptor, not this part. -->

Compresses, limits, expands, gates, or ducks a signal, with a sidechain that can come from another signal.

| | |
|---|---|
| ID | `loom.fx.dynamics` |
| Version | 2 |
| Family | Filters and effects |
| Category | Effect |
| Fills roles | [Effect](loom.role.effect.md) |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **In** (`in`) | audio, stereo | 0 | The signal to process. |
| **Sidechain** (`sidechain`) | audio | 0 | When connected, sets the level instead of the input. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Out** (`out`) | audio, stereo | bipolar | The processed signal. |
| **Factor** (`factor`) | modulation | unipolar | The factor applied to the signal: 1 when nothing is reduced. It leaves out match, output, and mix, to drive anything else. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Mode** (`mode`) | Compress, Limit, Expand, Gate, or Duck | Compress | What it does about the level. |
| **Threshold** (`threshold`) | -60 to 0 dB | -18 dB | The level where it starts to act. |
| **Ratio** (`ratio`) | 1 to 20, logarithmic | 4 | How strongly it acts past the threshold. |
| **Knee** (`knee`) | 0 to 24 dB | 6 dB | How gently it starts, as a width around the threshold. |
| **Range** (`range`) | 0 to 96 dB | 40 dB | The most the gain can fall. |
| **Attack** (`attack`) | 0.0001 to 0.2 s, logarithmic | 0.01 s | How fast the gain moves when the signal rises, as one time constant. |
| **Hold** (`hold`) | 0.001 to 2 s, logarithmic | 0.02 s | How long it stays as it is after the signal falls, before the release begins. |
| **Release** (`release`) | 0.01 to 2 s, logarithmic | 0.15 s | How fast the gain moves when the signal falls, as one time constant. |
| **Detect** (`detect`) | Peak or RMS | Peak | How it reads the level: each peak, or the average power. |
| **Match** (`match`) | Off or On | Off | Turns the result to the loudness of the input, so you compare the sound and not the level. |
| **Output** (`output`) | 0 to 15.848932 (shown as −∞ to +24.0 dB) | 0.0 dB | The level after everything else. |
| **Mix** (`mix`) | 0 to 1 | 1 | 0 is the input alone, and 1 is the processed signal alone. |

## Panel

15 by 14 grid units.

- Shape preview: **Curve** (`out`) (read-only)
- Meter: **Reduction** (`reduction`): How far the gain has fallen.
- Select: **Mode** (`mode`)
- Select: **Detect** (`detect`)
- Toggle: **Match** (`match`)
- Knob: **Threshold** (`threshold`)
- Knob: **Ratio** (`ratio`)
- Knob: **Knee** (`knee`)
- Knob: **Range** (`range`)
- Knob: **Attack** (`attack`)
- Knob: **Hold** (`hold`)
- Knob: **Release** (`release`)
- Knob: **Output** (`output`)
- Knob: **Mix** (`mix`)

<!-- Hand-written notes go below this line. `loom modules --markdown` keeps them. -->

## When to use it

Use Dynamics to even out a vocal, hold a peak down, clean up noise between phrases, or make room for a kick. Pick the mode first, and the knobs that do nothing in that mode hide themselves.

Watch the curve to see what the settings mean, and the meter to see how hard it works. Everything to the right of the threshold on the curve is where it compresses or limits, and everything to the left is where it expands or gates.

A cable on Side sets the level instead of the input. Duck with a kick on Side lowers a pad on each hit. The Gain output carries the same gain, from 0 to 1, so one detector can move anything else in a patch.

In Gate and Duck, Hold is how long it stays as it is after the signal falls. Turn it up if a gate closes between words, or if a duck pumps.

Attack and release always describe the signal. Attack is how fast it reacts when the signal rises, and release is how fast it reacts when the signal falls, in every mode. Limit has no Attack knob, because it always reacts at once when the signal rises. Each time is one time constant: the gain covers about 63% of the way, in dB, in that time. Some tools count from 10% to 90% instead, so 10 ms here is about 22 ms by that count. Set it by ear.

Turn on Match to hear the sound of a setting without its change in level. It is slow on purpose, and it is for comparing. Turn it off when you have chosen. It compares loudness with a simple version of the measure in ITU-R BS.1770: it keeps the standard's K-weighting, and averages with a one-pole filter over about 400 ms, where the standard averages blocks. So it is not a LUFS reading. It is not automatic make-up gain either.

Its output is always stereo, because both sides get one gain and the stereo image holds still. Limit has no lookahead, so it adds no delay, and a fast peak is turned down on its own sample, which can add some distortion. It has no true-peak mode either, so the signal between samples can pass the ceiling. Limit is for shaping sound in a patch, and is not a mastering limiter.

Limit's ceiling applies before Match, Output, and Mix, so leave Match off when a ceiling must hold. The ceiling shapes the sound. It does not protect your speakers or ears: output safety does that, at the end of the patch. [What a limiter's ceiling promises](../learn/dynamics-detection.md#what-a-limiters-ceiling-promises) explains why.

## Example patch

A held saw that ducks on each note, with an envelope as the key.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Ducked Saw"),
    modules: [
        PatchModule(id: 1, kind: "loom.io.midi-note@1"),
        PatchModule(id: 2, kind: "loom.osc.saw@1"),
        PatchModule(id: 3, kind: "loom.mod.envelope@1", params: {"mode": 1, "decay": 0.3}),
        PatchModule(id: 4, kind: "loom.fx.dynamics@2", params: {"mode": 4, "threshold": -30, "range": 18, "release": 0.2}),
        PatchModule(id: 5, kind: "loom.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "gate"), to: (3, "gate")),
        PatchCable(from: (2, "out"), to: (4, "in")),
        PatchCable(from: (3, "out"), to: (4, "sidechain")),
        PatchCable(from: (4, "out"), to: (5, "in")),
    ],
)
```

## See also

- [How a dynamics processor hears a level](../learn/dynamics-detection.md)
- [Output safety](../learn/output-safety.md)
- [Crossover](loom.filter.crossover.md)
- [EQ](loom.filter.eq.md)
