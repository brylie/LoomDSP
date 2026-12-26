# String Section

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Two to twelve bowed strings that play one part, each a whole instrument with a player of its own. Each player costs as much as the first.

| | |
|---|---|
| ID | `core.acoustic.string-section` |
| Version | 1 |
| Family | Sources |
| Category | Acoustic |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **Pitch** (`pitch`) | pitch | 0 | The note, followed at once, for slides and vibrato. 0 is middle C, and +0.1 is one octave up. |
| **Gate** (`gate`) | gate | 0 | The bow is on the string and moves while the gate is high. A rising edge starts a note. |
| **Velocity** (`velocity`) | modulation | 1 | How much of Speed the bow has, from 0 to 1, followed while the note is held. For Pizzicato, how far the string is pulled, read when the note starts. |
| **Arm** (`arm`) | modulation | 0 | Where the arm is, from -1 to 1, which is the length of the bow. Moving it draws the bow, with no gate needed. An LFO here plays. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Out** (`out`) | audio | bipolar | The sound, one channel for each voice. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Instrument** (`instrument`) | Violin, Viola, Cello, Double bass, Viola da gamba, or Erhu | Viola | Which one plays: its body, the length of its bow, and how long its string rings. A new one plays at once, and moves no other control. |
| **Technique** (`technique`) | Détaché, Legato, Martelé, Staccato, Spiccato, Tremolo, Harmonic, High harmonic, or Pizzicato | Détaché | What the bow or the hand does with the next note. Détaché is a new stroke for each, and Legato one long one. Martelé is a short, hard one, Staccato is short and stopped, and Spiccato bounces. Tremolo trembles. Harmonic is an octave up, and High harmonic two, thin and soft. Pizzicato is plucked. |
| **Speed** (`speed`) | -0.6 to 0.6 m/s | 0.2 m/s | How fast the bow moves. Below 0 it moves the other way, and at 0 it is still and silent. Not used when plucked. |
| **Weight** (`weight`) | 0.08 to 1.5 (shown as 8% to 150%) | 40% | How hard the bow presses, as a share of what the string bears. Above 60% the note goes flat, and past 100% it growls. Not used when plucked. |
| **Position** (`position`) | 0.04 to 0.25 (shown as 4% to 25%) | 10% | Where the bow is, as a share of the string from the bridge. Nearer the bridge is brighter. |
| **Bow length** (`bow_length`) | Endless or Turns | Endless | Turns: the bow goes the other way when it reaches its end. Endless: it has no end. Not used when plucked. |
| **Body** (`body`) | 0 to 1 (shown as 0% to 100%) | 80% | From the string alone to the body alone. |
| **Mute** (`mute`) | 0 to 1 (shown as 0% to 100%) | 0% | A weight on the bridge, which makes the sound darker and softer. |
| **Hair** (`hair`) | 0 to 1 (shown as 0% to 100%) | 40% | How rough the hair of the bow is, which is its noise. Not used when plucked. |
| **Players** (`players`) | 2, 3, 4, 6, 8, or 12 | 8 | How many play. Each one is a whole instrument, so twelve cost six times as much as two. |
| **Difference** (`difference`) | 0 to 1 (shown as 0% to 100%) | 50% | How much the players differ in tuning, time, bow, and body. |
| **Vibrato** (`vibrato`) | 0 to 50 cents | 12 cents | How far each player's hand rocks, at a speed of their own. |
| **Wander** (`wander`) | 0 to 1 (shown as 0% to 100%) | 100% | How far each player's bow and pitch drift, slowly, inside a held note. At 0 they hold still. |
| **Lean** (`lean`) | 0 to 1 (shown as 0% to 100%) | 100% | How softly a slow Legato note begins: the bow starts slower and lighter, and the players come in further apart. A note soon after the last does not lean. Tip: each voice hears only its own notes, so for quick runs over several voices assign Velocity to Lean with a negative depth: a hard key then starts at once. |
| **Seed** (`seed`) | 1 to 65535, whole numbers | 1 | Picks the hands and the hair of the players. The same seed gives the same players. New ones start with the next note, or the arm's next stroke. |
| **Octave** (`octave`) | -4 to 4 oct, whole numbers | 0 oct | Shifts the pitch in octaves. |

