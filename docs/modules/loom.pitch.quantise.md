# Pitch Quantiser

<!-- Generated from the module's descriptor by `loom modules --markdown`. Edit the descriptor, not this part. -->

Snaps a pitch to the nearest note of a scale: the patch scale, or its own. It holds a note until the input is clearly nearer another, and gives a pulse when the note changes.

| | |
|---|---|
| ID | `loom.pitch.quantise` |
| Version | 1 |
| Family | Notes and pitch |
| Category | Pitch |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **In** (`in`) | pitch | 0 | The pitch to snap. |
| **Trigger** (`trigger`) | gate | 0 | In On trigger mode, each rising edge snaps the input and holds it. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Out** (`out`) | pitch | bipolar | The snapped pitch, a note of the scale. With no note in the scale, the input as it is. |
| **Changed** (`changed`) | gate | unipolar | Gives a one-sample pulse when the output moves to another note. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Mode** (`mode`) | Continuous or On trigger | Continuous | Continuous: the output follows the input. On trigger: the input is snapped and held on each trigger. |
| **Scale** (`scale`) | Patch or Own | Patch | Patch follows the patch's active scale. Own uses this module's own scale, over the patch tuning. |
| **Root** (`root`) | 0 to 63, whole numbers | 0 | Where the module's own scale starts counting, as a step of the tuning. It does not move the notes. |

## Panel

6 by 4 grid units.

- Select: **Mode** (`mode`)
- Select: **Scale** (`scale`)

<!-- Hand-written notes go below this line. `loom modules --markdown` keeps them. -->

## When to use it

Put a pitch through it to keep it in key. A slow random walk, an LFO, or a hand on a knob becomes a melody that only plays notes of the scale.

- **Scale**: Patch follows the patch's [Scale and Tuning](loom.pitch.scale.md) module, and changes key on the same sample it does. Own keeps a scale of its own, which ignores the patch's key but still uses the patch tuning. A patch with no Scale and Tuning module is 12 equal, with every note in.
- **Continuous** mode follows the input. A note changes only once the input has passed the midpoint to the next note by a tenth of the gap, so a pitch that wobbles on a midpoint does not flutter between two notes.
- **On trigger** mode snaps the input on each rising edge of **Trigger** and holds it until the next. A key change between edges does not move the held note.
- **Changed** fires when the output moves to another note. Cable it to an envelope's gate, and each new note plays. Notes then fall where the input crosses into a new note, not on the beat.
- With no note in the scale, the output is the input as it is.
- Root does not move the notes. It says where Own's scale starts counting.

## Example patch

[Wandering in Key](../../examples/patches/wandering-in-key.ron): a random walk glides a little on each beat, and the quantiser snaps it to C major, then C minor on the next bar. Changed plays an AD envelope on each new note. Notes fall where the glide crosses into a new note, not on the beat.

The Transport's **Playing** gate goes to the Scale module's **Reset**, so bar 1 is always C major. A new Pitch Quantiser follows the patch scale, so it needs no setting.

```ron
Patch(
    version: 1,
    metadata: Metadata(name: "Wandering in Key"),
    modules: [
        PatchModule(id: 1, kind: "loom.clock.transport@1", params: {"tempo": 96}),
        PatchModule(id: 2, kind: "loom.pitch.scale@1", params: {"scales": 2}, data: {
            "scales": Pattern(lanes: [
                Steps(on: [0, 2, 4, 5, 7, 9, 11]),
                Steps(on: [0, 2, 3, 5, 7, 8, 10]),
            ]),
        }),
        PatchModule(id: 3, kind: "loom.rand.random@1", params: {"mode": 1, "step": 0.3, "glide": 0.4, "low": 0, "high": 0.1}),
        PatchModule(id: 4, kind: "loom.pitch.quantise@1"),
        PatchModule(id: 5, kind: "loom.env.envelope@1", params: {"mode": 1, "attack": 0.005, "decay": 0.4}),
        PatchModule(id: 6, kind: "loom.osc.saw@1"),
        PatchModule(id: 7, kind: "loom.filter.svf@1", params: {"cutoff": 1200, "resonance": 0.3}),
        PatchModule(id: 8, kind: "loom.level.amp@1", params: {"gain": 0.4}),
        PatchModule(id: 9, kind: "loom.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "bar"), to: (2, "next")),
        PatchCable(from: (1, "playing"), to: (2, "reset")),
        PatchCable(from: (1, "beat"), to: (3, "trigger")),
        PatchCable(from: (1, "jump"), to: (3, "reset")),
        PatchCable(from: (3, "out"), to: (4, "in")),
        PatchCable(from: (4, "out"), to: (6, "pitch")),
        PatchCable(from: (4, "changed"), to: (5, "gate")),
        PatchCable(from: (6, "out"), to: (7, "in")),
        PatchCable(from: (7, "lowpass"), to: (8, "in")),
        PatchCable(from: (5, "out"), to: (8, "level")),
        PatchCable(from: (8, "out"), to: (9, "in")),
    ],
)
```

## See also

- [Scale and Tuning](loom.pitch.scale.md)
- [Scale and tuning spec](../design/scale-and-tuning.md)
- [Pitch quantiser spec](../design/p2-modules.md#pitch-quantiser-mt-pitch-02)
- [Random](loom.rand.random.md)
