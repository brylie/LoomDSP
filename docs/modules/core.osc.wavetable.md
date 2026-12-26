# Wavetable

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Plays a wavetable from its list at the pitch, clean on high notes, with Position picking the cycle. A Phase cable drives it, Phase mod moves where it reads, and a Phase Generator in front of it restarts it.

| | |
|---|---|
| ID | `core.osc.wavetable` |
| Version | 1 |
| Family | Sources |
| Category | Oscillator |
| Fills roles | [Sound source](core.role.source.md) |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **Pitch** (`pitch`) | pitch | 0 | Sets the frequency. 0 is middle C, and +0.1 is one octave up. Ignored while a phase cable is connected. |
| **Phase** (`phase`) | phase | own phase | Position in the wave, from 0 to 1. With no cable, the oscillator runs its own phase at the pitch. A cable replaces it. |
| **Phase mod** (`phase_mod`) | modulation | 0 | Adds to where the wave is read, in cycles: 1 is one whole cycle. Patch a modulator here for FM tones. Unlike Pitch, a smooth modulator, such as a sine, keeps the pitch. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Out** (`out`) | audio | bipolar | The wave, as the table holds it. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Tune** (`tune`) | -48 to 48 st | 0 st | Shifts the pitch in semitones. Ignored while a phase cable is connected. |
| **Octave** (`octave`) | -10 to 10 oct, whole numbers | 0 oct | Shifts the pitch in octaves. Ignored while a phase cable is connected. |
| **Position** (`position`) | 0 to 1 | 0 | Which wave of the table plays: 0 is the first, 1 the last, and between them two neighbours are mixed. |

## Panel

11 by 10 grid units.

- Waveform face, with handles on **Position** (`position`)
- Knob: **Tune** (`tune`)
- Number: **Octave** (`octave`)
- Knob: **Position** (`position`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use Wavetable for tones that change their colour over time: pads that open slowly, basses that move from soft to bright, or leads that sweep through their harmonics.

Choose a table in its Table list. Basic holds four simple waves, from a sine to a square. Harmonics adds one harmonic at a time across 64 frames. Pulse width narrows a pulse across 64 frames. The face shows the table's waves one behind another, with the one you hear in white. Drag the bar on the rail through them, or turn Position: it chooses the wave, and between two it mixes the neighbours. So a slow LFO or an envelope on Position sweeps the tone smoothly. High notes stay clean, because each frame has a softer copy for higher pitches.

Patch a pitch into it and it plays, at middle C with nothing connected. Tune and Octave shift the pitch. A cable into Phase replaces its own phase, as on the other oscillators, and Phase mod moves where the wave is read, for FM tones.

This version plays its own tables only. Loading an audio file as a table comes in a later version, once audio files can state their rights.

## Example patch

Sweeps the Harmonics table from one harmonic to many and back, twice a bar, an octave below middle C. The LFO moves Position with no cable, from its middle to each end.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Harmonic Sweep"),
    modules: [
        PatchModule(id: 1, kind: "core.osc.wavetable@1", params: {"octave": -1, "position": 0.5}, data: {
            "table": Buffer(builtin: "harmonics"),
        }),
        PatchModule(id: 2, kind: "core.mod.lfo@1", params: {"rate_mode": "Notes", "cycles": 2, "shape": "Triangle"}),
        PatchModule(id: 3, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "out"), to: (3, "in")),
    ],
    modulation: [
        PatchModulation(source: (2, "out"), target: (1, "position"), depth: 0.5),
    ],
)
```

## See also

- [Wavetables](../design/wavetables.md)
- [LFO](core.mod.lfo.md), whose Wavetable shape reads the same tables
- [Phase and cycles](../learn/phase-and-cycles.md)
