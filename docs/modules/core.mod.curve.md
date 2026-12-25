# Curve

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Plays a curve you draw, once each cycle of its phase: a drawn LFO shape, or a rise and fall over a bar.

| | |
|---|---|
| ID | `core.mod.curve` |
| Version | 1 |
| Family | Modulation |
| Category | Modulation source |
| Fills roles | [Modulator](core.role.modulator.md) |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **Phase** (`phase`) | phase | bar phase | Where to read the curve, from 0 to 1. With no cable, it follows the bar. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Out** (`out`) | modulation | unipolar | The curve's level at the phase, from 0 to 1. |

## Parameters

None.

## Panel

15 by 7 grid units.

- Curve: the points of **Curve** (`curve`), read as phase and level

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Draw the shape on the tile: click an empty place to add a point, drag a point to move it, and drag a segment up or down to bend it. The segment under the pointer shows an orange bar: that is where to take hold of it. A segment too short for the bar still bends by its line. Double-click a point to remove it. For a line with no corners, right-click a point and pick **Smooth**, or select it and press C: a circle is a smooth point, a square a corner. The first and the last point are always corners. Hold Ctrl (Cmd on a Mac) while dragging to snap to a grid. The white line shows where the curve is read now.

- **Over a bar.** With nothing in **Phase**, the curve runs once a bar, in time with the transport.
- **Over many bars.** Patch a slower phase, such as Span's, into **Phase**, and one pass of the curve takes many bars.
- **As a drawn LFO.** Patch an LFO's **Phase** output into **Phase**. The curve then runs at the LFO's rate. Draw both ends at the same height for a smooth loop.
- **Start again on a trigger.** The curve has no reset of its own: Curve is phase in, curve out, and [Phase Generator](core.phase.generator.md) restarts a phase. Patch the phase through Phase Generator, and cable the trigger into its **Reset**. For example, Transport's **Bar phase** → Phase Generator → Curve's **Phase**, with a drum trigger into Phase Generator's **Reset**, starts the curve again on each hit.
- **Scale or shift it.** **Out** runs from 0 to 1. For another range, patch it through Depth and Offset.

More curves are more Curve modules, one curve each.

## Example patch

A drawn LFO on a filter: an LFO's phase reads the curve five times a second, and a Depth and Offset turns its 0 to 1 into 0 to +4 octaves on the cutoff (0.1 per octave).

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Drawn LFO"),
    modules: [
        PatchModule(id: 1, kind: "core.mod.lfo@1", params: {"rate": 5.0}),
        PatchModule(id: 2, kind: "core.mod.curve@1", data: {
            "curve": Curve(points: [(0.0, 0.0, 0.0), (0.1, 1.0, 0.0), (0.3, 1.0, 0.0), (0.3, 0.5, 0.5), (1.0, 0.0, 0.0)]),
        }),
        PatchModule(id: 3, kind: "core.level.depth-offset@1", params: {"depth": 0.4}),
        PatchModule(id: 4, kind: "core.osc.oscillator@1", label: Some("Saw"), params: {"shape": "Saw"}),
        PatchModule(id: 5, kind: "core.filter.multimode@2", params: {"cutoff": 200.0, "resonance": 0.4}),
        PatchModule(id: 6, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "phase"), to: (2, "phase")),
        PatchCable(from: (2, "out"), to: (3, "in")),
        PatchCable(from: (3, "out"), to: (5, "cutoff")),
        PatchCable(from: (4, "out"), to: (5, "in")),
        PatchCable(from: (5, "low_pass"), to: (6, "in")),
    ],
)
```

## See also

- [LFO Drawn Curve patch](../../patch-library/patches/lfo-drawn-curve.ron)
- [Phase Generator](core.phase.generator.md)
