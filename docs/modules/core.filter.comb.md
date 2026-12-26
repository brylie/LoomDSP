# Comb Filter

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

A short tuned delay that boosts or cuts a series of harmonics; with feedback near 100% it rings like a string. The frequency input adds pitch: each +0.1 raises it one octave.

| | |
|---|---|
| ID | `core.filter.comb` |
| Version | 1 |
| Family | Filters and effects |
| Category | Filter |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **In** (`in`) | audio | 0 | The audio to filter. Noise or a short click makes a plucked tone. |
| **Frequency** (`frequency`) | pitch | 0 | Moves the frequency as pitch: each +0.1 raises it one octave. A note's pitch here tunes the comb to the note. |
| **Feedback** (`feedback`) | modulation | 0 | Adds to Feedback, as a share: +0.1 adds 10 points. Peaks only. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Out** (`out`) | audio | bipolar | The filtered audio. Its highest peak is at the input's level. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Form** (`form`) | Peaks or Notches | Peaks | Peaks boosts the harmonics of the frequency. Notches cuts between them. |
| **Frequency** (`frequency`) | 20 to 5000 Hz, logarithmic | 261.63 Hz | The fundamental of the harmonic series. |
| **Feedback** (`feedback`) | -1 to 1 (shown as −100% to 100%) | 90% | Peaks only. How strongly the echo is fed back. Near 100% it rings; below 0 the peaks move to the odd harmonics an octave down. |
| **Depth** (`depth`) | 0 to 1 (shown as 0% to 100%) | 100% | Notches only. How deep the notches are. At 100% they reach silence. |
| **Damping** (`damping`) | 0 to 1 (shown as 0% to 100%) | 0% | Darkens the echo, so the high harmonics fade first, as on a plucked string. |

## Panel

13 by 12 grid units.

- Response curve face, with handles on **Frequency** (`frequency`), **Feedback** (`feedback`), **Depth** (`depth`)
- Two-way box: **Form** (`form`)
- Knob: **Frequency** (`frequency`)
- Knob: **Feedback** (`feedback`)
- Knob: **Depth** (`depth`)
- Knob: **Damping** (`damping`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use the Comb Filter to give a sound a pitch. In Peaks it boosts the frequency and all its harmonics; with Feedback near 100% a short burst of noise rings on as a plucked string, and Damping makes the high harmonics fade first, as they do on a real string. Below 0 the peaks move to the odd harmonics an octave down, for a hollow, clarinet-like ring.

In Notches it cuts the frequencies between the harmonics instead. Sweep the frequency slowly for a flanger-like sound. Feedback works only in Peaks, and Depth only in Notches; the panel shows the one the form uses.

The Frequency knob stops at 5 kHz: higher, only a few harmonics are left below the top of hearing, and the comb sounds more like a tone control than a pitch. The frequency input can take it further, up to a third of the sample rate.

The highest peak is always at the input's level, so turning Feedback up makes the ring longer, not louder. The frequency input adds pitch at 0.1 per octave: with the knob at 261.6 Hz (middle C), a note's pitch tunes the comb to the note.

## Example patch

A plucked string from noise: each note opens a short burst of noise through an Amplifier, and the comb, tuned to the note, rings it out.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Noise String"),
    modules: [
        PatchModule(id: 1, kind: "core.io.midi-note@1"),
        PatchModule(id: 2, kind: "core.osc.noise@1"),
        PatchModule(id: 3, kind: "core.mod.envelope@1", params: {"mode": "AD", "attack": 0.001, "decay": 0.02}),
        PatchModule(id: 4, kind: "core.level.amplifier@1"),
        PatchModule(id: 5, kind: "core.filter.comb@1", params: {"frequency": 261.6, "feedback": 0.99, "damping": 0.4}),
        PatchModule(id: 6, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "gate"), to: (3, "gate")),
        PatchCable(from: (2, "out"), to: (4, "in")),
        PatchCable(from: (3, "out"), to: (4, "level")),
        PatchCable(from: (4, "out"), to: (5, "in")),
        PatchCable(from: (1, "pitch"), to: (5, "frequency")),
        PatchCable(from: (5, "out"), to: (6, "in")),
    ],
)
```

## See also

- [Pitch at 0.1 per octave](../learn/pitch.md)
- [Simple Delay](core.fx.simple-delay.md)
- [Low-Pass Gate](core.filter.low-pass-gate.md)
