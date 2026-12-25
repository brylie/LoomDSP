# Button

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Sends a gate from a large button. Toggle keeps it on; Momentary is high only while held.

| | |
|---|---|
| ID | `core.control.button` |
| Version | 1 |
| Family | Interface |
| Category | Control |

## Inputs

None.

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Gate** (`gate`) | gate | unipolar | High while the button is on. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Mode** (`mode`) | Toggle or Momentary | Toggle | Toggle keeps the gate. Momentary is high only while the button is held. |
| **On** (`on`) | Off or On | Off | The gate the button keeps in Toggle mode. |
| **Hold** (`hold`) | 0 to 1, whole numbers, not saved | 0 | High while the button is held in Momentary mode. Never saved. |

## Panel

6 by 3 grid units.

- Button: **On** (`on`) (toggle), **Hold** (`hold`) (momentary), chosen by **Mode** (`mode`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use Button to send a gate by hand, for example to start an envelope or reset a sequence while you play.

In Toggle mode each click turns the gate on or off. In Momentary mode the gate is high only while you hold the button.

## Example patch

Controls an audio mute or envelope gate with a toggle button.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Manual Gate Button"),
    modules: [
        PatchModule(id: 1, kind: "core.control.button@1", params: {"mode": "Toggle", "on": "On"}),
        PatchModule(id: 2, kind: "core.osc.oscillator@1", label: Some("Sine")),
        PatchModule(id: 3, kind: "core.level.amplifier@1"),
        PatchModule(id: 4, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "gate"), to: (3, "level")),
        PatchCable(from: (2, "out"), to: (3, "in")),
        PatchCable(from: (3, "out"), to: (4, "in")),
    ],
)
```

## See also

- [Triggers and gates](../learn/triggers-and-gates.md)
- [Memory](core.logic.memory.md)
