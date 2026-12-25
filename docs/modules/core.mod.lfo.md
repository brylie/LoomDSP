# LFO

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

A slow wave: Free mode runs at a rate in Hz, Synced mode follows the bar phase, and a phase cable drives it in either mode. Its Wavetable shape reads a table from its list, with Position choosing the frame.

| | |
|---|---|
| ID | `core.mod.lfo` |
| Version | 1 |
| Family | Modulation |
| Category | Modulation source |
| Fills roles | [Modulator](core.role.modulator.md) |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **Phase** (`phase`) | phase | bar phase | The phase to follow. A cable here drives the LFO in either mode. With no cable, synced mode follows the bar phase. For a different phase per voice, take a free LFO's Phase through Phase Shift, with Voice Spread on its Offset. |
| **Reset** (`reset`) | gate | 0 | A rising gate restarts the wave from phase 0. While the LFO follows the bar or a cable, only its own copy restarts, and it goes on at the same speed. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Out** (`out`) | modulation | bipolar | The wave, from -1 to 1. |
| **Out +90°** (`out90`) | modulation | bipolar | The same wave a quarter cycle ahead. With Out on an XY scope, a sine draws a circle. |
| **Out +180°** (`out180`) | modulation | bipolar | Out half a cycle later. The same as Out inverted while Skew is 0, for the sine, the triangle, and the square. |
| **Out +270°** (`out270`) | modulation | bipolar | The same wave three quarters of a cycle ahead. With Out, Out +90°, and Out +180° it gives four evenly spaced copies, for a four-voice chorus. |
| **Phase** (`phase`) | phase | unipolar | The phase, from 0 to 1, that the wave is using. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Sync** (`sync`) | Free or Synced | Free | Free: run at the rate while the phase input has no cable. Synced: follow the phase input. |
| **Rate** (`rate`) | 0.01 to 50 Hz, logarithmic | 1 Hz | How many waves per second in free mode, while the phase input has no cable. An assignment on it speeds the wave up and slows it down. |
| **Cycles** (`cycles`) | 1 to 16, whole numbers | 1 | How many waves fit in one cycle of the phase input, in synced mode or with a cable in it. |
| **Shape** (`shape`) | Sine, Triangle, Ramp up, Ramp down, Square, or Wavetable | Sine | The wave: sine, triangle, ramp up, ramp down, square, or the table, read at Position. |
| **Amount** (`amount`) | -1 to 1 | 1 | How much of the wave the four wave outputs give. Below 0 turns it upside down; 0 leaves a flat line at Offset. |
| **Offset** (`offset`) | -1 to 1 | 0 | Added to the four wave outputs after Amount. Amount 0.5 and Offset 0.5 give a wave from 0 to 1. Nothing is clipped. |
| **Position** (`position`) | 0 to 1 | 0 | Which frame of the table plays: 0 is the first, 1 the last, and between them two neighbours are mixed. |
| **Skew** (`skew`) | -1 to 1 (shown as −100% to 100%) | 0% | Where the peak falls in the cycle. 0 is even; below 0 the wave rises faster and falls slower, above 0 the reverse. A triangle becomes a ramp at the ends, and a square becomes a pulse of another width. At fast rates the ends are held back a little, so the steep side stays a slope. |

## Panel

17 by 12 grid units.

- Waveform face, with handles on **Offset** (`offset`), **Amount** (`amount`), **Skew** (`skew`)
- Select: **Sync** (`sync`)
- Select: **Shape** (`shape`)
- Number: **Rate** (`rate`)
- Number: **Cycles** (`cycles`)
- Number: **Amount** (`amount`)
- Number: **Offset** (`offset`)
- Number: **Skew** (`skew`)
- Number: **Position** (`position`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use LFO for slow, repeating movement: vibrato on a pitch, tremolo on a level, or a sweep on a filter cutoff.

In free mode it runs at Rate, in waves per second. In synced mode it follows a phase input, by default the bar phase, so its waves fit the tempo: Cycles sets how many waves fit in one cycle of the phase input. With Phase unconnected that is one bar; with a cable on Phase it is one cycle of that signal. A cable on Phase drives the LFO in free mode too, Cycles included, and when you pull it the wave runs on at Rate from where it was. Out +90°, Out +180°, and Out +270° are the same wave a quarter, a half, and three quarters of a cycle ahead. Out and Out +90° of a sine give a quadrature pan, or a circle on an XY scope.

The Wavetable shape reads a table from the LFO's Table list, the same tables as the Wavetable oscillator, one cycle per wave. Position chooses the frame, and the panel's readout names the table and the frames it reads between. Use it for a movement no other shape gives, such as a wave that changes as it repeats when Position is modulated.

A rising gate on Reset starts the wave again from phase 0 on that frame, so each note meets the wave at the same place. It works in every mode. While the LFO follows the bar or a cable, the wave starts on the reset and goes on at that speed, and the phase it follows does not move. When the song returns to bar 1, a synced LFO is in line with the bar again. In a polyphonic patch, cable MIDI Note's gate to Reset and each voice restarts on its own note.

To give each voice its own place in the cycle, run a second LFO from this one's phase:

- Step 1: Set this LFO to Free, and cable its Phase output to Phase Shift's Phase input.
- Step 2: Cable MIDI Note's gate to Voice Spread's input, and set Voice Spread to Series, with an amount of (N - 1)/N for N voices: 0.875 for 8.
- Step 3: Cable Voice Spread's output to Phase Shift's Offset.
- Step 4: Cable Phase Shift's output to the second LFO's Phase input.

Voice Spread needs a cable of 8 voices to know there are 8, and the gate is one. It adds its offset to what is on its input. A gate is 0 or 1, and 1 is a whole cycle, which Phase Shift wraps away. So pressing or releasing a key never moves a voice's wave. The example patch `lfo-phase-spread.ron` is built this way, with 8 voices an eighth of a cycle apart.

## Example patch

Applies slow sine modulation to filter cutoff. A Depth and Offset sets the depth first: the cutoff input adds pitch, 0.1 per octave, so a depth of 0.05 sweeps half an octave each way.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Filter LFO"),
    modules: [
        PatchModule(id: 1, kind: "core.mod.lfo@1", params: {"sync": "Free", "rate": 0.5, "shape": "Sine"}),
        PatchModule(id: 2, kind: "core.osc.oscillator@1", label: Some("Saw"), params: {"shape": "Saw"}),
        PatchModule(id: 3, kind: "core.filter.multimode@2", params: {"cutoff": 1200, "resonance": 0.0765223}),
        PatchModule(id: 4, kind: "core.io.audio-out@1"),
        PatchModule(id: 5, kind: "core.level.depth-offset@1", params: {"depth": 0.05}),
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
- [Modulation patch](../../patch-library/patches/modulation.ron)
