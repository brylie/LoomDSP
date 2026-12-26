# Gate Shaper

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Gives each gate a set length, delays it, or both. It also fires when the gate starts and when it ends.

| | |
|---|---|
| ID | `core.gate.shaper` |
| Version | 2 |
| Family | Time and rhythm |
| Category | Gate |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **Gate** (`gate`) | gate | 0 | Each rising edge starts a gate, after the delay. |
| **Reset** (`reset`) | gate | 0 | A rising edge ends the gate and drops every gate that waits. The end does not fire. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Gate** (`gate`) | gate | unipolar | The shaped gate. |
| **Start** (`start`) | gate | unipolar | Fires when a gate starts. |
| **End** (`end`) | gate | unipolar | Fires when a gate ends, on the frame after its last. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Length mode** (`length_mode`) | Seconds, Notes, From input, or Percent | Seconds | Seconds and Notes: every gate lasts as long as you set. From input: each lasts as long as the input's. Percent: each lasts a share of the time from one gate to the next, measured from the last two gates. The first gate has nothing to measure yet, so it lasts as long as the Seconds length. |
| **Delay mode** (`delay_mode`) | Seconds, Notes, or Off | Seconds | Seconds: Delay says how much later each gate starts. Notes: Note delay does, at the tempo. Off: each gate starts at once. |
| **Retrigger** (`retrigger`) | Off or On | On | On: a new gate starts the time again, and the output stays high. Off: a gate that comes due while another plays is dropped. |
| **Length** (`length`) | 0.001 to 10 s, logarithmic | 0.01 s | How long each gate lasts. |
| **Delay** (`delay`) | 0, or 1 ms to 2 s, logarithmic | 0 s | How much later each gate starts. |
| **Note length** (`note`) | 4 bars, 4 bars dotted, 4 bars triplet, 2 bars, 2 bars dotted, 2 bars triplet, 1 bar, 1 bar dotted, 1 bar triplet, 1/2, 1/2 dotted, 1/2 triplet, 1/4, 1/4 dotted, 1/4 triplet, 1/8, 1/8 dotted, 1/8 triplet, 1/16, 1/16 dotted, 1/16 triplet, 1/32, 1/32 dotted, or 1/32 triplet | 1/16 | How long each gate lasts, as a note length at the tempo when the input rises. |
| **Note delay** (`delay_note`) | 4 bars, 4 bars dotted, 4 bars triplet, 2 bars, 2 bars dotted, 2 bars triplet, 1 bar, 1 bar dotted, 1 bar triplet, 1/2, 1/2 dotted, 1/2 triplet, 1/4, 1/4 dotted, 1/4 triplet, 1/8, 1/8 dotted, 1/8 triplet, 1/16, 1/16 dotted, 1/16 triplet, 1/32, 1/32 dotted, or 1/32 triplet | 1/16 | How much later each gate starts, as a note length at the tempo when the input rises. |
| **Length percent** (`percent`) | 0.01 to 1 (shown as 1% to 100%) | 50% | How much of the time between gates each gate lasts. At 100% steady gates join into one, and an envelope after them does not start again. Start still fires for each. |

## Panel

21 by 6 grid units.

- Select: **Length mode** (`length_mode`)
- Select: **Delay mode** (`delay_mode`)
- Toggle: **Retrigger** (`retrigger`)
- Knob: **Length** (`length`)
- Knob: **Length percent** (`percent`)
- Knob: **Note length** (`note`)
- Knob: **Delay** (`delay`)
- Knob: **Note delay** (`delay_note`)
- Light: **Gate** (`gate`): Lit while the shaped gate is high.

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

- **Set note lengths.** A sequencer's trigger becomes a gate of the length you want, in seconds or in notes.
- **Delay an event.** Turn up **Delay**. Every gate comes later by that much. While **Delay** stays the same, the gates keep their order.
- **Do something when a gate ends.** Patch **End** into the next thing: a sound on release, or a step that follows another.
- **Make a trigger longer for hardware.** A trigger is one sample long, and a device outside the computer can miss a pulse that short. A **Length** of about 10 ms is enough for most.

