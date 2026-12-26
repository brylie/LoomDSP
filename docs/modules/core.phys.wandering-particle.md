# Wandering Particle

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Brownian motion: a particle that wanders smoothly between two walls: random pushes move it, and drag slows it. The seed makes it repeatable.

| | |
|---|---|
| ID | `core.phys.wandering-particle` |
| Version | 1 |
| Family | Modulation |
| Category | Physics |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **Reset** (`reset`) | gate | transport reset | A rising edge puts the particle back in the middle, at rest, and starts its pushes again from the seed. With no cable, the transport's return to bar 1 resets it. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Position** (`position`) | modulation | bipolar | Where the particle is, from -1 to 1. The walls turn it back at both ends. |
| **Velocity** (`velocity`) | modulation | bipolar | How fast the particle moves and which way, above 0 while it rises. 1/3 is moving at Speed, and 1 is three times Speed or faster. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Speed** (`speed`) | 0.01 to 10, logarithmic | 0.2 | How fast the particle typically moves, in units of position per second. The box is 2 units wide. |
| **Glide** (`glide`) | 0.01 to 10 s, logarithmic | 0.5 s | How long a direction lasts before drag and new pushes turn it. Short is jittery, long sweeps. |
| **Seed** (`seed`) | 1 to 65535, whole numbers | 1 | Picks the pushes. The same seed gives the same path. |

## Panel

6 by 3 grid units.

- Knob: **Speed** (`speed`)
- Knob: **Glide** (`glide`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

A particle that drifts at random, with weight. **Speed** is how far it typically moves in a second, and **Glide** is how long it keeps moving the same way, so a long glide gives slow, smooth swings and a short one a nervous jitter. It stays between -1 and 1 and bounces off the edges.

**Position** is the place, and **Velocity** how fast it moves and which way, which is useful as a second curve that changes sign at each turn. A reset puts the particle back in the middle at rest, and the seed makes the drift repeatable.

## Example patch

A pitch that drifts slowly around one note.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Drifting Tone"),
    modules: [
        PatchModule(id: 1, kind: "core.clock.transport@1"),
        PatchModule(id: 2, kind: "core.phys.wandering-particle@1", params: {"speed": 0.3, "glide": 1.0}),
        PatchModule(id: 3, kind: "core.level.depth-offset@1", params: {"depth": 0.1}),
        PatchModule(id: 4, kind: "core.osc.oscillator@1", label: Some("Sine")),
        PatchModule(id: 5, kind: "core.level.amplifier@1", params: {"gain": 0.3}),
        PatchModule(id: 6, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (2, "position"), to: (3, "in")),
        PatchCable(from: (3, "out"), to: (4, "pitch")),
        PatchCable(from: (4, "out"), to: (5, "in")),
        PatchCable(from: (5, "out"), to: (6, "in")),
    ],
)
```

## See also

- [Living systems](../design/living-systems.md#wandering-particle-mt-mod-08)
- [Repeatable randomness](../learn/repeatable-randomness.md)
- [Random](core.mod.random.md)
