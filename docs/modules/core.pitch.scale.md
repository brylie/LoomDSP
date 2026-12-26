# Scale and Tuning

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Holds the patch's tuning and up to eight scales, and switches the active scale on a trigger. Pitch modules that follow the patch scale use the new scale on the same sample.

| | |
|---|---|
| ID | `core.pitch.scale` |
| Version | 1 |
| Family | Notes and pitch |
| Category | Pitch |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **Trigger** (`trigger`) | gate | 0 | In Step mode, each rising edge moves to the next scale, and after the last back to the first. The first after the start or a reset stays on scale 1. |
| **Select** (`select`) | modulation | 0 | In Select mode, picks the scale. 0 is the first. With N scales, 1 / N is the second, and so on. |
| **Reset** (`reset`) | gate | transport reset | In Step mode, a rising edge goes back to the first scale, and the next trigger stays there, even on the same sample. With no cable, the transport's return to bar 1 resets it. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Root** (`root`) | pitch | bipolar | The pitch of the active scale's root in the octave from middle C up. |
| **Changed** (`changed`) | gate | unipolar | Gives a one-sample pulse when the active scale changes. |
| **Scale** (`scale`) | modulation | unipolar | The active scale, as a phase. 0 is the first. With N scales, 1 / N is the second, and so on. A Selector with N inputs picks the one of the same number. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Tuning** (`tuning`) | 5 equal, 7 equal, 12 equal, 17 equal, 19 equal, 22 equal, 24 equal, 31 equal, 41 equal, 53 equal, Just 5-limit, Just 7-limit, or Imported | 12 equal | How the octave is divided. Equal steps, or a just set: ratios of small whole numbers, pure in one key (5-limit or 7-limit). Imported plays a Scala file; import one in the inspector first. |
| **Mode** (`mode`) | Step or Select | Step | Step: each rising edge at Trigger moves to the next scale. Select: the Select input picks the scale. |
| **Scales** (`scales`) | 1 to 8, whole numbers | 1 | How many of the eight stored scales the module switches between. |
| **Root 1** (`root1`) | 0 to 63, whole numbers | 0 | The first note of scale 1, as a number of steps up from the tuning's first note. In 12 equal, 0 is C and 7 is G. A number past the last step is held to the last step. |
| **Root 2** (`root2`) | 0 to 63, whole numbers | 0 | The first note of scale 2, as a number of steps up from the tuning's first note. In 12 equal, 0 is C and 7 is G. A number past the last step is held to the last step. |
| **Root 3** (`root3`) | 0 to 63, whole numbers | 0 | The first note of scale 3, as a number of steps up from the tuning's first note. In 12 equal, 0 is C and 7 is G. A number past the last step is held to the last step. |
| **Root 4** (`root4`) | 0 to 63, whole numbers | 0 | The first note of scale 4, as a number of steps up from the tuning's first note. In 12 equal, 0 is C and 7 is G. A number past the last step is held to the last step. |
| **Root 5** (`root5`) | 0 to 63, whole numbers | 0 | The first note of scale 5, as a number of steps up from the tuning's first note. In 12 equal, 0 is C and 7 is G. A number past the last step is held to the last step. |
| **Root 6** (`root6`) | 0 to 63, whole numbers | 0 | The first note of scale 6, as a number of steps up from the tuning's first note. In 12 equal, 0 is C and 7 is G. A number past the last step is held to the last step. |
| **Root 7** (`root7`) | 0 to 63, whole numbers | 0 | The first note of scale 7, as a number of steps up from the tuning's first note. In 12 equal, 0 is C and 7 is G. A number past the last step is held to the last step. |
| **Root 8** (`root8`) | 0 to 63, whole numbers | 0 | The first note of scale 8, as a number of steps up from the tuning's first note. In 12 equal, 0 is C and 7 is G. A number past the last step is held to the last step. |

## Panel

14 by 14 grid units.