With **Length mode** at From input, each gate lasts as long as the one that came in. Use it to delay gates without changing them, or only for **Start** and **End**.

## A length in percent

Set **Length mode** to Percent, and each gate lasts a share of the time from one gate to the next: a low value is short and separate, a high one nearly joins the notes. It keeps its feel when the tempo changes.

Gate Shaper cannot know when the next gate will come, so it uses the time between the last two. The first gate uses **Length** from the Seconds mode, and after a change of tempo one gate still uses the old time. A long pause is left out.

At 100% steady gates join into one, and an envelope on **Gate** does not start again. Stay a little below it to hear each note start.

## Times in notes

Set **Length mode** or **Delay mode** to Notes, and that time follows the tempo. It is read when the input rises. A tempo change reaches the next gate, and does not stretch the one that plays. Notes work while the transport is stopped, too.

## When gates meet

- **On:** the time of the gate starts again. The output stays high, and the gate lasts its full length from there. An envelope on **Gate** sees no new edge, so it does not play again. To play it again on each one, patch **Start** into the envelope and set the envelope's **Mode** to AD. **Start** is one sample long, so in ADSR the envelope would let go before its attack ends. Two starts on neighbouring samples count as one, because **Start** does not go low between them.
- **Off:** a new gate is dropped while one plays. This is judged when the gate would start, after the delay.

A gate exactly as long as the time between gates never goes low: one ends on the sample the next starts. **End** and **Start** both fire there, but a module that counts rising edges sees one long gate. Make the gate a little shorter to leave a gap.

**End** fires on the frame after the gate's last. When another gate takes over on that frame, the output stays high.

**Reset** ends the gate and drops every gate that waits. **End** does not fire then.

## A long delay and many gates

Up to 512 gates can wait. That is 256 per second for a delay of 2 seconds. With more, the gate that would start last is dropped. If that one is still held at the input, its release then does nothing.

## Example patch

A trigger on each quarter note becomes a gate of a sixteenth note, and its end plays a second, quieter sound.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Note And Tail"),
    modules: [
        PatchModule(id: 1, kind: "core.clock.clock@2", params: {"note": "1/4"}),
        PatchModule(id: 2, kind: "core.gate.shaper@2", params: {"length_mode": "Notes", "note": "1/16"}),
        PatchModule(id: 3, kind: "core.mod.envelope@1", params: {"attack": 0.005, "sustain": 1, "release": 0.02}),
        PatchModule(id: 4, kind: "core.mod.envelope@1", params: {"mode": "AD", "attack": 0.001, "decay": 0.05}),
        PatchModule(id: 5, kind: "core.osc.oscillator@1", label: Some("Triangle"), params: {"shape": "Triangle"}),
        PatchModule(id: 6, kind: "core.osc.noise@1"),
        PatchModule(id: 7, kind: "core.level.amplifier@1"),
        PatchModule(id: 8, kind: "core.level.amplifier@1"),
        PatchModule(id: 9, kind: "core.mix.mixer@1", params: {"level1": 0.5, "level2": 0.2}),
        PatchModule(id: 10, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "trigger"), to: (2, "gate")),
        PatchCable(from: (2, "gate"), to: (3, "gate")),
        PatchCable(from: (2, "end"), to: (4, "gate")),
        PatchCable(from: (5, "out"), to: (7, "in")),
        PatchCable(from: (3, "out"), to: (7, "level")),
        PatchCable(from: (6, "out"), to: (8, "in")),
        PatchCable(from: (4, "out"), to: (8, "level")),
        PatchCable(from: (7, "out"), to: (9, "in1")),
        PatchCable(from: (8, "out"), to: (9, "in2")),
        PatchCable(from: (9, "out"), to: (10, "in")),
    ],
)
```

## See also

- [Triggers and gates](../learn/triggers-and-gates.md)
- [Clock](core.clock.clock.md)
- [Euclidean Rhythm](core.gate.euclidean.md)
