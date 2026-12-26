# Pitch Math

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Moves a pitch by scale steps, octaves, semitones, or a ratio, adds a second pitch, and gives a pair spread around it.

| | |
|---|---|
| ID | `core.pitch.math` |
| Version | 1 |
| Family | Notes and pitch |
| Category | Pitch |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **Pitch** (`pitch`) | pitch | 0 | The pitch to move. 0 is middle C. |
| **Add** (`add`) | pitch | 0 | A second pitch added to the result, at 0.1 per octave. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Pitch** (`pitch`) | pitch | bipolar | The moved pitch. |
| **Low** (`low`) | pitch | bipolar | The pitch less half the spread. |
| **High** (`high`) | pitch | bipolar | The pitch plus half the spread. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Scale steps** (`scale_steps`) | -24 to 24, whole numbers | 0 | Moves the pitch along the scale by this many notes. |
| **Octave** (`octave`) | -4 to 4 oct, whole numbers | 0 oct | Moves the pitch by whole octaves. |
| **Semitones** (`semitones`) | -12 to 12 st, whole numbers | 0 st | Moves the pitch by semitones. |
| **Ratio top** (`ratio_top`) | 1 to 16, whole numbers | 1 | The top of a frequency ratio: 3 over 2 is a fifth. |
| **Ratio bottom** (`ratio_bottom`) | 1 to 16, whole numbers | 1 | The bottom of a frequency ratio: 3 over 2 is a fifth. |
| **Spread** (`spread`) | 0 to 1200 cents | 0 cents | How far apart the Low and High outputs are, centred on the pitch. |
| **Scale** (`scale`) | Patch or Own | Patch | Patch: scale steps follow the patch's scale. Own: this module's own scale, over the patch tuning. |

## Panel

15 by 10 grid units.

- Number line face
- Number: **Scale steps** (`scale_steps`)
- Number: **Octave** (`octave`)
- Number: **Semitones** (`semitones`)
- Number: **Ratio top** (`ratio_top`)
- Number: **Ratio bottom** (`ratio_bottom`)
- Knob: **Spread** (`spread`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Put a pitch through it to move it in ways a player means: a third up in key, an octave down, a just fifth, or a pair of pitches a few cents apart for a thick sound. It runs once per voice, so a whole chord moves at once.

- **Scale steps** move the pitch along the scale, so 2 steps make a third that stays in key: E becomes G in C major. Steps are counted from the note itself, and a note bent off the scale keeps its bend. With no Scale and Tuning module, every note of 12 equal is in, so a step is a semitone.
- **Scale**: Patch follows the patch's [Scale and Tuning](core.pitch.scale.md) module and moves with a key change on the same sample. Own keeps a scale of its own over the patch tuning, set in the patch file for now. A new Own scale has every note on.
- **Octave** and **Semitones** add whole octaves and semitones. **Ratio top** over **Ratio bottom** adds a frequency ratio: 3 over 2 is a just fifth, 5 over 4 a just third.
- **Add** sums a second pitch in, so an LFO or a Pitch Constant there moves every voice.
- **Low** and **High** are the pitch less and plus half the **Spread**, in cents. Two oscillators on them give a detuned pair.
- For keytracking, use [Depth and Offset](core.level.depth-offset.md) after a pitch, not this module.

## Example patch

A random melody snapped to C major, played on a saw, with Pitch Math adding a third above, as a detuned pair, over the root.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Thirds in key"),
    modules: [
        PatchModule(id: 1, kind: "core.clock.clock@2"),
        PatchModule(id: 2, kind: "core.pitch.scale@1", data: {
            "scales": Pattern(lanes: [
                Steps(on: [0, 2, 4, 5, 7, 9, 11]),
            ]),
        }),
        PatchModule(id: 3, kind: "core.mod.random@1", params: {"low": -0.05, "high": 0.1}),
        PatchModule(id: 4, kind: "core.pitch.quantise@1"),
        PatchModule(id: 5, kind: "core.pitch.math@1", params: {"scale_steps": 2, "spread": 12}),
        PatchModule(id: 6, kind: "core.osc.oscillator@1", label: Some("Saw"), params: {"shape": "Saw"}),
        PatchModule(id: 7, kind: "core.osc.oscillator@1", label: Some("Saw"), params: {"shape": "Saw"}),
        PatchModule(id: 8, kind: "core.osc.oscillator@1", label: Some("Saw"), params: {"shape": "Saw"}),
        PatchModule(id: 9, kind: "core.mix.mixer@1"),
        PatchModule(id: 10, kind: "core.mod.envelope@1", params: {"release": 0.4}),
        PatchModule(id: 11, kind: "core.level.amplifier@1", params: {"gain": 0.15}),
        PatchModule(id: 12, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "trigger"), to: (3, "trigger")),
        PatchCable(from: (3, "out"), to: (4, "in")),
        PatchCable(from: (4, "out"), to: (6, "pitch")),
        PatchCable(from: (4, "out"), to: (5, "pitch")),
        PatchCable(from: (5, "low"), to: (7, "pitch")),
        PatchCable(from: (5, "high"), to: (8, "pitch")),
        PatchCable(from: (6, "out"), to: (9, "in1")),
        PatchCable(from: (7, "out"), to: (9, "in2")),
        PatchCable(from: (8, "out"), to: (9, "in3")),
        PatchCable(from: (9, "out"), to: (11, "in")),
        PatchCable(from: (1, "gate"), to: (10, "gate")),
        PatchCable(from: (10, "out"), to: (11, "level")),
        PatchCable(from: (11, "out"), to: (12, "in")),
    ],
)
```

## See also

- [Note effects spec](../design/note-effects.md#pitch-math-mt-pitch-01)
- [Pitch Quantiser](core.pitch.quantise.md)
- [Scale and Tuning](core.pitch.scale.md)
- [Pitch](../learn/pitch.md)
