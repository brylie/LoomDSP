# Reverb

<!-- Generated from the module's descriptor by `loom modules --markdown`. Edit the descriptor, not this part. -->

Places a sound in a space: a small room, a large hall, a bright, dense plate, a slowly drifting cloud, a bouncing spring, or a hall whose tail climbs in pitch.

| | |
|---|---|
| ID | `loom.fx.reverb` |
| Version | 2 |
| Family | Filters and effects |
| Category | Effect |
| Fills roles | [Effect](loom.role.effect.md) |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **In** (`in`) | audio, stereo | 0 | The sound to place in the space. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Out** (`out`) | audio, stereo | bipolar | The sound and its reverb, mixed. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Mode** (`mode`) | Room, Hall, Plate, Cloud, Spring, or Shimmer | Hall | The character of the reverb. |
| **Size** (`size`) | 0 to 1 (shown as 0% to 100%) | 70% | How large the space is; while you move it, the tail bends a little in pitch. |
| **Decay** (`decay`) | 0.1 to 60 s, logarithmic | 2.8 s | How long the tail lasts: the time for low sounds to fall by 60 dB. |
| **Pre-delay** (`pre_delay`) | 0, or 1 ms to 0.25 s, logarithmic | 0.02 s | The gap between the sound and the start of its reverb. |
| **Diffusion** (`diffusion`) | 0 to 1 (shown as 0% to 100%) | 70% | How much sharp attacks are smeared into a smooth, dense wash. |
| **Damping** (`damping`) | 0 to 1 (shown as 0% to 100%) | 40% | How much faster high sounds fade than low ones. |
| **Modulation** (`modulation`) | 0 to 1 (shown as 0% to 100%) | 25% | How much the space slowly moves, which breaks up ringing tones. |
| **Interval** (`interval`) | Octave up, Fifth up, or Octave down | Octave up | How far the tail moves in pitch on each pass: an octave up, a fifth up, or an octave down. |
| **Shimmer** (`shimmer`) | 0 to 1 (shown as 0% to 100%) | 30% | How much of the tail is moved in pitch and fed back. |
| **Mix** (`mix`) | 0 to 1 | 0.25 | 0 is the sound alone, and 1 is the reverb alone, at equal power. |
| **Output** (`output`) | 0 to 3.981072 (shown as −∞ to +12.0 dB) | 0.0 dB | The level after the mix. |

## Panel

15 by 17 grid units.

- Shape preview: **Tail** (`out`) (read-only)
- Select: **Mode** (`mode`)
- Select: **Interval** (`interval`)
- Knob: **Size** (`size`)
- Knob: **Decay** (`decay`)
- Knob: **Pre-delay** (`pre_delay`)
- Knob: **Diffusion** (`diffusion`)
- Knob: **Damping** (`damping`)
- Knob: **Modulation** (`modulation`)
- Knob: **Shimmer** (`shimmer`)
- Knob: **Mix** (`mix`)
- Knob: **Output** (`output`)

<!-- Hand-written notes go below this line. `loom modules --markdown` keeps them. -->

## When to use it

The Reverb places a sound in a space. Its first reflections tell the ear how large the space is, and its tail of many echoes, too close together to hear one by one, tells how long the space rings. The [design](../design/reverb.md) has every rule, and [Echoes and reverberation](../learn/echoes-and-reverberation.md) explains the ideas.

