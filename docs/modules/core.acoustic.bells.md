# Bells

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

A tubular bell and a singing bowl, calculated as you play. Their modes come in pairs that beat.

| | |
|---|---|
| ID | `core.acoustic.bells` |
| Version | 1 |
| Family | Sources |
| Category | Acoustic |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **Pitch** (`pitch`) | pitch | 0 | The note, read when it is struck. 0 is middle C, and +0.1 is one octave up. |
| **Gate** (`gate`) | gate | 0 | A rising edge strikes. With Let ring off, the note stops when the gate ends. |
| **Velocity** (`velocity`) | modulation | 1 | How fast the mallet lands, from 0 to 1, read when it strikes. Faster is louder and brighter. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Out** (`out`) | audio | bipolar | The sound, one channel for each voice. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Instrument** (`instrument`) | Tubular bells or Singing bowl | Tubular bells | What rings. A new one plays from the next strike, and moves no other control. |
| **Hardness** (`hardness`) | 0 to 1 (shown as 0% to 100%) | 50% | The mallet of the next strike, from soft to hard. 50% is the instrument's usual one. |
| **Ring** (`ring`) | 0.2 to 3, logarithmic | 1 | How long it rings: 1 is as the real instrument does, and 2 is twice as long. |
| **Damp** (`damp`) | 0 to 1 (shown as 0% to 100%) | 0% | A mallet or a hand left on it. At 100% only a dead stroke is left. |
| **Beats** (`beats`) | 0 to 4 Hz | 1 Hz | How fast the pairs beat: the singing bowl's lowest pair beats this many times a second, and the tubular bell's, which sits higher, about 1.4 times as fast, with higher pairs faster still. |
| **Let ring** (`let_ring`) | Off or On | On | On: a note rings out. Off: it stops when the gate ends. |
| **Octave** (`octave`) | -4 to 4 oct, whole numbers | 0 oct | Shifts the pitch in octaves. |

## Panel

17 by 12 grid units.

- Body face, with handles on **Beats** (`beats`)
- Two-way box: **Instrument** (`instrument`)
- Toggle: **Let ring** (`let_ring`)
- Knob: **Hardness** (`hardness`)
- Knob: **Beats** (`beats`)
- Knob: **Ring** (`ring`)
- Knob: **Damp** (`damp`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## How it plays

Cable a keyboard's **Pitch**, **Gate**, and **Velocity**, and it plays. **Instrument** picks a tubular bell or a singing bowl. **Hardness**, **Ring**, and **Damp** start from the way that instrument usually is, so a new Instrument moves no knob. **Octave**, in the inspector, moves the note by whole octaves, read at the strike as **Pitch** is. Notes past the instrument's range still play.

One voice is one bell: a strike at a new pitch ends the old ring. To let notes ring over each other, as on the real instrument, set **Voices** on MIDI Note to more than 1.

Nothing is recorded. A bell rings at many frequencies at once, its modes, and the module calculates each of them as it dies away. A bell is never quite round, so each of its modes is a pair a little apart, and the two beat: the sound swells and fades as it dies. **Beats** sets how fast the lowest pair beats, and the higher pairs beat faster. At 0 every pair stands still.

A tubular bell's pitch is heard where no mode is. The ear finds it from the modes above it, as it does on a church bell.

The face shows what rings: a tube that hangs by one end, or a bowl on its foot. The band around it is how far it swings, and it shrinks as the note dies. A bell is struck in one place, so there is no Position.

## Playing techniques

- **A damped stroke:** turn **Damp** up, or assign an envelope to it, as a hand laid on the bell.
- **A pedal:** **Let ring** on is the pedal held down. With it off, a note stops when its gate ends, as the tubular bells' damper does.
- **A bell that wavers more:** turn **Beats** up, or move it slowly with an LFO.
- **A softer or harder player:** a slow random source on **Hardness** makes no two strikes alike.

**Pitch**, **Octave**, **Velocity**, **Hardness**, and **Instrument** are read at the strike. The other controls act on a note that is already ringing.

"Rings", on the face, is the time of the note with **Ring** and **Damp** counted in.

## Example patch

Tubular bells, slow. A Melody Chain melody plays them, with a **Beats** setting of 1.5 Hz.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Slow Bells"),
    modules: [
        PatchModule(id: 1, kind: "core.clock.transport@1", params: {"tempo": 60.0}),
        PatchModule(id: 2, kind: "core.seq.melody-chain@1"),
        PatchModule(id: 3, kind: "core.acoustic.bells@1", params: {"instrument": "Tubular bells", "beats": 1.5}),
        PatchModule(id: 4, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (2, "pitch"), to: (3, "pitch")),
        PatchCable(from: (2, "gate"), to: (3, "gate")),
        PatchCable(from: (3, "out"), to: (4, "in")),
    ],
)
```

## See also

- [How struck things ring](../learn/how-struck-things-ring.md): why a bar, a bell, and a skin sound as they do.
- [Bars](core.acoustic.bars.md): the marimba, the vibraphone, the kalimba, and more.
- [Resonant Body](core.acoustic.resonant-body.md)
