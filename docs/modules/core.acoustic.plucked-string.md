# Plucked String

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

A plucked string and the body it is tied to, calculated as you play: guitars, harp, lute, koto, and kora.

| | |
|---|---|
| ID | `core.acoustic.plucked-string` |
| Version | 1 |
| Family | Sources |
| Category | Acoustic |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **Pitch** (`pitch`) | pitch | 0 | The note, followed while the string rings, so it bends. 0 is middle C, and +0.1 is one octave up. |
| **Gate** (`gate`) | gate | 0 | A rising edge plucks. With Let ring off, the string stops when the gate ends. |
| **Velocity** (`velocity`) | modulation | 1 | How far the string is pulled, from 0 to 1, read when it is plucked. Farther is louder and brighter. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Out** (`out`) | audio | bipolar | The sound, one channel for each voice. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Instrument** (`instrument`) | Nylon guitar, Steel guitar, Harp, Lute, Koto, or Kora | Nylon guitar | Which string and body play. A new one plays from the next pluck, and moves no other control. |
| **Technique** (`technique`) | Normal, Harmonic, or Snap | Normal | How the next pluck plays. Harmonic touches the middle of the string, and sounds an octave up. Snap lets go at the string's fastest. |
| **Hardness** (`hardness`) | 0 to 1 (shown as 0% to 100%) | 50% | What plucks next, from the flesh of a finger to a hard pick. 50% is the instrument's usual one. |
| **Position** (`position`) | 0 to 1 (shown as 0% to 100%) | 50% | Where the next pluck is: 0% at the bridge, and 100% in the middle of the string. 50% is the instrument's usual place. |
| **Ring** (`ring`) | 0.1 to 3, logarithmic | 1 | How long it rings: 1 is as the real instrument does, and 2 is twice as long. |
| **Damp** (`damp`) | 0 to 1 (shown as 0% to 100%) | 0% | The hand on the strings. More of it takes the high partials first. |
| **Body** (`body`) | 0 to 1 (shown as 0% to 100%) | 75% | From the string alone to the body alone, for the next pluck. |
| **Let ring** (`let_ring`) | Off or On | On | On: a note rings out. Off: the string stops when the gate ends. |
| **Octave** (`octave`) | -4 to 4 oct, whole numbers | 0 oct | Shifts the pitch in octaves. |

## Panel

16 by 12 grid units.

- Body face, with handles on **Position** (`position`)
- Select: **Instrument** (`instrument`)
- Select: **Technique** (`technique`)
- Toggle: **Let ring** (`let_ring`)
- Knob: **Hardness** (`hardness`)
- Knob: **Position** (`position`)
- Knob: **Ring** (`ring`)
- Knob: **Damp** (`damp`)
- Knob: **Body** (`body`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## How it plays

Cable a keyboard's **Pitch**, **Gate**, and **Velocity**, and it plays. **Instrument** picks the strings and the body. **Hardness** and **Position** start from what is usual for that instrument: 50% is its usual pluck in its usual place, so a new Instrument moves no knob.

Nothing is recorded. Two waves run along the string, from the bridge to the nut and back, and lose a little at each turn. The high partials lose the most, so a note starts bright and grows round. A real body answers the string. Here its answer goes into the pluck, before the string, which gives the same sound for much less work.

The face shows the string from the bridge, on the left, to the nut. The dot is the place where it is plucked, and it drags. The ring round it is how hard the pluck is: wide and faint for a soft one, small and bright for a hard one. The string bends at the dot as deep as it sounds, and is straight at rest. The body behind the string is fuller the more of the sound comes from it, which is **Body**.

## Playing techniques

- **A hand that moves:** assign a slow LFO to **Position**. Near the bridge the sound is thin, and near the middle of the string it is round.
- **A bend:** the string follows **Pitch** while it rings, so a pitch wheel or a slow slew bends it. On the koto this is the hand that presses the string behind its bridge.
- **A harmonic:** Technique **Harmonic** touches the middle of the string as it is plucked, and the note sounds an octave up.
- **A snap:** Technique **Snap** lets the string go at its fastest.
- **A muted hand:** turn **Damp** up, or assign an envelope to it. It takes the high partials first.
- **Short notes:** turn **Let ring** off, and a note stops when its gate ends.
- **Chords:** one voice is one string, so a new note on the same voice stops the last one. Strings that ring together need more voices.

**Instrument**, **Technique**, **Hardness**, **Position**, and **Body** act at the next pluck. **Pitch**, **Ring**, **Damp**, and **Let ring** act on a note that already rings.

The lowest note is the low B of a bass with five strings, 31 Hz, and the highest is 4,699 Hz, a little above the top of a piano. A pitch outside them plays the nearest of the two. **Octave**, in the inspector, moves the note by whole octaves, and a note it pushes past either end plays that end.

"Rings", on the face, is the time of the note with **Ring** and **Damp** counted in. Every control shows for every instrument.

## Where the numbers come from

The nylon guitar's strings and the harp's are from published measurements. No measured kora was found, so **the strings and the body of the kora are our own numbers**, not those of a real one. The koto has two measured modes of its body, and its tension and losses are our own. The lute's strings are gut of a usual size, and its body is our own. The names koto and kora are those of living traditions, and this module gives only one string plucked at a time, not their tunings or their ways of playing.

## Example patch

A nylon guitar plays a Melody Chain melody, and a slow LFO moves the plucking hand from the bridge to the middle of the string.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Moving Hand"),
    modules: [
        PatchModule(id: 1, kind: "core.clock.transport@1"),
        PatchModule(id: 2, kind: "core.seq.melody-chain@1"),
        PatchModule(id: 3, kind: "core.mod.lfo@1", params: {"rate": 0.1}),
        PatchModule(id: 4, kind: "core.acoustic.plucked-string@1"),
        PatchModule(id: 5, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (2, "pitch"), to: (4, "pitch")),
        PatchCable(from: (2, "gate"), to: (4, "gate")),
        PatchCable(from: (4, "out"), to: (5, "in")),
    ],
    modulation: [
        PatchModulation(source: (3, "out"), target: (4, "position"), depth: 0.5),
    ],
)
```

## See also

- [Plucked strings](../learn/plucked-strings.md): how a loop becomes a string, and why its body can come first.
- [Bars](core.acoustic.bars.md)
- [Bells](core.acoustic.bells.md)
- [Resonant Body](core.acoustic.resonant-body.md)
- [LFO](core.mod.lfo.md)
