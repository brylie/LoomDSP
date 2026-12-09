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
| **Phase** (`phase`) | phase | bar phase | The phase to follow. A cable here drives the LFO in either mode. With no cable, synced mode follows the bar phase. For a different phase per voice, take a free LFO's Phase through Phase Shift, with Voice Spread on its Offset. |
| **Reset** (`reset`) | gate | 0 | A rising gate restarts the wave from phase 0. It acts only in Free mode, with no cable on Phase. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Out** (`out`) | modulation | bipolar | The wave, from -1 to 1. |
| **Out +90°** (`out90`) | modulation | bipolar | The same wave a quarter cycle ahead. With Out on an XY scope, a sine draws a circle. |
| **Out +180°** (`out180`) | modulation | bipolar | The same wave half a cycle ahead. For the sine, the triangle, and the square it is Out inverted. |
| **Out +270°** (`out270`) | modulation | bipolar | The same wave three quarters of a cycle ahead. With Out, Out +90°, and Out +180° it gives four evenly spaced copies, for a four-voice chorus. |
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

In free mode it runs at Rate, in waves per second. In synced mode it follows a phase input, by default the bar phase, so its waves fit the tempo: Cycles sets how many waves fit in one cycle of the phase input. With Phase unconnected that is one bar; with a cable on Phase it is one cycle of that signal. A cable on Phase drives the LFO in free mode too, Cycles included, and when you pull it the wave runs on at Rate from where it was. Out +90°, Out +180°, and Out +270° are the same wave a quarter, a half, and three quarters of a cycle ahead. Out and Out +90° of a sine give a quadrature pan, or a circle on an XY scope.

A rising gate on Reset starts the wave again from phase 0 on that frame, so each note meets the wave at the same place. It works in free mode with no cable on Phase, where the LFO makes its own phase. In a polyphonic patch, cable MIDI Note's gate to Reset and each voice restarts on its own note.

To give each voice its own place in the cycle, run a second LFO from this one's phase:

- Step 1: Set this LFO to Free, and cable its Phase output to Phase Shift's Phase input.
- Step 2: Cable MIDI Note's gate to Voice Spread's input, and set Voice Spread to Series, with an amount of (N - 1)/N for N voices: 0.875 for 8.
- Step 3: Cable Voice Spread's output to Phase Shift's Offset.
- Step 4: Cable Phase Shift's output to the second LFO's Phase input.

Voice Spread needs a cable of 8 voices to know there are 8, and the gate is one. It adds its offset to what is on its input. A gate is 0 or 1, and 1 is a whole cycle, which Phase Shift wraps away. So pressing or releasing a key never moves a voice's wave. The example patch `lfo-phase-spread.ron` is built this way, with 8 voices an eighth of a cycle apart.

## Example patch

Applies slow sine modulation to filter cutoff. A Scale sets the depth first: the cutoff input adds pitch, 0.1 per octave, so a factor of 0.05 sweeps half an octave each way.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Filter LFO"),
    modules: [
        PatchModule(id: 1, kind: "loom.mod.lfo@1", params: {"sync": 0, "rate": 0.5, "shape": 0}),
        PatchModule(id: 2, kind: "loom.osc.saw@1"),
        PatchModule(id: 3, kind: "loom.filter.multimode@2", params: {"cutoff": 1200, "resonance": 0.0765223}),
        PatchModule(id: 4, kind: "loom.io.audio-out@1"),
        PatchModule(id: 5, kind: "loom.level.factor-offset@1", params: {"factor": 0.05}),
    ],
    cables: [
        PatchCable(from: (1, "out"), to: (5, "in")),
        PatchCable(from: (5, "out"), to: (3, "cutoff")),
        PatchCable(from: (2, "out"), to: (3, "in")),
        PatchCable(from: (3, "low_pass"), to: (4, "in")),
    ],
)
```

## See also

- [Modulation without cables](../learn/modulation-without-cables.md)
- [Modulation patch](../../examples/patches/modulation.ron)
