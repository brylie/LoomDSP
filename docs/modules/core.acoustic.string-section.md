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

22 by 15 grid units.

- Body face, with handles on **Position** (`position`)
- Select: **Instrument** (`instrument`)
- Select: **Technique** (`technique`)
- Select: **Bow length** (`bow_length`)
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

## How it plays

Cable a keyboard's **Pitch**, **Gate**, and **Velocity**, and it plays. While a key is down, the bows are on the strings and move. **Velocity** and **Speed** together say how fast. **Players** says how many play the part.

Or play it with no gate at all. Cable a slow [LFO](core.mod.lfo.md) into **Arm**. It is the arm that draws the bows, there and back. The note is loudest where the arm is fastest, and silent for a moment where it turns.

Nothing is recorded. The hair of each bow sticks to its string, pulls it aside, and lets it slip, once in every swing. The module calculates the waves that this sends along the string, and then the body that they shake.

Each player is a whole instrument, with a string, a bow, and a body. Nothing is copied or blurred. So eight players cost eight times as much as one, and a chord of four notes with eight players is 32 instruments. If the engine is too busy, use fewer players. 64 players take about a sixth of the time there is on the computer we measure on.

A section leaves room for twelve players who move as one, so it is softer than you may expect. Players come together and drift apart by chance, so some notes are louder than others, by up to 7 dB on the violins and violas.

**Difference** is how much the players are apart: in tuning, in when they start, in how they bow, and in their instruments. At 0%, with **Vibrato** and **Wander** at 0 too, they are alike, as one player would be. **Vibrato** is how far each hand rocks, each at a speed of its own.

The face shows one bow for each player. They all move as the first player's does, though in the sound each has a bow of its own.

## Weight, speed, and place

A real bow needs the right weight. Too little and the note does not hold; too much and it growls. Here **Weight** is a share of what the string bears at this speed and place, so one setting fits every string and stroke. From about 10% to 60% the note holds, and stays in tune. Above 60% it goes flat and grows rough. Past 100% the string growls, and the face says so. You still hear the note in the growl.

Near the bridge the sound is bright, and far from it soft and dark.

A bow has no end while **Bow length** is at Endless, and goes on the same way from note to note. At Turns it has the length of a real one, and goes the other way when it reaches its end. You hear the turn as a short dip.

## Techniques

A note takes its **Technique** when it starts, and keeps it.

These are the names in scores. Most of them differ in how the note starts and how it ends.

Bowed, for as long as you hold the note:

- **Détaché** ("separate"): each note has a new stroke. With **Bow length** at Turns it goes the other way from the last.
- **Legato** ("tied"): the bow goes on as it was, so the notes run into each other.
- **Tremolo** ("trembling"): very fast strokes, there and back, with a light bow. Each player trembles at their own pace.

Bowed, and short however long you hold it:

- **Martelé** ("hammered"): the bow bites the string, then lets go. Near to what a score marks "marcato".
- **Staccato** ("detached"): a short stroke, and the bow stays on the string. It slows down and comes to rest there, so the note fades in a fifth of a second. On a low string the stroke is a little longer, so the note can speak.
- **Spiccato** ("distinct"): the bow bounces. It drops on the string and leaves it again, so the string rings a little.

With a finger that touches the string lightly, so that only a part of it sounds:

- **Harmonic:** an octave up, clear and round.
- **High harmonic:** two octaves up, thin and soft. Hold it long for a still, tense line. It goes up to the C two octaves above middle C. From higher notes it always sounds the same 4,410 Hz, the highest pitch there is.

With no bow:

- **Pizzicato** ("plucked"): a finger plucks the string. It is short, because the soft finger that stops the string takes the sound away. **Velocity** is how far it is pulled. **Speed**, **Weight**, **Hair**, and **Bow length** do nothing. **Position** still makes it brighter or rounder, and the finger is always nearer the middle than the bow would be.

Martelé, Staccato, and Spiccato strokes are played to their end, however short the key is down.

**Technique** waits for the next note, and **Seed** for the next note or the arm's next stroke. The other controls of the bow and the body act at once, **Instrument** too.

The bow plays notes from 30 Hz to 4,410 Hz. A pitch outside them plays the nearest of the two. **Octave**, in the inspector, moves the note by whole octaves, as a cello line one octave under a violin's, and a note it pushes past either end plays that end. In the highest notes of the violin, viola, and erhu, the tone changes a little with the sample rate.

## Playing ideas

- **A section that grows:** assign a slow LFO to **Players**. Whoever joins or leaves fades, so there is no click.
- **From one to many:** move **Difference** from 0% to 50%.
- **A soft bed:** **Technique** at Tremolo, **Position** far from the bridge, and some **Mute**.
- **A high, still veil:** **Technique** at High harmonic, with long notes. All players sound two octaves up, and softly.
- **New players for each note:** cable the gate into **Trigger** of a [Random](core.mod.random.md) too, and assign the random value to **Seed**. New players take their seats with each note, and stay until the next one.
- **Two sections:** use two of them with a different **Seed**, and pan them apart.
- **One arm for all:** an LFO into **Arm** draws every bow together.

## Where the numbers come from

The method is from published work on how a bow drives a string. For the violin, viola, cello, and double bass, published measurements say where the body's main tones are. How strong and how wide those tones are, the lengths of the bows, how long the strings ring, and how far the players are apart are our own numbers. The whole bodies of the **Erhu** and the **Viola da gamba** are our own numbers too. They are not a true copy of either instrument.

## Example patch

Eight violas hold a note. Their bows have no end, as a section's do unless **Bow length** says Turns, so no turn is heard. A square LFO is the gate.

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

## See also

- [How a bow sticks and slips](../learn/how-a-bow-sticks-and-slips.md): what each player's bow does.
- [Plucked String](core.acoustic.plucked-string.md)
- [LFO](core.mod.lfo.md)
