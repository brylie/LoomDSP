# Multi-Lane Sequencer

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Four rows of steps, each with its own length and rate, that drift against each other and line up again.

| | |
|---|---|
| ID | `core.seq.lanes` |
| Version | 1 |
| Family | Time and rhythm |
| Category | Sequencer |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **Phase** (`phase`) | phase | bar phase | One cycle plays Division steps, and with no cable Phase mode follows the bar. |
| **Clock** (`clock`) | gate | 0 | Each rising edge moves the shared count one step, in Clock mode while the phase input has no cable. |
| **Reset** (`reset`) | gate | transport reset | A rising edge goes back to the first step of every row and starts the chances again; in Clock mode the rows then wait for the next clock. With no cable, the transport's return to bar 1 resets it. |
| **Select** (`select`) | modulation | 0 | 0 to 1 picks a step from the first to the last of each row, in Select mode while the phase input has no cable. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Row 1 gate** (`gate1`) | gate | unipolar | High for Gate length of each step row 1 plays. |
| **Row 1 value** (`value1`) | modulation | bipolar | Row 1's value, or the note it picks on a Pitch row, held over rests. |
| **Row 1 accent** (`accent1`) | gate | unipolar | High as gate 1 is, on accented steps only. |
| **Row 2 gate** (`gate2`) | gate | unipolar | High for Gate length of each step row 2 plays. |
| **Row 2 value** (`value2`) | modulation | bipolar | Row 2's value, or the note it picks on a Pitch row, held over rests. |
| **Row 2 accent** (`accent2`) | gate | unipolar | High as gate 2 is, on accented steps only. |
| **Row 3 gate** (`gate3`) | gate | unipolar | High for Gate length of each step row 3 plays. |
| **Row 3 value** (`value3`) | modulation | bipolar | Row 3's value, or the note it picks on a Pitch row, held over rests. |
| **Row 3 accent** (`accent3`) | gate | unipolar | High as gate 3 is, on accented steps only. |
| **Row 4 gate** (`gate4`) | gate | unipolar | High for Gate length of each step row 4 plays. |
| **Row 4 value** (`value4`) | modulation | bipolar | Row 4's value, or the note it picks on a Pitch row, held over rests. |
| **Row 4 accent** (`accent4`) | gate | unipolar | High as gate 4 is, on accented steps only. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Source** (`read`) | Phase, Clock, or Select | Phase | Where the step comes from: the phase, each clock, or the Select input, with a phase cable overriding all three. |
| **Division** (`division`) | 1 to 64, whole numbers | 16 | Steps of the shared count per phase cycle, used in Phase mode or with a phase cable. |
| **Steps 1** (`steps1`) | 1 to 64, whole numbers | 16 | How many steps the row plays before it starts again. |
| **Steps 2** (`steps2`) | 1 to 64, whole numbers | 16 | How many steps the row plays before it starts again. |
| **Steps 3** (`steps3`) | 1 to 64, whole numbers | 16 | How many steps the row plays before it starts again. |
| **Steps 4** (`steps4`) | 1 to 64, whole numbers | 16 | How many steps the row plays before it starts again. |
| **Rate 1** (`rate1`) | ×¼, ×⅓, ×½, ×1, ×2, ×3, or ×4 | ×1 | How many steps the row moves for each step of the shared count, in Phase and Clock modes, and whenever a phase cable is plugged in. |
| **Rate 2** (`rate2`) | ×¼, ×⅓, ×½, ×1, ×2, ×3, or ×4 | ×1 | How many steps the row moves for each step of the shared count, in Phase and Clock modes, and whenever a phase cable is plugged in. |
| **Rate 3** (`rate3`) | ×¼, ×⅓, ×½, ×1, ×2, ×3, or ×4 | ×1 | How many steps the row moves for each step of the shared count, in Phase and Clock modes, and whenever a phase cable is plugged in. |
| **Rate 4** (`rate4`) | ×¼, ×⅓, ×½, ×1, ×2, ×3, or ×4 | ×1 | How many steps the row moves for each step of the shared count, in Phase and Clock modes, and whenever a phase cable is plugged in. |
| **Type 1** (`type1`) | Gate, Pitch, or Value | Gate | What the row's value output gives: the cell's value, the scale note it picks, or the value as is. |
| **Type 2** (`type2`) | Gate, Pitch, or Value | Pitch | What the row's value output gives: the cell's value, the scale note it picks, or the value as is. |
| **Type 3** (`type3`) | Gate, Pitch, or Value | Value | What the row's value output gives: the cell's value, the scale note it picks, or the value as is. |
| **Type 4** (`type4`) | Gate, Pitch, or Value | Gate | What the row's value output gives: the cell's value, the scale note it picks, or the value as is. |
| **Gate length** (`length`) | 0.05 to 1 (shown as 5% to 100%) | 50% | How much of each step a gate lasts. |
| **Scale** (`scale`) | Patch or Own | Patch | Patch: Pitch rows follow the patch's scale; Own: this module's own scale. |
| **Scale root** (`root`) | 0 to 63, whole numbers | 0 | The note the own scale starts on, where a Pitch row's lowest value sits. |
| **Seed** (`seed`) | 1 to 65535, whole numbers | 1 | Picks which steps play by chance. The same seed plays the same way each time. |