- **Mode.** Each mode is a different space, with its own line lengths, reflections, and character. Choosing a mode never moves a knob, so you can compare two modes with the same settings. While the tail rings, a new mode's lengths glide in over about half a second, so the tail bends a little in pitch, and its early reflections, and Cloud's all-passes in its lines, fade across in 50 ms. Changing to or from Spring fades the network and the spring across in 50 ms too, and the one coming in starts empty, so an old tail never comes back. Changing to Shimmer fades its moved tail in, and changing away fades it out, in 50 ms.
- **Room.** A small space with clear early reflections close behind the sound. Try this: play short drum hits or plucks. Set Decay to 0.6 s and Mix to 0.3, and the sound moves into a room around you.
- **Hall.** A large space. Its early reflections come later and spread wider, and its tail is long and smooth. Try this: play slow chords with Decay at 2.8 s. Raise Pre-delay to 40 ms, and the start of each chord stays clear in front of the hall.
- **Plate.** Bright and dense from the first moment, with no early reflections, as a sheet of metal rings. Try this: play a voice or a snare. Set Damping to 20% and Decay to 1.5 s, and a bright shine sits behind it.
- **Cloud.** The softest, slowest space. It has no early reflections, an attack swells in instead of striking, and the tail thickens into a wash with no repeat you can pick out. The drift is slower than in the other modes. At full Diffusion, Cloud's input all-passes ring for about 0.4 s by themselves, so a shorter decay rings longer than set: about half again at 0.3 s and about double at 0.2 s. Try this: play held chords, then raise Decay from 2.8 s to 20 s.
- **Spring.** A spring tank, as in a guitar amplifier. Each echo comes back as a short upward sweep, the twang, and the echoes bounce at a steady rate that Size sets: for the lowest sounds, from 20 ms apart at 0% to 80 ms apart at 100%. Sounds near 4.5 kHz take up to about 33 ms longer on each trip, so each echo spreads out more than the one before. Moving Size glides the spacing, and the tail bends a little in pitch. It has no early reflections, and Diffusion is hidden. Pre-delay still works. Modulation lets the echoes drift a little in time. Decay holds for the low sounds; near 4.5 kHz a short decay rings up to about twice as long, and a long one dies sooner: at 60 s, the highs die in about 6 to 13 s. Try this: play short, sharp notes. Raise Mix to hear the twang.
- **Shimmer.** A hall whose tail is partly moved by Interval and fed back, so it glows and climbs (or sinks, with Octave down). Shimmer sets how much. The tail can last about twice the decay. Try this: hold a chord and raise Shimmer slowly.
- **Size.** How large the space is. It scales the lengths in the network and the times of the early reflections together. While you move it, the tail bends a little in pitch, as the lengths glide.
- **Decay.** The time for low sounds to fall by 60 dB, from 0.1 s to 60 s. Long decays hold the tail for a long time, but never forever. In Shimmer the moved tail adds to it, so the tail lasts up to about twice as long, and at the shortest decays up to about half a second.
- **Damping.** How much faster high sounds fade than low ones, as air and soft walls absorb them. At 0 every sound fades at the same rate, which is bright and metallic. In Spring a fixed 8 kHz low-pass is always in the loop, so even at 0 the highs fade sooner; Damping lowers it to 2 kHz at 100%.
- **Diffusion.** How much sharp attacks are smeared before they reach the tail. Lower it to hear separate echoes at the start of a drum hit. In Cloud, Diffusion also smears the tail itself. Spring has no Diffusion.
- **Modulation.** The lines' lengths move slowly, which breaks up ringing tones in the tail. Turn it to 0 for a still tail, which may ring on held notes.
- **Interval and Shimmer.** Shown only in Shimmer mode. Interval is how far each pass moves the tail: an octave up, a fifth up, or an octave down. A new interval fades in over 30 ms. The Shimmer knob is how much of the tail is moved and fed back. At 0% the mode sounds as Hall; higher, the moved tail builds on itself and rings longer.
- **Mix.** 0 is the sound alone, 1 the reverb alone. The mix keeps the loudness even across the knob. On an effects send, set it to 1.

## Example patch

A plucked saw in a large hall. Play a few notes and listen to each one ring on under the next. The example patch [Hall Pluck](../../examples/patches/hall-pluck.ron) plays a longer version on its own.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Plucked Hall"),
    modules: [
        PatchModule(id: 1, kind: "loom.io.midi-note@1"),
        PatchModule(id: 2, kind: "loom.osc.saw@1"),
        PatchModule(id: 3, kind: "loom.mod.envelope@1", params: {"mode": 1, "decay": 0.2}),
        PatchModule(id: 4, kind: "loom.level.amplifier@1", params: {"gain": 0.4}),
        PatchModule(id: 5, kind: "loom.fx.reverb@2", params: {"mode": 1, "decay": 3.5, "pre_delay": 0.03, "mix": 0.35}),
        PatchModule(id: 6, kind: "loom.io.audio-out@1"),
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

For a wash, the example patch [Cloud Wash](../../examples/patches/cloud-wash.ron) plays slow, soft notes on its own through Cloud with Decay at 20 s, so each note is still sounding when the next ones come. For the twang, [Spring Twang](../../examples/patches/spring-twang.ron) plays a short, bright line through Spring at full size, so its echoes come about 80 ms apart. For the glow, [Shimmer Hall](../../examples/patches/shimmer-hall.ron) holds chords from a MIDI keyboard in Shimmer, so the tail climbs in octaves above each chord.

## See also

- [Echoes and reverberation](../learn/echoes-and-reverberation.md)
- [Delay](loom.fx.delay.md), for echoes you can hear one by one
