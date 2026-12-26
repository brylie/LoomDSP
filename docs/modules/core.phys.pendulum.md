# Pendulum

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Two arms hinged end to end, swinging under gravity. Released low they swing almost regularly; released high they tumble and never repeat.

| | |
|---|---|
| ID | `core.phys.pendulum` |
| Version | 1 |
| Family | Modulation |
| Category | Physics |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **Release** (`release`) | gate | play gate | A rising edge lifts both arms by the Lift and lets go, even mid-swing. With no cable, starting the transport releases them. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Angle 1** (`angle1`) | phase | unipolar | The inner arm's angle as a phase: 0.5 hangs straight down, and 0 and 1 meet at the top. |
| **Angle 2** (`angle2`) | phase | unipolar | The outer arm's angle as a phase: 0.5 hangs straight down, and 0 and 1 meet at the top. |
| **X** (`x`) | modulation | bipolar | Where the tip is across, from -1 at the left to 1 at the right. |
| **Y** (`y`) | modulation | bipolar | How high the tip is, from -1 hanging straight down to 1 straight up. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Rate** (`rate`) | 0.01 to 10 Hz, logarithmic | 0.5 Hz | How many small, slow swings it makes per second. A tumble takes its own time on top. |
| **Lift** (`lift`) | 0 to 1 (shown as 0% to 100%) | 75% | How high the arms are lifted before they are let go, as a share of a half turn. Low swings almost regularly; high tumbles. At 100% they start straight up and tip off at once. |
| **Friction** (`friction`) | 0 to 1 (shown as 0% to 100%) | 0% | How fast the swing dies away. At 0 it swings for ever; at 100% a small swing loses 98% of its size each swing. |

## Panel

12 by 15 grid units.

- State space face, with handles on **Lift** (`lift`)
- Knob: **Rate** (`rate`)
- Knob: **Lift** (`lift`)
- Knob: **Friction** (`friction`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Two arms hinged end to end swing under gravity. **Lift** sets how high they start: a little, and they sway almost regularly; high, and the outer arm flips over the top in a pattern that never repeats. **Rate** sets how many small swings it makes each second, and **Friction** lets the swing die away.

**Angle 1** and **Angle 2** are the two arms' angles as phases, with 0.5 hanging straight down, so they drive anything that takes a phase. **X** and **Y** are where the tip is. The picture shows the two arms as they swing, the white bob at the tip, and the path it leaves. Point at the picture, and a handle on the circle shows where the arms are let go from: drag it up or down to change **Lift**, then release them again to hear it.

With **Release** unpatched, the arms are let go when the transport starts. A clock patched to Release lets them go again on each rising edge. The same Lift always gives the same swing, so a wild melody plays the same every time ([chaos and sensitivity](../learn/chaos-and-sensitivity.md)).

## Example patch

A melody that rocks gently at low Lift and runs wild at high Lift. Try Lift at 20%, then at 90%.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Swinging Melody"),
    modules: [
        PatchModule(id: 1, kind: "core.clock.transport@1"),
        PatchModule(id: 2, kind: "core.phys.pendulum@1", params: {"rate": 0.4, "lift": 0.9}),
        PatchModule(id: 3, kind: "core.level.depth-offset@1", params: {"depth": 0.5}),
        PatchModule(id: 4, kind: "core.pitch.quantise@1"),
        PatchModule(id: 5, kind: "core.osc.oscillator@1", label: Some("Sine")),
        PatchModule(id: 6, kind: "core.level.amplifier@1", params: {"gain": 0.2}),
        PatchModule(id: 7, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (2, "angle2"), to: (3, "in")),
        PatchCable(from: (3, "out"), to: (4, "in")),
        PatchCable(from: (4, "out"), to: (5, "pitch")),
        PatchCable(from: (5, "out"), to: (6, "in")),
        PatchCable(from: (6, "out"), to: (7, "in")),
    ],
)
```

## See also

- [Living systems](../design/living-systems.md#pendulum-mt-mod-07)
- [Bounce](core.phys.bounce.md)
- [Chaos and sensitivity](../learn/chaos-and-sensitivity.md)