## Panel

22 by 16 grid units.

- Body face, with handles on **Position** (`position`)
- Select: **Instrument** (`instrument`)
- Select: **Technique** (`technique`)
- Two-way box: **Bow length** (`bow_length`)
- Knob: **Speed** (`speed`)
- Knob: **Weight** (`weight`)
- Knob: **Position** (`position`)
- Knob: **Hair** (`hair`)
- Knob: **Body** (`body`)
- Knob: **Mute** (`mute`)
- Select: **Players** (`players`)
- Knob: **Difference** (`difference`)
- Knob: **Vibrato** (`vibrato`)
- Knob: **Wander** (`wander`)
- Knob: **Lean** (`lean`)
- Number: **Seed** (`seed`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use String Section for a part that two to twelve bowed strings play together. Cable a keyboard's **Pitch**, **Gate**, and **Velocity**, and it plays. Or leave Gate empty and cable a slow [LFO](core.mod.lfo.md) into **Arm**, which then draws the bows there and back.

Pick a **Technique** first:

- **Détaché, Legato, and Tremolo** sound for as long as you hold the note.
- **Martelé, Staccato, and Spiccato** are short. Each stroke is played to its end, however short the key is down.
- **Harmonic and High harmonic** sound one and two octaves up, and softer.
- **Pizzicato** is plucked, so Speed, Weight, Hair, and Bow length do nothing. Position still changes the tone.

The face shows all six instruments' strings, one above another, with their names at the left: the higher the instrument, the higher its row. The one in use is drawn whole in a taller row, with one bow for each player. The bows all move as the first player's does, though in the sound each has a bow of its own.

**Octave**, in the inspector, moves the note by whole octaves, as a cello line one octave under a violin's. The bow plays notes from 30 Hz to 4,410 Hz, and a note Octave pushes past either end plays that end.

**Try this:** set Difference, Vibrato, and Wander to 0, and hold a note. The players sound like one. Turn Difference up to 50%, and one player becomes many.

## Example patch

Eight violas hold a note. A square LFO is the gate.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Eight Violas"),
    modules: [
        PatchModule(id: 1, kind: "core.mod.lfo@1", params: {"rate": 0.1, "shape": "Square"}),
        PatchModule(id: 2, kind: "core.acoustic.string-section@1"),
        PatchModule(id: 3, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "out"), to: (2, "gate")),
        PatchCable(from: (2, "out"), to: (3, "in")),
    ],
)
```

## Why it works this way

- **More players need more of the computer.** Nothing is recorded or copied. The module calculates how the hair of each bow sticks to its string and lets it slip, so eight players cost four times as much as two. If the engine is too busy, use fewer.
- **One Weight fits every string.** It is a share of what the string bears at this speed and place. From about 10% to 60% the note holds. Above that it goes flat, and past 100% it growls.
- **You hear no bow turn.** The players of a real section turn their bows at different moments, so Bow length starts at Endless. At Turns, each turn is a short dip.
- **It is a little softer than one player.** There must be room for twelve players who move as one. They come together and drift apart by chance, so some notes are louder than others.
- **Technique and Seed wait for the next note.** The other controls act at once, Instrument too.
- **The Erhu and the Viola da gamba are not true copies.** Their bodies are our own numbers. For the other four, published measurements say where the body's main tones are.

[How a bow sticks and slips](../learn/how-a-bow-sticks-and-slips.md) explains the ideas, and the [design](../design/bowed-string.md) has every rule.

## See also

- [Plucked String](core.acoustic.plucked-string.md)
- [LFO](core.mod.lfo.md), to move the arm
