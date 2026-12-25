# Phase Generator

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

A phase generator: a ramp from 0 to 1 at a pitch, to share between oscillators or to bend. With a cable in Phase, it follows that phase, and Reset restarts only this copy.

| | |
|---|---|
| ID | `core.phase.generator` |
| Version | 1 |
| Family | Time and rhythm |
| Category | Phase |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **Pitch** (`pitch`) | pitch | 0 | Sets the frequency. 0 is middle C, and +0.1 is one octave up. With a cable in Phase, 0 is the speed of that phase, and +0.1 is twice as fast. |
| **Phase** (`phase`) | phase | own phase | A phase to follow. With no cable, the module runs its own phase at the pitch. |
| **Reset** (`reset`) | gate | 0 | A rising edge sets the phase back to 0. A phase it follows does not move. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Phase** (`phase`) | phase | unipolar | A ramp from 0 up to 1, once per cycle. |
| **Trigger** (`trigger`) | gate | unipolar | Fires at the start of each cycle, and on each reset. |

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
- Light: **Fired** (`fired`): Flashes each time the trigger fires.

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use Phase when a phase should be shared or shaped. It makes a ramp from 0 to 1 that repeats at the pitch's frequency. Every oscillator already runs a phase of its own, so a single oscillator does not need one.

Patch Phase into the phase input of several oscillators and they stay exactly in step. Put Phase Shift, Phase Ratio, or another phase module between Phase and an oscillator to bend the wave. Tune and Octave shift the pitch, and a rising edge on Reset starts the ramp again. **Trigger** fires at the start of each cycle.

## Follow another phase

Patch a phase into **Phase**, and this module follows it instead of running by itself. **Reset** then restarts only this copy: everything else that reads the same phase goes on. Use it when a part of a patch should start again at a moment you choose, such as a slow sweep that restarts when the chorus begins. For a sweep over the bar, patch Transport's **Bar phase** into **Phase**.

**Pitch**, **Tune**, and **Octave** still set the speed, next to the phase it follows. With all three at 0, it runs at the same speed. One octave up is twice as fast. An octave turned up while it plays stays off the source's start until the next reset. For a ratio such as 3 to 2 that stays locked, use [Phase Ratio](core.phase.ratio.md).

A phase from a module with no trigger beside it, such as the LFO, gets one here: patch it into **Phase**, and take **Trigger**.

## Which phase source?

- **A pitch:** Phase, this module.
- **A slow rate in Hz:** the **Phase** output of [LFO](core.mod.lfo.md).
- **A note length, such as 1/4:** [Clock](core.clock.clock.md).
- **The bar or the beat:** [Transport](core.clock.transport.md), or no cable. Many phase inputs follow the bar by themselves.
- **Triggers from somewhere else:** [Clock to Phase](core.phase.from-clock.md).
- **Another phase, with a start of its own:** Phase, with that phase patched in.

## Example patch

Drives both a sine oscillator and a saw oscillator from a single phase source.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Dual Oscillator Phase"),
    modules: [
        PatchModule(id: 1, kind: "core.phase.generator@1"),
        PatchModule(id: 2, kind: "core.osc.oscillator@1", label: Some("Sine")),
        PatchModule(id: 3, kind: "core.osc.oscillator@1", label: Some("Saw"), params: {"shape": "Saw"}),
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
