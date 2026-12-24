# Drum

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

A struck skin, calculated as you play: timpani, tom, bass drum, snare drum, frame drum, hand drum, and the kick drum of a drum kit.

| | |
|---|---|
| ID | `core.acoustic.drum` |
| Version | 1 |
| Family | Sources |
| Category | Acoustic |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **Pitch** (`pitch`) | pitch | 0 | The note the skin settles on, followed while it rings, as a pedal tunes a timpani. 0 is middle C, and +0.1 is one octave up. With no cable, the drum plays its own usual note. |
| **Gate** (`gate`) | gate | 0 | A rising edge strikes. The end of the gate does nothing. |
| **Velocity** (`velocity`) | modulation | 1 | How hard the stroke is, from 0 to 1, read when it lands. Harder is louder and brighter, and falls farther in pitch. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Out** (`out`) | audio | bipolar | The sound, one channel for each voice. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Instrument** (`instrument`) | Timpani, Tom, Bass drum, Snare drum, Frame drum, Hand drum, or Kick drum | Tom | Which drum plays. A new one plays from the next stroke, and moves no other control. |
| **Hardness** (`hardness`) | 0 to 1 (shown as 0% to 100%) | 50% | What strikes next, from felt to wood, from the palm to the fingers, or on the kick drum from a felt to a plastic beater. 50% is the drum's usual one. |
| **Position** (`position`) | 0 to 1 (shown as 0% to 100%) | 50% | Where the next stroke lands: 0% at the rim, and 100% in the middle of the skin. 50% is the drum's usual place. On the snare drum, the stick catches the hoop near 0%: a rimshot. |
| **Pitch drop** (`pitch_drop`) | 0 to 3 | 1 | How far a hard stroke falls to its note: 0 is not at all, 1 is as far as the real drum, and 2 is twice as far. |
| **Ring** (`ring`) | 0.2 to 3, logarithmic | 1 | How long the main tone rings. At 2 it lasts twice as long. Try 3 for a long concert bass drum. |
| **Damp** (`damp`) | 0 to 1 (shown as 0% to 100%) | 0% | A hand on the skin. Halfway up muffles a bass drum. Fully up stops the ring. |
| **Snares** (`snares`) | 0 to 1 (shown as 0% to 100%) | 60% | How loud the wires under the skin are. |
| **Snare tension** (`snare_tension`) | 0 to 1 (shown as 0% to 100%) | 40% | How tight the wires are. Tighter ones need a harder stroke, and stop sooner. |
| **Variation** (`variation`) | 0 to 1 (shown as 0% to 100%) | 50% | How much one stroke differs from the next, as a player's do. 0% repeats every stroke exactly. |
| **Seed** (`seed`) | 1 to 65535, whole numbers | 1 | Picks the sound of the snare wires, the upper ring of the bass drum, and how the strokes vary. The same seed repeats them. |

## Panel

19 by 12 grid units.

- Body face, with handles on **Position** (`position`)
- Select: **Instrument** (`instrument`)
- Knob: **Snares** (`snares`)
- Knob: **Snare tension** (`snare_tension`)
- Number: **Seed** (`seed`)
- Knob: **Hardness** (`hardness`)
- Knob: **Position** (`position`)
- Knob: **Pitch drop** (`pitch_drop`)
- Knob: **Ring** (`ring`)
- Knob: **Damp** (`damp`)
- Knob: **Variation** (`variation`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## How it plays

Cable a rhythm into **Gate**, and it plays. **Instrument** picks the drum. **Hardness** and **Position** start from what is usual for that drum: 50% is its usual stick in its usual place, so a new Instrument moves no knob.

With no cable in **Pitch**, each drum plays its own usual note. A cable tunes it, so the timpani plays a melody.

Nothing is recorded. A round skin swings in a few shapes at once, each with its own pitch, and the place that is struck chooses how much of each sounds. A hard stroke stretches the skin, so the note starts sharp and falls to its pitch.

The face shows the skin from above, at a slant. The dot is the place where it is struck, and it drags from the rim to the middle. The rings round it reach as far as the skin swings. The two lines below a snare drum are its wires, which grow thick when they rattle.

## Playing techniques

- **A stick that wanders:** send the same trigger to **Gate** and to a [Random](core.mod.random.md), and assign the Random to **Position**. No two strokes are alike.
- **A falling tom:** turn **Pitch drop** up, and play hard. A soft stroke hardly falls.
- **A pedal:** the skin follows **Pitch** while it rings, so a slow slew slides a timpani from one note to the next.
- **A bass stroke and a slap:** on the hand drum, a low **Hardness** in the middle is the first, and a high one near the rim is the second.
- For a short bass drum, set **Damp** to 50%. The hand weakens the lowest tone, so the thump stands out.
- For a long concert bass drum, turn **Damp** down to zero and **Ring** up to 3. Raise Damp while the drum rings to cut the tail short.
- **Ghost notes:** a very soft stroke on the snare drum leaves the wires still. **Snare tension** sets how hard a stroke must be.
- **A roll:** strokes that come fast build up a little and stay bounded.
- **A kit:** the **Kick drum** is the bass drum of a drum kit, with a felt or plastic beater. **Hardness** goes from a soft felt to a hard plastic click. With the snare drum and a [Cymbal](core.acoustic.cymbal.md) hi-hat, it makes a kit.
- **A rimshot:** on the snare drum, set **Position** below about 12%. The stick also hits the metal hoop, which rings out over the skin.
- **A drummer's hand:** **Variation** moves the strength, place and touch of each stroke a little, as a player's do. Turn it to 0% for strokes that repeat exactly.

**Instrument**, **Hardness**, and **Position** act at the next stroke. The other controls, and **Pitch**, act on a skin that already rings. The end of the gate does nothing.

**Snares** and **Snare tension** show for the snare drum alone. **Seed** shows for both the snare and the bass drum. Change it for a different rattle of the wires or a different shimmer above the bass note. The same seed repeats the pattern at the same sample rate.

"Rings", on the face, is the time of the skin with **Ring** and **Damp** counted in.

## Where the numbers come from

The low tones come from measurements of real drums. The blows, the wires and the high tones of the tom, snare and bass drum are [our own fit to recordings](../design/drum.md#strikes-against-recordings). The hand drum joins a measured goblet drum's skin to the deep tone of another drum's shell, so it is named after neither.

## Example patch

A Euclidean rhythm strikes a tom, and a random value moves the stick over the skin.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Wandering Stick"),
    modules: [
        PatchModule(id: 1, kind: "core.clock.transport@1"),
        PatchModule(id: 2, kind: "core.gate.euclidean@1", params: {"hits": 7.0}),
        PatchModule(id: 3, kind: "core.mod.random@1", params: {"low": -1.0}),
        PatchModule(id: 4, kind: "core.acoustic.drum@1"),
        PatchModule(id: 5, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (2, "trigger"), to: (3, "trigger")),
        PatchCable(from: (2, "trigger"), to: (4, "gate")),
        PatchCable(from: (4, "out"), to: (5, "in")),
    ],
    modulation: [
        PatchModulation(source: (3, "out"), target: (4, "position"), depth: 0.5),
    ],
)
```

## See also

- [How struck things ring](../learn/how-struck-things-ring.md): why a bar, a bell, and a skin sound as they do.
- [Bars](core.acoustic.bars.md)
- [Bells](core.acoustic.bells.md)
- [Plucked String](core.acoustic.plucked-string.md)
- [Euclidean Rhythm](core.gate.euclidean.md)
- [Random](core.mod.random.md)
