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
- Select: **Range** (`range`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use it when one gesture should shape a whole sound. Add a Macro, then assign its output to as many parameters as you like, each with its own depth. Turning the one knob then moves them all together, and it is the knob to map to a MIDI controller when you perform.

The output is the knob's value, smoothed over 5 ms so a fast turn never clicks.

**Range** sets the span of the knob and the output. On "0 to 1", the default, a knob at 0 leaves every target where it is. On "-1 to 1", the knob's middle is 0: its arc starts at the top, and turning it left pushes a target the other way. Both hold for an assignment that follows the source, the default. An assignment set to unipolar or bipolar maps the knob its own way ([modulation](../design/modulation.md)). Use it when one gesture should move a sound both ways from where it rests. Switching back to "0 to 1" moves a value below 0 up to 0, with a 5 ms glide.

## Example patch

One knob that opens the filter and raises the drive together. Turn **Value** up.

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

## See also

- [Modulation without cables](../learn/modulation-without-cables.md)
- [Button](core.control.button.md)
- [Reading a module face](../learn/reading-a-module-face.md)
