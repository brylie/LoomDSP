# Phase

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

A phase generator: a ramp from 0 to 1 at a pitch, to share between oscillators or to bend.

| | |
|---|---|
| ID | `core.phase.generator` |
| Version | 1 |
| Family | Time and rhythm |
| Category | Phase |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **Pitch** (`pitch`) | pitch | 0 | Sets the frequency. 0 is middle C, and +0.1 is one octave up. |
| **Reset** (`reset`) | gate | 0 | A rising edge sets the phase back to 0. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Phase** (`phase`) | phase | unipolar | A ramp from 0 up to 1, once per cycle. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Tune** (`tune`) | -48 to 48 st | 0 st | Shifts the pitch in semitones. |
| **Octave** (`octave`) | -10 to 10 oct, whole numbers | 0 oct | Shifts the pitch in whole octaves. |

## Panel

11 by 7 grid units.

- Phase ring face
- Number: **Octave** (`octave`)
- Knob: **Tune** (`tune`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use Phase when a phase should be shared or shaped. It makes a ramp from 0 to 1 that repeats at the pitch's frequency. Every oscillator already runs a phase of its own, so a single oscillator does not need one.

Patch Phase into the phase input of several oscillators and they stay exactly in step. Put Phase Shift, Phase Scale, or another phase module between Phase and an oscillator to bend the wave. Tune and Octave shift the pitch, and a rising edge on Reset starts the ramp again.

## Which phase source?

- **A pitch:** Phase, this module.
- **A slow rate in Hz:** the **Phase** output of [LFO](core.mod.lfo.md).
- **A note length, such as 1/4:** [Clock](core.clock.clock.md).
- **The bar or the beat:** [Transport](core.clock.transport.md), or no cable. Many phase inputs follow the bar by themselves.
- **Triggers from somewhere else:** [Clock to Phase](core.phase.from-clock.md).

## Example patch

Drives both a sine oscillator and a saw oscillator from a single phase source.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Dual Oscillator Phase"),
    modules: [
        PatchModule(id: 1, kind: "core.phase.generator@1"),
        PatchModule(id: 2, kind: "core.osc.sine@1"),
        PatchModule(id: 3, kind: "core.osc.saw@1"),
        PatchModule(id: 4, kind: "core.mix.crossfade@1", params: {"mix": 0.5}),
        PatchModule(id: 5, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "phase"), to: (2, "phase")),
        PatchCable(from: (1, "phase"), to: (3, "phase")),
        PatchCable(from: (2, "out"), to: (4, "a")),
        PatchCable(from: (3, "out"), to: (4, "b")),
        PatchCable(from: (4, "out"), to: (5, "in")),
    ],
)
```

## See also

- [Phase and cycles](../learn/phase-and-cycles.md)
- [Oscillators](../design/oscillators.md)
- [Pitch at 0.1 per octave](../learn/pitch.md)
- [Reading a module face](../learn/reading-a-module-face.md)
