# Dynamics

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Compresses, limits, expands, gates, or ducks a signal, with a sidechain that can come from another signal.

| | |
|---|---|
| ID | `core.fx.dynamics` |
| Version | 2 |
| Family | Filters and effects |
| Category | Effect |
| Fills roles | [Effect](core.role.effect.md) |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **In** (`in`) | audio, stereo | 0 | The signal to process. |
| **Sidechain** (`sidechain`) | audio | 0 | When connected, sets the level instead of the input. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Out** (`out`) | audio, stereo | bipolar | The processed signal. |
| **Factor** (`factor`) | modulation | unipolar | The factor applied to the signal: 1 when nothing is reduced. It leaves out make-up, match, output, and mix, to drive anything else. |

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
| **Make-up** (`make_up`) | Manual, Auto, or Match | Manual | Manual leaves the level to Output. Auto make-up, in Compress only, turns the result up by what the curve takes off a 0 dB input, at most 24 dB. Match follows the loudness of the input, so you compare the sound and not the level. |
| **Output** (`output`) | 0 to 15.848932 (shown as −∞ to +24.0 dB) | 0.0 dB | The level after everything else. |
| **Mix** (`mix`) | 0 to 1 | 1 | 0 is the input alone, and 1 is the processed signal alone. |

## Panel

18 by 17 grid units.

- Transfer curve face, with handles on **Threshold** (`threshold`), **Ratio** (`ratio`)
- Meter: **Reduction** (`reduction`): How far the gain has fallen.
- Select: **Mode** (`mode`)
- Two-way box: **Detect** (`detect`)
- Select: **Make-up** (`make_up`)
- Knob: **Threshold** (`threshold`)
- Knob: **Ratio** (`ratio`)
- Knob: **Knee** (`knee`)
- Knob: **Range** (`range`)
- Knob: **Attack** (`attack`)
- Knob: **Hold** (`hold`)
- Knob: **Release** (`release`)
- Knob: **Mix** (`mix`)
- Knob: **Output** (`output`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use Dynamics to change how loud and quiet parts of a sound compare. Pick a **Mode** first, and the knobs that it does not use hide themselves:

- **Compress:** turns loud parts down, to even out a voice or a bass.
- **Limit:** lets nothing past the threshold.
- **Expand:** turns quiet parts down, to push noise back.
- **Gate:** closes between sounds.
- **Duck:** turns the sound down while another one plays. Cable a kick into **Sidechain** to make room for it.

**Try this:** play drums, and drag the knee on the curve down and to the left. The white dot shows where each hit lands, and the meter shows how far it is turned down. Then set Make-up to Match, to hear the change without the drop in level.

## Example patch

A held saw that ducks on each note, with an envelope as the key.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Ducked Saw"),
    modules: [
        PatchModule(id: 1, kind: "core.io.midi-note@1"),
        PatchModule(id: 2, kind: "core.osc.oscillator@1", label: Some("Saw"), params: {"shape": "Saw"}),
        PatchModule(id: 3, kind: "core.mod.envelope@1", params: {"mode": "AD", "decay": 0.3}),
        PatchModule(id: 4, kind: "core.fx.dynamics@2", params: {"mode": "Duck", "threshold": -30, "range": 18, "release": 0.2}),
        PatchModule(id: 5, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "gate"), to: (3, "gate")),
        PatchCable(from: (2, "out"), to: (4, "in")),
        PatchCable(from: (3, "out"), to: (4, "sidechain")),
        PatchCable(from: (4, "out"), to: (5, "in")),
    ],
)
```

## Why it works this way

- **Attack always means that the sound got louder,** and Release that it got quieter, in every mode. You can think about the sound, and not about which way the gain moves.
- **The times may seem long.** Each one is the time to cover about 63% of the way. Some tools count from 10% to 90%, so 10 ms here is about 22 ms there. Set them by ear.
- **If a gate closes between words, or a duck pumps, turn Hold up.** It waits that long before it lets go.
- **Match is for comparing.** It follows the loudness slowly, so it undoes some of the work. When you have chosen, go back to Manual or Auto make-up.
- **Limit does not protect your speakers or your ears.** It shapes a sound inside the patch, and Match and Output come after it. [Output safety](../learn/output-safety.md) protects you, at the end of the patch.
- **Factor lets one sound move anything.** It carries the same gain, from 0 to 1, for other modules to use.

[How a dynamics processor hears a level](../learn/dynamics-detection.md) explains the ideas, and the [design](../design/dynamics-eq-crossover.md#dynamics-mt-dyn-01) has every rule.

## See also

- [Crossover](core.filter.crossover.md), to work on the lows and the highs apart
- [EQ](core.filter.eq.md)
