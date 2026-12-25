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

Use Envelope to shape volume, filter cutoff, or modulation depth over time. In ADSR mode it starts when a gate goes high, holds the sustain level, and releases when the gate goes low. In AD mode it rises and falls once, so a one-sample trigger from a clock or sequencer plays a whole pluck. In AR mode it rises while the gate is held, stays at 1, and falls when the gate goes low, like an organ key.

Delay waits after the gate goes high before the attack starts, so a second layer can swell in after the first. Hold stays at 1 for a time after the attack, so a hit punches before it falls. Both are 0 by default, and at 0 they take no time at all. Turn Loop on and the envelope repeats its attack, hold, and decay while the gate is held: a shaped LFO that starts with each note. Loop shows only in ADSR and AD, since AR has no decay to loop from, and turned on during the sustain it waits for the next note. Delay's and Hold's knobs each have three ranges, 0 to 0.1, 0 to 1, and 0 to 5 seconds, which you choose in the inspector. See [Envelopes](../learn/envelopes.md) for why.

**End** gives one short pulse when the envelope has finished: at the end of the release, or of the decay in AD. Patch it into another Envelope's Gate to play one after the other, or into a sequencer to step it. With Loop on, it also fires after each pass that falls to 0. A new gate before the level reaches 0 cancels it. To make an AD envelope repeat by itself, add End and a trigger together with [Add](core.math.add.md), patch the sum into Gate, and send the trigger once.

Curve bends every stage. At 0 the stages are straight lines. Turn it up for a fast start and a slow tail, like a plucked string or a classic analogue envelope. Turn it down for slow swells. A new gate in the middle of a stage starts the attack again from the current level, so it never clicks.

## Example patch

Applies an amplitude envelope to a sine oscillator driven by MIDI notes.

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

## See also

- [Triggers and gates](../learn/triggers-and-gates.md)
- [Sine patch](../../patch-library/patches/sine.ron)
