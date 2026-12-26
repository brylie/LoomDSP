# Bowed String

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

A bowed string and the body it is tied to, calculated as you play: violin, viola, cello, double bass, viola da gamba, and erhu. A moving arm plays it.

| | |
|---|---|
| ID | `core.acoustic.bowed-string` |
| Version | 1 |
| Family | Sources |
| Category | Acoustic |
| Held back | Yes: only patches that already use it have it |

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
| **Bow** (`bow`) | modulation | unipolar | Where on the bow the string is, from 0 at its start to 1 at its end. It goes up with one stroke and down with the next. An Endless bow goes up, or down when Speed is below 0 or the arm moves back, and goes on from the other end. |
| **Turn** (`turn`) | gate | unipolar | A trigger each time the bow begins to go the other way. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Instrument** (`instrument`) | Violin, Viola, Cello, Double bass, Viola da gamba, or Erhu | Viola | Which one plays: its body, the length of its bow, and how long its string rings. A new one plays at once, and moves no other control. |
| **Technique** (`technique`) | Détaché, Legato, Martelé, Staccato, Spiccato, Tremolo, Harmonic, High harmonic, or Pizzicato | Détaché | What the bow or the hand does with the next note. Détaché is a new stroke for each, and Legato one long one. Martelé is a short, hard one, Staccato is short and stopped, and Spiccato bounces. Tremolo trembles. Harmonic is an octave up, and High harmonic two, thin and soft. Pizzicato is plucked. |
| **Speed** (`speed`) | -0.6 to 0.6 m/s | 0.2 m/s | How fast the bow moves. Below 0 it moves the other way, and at 0 it is still and silent. Not used when plucked. |
| **Weight** (`weight`) | 0.08 to 1.5 (shown as 8% to 150%) | 40% | How hard the bow presses, as a share of what the string bears. Above 60% the note goes flat, and past 100% it growls. Not used when plucked. |
| **Position** (`position`) | 0.04 to 0.25 (shown as 4% to 25%) | 10% | Where the bow is, as a share of the string from the bridge. Nearer the bridge is brighter. |
| **Bow length** (`bow_length`) | Endless or Turns | Turns | Turns: the bow goes the other way when it reaches its end. Endless: it has no end. Not used when plucked. |
| **Body** (`body`) | 0 to 1 (shown as 0% to 100%) | 80% | From the string alone to the body alone. |
| **Mute** (`mute`) | 0 to 1 (shown as 0% to 100%) | 0% | A weight on the bridge, which makes the sound darker and softer. |
| **Hair** (`hair`) | 0 to 1 (shown as 0% to 100%) | 40% | How rough the hair of the bow is, which is its noise. Not used when plucked. |
| **Seed** (`seed`) | 1 to 65535, whole numbers | 1 | Picks the noise of the hair and how the hand drifts. The same seed gives the same noise. A new one starts with the next note, or the arm's next stroke. |
| **Vibrato** (`vibrato`) | 0 to 50 cents | 12 cents | How far the hand rocks the pitch up and down, about six times a second. It starts a moment after each note and drifts as a player's does. At 0 the hand is still. Harmonics have none. A patched pitch moves the note as well. |
| **Octave** (`octave`) | -4 to 4 oct, whole numbers | 0 oct | Shifts the pitch in octaves. |

## Panel

