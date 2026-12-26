# Arpeggiator

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Plays the held notes one at a time, in a pattern, at a rate.

| | |
|---|---|
| ID | `core.note.arpeggiator` |
| Version | 1 |
| Family | Notes and pitch |
| Category | Note |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **Pitch** (`pitch`) | pitch | 0 | The pitch of each input voice's note. 0 is middle C. |
| **Gate** (`gate`) | gate | 0 | Each rising edge starts a note on this input voice. Nothing plays without a cable here. |
| **Velocity** (`velocity`) | modulation | 1 | The velocity of each input voice's note, from 0 to 1. |
| **Phase** (`phase`) | phase | bar phase | One cycle plays Division steps, and with no cable Phase mode follows the bar. |
| **Clock** (`clock`) | gate | 0 | Each rising edge plays the next note, in Clock mode while the phase input has no cable. |
| **Reset** (`reset`) | gate | transport reset | A rising edge goes back to the first note of the pattern and starts the random choices again. With no cable, the transport's return to bar 1 resets it. |
| **Level** (`level`) | modulation | 0 | The loudness of each output voice, patched back from its envelope, for Quietest stealing. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Pitch** (`pitch`) | pitch | bipolar | The pitch of this voice's note. 0 is middle C. |
| **Gate** (`gate`) | gate | unipolar | High while this voice holds a note. |
| **Velocity** (`velocity`) | modulation | unipolar | The velocity of this voice's note, from 0 to 1. |
| **Pressure** (`pressure`) | modulation | unipolar | Always 0. The arpeggiator does not send pressure. |
| **Timbre** (`timbre`) | modulation | unipolar | Always 0. The arpeggiator does not send timbre. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Source** (`read`) | Phase or Clock | Phase | Where the step comes from: the phase, or each clock, with a phase cable overriding both. |
| **Division** (`division`) | 1 to 64, whole numbers | 16 | Steps per phase cycle, used in Phase mode or with a phase cable. |
| **Pattern** (`pattern`) | Up, Down, Up and down, As played, or Random | Up | The order the held notes play in. |
| **Octaves** (`octaves`) | 1 to 4, whole numbers | 1 | How many octaves the pattern climbs before it turns. |
| **Gate length** (`gate_length`) | 0.05 to 1 (shown as 5% to 100%) | 50% | How much of each step a note lasts. |
| **Seed** (`seed`) | 1 to 65535, whole numbers | 1 | Picks the random notes. The same seed plays the same way each time. |
| **Voices** (`voices`) | 1 to 16, whole numbers | 1 | Number of simultaneous voices. |
| **Mode** (`mode`) | Oldest, Quietest, Legato, or Retrigger | Legato | How notes steal voices, or how a single voice articulates notes. |

## Panel

18 by 15 grid units.

- Note picture face, with handles on **Gate length** (`gate_length`)
- Select: **Pattern** (`pattern`)
- Number: **Octaves** (`octaves`)
- Select: **Mode** (`mode`)
- Two-way box: **Source** (`read`)
- Number: **Division** (`division`)
- Number: **Voices** (`voices`)
- Number: **Seed** (`seed`)
- Knob: **Gate length** (`gate_length`)
- Light: **Gate** (`gate`): Lit while a note plays.

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Put it between a note source and a synth to turn held chords into running patterns. It reads every voice of the bundle, keeps the keys that are down, and plays them one at a time on its own voice.

- **Pattern** is the order: Up, Down, Up and down (without repeating the top and bottom), As played (the order the keys went down), or Random. **Octaves** repeats the notes that many octaves higher before the pattern turns.
- **Source** picks the step. Phase follows the bar with **Division** steps per bar, so 16 plays sixteenth notes in 4/4. Clock plays one note per clock pulse. A cable in Phase overrides both.
- **For swing,** set **Source** to Clock and patch the Trigger of a [Clock](core.clock.clock.md) into **Clock**, with Note length at one step and Swing turned up. In Phase mode the steps follow the bar and stay even.
- **Gate length** is how much of each step a note lasts. At 100 % each note lasts until the next starts: on one voice in Legato they tie into a slide, and in Retrigger the next note starts after a one-sample gap.
- With nothing in Phase, the arpeggiator plays only while the transport runs: stopping it ends the note, and no step plays until it runs again. This holds in Clock mode too, so an outside clock does not drive it while the transport is stopped. To play from an outside clock with the transport stopped, patch a phase made from that clock into Phase.
- Adding or lifting a key does not restart the pattern; it goes on from where it is. **Reset** goes back to the first note.
- To keep a pattern going after the hands leave the keys, put a [Note Hold](core.note.hold.md) with Latch On before it.

## Example patch

A MIDI keyboard into Note Hold with Latch On, then the arpeggiator playing up and down over two octaves in sixteenth notes.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Latched arpeggio"),
    modules: [
        PatchModule(id: 1, kind: "core.clock.transport@1"),
        PatchModule(id: 2, kind: "core.io.midi-note@1"),
        PatchModule(id: 3, kind: "core.note.hold@1", params: {"latch": "On"}),
        PatchModule(id: 4, kind: "core.note.arpeggiator@1", params: {"pattern": "Up and down", "octaves": 2, "gate_length": 0.4}),
        PatchModule(id: 5, kind: "core.osc.oscillator@1", label: Some("Saw"), params: {"shape": "Saw"}),
        PatchModule(id: 6, kind: "core.mod.envelope@1", params: {"attack": 0.002, "decay": 0.15, "sustain": 0.3, "release": 0.1}),
        PatchModule(id: 7, kind: "core.level.amplifier@1", params: {"gain": 0.25}),
        PatchModule(id: 8, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (2, "pitch"), to: (3, "pitch")),
        PatchCable(from: (2, "gate"), to: (3, "gate")),
        PatchCable(from: (2, "velocity"), to: (3, "velocity")),
        PatchCable(from: (3, "pitch"), to: (4, "pitch")),
        PatchCable(from: (3, "gate"), to: (4, "gate")),
        PatchCable(from: (3, "velocity"), to: (4, "velocity")),
        PatchCable(from: (4, "pitch"), to: (5, "pitch")),
        PatchCable(from: (4, "gate"), to: (6, "gate")),
        PatchCable(from: (5, "out"), to: (7, "in")),
        PatchCable(from: (6, "out"), to: (7, "level")),
        PatchCable(from: (7, "out"), to: (8, "in")),
    ],
)
```

## See also

- [Note effects spec](../design/note-effects.md#arpeggiator-mt-note-01)
- [Note Hold](core.note.hold.md)
- [Chord Sequencer](core.seq.chords.md)
