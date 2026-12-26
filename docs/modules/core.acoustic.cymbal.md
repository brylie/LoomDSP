# Cymbal

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Thin metal plates that are struck, calculated as you play: a hi-hat that a pedal opens and closes.

| | |
|---|---|
| ID | `core.acoustic.cymbal` |
| Version | 1 |
| Family | Sources |
| Category | Acoustic |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **Gate** (`gate`) | gate | 0 | A rising edge is the stick. The end of the gate does nothing. |
| **Velocity** (`velocity`) | modulation | 1 | How hard the stick lands, from 0 to 1, read when it lands. Harder is louder and brighter. |
| **Pedal** (`pedal`) | modulation | 1 | The foot, from 0 (up: the plates apart) to 1 (down: closed). Coming down fast claps the plates. A gate here is a foot that is down while the gate is high. With no cable, the Pedal control is the foot. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Out** (`out`) | audio | bipolar | The sound, one channel for each voice. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Instrument** (`instrument`) | Hi-hat | Hi-hat | Which cymbal plays. A new one plays from the next stroke. |
| **Position** (`position`) | 0 to 1 (shown as 0% to 100%) | 30% | Where the next stroke lands: 0% on the top with the tip of the stick, 100% on the edge with its side. |
| **Pedal** (`pedal`) | 0 to 1 (shown as 0% to 100%) | 100% | The foot when nothing is patched into Pedal: 0% is open, 100% is closed. A cable in Pedal replaces this knob. |
| **Ring** (`ring`) | 0.3 to 3, logarithmic | 1 | How long the open plates ring. At 2 they last twice as long. |
| **Size** (`size`) | 0.6 to 1.6, logarithmic | 1 | How big the cymbal is. A smaller one is higher. Acts at the next stroke. |
| **Variation** (`variation`) | 0 to 1 (shown as 0% to 100%) | 50% | How much one stroke differs from the next, as a player's do. 0% repeats every stroke exactly. |
| **Seed** (`seed`) | 1 to 65535, whole numbers | 1 | Picks the hiss of the plates and how the strokes vary. The same seed repeats them. |

## Panel

15 by 12 grid units.

- Body face, with handles on **Pedal** (`pedal`)
- Select: **Instrument** (`instrument`)
- Number: **Seed** (`seed`)
- Knob: **Position** (`position`)
- Knob: **Pedal** (`pedal`)
- Knob: **Ring** (`ring`)
- Knob: **Size** (`size`)
- Knob: **Variation** (`variation`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## How it plays

Cable a rhythm into **Gate**, and the stick strikes. **Pedal** is the foot: 100% holds the plates closed, 0% lets them ring open, and in between they touch and sizzle. With no cable in **Pedal**, the Pedal knob is the foot. A cable in Pedal replaces the knob, and a gate there is a foot that is down while the gate is high.

The face shows the two plates from the side. The gap between them is the foot in use, from the cable or the knob. Drag the top plate's bar up to open the plates and down to close them. With a cable in **Pedal**, the bar hides and the plate follows the cable.

Nothing is recorded. The plates ring as about two hundred tones with no single pitch, and where the stick lands decides how much of each sounds. A hard stroke on open plates grows brighter after it lands, as the low tones pass their energy up.

## Playing techniques

- **Closed, open and choked:** play strokes with the pedal down for a tight tick. Lift it for a stroke that rings, then bring it down to stop the ring.
- **The chick:** bring the pedal down quickly with no stroke. The plates clap together. A slow foot hardly makes a sound.
- **Sizzle:** set the Pedal knob near 60%. The plates hit each other as they swing, and the harder the stroke, the more they hiss.
- **A drummer's hand:** **Variation** moves the strength, place and touch of each stroke a little. Turn it to 0% for strokes that repeat exactly.

**Instrument**, **Position** and **Size** act at the next stroke. **Pedal** and **Ring** act at once, with no click. **Seed** picks the hiss of the plates and how the strokes vary; the same seed repeats them.

## Where the numbers come from

The levels and ring times are [our own fit](../design/cymbal.md#fit-to-recordings) to free recordings of a hi-hat.

## Example patch

One rhythm strikes the hi-hat, and another works the pedal, so some strokes ring open and are choked by the next close.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Open and Closed"),
    modules: [
        PatchModule(id: 1, kind: "core.clock.transport@1"),
        PatchModule(id: 2, kind: "core.gate.euclidean@1", params: {"hits": 11.0}),
        PatchModule(id: 3, kind: "core.gate.euclidean@1", params: {"hits": 13.0, "rotation": 2.0}),
        PatchModule(id: 4, kind: "core.acoustic.cymbal@1"),
        PatchModule(id: 5, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (2, "trigger"), to: (4, "gate")),
        PatchCable(from: (3, "trigger"), to: (4, "pedal")),
        PatchCable(from: (4, "out"), to: (5, "in")),
    ],
)
```

## See also

- [How struck things ring](../learn/how-struck-things-ring.md)
- [Drum](core.acoustic.drum.md): the kick drum and the snare drum of the kit.
- [Euclidean Rhythm](core.gate.euclidean.md)
