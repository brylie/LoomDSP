# Shift Register

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Passes gates or values down a chain of stages on each trigger, and adds the first eight into a stepped value. In a loop the last stage feeds the first, and Change sets the chance that it changes on the way round.

| | |
|---|---|
| ID | `core.logic.shift-register` |
| Version | 1 |
| Family | Logic and math |
| Category | Logic |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **In** (`in`) | modulation | 0 | When Source is Input, the value stage 1 takes on each trigger: read as a gate in Gates mode. Not used when Source is Loop. |
| **Trigger** (`trigger`) | gate | 0 | Each rising edge moves every stage one step down the chain. |
| **Reset** (`reset`) | gate | transport reset | A rising edge fills the stages again, from the seed, or with the input in Input mode, and restarts the random sequence. With no cable, the transport's return to bar 1 resets it. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Out 1** (`out1`) | modulation | bipolar | Stage 1, the newest. |
| **Out 2** (`out2`) | modulation | bipolar | Stage 2. |
| **Out 3** (`out3`) | modulation | bipolar | Stage 3. |
| **Out 4** (`out4`) | modulation | bipolar | Stage 4. |
| **Out 5** (`out5`) | modulation | bipolar | Stage 5. |
| **Out 6** (`out6`) | modulation | bipolar | Stage 6. |
| **Out 7** (`out7`) | modulation | bipolar | Stage 7. |
| **Out 8** (`out8`) | modulation | bipolar | Stage 8. |
| **Stepped** (`stepped`) | modulation | bipolar | Stages 1 to 8 as one value, stage 1 the largest part: in Gates mode, the eight stages read as a binary number from 0 to 255/256. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Mode** (`mode`) | Gates or Values | Gates | Gates: each stage is high or low. Values: each stage holds a value. |
| **Source** (`source`) | Loop or Input | Loop | Loop: stage 1 takes the last stage of the loop, which may change on the way. Input: stage 1 takes the input. |
| **Length** (`length`) | 1 to 16, whole numbers | 8 | How many stages the loop has. Its last stage feeds stage 1 when Source is Loop. |
| **Change** (`change`) | 0 to 1 (shown as 0% to 100%) | 10% | The chance that the stage coming round the loop changes: it flips in Gates mode, and takes a new random value in Values mode. 0 gives a fixed loop. |
| **Seed** (`seed`) | 1 to 65535, whole numbers | 1 | Picks the starting stages and the changes. The same seed gives the same pattern. |

## Panel

17 by 6 grid units.

- Readout: **Stages** (`stages`): Stages 1 to 8: as bits, stage 1 first, in Gates mode, and as the stepped value in Values mode.
- Knob: **Change** (`change`)
- Two-way box: **Mode** (`mode`)
- Two-way box: **Source** (`source`)
- Number: **Length** (`length`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use Shift Register for patterns that repeat and slowly change. When Source is Loop, the last stage of the loop, set by Length, feeds the first again, so with Change at 0 the first Length stages repeat for ever. Turn Change up a little and the pattern changes now and then as it comes round; at 100% in Gates mode it inverts each time round. When Source is Input, stage 1 takes the input on each clock, so each output is the input one clock later than the one before it.

In Gates mode each stage is high or low; Stepped reads the first eight stages as one number, which makes a stepped melody from a gate pattern. In Values mode each stage holds a value: the seed and the changes on the way round give values from 0 to 1, and Source set to Input takes the input as it is. In Loop the stages start from the seed, so a loop plays from the first clock. In Input mode they start with the input's value, so a line passed along starts with its own notes. Reset starts them again either way.

## Example patch

An eight-step loop that changes a little each time round. Out 1 plays the rhythm, and Stepped, scaled to one octave, plays the melody.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Slowly Changing Loop"),
    modules: [
        PatchModule(id: 1, kind: "core.clock.transport@1"),
        PatchModule(id: 2, kind: "core.clock.clock@2", params: {"note": "1/8"}),
        PatchModule(id: 3, kind: "core.logic.shift-register@1", params: {"change": 0.1}),
        PatchModule(id: 4, kind: "core.level.depth-offset@1", params: {"depth": 0.1}),
        PatchModule(id: 5, kind: "core.osc.oscillator@1", label: Some("Saw"), params: {"shape": "Saw"}),
        PatchModule(id: 6, kind: "core.mod.envelope@1", params: {"mode": "AD", "attack": 0.005, "decay": 0.15}),
        PatchModule(id: 7, kind: "core.level.amplifier@1", params: {"gain": 0.3}),
        PatchModule(id: 8, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (2, "trigger"), to: (3, "trigger")),
        PatchCable(from: (3, "stepped"), to: (4, "in")),
        PatchCable(from: (4, "out"), to: (5, "pitch")),
        PatchCable(from: (3, "out1"), to: (6, "gate")),
        PatchCable(from: (5, "out"), to: (7, "in")),
        PatchCable(from: (6, "out"), to: (7, "level")),
        PatchCable(from: (7, "out"), to: (8, "in")),
    ],
)
```

## See also

- [Repeatable randomness](../learn/repeatable-randomness.md)
- [Random](core.mod.random.md)
