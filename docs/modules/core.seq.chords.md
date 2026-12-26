# Chord Sequencer

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Plays a row of chords from its own lane, as notes on several voices, and moves each note to a near note of the next chord.

| | |
|---|---|
| ID | `core.seq.chords` |
| Version | 1 |
| Family | Time and rhythm |
| Category | Sequencer |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **Phase** (`phase`) | phase | bar phase | One cycle plays Division steps, and with no cable Phase mode follows the bar. |
| **Clock** (`clock`) | gate | 0 | Each rising edge moves one step, in Clock mode while the phase input has no cable. |
| **Reset** (`reset`) | gate | transport reset | A rising edge goes back to the first step, and in Clock mode the lane then waits for the next clock. With no cable, the transport's return to bar 1 resets it. |
| **Select** (`select`) | modulation | 0 | 0 to 1 picks a step from the first to the last, in Select mode while the phase input has no cable. |
| **Gate** (`gate`) | gate | play gate | A rise strikes the chord of the step and a fall releases it, so send a new gate to strike it again, and with no cable it follows play. |
| **Velocity** (`velocity`) | modulation | 1 | The velocity of each new note, read when it starts. |
| **Level** (`level`) | modulation | 0 | How loud each voice is, which Quietest mode uses to steal the quietest voice first. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Pitch** (`pitch`) | pitch | bipolar | The pitch of this voice's note. 0 is middle C. |
| **Gate** (`gate`) | gate | unipolar | High while this voice holds a note. |
| **Velocity** (`velocity`) | modulation | unipolar | The velocity of this voice's note, from 0 to 1. |
| **Pressure** (`pressure`) | modulation | unipolar | Always 0. Chord Sequencer does not send pressure. |
| **Timbre** (`timbre`) | modulation | unipolar | Always 0. Chord Sequencer does not send timbre. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Source** (`read`) | Phase, Clock, or Select | Phase | Where the step comes from: the phase, each clock, or the Select input, with a phase cable overriding all three. |
| **Division** (`division`) | 1 to 64, whole numbers | 1 | Steps per phase cycle, used in Phase mode or with a phase cable. |
| **Steps** (`steps`) | 1 to 64, whole numbers | 4 | How many steps the lane plays. |
| **Octave** (`octave`) | -4 to 4 oct, whole numbers | 0 oct | Moves every chord up or down by this many octaves. |
| **Invert** (`inversion`) | 0 to 3, whole numbers | 0 | Moves the lowest notes up an octave, for every chord on Auto. With Voice leading on, only the first chord: the others follow it. |
| **Spread** (`spread`) | 0 to 3, whole numbers | 0 | How far the notes open up over the octaves, for steps with no spread of their own. |
| **Voice leading** (`voice_leading`) | Off or On | On | On: each chord after the first takes the inversion and octave that move its notes least from the chord before it in the lane. |
| **Voices** (`voices`) | 1 to 16, whole numbers | 8 | With fewer voices than notes, the oldest note is stolen first, often the 7th. |
| **Mode** (`mode`) | Oldest, Quietest, Legato, or Retrigger | Oldest | How notes steal voices, or how a single voice articulates notes. |
| **Scale** (`scale`) | Patch or Own | Patch | Patch: scale steps and scale chords follow the patch's scale; Own: this module's own scale. |
| **Scale root** (`root`) | 0 to 63, whole numbers | 0 | The note the own scale starts on, where Scale step 1 sits. |

## Panel

18 by 18 grid units.

