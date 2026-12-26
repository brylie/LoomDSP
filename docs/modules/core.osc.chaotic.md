# Chaotic Source

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

A tone at the pitch from a chaotic system: two maps, Lorenz's flow, or a wandering wave. Chaos takes it from steady, through lower octaves, into noise.

| | |
|---|---|
| ID | `core.osc.chaotic` |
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
| **Sync** (`sync`) | phase | 0 | Hard sync. Patch another Phase here: each time it wraps, the phase and the system start again from the start, so the wave repeats at that phase's rate, even in chaos. Ignored while Phase has a cable. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Out** (`out`) | audio | bipolar | The system's first coordinate as audio, about -1 to 1, with its mean taken off. |
| **Y** (`y`) | audio | bipolar | The second coordinate: the map's last value, Hénon's or Lorenz's y, or the random wave a quarter of a cycle back. A partner for Out, for stereo or the scope. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Tune** (`tune`) | -48 to 48 st | 0 st | Shifts the pitch in semitones. Ignored while a phase cable is connected. |
| **Octave** (`octave`) | -10 to 10 oct, whole numbers | 0 oct | Shifts the pitch in octaves. Ignored while a phase cable is connected. |
| **System** (`system`) | Logistic, Hénon, Lorenz, or Stochastic | Logistic | Logistic and Hénon: maps stepped twice a cycle. Lorenz: a flow with two lobes, near the pitch. Stochastic: a wave whose corners walk at random each cycle. |
| **Chaos** (`chaos`) | 0 to 1 (shown as 0% to 100%) | 20% | From steady, through octaves below, into noise around the note. For Stochastic, how far the corners walk each cycle. |
| **Seed** (`seed`) | 1 to 65535, whole numbers | 1 | Picks Stochastic's wave and walk. The same seed gives the same sound. |

## Panel

14 by 12 grid units.

- XY scope: the system's own state
- XY scope: the system's own state
- Split picture face, with handles on **Chaos** (`chaos`)
- Select: **System** (`system`)
- Knob: **Tune** (`tune`)
- Number: **Octave** (`octave`)
- Knob: **Chaos** (`chaos`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use Chaotic Source for a tone that can break up. Patch a pitch into it and it plays the note, like an [Oscillator](core.osc.oscillator.md). Turn **Chaos** up and the tone drops an octave, then another, and then spreads into noise around the note.

**System** picks what plays:

- **Logistic:** a hollow tone, with clear steps on the way to noise.
- **Hénon:** the same way down, and rougher.
- **Lorenz:** a smooth tone that wobbles around the note. It is chaotic at every setting.
- **Stochastic:** a wave whose corners wander. It goes from a slow drift to a rough buzz, and **Seed** picks the wave.

With Logistic or Hénon, the picture on the right shows where the tone splits. Two lines are the note, four are the octave below, and a cloud of dots is noise. The upright line is Chaos: drag its handle.

**Try this:** with System at Logistic, hold a low note and turn Chaos up slowly from 20%. The octave below comes in at about 39%, the next one at about 49%, and noise from about 52%.

## Example patch

A bass that breaks up. It plays the note with the octave below under it. Turn Chaos up past 52%, and it becomes a growl around the same note.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Breaking Bass"),
    modules: [
        PatchModule(id: 1, kind: "core.osc.chaotic@1", params: {"octave": -2.0, "chaos": 0.45}),
        PatchModule(id: 2, kind: "core.level.amplifier@1", params: {"gain": 0.3}),
        PatchModule(id: 3, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "out"), to: (2, "in")),
        PatchCable(from: (2, "out"), to: (3, "in")),
    ],
)
```

## Why it works this way

- **Why octaves come in below.** At low Chaos the system repeats after two steps, which is one cycle of the note. Turn Chaos up and it takes four steps to repeat, then eight. Each time the wave is twice as long, and a wave twice as long sounds an octave lower.
- **The noise clears for a moment near 81%.** There the Logistic system repeats after three steps, and you hear a note a fifth lower.
- **Lorenz is never quite in tune.** Its cycles are not all the same length. That wobble is its sound.
- **Sync makes chaos repeat.** Each wrap of the phase you cable in starts the system again, so the noise becomes a steady tone, and Chaos changes its colour.
- **Y is the other half of the system.** Pan it against Out for a wide sound. The scope draws the two together.

[Oscillators](../design/oscillators.md#chaotic-source) has every rule.

## See also

- [Attractor](core.pattern.attractor.md), the same kind of system, slow enough to move a knob
- [Chaos Steps](core.pattern.chaos-steps.md)
- [Noise](core.osc.noise.md)
