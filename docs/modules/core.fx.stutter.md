# Stutter

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

A buffer repeat: it loops a slice of the sound while its Repeat gate is high, forwards or backwards, and slows the sound to a halt while its Stop gate is high.

| | |
|---|---|
| ID | `core.fx.stutter` |
| Version | 1 |
| Family | Filters and effects |
| Category | Effect |
| Fills roles | [Effect](core.role.effect.md) |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **In** (`in`) | audio, stereo | 0 | The sound to repeat. |
| **Repeat** (`repeat`) | gate | 0 | Going high starts a slice at that moment; while high, the slice repeats; going low returns to the sound. |
| **Stop** (`stop`) | gate | 0 | Going high slows the sound to a halt over Stop time; going low brings the sound back. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Out** (`out`) | audio, stereo | bipolar | The sound, repeated or slowed, mixed with the dry sound. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Time mode** (`time_mode`) | Seconds or Notes | Seconds | Whether the slice's length is set in seconds or as a note at the tempo. |
| **Length** (`length`) | 0.01 to 2 s, logarithmic | 0.125 s | How long the slice is. |
| **Note length** (`note`) | 4 bars, 4 bars dotted, 4 bars triplet, 2 bars, 2 bars dotted, 2 bars triplet, 1 bar, 1 bar dotted, 1 bar triplet, 1/2, 1/2 dotted, 1/2 triplet, 1/4, 1/4 dotted, 1/4 triplet, 1/8, 1/8 dotted, 1/8 triplet, 1/16, 1/16 dotted, 1/16 triplet, 1/32, 1/32 dotted, or 1/32 triplet | 1/16 | How long the slice is, as a note at the tempo. A slice longer than 4 s is cut to 4 s. |
| **Reverse** (`reverse`) | Off or On | Off | Plays each repeat after the first from its end to its start. |
| **Stop time** (`stop_time`) | 0.05 to 4 s, logarithmic | 1 s | How long the sound takes to slow to a halt. |
| **Mix** (`mix`) | 0 to 1 (shown as 0% to 100%) | 100% | How much of the repeated or slowed sound: at 100% it replaces the dry sound. |
| **Output** (`output`) | 0 to 3.981072 (shown as −∞ to +12.0 dB) | 0.0 dB | The level of the mixed sound. |

## Panel

17 by 11 grid units.

- Slice face, with handles on **Length** (`length`), **Note length** (`note`)
- Two-way box: **Time mode** (`time_mode`)
- Select: **Note length** (`note`)
- Toggle: **Reverse** (`reverse`)
- Knob: **Length** (`length`)
- Knob: **Stop time** (`stop_time`)
- Knob: **Mix** (`mix`)
- Knob: **Output** (`output`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use Stutter to play with a sound live. While its **Repeat** gate is high, it plays a short slice again and again. While its **Stop** gate is high, it slows the sound to a halt, as when a turntable loses power. Hold a pad to start, and let go to come back.

**Try this:** hold Repeat and turn Length down. The loop gets shorter each time it starts, so the stutter speeds up into a buzz.

## Reading the picture

The faint waves at the left are the sound you just heard. The bracket shows how long a slice is, before you press anything: point at the picture and drag the dot to change it. When Repeat goes high, the slice fills in behind a white line. Then the bracket turns white, the slice lights up, and the line goes round it, backwards with Reverse on. The word at the right says what the module does: Listening, Catching, or Repeating.

## Example patch

A saw plays eighth notes. A second clock holds Repeat high for the first quarter of each bar, so each bar starts with a sixteenth-note stutter.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Bar Stutter"),
    modules: [
        PatchModule(id: 1, kind: "core.clock.transport@1"),
        PatchModule(id: 2, kind: "core.clock.clock@2", params: {"note": "1/8"}),
        PatchModule(id: 3, kind: "core.osc.oscillator@1", label: Some("Saw"), params: {"shape": "Saw"}),
        PatchModule(id: 4, kind: "core.mod.envelope@1", params: {"mode": "AD", "attack": 0.005, "decay": 0.15}),
        PatchModule(id: 5, kind: "core.level.amplifier@1", params: {"gain": 0.3}),
        PatchModule(id: 6, kind: "core.clock.clock@2", params: {"note": "1 bar", "width": 0.25}),
        PatchModule(id: 7, kind: "core.fx.stutter@1", params: {"time_mode": "Notes", "note": "1/16"}),
        PatchModule(id: 8, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (2, "trigger"), to: (4, "gate")),
        PatchCable(from: (3, "out"), to: (5, "in")),
        PatchCable(from: (4, "out"), to: (5, "level")),
        PatchCable(from: (5, "out"), to: (7, "in")),
        PatchCable(from: (6, "gate"), to: (7, "repeat")),
        PatchCable(from: (7, "out"), to: (8, "in")),
    ],
)
```

## Why it works this way

- **You hear no change at first.** The slice starts when the gate rises, and it must be recorded before it can repeat. So the first pass is the sound itself.
- **Changes wait for the next pass.** A new Length or Reverse starts at the next seam, so the loop never clicks.
- **The first pass is never backwards.** Reverse turns round each repeat after it.
- **After a stop there is silence** until the gate falls. Then the sound comes back where it is now, not where it stopped.
- **A long note may be cut.** A slice is at most 4 s.

[Stutter and tape stop](../learn/stutter-and-tape-stop.md) explains the ideas, and the [design](../design/buffer-repeat.md) has every rule.

## See also

- [Clock](core.clock.clock.md), to put the repeats on the beat
- [Delay](core.fx.delay.md), for echoes that repeat and fade
