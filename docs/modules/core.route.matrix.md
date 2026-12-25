# Matrix

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Connects four inputs to four outputs, with a level and a mute at each crossing. A trigger turns every input one output on.

| | |
|---|---|
| ID | `core.route.matrix` |
| Version | 1 |
| Family | Level and routing |
| Category | Route |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **In 1** (`in1`) | audio | 0 | A signal to route. Each side of a stereo cable is routed on its own. |
| **In 2** (`in2`) | audio | 0 | A signal to route. Each side of a stereo cable is routed on its own. |
| **In 3** (`in3`) | audio | 0 | A signal to route. Each side of a stereo cable is routed on its own. |
| **In 4** (`in4`) | audio | 0 | A signal to route. Each side of a stereo cable is routed on its own. |
| **Rotate** (`rotate`) | gate | 0 | A rising edge moves every input one output to the right, from Out 4 back to Out 1. |
| **Reset** (`reset`) | gate | 0 | A rising edge goes back to no rotation. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Out 1** (`out1`) | audio | bipolar | The sum of the inputs that reach this output, each times its crossing's level. |
| **Out 2** (`out2`) | audio | bipolar | The sum of the inputs that reach this output, each times its crossing's level. |
| **Out 3** (`out3`) | audio | bipolar | The sum of the inputs that reach this output, each times its crossing's level. |
| **Out 4** (`out4`) | audio | bipolar | The sum of the inputs that reach this output, each times its crossing's level. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **In 1 to out 1** (`in1_to_out1`) | 0 to 2 (shown as −∞ to +6.0 dB) | 0.0 dB | How loud this input is in this output. |
| **In 2 to out 1** (`in2_to_out1`) | 0 to 2 (shown as −∞ to +6.0 dB) | −∞ dB | How loud this input is in this output. |
| **In 3 to out 1** (`in3_to_out1`) | 0 to 2 (shown as −∞ to +6.0 dB) | −∞ dB | How loud this input is in this output. |
| **In 4 to out 1** (`in4_to_out1`) | 0 to 2 (shown as −∞ to +6.0 dB) | −∞ dB | How loud this input is in this output. |
| **Mute in 1 to out 1** (`mute_in1_to_out1`) | Off or On | Off | Silences this input in this output. It fades out over 5 ms. |
| **Mute in 2 to out 1** (`mute_in2_to_out1`) | Off or On | Off | Silences this input in this output. It fades out over 5 ms. |
| **Mute in 3 to out 1** (`mute_in3_to_out1`) | Off or On | Off | Silences this input in this output. It fades out over 5 ms. |
| **Mute in 4 to out 1** (`mute_in4_to_out1`) | Off or On | Off | Silences this input in this output. It fades out over 5 ms. |
| **In 1 to out 2** (`in1_to_out2`) | 0 to 2 (shown as −∞ to +6.0 dB) | −∞ dB | How loud this input is in this output. |
| **In 2 to out 2** (`in2_to_out2`) | 0 to 2 (shown as −∞ to +6.0 dB) | 0.0 dB | How loud this input is in this output. |
| **In 3 to out 2** (`in3_to_out2`) | 0 to 2 (shown as −∞ to +6.0 dB) | −∞ dB | How loud this input is in this output. |
| **In 4 to out 2** (`in4_to_out2`) | 0 to 2 (shown as −∞ to +6.0 dB) | −∞ dB | How loud this input is in this output. |
| **Mute in 1 to out 2** (`mute_in1_to_out2`) | Off or On | Off | Silences this input in this output. It fades out over 5 ms. |
| **Mute in 2 to out 2** (`mute_in2_to_out2`) | Off or On | Off | Silences this input in this output. It fades out over 5 ms. |
| **Mute in 3 to out 2** (`mute_in3_to_out2`) | Off or On | Off | Silences this input in this output. It fades out over 5 ms. |
| **Mute in 4 to out 2** (`mute_in4_to_out2`) | Off or On | Off | Silences this input in this output. It fades out over 5 ms. |
| **In 1 to out 3** (`in1_to_out3`) | 0 to 2 (shown as −∞ to +6.0 dB) | −∞ dB | How loud this input is in this output. |
| **In 2 to out 3** (`in2_to_out3`) | 0 to 2 (shown as −∞ to +6.0 dB) | −∞ dB | How loud this input is in this output. |
| **In 3 to out 3** (`in3_to_out3`) | 0 to 2 (shown as −∞ to +6.0 dB) | 0.0 dB | How loud this input is in this output. |
| **In 4 to out 3** (`in4_to_out3`) | 0 to 2 (shown as −∞ to +6.0 dB) | −∞ dB | How loud this input is in this output. |
| **Mute in 1 to out 3** (`mute_in1_to_out3`) | Off or On | Off | Silences this input in this output. It fades out over 5 ms. |
| **Mute in 2 to out 3** (`mute_in2_to_out3`) | Off or On | Off | Silences this input in this output. It fades out over 5 ms. |
| **Mute in 3 to out 3** (`mute_in3_to_out3`) | Off or On | Off | Silences this input in this output. It fades out over 5 ms. |
| **Mute in 4 to out 3** (`mute_in4_to_out3`) | Off or On | Off | Silences this input in this output. It fades out over 5 ms. |
| **In 1 to out 4** (`in1_to_out4`) | 0 to 2 (shown as −∞ to +6.0 dB) | −∞ dB | How loud this input is in this output. |
| **In 2 to out 4** (`in2_to_out4`) | 0 to 2 (shown as −∞ to +6.0 dB) | −∞ dB | How loud this input is in this output. |
| **In 3 to out 4** (`in3_to_out4`) | 0 to 2 (shown as −∞ to +6.0 dB) | −∞ dB | How loud this input is in this output. |
| **In 4 to out 4** (`in4_to_out4`) | 0 to 2 (shown as −∞ to +6.0 dB) | 0.0 dB | How loud this input is in this output. |
| **Mute in 1 to out 4** (`mute_in1_to_out4`) | Off or On | Off | Silences this input in this output. It fades out over 5 ms. |
| **Mute in 2 to out 4** (`mute_in2_to_out4`) | Off or On | Off | Silences this input in this output. It fades out over 5 ms. |
| **Mute in 3 to out 4** (`mute_in3_to_out4`) | Off or On | Off | Silences this input in this output. It fades out over 5 ms. |
| **Mute in 4 to out 4** (`mute_in4_to_out4`) | Off or On | Off | Silences this input in this output. It fades out over 5 ms. |
| **Fade** (`fade`) | 0, or 1 ms to 1 s, logarithmic | 0.005 s | The time a rotation takes, as a linear crossfade. At 0 it is instant, which clicks on audio. |

