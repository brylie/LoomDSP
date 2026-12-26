# Key State

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Reports whether one key is held on the MIDI input, whether any key is, and how many are.

| | |
|---|---|
| ID | `core.io.key-state` |
| Version | 1 |
| Family | Interface |
| Category | I/O |

## Inputs

None.

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Held** (`held`) | gate | unipolar | High while the chosen key is held. |
| **Any** (`any`) | gate | unipolar | High while at least one key is held. |
| **Count** (`count`) | modulation | unipolar | How many keys are held, on the channels it listens to. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Key** (`key`) | -60 to 67 (shown as C−1 to G9), whole numbers | C4 | The key to watch, in semitones from middle C: 0 is C4, MIDI note 60. |
| **Channel** (`channel`) | 0 to 16 (shown as All to 16), whole numbers | All | The MIDI channel to listen to, from 1 to 16. 0 listens to all. |

## Panel

12 by 6 grid units.

- Number: **Key** (`key`)
- Number: **Channel** (`channel`)
- Readout: **Count** (`count`): How many keys are held.
- Light: **Held** (`held`): Lit while the chosen key is held.
- Light: **Any** (`any`): Lit while any key is held.

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use Key State to turn a key on your MIDI keyboard into a switch for the rest of the patch. **Held** is high while the chosen key is down, so a key outside the range you play can open a filter, start a sequence, or hold a drone. **Any** is high while at least one key is down. **Count** says how many keys are down, as a whole number from 0 to 128.

Key State only watches. It does not take the notes away from MIDI Note or any other module, so the key you watch still plays if a note source listens to it.

## Example patch

A drone that sounds while the lowest C on an 88-key keyboard is held. Hold C1 to hear it.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Drone on One Key"),
    modules: [
        PatchModule(id: 1, kind: "core.io.key-state@1", params: {"key": -36}),
        PatchModule(id: 2, kind: "core.mod.envelope@1", params: {"attack": 0.5, "release": 1.0}),
        PatchModule(id: 3, kind: "core.osc.oscillator@1", label: Some("Saw"), params: {"shape": "Saw"}),
        PatchModule(id: 4, kind: "core.level.amplifier@1", params: {"gain": 0.3}),
        PatchModule(id: 5, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "held"), to: (2, "gate")),
        PatchCable(from: (2, "out"), to: (4, "level")),
        PatchCable(from: (3, "out"), to: (4, "in")),
        PatchCable(from: (4, "out"), to: (5, "in")),
    ],
)
```

## See also

- [MIDI Note](core.io.midi-note.md)
- [Note Monitor](core.display.note-monitor.md)
- [Envelope](core.mod.envelope.md)