26 by 12 grid units.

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
- Knob: **Vibrato** (`vibrato`)
- Number: **Seed** (`seed`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## How it plays

Cable a keyboard's **Pitch**, **Gate**, and **Velocity**, and it plays. While a key is down, the bow is on the string and moves. **Velocity** and **Speed** together say how fast.

A real bow has an end, and so has this one. At the usual speed a viola's bow lasts about three seconds, and then it turns and goes the other way. You hear the turn as a short dip. Set **Bow length** to Endless for a bow with no end, which goes on the same way from note to note.

Or play it with no gate at all. Cable a slow [LFO](core.mod.lfo.md) into **Arm**. It is the arm that draws the bow, there and back. The note is loudest where the arm is fastest, and silent for a moment where it turns.

Nothing is recorded. The hair of the bow sticks to the string, pulls it aside, and lets it slip, once in every swing. The module calculates the waves that this sends along the string, and then the body that they shake.

The face shows the string next to its bridge, with the bow across it. The bow slides as it is drawn, so you see the turn coming. The band is how far the string swings. The dot is **Position**, and it drags.

## Weight, speed, and place

A real bow needs the right weight. Too little and the note does not hold; too much and it growls. Here **Weight** is a share of what the string bears at this speed and place, so one setting fits every string and stroke. From about 10% to 60% the note holds, and stays in tune. Above 60% it goes flat and grows rough. Past 100% the string growls, and the face says so. You still hear the note in the growl.

Near the bridge the sound is bright, and far from it soft and dark.

## Techniques

A note takes its **Technique** when it starts, and keeps it.

These are the names in scores. Most of them differ in how the note starts and how it ends.

Bowed, for as long as you hold the note:

- **Détaché** ("separate"): each note has a new stroke. With **Bow length** at Turns it goes the other way from the last.
- **Legato** ("tied"): the bow goes on as it was, so the notes run into each other.
- **Tremolo** ("trembling"): very fast strokes, there and back, with a light bow. In a String Section each player trembles at their own pace.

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

**Technique** waits for the next note, and **Seed** for the next note or the arm's next stroke. Every other control acts at once, **Instrument** too. Every control shows for every instrument.

The bow plays notes from 30 Hz to 4,410 Hz. A pitch outside them plays the nearest of the two. **Octave**, in the inspector, moves the note by whole octaves, as a cello line one octave under a violin's, and a note it pushes past either end plays that end. In the highest notes of the violin, viola, and erhu, the tone changes a little with the sample rate, by up to 3.3 dB in an octave.

## Playing ideas

- **Breathing with the bow:** the **Bow** output tells where on the bow the string is. Assign it to a filter, and the filter follows each stroke.
- **Something new at each turn:** **Turn** is a trigger. Send it to a sequencer that steps the harmony.
- **A cold, still line:** **Technique** at High harmonic, and long notes. A little vibrato on **Pitch** warms it.
- **An even arm:** an LFO into **Arm** with its **Shape** at Triangle draws the bow at one speed. At Sine the arm slows down before each turn, so the note swells and ebbs.
- **A swell:** assign an envelope to **Speed**, and a little of it to **Weight**.
- **Vibrato:** add a small LFO of about 5 Hz to the pitch.
- **Several players:** play it with a polyphonic keyboard, as each voice has its own noise, or use [String Section](core.acoustic.string-section.md).

## Where the numbers come from

The method is from published work on how a bow drives a string. For the violin, viola, cello, and double bass, published measurements say where the body's main tones are. How strong and how wide those tones are, the lengths of the bows, and how long the strings ring are our own numbers. For the **Erhu** and the **Viola da gamba**, the whole body is our own numbers, so they are not a true copy of either instrument. The erhu's own strokes and finger slides are not here.

## Example patch

One slow LFO is the arm that draws the bow of a viola.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Slow Arm"),
    modules: [
        PatchModule(id: 1, kind: "core.mod.lfo@1", params: {"rate": 0.25}),
        PatchModule(id: 2, kind: "core.acoustic.bowed-string@1"),
        PatchModule(id: 3, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "out"), to: (2, "arm")),
        PatchCable(from: (2, "out"), to: (3, "in")),
    ],
)
```

## See also

- [How a bow sticks and slips](../learn/how-a-bow-sticks-and-slips.md): why a steady bow makes a note, and why too much weight makes a growl.
- [String Section](core.acoustic.string-section.md)
- [Plucked String](core.acoustic.plucked-string.md)
- [LFO](core.mod.lfo.md)
