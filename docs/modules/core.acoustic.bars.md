# Bars

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## How it plays

Cable a keyboard's **Pitch**, **Gate**, and **Velocity**, and it plays. **Instrument** picks what rings. **Hardness**, **Ring**, and **Damp** start from the way that instrument usually is, so a new Instrument moves no knob. **Position** is the true place on the bar, from its end to its middle, as every bar has the same two. Bells are on their own module, [Bells](core.acoustic.bells.md).

Nothing is recorded. A struck bar rings at a few frequencies at once, its modes, and the module calculates each of them as it dies away. **Hardness** decides how many of them wake: a soft mallet stays on the bar longer, and wakes only the low ones. A faster strike, by **Velocity**, is louder and brighter for the same reason.

The face shows what rings. The band around it is how far it swings, and it shrinks as the note dies. The dot is **Position**, and it drags: near the end of a bar every mode wakes, and in the middle about half of them stand still.

## Playing techniques

- **A vibraphone's motor:** assign an LFO to **Resonator**. The motor of a real one opens and shuts the tubes under its bars, and the first mode swells and fades with them.
- **A damped stroke:** turn **Damp** up, or assign an envelope to it, as a hand laid on the bar.
- **A pedal:** **Let ring** on is the pedal held down. With it off, a note stops when its gate ends.
- **A roll:** repeated gates. Each strike takes half of what still rings, as a mallet landing on a moving bar does, so a roll grows a little and then holds.
- **A softer or harder player:** a slow random source on **Hardness** or **Position** makes no two strikes alike.

**Pitch**, **Velocity**, **Hardness**, **Position**, and **Instrument** are read at the strike. The other controls act on a note that is already ringing.

## Which controls show

- **Position:** the marimba, the xylophone, the vibraphone, and the glockenspiel, whose bars are free at both ends. A celesta is struck in one place, and a kalimba's tine is plucked at its tip.
- **Resonator:** the marimba, the xylophone, and the vibraphone, which have a tube under each bar.

The other controls show for every instrument.

"Rings", on the face, is the time of the note with **Ring**, **Damp**, and the tube counted in.

## Example patch

A vibraphone with its motor on. A Markov melody plays it, and an LFO at 5 Hz opens and shuts its tubes.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Vibraphone Motor"),
    modules: [
        PatchModule(id: 1, kind: "core.clock.transport@1"),
        PatchModule(id: 2, kind: "core.seq.markov@1"),
        PatchModule(id: 3, kind: "core.mod.lfo@1", params: {"rate": 5.0}),
        PatchModule(id: 4, kind: "core.acoustic.bars@1", params: {"instrument": "Vibraphone", "resonator": 0.5}),
        PatchModule(id: 5, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (2, "pitch"), to: (4, "pitch")),
        PatchCable(from: (2, "gate"), to: (4, "gate")),
        PatchCable(from: (4, "out"), to: (5, "in")),
    ],
    modulation: [
        PatchModulation(source: (3, "out"), target: (4, "resonator"), depth: 0.5),
    ],
)
```

## See also

- [How struck things ring](../learn/how-struck-things-ring.md): why a bar, a bell, and a skin sound as they do.
- [Bells](core.acoustic.bells.md): the tubular bell and the singing bowl.
- [Modal Resonator](core.osc.modal.md)
- [LFO](core.mod.lfo.md)
