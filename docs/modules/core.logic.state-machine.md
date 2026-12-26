# State Machine

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Moves between numbered states when an event rises, by a table of moves, with one gate out per state. At first, event 1 steps through the states in turn.

| | |
|---|---|
| ID | `core.logic.state-machine` |
| Version | 1 |
| Family | Logic and math |
| Category | Logic |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **Event 1** (`event1`) | gate | 0 | A rising edge makes this state's move for event 1. |
| **Event 2** (`event2`) | gate | 0 | A rising edge makes this state's move for event 2. |
| **Event 3** (`event3`) | gate | 0 | A rising edge makes this state's move for event 3. |
| **Event 4** (`event4`) | gate | 0 | A rising edge makes this state's move for event 4. |
| **Reset** (`reset`) | gate | transport reset | A rising edge goes back to State 1. Changed does not fire. With no cable, the transport's return to bar 1 resets it. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **State 1** (`state1`) | gate | unipolar | High while the machine is in state 1. |
| **State 2** (`state2`) | gate | unipolar | High while the machine is in state 2. |
| **State 3** (`state3`) | gate | unipolar | High while the machine is in state 3. Not in use while States is below 3. |
| **State 4** (`state4`) | gate | unipolar | High while the machine is in state 4. Not in use while States is below 4. |
| **State 5** (`state5`) | gate | unipolar | High while the machine is in state 5. Not in use while States is below 5. |
| **State 6** (`state6`) | gate | unipolar | High while the machine is in state 6. Not in use while States is below 6. |
| **State 7** (`state7`) | gate | unipolar | High while the machine is in state 7. Not in use while States is below 7. |
| **State 8** (`state8`) | gate | unipolar | High while the machine is in state 8. Not in use while States is below 8. |
| **State** (`state`) | phase | unipolar | The state as a phase: state 1 is 0 and each state adds 1 / States, so Step Select with as many steps reads the same state. |
| **Changed** (`changed`) | gate | unipolar | Fires when the machine moves to another state. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **States** (`states`) | 2 to 8, whole numbers | 4 | How many states the machine uses. |
| **State 1, event 1** (`state1_event1`) | Stay, State 1, State 2, State 3, State 4, State 5, State 6, State 7, or State 8 | State 2 | Where the machine goes when this event rises in this state. Stay: it does not move. A state above States counts as State 1. |
| **State 1, event 2** (`state1_event2`) | Stay, State 1, State 2, State 3, State 4, State 5, State 6, State 7, or State 8 | Stay | Where the machine goes when this event rises in this state. Stay: it does not move. A state above States counts as State 1. |
| **State 1, event 3** (`state1_event3`) | Stay, State 1, State 2, State 3, State 4, State 5, State 6, State 7, or State 8 | Stay | Where the machine goes when this event rises in this state. Stay: it does not move. A state above States counts as State 1. |
| **State 1, event 4** (`state1_event4`) | Stay, State 1, State 2, State 3, State 4, State 5, State 6, State 7, or State 8 | Stay | Where the machine goes when this event rises in this state. Stay: it does not move. A state above States counts as State 1. |
| **State 2, event 1** (`state2_event1`) | Stay, State 1, State 2, State 3, State 4, State 5, State 6, State 7, or State 8 | State 3 | Where the machine goes when this event rises in this state. Stay: it does not move. A state above States counts as State 1. |
| **State 2, event 2** (`state2_event2`) | Stay, State 1, State 2, State 3, State 4, State 5, State 6, State 7, or State 8 | Stay | Where the machine goes when this event rises in this state. Stay: it does not move. A state above States counts as State 1. |
| **State 2, event 3** (`state2_event3`) | Stay, State 1, State 2, State 3, State 4, State 5, State 6, State 7, or State 8 | Stay | Where the machine goes when this event rises in this state. Stay: it does not move. A state above States counts as State 1. |
| **State 2, event 4** (`state2_event4`) | Stay, State 1, State 2, State 3, State 4, State 5, State 6, State 7, or State 8 | Stay | Where the machine goes when this event rises in this state. Stay: it does not move. A state above States counts as State 1. |
| **State 3, event 1** (`state3_event1`) | Stay, State 1, State 2, State 3, State 4, State 5, State 6, State 7, or State 8 | State 4 | Where the machine goes when this event rises in this state. Stay: it does not move. A state above States counts as State 1. |
| **State 3, event 2** (`state3_event2`) | Stay, State 1, State 2, State 3, State 4, State 5, State 6, State 7, or State 8 | Stay | Where the machine goes when this event rises in this state. Stay: it does not move. A state above States counts as State 1. |
| **State 3, event 3** (`state3_event3`) | Stay, State 1, State 2, State 3, State 4, State 5, State 6, State 7, or State 8 | Stay | Where the machine goes when this event rises in this state. Stay: it does not move. A state above States counts as State 1. |
| **State 3, event 4** (`state3_event4`) | Stay, State 1, State 2, State 3, State 4, State 5, State 6, State 7, or State 8 | Stay | Where the machine goes when this event rises in this state. Stay: it does not move. A state above States counts as State 1. |
| **State 4, event 1** (`state4_event1`) | Stay, State 1, State 2, State 3, State 4, State 5, State 6, State 7, or State 8 | State 5 | Where the machine goes when this event rises in this state. Stay: it does not move. A state above States counts as State 1. |
| **State 4, event 2** (`state4_event2`) | Stay, State 1, State 2, State 3, State 4, State 5, State 6, State 7, or State 8 | Stay | Where the machine goes when this event rises in this state. Stay: it does not move. A state above States counts as State 1. |
| **State 4, event 3** (`state4_event3`) | Stay, State 1, State 2, State 3, State 4, State 5, State 6, State 7, or State 8 | Stay | Where the machine goes when this event rises in this state. Stay: it does not move. A state above States counts as State 1. |
| **State 4, event 4** (`state4_event4`) | Stay, State 1, State 2, State 3, State 4, State 5, State 6, State 7, or State 8 | Stay | Where the machine goes when this event rises in this state. Stay: it does not move. A state above States counts as State 1. |
| **State 5, event 1** (`state5_event1`) | Stay, State 1, State 2, State 3, State 4, State 5, State 6, State 7, or State 8 | State 6 | Where the machine goes when this event rises in this state. Stay: it does not move. A state above States counts as State 1. |
| **State 5, event 2** (`state5_event2`) | Stay, State 1, State 2, State 3, State 4, State 5, State 6, State 7, or State 8 | Stay | Where the machine goes when this event rises in this state. Stay: it does not move. A state above States counts as State 1. |
| **State 5, event 3** (`state5_event3`) | Stay, State 1, State 2, State 3, State 4, State 5, State 6, State 7, or State 8 | Stay | Where the machine goes when this event rises in this state. Stay: it does not move. A state above States counts as State 1. |
| **State 5, event 4** (`state5_event4`) | Stay, State 1, State 2, State 3, State 4, State 5, State 6, State 7, or State 8 | Stay | Where the machine goes when this event rises in this state. Stay: it does not move. A state above States counts as State 1. |
| **State 6, event 1** (`state6_event1`) | Stay, State 1, State 2, State 3, State 4, State 5, State 6, State 7, or State 8 | State 7 | Where the machine goes when this event rises in this state. Stay: it does not move. A state above States counts as State 1. |
| **State 6, event 2** (`state6_event2`) | Stay, State 1, State 2, State 3, State 4, State 5, State 6, State 7, or State 8 | Stay | Where the machine goes when this event rises in this state. Stay: it does not move. A state above States counts as State 1. |
| **State 6, event 3** (`state6_event3`) | Stay, State 1, State 2, State 3, State 4, State 5, State 6, State 7, or State 8 | Stay | Where the machine goes when this event rises in this state. Stay: it does not move. A state above States counts as State 1. |
| **State 6, event 4** (`state6_event4`) | Stay, State 1, State 2, State 3, State 4, State 5, State 6, State 7, or State 8 | Stay | Where the machine goes when this event rises in this state. Stay: it does not move. A state above States counts as State 1. |
| **State 7, event 1** (`state7_event1`) | Stay, State 1, State 2, State 3, State 4, State 5, State 6, State 7, or State 8 | State 8 | Where the machine goes when this event rises in this state. Stay: it does not move. A state above States counts as State 1. |
| **State 7, event 2** (`state7_event2`) | Stay, State 1, State 2, State 3, State 4, State 5, State 6, State 7, or State 8 | Stay | Where the machine goes when this event rises in this state. Stay: it does not move. A state above States counts as State 1. |
| **State 7, event 3** (`state7_event3`) | Stay, State 1, State 2, State 3, State 4, State 5, State 6, State 7, or State 8 | Stay | Where the machine goes when this event rises in this state. Stay: it does not move. A state above States counts as State 1. |
| **State 7, event 4** (`state7_event4`) | Stay, State 1, State 2, State 3, State 4, State 5, State 6, State 7, or State 8 | Stay | Where the machine goes when this event rises in this state. Stay: it does not move. A state above States counts as State 1. |
| **State 8, event 1** (`state8_event1`) | Stay, State 1, State 2, State 3, State 4, State 5, State 6, State 7, or State 8 | State 1 | Where the machine goes when this event rises in this state. Stay: it does not move. A state above States counts as State 1. |
| **State 8, event 2** (`state8_event2`) | Stay, State 1, State 2, State 3, State 4, State 5, State 6, State 7, or State 8 | Stay | Where the machine goes when this event rises in this state. Stay: it does not move. A state above States counts as State 1. |
| **State 8, event 3** (`state8_event3`) | Stay, State 1, State 2, State 3, State 4, State 5, State 6, State 7, or State 8 | Stay | Where the machine goes when this event rises in this state. Stay: it does not move. A state above States counts as State 1. |
| **State 8, event 4** (`state8_event4`) | Stay, State 1, State 2, State 3, State 4, State 5, State 6, State 7, or State 8 | Stay | Where the machine goes when this event rises in this state. Stay: it does not move. A state above States counts as State 1. |

