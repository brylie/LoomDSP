# Phase Split

<!-- Generated from the module's descriptor by `loom modules --markdown`. Edit the descriptor, not this part. -->

Divides each cycle of a phase into equal parts, and gives each part a phase of its own that runs from 0 to 1 across it. With no cable it splits the bar.

| | |
|---|---|
| ID | `loom.phase.split` |
| Version | 1 |
| Family | Time and rhythm |
| Category | Phase |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **Phase** (`phase`) | phase | bar phase | The cycle to split. With no cable it follows the bar. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Part phase** (`part_phase`) | phase | unipolar | From 0 to 1 across whichever part plays now. |
| **Part** (`part`) | phase | unipolar | The part as a count: 0 in the first, then up by 1 / Parts for each. |
| **Phase 1** (`phase1`) | phase | unipolar | From 0 to 1 across this part of the cycle, and 0 outside it. |
| **Phase 2** (`phase2`) | phase | unipolar | From 0 to 1 across this part of the cycle, and 0 outside it. |
| **Phase 3** (`phase3`) | phase | unipolar | From 0 to 1 across this part of the cycle, and 0 outside it. |
| **Phase 4** (`phase4`) | phase | unipolar | From 0 to 1 across this part of the cycle, and 0 outside it. |
| **Phase 5** (`phase5`) | phase | unipolar | From 0 to 1 across this part of the cycle, and 0 outside it. |
| **Phase 6** (`phase6`) | phase | unipolar | From 0 to 1 across this part of the cycle, and 0 outside it. |
| **Phase 7** (`phase7`) | phase | unipolar | From 0 to 1 across this part of the cycle, and 0 outside it. |
| **Phase 8** (`phase8`) | phase | unipolar | From 0 to 1 across this part of the cycle, and 0 outside it. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Parts** (`parts`) | 2 to 8, whole numbers | 4 | How many equal parts each cycle has. Outputs past this number stay at 0. |

## Panel

11 by 7 grid units.

- Phase ring face
- Number: **Parts** (`parts`)

<!-- Hand-written notes go below this line. `loom modules --markdown` keeps them. -->