## Panel

43 by 17 grid units.

- Select: **Source** (`read`)
- Number: **Division** (`division`)
- Attribute picker: what the step grid on **Pattern** (`pattern`) shows (Value, Chance, Repeat, Accent)
- Step grid: **Pattern** (`pattern`), lanes Row 1, Row 2, Row 3, Row 4
- Number: **Steps 1** (`steps1`)
- Select: **Rate 1** (`rate1`)
- Number: **Steps 2** (`steps2`)
- Select: **Rate 2** (`rate2`)
- Number: **Steps 3** (`steps3`)
- Select: **Rate 3** (`rate3`)
- Number: **Steps 4** (`steps4`)
- Select: **Rate 4** (`rate4`)
- Readout: **Line-up cycle** (`cycle`): Where the rows are in the cycle after which they all line up again, from 0 to 1.
- Knob: **Gate length** (`length`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use it to play patterns that keep changing while each part stays short and easy to edit. Each of the four rows has its own **Steps** (its length) and **Rate**, so a row of 5 steps against a row of 16 lands on a new place each time round, and the rows only line up again after 80 steps. A row at ×2 against the same row at ×1 is a pattern and its double-time copy; ×3 and ×⅓ give triplet feels.

Every row has a **Gate**, a **Value**, and an **Accent** output, whatever its type. A cell whose gate is on sets the gate high for **Gate length** of its step; a rest leaves it low and holds the value. The row's type, in the inspector, sets what the value output gives: the cell's value on a Gate or Value row, or a note of the scale on a Pitch row, where 0 to 1 spans two octaves above the scale's root. Each cell also has a chance, a repeat count, and an accent: pick which to edit with the list above the grid.

In **Phase** mode the rows follow a phase, so with no cable they count steps of the bar at **Division** steps a bar. In **Clock** mode each clock moves the shared count one step; a row at ×2 moves again halfway to the next clock, by the last interval between clocks. A cable in Phase drives the rows in every mode. A new module has every gate on in rows 2 and 3, its Pitch and Value rows, so they play until you add rests.

For swing, set **Source** to Clock and patch the Trigger of a [Clock](core.clock.clock.md) into **Clock**, with Note length at one step and Swing turned up. In Phase mode the steps follow the bar and stay even.

## Example patch

A 5-step bass line against a kick on every beat, drifting and meeting again every 5 bars.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Five Against Sixteen"),
    modules: [
        PatchModule(id: 1, kind: "core.clock.transport@1"),
        PatchModule(id: 2, kind: "core.seq.lanes@1", params: {"steps2": 5}, data: {
            "pattern": Pattern(lanes: [
                Steps(on: [0, 4, 8, 12]),
                Steps(on: [0, 1, 2, 3, 4], values: [0.0, 0.291667, 0.125, 0.416667, 0.208333]),
            ]),
        }),
        PatchModule(id: 3, kind: "core.mod.envelope@1", params: {"mode": "AD", "attack": 0.001, "decay": 0.15}),
        PatchModule(id: 4, kind: "core.osc.oscillator@1", label: Some("Saw"), params: {"shape": "Saw", "octave": -2}),
        PatchModule(id: 5, kind: "core.level.amplifier@1", params: {"gain": 0.3}),
        PatchModule(id: 6, kind: "core.mod.envelope@1", params: {"mode": "AD", "attack": 0.001, "decay": 0.2}),
        PatchModule(id: 7, kind: "core.osc.oscillator@1", label: Some("Sine"), params: {"octave": -2}),
        PatchModule(id: 8, kind: "core.level.amplifier@1", params: {"gain": 0.3}),
        PatchModule(id: 9, kind: "core.mix.mixer@1"),
        PatchModule(id: 10, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (2, "gate2"), to: (3, "gate")),
        PatchCable(from: (2, "value2"), to: (4, "pitch")),
        PatchCable(from: (4, "out"), to: (5, "in")),
        PatchCable(from: (3, "out"), to: (5, "level")),
        PatchCable(from: (2, "gate1"), to: (6, "gate")),
        PatchCable(from: (7, "out"), to: (8, "in")),
        PatchCable(from: (6, "out"), to: (8, "level")),
        PatchCable(from: (5, "out"), to: (9, "in1")),
        PatchCable(from: (8, "out"), to: (9, "in2")),
        PatchCable(from: (9, "out"), to: (10, "in")),
    ],
)
```

For a fuller patch, with a filter row and a hat at ×2, open `patch-library/patches/polymeter.ron`.

## See also

- [Polymeter](../learn/polymeter.md)
- [Triggers and gates](../learn/triggers-and-gates.md)
- [Phase and cycles](../learn/phase-and-cycles.md)
- [Euclidean Rhythm](core.gate.euclidean.md)
