# Attractor

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

A point that moves on a strange attractor, Lorenz's or Hénon's, and never repeats or leaves the shape. Chaos moves it from still, through cycles, into chaos.

| | |
|---|---|
| ID | `core.pattern.attractor` |
| Version | 1 |
| Family | Modulation |
| Category | Pattern |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **Phase** (`phase`) | phase | own phase | Drives the system: Lorenz moves on as the phase moves, and Hénon takes one step each time it wraps. With no cable, it runs its own phase at Rate. A cable replaces it. |
| **Reset** (`reset`) | gate | transport reset | A rising edge puts the point back at its start, so the same path plays again. With no cable, the transport's return to bar 1 resets it. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **X** (`x`) | modulation | bipolar | The first coordinate: which lobe Lorenz is on, or Hénon's x. |
| **Y** (`y`) | modulation | bipolar | The second coordinate: Lorenz's y, or Hénon's y. |
| **Z** (`z`) | modulation | bipolar | Lorenz's height, which peaks once per turn. Hénon's map has two coordinates, so Z is 0 for it. |
| **Side** (`side`) | gate | unipolar | High while X is above 0: which lobe Lorenz is on, or which half Hénon is in. |
| **Step** (`step`) | gate | unipolar | Fires at each peak of Lorenz's Z, the sequence Lorenz studied, or at each step of Hénon's map. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **System** (`system`) | Lorenz or Hénon | Lorenz | Lorenz: a flow in three coordinates with two lobes. Hénon: a map in two coordinates that takes one step per cycle of the phase. |
| **Rate** (`rate`) | 0.01 to 20 Hz, logarithmic | 0.5 Hz | The own phase's rate: about one turn round a Lorenz lobe, or one Hénon step, per cycle. Ignored while a phase cable is connected. |
| **Chaos** (`chaos`) | 0 to 1 (shown as 0% to 100%) | 100% | From a still point, through cycles, into chaos. Lorenz's ρ runs from 14 to 28 and Hénon's a from 0.2 to 1.4; 100% is the setting each paper used. |

## Panel

12 by 18 grid units.

- State space face
- Two-way box: **System** (`system`)
- Knob: **Rate** (`rate`)
- Knob: **Chaos** (`chaos`)
- Light: **Step** (`step`): Flashes at each step event: a peak of Lorenz's Z, or a step of Hénon's map.

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

A point moves on a strange attractor: a shape it circles for ever without ever taking the same path twice. **System** picks the shape. **Lorenz** is a flow in three coordinates with two lobes, like a figure of eight seen from above, and the point swaps lobes at moments no one can foretell. **Hénon** is a map in two coordinates: it jumps to a new point once per cycle of the phase, so it suits stepped melodies.

**Chaos** is the main control. Low, the point settles and stays still. Raise it and it settles into a repeating cycle (Hénon passes through cycles of 2, 4, and 8), then into chaos. At 100% each system runs with the settings from its author's paper.

The picture shows the shape itself, faint, with the last stretch of the point's path bright over it and a white dot where the point is now. Turn **Chaos** and watch the shape change with it.

**X**, **Y**, and **Z** are the point's coordinates. Hénon has only two, so its **Z** is 0. **Side** is high while the point is on the right-hand lobe or half. **Step** fires at each peak of Lorenz's Z, or at each Hénon step: a rhythm that never repeats.

With **Phase** unpatched, the point moves at **Rate**. Patch a clock's phase in to lock it to the beat: Hénon then takes one step per beat. **Reset** puts the point back at its start, and with no cable the transport's return to bar 1 does it, so the same path plays from the top every time.

## Example patch

A melody from Lorenz's X, with a note at each peak of Z.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Strange Melody"),
    modules: [
        PatchModule(id: 1, kind: "core.clock.transport@1"),
        PatchModule(id: 2, kind: "core.pattern.attractor@1", params: {"rate": 1.0}),
        PatchModule(id: 3, kind: "core.level.depth-offset@1", params: {"depth": 0.2}),
        PatchModule(id: 4, kind: "core.pitch.quantise@1"),
        PatchModule(id: 5, kind: "core.osc.oscillator@1", label: Some("Sine")),
        PatchModule(id: 6, kind: "core.mod.envelope@1", params: {"mode": "AD", "attack": 0.005, "decay": 0.3}),
        PatchModule(id: 7, kind: "core.level.amplifier@1", params: {"gain": 0.3}),
        PatchModule(id: 8, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (2, "x"), to: (3, "in")),
        PatchCable(from: (3, "out"), to: (4, "in")),
        PatchCable(from: (4, "out"), to: (5, "pitch")),
        PatchCable(from: (2, "step"), to: (6, "gate")),
        PatchCable(from: (5, "out"), to: (7, "in")),
        PatchCable(from: (6, "out"), to: (7, "level")),
        PatchCable(from: (7, "out"), to: (8, "in")),
    ],
)
```

## See also

- [Living systems](../design/living-systems.md#attractor-mt-mod-06)
- [Wandering Particle](core.phys.wandering-particle.md)
