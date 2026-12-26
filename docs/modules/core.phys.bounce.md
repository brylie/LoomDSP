# Bounce

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

A ball that keeps a share of its height at each bounce. Its bounces come faster and faster until it rests.

| | |
|---|---|
| ID | `core.phys.bounce` |
| Version | 1 |
| Family | Modulation |
| Category | Physics |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **Drop** (`drop`) | gate | play gate | A rising edge drops the ball from the top, even in the middle of a bounce. With no cable, starting the transport drops it. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Height** (`height`) | modulation | unipolar | The ball's height, from 1 at the top to 0 on the floor. |
| **Bounce** (`bounce`) | gate | unipolar | Fires each time the ball hits the floor. |
| **End** (`end`) | gate | unipolar | Fires once when the ball comes to rest. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Fall** (`fall`) | 0.01 to 10 s, logarithmic | 0.5 s | How long the first fall from the top takes. Each arc after it is shorter. |
| **Keep** (`keep`) | 0 to 0.95 (shown as 0% to 95%) | 60% | At 60% each bounce reaches 60% of the last height. Each arc then lasts the square root of that share of the one before, so the bounces come faster. |

## Panel

6 by 3 grid units.

- Knob: **Fall** (`fall`)
- Knob: **Keep** (`keep`)
- Light: **Landed** (`landed`): Flashes each time the ball lands.

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

A ball dropped from the top bounces lower and faster each time until it rests. **Fall** is how long the first fall takes, and **Keep** is the share of height each bounce keeps. **Height** gives the curve, and **Bounce** fires at each landing, so a drum hit or an envelope can follow the ball. **End** fires once when the ball comes to rest.

With **Drop** unpatched, the ball drops when the transport starts. To bounce again and again, patch a clock to Drop: each rising edge drops the ball from the top. The timing follows the physics: each arc is shorter than the last by the same factor, so the hits speed up toward the end.

## Example patch

A tone that falls in pitch and plays a short note at each landing.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Bouncing Tone"),
    modules: [
        PatchModule(id: 1, kind: "core.clock.transport@1"),
        PatchModule(id: 2, kind: "core.phys.bounce@1", params: {"fall": 0.6, "keep": 0.7}),
        PatchModule(id: 3, kind: "core.mod.envelope@1", params: {"mode": "AD", "attack": 0.001, "decay": 0.08}),
        PatchModule(id: 4, kind: "core.level.depth-offset@1", params: {"depth": 0.2}),
        PatchModule(id: 5, kind: "core.osc.oscillator@1", label: Some("Sine")),
        PatchModule(id: 6, kind: "core.level.amplifier@1", params: {"gain": 0.3}),
        PatchModule(id: 7, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (2, "bounce"), to: (3, "gate")),
        PatchCable(from: (2, "height"), to: (4, "in")),
        PatchCable(from: (4, "out"), to: (5, "pitch")),
        PatchCable(from: (5, "out"), to: (6, "in")),
        PatchCable(from: (3, "out"), to: (6, "level")),
        PatchCable(from: (6, "out"), to: (7, "in")),
    ],
)
```

## See also

- [Living systems](../design/living-systems.md#bounce-mt-mod-05)
- [Envelope](core.mod.envelope.md)
