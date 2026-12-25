# Receive

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Plays the input of the Send of the same name on this level of the patch, as a cable would. With no Send of its name, it outputs 0.

| | |
|---|---|
| ID | `core.route.receive` |
| Version | 1 |
| Family | Level and routing |
| Category | Route |

## Inputs

None.

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Out** (`out`) | audio | bipolar | What the Send of this name takes in. 0 with no Send of the name. |

## Parameters

None.

## Panel

12 by 2 grid units.

- Readout: `name`

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## Using it

Type the name in the inspector's **Name** field and press Enter or **Apply**. A new Send and a new Receive are both named "send", so they join at once.

- A link joins a Send and a Receive of the same name on the same level of the patch. It never reaches into or out of a sub-patch: use the sub-patch's ports for that.
- Names match exactly: "Drums" and "drums" are two names.
- The link is a cable to the engine. A loop through it is broken like any loop, and a change of name fades over 5 ms.

The tile shows its name. With no Send of that name on its level, a red line under the name says "No Send with this name", and the Receive outputs 0. A Receive can also be the source of a modulation assignment.

## Example patch

One note's pitch, sent by name to a sine and a saw that have no cable from it. Both Receives are named "pitch", as the Send is.

```ron example
Patch(
    version: 1,
    metadata: Metadata(
        name: "Named Links",
        license: "CC0-1.0",
    ),
    modules: [
        PatchModule(id: 1, kind: "core.io.midi-note@1"),
        PatchModule(id: 2, kind: "core.route.send@1", data: {"name": Text("pitch")}),
        PatchModule(id: 3, kind: "core.route.receive@1", data: {"name": Text("pitch")}),
        PatchModule(id: 4, kind: "core.route.receive@1", data: {"name": Text("pitch")}),
        PatchModule(id: 5, kind: "core.osc.oscillator@1", label: Some("Sine")),
        PatchModule(id: 6, kind: "core.osc.oscillator@1", label: Some("Saw"), params: {"shape": "Saw"}),
        PatchModule(id: 7, kind: "core.mix.mixer@1"),
        PatchModule(id: 8, kind: "core.mod.envelope@1"),
        PatchModule(id: 9, kind: "core.level.amplifier@1", params: {"gain": 0.3}),
        PatchModule(id: 10, kind: "core.io.audio-out@1"),
        // The patch transport: 120 BPM, 4/4, running.
        PatchModule(id: 11, kind: "core.clock.transport@1"),
    ],
    cables: [
        PatchCable(from: (1, "pitch"), to: (2, "in")),
        PatchCable(from: (3, "out"), to: (5, "pitch")),
        PatchCable(from: (4, "out"), to: (6, "pitch")),
        PatchCable(from: (5, "out"), to: (7, "in1")),
        PatchCable(from: (6, "out"), to: (7, "in2")),
        PatchCable(from: (1, "gate"), to: (8, "gate")),
        PatchCable(from: (7, "out"), to: (9, "in")),
        PatchCable(from: (8, "out"), to: (9, "level")),
        PatchCable(from: (9, "out"), to: (10, "in")),
    ],
)
```

## See also

- [Send](core.route.send.md)
- The [routing specification](../design/routing.md#send-and-receive-mt-route-05)
