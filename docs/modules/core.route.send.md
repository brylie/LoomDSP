# Send

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Passes its input, with no cable, to every Receive of the same name on this level of the patch. The name is set in the inspector.

| | |
|---|---|
| ID | `core.route.send` |
| Version | 1 |
| Family | Level and routing |
| Category | Route |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **In** (`in`) | audio | 0 | The signal every Receive of this name plays. |

## Outputs

None.

## Parameters

None.

## Panel

12 by 3 grid units.

- Readout: `name`

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## Using it

A Send is a cable you cannot see, so it has no level of its own. To send part of a sound to an effect, use a [Matrix](core.route.matrix.md), where each crossing has its own level.

Type the name in the inspector's **Name** field and press Enter or **Apply**. A new Send and a new Receive are both named "send", so they join at once.

- A link joins a Send and a Receive of the same name on the same level of the patch. It never reaches into or out of a sub-patch: use the sub-patch's ports for that.
- Names match exactly: "Drums" and "drums" are two names.
- The link is a cable to the engine. A loop through it is broken like any loop, and a change of name fades over 5 ms.

The tile shows its name, and under it how many Receives play it, such as "2 Receives". With none, a red line says "No Receive with this name". When two Sends on one level have one name, the one placed first carries the signal, and the other says "Another Send uses this name". Renaming a Send renames the Receives that play it, in one undo step.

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

- [Receive](core.route.receive.md)
- The [routing specification](../design/routing.md#send-and-receive-mt-route-05)
