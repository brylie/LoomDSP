# Chaos Steps

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Applies the logistic map, an iterated map, once per cycle of its phase and holds each new value. Chaos moves it from one settled value, through cycles of 2, 4, and 8, into chaos.

| | |
|---|---|
| ID | `core.pattern.chaos-steps` |
| Version | 1 |
| Family | Modulation |
| Category | Pattern |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **Phase** (`phase`) | phase | own phase | The map takes one step each time the phase wraps. With no cable, it runs its own phase at Rate. A cable replaces it. |
| **Reset** (`reset`) | gate | transport reset | A rising edge puts the value back at Start, so the same run plays again. With no cable, the transport's return to bar 1 resets it. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Out** (`out`) | modulation | unipolar | The value after the last step, from 0 to 1. It holds between steps. |
| **Previous** (`previous`) | modulation | unipolar | The value before the last step. Against Out it draws the map's return map: the parabola, or the few points of a cycle. |
| **Step** (`step`) | gate | unipolar | Fires at each step of the map. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Rate** (`rate`) | 0.01 to 20 Hz, logarithmic | 2 Hz | The own phase's rate: one step per cycle. Ignored while a phase cable is connected. |
| **Chaos** (`chaos`) | 0 to 1 (shown as 0% to 100%) | 100% | The map's r, from 2.8 to 4. Below 17% the value settles; from there it cycles through 2, 4, and 8 values; from about 64% it is chaotic. |
| **Start** (`start`) | 0 to 1 | 0.5 | Where Reset puts the value. Kept just off 0 and 1, where the map would stay for ever. |

## Panel

12 by 15 grid units.

- State space face, with handles on **Chaos** (`chaos`)
- Knob: **Rate** (`rate`)
- Knob: **Chaos** (`chaos`)
- Knob: **Start** (`start`)
- Light: **Step** (`step`): Flashes at each step of the map.

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

One line of arithmetic, applied again and again, can settle, repeat, or never repeat. Each time its phase wraps, Chaos Steps applies the logistic map to its value and holds the result on **Out** until the next step. **Step** fires with each new value.

**Chaos** is the only control that changes the character. At 0% the value settles on one number, 1 − 1/r with r = 2.8, about 0.64, and stays. Raise Chaos past about 17% (r = 3) and the value splits into a cycle of 2: a two-note riff. Past about 54% it splits again into 4, then 8, then, from about 64%, it never repeats. At 100% it wanders over the whole range from 0 to 1. Between the cycles and chaos there are narrow windows where a cycle comes back, such as a cycle of 3 near 86% (r = 3.83).

**Previous** is the value before the last step. The picture plots each value against the next: the return map. The bright hump is the map itself, and the grey diagonal is where a value would be its own next. The staircase between them is the last 32 steps: up or down to the hump for the next value, then across to the diagonal, again and again. A settled value is a single point, a cycle of 4 is a closed path that touches the hump at four points, and chaos fills the square. Drag the bar on top of the hump to change **Chaos**.

**Start** is where **Reset** puts the value. With no cable, the transport's return to bar 1 resets it, so the same run plays from the top every time. With **Phase** unpatched, the map steps at **Rate**. Patch a clock's beat phase in to step it once per beat.

To make a note only when the value rises, patch **Out** into a Slope Detector and use its **Rising** gate.

## Example patch

A melody from the map, one note per step, with a short envelope on each.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Logistic Riff"),
    modules: [
        PatchModule(id: 1, kind: "core.clock.transport@1"),
        PatchModule(id: 2, kind: "core.pattern.chaos-steps@1", params: {"rate": 4.0, "chaos": 0.6}),
        PatchModule(id: 3, kind: "core.level.depth-offset@1", params: {"depth": 0.2}),
        PatchModule(id: 4, kind: "core.pitch.quantise@1"),
        PatchModule(id: 5, kind: "core.osc.oscillator@1", label: Some("Sine")),
        PatchModule(id: 6, kind: "core.mod.envelope@1", params: {"mode": "AD", "attack": 0.005, "decay": 0.2}),
        PatchModule(id: 7, kind: "core.level.amplifier@1", params: {"gain": 0.3}),
        PatchModule(id: 8, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (2, "out"), to: (3, "in")),
        PatchCable(from: (3, "out"), to: (4, "in")),
        PatchCable(from: (4, "out"), to: (5, "pitch")),
        PatchCable(from: (2, "step"), to: (6, "gate")),
        PatchCable(from: (5, "out"), to: (7, "in")),
        PatchCable(from: (6, "out"), to: (7, "level")),
        PatchCable(from: (7, "out"), to: (8, "in")),
    ],
)
```

At Chaos 60% (r = 3.52) the map is in its cycle of 4, so the riff repeats every four notes.

## See also

- [Living systems](../design/living-systems.md#iterated-map-mt-mod-11)
- [Attractor](core.pattern.attractor.md)
- [Slope Detector](core.mod.slope.md)
