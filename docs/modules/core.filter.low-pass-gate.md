# Low-Pass Gate

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Closes a low-pass filter and an amplifier together with one control, so a sound gets darker as it gets quieter. Strike it with a trigger for a pluck.

| | |
|---|---|
| ID | `core.filter.low-pass-gate` |
| Version | 1 |
| Family | Filters and effects |
| Category | Filter |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **In** (`in`) | audio | 0 | The audio to pass through the gate. |
| **Open** (`open`) | modulation | 0 | Adds to Open, as a share: +1 opens the gate fully. An envelope goes here. |
| **Trigger** (`trigger`) | gate | 0 | A rising edge strikes the gate: it opens at once, then closes over Decay. A short Decay opens it only part way, and darker. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Out** (`out`) | audio | bipolar | The gated audio: darker and quieter as the gate closes. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Mode** (`mode`) | Both, Filter only, or Amplifier only | Both | Both closes the filter and the amplifier together. Filter only keeps the level; Amplifier only keeps the brightness. |
| **Open** (`open`) | 0 to 1 (shown as 0% to 100%) | 0% | How far the gate is open. At 0% it is closed and silent in Both. |
| **Decay** (`decay`) | 0.01 to 5 s, logarithmic | 0.4 s | How long a strike takes to fade out almost completely. |
| **Resonance** (`resonance`) | 0 to 1 | 0 | Boosts the frequencies near the filter's cutoff. High values ring. |

## Panel

11 by 6 grid units.

- Select: **Mode** (`mode`)
- Knob: **Open** (`open`)
- Knob: **Decay** (`decay`)
- Knob: **Resonance** (`resonance`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

With nothing patched to Trigger or Open the gate is closed, so you hear nothing: strike it with a trigger, patch an envelope into Open, or turn Open up.

Use the Low-Pass Gate to close a sound the way a struck object fades: darker as it gets quieter. One control, Open, moves a low-pass filter and an amplifier together. At half open the sound is 12 dB down and much duller.

Strike it with a trigger for a pluck: the gate opens at once, then fades out almost completely over Decay. The close always has a soft, slow tail, so even a short Decay sounds natural rather than clipped. Below a Decay of about 0.3 s a strike lasts longer than Decay, and at the shortest decays that 30 ms tail sets the length. A strike that short opens the gate only part way, so it also sounds darker. An envelope in the open input does the same with any shape you like.

Filter only keeps the level and moves only the brightness. Amplifier only keeps the brightness and moves only the level. Resonance gives the filter a ring as it closes.

## Example patch

A struck pluck: a saw, played by notes, through a gate that each note strikes.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Struck Pluck"),
    modules: [
        PatchModule(id: 1, kind: "core.io.midi-note@1"),
        PatchModule(id: 2, kind: "core.osc.oscillator@1", label: Some("Saw"), params: {"shape": "Saw"}),
        PatchModule(id: 3, kind: "core.filter.low-pass-gate@1", params: {"decay": 0.6, "resonance": 0.3}),
        PatchModule(id: 4, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "pitch"), to: (2, "pitch")),
        PatchCable(from: (2, "out"), to: (3, "in")),
        PatchCable(from: (1, "gate"), to: (3, "trigger")),
        PatchCable(from: (3, "out"), to: (4, "in")),
    ],
)
```

## See also

- [Triggers and gates](../learn/triggers-and-gates.md)
- [Amplifier](core.level.amplifier.md)
- [Envelope](core.mod.envelope.md)
