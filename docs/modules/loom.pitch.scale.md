# Scale and Tuning

<!-- Generated from the module's descriptor by `loom modules --markdown`. Edit the descriptor, not this part. -->

Holds the patch's tuning and up to eight scales, and switches the active scale on a trigger. Pitch modules set to follow the patch scale use it on the same sample.

| | |
|---|---|
| ID | `loom.pitch.scale` |
| Version | 1 |
| Family | Notes and pitch |
| Category | Pitch |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **Next** (`next`) | gate | 0 | In Step mode, each rising edge moves to the next scale, and after the last back to the first. |
| **Select** (`select`) | modulation | 0 | In Select mode, picks the scale: 0 to 1 spans the scales from the first to the last. |
| **Reset** (`reset`) | gate | 0 | In Step mode, a rising edge goes back to the first scale. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Root** (`root`) | pitch | bipolar | The pitch of the active scale's root in the octave from middle C up. |
| **Changed** (`changed`) | gate | unipolar | Fires on the sample the active scale changes. |
| **Scale** (`scale`) | modulation | unipolar | The active scale as a whole number: 0 for the first, up to 7 for the eighth. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Tuning** (`tuning`) | 5 equal, 7 equal, 12 equal, 17 equal, 19 equal, 22 equal, 24 equal, 31 equal, 41 equal, 53 equal, Just 5-limit, or Just 7-limit | 12 equal | How the octave is divided: into equal steps, or by the ratios of a just set. |
| **Mode** (`mode`) | Step or Select | Step | Step: each trigger on Next moves to the next scale. Select: the Select input picks the scale. |
| **Scales** (`scales`) | 1 to 8, whole numbers | 1 | How many of the eight stored scales the module switches between. |
| **Root 1** (`root1`) | 0 to 63, whole numbers | 0 | The root of scale 1, as a step of the tuning from 0. |
| **Root 2** (`root2`) | 0 to 63, whole numbers | 0 | The root of scale 2, as a step of the tuning from 0. |
| **Root 3** (`root3`) | 0 to 63, whole numbers | 0 | The root of scale 3, as a step of the tuning from 0. |
| **Root 4** (`root4`) | 0 to 63, whole numbers | 0 | The root of scale 4, as a step of the tuning from 0. |
| **Root 5** (`root5`) | 0 to 63, whole numbers | 0 | The root of scale 5, as a step of the tuning from 0. |
| **Root 6** (`root6`) | 0 to 63, whole numbers | 0 | The root of scale 6, as a step of the tuning from 0. |
| **Root 7** (`root7`) | 0 to 63, whole numbers | 0 | The root of scale 7, as a step of the tuning from 0. |
| **Root 8** (`root8`) | 0 to 63, whole numbers | 0 | The root of scale 8, as a step of the tuning from 0. |

## Panel

9 by 5 grid units.

- Select: **Tuning** (`tuning`)
- Select: **Mode** (`mode`)
- Knob: **Scales** (`scales`)

<!-- Hand-written notes go below this line. `loom modules --markdown` keeps them. -->

## When to use it

A patch has one Scale and Tuning module. It holds the patch's tuning and up to eight scales, and says which scale is active. Modules that follow the patch scale read it without cables, on the same sample it changes.

- **Tuning** sets how the octave is divided for the whole patch: 12 equal steps, another number of equal steps, or a just set. See [Equal divisions and just intonation](../learn/equal-divisions-and-just-intonation.md).
- **Step** mode: each trigger on **Next** moves to the next scale, and **Reset** goes back to the first. A reset and a next on the same sample give the first scale.
- **Select** mode: the **Select** input picks the scale, from the first at 0 to the last near 1.
- **Root** gives the active root as a pitch, so a drone or a bass can follow the key. **Changed** fires when the scale changes.
- The module runs as one voice: a bundle on **Next** gives one active scale.

## Example patch

Changes key every bar: the Transport's bar trigger steps between two scales, rooted on C and on G, and a sine plays the root on each beat.

```ron
Patch(
    version: 1,
    metadata: Metadata(name: "Key change every bar"),
    modules: [
        PatchModule(id: 1, kind: "loom.clock.transport@1", params: {"tempo": 96}),
        PatchModule(id: 2, kind: "loom.pitch.scale@1", params: {"scales": 2, "root2": 7}),
        PatchModule(id: 3, kind: "loom.osc.sine@1"),
        PatchModule(id: 4, kind: "loom.env.envelope@1", params: {"attack": 0.005, "decay": 0.3, "sustain": 0, "release": 0.1}),
        PatchModule(id: 5, kind: "loom.level.amp@1"),
        PatchModule(id: 6, kind: "loom.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "bar"), to: (2, "next")),
        PatchCable(from: (2, "root"), to: (3, "pitch")),
        PatchCable(from: (1, "beat"), to: (4, "gate")),
        PatchCable(from: (3, "out"), to: (5, "in")),
        PatchCable(from: (4, "out"), to: (5, "level")),
        PatchCable(from: (5, "out"), to: (6, "in")),
    ],
)
```

## See also

- [Scale and tuning](../design/scale-and-tuning.md)
- [Equal divisions and just intonation](../learn/equal-divisions-and-just-intonation.md)
- [Transport](loom.clock.transport.md)
