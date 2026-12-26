# Note Repeat

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Repeats notes as fading echoes, at a steady rate while held, or faster or slower each time like a bouncing ball.

| | |
|---|---|
| ID | `core.note.repeat` |
| Version | 1 |
| Family | Notes and pitch |
| Category | Note |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **Pitch** (`pitch`) | pitch | 0 | The pitch of each input voice's note. 0 is middle C. |
| **Gate** (`gate`) | gate | 0 | Each rising edge starts a note on this input voice. Nothing plays without a cable here. |
| **Velocity** (`velocity`) | modulation | 1 | The velocity of each input voice's note, from 0 to 1. |
| **Pressure** (`pressure`) | modulation | 0 | The pressure of each input voice's note, from 0 to 1. It follows the note while it sounds. |
| **Timbre** (`timbre`) | modulation | 0 | The timbre of each input voice's note, from 0 to 1. It follows the note while it sounds. |
| **Level** (`level`) | modulation | 0 | The loudness of each output voice, patched back from its envelope, for Quietest stealing. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Pitch** (`pitch`) | pitch | bipolar | The pitch of this voice's note. 0 is middle C. |
| **Gate** (`gate`) | gate | unipolar | High while this voice holds a note. |
| **Velocity** (`velocity`) | modulation | unipolar | The velocity of this voice's note, from 0 to 1. |
| **Pressure** (`pressure`) | modulation | unipolar | The pressure of this voice's note, from 0 to 1. |
| **Timbre** (`timbre`) | modulation | unipolar | The timbre of this voice's note, from 0 to 1. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Pattern** (`pattern`) | Echo, Roll, or Bounce | Echo | Echo: a set number of repeats. Roll: repeats while the key is held. Bounce: each gap is Ratio times the last. |
| **Time mode** (`time_mode`) | Seconds or Notes | Seconds | Seconds: Time sets the gap. Notes: Note does, at the tempo. |
| **Time** (`time`) | 0.01 to 2 s, logarithmic | 0.25 s | The gap between repeats. |
| **Note length** (`note`) | 4 bars, 4 bars dotted, 4 bars triplet, 2 bars, 2 bars dotted, 2 bars triplet, 1 bar, 1 bar dotted, 1 bar triplet, 1/2, 1/2 dotted, 1/2 triplet, 1/4, 1/4 dotted, 1/4 triplet, 1/8, 1/8 dotted, 1/8 triplet, 1/16, 1/16 dotted, 1/16 triplet, 1/32, 1/32 dotted, or 1/32 triplet | 1/8 | The gap between repeats, as a note length at the tempo when the key is pressed. |
| **Repeats** (`repeats`) | 1 to 16, whole numbers | 4 | How many repeats each note gets. |
| **Repeat velocity** (`repeat_velocity`) | 0 to 1 (shown as 0% to 100%) | 70% | Each repeat's velocity, as a share of the one before. |
| **Ratio** (`ratio`) | 0.5 to 2 | 0.75 | Each gap is this many times the last. |
| **Scale steps** (`scale_steps`) | -7 to 7, whole numbers | 0 | How many notes of the scale each repeat moves from the one before. |
| **Gate length** (`gate_length`) | 0.05 to 1 (shown as 5% to 100%) | 50% | How much of a gap each repeat lasts. |
| **Scale** (`scale`) | Patch or Own | Patch | Patch: scale steps follow the patch's scale. Own: this module's own scale, over the patch tuning. |
| **Voices** (`voices`) | 1 to 16, whole numbers | 8 | Number of simultaneous voices. |
| **Mode** (`mode`) | Oldest, Quietest, Legato, or Retrigger | Oldest | How notes steal voices, or how a single voice articulates notes. |

## Panel

18 by 15 grid units.

- Note picture face, with handles on **Time** (`time`), **Note length** (`note`)
- Select: **Pattern** (`pattern`)
- Two-way box: **Time mode** (`time_mode`)
- Select: **Mode** (`mode`)
- Number: **Repeats** (`repeats`)
- Number: **Scale steps** (`scale_steps`)
- Number: **Voices** (`voices`)
- Knob: **Time** (`time`)
- Select: **Note length** (`note`)
- Knob: **Gate length** (`gate_length`)
- Knob: **Ratio** (`ratio`)
- Knob: **Repeat velocity** (`repeat_velocity`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Put it between a note source and a synth to repeat each note as new notes: an echo you can play into, a drum roll, or a ball that bounces to rest.

- **Pattern** Echo plays **Repeats** copies a gap apart, each softer by **Repeat velocity**. Roll repeats at full velocity while the key is down and stops when it comes up. Bounce is Echo with each gap **Ratio** times the last: below 1 the copies speed up, above 1 they slow down.
- **Time mode** sets the gap in seconds, or as a note length at the tempo.
- **Scale steps** moves each copy along the scale from the one before, so 1 climbs a scale and −2 falls in thirds. It follows the patch scale, or the module's own with Scale set to Own in the inspector.
- **Gate length** is how much of a gap each copy lasts.
- Every copy is a note of its own on its own voice, so give it enough **Voices** for the copies that overlap.

## Example patch

A bouncing ball: each note from the keyboard comes back eight times, faster each time, and a step higher in the scale.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Bouncing notes"),
    modules: [
        PatchModule(id: 1, kind: "core.io.midi-note@1"),
        PatchModule(id: 2, kind: "core.note.repeat@1", params: {"pattern": "Bounce", "time": 0.3, "repeats": 8, "ratio": 0.75, "repeat_velocity": 0.8, "scale_steps": 1, "gate_length": 0.3}),
        PatchModule(id: 3, kind: "core.osc.oscillator@1", label: Some("Sine")),
        PatchModule(id: 4, kind: "core.mod.envelope@1", params: {"attack": 0.002, "decay": 0.2, "sustain": 0.0, "release": 0.1}),
        PatchModule(id: 5, kind: "core.level.amplifier@1", params: {"gain": 0.25}),
        PatchModule(id: 6, kind: "core.voice.merge@1"),
        PatchModule(id: 7, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "pitch"), to: (2, "pitch")),
        PatchCable(from: (1, "gate"), to: (2, "gate")),
        PatchCable(from: (1, "velocity"), to: (2, "velocity")),
        PatchCable(from: (2, "pitch"), to: (3, "pitch")),
        PatchCable(from: (2, "gate"), to: (4, "gate")),
        PatchCable(from: (3, "out"), to: (5, "in")),
        PatchCable(from: (4, "out"), to: (5, "level")),
        PatchCable(from: (5, "out"), to: (6, "in")),
        PatchCable(from: (6, "out"), to: (7, "in")),
    ],
)
```

## See also

- [Note effects spec](../design/note-effects.md#note-repeat-mt-note-04)
- [Note Variation](core.note.variation.md)
- [Voices and polyphony](../learn/voices-and-polyphony.md)
