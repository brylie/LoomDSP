# LFO

<!-- Generated from the module's descriptor by `loom modules --markdown`. Edit the descriptor, not this part. -->

A slow wave. Free mode runs at a rate in Hz, synced mode follows the bar phase, and a cable in the phase input drives it in either mode.

| | |
|---|---|
| ID | `loom.mod.lfo` |
| Version | 1 |
| Family | Modulation |
| Category | Modulation source |
| Fills roles | [Modulator](loom.role.modulator.md) |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **Phase** (`phase`) | phase | bar phase | The phase to follow. A cable here drives the LFO in either mode. With no cable, synced mode follows the bar phase. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Out** (`out`) | modulation | bipolar | The wave, from -1 to 1. |
| **Out +90°** (`out90`) | modulation | bipolar | The same wave a quarter cycle ahead. With Out on an XY scope, a sine draws a circle. |
| **Phase** (`phase`) | phase | unipolar | The phase, from 0 to 1, that the wave is using. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Sync** (`sync`) | Free or Synced | Free | Free: run at the rate while the phase input has no cable. Synced: follow the phase input. |
| **Rate** (`rate`) | 0.01 to 50 Hz, logarithmic | 1 Hz | How many waves per second in free mode, while the phase input has no cable. |
| **Cycles** (`cycles`) | 1 to 16, whole numbers | 1 | How many waves fit in one cycle of the phase input, in synced mode or with a cable in it. |
| **Shape** (`shape`) | Sine, Triangle, Ramp up, Ramp down, or Square | Sine | The wave: sine, triangle, ramp up, ramp down, or square. |

## Panel

15 by 10 grid units.

- Shape preview: **Wave** (`out`) (read-only)
- Select: **Sync** (`sync`)
- Select: **Shape** (`shape`)
- Knob: **Rate** (`rate`)
- Number: **Cycles** (`cycles`)

<!-- Hand-written notes go below this line. `loom modules --markdown` keeps them. -->

## When to use it

Use LFO for slow, repeating movement: vibrato on a pitch, tremolo on a level, or a sweep on a filter cutoff.

In free mode it runs at Rate, in waves per second. In synced mode it follows a phase input, by default the bar phase, so its waves fit the tempo: Cycles sets how many waves fit in one cycle of the phase input. With Phase unconnected that is one bar; with a cable on Phase it is one cycle of that signal. A cable on Phase drives the LFO in free mode too, Cycles included, and when you pull it the wave runs on at Rate from where it was. Out +90 is the same wave a quarter cycle ahead.

## Example patch

Applies slow sine modulation to filter cutoff. A Scale sets the depth first: the cutoff input adds pitch, 0.1 per octave, so a factor of 0.05 sweeps half an octave each way.

```ron
Patch(
    version: 1,
    metadata: Metadata(name: "Filter LFO"),
    modules: [
        PatchModule(id: 1, kind: "loom.mod.lfo@1", params: {"sync": 0, "rate": 0.5, "shape": 0}),
        PatchModule(id: 2, kind: "loom.osc.saw@1"),
        PatchModule(id: 3, kind: "loom.filter.multimode@1", params: {"cutoff": 1200, "resonance": 0.3}),
        PatchModule(id: 4, kind: "loom.io.audio-out@1"),
        PatchModule(id: 5, kind: "loom.level.factor-offset@1", params: {"factor": 0.05}),
    ],
    cables: [
        PatchCable(from: (1, "out"), to: (5, "in")),
        PatchCable(from: (5, "out"), to: (3, "cutoff")),
        PatchCable(from: (2, "out"), to: (3, "in")),
        PatchCable(from: (3, "lowpass"), to: (4, "in")),
    ],
)
```

## See also

- [Modulation without cables](../learn/modulation-without-cables.md)
- [Modulation patch](../../examples/patches/modulation.ron)
