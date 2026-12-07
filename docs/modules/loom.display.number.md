# Number

<!-- Generated from the module's descriptor by `loom modules --markdown`. Edit the descriptor, not this part. -->

A readout that shows its input as a number: a value, a pitch as a note or in Hz, or a level in dB. Passes the input through unchanged.

| | |
|---|---|
| ID | `loom.display.number` |
| Version | 1 |
| Family | Interface |
| Category | Display |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **In** (`in`) | modulation | 0 | The signal to read. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Out** (`out`) | modulation | bipolar | The input, unchanged. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Show as** (`show`) | Note, Hz, Value, dB, or Percent | Note | How to write the number: a pitch as a note name or in Hz, the plain value, the peak level in dB, or the value as a percent. |

## Panel

6 by 4 grid units.

- Select: **Show as** (`show`)
- Readout: **Value** (`value`): The input's value, in the unit Show as picks. It reads Not connected when no cable reaches it.

<!-- Hand-written notes go below this line. `loom modules --markdown` keeps them. -->

## When to use it

Use Number to read a signal as a number: which note a keyboard or a sequencer plays, the frequency of a pitch, the value of a control signal, or how loud a signal peaks. Show as picks the unit.

Note and Hz read the input as a pitch, 0.1 per octave with 0.0 as middle C. They use 12 equal steps, even in a patch with its own tuning. Value and Percent show the number as it is. These four show the latest sample. dB shows the peak level: it rises at once and falls 60 dB a second, as the Level Meter does, and reads −∞ dB at silence.

With no cable in In, the readout says Not connected. The input passes through unchanged, so Number can sit inline or hang off an output.

## Example patch

Shows the note a keyboard plays.

```ron
Patch(
    version: 1,
    metadata: Metadata(name: "Note Readout"),
    modules: [
        PatchModule(id: 1, kind: "loom.midi.note@1"),
        PatchModule(id: 2, kind: "loom.display.number@1", params: {"show": 0}),
    ],
    cables: [
        PatchCable(from: (1, "pitch"), to: (2, "in")),
    ],
)
```

## See also

- [Scope](loom.display.scope.md)
- [XY Scope](loom.display.xy.md)
- [Level Meter](loom.display.meter.md)
