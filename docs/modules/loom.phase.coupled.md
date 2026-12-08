# Coupled Phases

<!-- Generated from the module's descriptor by `loom modules --markdown`. Edit the descriptor, not this part. -->

Four phases at their own rates that pull one another forward each time one wraps. With no pull they drift apart; with more, they fall into step.

| | |
|---|---|
| ID | `loom.phase.coupled` |
| Version | 1 |
| Family | Time and rhythm |
| Category | Phase |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **Reset** (`reset`) | gate | 0 | A rising edge puts every phase back at its start, which the seed picks. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Phase 1** (`phase1`) | phase | unipolar | This phase, from 0 to 1. Each firing of another phase pulls it forward. |
| **Phase 2** (`phase2`) | phase | unipolar | This phase, from 0 to 1. Each firing of another phase pulls it forward. |
| **Phase 3** (`phase3`) | phase | unipolar | This phase, from 0 to 1. Each firing of another phase pulls it forward. |
| **Phase 4** (`phase4`) | phase | unipolar | This phase, from 0 to 1. Each firing of another phase pulls it forward. |
| **Fire 1** (`fire1`) | gate | unipolar | Fires each time this phase wraps, on its own or pulled over the top by another. |
| **Fire 2** (`fire2`) | gate | unipolar | Fires each time this phase wraps, on its own or pulled over the top by another. |
| **Fire 3** (`fire3`) | gate | unipolar | Fires each time this phase wraps, on its own or pulled over the top by another. |
| **Fire 4** (`fire4`) | gate | unipolar | Fires each time this phase wraps, on its own or pulled over the top by another. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Rate** (`rate`) | 0.01 to 20 Hz, logarithmic | 1 Hz | The middle rate of the four phases, in cycles per second. |
| **Spread** (`spread`) | 0 to 100% | 20% | How far the four rates differ. Each phase's rate is the Rate times 1 plus this share times its own offset, from -1/2 to 1/2, which the seed picks. |
| **Pull** (`pull`) | 0 to 100% | 20% | How hard each firing pulls the other phases forward. A phase late in its cycle moves most, so enough pull brings them into step. |
| **Seed** (`seed`) | 1 to 65535, whole numbers | 1 | Picks each phase's rate offset and start. The same seed gives the same pattern. |

## Panel

12 by 5 grid units.

- Knob: **Rate** (`rate`)
- Knob: **Spread** (`spread`)
- Knob: **Pull** (`pull`)
- Light: **Fired 1** (`fired1`): Flashes each time this phase fires.
- Light: **Fired 2** (`fired2`): Flashes each time this phase fires.
- Light: **Fired 3** (`fired3`): Flashes each time this phase fires.
- Light: **Fired 4** (`fired4`): Flashes each time this phase fires.

<!-- Hand-written notes go below this line. `loom modules --markdown` keeps them. -->
