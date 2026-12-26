# Distributor

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Sends one input to one of up to eight outputs: the next on a trigger, the one a value points at, or one at random.

| | |
|---|---|
| ID | `core.route.distributor` |
| Version | 1 |
| Family | Level and routing |
| Category | Route |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **In** (`in`) | audio | 0 | The signal to send. |
| **Trigger** (`trigger`) | gate | 0 | A rising edge moves to the next output, in Step mode, or picks one, in Random mode. |
| **Select** (`select`) | modulation | 0 | In Select mode, picks the output. 0 is the first. With N outputs, 1 / N is the second, and so on. |
| **Reset** (`reset`) | gate | transport reset | A rising edge goes to output 1 and restarts the random picks from the seed. With no cable, the transport's return to bar 1 resets it. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Out 1** (`out1`) | audio | bipolar | The input while this output is picked, faded in and out; 0 otherwise. |
| **Out 2** (`out2`) | audio | bipolar | The input while this output is picked, faded in and out; 0 otherwise. |
| **Out 3** (`out3`) | audio | bipolar | The input while this output is picked, faded in and out; 0 otherwise. In use while Count is 3 or more. |
| **Out 4** (`out4`) | audio | bipolar | The input while this output is picked, faded in and out; 0 otherwise. In use while Count is 4 or more. |
| **Out 5** (`out5`) | audio | bipolar | The input while this output is picked, faded in and out; 0 otherwise. In use while Count is 5 or more. |
| **Out 6** (`out6`) | audio | bipolar | The input while this output is picked, faded in and out; 0 otherwise. In use while Count is 6 or more. |
| **Out 7** (`out7`) | audio | bipolar | The input while this output is picked, faded in and out; 0 otherwise. In use while Count is 7 or more. |
| **Out 8** (`out8`) | audio | bipolar | The input while this output is picked, faded in and out; 0 otherwise. In use while Count is 8. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Mode** (`mode`) | Step, Select, or Random | Step | Step: each trigger moves to the next output. Select: a value picks it. Random: each trigger picks one. |
| **Count** (`count`) | 2 to 8, whole numbers | 4 | How many outputs are in use. |
| **Fade** (`fade`) | 0, or 1 ms to 1 s, logarithmic | 0.005 s | The time a switch takes, as a linear ramp. At 0 it is instant, which clicks on audio. |
| **Repeats** (`repeats`) | Avoid or Allow | Avoid | Avoid: a random pick is never the current output. Allow: it can be. |
| **Seed** (`seed`) | 1 to 65535, whole numbers | 1 | Picks the sequence of random picks. The same seed gives the same picks. |

## Panel

6 by 6 grid units.

- Lamp column face
- Select: **Mode** (`mode`)
- Number: **Count** (`count`)
- Knob: **Fade** (`fade`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use it to send one signal to a different place each time. **Step** sends it to the next output on each trigger, so one sequencer line plays several voices in turn. **Select** sends it where a value points, and **Random** to an output picked on each trigger. It picks exactly as [Selector](core.route.selector.md) does, so a player who knows one knows the other.

An output that is not chosen gives 0, not its last value, so a gate sent elsewhere closes. Put a Sample and Hold after an output where a held value is wanted. The outputs always add up to the input, also during a fade.

Set **Fade** to 0 for gates and pitches, where a fade would make false values. On a stereo cable, both sides go to the same output.

## Example patch

A saw sent to two filters in turn, one dark and one bright, on each beat.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Two Filters in Turn"),
    modules: [
        PatchModule(id: 1, kind: "core.clock.transport@1"),
        PatchModule(id: 2, kind: "core.osc.oscillator@1", label: Some("Saw"), params: {"shape": "Saw"}),
        PatchModule(id: 3, kind: "core.route.distributor@1", params: {"count": 2}),
        PatchModule(id: 4, kind: "core.filter.multimode@2", params: {"resonance": 0.0479128, "cutoff": 400.0}),
        PatchModule(id: 5, kind: "core.filter.multimode@2", params: {"resonance": 0.0479128, "cutoff": 4000.0}),
        PatchModule(id: 6, kind: "core.mix.mixer@1"),
        PatchModule(id: 7, kind: "core.level.amplifier@1", params: {"gain": 0.25}),
        PatchModule(id: 8, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "on_beat"), to: (3, "trigger")),
        PatchCable(from: (2, "out"), to: (3, "in")),
        PatchCable(from: (3, "out1"), to: (4, "in")),
        PatchCable(from: (3, "out2"), to: (5, "in")),
        PatchCable(from: (4, "low_pass"), to: (6, "in1")),
        PatchCable(from: (5, "low_pass"), to: (6, "in2")),
        PatchCable(from: (6, "out"), to: (7, "in")),
        PatchCable(from: (7, "out"), to: (8, "in")),
    ],
)
```

## See also

- [Selector](core.route.selector.md)
- [Repeatable randomness](../learn/repeatable-randomness.md)
- [Triggers and gates](../learn/triggers-and-gates.md)
