# Coupled Phases

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Four phases at their own rates that pull one another forward each time one wraps. With no pull they drift apart; with more, they fall into step.

| | |
|---|---|
| ID | `core.phase.coupled` |
| Version | 1 |
| Family | Time and rhythm |
| Category | Phase |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **Reset** (`reset`) | gate | transport reset | A rising edge puts every phase back at its start, which the seed picks. With no cable, the transport's return to bar 1 resets it. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Phase 1** (`phase1`) | phase | unipolar | The first of the four phases, from 0 to 1. Each firing of another phase pulls it forward. |
| **Phase 2** (`phase2`) | phase | unipolar | The second of the four phases, from 0 to 1. Each firing of another phase pulls it forward. |
| **Phase 3** (`phase3`) | phase | unipolar | The third of the four phases, from 0 to 1. Each firing of another phase pulls it forward. |
| **Phase 4** (`phase4`) | phase | unipolar | The fourth of the four phases, from 0 to 1. Each firing of another phase pulls it forward. |
| **Fire 1** (`fire1`) | gate | unipolar | Fires each time this phase wraps, on its own or pulled over the top by another. |
| **Fire 2** (`fire2`) | gate | unipolar | Fires each time this phase wraps, on its own or pulled over the top by another. |
| **Fire 3** (`fire3`) | gate | unipolar | Fires each time this phase wraps, on its own or pulled over the top by another. |
| **Fire 4** (`fire4`) | gate | unipolar | Fires each time this phase wraps, on its own or pulled over the top by another. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Rate** (`rate`) | 0.01 to 20 Hz, logarithmic | 1 Hz | The middle rate of the four phases, in cycles per second. |
| **Spread** (`spread`) | 0 to 1 (shown as 0% to 100%) | 20% | How far apart the four rates are. At 0% all four run at Rate. At 20% they run from 10% below to 10% above it. The seed picks where each one falls. |
| **Pull** (`pull`) | 0 to 0.5 (shown as 0% to 50%) | 10% | How hard each firing pulls the other phases forward. A phase late in its cycle moves most, so enough pull brings them into step. |
| **Seed** (`seed`) | 1 to 65535, whole numbers | 1 | Picks each phase's rate offset and start. The same seed gives the same pattern. |

## Panel

11 by 12 grid units.

- Phase ring face
- Knob: **Rate** (`rate`)
- Knob: **Spread** (`spread`)
- Knob: **Pull** (`pull`)
- Light: **Fired 1** (`fired1`): Flashes each time this phase fires.
- Light: **Fired 2** (`fired2`): Flashes each time this phase fires.
- Light: **Fired 3** (`fired3`): Flashes each time this phase fires.
- Light: **Fired 4** (`fired4`): Flashes each time this phase fires.

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Four phases that each run at their own rate and nudge the others forward each time one wraps. **Rate** is their middle rate, **Spread** how far apart the four rates are, and **Pull** how hard each wrap nudges the rest. With no pull they drift past one another; with enough pull they fall into step and fire together. The face then says "Fire together". At high rates the phases can still run apart between their firings, because each keeps its own speed.

Patch the **Fire** outputs to four sounds to hear a rhythm that tightens and loosens on its own, or use the **Phase** outputs to drive oscillators and other phase modules. The most interesting place is near the edge, where they almost lock. A reset puts every phase back at its start, and the seed picks the starts and the rates.

## Example patch

Two notes that start apart and fall into step.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Falling Into Step"),
    modules: [
        PatchModule(id: 1, kind: "core.clock.transport@1"),
        PatchModule(id: 2, kind: "core.phase.coupled@1", params: {"rate": 3.0, "spread": 0.1, "pull": 0.15}),
        PatchModule(id: 3, kind: "core.mod.envelope@1", params: {"mode": "AD", "attack": 0.001, "decay": 0.1}),
        PatchModule(id: 4, kind: "core.mod.envelope@1", params: {"mode": "AD", "attack": 0.001, "decay": 0.1}),
        PatchModule(id: 5, kind: "core.osc.oscillator@1", label: Some("Sine")),
        PatchModule(id: 6, kind: "core.osc.oscillator@1", label: Some("Sine"), params: {"tune": 7.0}),
        PatchModule(id: 7, kind: "core.level.amplifier@1"),
        PatchModule(id: 8, kind: "core.level.amplifier@1"),
        PatchModule(id: 9, kind: "core.mix.mixer@1", params: {"level1": 0.3, "level2": 0.3}),
        PatchModule(id: 10, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (2, "fire1"), to: (3, "gate")),
        PatchCable(from: (2, "fire2"), to: (4, "gate")),
        PatchCable(from: (5, "out"), to: (7, "in")),
        PatchCable(from: (6, "out"), to: (8, "in")),
        PatchCable(from: (3, "out"), to: (7, "level")),
        PatchCable(from: (4, "out"), to: (8, "level")),
        PatchCable(from: (7, "out"), to: (9, "in1")),
        PatchCable(from: (8, "out"), to: (9, "in2")),
        PatchCable(from: (9, "out"), to: (10, "in")),
    ],
)
```

## See also

- [Coupled oscillators](../learn/coupled-oscillators.md)
- [Phase and cycles](../learn/phase-and-cycles.md)
- [Living systems](../design/living-systems.md#coupled-phases-mt-phase-10)
