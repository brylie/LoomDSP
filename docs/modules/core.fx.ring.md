# Ring Modulator

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Multiplies the input by a second signal, from tremolo to metallic ring tones.

| | |
|---|---|
| ID | `core.fx.ring` |
| Version | 1 |
| Family | Filters and effects |
| Category | Effect |
| Fills roles | [Effect](core.role.effect.md) |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **Input** (`in`) | audio | 0 | The signal to modulate. |
| **Modulator** (`modulator`) | audio | 0 | Multiplies the input. With nothing patched, the module's own sine at Frequency. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Output** (`out`) | audio | bipolar | The modulated signal. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Mix** (`mix`) | 0 to 1 (shown as Dry to Ring) | Ring | 0 is the input alone, the middle is amplitude modulation, and 1 is ring modulation. |
| **Frequency** (`frequency`) | 0.1 to 20000 Hz, logarithmic | 100 Hz | The frequency of the module's own sine. |

## Panel

13 by 10 grid units.

- Sum and difference face, with handles on **Frequency** (`frequency`), **Mix** (`mix`)
- Knob: **Frequency** (`frequency`)
- Knob: **Mix** (`mix`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## What it does

The Ring Modulator multiplies its input by a second signal. Two sines multiplied give two new ones, at the sum and the difference of their frequencies, and neither of the originals. The [design](../design/shapers.md#ring-modulator-mt-shape-03) has every rule, and [Ring and amplitude modulation](../learn/ring-modulation.md) explains the ideas.

## The picture

The face shows what the module does to one example tone, "In 440 Hz". The difference and the sum stand on each side of it, Frequency away, and Mix sets how high they are and how much of the tone is left. Your own sound is not measured: each of its tones splits in the same way.

- Drag the dot on **Sum** sideways to set Frequency, and up or down to set Mix.
- Below 20 Hz the picture says "Tremolo" and its rate, since you hear the level move and not two tones.
- When Frequency passes 440 Hz, the difference turns back at 0 Hz and is drawn faint, where it sounds.
- With a cable in Modulator the side stems are dashed, since the picture cannot know that signal's frequency.

## Mix, and the AM point

Mix is one line from the input alone to the product alone:

- **Dry**, at 0: the input, exactly.
- **AM**, at the middle: amplitude modulation at full depth. The input keeps its own pitch at -6 dB, and the sum and difference come in at -12 dB each. With a slow modulator this is tremolo.
- **Ring**, at 1: the sum and difference alone, each at -6 dB. The input's own pitch is gone, which is what makes the sound metallic.

Between them the knob reads "70% ring" and so on. A double-click goes back to Ring.

## The Modulator input and the own sine

With nothing in **Modulator**, the module plays its own sine at **Frequency**, so one cable into Input makes sound. A cable in Modulator replaces the own sine, and Frequency is then not used; the inspector and the screen reader say so. Plugging or pulling the cable fades between the two over 5 ms, with no click. The own sine starts from phase 0 when the patch loads and runs freely after that: it does not restart on a note.

- Below about 20 Hz you hear the level move: tremolo.
- From 20 Hz to a few hundred Hz the sidebands make a rough, buzzing tone.
- Higher, they are pitches of their own, and the sound turns bell-like.

To make the sidebands follow the note, patch an oscillator that plays the note into Modulator.

## Level and aliasing

With the own sine the output is never louder than the input, so there is no output knob. A loud signal in Modulator can make it louder. The sum of the two frequencies folds back when it passes half the sample rate; with the own sine at 1 kHz at 48 kHz, only input above 23 kHz folds.

## Example patch

A saw through the Ring Modulator with its own sine at 5 Hz and Mix at AM: a tremolo. Turn Frequency up past 100 Hz to hear it turn metallic. The example patch [Ring Pad](../../patch-library/patches/ring-pad.ron) chains a slow one and a fast one.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Ring Tremolo"),
    modules: [
        PatchModule(id: 1, kind: "core.io.midi-note@1"),
        PatchModule(id: 2, kind: "core.osc.oscillator@1", label: Some("Saw"), params: {"shape": "Saw"}),
        PatchModule(id: 3, kind: "core.fx.ring@1", params: {"mix": 0.5, "frequency": 5.0}),
        PatchModule(id: 4, kind: "core.mod.envelope@1"),
        PatchModule(id: 5, kind: "core.level.amplifier@1", params: {"gain": 0.5}),
        PatchModule(id: 6, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "pitch"), to: (2, "pitch")),
        PatchCable(from: (2, "out"), to: (3, "in")),
        PatchCable(from: (1, "gate"), to: (4, "gate")),
        PatchCable(from: (3, "out"), to: (5, "in")),
        PatchCable(from: (4, "out"), to: (5, "level")),
        PatchCable(from: (5, "out"), to: (6, "in")),
    ],
)
```

## See also

- [Ring and amplitude modulation](../learn/ring-modulation.md)
- [Normals](../learn/normals.md#inputs-that-switch), on inputs that switch to a source of their own
- [Multiply](core.math.multiply.md), the plain product of two signals with no own sine and no mix
