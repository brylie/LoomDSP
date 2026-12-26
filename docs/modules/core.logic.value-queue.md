# Value Queue

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

A queue or a stack of values: stores them on a trigger and gives them back on another, oldest first or newest first. On one frame it clears, then pops, then pushes.

| | |
|---|---|
| ID | `core.logic.value-queue` |
| Version | 1 |
| Family | Logic and math |
| Category | Logic |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **In** (`in`) | modulation | 0 | The value a push stores. |
| **Push** (`push`) | gate | 0 | A rising edge stores the input. A push on a full store is ignored. |
| **Pop** (`pop`) | gate | 0 | A rising edge takes a value out to the output. A pop on an empty store changes nothing. |
| **Clear** (`clear`) | gate | 0 | A rising edge empties the store. The output keeps its value. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Out** (`out`) | modulation | bipolar | The last value popped, held until the next pop. It starts at 0. |
| **Empty** (`empty`) | gate | unipolar | High while the store holds no values. |
| **Full** (`full`) | gate | unipolar | High while the store holds `size` values or more, so a push is ignored. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Order** (`order`) | Queue or Stack | Queue | Queue: a pop takes the oldest value. Stack: a pop takes the newest. Changing it keeps the values. |
| **Size** (`size`) | 1 to 64, whole numbers | 8 | How many values the store takes. Lowering it loses nothing: pushes wait until pops bring the count below it. |

## Panel

9 by 3 grid units.

- Two-way box: **Order** (`order`)
- Number: **Size** (`size`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use it to remember values and play them back later, as a Queue by default, or a Stack. A trigger on **Push** stores the input, and a trigger on **Pop** sends a stored value to the output, where it stays until the next pop. A **Queue** gives back the oldest value first, and a **Stack** the newest.

On one frame it clears first, then pops, then pushes. So a full Queue with one clock on both **Pop** and **Push** plays each value back **Size** events later, as a delay counted in notes rather than in time. A push on a full store is ignored and a pop on an empty one changes nothing; the **Full** and **Empty** gates say when that happens.

## Example patch

Random pitches stored on every beat and played back on every bar, oldest first.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Pitches Played Back"),
    modules: [
        PatchModule(id: 1, kind: "core.clock.transport@1"),
        PatchModule(id: 2, kind: "core.mod.random@1", params: {"low": 0.0, "high": 0.2}),
        PatchModule(id: 3, kind: "core.logic.value-queue@1", params: {"size": 4}),
        PatchModule(id: 4, kind: "core.osc.oscillator@1", label: Some("Saw"), params: {"shape": "Saw"}),
        PatchModule(id: 5, kind: "core.level.amplifier@1", params: {"gain": 0.25}),
        PatchModule(id: 6, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "on_beat"), to: (2, "trigger")),
        PatchCable(from: (2, "out"), to: (3, "in")),
        PatchCable(from: (1, "on_beat"), to: (3, "push")),
        PatchCable(from: (1, "on_bar"), to: (3, "pop")),
        PatchCable(from: (3, "out"), to: (4, "pitch")),
        PatchCable(from: (4, "out"), to: (5, "in")),
        PatchCable(from: (5, "out"), to: (6, "in")),
    ],
)
```

## See also

- [Sample and Hold](core.mod.sample-hold.md)
- [Memory](core.logic.memory.md)
- [Triggers and gates](../learn/triggers-and-gates.md)
