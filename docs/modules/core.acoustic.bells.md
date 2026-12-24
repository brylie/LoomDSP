# Bells

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## How it plays

Cable a keyboard's **Pitch**, **Gate**, and **Velocity**, and it plays. **Instrument** picks a tubular bell or a singing bowl. **Hardness**, **Ring**, and **Damp** start from the way that instrument usually is, so a new Instrument moves no knob.

Nothing is recorded. A bell rings at many frequencies at once, its modes, and the module calculates each of them as it dies away. A bell is never quite round, so each of its modes is a pair a little apart, and the two beat: the sound swells and fades as it dies. **Beats** sets how fast the lowest pair beats, and the higher pairs beat faster. At 0 every pair stands still.

A tubular bell's pitch is heard where no mode is. The ear finds it from the modes above it, as it does on a church bell.

The face shows what rings: a tube that hangs by one end, or a bowl on its foot. The band around it is how far it swings, and it shrinks as the note dies. A bell is struck in one place, so there is no Position.

## Playing techniques

- **A damped stroke:** turn **Damp** up, or assign an envelope to it, as a hand laid on the bell.
- **A pedal:** **Let ring** on is the pedal held down. With it off, a note stops when its gate ends, as the tubular bells' damper does.
- **A bell that wavers more:** turn **Beats** up, or move it slowly with an LFO.
- **A softer or harder player:** a slow random source on **Hardness** makes no two strikes alike.

**Pitch**, **Velocity**, **Hardness**, and **Instrument** are read at the strike. The other controls act on a note that is already ringing.

"Rings", on the face, is the time of the note with **Ring** and **Damp** counted in.

## Example patch

Tubular bells, slow. A Markov melody plays them, and their pairs beat at 1.5 Hz.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Slow Bells"),
    modules: [
        PatchModule(id: 1, kind: "core.clock.transport@1", params: {"tempo": 60.0}),
        PatchModule(id: 2, kind: "core.seq.markov@1"),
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
- [Modal Resonator](core.osc.modal.md)
