# Phaser

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Sweeps a chain of all-pass stages and mixes it with the dry sound, so notches move up and down through it.

| | |
|---|---|
| ID | `core.fx.phaser` |
| Version | 1 |
| Family | Filters and effects |
| Category | Effect |
| Fills roles | [Effect](core.role.effect.md) |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **In** (`in`) | audio, stereo | 0 | The sound to phase. |
| **Phase** (`phase`) | phase | own phase | The sweep's phase. With nothing patched, the module's own phase at Rate or Note length. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Out** (`out`) | audio, stereo | bipolar | The dry sound and the swept stages, mixed. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Stages** (`stages`) | 2, 4, 6, 8, 10, or 12 | 4 | How many all-pass stages: each two make one notch. |
| **Rate mode** (`rate_mode`) | Hertz or Notes | Hertz | Whether the sweep's rate is set in hertz or as a note at the tempo. |
| **Rate** (`rate`) | 0.01 to 10 Hz, logarithmic | 0.5 Hz | How many sweeps a second. |
| **Note length** (`note`) | 4 bars, 4 bars dotted, 4 bars triplet, 2 bars, 2 bars dotted, 2 bars triplet, 1 bar, 1 bar dotted, 1 bar triplet, 1/2, 1/2 dotted, 1/2 triplet, 1/4, 1/4 dotted, 1/4 triplet, 1/8, 1/8 dotted, 1/8 triplet, 1/16, 1/16 dotted, 1/16 triplet, 1/32, 1/32 dotted, or 1/32 triplet | 1 bar | How long one sweep lasts, as a note at the tempo. |
| **Centre** (`centre`) | 100 to 5000 Hz, logarithmic | 800 Hz | The stages' frequency in the middle of the sweep. |
| **Depth** (`depth`) | 0 to 4 oct | 2 oct | How far the sweep moves above and below Centre. |
| **Feedback** (`feedback`) | -0.9 to 0.9 (shown as −90% to 90%) | 50% | How much of the stages' output comes back to their input: ringing peaks between the notches. Far below 0 the peaks are where the notches were. |
| **Stereo offset** (`stereo_offset`) | 0 to 180 ° | 90 ° | How far the right side's sweep runs ahead of the left's. |
| **Mix** (`mix`) | 0 to 1 (shown as 0% to 100%) | 50% | How much of the swept stages: half gives the deepest notches. |
| **Output** (`output`) | 0 to 3.981072 (shown as −∞ to +12.0 dB) | 0.0 dB | The level of the mixed sound. |

## Panel

22 by 6 grid units.

- Select: **Stages** (`stages`)
- Select: **Rate mode** (`rate_mode`)
- Select: **Note length** (`note`)
- Knob: **Rate** (`rate`)
- Knob: **Centre** (`centre`)
- Knob: **Depth** (`depth`)
- Knob: **Feedback** (`feedback`)
- Knob: **Stereo offset** (`stereo_offset`)
- Knob: **Mix** (`mix`)
- Knob: **Output** (`output`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## What it does

The Phaser runs the sound through a chain of all-pass stages, which pass every frequency at full level but turn its phase, and mixes the result with the dry sound. Where the chain has turned a frequency by half a cycle, the two cancel, and there is a notch. A sweep moves the stages' frequency, so the notches move up and down through the sound. The [design](../design/phaser.md) has every rule, and [Phasing and flanging](../learn/phasing-and-flanging.md) explains the ideas.

## The controls

- **Stages**: each two stages make one notch, so 4 stages make 2 notches and 12 make 6. More notches is a denser, more liquid sound.
- **Centre** and **Depth**: the sweep moves the stages' frequency Depth octaves above and below Centre.
- **Rate**, or **Note length** in Notes: how fast it sweeps. In Notes the sweep follows the transport, so it lines up with bar 1 and holds while the transport is stopped.
- **Feedback**: sends the chain's output back into it. Sharp peaks grow between the notches and the sound rings, while the notches get less deep: at 50% Mix they are deepest at 0. Near 90% a peak can be up to 20 dB louder than the sound that goes in, so turn Output down. A negative value fills the notches, and near -90% the peaks are where the notches were, which gives a hollower sound.
- **Stereo offset**: how far ahead the right side's sweep runs, so the notches on the two sides move apart and the sound turns around the head. A mono cable in gives a stereo cable out.
- **Mix**: 50% gives the deepest notches. At 100% there are no notches, only a change of phase.

## The Phase input

With nothing in **Phase**, the module runs its own sweep. A cable in Phase sets the sweep instead, a sine of the cable's phase: cable one LFO's Phase to two Phasers and they sweep together.

## Example patch

A saw pad through a Phaser sweeping once every two bars, with the transport running.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Phased Saw"),
    modules: [
        PatchModule(id: 1, kind: "core.io.midi-note@1"),
        PatchModule(id: 2, kind: "core.osc.oscillator@1", label: Some("Saw"), params: {"shape": "Saw"}),
        PatchModule(id: 3, kind: "core.mod.envelope@1"),
        PatchModule(id: 4, kind: "core.level.amplifier@1", params: {"gain": 0.5}),
        PatchModule(id: 5, kind: "core.fx.phaser@1", params: {"stages": "6", "rate_mode": "Notes", "note": "2 bars", "feedback": 0.6}),
        PatchModule(id: 6, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "pitch"), to: (2, "pitch")),
        PatchCable(from: (1, "gate"), to: (3, "gate")),
        PatchCable(from: (2, "out"), to: (4, "in")),
        PatchCable(from: (3, "out"), to: (4, "level")),
        PatchCable(from: (4, "out"), to: (5, "in")),
        PatchCable(from: (5, "out"), to: (6, "in")),
    ],
)
```

## See also

- [Phasing and flanging](../learn/phasing-and-flanging.md)
- [All-Pass Stage](core.filter.all-pass-stage.md), one stage, for building a phaser by hand
