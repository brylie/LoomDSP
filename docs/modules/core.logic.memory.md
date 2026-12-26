# Memory

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Remembers a gate, in set and reset, toggle, or data mode, where it takes Data on each rising edge of Clock, as a D flip-flop does. In set and reset or toggle mode, reset wins a tie.

| | |
|---|---|
| ID | `core.logic.memory` |
| Version | 1 |
| Family | Logic and math |
| Category | Logic |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **Set, Toggle, or Data** (`a`) | gate | 0 | In Set/Reset, a rising edge turns the output on. In Toggle, a rising edge flips it. In Data, this is the gate to remember. |
| **Reset or Clock** (`b`) | gate | 0 | In Set/Reset and Toggle, a rising edge turns the output off. In Data, it is the clock that remembers the other input. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Out** (`out`) | gate | unipolar | The remembered gate. It starts low. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Mode** (`mode`) | Set/Reset, Toggle, or Data | Set/Reset | What the two inputs do, and their labels. Modulation changes what they do, not their labels. A change keeps the stored state. |

## Panel

6 by 3 grid units.

- Select: **Mode** (`mode`)
- Light: **State** (`state`): Lit while the remembered gate is high.

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use Memory to remember a gate until something changes it.

The labels of the two inputs follow the Mode you set:

- **Set/Reset:** a rising edge on Set turns the output on, and one on Reset turns it off.
- **Toggle:** each rising edge on Toggle flips the output, and one on Reset turns it off.
- **Data:** a rising edge on Clock remembers the gate on Data.

If you modulate Mode, the inputs change what they do, but their labels stay as the Mode you set.

If both inputs rise at once in Set/Reset or Toggle mode, reset wins. In Data mode, Clock reads Data on that same frame, so a tie stores a high gate. The output starts low.

## Example patch

Toggles an audio gate on and off with each press of a button.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Toggle Memory"),
    modules: [
        PatchModule(id: 1, kind: "core.control.button@1", params: {"mode": "Momentary"}),
        PatchModule(id: 2, kind: "core.logic.memory@1", params: {"mode": "Toggle"}),
        PatchModule(id: 3, kind: "core.osc.oscillator@1", label: Some("Sine")),
        PatchModule(id: 4, kind: "core.level.amplifier@1"),
        PatchModule(id: 5, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "gate"), to: (2, "a")),
        PatchCable(from: (3, "out"), to: (4, "in")),
        PatchCable(from: (2, "out"), to: (4, "level")),
        PatchCable(from: (4, "out"), to: (5, "in")),
    ],
)
```

## See also

- [Button](core.control.button.md)
- [Triggers and gates](../learn/triggers-and-gates.md)
