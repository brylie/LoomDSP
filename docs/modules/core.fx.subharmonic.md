# Subharmonic

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Follows the pitch of a single-note input and adds a sine at a half, a third, or a smaller fraction of it.

| | |
|---|---|
| ID | `core.fx.subharmonic` |
| Version | 1 |
| Family | Filters and effects |
| Category | Effect |
| Fills roles | [Effect](core.role.effect.md) |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **In** (`in`) | audio | 0 | One note at a time: a bass, a voice, a lead. A chord gives an unsteady sub tone. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Out** (`out`) | audio | bipolar | The mix of the input and the sub tone. |
| **Sub** (`sub`) | audio | bipolar | The sub tone alone, before the mix. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Division** (`division`) | 2 to 8, whole numbers | 2 | The sub tone is the input's frequency divided by this: 2 is an octave down, 3 an octave and a fifth. On the picture, drag to the left for more. |
| **Mix** (`mix`) | 0 to 1 (shown as 0% to 100%) | 50% | 0% is the input alone, and 100% the sub tone alone. |

## Panel

11 by 8 grid units.

- Waveform face, with handles on **Division** (`division`)
- Number: **Division** (`division`)
- Knob: **Mix** (`mix`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use the Subharmonic to add weight under a single-note line. It finds the pitch of its input from where the wave crosses zero, and plays a sine at the input's frequency divided by Division: 2 is an octave down, 3 an octave and a fifth down, 4 two octaves down.

The sub tone follows the input in three ways:

- **Pitch.** Each new note is found within about three of its cycles.
- **Phase.** Every Division cycles of the input, the sine starts its cycle with the input's, so the two stay locked together instead of drifting. A correction bends the sine into place over one cycle of the input, so it never clicks.
- **Level.** The sine is as loud as the input's peak over its last cycle, so a dying note's sub dies with it. When the input stops, the sine fades out over about 50 ms, with no click.

Mix sets the blend at Out: 0% is the input alone, and 100% the sub tone alone. Sub always has the sub tone alone, to process or mix on its own. A new Division starts at the input's next cycle, and the old sub tone fades into the new one over 10 ms, so it never clicks.

The tracker reads the input through a fixed band from 20 Hz to 2 kHz, so it works best on bass, voices, and leads. **Play one note at a time:** a chord crosses zero at no steady period, and the sub tone wanders. After a rest of more than 100 ms the sub tone fades out, and the next note's sub stays silent until its pitch is found. A note that follows sooner keeps the last pitch for two or three of its cycles, until its own is confirmed.

## Example patch

A thin saw bass with a sub an octave below at 40%.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Sub Bass"),
    modules: [
        PatchModule(id: 1, kind: "core.io.midi-note@1"),
        PatchModule(id: 2, kind: "core.osc.oscillator@1", label: Some("Saw"), params: {"shape": "Saw", "octave": -2}),
        PatchModule(id: 3, kind: "core.mod.envelope@1"),
        PatchModule(id: 4, kind: "core.level.amplifier@1"),
        PatchModule(id: 5, kind: "core.fx.subharmonic@1", params: {"mix": 0.4}),
        PatchModule(id: 6, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "pitch"), to: (2, "pitch")),
        PatchCable(from: (1, "gate"), to: (3, "gate")),
        PatchCable(from: (2, "out"), to: (4, "in")),
        PatchCable(from: (3, "out"), to: (4, "level")),
        PatchCable(from: (4, "out"), to: (5, "in")),
        PatchCable(from: (5, "out"), to: (6, "in")),
    ],
)
```

## See also

- [Distortion and aliasing](../learn/distortion-and-aliasing.md)
- [Subharmonic spec](../design/subharmonic.md)
- [Quarter-Cycle Pair](core.filter.quarter-cycle-pair.md)
