# Reverb

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Places a sound in a space: a small room, a large hall, a bright, dense plate, a slowly drifting cloud, a bouncing spring, or a hall whose tail climbs in pitch.

| | |
|---|---|
| ID | `core.fx.reverb` |
| Version | 2 |
| Family | Filters and effects |
| Category | Effect |
| Fills roles | [Effect](core.role.effect.md) |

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

20 by 16 grid units.

- Taps face, with handles on **Decay** (`decay`), **Pre-delay** (`pre_delay`)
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

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use the Reverb to place a sound in a space, from a small room to a wash with no end in sight. On an effects send, set Mix to 100%.

Pick a **Mode** first. Your knobs stay where they are, so you can compare two spaces with the same settings:

- **Room:** small, with clear reflections close behind the sound.
- **Hall:** large, with a long, smooth tail.
- **Plate:** bright and dense at once, like a ringing sheet of metal.
- **Cloud:** soft and slow. Attacks swell in, and the tail becomes a wash.
- **Spring:** the bouncing twang of a spring tank in a guitar amplifier.
- **Shimmer:** a hall whose tail climbs or sinks in pitch.

**Try this:** play short drum hits in Room, with Decay at 0.6 s and Mix at 30%. The drums move into a room around you. Then choose Hall and turn Decay up to 3 s.

## Example patch

A plucked saw in a large hall. Play a few notes and listen to each one ring on under the next.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Plucked Hall"),
    modules: [
        PatchModule(id: 1, kind: "core.io.midi-note@1"),
        PatchModule(id: 2, kind: "core.osc.oscillator@1", label: Some("Saw"), params: {"shape": "Saw"}),
        PatchModule(id: 3, kind: "core.mod.envelope@1", params: {"mode": "AD", "decay": 0.2}),
        PatchModule(id: 4, kind: "core.level.amplifier@1", params: {"gain": 0.4}),
        PatchModule(id: 5, kind: "core.fx.reverb@2", params: {"mode": "Hall", "decay": 3.5, "pre_delay": 0.03, "mix": 0.35}),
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

- **Pre-delay keeps a sound clear in a big space.** The ear hears the sound first and the space after it. At 40 ms, the start of each chord stands in front of the hall.
- **High sounds fade first,** as air and soft walls absorb them. That is Damping. At 0% every sound fades at the same rate, which is bright and metallic.
- **The pitch bends while you turn Size.** The echoes inside glide to their new lengths, as on a tape that changes speed.
- **With Modulation at 0, held notes may ring.** A space that stands still favours some tones. A slow movement breaks them up.
- **Some tails last longer than Decay says.** In Shimmer the moved tail is fed back, so it can last twice as long. Cloud and Spring ring a little by themselves, which you hear when Decay is very short.

[Echoes and reverberation](../learn/echoes-and-reverberation.md) explains the ideas and has something to try in each mode. The [design](../design/reverb.md) has every rule.

## See also

- [Delay](core.fx.delay.md), for echoes you can hear one by one
- [Cloud Wash](../../patch-library/patches/cloud-wash.ron), slow notes through Cloud
- [Spring Twang](../../patch-library/patches/spring-twang.ron)
- [Shimmer Hall](../../patch-library/patches/shimmer-hall.ron), for chords from a keyboard
