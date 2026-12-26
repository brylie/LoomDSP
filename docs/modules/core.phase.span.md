# Phase Span

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

A phase that runs across a number of bars, again and again from bar 1, or once from a trigger.

| | |
|---|---|
| ID | `core.phase.span` |
| Version | 1 |
| Family | Time and rhythm |
| Category | Phase |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **Start** (`start`) | gate | 0 | In Once, a rising edge starts one run from where the song is. In Repeat it does nothing. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Phase** (`phase`) | phase | unipolar | Rises from 0 to 1 across each span. After a run in Once it waits just below 1. |
| **Trigger** (`trigger`) | gate | unipolar | Fires at the start of each span or run, while the transport runs. |
| **End** (`end`) | gate | unipolar | Fires when a span or a run is over. In Repeat that is the frame where the next span starts. |
| **Bar number** (`bar_number`) | phase | unipolar | The bar inside the span as a count: 0 in the first, then up by 1 / Bars for each. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Mode** (`mode`) | Repeat or Once | Repeat | Repeat: one span after another, counted from bar 1, so the phase is the same at the same place in the song. Once: one run from each trigger in Start. A return to bar 1 ends a run early, without the End trigger. |
| **Bars** (`bars`) | 1 to 64, whole numbers | 4 | How many bars one span covers. In Once it is read at the start of a run. |

## Panel

13 by 7 grid units.

- Phase ring face
- Two-way box: **Mode** (`mode`)
- Number: **Bars** (`bars`)
- Light: **Fired** (`fired`): Flashes at the start of each span or run.
- Light: **Ended** (`ended`): Flashes when a span or a run is over.

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use Phase Span for anything that should take a number of bars: a filter sweep over 8 bars, a pattern that changes every 4. In **Repeat**, its phase is counted from bar 1, so it has the same value at the same place in the song after any stop, jump, or reset.

Trigger fires at the start of each span, End where it is over, and Bar number says which bar of the span plays now, as a count Step Select can read.

## One run from a trigger

Set **Mode** to Once for a build that you start yourself: a filter that opens over the 8 bars before a drop. Each trigger in **Start** gives one run, from wherever the song is. The phase rises, **End** fires when the bars are over, and the phase waits at the top. Patch End into the drop.

A run lasts the full number of bars, also when it starts in the middle of one. To start it on a bar line, put [Clock Quantise](core.clock.quantise.md) before Start. It stops and goes on with the transport, and a return to bar 1 drops it, so a song that starts from the top always sounds the same.

## Example patch

A noise hit at the start of every four bars.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Every Four Bars"),
    modules: [
        PatchModule(id: 1, kind: "core.clock.transport@1"),
        PatchModule(id: 2, kind: "core.phase.span@1", params: {"bars": 4}),
        PatchModule(id: 3, kind: "core.mod.envelope@1", params: {"mode": "AD", "attack": 0.001, "decay": 0.08}),
        PatchModule(id: 4, kind: "core.osc.noise@1"),
        PatchModule(id: 5, kind: "core.level.amplifier@1", params: {"gain": 0.3}),
        PatchModule(id: 6, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (2, "trigger"), to: (3, "gate")),
        PatchCable(from: (4, "out"), to: (5, "in")),
        PatchCable(from: (3, "out"), to: (5, "level")),
        PatchCable(from: (5, "out"), to: (6, "in")),
    ],
)
```

## See also

- [Phase and cycles](../learn/phase-and-cycles.md)
- [Clock](core.clock.clock.md)
