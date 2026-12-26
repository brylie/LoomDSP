# Ladder

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

A resonant low-pass with a 12, 18, or 24 dB slope; high resonance thins the bass and, at 18 and 24 dB, goes on singing after a sound. The cutoff input adds pitch: each +0.1 raises the cutoff one octave.

| | |
|---|---|
| ID | `core.filter.ladder` |
| Version | 1 |
| Family | Filters and effects |
| Category | Filter |
| Fills roles | [Filter](core.role.filter.md) |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **In** (`in`) | audio | 0 | The audio to filter. |
| **Cutoff** (`cutoff`) | pitch | 0 | Moves the cutoff as pitch: each +0.1 raises it one octave. |
| **Pitch** (`pitch`) | pitch | 0 | The note the cutoff follows while Key track is on. 0 is middle C. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Out** (`out`) | audio | bipolar | Keeps the frequencies below the cutoff. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Cutoff** (`cutoff`) | 20 to 20000 Hz, logarithmic | 1000 Hz | The frequency where the filter starts to cut. |
| **Resonance** (`resonance`) | 0 to 1 | 0.2 | Feeds the output back to boost the cutoff. At 1, the 18 and 24 dB slopes oscillate on their own. |
| **Drive** (`drive`) | 0 to 1 | 0 | Raises the input level, up to 8 times (+18 dB), so the feedback saturates sooner. |
| **Slope** (`slope`) | 12 dB, 18 dB, or 24 dB | 24 dB | How steeply the filter cuts above the cutoff: two, three, or four stages in the loop. |
| **Key track** (`key_track`) | Off or On | Off | Moves the cutoff with the note on Pitch, so high and low notes keep the same tone. |
| **Key track amount** (`key_track_amount`) | 0 to 2 (shown as 0% to 200%) | 100% | How far the cutoff follows the note while Key track is on. At 100% it moves one octave for each octave of the note. |

## Panel

11 by 12 grid units.

- Response curve face, with handles on **Cutoff** (`cutoff`), **Resonance** (`resonance`)
- Select: **Slope** (`slope`)
- Knob: **Drive** (`drive`)
- Knob: **Cutoff** (`cutoff`)
- Knob: **Resonance** (`resonance`)
- Toggle: **Key track** (`key_track`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use Ladder for the classic subtractive sound: a low-pass that thickens as you raise the resonance. Pick the slope on the panel: 24 dB is dark and steep, 18 dB is a little brighter, and 12 dB keeps more of the high end. At resonance 1 the 24 dB slope whistles at the cutoff and the 18 dB slope at about 1.7 times it. The whistle needs a sound to start it: with silence at the input from the start, the filter stays silent. After one short sound, such as a click, it goes on whistling a sine by itself. The 12 dB slope never whistles.

High resonance thins the bass, as on a classic ladder. Turn up Drive to get the level back and to push the feedback into saturation. Drive can alias at high settings. The cutoff input tracks pitch at 0.1 per octave, so an envelope or the note's pitch can move it. To open the filter with an envelope, drag the envelope's output onto the Cutoff knob, then set how far it goes in the inspector.

## Following the note

Higher notes have brighter harmonics. Turn Key track on, and the filter opens as the note rises, so every note keeps the same tone. It finds the note that plays this sound and patches it into Pitch. Turn it off to hear the difference. For half the effect, set Key track amount in the inspector to 50%.

## Example patch

A saw through the ladder, with an envelope opening the cutoff on every note. A Depth and Offset sets the envelope's depth: a depth of 0.3 opens it up to three octaves (0.1 per octave).

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Ladder Sweep"),
    modules: [
        PatchModule(id: 1, kind: "core.io.midi-note@1"),
        PatchModule(id: 2, kind: "core.osc.oscillator@1", label: Some("Saw"), params: {"shape": "Saw"}),
        PatchModule(id: 3, kind: "core.mod.envelope@1", params: {"attack": 0.005, "decay": 0.4, "sustain": 0.2, "curve": 0.5}),
        PatchModule(id: 4, kind: "core.filter.ladder@1", params: {"cutoff": 300, "resonance": 0.7}),
        PatchModule(id: 5, kind: "core.io.audio-out@1"),
        PatchModule(id: 6, kind: "core.level.depth-offset@1", params: {"depth": 0.3}),
    ],
    cables: [
        PatchCable(from: (1, "pitch"), to: (2, "pitch")),
        PatchCable(from: (1, "gate"), to: (3, "gate")),
        PatchCable(from: (2, "out"), to: (4, "in")),
        PatchCable(from: (3, "out"), to: (6, "in")),
        PatchCable(from: (6, "out"), to: (4, "cutoff")),
        PatchCable(from: (4, "out"), to: (5, "in")),
    ],
)
```

## See also

- [How a ladder filter sings](../learn/ladder-filter.md)
- [Pitch at 0.1 per octave](../learn/pitch.md)
- [Multimode Filter](core.filter.multimode.md)
- [Gentle Filter](core.filter.gentle.md)