- Select: **Tuning** (`tuning`)
- Step grid: **Scale notes** (`scales`), lanes Scale, Scale, Scale, Scale, Scale, Scale, Scale, Scale
- Two-way box: **Mode** (`mode`)
- Number: **Scales** (`scales`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

A patch has one Scale and Tuning module. It holds the patch's tuning and up to eight scales, and says which scale is active. Modules that follow the patch scale read it without cables, on the same sample it changes.

The [Pitch Quantiser](core.pitch.quantise.md) follows the patch scale. A new scale holds all the notes of the tuning. Click a note on the tile's keys grid to turn it on or off. The tile shows the active scale. With **Scales** at 2 or more, edit another one in the grid's larger view: click the two small arrows beside the grid, then pick the scale from the list. The [Wandering in Key](../../patch-library/patches/wandering-in-key.ron) example has two scales to try.

- **Tuning** sets how the octave is divided for the whole patch: 12 equal steps, another number of equal steps, or a just set. See [Equal divisions and just intonation](../learn/equal-divisions-and-just-intonation.md).
- **Step** mode: each rising edge at **Trigger** moves to the next scale, and **Reset** goes back to the first. After the start or a reset, the first trigger stays on scale 1 and the second moves to scale 2, as on every module a clock moves one step at a time. A new patch stays on scale 1 at its first trigger, and so does a reset and a trigger on the same sample.
- **Select** mode: the **Select** input picks the scale. The range 0 to 1 is split into equal parts, one for each scale.
- **The notes of a scale are counted from the tuning's first note, not from the root.** In 12 equal, 0 is C. So D dorian is Root 2 with the notes 0, 2, 4, 5, 7, 9, 11 (the white keys), and E minor pentatonic is Root 4 with 2, 4, 7, 9, 11. Writing a scale's pattern from the root (0, 2, 3, 5, 7, 9, 10 for dorian) gives the right root but other notes.
- **Two patterns to start from,** in 12 equal: C major is Root 0 with 0, 2, 4, 5, 7, 9, 11, and C minor is Root 0 with 0, 2, 3, 5, 7, 8, 10.
- **Root** gives the active root as a pitch, so a drone or a bass can follow the key. **Changed** fires when the scale changes. The tile shows the active scale, from 1.
- Changing the Tuning keeps the root numbers, so 7 is G in 12 equal but another pitch in 19 equal.
- A cable with several voices on **Trigger** still gives one scale for the whole patch.

## Example patch

Changes key every bar: the Transport's bar trigger steps between two scales, rooted on C and on G, and a sine plays the root on each beat. It uses only the Root output. For a melody that follows the scale, see the Pitch Quantiser.

The bar trigger also fires on the first beat. That is the first trigger, so bar 1 plays scale 1, on C, and bar 2 moves to G. The Transport's **Jump** goes to **Reset**, so after a jump, such as a transport reset, the next bar plays C again. A stop and a start go on counting.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Key change every bar"),
    modules: [
        PatchModule(id: 1, kind: "core.clock.transport@1", params: {"tempo": 96}),
        PatchModule(id: 2, kind: "core.pitch.scale@1", params: {"scales": 2, "root2": 7}),
        PatchModule(id: 3, kind: "core.osc.oscillator@1", label: Some("Sine")),
        PatchModule(id: 4, kind: "core.mod.envelope@1", params: {"attack": 0.005, "decay": 0.3, "sustain": 0, "release": 0.1}),
        PatchModule(id: 5, kind: "core.level.amplifier@1"),
        PatchModule(id: 6, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "on_bar"), to: (2, "trigger")),
        PatchCable(from: (1, "jump"), to: (2, "reset")),
        PatchCable(from: (2, "root"), to: (3, "pitch")),
        PatchCable(from: (1, "on_beat"), to: (4, "gate")),
        PatchCable(from: (3, "out"), to: (5, "in")),
        PatchCable(from: (4, "out"), to: (5, "level")),
        PatchCable(from: (5, "out"), to: (6, "in")),
    ],
)
```

## See also

- [Scale and tuning](../design/scale-and-tuning.md)
- [Equal divisions and just intonation](../learn/equal-divisions-and-just-intonation.md)
- [Transport](core.clock.transport.md)
- [Pitch Quantiser](core.pitch.quantise.md)
