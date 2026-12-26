# Envelope

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

A level from 0 to 1 that a gate starts: ADSR and AR follow the gate and AD runs once, so a trigger also starts it, with an optional delay, hold, and loop.

| | |
|---|---|
| ID | `core.mod.envelope` |
| Version | 1 |
| Family | Modulation |
| Category | Modulation source |
| Fills roles | [Envelope](core.role.envelope.md) |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **Gate** (`gate`) | gate | 0 | Going high starts the envelope; in ADSR and AR, going low releases it. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Out** (`out`) | modulation | unipolar | The envelope level, from 0 to 1. |
| **End** (`end`) | gate | unipolar | One short pulse when the envelope reaches 0 at the end of its release, or its decay in AD. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Attack** (`attack`) | 0.0005 to 10 s, logarithmic | 0.01 s | Time to rise to 1 after the gate goes high. |
| **Decay** (`decay`) | 0.0005 to 10 s, logarithmic | 0.2 s | Time to fall from 1 to the sustain level, or to 0 in AD mode. |
| **Sustain** (`sustain`) | 0 to 1 | 0.7 | The level the decay falls to and holds while the gate stays high, in ADSR. |
| **Release** (`release`) | 0.0005 to 10 s, logarithmic | 0.3 s | Time to fall to 0 after the gate goes low, in ADSR and AR. |
| **Mode** (`mode`) | ADSR, AD, or AR | ADSR | ADSR follows the gate; AD rises and falls once; AR rises while the gate is held and falls when it is released. |
| **Curve** (`curve`) | -1 to 1 | 0.5 | Bends every stage. 0 is straight, above 0 starts fast with a slow tail, below 0 starts slow. |
| **Delay** (`delay`) | 0 to 5 s. Control ranges 0 to 0.1, 0 to 1, 0 to 5 (default 0 to 1) | 0 s | Time to wait after the gate goes high before the attack starts. |
| **Hold** (`hold`) | 0 to 5 s. Control ranges 0 to 0.1, 0 to 1, 0 to 5 (default 0 to 1) | 0 s | Time to stay at the top after the attack, before the decay. |
| **Loop** (`loop`) | Off or On | Off | In ADSR and AD, while the gate is held, the envelope repeats its attack, hold, and decay; turned on during the sustain, it starts with the next note. |

## Panel

21 by 12 grid units.

- Select: **Mode** (`mode`)
- Contour face, with handles on **Delay** (`delay`), **Attack** (`attack`), **Hold** (`hold`), **Decay** (`decay`), **Sustain** (`sustain`), **Release** (`release`)
- Toggle: **Loop** (`loop`)
- Number: **Delay** (`delay`)
- Number: **Attack** (`attack`)
- Number: **Hold** (`hold`)
- Number: **Decay** (`decay`)
- Number: **Sustain** (`sustain`)
- Number: **Release** (`release`)
- Number: **Curve** (`curve`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use Envelope to shape a sound over time: its volume, its brightness, or anything else that takes a cable. A gate starts it. Pick a **Mode** first:

- **ADSR:** rises, falls to a level, holds it while the gate is held, and then fades. For keys.
- **AD:** rises and falls once, whatever the gate does next. For plucks and drums, from any trigger.
- **AR:** rises, stays at the top while the gate is held, and falls. Like an organ key.

**Try this:** play the example patch and turn Sustain down to 0. The held note becomes a pluck. Then turn Attack up to 1 s, and the pluck becomes a swell.

## Example patch

An envelope shapes the volume of a sine, played from a keyboard.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Envelope"),
    modules: [
        PatchModule(id: 1, kind: "core.io.midi-note@1"),
        PatchModule(id: 2, kind: "core.osc.oscillator@1", label: Some("Sine")),
        PatchModule(id: 3, kind: "core.mod.envelope@1", params: {"attack": 0.02, "decay": 0.3, "sustain": 0.5, "release": 0.4, "curve": 0.5}),
        PatchModule(id: 4, kind: "core.level.amplifier@1"),
        PatchModule(id: 5, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "pitch"), to: (2, "pitch")),
        PatchCable(from: (1, "gate"), to: (3, "gate")),
        PatchCable(from: (2, "out"), to: (4, "in")),
        PatchCable(from: (3, "out"), to: (4, "level")),
        PatchCable(from: (4, "out"), to: (5, "in")),
    ],
)
```

## Why it works this way

- **Curve changes how a fade feels.** Above 0 a stage moves fast at first and has a slow tail, as a plucked string does. At 0 it is a straight line. Below 0 it starts slowly, for a swell.
- **A new note does not jump back to silence.** The attack starts from the level where the last note is, so it never clicks.
- **Delay and Hold are 0, and then take no time.** Use Delay to bring in a second layer after the first. Use Hold to keep a hit at full level before it falls. The inspector gives each knob a shorter or a longer range.
- **Loop makes a wobble that starts with each note.** The envelope repeats while the gate is held. If you turn it on during a held note, it waits for the next one.
- **End says when the envelope is finished.** Patch it into the Gate of another Envelope to play one after the other, or into a sequencer to step it. A new note before the end cancels it.

[Envelopes](../learn/envelopes.md) explains the ideas, and the [design](../design/envelope.md) has every rule.

## See also

- [Amplifier](core.level.amplifier.md), which an envelope opens and closes
- [Triggers and gates](../learn/triggers-and-gates.md)
- [Add](core.math.add.md), to make an AD envelope repeat by itself: add End to a trigger, and patch the sum into Gate
