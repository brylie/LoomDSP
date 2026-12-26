# Macro

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

One knob whose value is a signal. Assign it to many parameters, so one knob shapes a whole sound.

| | |
|---|---|
| ID | `core.control.macro` |
| Version | 1 |
| Family | Interface |
| Category | Control |

## Inputs

None.

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Out** (`out`) | modulation | by Range: unipolar on "0 to 1", bipolar on "-1 to 1" | The knob's value, in the span Range sets, smoothed so it never steps. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Value** (`value`) | 0 to 1, or -1 to 1 on "-1 to 1" | 0 | The value on the output. |
| **Range** (`range`) | 0 to 1 or -1 to 1 | 0 to 1 | The span of the knob and the output. On -1 to 1, the output is bipolar. |

## Panel

11 by 6 grid units.

- Number line face, with handles on **Value** (`value`)
- Knob: **Value** (`value`)
- Two-way box: **Range** (`range`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use a Macro when one gesture should shape a whole sound. Assign its output to as many parameters as you like, each with its own depth. One turn of the knob then moves them all. It is the knob to map to a MIDI controller when you perform.

**Try this:** in the example patch, turn **Value** up slowly. One movement makes the sound brighter and rougher together.

## Example patch

One knob that opens the filter and raises the drive.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "One Knob Filter"),
    modules: [
        PatchModule(id: 1, kind: "core.osc.oscillator@1", label: Some("Saw"), params: {"shape": "Saw"}),
        PatchModule(id: 2, kind: "core.filter.ladder@1", params: {"cutoff": 300.0}),
        PatchModule(id: 3, kind: "core.level.amplifier@1", params: {"gain": 0.2}),
        PatchModule(id: 4, kind: "core.io.audio-out@1"),
        PatchModule(id: 5, kind: "core.control.macro@1"),
    ],
    cables: [
        PatchCable(from: (1, "out"), to: (2, "in")),
        PatchCable(from: (2, "out"), to: (3, "in")),
        PatchCable(from: (3, "out"), to: (4, "in")),
    ],
    modulation: [
        PatchModulation(source: (5, "out"), target: (2, "cutoff"), depth: 0.4),
        PatchModulation(source: (5, "out"), target: (2, "drive"), depth: 0.6),
    ],
)
```

## Why it works this way

- **At 0, nothing moves.** On the "0 to 1" range, each target then stays where you set it. So set up the calm sound first, and let the Macro take it further.
- **On "-1 to 1", the middle is the resting place.** Turn left to push the targets the other way. Use it when one gesture should move a sound both ways.
- **A new range keeps the value if it can.** Go back to "0 to 1" with a value below 0, and the value moves up to 0.
- **An assignment can have its own rule.** If you set one to unipolar or bipolar, it reads the knob in that way, whatever Range says.
- **Fast turns do not click.** The output takes 5 ms to follow the knob.

[Modulation without cables](../learn/modulation-without-cables.md) explains assignments, and the [design](../design/p2-modules.md#macro-mt-ui-02) has every rule.

## See also

- [XY Pad](core.control.xy-pad.md), to move two things with one hand
- [Button](core.control.button.md)
