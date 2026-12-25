# Note Monitor

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Shows the last note and the last controller the MIDI input sent, to check a setup.

| | |
|---|---|
| ID | `core.display.note-monitor` |
| Version | 1 |
| Family | Interface |
| Category | Display |

## Inputs

None.

## Outputs

None.

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Channel** (`channel`) | 0 to 16 (shown as All to 16), whole numbers | All | The MIDI channel to listen to, from 1 to 16. 0 listens to all. |

## Panel

12 by 6 grid units.

- Readout: **Note** (`note`): The last note played.
- Readout: **Velocity** (`velocity`): How hard the last note was played, from 1 to 127.
- Readout: **Controller** (`controller`): The last controller moved: a controller number, the pitch bend, or the pressure.
- Readout: **Value** (`value`): The last controller's value: 0 to 127, or -8192 to 8191 for pitch bend.

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use Note Monitor to see what your MIDI controller sends. The top row shows the last note and its velocity. The bottom row shows the last controller and its value: a controller number with its value from 0 to 127, pitch bend from -8192 to 8191, or channel pressure from 0 to 127. Each box shows "--" until a message of its kind arrives.

It is a tool for checking a setup: which channel a keyboard sends on, which number a knob sends, whether a pedal works. It has no outputs and makes no sound.

## Example patch

A saw played from the keyboard, with a monitor beside it. Play a few keys and turn a knob on your controller.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Watch the Keyboard"),
    modules: [
        PatchModule(id: 1, kind: "core.io.midi-note@1"),
        PatchModule(id: 2, kind: "core.osc.oscillator@1", label: Some("Saw"), params: {"shape": "Saw"}),
        PatchModule(id: 3, kind: "core.level.amplifier@1", params: {"gain": 0.3}),
        PatchModule(id: 4, kind: "core.io.audio-out@1"),
        PatchModule(id: 5, kind: "core.display.note-monitor@1"),
    ],
    cables: [
        PatchCable(from: (1, "pitch"), to: (2, "pitch")),
        PatchCable(from: (1, "gate"), to: (3, "level")),
        PatchCable(from: (2, "out"), to: (3, "in")),
        PatchCable(from: (3, "out"), to: (4, "in")),
    ],
)
```

## See also

- [MIDI Note](core.io.midi-note.md)
- [MIDI Controller](core.io.midi-controller.md)
- [Key State](core.io.key-state.md)
