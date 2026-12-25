# Compare

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Compares A with a level, B plus Threshold: a gate while A is above, below, equal to, or near the level, or one short pulse when A crosses it, with hysteresis to stop chatter.

| | |
|---|---|
| ID | `core.logic.compare` |
| Version | 1 |
| Family | Logic and math |
| Category | Logic |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **A** (`a`) | modulation | 0 | The signal to test. |
| **B** (`b`) | modulation | 0 | Added to Threshold: A is compared with the sum, the level, which is also the window's centre. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Gate** (`gate`) | gate | unipolar | High while the test is true; in Rises and Falls it gives one short pulse instead, when A crosses B. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Mode** (`mode`) | Above, Below, Equal, Window, Rises, or Falls | Above | Above, Below, Equal, or Window give a gate while the test is true; Rises and Falls give one short pulse when A crosses B. |
| **Hysteresis** (`hysteresis`) | 0 to 1 | 0 | A dead band against chatter: once a test is true, A must move this far back past its edge to end it, so Rises and Falls give one pulse per crossing. |
| **Width** (`width`) | 0 to 10. Control ranges 0 to 0.1, 0 to 1, 0 to 10 (default 0 to 1) | 0.1 | How far A may be from B and still be inside the window: the half-width, so the window is B plus or minus this. |
| **Threshold** (`threshold`) | -10 to 10. Control ranges -0.1 to 0.1, -1 to 1, -10 to 10 (default -1 to 1) | 0 | The level A must pass. A cable in B is added to it. |

## Panel

13 by 12 grid units.

- Time trace face
- Select: **Mode** (`mode`)
- Knob: **Threshold** (`threshold`)
- Knob: **Hysteresis** (`hysteresis`)
- Knob: **Width** (`width`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use Compare to turn a changing signal into a gate. Set **Threshold** to the level A must pass. A cable in B is added to Threshold, so B can move the level while Threshold shifts it, as a knob and a cable do on a filter's cutoff. With B unconnected, the level is Threshold alone. An assignment on Threshold moves the gate, but the picture draws the level at the knob's value.

- **Above** and **Below** are high while A is above the level, or below it.
- **Equal** is high while A and the level are the same value, within 0.00001, so a step that a Counter makes and the same value typed into a knob still match.
- **Window** is high while A is within Width of the level: the level is the centre, and the window reaches Width to each side. Width's range switch picks a fine window (0 to 0.1), a normal one (0 to 1), or a wide one (0 to 10).
- **Rises** gives one short pulse when A crosses above the level, and **Falls** one when A crosses below it. Use them to start an envelope at a crossing, not for as long as the signal stays past the level.

Hysteresis adds a small dead band, so a noisy signal near the threshold does not flicker the gate on and off. In Rises and Falls it means one pulse for each crossing, however noisy the signal.

In music, Compare lets one part of a patch answer another. An [Envelope follower](core.mod.envelope-follower.md) on a voice and Compare in Falls fire a second voice each time the first fades past a level. Compare in Below on a filter's envelope gives a gate while the filter is closed, so a [Pitch Quantiser](core.pitch.quantise.md) in On trigger mode changes the note only then, where the change cannot be heard. [Listening Voices](../../patch-library/patches/listening-voices.ron) does both.

To get a gate while a signal is rising, compare it with a slowed copy of itself: the signal on A, the same signal through a [Slew](core.level.slew.md) on B, in Above, with Threshold at 0. Leave Hysteresis at 0 here. While the signal falls slowly, the Slew follows it exactly, so A equals B, and with any Hysteresis the gate would stay high.

## Example patch

Triggers an envelope whenever an LFO rises above a fixed threshold.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "LFO Comparator"),
    modules: [
        PatchModule(id: 1, kind: "core.mod.lfo@1", params: {"rate": 2}),
        PatchModule(id: 2, kind: "core.logic.compare@1", params: {"mode": "Above", "threshold": 0.5, "hysteresis": 0.05}),
        PatchModule(id: 3, kind: "core.mod.envelope@1"),
        PatchModule(id: 4, kind: "core.osc.noise@1"),
        PatchModule(id: 5, kind: "core.level.amplifier@1"),
        PatchModule(id: 6, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "out"), to: (2, "a")),
        PatchCable(from: (2, "gate"), to: (3, "gate")),
        PatchCable(from: (4, "out"), to: (5, "in")),
        PatchCable(from: (3, "out"), to: (5, "level")),
        PatchCable(from: (5, "out"), to: (6, "in")),
    ],
)
```

## See also

- [Triggers and gates](../learn/triggers-and-gates.md)
- [Logic](core.logic.logic.md)
