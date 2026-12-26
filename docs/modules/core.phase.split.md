# Phase Split

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Divides each cycle of a phase into equal parts, and gives each part a phase of its own that runs from 0 to 1 across it. With no cable it splits the bar.

| | |
|---|---|
| ID | `core.phase.split` |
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
| **Part number** (`part_number`) | phase | unipolar | The part as a count: 0 in the first, then up by 1 / Parts for each. |
| **Phase 1** (`phase1`) | phase | unipolar | From 0 to 1 across the first part of the cycle, and 0 outside it. Always in use. |
| **Phase 2** (`phase2`) | phase | unipolar | From 0 to 1 across the second part of the cycle, and 0 outside it. Always in use. |
| **Phase 3** (`phase3`) | phase | unipolar | From 0 to 1 across the third part of the cycle, and 0 outside it. In use while Parts is 3 or more; 0 otherwise. |
| **Phase 4** (`phase4`) | phase | unipolar | From 0 to 1 across the fourth part of the cycle, and 0 outside it. In use while Parts is 4 or more; 0 otherwise. |
| **Phase 5** (`phase5`) | phase | unipolar | From 0 to 1 across the fifth part of the cycle, and 0 outside it. In use while Parts is 5 or more; 0 otherwise. |
| **Phase 6** (`phase6`) | phase | unipolar | From 0 to 1 across the sixth part of the cycle, and 0 outside it. In use while Parts is 6 or more; 0 otherwise. |
| **Phase 7** (`phase7`) | phase | unipolar | From 0 to 1 across the seventh part of the cycle, and 0 outside it. In use while Parts is 7 or more; 0 otherwise. |
| **Phase 8** (`phase8`) | phase | unipolar | From 0 to 1 across the eighth part of the cycle, and 0 outside it. In use while Parts is 8 or more; 0 otherwise. |
| **Trigger** (`trigger`) | gate | unipolar | Fires at the start of each part. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Parts** (`parts`) | 2 to 8, whole numbers | 4 | How many equal parts each cycle has. Outputs past this number stay at 0. |

## Panel

11 by 14 grid units.

- Phase ring face, with handles on **Parts** (`parts`)
- Number: **Parts** (`parts`)
- Light: **Fired** (`fired`): Flashes each time the trigger fires.

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use Phase Split to give each part of a cycle its own phase. With Parts 4 on the bar, Phase 1 runs from 0 to 1 across the first beat and reads 0 for the rest of the bar, Phase 2 across the second beat, and so on. Part phase runs across whichever part plays now, and Part number says which part that is, as a count Step Select can read. **Trigger** fires as each part starts.

Drive a different voice, envelope, or shape from each part, or use one part's phase to play something only in that part of the bar.

## Example patch

A noise hit on the third beat of each bar only. Phase 2 runs across the second beat and drops to 0 as the third beat starts, and a Phase Generator that follows it fires its **Trigger** on that drop. It also fires once on its first frame, where Phase 2 starts at 0.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Third Beat"),
    modules: [
        PatchModule(id: 1, kind: "core.clock.transport@1"),
        PatchModule(id: 2, kind: "core.phase.split@1", params: {"parts": 4}),
        PatchModule(id: 7, kind: "core.phase.generator@1"),
        PatchModule(id: 3, kind: "core.mod.envelope@1", params: {"mode": "AD", "attack": 0.001, "decay": 0.08}),
        PatchModule(id: 4, kind: "core.osc.noise@1"),
        PatchModule(id: 5, kind: "core.level.amplifier@1", params: {"gain": 0.3}),
        PatchModule(id: 6, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (2, "phase2"), to: (7, "phase")),
        PatchCable(from: (7, "trigger"), to: (3, "gate")),
        PatchCable(from: (4, "out"), to: (5, "in")),
        PatchCable(from: (3, "out"), to: (5, "level")),
        PatchCable(from: (5, "out"), to: (6, "in")),
    ],
)
```

## See also

- [Phase and cycles](../learn/phase-and-cycles.md)
- [Phase Ratio](core.phase.ratio.md)
