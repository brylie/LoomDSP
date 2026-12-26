# LFO

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

A slow wave, from 50 a second to one in 7 days, or a note length at the tempo, or driven by a phase cable. Its Wavetable shape reads a table from its list, with Position choosing the frame.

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
| **Phase** (`phase`) | phase | own phase | The phase to follow. A cable here drives the LFO in every mode. To follow another clock, patch it into Clock to Phase, and its Phase here. With nothing patched, the LFO's own phase, by Rate mode. For a different phase per voice, take an LFO's Phase through Phase Shift, with Voice Spread on its Offset. |
| **Reset** (`reset`) | gate | 0 | A rising gate restarts the wave: from Start in Hertz and Time, and from phase 0 while the LFO follows the tempo or a cable. Then only its own copy restarts, and it goes on at the same speed. |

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
| **Rate mode** (`rate_mode`) | Hertz, Time, or Notes | Hertz | How the wave's speed is set while the phase input has no cable: waves a second, the time one wave lasts, or a note length at the tempo. |
| **Rate** (`rate`) | 0.01 to 50 Hz, logarithmic | 1 Hz | How many waves a second. An assignment on it speeds the wave up and slows it down. |
| **Time** (`time`) | 60 to 604800 s, logarithmic | 600 s | How long one wave lasts, from a minute to 7 days. When the patch opens, the wave begins at Start. |
| **Note length** (`note`) | 4 bars, 4 bars dotted, 4 bars triplet, 2 bars, 2 bars dotted, 2 bars triplet, 1 bar, 1 bar dotted, 1 bar triplet, 1/2, 1/2 dotted, 1/2 triplet, 1/4, 1/4 dotted, 1/4 triplet, 1/8, 1/8 dotted, 1/8 triplet, 1/16, 1/16 dotted, 1/16 triplet, 1/32, 1/32 dotted, or 1/32 triplet | 1 bar | How long the wave lasts, as a note at the tempo. Cycles fits more waves into it. |
| **Cycles** (`cycles`) | 1 to 16, whole numbers | 1 | How many waves fit in one note length, or in one cycle of the phase input with a cable in it. |
| **Start** (`start`) | 0 to 1 (shown as 0% to 100%) | 0% | Where in its cycle the wave begins: when the patch opens, and at a reset. Turning it does not move a wave that runs. |
| **Shape** (`shape`) | Sine, Triangle, Ramp up, Ramp down, Square, or Wavetable | Sine | The wave: sine, triangle, ramp up, ramp down, square, or the table, read at Position. |
| **Amount** (`amount`) | -1 to 1 | 1 | How much of the wave the four wave outputs give. Below 0 turns it upside down; 0 leaves a flat line at Offset. |
| **Offset** (`offset`) | -1 to 1 | 0 | Added to the four wave outputs after Amount. Amount 0.5 and Offset 0.5 give a wave from 0 to 1. Nothing is clipped. |
| **Position** (`position`) | 0 to 1 | 0 | Which frame of the table plays: 0 is the first, 1 the last, and between them two neighbours are mixed. |
| **Skew** (`skew`) | -1 to 1 (shown as −100% to 100%) | 0% | Where the peak falls in the cycle. 0 is even; below 0 the wave rises faster and falls slower, above 0 the reverse. A triangle becomes a ramp at the ends, and a square becomes a pulse of another width. At fast rates the ends are held back a little, so the steep side stays a slope. |

## Panel

19 by 12 grid units.

- Waveform face, with handles on **Offset** (`offset`), **Amount** (`amount`), **Skew** (`skew`)
- Select: **Rate mode** (`rate_mode`)
- Select: **Note length** (`note`)
- Select: **Shape** (`shape`)
- Number: **Rate** (`rate`)
- Number: **Time** (`time`)
- Number: **Cycles** (`cycles`)
- Number: **Amount** (`amount`)
- Number: **Offset** (`offset`)
- Number: **Skew** (`skew`)
- Number: **Position** (`position`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use LFO for slow, repeating movement: vibrato on a pitch, tremolo on a level, or a sweep on a filter cutoff.

**Rate mode** sets how fast the wave goes:

- **Hertz** runs at Rate, in waves per second.
- **Time** makes one wave last from a minute to 7 days, for a change so slow that nobody hears it move. Type a time as you say it, such as "3 h 20 min". The wave begins when the patch opens, and Panic leaves it where it is.
- **Notes** follows the tempo. One wave fills the Note length, which can be dotted or a triplet. Cycles fits more waves into it, such as 5 waves to a bar.

A cable on Phase drives the LFO in every mode. Cycles then sets how many waves fit in one cycle of that signal, and when you pull the cable in Hertz or Time, the wave runs on from where it was.

Out +90°, Out +180°, and Out +270° are the same wave a quarter, a half, and three quarters of a cycle ahead. Out and Out +90° of a sine give a quadrature pan, or a circle on an XY scope.

The Wavetable shape reads a table from the LFO's Table list, the same tables as the Wavetable oscillator, one cycle per wave. Position chooses the frame, and the panel's readout names the table and the frames it reads between. Use it for a movement no other shape gives, such as a wave that changes as it repeats when Position is modulated.

A rising gate on Reset starts the wave again on that frame, from Start in Hertz and Time, so each note meets the wave at the same place. It works in every mode. While the LFO follows the tempo or a cable, the wave starts on the reset and goes on at that speed, and the phase it follows does not move. When the song returns to bar 1, an LFO in Notes is in line with the bar again. In a polyphonic patch, cable MIDI Note's gate to Reset and each voice restarts on its own note.

To give each voice its own place in the cycle, run a second LFO from this one's phase:

- Step 1: Cable its Phase output to Phase Shift's Phase input.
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
        PatchModule(id: 1, kind: "core.mod.lfo@1", params: {"rate": 0.5, "shape": "Sine"}),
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
