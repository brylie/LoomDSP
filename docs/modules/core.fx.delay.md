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
- Select: **Time mode** (`time_mode`)
- Select: **Note length** (`note`)
- Select: **Change** (`change`)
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

The Delay records what it hears and plays it back a moment later. Feedback sends each echo round again, a little quieter, so one sound becomes a row of repeats. The [design](../design/delay-effect.md) has every rule, and [Echoes and reverberation](../learn/echoes-and-reverberation.md) explains the ideas.

- **Modes.** Clean repeats the sound exactly. Tape darkens each repeat a little more, loses the lowest lows, and bends the pitch slowly with Wobble, as a worn tape machine does. Diffuse runs each repeat through four short all-pass filters, so the repeats soften into a wash while keeping their level. Analog darkens and roughens each repeat as a chain of storage cells does, more so at long times, and drifts the pitch gently. Reverse plays each echo backward. Shimmer moves each repeat up or down by its Interval.
- **Time.** In Seconds, Time sets the gap from 1 ms to 8 s. In Notes, the gap is a note at the tempo, so the echoes stay on the beat when the tempo changes. For a long, spacey echo choose 1, 2 or 4 bars: it follows the tempo by itself, with no clock cable. A note longer than 16 s, or than 8 s in Reverse, or a time shorter than a mode allows, such as 30 ms in Shimmer, is held at the limit, and the readout says "held at".
- **Turning Time while it plays.** With Change at Fade, the default in Clean and Diffuse, a turning time knob is followed in 30 ms crossfades, so it moves in small steps with no pitch bend. With Glide, and always in Tape and Analog, the echoes slide to the new time and the pitch bends while they move, like a tape machine changing speed.
- **Feedback at 100%.** Clean and Diffuse with Tone at Flat hold their repeats for as long as you like. Tape, Analog, and any Tone other than Flat, fade slowly. Every repeat passes a soft limit, so the loop never runs away, however loud the input.
- **Reverse.** Reverse plays one echo and has no wobble. Taps, Change and Wobble come back when you leave Reverse, with the values you set. Time sets the length of each backward piece, from 20 ms to 8 s. Reverse swells at each splice. At very short times it turns into a buzz. At 100% feedback Reverse fades very slowly and settles into a buzz. Try this: Play short notes. Set Time to 1 s and Mix to 50%. Each note's echo swells into the note.
- **Shimmer.** Interval sets how far each repeat moves: an octave up, a fifth up, or an octave down. Each repeat moves once more, so with feedback the echoes rise or fall in steps. The repeats climb once per pass and get darker as the low-pass cuts them. Octave up is darker than Fifth up, by design. The echo is a little soft. A new Interval shifts the next repeat. Repeats already in the loop keep their pitch and fade away. At 100% feedback the repeats fade slowly, as the low-pass and the shifter keep a little loss on each pass. Shimmer plays one echo and has no wobble, and its time always crossfades.
- **Taps.** With more than one tap, each repeat holds that many echoes, spaced evenly across the time and each quieter than the last, for a short rhythm inside every repeat. Only the last tap feeds back, so Feedback sets the same tail at any number of taps. With more taps the shortest time is longer, so the first tap still has room.
- **Tone.** Left of the middle darkens the repeats, right thins them. The change builds up on each pass.
- **Ping-pong.** At Off each side echoes itself. At Full each repeat moves to the other side, so they bounce left and right.
- **Mix.** 0 is the sound alone, 1 the echoes alone. The mix keeps the loudness even across the knob.
- **The face.** Each echo is a stem on a time line from 1 ms to 8 s, as tall as it is loud. An echo later than 8 s stands at the end of the line. Drag the Time handle left or right to set the time, or in Notes mode the Note handle to pick the note nearest where you let go. Drag the Feedback handle up or down to set how loud the next repeat comes back. Small ticks under the line mark the beat, and the row under the axis says the time and the feedback. [Reading a module face](../learn/reading-a-module-face.md) explains the rest.


## Ping-pong echoes

A new Delay plays ping-pong echoes: Ping-pong is at Full, and Time mode is Notes, at a dotted eighth (1/8 dotted), a classic choice. The first echo plays on the left, the next on the right, and so on, also from a mono sound. The echoes follow the tempo, so they stay on the beat when it changes. Between Off and Full, the repeats move toward the middle, which keeps them whole on a mono speaker. At Off, a stereo sound keeps its sides in every echo.

## Example patch

A plucked saw with a tape echo a dotted eighth behind it. Play a few notes and listen to the repeats bounce between the sides. The example patch [Tape Echo](../../patch-library/patches/tape-echo.ron) plays a longer version on its own.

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

## See also

- [Echoes and reverberation](../learn/echoes-and-reverberation.md)
- [Simple Delay](core.fx.simple-delay.md), the bare buffer for building your own loops
- [Clock](core.clock.clock.md), whose note lengths Notes mode shares
