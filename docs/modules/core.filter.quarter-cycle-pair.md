# Quarter-Cycle Pair

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

A Hilbert pair: splits a signal into two outputs with the same level and a phase 90 degrees apart, for frequency shifting and for an envelope that does not ripple.

| | |
|---|---|
| ID | `core.filter.quarter-cycle-pair` |
| Version | 1 |
| Family | Filters and effects |
| Category | Filter |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **In** (`in`) | audio | 0 | The audio to split. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **0°** (`out0`) | audio | bipolar | The input, with its phase moved. |
| **90°** (`out90`) | audio | bipolar | The same, 90 degrees behind the 0° output at every frequency in the band. |
| **Envelope** (`envelope`) | modulation | unipolar | The input's amplitude, the length of the 0° and 90° outputs together, without the ripple of a rectifier. |

## Parameters

None.

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use the Quarter-Cycle Pair to build things that need two copies of a sound, a quarter of a cycle apart at every frequency:

- **A frequency shifter.** It moves every part of a sound by the same number of hertz, so a tone turns metallic or bell-like. The example patch is one.
- **A smooth envelope.** The Envelope output follows how loud the sound is, without the ripple that a simpler follower leaves.

**Try this:** play the example patch and turn up the Rate of the LFO, which is how far the sound moves. At 3 Hz the saw beats slowly. At 100 Hz it is no longer in tune with itself.

## Example patch

A frequency shifter: a saw moved up by 3 Hz, so its harmonics beat against each other. The Amplifier takes the result down 6 dB, since the peaks of the shifted saw no longer line up.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Frequency Shifter"),
    modules: [
        PatchModule(id: 1, kind: "core.osc.oscillator@1", label: Some("Saw"), params: {"shape": "Saw", "octave": -1}),
        PatchModule(id: 2, kind: "core.filter.quarter-cycle-pair@1"),
        PatchModule(id: 3, kind: "core.mod.lfo@1", params: {"rate": 3}),
        PatchModule(id: 4, kind: "core.math.multiply@1"),
        PatchModule(id: 5, kind: "core.math.multiply@1"),
        PatchModule(id: 6, kind: "core.math.subtract@1"),
        PatchModule(id: 7, kind: "core.level.amplifier@1", params: {"gain": 0.5}),
        PatchModule(id: 8, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "out"), to: (2, "in")),
        PatchCable(from: (2, "out0"), to: (4, "a")),
        PatchCable(from: (3, "out90"), to: (4, "b")),
        PatchCable(from: (2, "out90"), to: (5, "a")),
        PatchCable(from: (3, "out"), to: (5, "b")),
        PatchCable(from: (4, "out"), to: (6, "a")),
        PatchCable(from: (5, "out"), to: (6, "b")),
        PatchCable(from: (6, "out"), to: (7, "in")),
        PatchCable(from: (7, "out"), to: (8, "in")),
    ],
)
```

## Why it works this way

- **A frequency shift is not a pitch shift.** Harmonics at 100, 200, and 300 Hz become 110, 210, and 310 Hz. They no longer stand in simple ratios, so the ear hears a bell and not a note.
- **Subtract to shift up, and add to shift down.** Multiply 0° by a cosine and 90° by a sine first. The LFO's Out +90° and Out are that pair.
- **You may hear a faint copy that moves the other way,** at the very bottom and the very top. The quarter cycle is exact only from about 20 Hz up to near the top of hearing.
- **Mixed with the dry sound, either output sounds like a phaser.** Both have their phase moved, and neither is the input delayed.

The [design](../design/filters.md#quarter-cycle-pair-rules) has every rule.

## See also

- [LFO](core.mod.lfo.md)
- [All-Pass Stage](core.filter.all-pass-stage.md)
- [Phase and cycles](../learn/phase-and-cycles.md)
