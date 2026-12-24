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

10 by 12 grid units.

- XY scope: the system's own state
- XY scope: the system's own state
- Select: **System** (`system`)
- Knob: **Tune** (`tune`)
- Number: **Octave** (`octave`)
- Knob: **Chaos** (`chaos`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Chaotic Source is an oscillator whose wave comes from a chaotic system. Patch a pitch into it and it plays the note, like a Saw or a Sine. Turn **Chaos** up and the tone changes in the way the system does: it splits into the octave below, then the octave below that, then spreads into noise around the note.

**System** picks what plays:

- **Logistic** steps the logistic map twice a cycle. At low Chaos it holds a cycle of 2, a square-like wave at the note. Past about 39% (r = 3.45) the cycle of 4 brings in the octave below; past about 49%, the cycle of 8 brings in the octave below that; from about 52% it is chaos, a band of noise around the note. Near 81% (r = 3.83) a cycle of 3 comes back for a moment: three steps make one period, so it plays a fifth below the note.
- **Hénon** is a map in two coordinates, stepped the same way. It doubles near 49% and is chaotic from about 64%. It sounds rougher than Logistic.
- **Lorenz** is a smooth flow round two lobes. Its orbits vary, so the pitch wobbles around the note, and the sound flips between the lobes. It is chaotic over the whole knob; Chaos changes how often it flips.
- **Stochastic** is a wave of 12 corners that take a random walk each cycle (Xenakis's dynamic stochastic synthesis). At 0% it is a fixed seeded shape; more Chaos lets the corners walk further, from a slow drift of the timbre to a rough, buzzing noise at the pitch. **Seed**, in the inspector, picks the shape and the walk.

**Y** is the system's second coordinate. Use it as a stereo partner for **Out**, or look at the scope: it draws Out against Y, as dots for the two maps and as a line for Lorenz and Stochastic.

**Sync** restarts the phase and the system at each wrap of another phase. The wave then repeats at that phase's rate, even in chaos, so Chaos becomes a choice of timbre. With no sync cable the system runs on, and each note is different.

## Example patch

A bass that breaks up: the logistic map at 45% (r = 3.5) is in its cycle of 4, so it plays the note with the octave below under it.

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

Turn Chaos up past 52% and the bass turns into a growl around the same note.

## See also

- [Oscillators](../design/oscillators.md#chaotic-source)
- [Living systems](../design/living-systems.md#at-audio-rate)
- [Attractor](core.pattern.attractor.md)
- [Iterated Map](core.pattern.iterated-map.md)
- [Noise](core.osc.noise.md)