- Step grid: **Chords** (`chords`), lanes Chords
- Root list: the root of the chord in the current cell of the step grid on **Chords** (`chords`)
- Shape list: the shape of the chord in the current cell of the step grid on **Chords** (`chords`)
- Inversion list: the inversion of the chord in the current cell of the step grid on **Chords** (`chords`)
- Light: **Gate** (`gate`): Lit while a note is held.
- Select: **Source** (`read`)
- Number: **Division** (`division`)
- Number: **Steps** (`steps`)
- Number: **Voices** (`voices`)
- Number: **Octave** (`octave`)
- Number: **Invert** (`inversion`)
- Toggle: **Voice leading** (`voice_leading`)
- Select: **Mode** (`mode`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Put it in front of a synth in place of MIDI Note, and it plays a row of chords on its own voices. For one chord built on a pitch, from a keyboard or a sequencer, use Chord. It is a source: each step it works out the chord's notes, and sends note-offs only for the notes that left and note-ons only for the notes that arrived. A note two chords share keeps its voice, and its envelope does not start again.

- **The lane** holds one entry per step: a chord, or a Rest. An empty step goes on with the entry before it, so four chords in eight steps need only four entries. A Rest plays nothing until the next chord. The step grid shows the chords, 8 steps at a time, and scrolls through the 64 steps. A Chord Sequencer you add starts with C major in its first step, so it sounds at once. A row with no chords is silent.
- **Adding a chord.** Click the "+" after the last cell. The row gets one step longer, up to 64, and the new step holds a copy of the last chord. The keys go to Root, so your next choice changes the new chord. One undo takes the step and its chord back.
- **Taking a chord out.** Right-click its cell, or press the menu key on it, and choose Remove step. The later chords move up. Delete keeps the step and clears only its chord.
- **Writing chords.** Click a cell, or move to it with the arrow keys, then pick its Root, Shape, and Inversion in the three lists below the grid. Root comes first, and Shape and Inversion open once a root is picked. Root also offers Continue, which clears the cell as Delete does, and Rest. Delete clears a cell; a double-click does nothing. Each pick is one undo step.
- **A chord** is a root and a shape. The root is a note name (C, F#, Bb) or a step of the scale. A name stays where it is when the scale changes; a scale step follows the scale from the next step it plays.
- **Source**: Phase follows the bar when nothing is in the **Phase** input, and **Division** sets the steps per bar. Clock moves one step per clock. Select plays the step the **Select** input points at. A cable in **Phase** drives the lane in every mode.
- **Gate**: with no cable, it follows play, so stopping the transport releases the chord. With a cable, a rise strikes the chord of the step and a fall releases it.
- **Voice leading**, on for a new module, picks each chord's inversion so its notes move as little as they can from the chord before it in the lane. Notes two chords share stay, and the others move by small steps, so chords written by name connect smoothly with no inversions worked out by hand. The first chord of the lane keeps its own inversion, and every chord stays within half an octave of it, so a long row does not drift up or down. A step with its own inversion keeps it. Turn Voice leading off to play every chord as written.
- **Invert** and **Spread** voice every step that has no voicing of its own; with Voice leading on, Invert reaches only the first chord. Invert moves the lowest notes up an octave; Spread, in the inspector, opens the chord over more octaves. **Octave** moves every chord.
- **Voices** defaults to 8. With fewer voices than notes, a note is stolen by **Mode**. A stolen note stays silent until the next gate, or until it leaves the chord and comes back.

## Example patch

A progression of C, A minor, F, and G7, one chord a bar, into a saw synth. The chords are written in root position, and Voice leading inverts them to keep the notes each shares with the one before. [Chord sequencer](../../patch-library/patches/chord-sequencer.ron) plays the same progression into the 8-voice synth of the polysynth example.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Four chords"),
    modules: [
        PatchModule(id: 1, kind: "core.clock.transport@1"),
        PatchModule(id: 2, kind: "core.seq.chords@1", params: {"steps": 8, "division": 2}, data: {
            "chords": Pattern(lanes: [Chords(chords: {
                0: Chord(root: Name("C"), shape: "major"),
                2: Chord(root: Name("A"), shape: "minor"),
                4: Chord(root: Name("F"), shape: "major"),
                6: Chord(root: Name("G"), shape: "7"),
            })]),
        }),
        PatchModule(id: 3, kind: "core.osc.oscillator@1", label: Some("Saw"), params: {"shape": "Saw"}),
        PatchModule(id: 4, kind: "core.filter.multimode@2", params: {"cutoff": 1200, "resonance": 0.0765223}),
        PatchModule(id: 5, kind: "core.mod.envelope@1", params: {"attack": 0.05, "decay": 0.4, "sustain": 0.7, "release": 0.6}),
        PatchModule(id: 6, kind: "core.level.amplifier@1", params: {"gain": 0.2}),
        PatchModule(id: 7, kind: "core.voice.merge@1"),
        PatchModule(id: 8, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (2, "pitch"), to: (3, "pitch")),
        PatchCable(from: (3, "out"), to: (4, "in")),
        PatchCable(from: (2, "gate"), to: (5, "gate")),
        PatchCable(from: (4, "low_pass"), to: (6, "in")),
        PatchCable(from: (5, "out"), to: (6, "level")),
        PatchCable(from: (6, "out"), to: (7, "in")),
        PatchCable(from: (7, "out"), to: (8, "in")),
    ],
)
```

## See also

- [Chord Sequencer spec](../design/p2-modules.md#chord-sequencer-mt-seq-07)
- [Chords and voicings](../learn/chords-and-voicings.md)
- [Chord changes, three ways](../learn/chord-changes-three-ways.md)
- [Voice Assigner](core.voice.assign.md)
- [Scale and Tuning](core.pitch.scale.md)
