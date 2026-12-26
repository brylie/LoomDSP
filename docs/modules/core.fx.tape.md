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

## When to use it

Use Tape to give a sound the colour of analogue tape: rounder peaks, softer treble, and a small lift in the lows. At its defaults it is a light touch.

Three places to start:

- **A warm drum bus:** Speed at 15 ips, with Drive turned up until the peaks round off.
- **A pad that breathes:** Wow at 10% to 30%.
- **An old cassette:** Speed at 1⅞ ips, some Wow and Flutter, Hiss at about −60 dB, and a few Dropouts.

**Try this:** play drums through it and turn Drive up. Match keeps the level close to where it was, so you hear the peaks change and not the loudness. Turn Match off to hear the level rise too.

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

## Why it works this way

- **The treble bends first.** A tape machine boosts the treble before the tape and cuts it again after. So treble reaches the tape louder than the lows do.
- **Wow makes the sound a little late.** A pitch that drifts needs room to move early as well as late. At 100% the sound is about 3 ms late, and up to 6 ms at the most. The pitch also dips for a moment while you turn Wow up. With Wow and Flutter at 0 there is no delay.
- **Head bump does almost nothing at 3¾ ips.** The speed sets where the lift is, and at this one it is too low to hear.
- **Hiss does not stop when the music does,** as on a real tape. A patch with Hiss on is never silent.
- **Two Tapes need two Seeds.** With the same one, their hiss adds up as one louder noise and they drift together. Seed is in the inspector.

The [design](../design/tape.md) has every rule, and [Distortion and aliasing](../learn/distortion-and-aliasing.md) explains the curve.

## See also

- [Delay](core.fx.delay.md), whose Tape mode has the same tape in its echoes
- [Drive](core.distort.drive.md), whose Tape mode is the saturation alone
