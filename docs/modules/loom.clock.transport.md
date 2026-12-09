# Transport

<!-- Generated from the module's descriptor by `loom modules --markdown`. Edit the descriptor, not this part. -->

The patch's tempo, time signature, and play state. Every patch has exactly one.

| | |
|---|---|
| ID | `loom.clock.transport` |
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

12 by 9 grid units.

- Phase ring face
- Toggle: **Run** (`run`)
- Light: **Beat** (`beat`): Flashes on each beat.
- Button: **Reset** (`reset`) (momentary)
- Number: **Tempo** (`tempo`)
- Knob: **Beats per bar** (`beats`)
- Knob: **Beat unit** (`beat_unit`)

<!-- Hand-written notes go below this line. `loom modules --markdown` keeps them. -->

## When to use it

Every patch has one Transport, and you cannot add a second or delete it. It is where the patch's musical time is set: the tempo, the time signature, and whether time runs. Modules that follow the transport (an LFO in synced mode, Phase Scale, the Clock) read it without cables.

- **Run** starts and stops time. Stopping holds the position, so synced modules hold their phase; running continues from there. Space does the same when no panel control has focus.
- **Reset** returns to bar 1 and fires **Jump** and the **Reset** output once. A MIDI Start does the same, since it plays from the top.
- A gate into the **run** input decides over the toggle while it is connected, and the toggle shows what it sets. A trigger into **reset** resets. Both inputs are read on a grid of 32 frames, so they take effect up to 0.7 ms later at 48 kHz, the same at any buffer size.
- A new time signature is a jump too: the bar grid moves at once, **Jump** fires, and no skipped bars fire. The **Reset** output does not fire, so patch **Reset** where a part should start again from the top, such as a song's part counter.
- **On bar** and **On beat** fire on the same frames as a Phase Trigger on the **Bar** and **Beat** phases.

## Example patch

Starts and stops the patch from a button: patch a toggle Button into **run** and put the Button on the front panel.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Start and stop"),
    modules: [
        PatchModule(id: 1, kind: "loom.clock.transport@1", params: {"tempo": 96}),
        PatchModule(id: 2, kind: "loom.control.button@1", params: {"on": 1}),
        PatchModule(id: 3, kind: "loom.clock.clock@2", params: {"note": 15, "width": 0.1}),
        PatchModule(id: 4, kind: "loom.mod.envelope@1", params: {"attack": 0.001, "decay": 0.05, "sustain": 0, "release": 0.05}),
        PatchModule(id: 5, kind: "loom.osc.noise@1"),
        PatchModule(id: 6, kind: "loom.level.amplifier@1"),
        PatchModule(id: 7, kind: "loom.io.audio-out@1"),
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

## See also

- [Clock and transport](../design/clock.md)
- [Clock](loom.clock.clock.md)
- [Phase and cycles](../learn/phase-and-cycles.md)
- [Reading a module face](../learn/reading-a-module-face.md)
