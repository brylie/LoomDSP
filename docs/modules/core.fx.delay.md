# Delay

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Echoes a sound in time with the music or in seconds, clean, like a tape, smeared into a wash, dark and rough like a chain of storage cells, backward, or moved in pitch, and ping-pongs the repeats.

| | |
|---|---|
| ID | `core.fx.delay` |
| Version | 2 |
| Family | Filters and effects |
| Category | Effect |
| Fills roles | [Effect](core.role.effect.md) |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **In** (`in`) | audio, stereo | 0 | The sound to echo. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Out** (`out`) | audio, stereo | bipolar | The sound and its echoes, mixed. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Mode** (`mode`) | Clean, Tape, Diffuse, Analog, Reverse, or Shimmer | Clean | What each repeat does to the sound. |
| **Time mode** (`time_mode`) | Seconds or Notes | Notes | Whether the time is set in seconds or as a note at the tempo. |
| **Time** (`time`) | 0.001 to 8 s, logarithmic | 0.375 s | How long until the first echo. |
| **Note length** (`note`) | 4 bars, 4 bars dotted, 4 bars triplet, 2 bars, 2 bars dotted, 2 bars triplet, 1 bar, 1 bar dotted, 1 bar triplet, 1/2, 1/2 dotted, 1/2 triplet, 1/4, 1/4 dotted, 1/4 triplet, 1/8, 1/8 dotted, 1/8 triplet, 1/16, 1/16 dotted, 1/16 triplet, 1/32, 1/32 dotted, or 1/32 triplet | 1/8 dotted | How long until the first echo, as a note at the tempo. |
| **Feedback** (`feedback`) | 0 to 1 (shown as 0% to 100%) | 40% | How much of each repeat comes back as the next. |
| **Tone** (`tone`) | -1 to 1 (shown as Dark 100% to Thin 100%) | Flat | Darkens the repeats below the middle and thins them above it, more on each pass. |
| **Wobble** (`wobble`) | 0 to 1 (shown as 0% to 100%) | 30% | How much the speed drifts, bending the repeats' pitch. |
| **Diffusion** (`diffusion`) | 0 to 1 (shown as 0% to 100%) | 60% | How much each pass smears the repeats. |
| **Change** (`change`) | Fade or Glide | Fade | How the echoes move to a new time: a crossfade, or a glide that bends the pitch. |
| **Interval** (`interval`) | Octave up, Fifth up, or Octave down | Octave up | How far each repeat moves in pitch: an octave up, a fifth up, or an octave down. |
| **Taps** (`taps`) | 1 to 4, whole numbers | 1 | How many echoes each repeat holds, spaced evenly across the time and each quieter than the last. |
| **Ping-pong** (`spread`) | 0 to 1 (shown as Off to Full) | Full | Sends the repeats from side to side. Full is ping-pong: each repeat on the other side. Off keeps each side echoing into itself. In between, the repeats gather toward the middle. |
| **Mix** (`mix`) | 0 to 1 | 0.3 | 0 is the sound alone, and 1 is the echoes alone, at equal power. |
| **Output** (`output`) | 0 to 3.981072 (shown as −∞ to +12.0 dB) | 0.0 dB | The level after the mix. |

## Panel

26 by 11 grid units.

- Taps face, with handles on **Time** (`time`), **Note length** (`note`), **Feedback** (`feedback`)
- Select: **Mode** (`mode`)
- Two-way box: **Time mode** (`time_mode`)
- Select: **Note length** (`note`)
- Two-way box: **Change** (`change`)
- Select: **Interval** (`interval`)
- Knob: **Time** (`time`)
- Number: **Taps** (`taps`)
- Knob: **Feedback** (`feedback`)
- Knob: **Tone** (`tone`)
- Knob: **Wobble** (`wobble`)
- Knob: **Diffusion** (`diffusion`)
- Knob: **Ping-pong** (`spread`)
- Knob: **Mix** (`mix`)
- Knob: **Output** (`output`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use Delay to make a sound repeat after itself, from one quick echo to a long wash. It can follow the tempo.

Pick a **Mode** first:

- **Clean:** each repeat is an exact copy.
- **Tape:** each repeat is darker, with a slow wobble in pitch.
- **Diffuse:** the repeats blur into a wash.
- **Analog:** darker and rougher, more so at long times.
- **Reverse:** each echo plays backward.
- **Shimmer:** each repeat moves up or down in pitch.

**Try this:** play short notes into a new Delay. The echoes keep time with the tempo and bounce from side to side, the sound known as ping-pong. Turn Ping-pong to Off, and each side echoes itself.

For a long, spacey echo, set Note length to 1, 2, or 4 bars. It follows the tempo by itself, with no clock cable.

## Example patch

A plucked saw with a tape echo a dotted eighth behind it. Play a few notes and listen to the repeats bounce between the sides.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Plucked Echo"),
    modules: [
        PatchModule(id: 1, kind: "core.io.midi-note@1"),
        PatchModule(id: 2, kind: "core.osc.oscillator@1", label: Some("Saw"), params: {"shape": "Saw"}),
        PatchModule(id: 3, kind: "core.mod.envelope@1", params: {"mode": "AD", "decay": 0.2}),
        PatchModule(id: 4, kind: "core.level.amplifier@1", params: {"gain": 0.4}),
        PatchModule(id: 5, kind: "core.fx.delay@2", params: {"mode": "Tape", "time_mode": "Notes", "feedback": 0.5, "spread": 0.7, "mix": 0.4}),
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

- **Between Off and Full, the echoes gather in the middle.** They cross only part of the way to the other side. So they stay whole on a speaker that plays both sides as one.
- **Feedback at 100% does not get louder.** Every repeat passes a soft limit. In Clean and Diffuse, with Tone at Flat and Ping-pong at Off or Full, the repeats last as long as you like. The other modes lose a little on each pass, so they fade.
- **The pitch bends in Tape and Analog when you turn Time.** The echoes slide to the new time, as on a tape machine that changes speed. Clean and Diffuse fade to it instead, unless you set Change to Glide.
- **Sometimes the time reads "held at" and a number.** Some modes cannot go as short or as long as others, and the tempo can ask for more than 16 s. The Delay then stays at its limit.
- **Shimmer gets darker as it climbs.** Each repeat moves again by the Interval. Before a move up, a low-pass takes out the highest sounds, which would come back as false tones.

[Echoes and reverberation](../learn/echoes-and-reverberation.md) explains the ideas, and the [design](../design/delay-effect.md) has every rule.

## See also

- [Simple Delay](core.fx.simple-delay.md), for building your own loops
- [Clock](core.clock.clock.md), which shares the note lengths
- [Tape Echo](../../patch-library/patches/tape-echo.ron), a longer example that plays on its own
- [Reading a module face](../learn/reading-a-module-face.md)