## Panel

6 by 3 grid units.

- Lamp column face
- Number: **States** (`states`)
- Light: **Changed** (`changed`): Flashes when the machine moves to another state.

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use State Machine to move a patch between sections on events: intro, verse, and ending, or the moods of a generative piece. Each state has a gate out, high while the machine is in it. Each event has a move from each state, set in the inspector: Stay, or a state to go to. At first, event 1 steps through the states in turn and back to State 1.

Only one move happens per frame: when two events rise together, the first in order with a move other than Stay takes the frame. A move to the current state still takes the frame, but does not fire Changed. Changed fires on each move to another state. Reset goes back to State 1 without firing Changed. To make a move that only counts sometimes, patch a Logic module set to AND between an event and a gate, so "go to the ending" counts only while a loop is done. The State output reads the state as a count, so Step Select with as many steps follows it.

## Example patch

Three sections a bar each: event 1 comes from a clock at one bar and walks the states, and the State output picks one of three pitches.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Three Sections"),
    modules: [
        PatchModule(id: 1, kind: "core.clock.transport@1"),
        PatchModule(id: 2, kind: "core.clock.clock@2", params: {"note": "1 bar"}),
        PatchModule(id: 3, kind: "core.logic.state-machine@1", params: {"states": 3}),
        PatchModule(id: 4, kind: "core.level.depth-offset@1", params: {"depth": 0.1}),
        PatchModule(id: 5, kind: "core.clock.clock@2", params: {"note": "1/8"}),
        PatchModule(id: 6, kind: "core.osc.oscillator@1", label: Some("Saw"), params: {"shape": "Saw"}),
        PatchModule(id: 7, kind: "core.mod.envelope@1", params: {"mode": "AD", "attack": 0.005, "decay": 0.12}),
        PatchModule(id: 8, kind: "core.level.amplifier@1", params: {"gain": 0.3}),
        PatchModule(id: 9, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (2, "trigger"), to: (3, "event1")),
        PatchCable(from: (3, "state"), to: (4, "in")),
        PatchCable(from: (4, "out"), to: (6, "pitch")),
        PatchCable(from: (5, "trigger"), to: (7, "gate")),
        PatchCable(from: (6, "out"), to: (8, "in")),
        PatchCable(from: (7, "out"), to: (8, "level")),
        PatchCable(from: (8, "out"), to: (9, "in")),
    ],
)
```

## See also

- [Step Select](core.gate.step-select.md)
- [Logic](core.logic.logic.md)
