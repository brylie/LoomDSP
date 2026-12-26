# Transport

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

The patch's tempo, time signature, and play state. Every patch has exactly one.

| | |
|---|---|
| ID | `core.clock.transport` |
| Version | 1 |
| Family | Time and rhythm |
| Category | Clock |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **Run** (`run`) | gate | 0 | High runs, low stops. While connected, it decides over the Run toggle. |
| **Reset** (`reset`) | gate | 0 | A rising edge returns to bar 1. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Bar phase** (`bar_phase`) | phase | unipolar | Rises from 0 to 1 once per bar. |
| **Beat phase** (`beat_phase`) | phase | unipolar | Rises from 0 to 1 once per beat. A beat is the note value of the bottom number, so an eighth note in 6/8. |
| **Playing** (`playing`) | gate | unipolar | High while the transport runs. |
| **On bar** (`on_bar`) | gate | unipolar | Fires at the start of each bar while the transport runs. |
| **On beat** (`on_beat`) | gate | unipolar | Fires at the start of each beat while the transport runs. |
| **Jump** (`jump`) | gate | unipolar | Fires when the position jumps: a reset or a new time signature. |
| **Reset** (`reset`) | gate | unipolar | Fires when the transport returns to bar 1 by the Reset button, a trigger into reset, or a MIDI Start, and not on a new time signature. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Tempo** (`tempo`) | 20 to 300 BPM | 120 BPM | Quarter notes per minute, in any time signature. In 6/8 a beat is an eighth note, so Beat runs twice as fast as Tempo. |
| **Beats per bar** (`beats`) | 1 to 32, whole numbers | 4 | The top number of the time signature: how many beats in a bar. |
| **Beat unit** (`beat_unit`) | 1, 2, 4, 8, or 16 | 4 | The bottom number of the time signature: the note value of one beat. |
| **Run** (`run`) | Off or On | On | On runs the transport and Off stops it, holding the position. |
| **Reset** (`reset`) | 0 to 1, whole numbers, not saved | 0 | Returns to bar 1 when pressed. Never saved. |

## Panel

12 by 10 grid units.

- Bar face
- Toggle: **Run** (`run`)
- Number: **Tempo** (`tempo`)
- Number: **Beats per bar** (`beats`)
- Select: **Beat unit** (`beat_unit`)
- Button: **Reset** (`reset`) (momentary)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

The Transport sets the patch's musical time: the tempo, the time signature, and whether time runs. Every patch has one. You cannot add a second one or delete it. Modules that follow the tempo, such as the [Clock](core.clock.clock.md), read it without a cable.

- **Run** starts and stops time. The Space key does the same, when no control on the panel has the focus.
- **Reset** goes back to bar 1.

**Try this:** in the example patch, press the button to stop the ticks, and press it again. They go on from the same place in the bar.

## Example patch

A button on the front panel starts and stops the patch.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Start and stop"),
    modules: [
        PatchModule(id: 1, kind: "core.clock.transport@1", params: {"tempo": 96}),
        PatchModule(id: 2, kind: "core.control.button@1", params: {"on": "On"}),
        PatchModule(id: 3, kind: "core.clock.clock@2", params: {"note": "1/8", "width": 0.1}),
        PatchModule(id: 4, kind: "core.mod.envelope@1", params: {"attack": 0.001, "decay": 0.05, "sustain": 0, "release": 0.05}),
        PatchModule(id: 5, kind: "core.osc.noise@1"),
        PatchModule(id: 6, kind: "core.level.amplifier@1"),
        PatchModule(id: 7, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (2, "gate"), to: (1, "run")),
        PatchCable(from: (3, "gate"), to: (4, "gate")),
        PatchCable(from: (5, "out"), to: (6, "in")),
        PatchCable(from: (4, "out"), to: (6, "level")),
        PatchCable(from: (6, "out"), to: (7, "in")),
    ],
)
```

## Why it works this way

- **Stop does not go back to the start.** It holds the position, so everything in time holds its place too. Press Reset to start again from bar 1.
- **A cable into Run wins over the button.** The toggle shows what the cable sets.
- **Jump and Reset are two outputs for a reason.** Jump fires each time the position moves suddenly, also when you change the time signature. Reset fires only when the music goes back to bar 1. Use Reset for a part that must start again from the top.
- **A beat is the bottom number of the time signature.** In 6/8 it is an eighth note, so On beat fires twice as often as the tempo's quarter notes.

[Phase and cycles](../learn/phase-and-cycles.md) explains the Bar and Beat phases, and the [design](../design/clock.md) has every rule.

## See also

- [Clock](core.clock.clock.md), for triggers on any note length
- [Phase Ratio](core.phase.ratio.md), for cycles longer or shorter than a bar
- [Reading a module face](../learn/reading-a-module-face.md)
