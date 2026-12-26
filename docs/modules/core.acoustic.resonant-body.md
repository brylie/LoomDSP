# Resonant Body

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

A modal resonator: a bank of tuned modes that rings like a string, a bar, a plate, a drum skin, or a tube when it is struck or fed a sound.

| | |
|---|---|
| ID | `core.acoustic.resonant-body` |
| Version | 1 |
| Family | Sources |
| Category | Acoustic |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **In** (`in`) | audio | 0 | A sound that excites the modes. |
| **Strike** (`strike`) | gate | 0 | A rising edge strikes the body, so it rings with nothing else patched. |
| **Pitch** (`pitch`) | pitch | 0 | The first mode's pitch. 0 is middle C, and +0.1 is one octave up. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Out** (`out`) | audio | bipolar | The modes' sum. A strike peaks near 1. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Body** (`body`) | String, Bar, Plate, Membrane, or Tube | String | What the modes ring like: their frequency ratios, and how loud each rings where it is struck. |
| **Modes** (`modes`) | 1 to 32, whole numbers | 16 | How many modes ring. Modes above 0.45 of the sample rate are silent. |
| **Tune** (`tune`) | -48 to 48 st | 0 st | Shifts the pitch in semitones. |
| **Octave** (`octave`) | -10 to 10 oct, whole numbers | 0 oct | Shifts the pitch in whole octaves. |
| **Decay** (`decay`) | 0.01 to 30 s, logarithmic | 1.5 s | How long the first mode takes to fall 60 dB. |
| **Damping** (`damping`) | 0 to 1 | 0.5 | How much faster the higher modes die. At 0 they all fall alike. |
| **Position** (`position`) | 0.02 to 0.5 | 0.2 | Where the body is struck, from near its edge to its middle. It sets how loud each mode rings. |

## Panel

16 by 11 grid units.

- Response curve face, with handles on **Decay** (`decay`)
- Select: **Body** (`body`)
- Number: **Modes** (`modes`)
- Knob: **Tune** (`tune`)
- Number: **Octave** (`octave`)
- Knob: **Position** (`position`)
- Knob: **Damping** (`damping`)
- Knob: **Decay** (`decay`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## How it rings

The Resonant Body is a bank of resonant modes: sines that ring at a body's own frequencies and die away. A rising edge on **Strike** strikes the body, so a clock or a gate into Strike alone makes it ring like a struck bar or drum. A sound into **In**, a burst of noise or a short click, excites the same modes, as a mallet or a bow would.

**Body** sets the frequencies of the modes as ratios to the first:

- **String** rings at whole-number ratios, so it sounds pitched.
- **Bar** has stretched ratios, like a glockenspiel or a marimba bar.
- **Plate** and **Membrane** have dense, unrelated ratios, like a gong or a drum skin.
- **Tube** rings only at the odd ratios, hollow like a closed pipe.

**Pitch**, **Tune**, and **Octave** set the first mode, as on the oscillators. **Decay** is how long the first mode takes to fall 60 dB, and **Damping** makes the higher modes die sooner, which sounds softer and more wooden. **Position** is where the body is struck: near the edge brings out the high modes, and the middle leaves some out. **Modes** sets how many ring; modes above 0.45 of the sample rate are silent.

A strike peaks near 1. A long decay fed a steady sound can build up, so start with the level down.

## Reading the picture

Each upright line is one mode, low pitches at the left and high ones at the right. Its height is how loud a strike makes it. When you strike the body, the lines light up and then fall, each at its own speed.

The grey bar under a line shows how long that mode rings: a longer bar rings longer. Point at the picture and drag the bar at the left down for a longer **Decay**, and up for a shorter one. The first mode's bar ends at the dashed line. Turn up **Damping** and the bars of the higher modes get shorter.

## Example patch

A membrane struck on every eighth note, a little like a tuned hand drum.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Struck Membrane"),
    modules: [
        PatchModule(id: 1, kind: "core.clock.clock@2", params: {"note": "1/8", "width": 0.1}),
        PatchModule(id: 2, kind: "core.acoustic.resonant-body@1", params: {"body": "Membrane", "decay": 0.6, "octave": -1}),
        PatchModule(id: 3, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "gate"), to: (2, "strike")),
        PatchCable(from: (2, "out"), to: (3, "in")),
    ],
)
```

## See also

- [Swept Sine](core.osc.sweep.md)
- [Noise](core.osc.noise.md)
