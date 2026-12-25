# Tape

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

The colour of analogue tape: soft saturation, the wow and flutter of an unsteady motor, hiss, and dropouts.

| | |
|---|---|
| ID | `core.fx.tape` |
| Version | 1 |
| Family | Filters and effects |
| Category | Effect |
| Fills roles | [Effect](core.role.effect.md) |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **Input** (`in`) | audio, stereo | 0 | The sound to record. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Output** (`out`) | audio, stereo | bipolar | The sound played back from the tape. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Speed** (`speed`) | 1⅞ ips, 3¾ ips, 7½ ips, 15 ips, or 30 ips | 15 ips | The tape's speed, in inches a second. A slower tape is duller and hisses more. It never changes the pitch. |
| **Drive** (`drive`) | 0 to 1 (shown as 0 dB to +24 dB) | 0 dB | How hard the sound is recorded. The tape rounds off loud peaks, the treble first. |
| **Match** (`match`) | Off or On | On | Keeps the level steady as you turn Drive, so you hear the sound change and not the loudness. |
| **Wow** (`wow`) | 0 to 1 (shown as 0% to 100%) | 0% | How far the pitch drifts, slowly. It delays the sound by about 3 ms, and by up to 6 ms at its latest. |
| **Flutter** (`flutter`) | 0 to 1 (shown as 0% to 100%) | 0% | How far the pitch trembles, six times a second. |
| **Head bump** (`bump`) | 0 to 1 (shown as 0% to 100%) | 50% | How much the lows lift around the frequency the speed sets. |
| **Hiss** (`hiss`) | 0 to 0.015848933 (shown as Off to −36.0 dB) | Off | The level of the tape's own noise at 30 ips. A slower speed hisses more. |
| **Dropouts** (`dropouts`) | 0 to 1 (shown as 0% to 100%) | 0% | How often the tape lifts off the head for a moment, and the sound dips and dulls. |
| **Mix** (`mix`) | 0 to 1 (shown as 0% to 100%) | 100% | 0% is the input alone, and 100% is the tape alone. Wow and Flutter delay both. |
| **Seed** (`seed`) | 1 to 65535, whole numbers | 1 | Which hiss, dropouts, and drift the tape has: the same seed gives the same ones. |
| **Output** (`output`) | 0 to 3.981072 (shown as −∞ to +12.0 dB) | 0.0 dB | The level after everything else. |

## Panel

12 by 15 grid units.

- Shape preview: **Curve** (`out`) (read-only)
- Select: **Speed** (`speed`)
- Toggle: **Match** (`match`)
- Knob: **Drive** (`drive`)
- Knob: **Wow** (`wow`)
- Knob: **Flutter** (`flutter`)
- Knob: **Head bump** (`bump`)
- Knob: **Hiss** (`hiss`)
- Knob: **Dropouts** (`dropouts`)
- Knob: **Mix** (`mix`)
- Knob: **Output** (`output`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## What it does

Tape records the sound on a tape that is not there and plays it back. The tape rounds off loud peaks, loses some treble, lifts the lows a little, and can hiss, drift, and drop out. At its defaults it is a light touch at 15 inches per second. The [design](../design/tape.md) has every rule, and [Distortion and aliasing](../learn/distortion-and-aliasing.md) explains the curve.

## Start here

- **Warm a drum bus:** at **15 ips**, turn **Drive** up until the peaks round off. **Match** keeps the level steady.
- **Let a pad breathe:** a little **Wow**, 10% to 30%.
- **An old cassette:** **1⅞ ips**, some **Wow** and **Flutter**, **Hiss** at about −60 dB, and a few **Dropouts**.

## The controls

- **Speed** sets the treble, the bump of the lows, and the hiss together. A slower tape is duller and hisses more. It never changes the pitch.
- **Drive** is how hard the sound is recorded. The treble reaches the tape 6 dB louder than the lows, so it bends first.
- **Match** takes the added level out again. It is right for a sound near −6 dBFS. Turn it off to hear Drive get louder too.
- **Head bump** lifts the lows by up to 6 dB, at 50 Hz on 1⅞ ips, 25 Hz on 7½ ips, 51 Hz on 15 ips, and 102 Hz on 30 ips. On 3¾ ips it is at 13 Hz, too low to hear.
- **Hiss** is steady, also when nothing plays, so a patch with it on is never silent.
- **Dropouts** come at random, up to about 90 a minute. Each dulls and then dips the sound, for up to a quarter of a second. Below 40% they are shallower as well as rarer.
- **Seed**, in the inspector, picks which hiss, dropouts, and drift you get. Give each Tape in a patch its own, or their hiss adds up as one louder noise and they all drift together. A seed changed while it plays takes up to 4 seconds to drift apart.

## Good to know

- **Wow delays the sound.** At 100% that is about 3 ms, and up to 6 ms where the drift is latest, because it needs room to move early as well as late. Flutter needs far less, at most 0.1 ms. The delay glides in as you turn them up, so the pitch dips for a moment. With both at 0 there is no delay.
- **Beside its dry sound** at half and half, Tape at 15 ips makes no comb filter, but the treble gets quieter: about 3 dB at 8 kHz and 5 dB at 10 kHz. A slower speed takes more.

## Example patch

A saw on a slow, worn tape.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Worn Tape"),
    modules: [
        PatchModule(id: 1, kind: "core.io.midi-note@1"),
        PatchModule(id: 2, kind: "core.osc.oscillator@1", label: Some("Saw"), params: {"shape": "Saw"}),
        PatchModule(id: 3, kind: "core.mod.envelope@1"),
        PatchModule(id: 4, kind: "core.level.amplifier@1", params: {"gain": 0.5}),
        PatchModule(id: 5, kind: "core.fx.tape@1", params: {"speed": "3¾ ips", "drive": 0.4, "wow": 0.4, "flutter": 0.5, "hiss": 0.001, "dropouts": 0.2}),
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

- [Delay](core.fx.delay.md), whose Tape mode has the same tape in its echoes
- [Drive](core.distort.drive.md), whose Tape mode is the saturation alone
