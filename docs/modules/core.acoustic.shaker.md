# Shaker

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Many small hits, calculated as you play: maracas, shaker, tambourine, and sleigh bells. A moving hand plays them.

| | |
|---|---|
| ID | `core.acoustic.shaker` |
| Version | 1 |
| Family | Sources |
| Category | Acoustic |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **Motion** (`motion`) | modulation | 0 | Where the hand is, from -1 to 1. Turning it sharply throws the beads. An LFO here plays with no gate. |
| **Gate** (`gate`) | gate | 0 | A rising edge is one stroke, and the end of the gate is the lighter one back. |
| **Velocity** (`velocity`) | modulation | 1 | How hard the stroke of the gate is, from 0 to 1, read when it starts. A harder one is brighter, and on the tambourine it meets the palm. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Out** (`out`) | audio | bipolar | The sound, one channel for each voice. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Instrument** (`instrument`) | Maracas, Shaker, Tambourine, or Sleigh bells | Maracas | Which one plays. A new one plays at once. |
| **Beads** (`beads`) | 0 to 1 (shown as 0% to 100%) | 50% | How many seeds, jingles, or bells. 50% is the instrument's usual number. |
| **Settling** (`settling`) | 0.3 to 4, logarithmic | 1 | How long they go on after a stroke: 1 is as long as the real one, and 2 is twice as long. |
| **Size** (`size`) | 0.6 to 1.6, logarithmic | 1 | How big it is: 1 is the size of the real one. A bigger one is lower. |
| **Ring** (`ring`) | 0.3 to 3, logarithmic | 1 | How long each hit rings: 1 is as long as on the real one, and 2 is twice as long. |
| **Hardness** (`hardness`) | 0 to 1 (shown as 0% to 100%) | 50% | How hard the beads are: more is brighter. 50% is the instrument's usual one. |
| **Seed** (`seed`) | 1 to 65535, whole numbers | 1 | Picks the hits. The same seed gives the same hits. |

## Panel

16 by 12 grid units.

- Body face
- Select: **Instrument** (`instrument`)
- Number: **Seed** (`seed`)
- Knob: **Size** (`size`)
- Knob: **Beads** (`beads`)
- Knob: **Settling** (`settling`)
- Knob: **Ring** (`ring`)
- Knob: **Hardness** (`hardness`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## How it plays

Cable an [LFO](core.mod.lfo.md) into **Motion**. It is the hand that shakes the instrument, and no gate is needed. A faster LFO throws the beads harder, so it is louder. A still hand is silent, wherever it is.

A rhythm or a keyboard into **Gate** plays it too. The start of the gate is one stroke, and its end is the lighter stroke back, so a longer gate moves the second hit. Motion and Gate add up.

Nothing is recorded. On the **Maracas**, the **Tambourine**, and the **Sleigh bells**, every loose part is followed on its own: 40 peas in a gourd, 8 pairs of jingles on their pins, 12 bells on a strap. A part keeps its speed when the hand turns, so it flies across its gap, meets the far wall, and bounces until it rests. Each bounce wakes tones: the peas wake the short tones of the gourd, and each jingle and each bell has tones of its own, which no two share. The strap of the sleigh bells bends, so its bells follow the hand one after another.

A hand that moves slowly and not far leaves the parts lying on their wall, and there is no sound. Make the LFO on **Motion** faster or deeper, or play strokes with **Gate**.

A stroke of the gate sounds at once. A player starts the hand a moment early, so that the first part lands on the beat, and the gate does the same.

The **Shaker** is fine grains in a metal tube. They are not followed one by one. They share one energy, which dies away, and each hit comes at a random moment and is as strong as the energy that is left.

The face shows the shell where the hand is, with its beads. They fly as high as their energy. The picture has fewer beads than the sound.

## Accents and groove

These instruments carry a rhythm by their accents: a few strong strokes among many light ones. Send **Velocity** a value for each step, high on the accents and about 30% to 50% between them.

- **A harder stroke is brighter and sharper,** not only louder, because fast beads wake more of the high tones and land together.
- **On the Tambourine, a strong stroke meets the palm.** Below about half Velocity you hear only the jingles. Near 100% you also hear the skin and the wooden rim.
- **There and back:** let the gate last one sixteenth, and play an eighth apart. The end of each gate is the lighter stroke back, on the sixteenth between. For a stroke back that swings with a [Clock](core.clock.clock.md), cable the Clock's **Phase** into the sequencer's **Phase**, with its **Division** at 1 and its **Gate length** at 100%. With the Clock's Trigger in **Clock**, the sequencer only knows how long the last step was, and the stroke back comes early.

Open `patch-library/patches/shaken-groove.ron` for a whole bar of it: maracas, tambourine, shaker, clave, and hand drum.

## Playing techniques

- **A shaker that follows the beat:** set the LFO's **Sync** to Synced, and its **Cycles** to 8. In a 4/4 bar that is two waves to a beat, there and back each time. The Transport must run.
- **A player who speeds up:** assign a slow LFO to the Rate of the one in Motion.
- **Uneven hands:** set the LFO's **Shape** to Ramp up. The hand goes slowly one way and comes back at once, so there is one hard throw in each wave and not two.
- **A duller, bigger one:** turn **Hardness** down, and **Size** up.
- **Several players:** play it with a polyphonic keyboard, or use more than one with a different **Seed**. Each voice has its own hits.

**Beads** and **Hardness** are the usual ones for that instrument at 50%. **Velocity** is read at the start of the gate. Everything else acts at once, a new **Instrument** too.

## Where the numbers come from

The method is from published work on shaken sounds, and on balls that bounce between walls. Where the tones of the tambourine, the sleigh bells, and the maracas lie, and how long they ring, follows our own measurements of recordings of full-size instruments that are free to use. The sizes of the gaps and the numbers of parts are those of such instruments. Every other number is a round number of our own.

## Example patch

One LFO is the hand that shakes the maracas.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Shaking Hand"),
    modules: [
        PatchModule(id: 1, kind: "core.mod.lfo@1", params: {"rate": 4.0}),
        PatchModule(id: 2, kind: "core.acoustic.shaker@1"),
        PatchModule(id: 3, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "out"), to: (2, "motion")),
        PatchCable(from: (2, "out"), to: (3, "in")),
    ],
)
```

## See also

- [How struck things ring](../learn/how-struck-things-ring.md): what each small hit wakes.
- [Drum](core.acoustic.drum.md)
- [Bars](core.acoustic.bars.md)
- [Bells](core.acoustic.bells.md)
- [LFO](core.mod.lfo.md)
- [Multi-Lane Sequencer](core.seq.lanes.md): a rhythm and its accents in one row.
- [Euclidean Rhythm](core.gate.euclidean.md)
