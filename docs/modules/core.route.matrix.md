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
| **Reset** (`reset`) | gate | transport reset | A rising edge goes back to no rotation. With no cable, the transport's return to bar 1 resets it. |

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

Use the Matrix when several signals must reach several places, and you want to change which goes where while you play. The rows are the inputs, and the columns are the outputs. Each cell is one crossing, with a level and a mute:

- **Drag** a cell up or down to set its level.
- **Click** it to mute or unmute it.
- **Double-click** it to reset it.

With the keyboard, Enter goes inside the grid, the arrows move, and Space mutes. Enter grabs a level, so that the arrows change it.

**Try this:** cable four sounds into the inputs and listen to Out 1. Send a trigger to **Rotate** on each beat, and you hear them one after the other.

## Example patch

Four sines of a chord, with only Out 1 heard. Each beat brings the next note to Out 1, so the chord plays as an arpeggio.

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

## Why it works this way

- **A rotation takes the settings with it.** Each input keeps its own levels and mutes and moves one output to the right, from Out 4 back to Out 1. The grid moves too, so each cell stays under the output it feeds. After four triggers you are back at the start.
- **Set Fade to 0 for gates and pitches.** A fade gives values halfway between two notes, which no one played. For sound, keep a little fade, or the jump clicks.
- **On a sub-patch's panel, the grid is one control.** Choose **Expose Crossings** from its menu. For one crossing alone, use the pin on its row in the inspector.

The [design](../design/routing.md) has every rule.

## See also

- [Mixer](core.mix.mixer.md), when everything goes to one place
- [Matrix as a multiple](../../patch-library/patches/matrix-multiple.ron), one saw to four filters
- [The same with mutes](../../patch-library/patches/matrix-mutable-multiple.ron)
- [Rotating router](../../patch-library/patches/matrix-rotating-router.ron)
