# Pitch Quantiser

<!-- Generated from the module's descriptor by `loom modules --markdown`. Edit the descriptor, not this part. -->

Snaps a pitch to the nearest note of a scale, and pulses when the note changes.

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
| **Trigger** (`trigger`) | gate | 0 | Used in On trigger mode only: each rising edge snaps the input and holds the note until the next edge. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Out** (`out`) | pitch | bipolar | The snapped note, held until the input is clearly nearer another, or the input unchanged when the scale has no notes. |
| **Changed** (`changed`) | gate | unipolar | Gives a one-sample pulse when the output moves to another note. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Mode** (`mode`) | Continuous or On trigger | Continuous | Continuous: the output follows the input, snapped. On trigger: the output holds a note and changes only on a trigger. |
| **Scale** (`scale`) | Patch or Own | Patch | Patch: the notes follow the patch's scale. Own: this module's own notes, over the patch tuning, with every note on until you edit them. |

## Panel

6 by 4 grid units.

- Select: **Mode** (`mode`)
- Select: **Scale** (`scale`)

<!-- Hand-written notes go below this line. `loom modules --markdown` keeps them. -->

## When to use it

Put a pitch through it to keep it in key. A slow random walk, an LFO, or a hand on a knob becomes a melody that only plays notes of the scale.

- **Scale**: Patch follows the patch's [Scale and Tuning](loom.pitch.scale.md) module, and changes key on the same sample it does. Own keeps a scale of its own, which ignores the patch's key but still uses the patch tuning. A patch with no Scale and Tuning module is 12 equal, with every note in.
  The keys grid to edit Own's notes is not built yet, so they are set in the patch file. A new Own scale has every note on, so it snaps to every step of the tuning until its notes are edited.
- **Continuous** mode follows the input. A note changes only once the input has passed the midpoint to the next note by a tenth of the gap, so a pitch that wobbles on a midpoint does not flutter between two notes.
- **On trigger** mode snaps the input on each rising edge of **Trigger** and holds it until the next. A key change between edges does not move the held note.
- **Changed** fires when the output moves to another note. Cable it to an envelope's gate, and each new note plays. Notes then fall where the input crosses into a new note, not on the beat.
- If the scale has no notes, the output is the input, unchanged. Changed fires when notes come back.

## Example patch

[Wandering in Key](../../examples/patches/wandering-in-key.ron): a random walk glides a little on each beat, and the quantiser snaps it to C major, then C minor on the next bar. Changed plays an AD envelope on each new note.

The Transport's **Playing** gate goes to the Scale module's **Reset**, so bar 1 is always C major. A new Pitch Quantiser follows the patch scale, so it needs no setting.

```ron example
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
        PatchModule(id: 3, kind: "loom.mod.random@1", params: {"mode": 1, "walk_size": 0.3, "glide": 0.4, "low": 0, "high": 0.1}),
        PatchModule(id: 4, kind: "loom.pitch.quantise@1"),
        PatchModule(id: 5, kind: "loom.mod.envelope@1", params: {"mode": 1, "attack": 0.005, "decay": 0.4}),
        PatchModule(id: 6, kind: "loom.osc.saw@1"),
        PatchModule(id: 7, kind: "loom.filter.multimode@2", params: {"cutoff": 1200, "resonance": 0.0765223}),
        PatchModule(id: 8, kind: "loom.level.amplifier@1", params: {"gain": 0.4}),
        PatchModule(id: 9, kind: "loom.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "on_bar"), to: (2, "clock")),
        PatchCable(from: (1, "playing"), to: (2, "reset")),
        PatchCable(from: (1, "on_beat"), to: (3, "trigger")),
        PatchCable(from: (1, "jump"), to: (3, "reset")),
        PatchCable(from: (3, "out"), to: (4, "in")),
        PatchCable(from: (4, "out"), to: (6, "pitch")),
        PatchCable(from: (4, "changed"), to: (5, "gate")),
        PatchCable(from: (6, "out"), to: (7, "in")),
        PatchCable(from: (7, "low_pass"), to: (8, "in")),
        PatchCable(from: (5, "out"), to: (8, "level")),
        PatchCable(from: (8, "out"), to: (9, "in")),
    ],
)
```

## See also

- [Scale and Tuning](loom.pitch.scale.md)
- [Scale and tuning spec](../design/scale-and-tuning.md)
- [Pitch quantiser spec](../design/p2-modules.md#pitch-quantiser-mt-pitch-02)
- [Random](loom.mod.random.md)