## Panel

12 by 10 grid units.

- Crossing grid: a row for each input (**In 1** (`in1`), **In 2** (`in2`), **In 3** (`in3`), **In 4** (`in4`)) and a column for each output (**Out 1** (`out1`), **Out 2** (`out2`), **Out 3** (`out3`), **Out 4** (`out4`)). Each cell is one crossing's level and mute:
  - Level: **In 1 to out 1** (`in1_to_out1`), mute **Mute in 1 to out 1** (`mute_in1_to_out1`)
  - Level: **In 1 to out 2** (`in1_to_out2`), mute **Mute in 1 to out 2** (`mute_in1_to_out2`)
  - Level: **In 1 to out 3** (`in1_to_out3`), mute **Mute in 1 to out 3** (`mute_in1_to_out3`)
  - Level: **In 1 to out 4** (`in1_to_out4`), mute **Mute in 1 to out 4** (`mute_in1_to_out4`)
  - Level: **In 2 to out 1** (`in2_to_out1`), mute **Mute in 2 to out 1** (`mute_in2_to_out1`)
  - Level: **In 2 to out 2** (`in2_to_out2`), mute **Mute in 2 to out 2** (`mute_in2_to_out2`)
  - Level: **In 2 to out 3** (`in2_to_out3`), mute **Mute in 2 to out 3** (`mute_in2_to_out3`)
  - Level: **In 2 to out 4** (`in2_to_out4`), mute **Mute in 2 to out 4** (`mute_in2_to_out4`)
  - Level: **In 3 to out 1** (`in3_to_out1`), mute **Mute in 3 to out 1** (`mute_in3_to_out1`)
  - Level: **In 3 to out 2** (`in3_to_out2`), mute **Mute in 3 to out 2** (`mute_in3_to_out2`)
  - Level: **In 3 to out 3** (`in3_to_out3`), mute **Mute in 3 to out 3** (`mute_in3_to_out3`)
  - Level: **In 3 to out 4** (`in3_to_out4`), mute **Mute in 3 to out 4** (`mute_in3_to_out4`)
  - Level: **In 4 to out 1** (`in4_to_out1`), mute **Mute in 4 to out 1** (`mute_in4_to_out1`)
  - Level: **In 4 to out 2** (`in4_to_out2`), mute **Mute in 4 to out 2** (`mute_in4_to_out2`)
  - Level: **In 4 to out 3** (`in4_to_out3`), mute **Mute in 4 to out 3** (`mute_in4_to_out3`)
  - Level: **In 4 to out 4** (`in4_to_out4`), mute **Mute in 4 to out 4** (`mute_in4_to_out4`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use it when several signals must reach several places, and you want to change which goes where while you play. Each cell of the grid is one crossing: the row is the input and the column is the output, as the ports run down the tile's sides. A crossing behaves like one strip of a [Mixer](core.mix.mixer.md): its level, and a mute that fades over 5 ms. Drag a cell up or down to set its level, click it to mute or unmute it, and double-click it to reset it. From the keyboard, Enter goes inside the grid, the arrows move between cells, Space mutes, and Enter grabs a level so the arrows change it.

A new Matrix passes In 1 to Out 1, In 2 to Out 2, and so on. A trigger on **Rotate** moves every input one output to the right, and Out 4 wraps to Out 1. Each input takes its row of settings with it, and the grid moves those settings too, so each cell sits under the output it feeds now. A fade shows both layouts at once. Four triggers come back to the start, and **Reset** goes back at once. **Fade** is how long a rotation takes; set it to 0 for gates and pitches.

Three example patches show its common set-ups:

- `patch-library/patches/matrix-multiple.ron`: one saw to four filters, a plain multiple with a level at each copy.
- `patch-library/patches/matrix-mutable-multiple.ron`: the same, with a mute at each copy.
- `patch-library/patches/matrix-rotating-router.ron`: four notes of a chord, one heard at a time, turned on each beat.

## On a panel

The grid goes on a sub-patch's panel, or on the front panel, as one control. Inside the sub-patch, choose **Expose Crossings** from the grid's menu, press the Expose pin of the **Crossings** row at the top of the Matrix's parameters in the inspector, or Cmd-drag (Ctrl-drag on Windows and Linux) the grid onto the panel editor. Each way exposes the whole grid. To put one crossing on the panel alone, use the Expose pin on that crossing's own row in the inspector.

If you exposed some crossings one by one first, exposing the whole grid takes them over. Their values, modulation, and MIDI mappings stay on the same crossings. A crossing that had a narrower range gets the full range, and its value does not change. A MIDI control mapped to that crossing then sweeps the full range, so the same turn of the control changes the level more, and the level can jump the next time you move it.

Unexpose and Delete take the whole grid off the panel, and Rename renames it. To keep one crossing, unexpose the grid, then expose that crossing from its row.

## Example patch

Four sines of a chord, with only Out 1 heard. The rotation on each beat brings the next note to Out 1, so the chord plays as an arpeggio.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Rotating Arpeggio"),
    modules: [
        PatchModule(id: 1, kind: "core.clock.transport@1"),
        PatchModule(id: 2, kind: "core.osc.oscillator@1", label: Some("Sine"), params: {"tune": 0}),
        PatchModule(id: 3, kind: "core.osc.oscillator@1", label: Some("Sine"), params: {"tune": 4}),
        PatchModule(id: 4, kind: "core.osc.oscillator@1", label: Some("Sine"), params: {"tune": 7}),
        PatchModule(id: 5, kind: "core.osc.oscillator@1", label: Some("Sine"), params: {"tune": 12}),
        PatchModule(id: 6, kind: "core.route.matrix@1"),
        PatchModule(id: 7, kind: "core.level.amplifier@1", params: {"gain": 0.25}),
        PatchModule(id: 8, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "on_beat"), to: (6, "rotate")),
        PatchCable(from: (2, "out"), to: (6, "in1")),
        PatchCable(from: (3, "out"), to: (6, "in2")),
        PatchCable(from: (4, "out"), to: (6, "in3")),
        PatchCable(from: (5, "out"), to: (6, "in4")),
        PatchCable(from: (6, "out1"), to: (7, "in")),
        PatchCable(from: (7, "out"), to: (8, "in")),
    ],
)
```

## See also

- [Mixer](core.mix.mixer.md)
- [Distributor](core.route.distributor.md)
- [Selector](core.route.selector.md)
- [Triggers and gates](../learn/triggers-and-gates.md)
