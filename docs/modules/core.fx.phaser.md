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
- Two-way box: **Rate mode** (`rate_mode`)
- Select: **Note length** (`note`)
- Knob: **Rate** (`rate`)
- Knob: **Centre** (`centre`)
- Knob: **Depth** (`depth`)
- Knob: **Feedback** (`feedback`)
- Knob: **Stereo offset** (`stereo_offset`)
- Knob: **Mix** (`mix`)
- Knob: **Output** (`output`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use the Phaser to make a held sound swirl. It cuts a few narrow notches into the sound and moves them up and down. It works best on sounds with a lot in them, such as a saw pad or noise.

**Try this:** hold a chord of saws and turn Feedback up. Peaks grow between the notches, and the sweep begins to ring. Then turn Feedback far below 0, for a hollower sound.

## Example patch

A saw pad, swept once every two bars. Start the transport to hear the sweep move.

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

## Why it works this way

- **The notches come from the mix.** The stages change no level. They only turn each frequency's phase. Where a frequency is turned by half a cycle, it cancels the dry sound, and there is a notch. So 50% Mix gives the deepest notches, and 100% gives none.
- **Each two stages make one notch.** More stages give a denser, more liquid sound.
- **Feedback does not make the notches deeper.** It makes the peaks between them higher, by up to 20 dB at 90%. Turn Output down there.
- **In Notes, the sweep stops with the transport.** It follows the bars, so it always lines up with bar 1.
- **One LFO can sweep two Phasers.** Cable its Phase into the Phase input of both, and they move together.

[Phasing and flanging](../learn/phasing-and-flanging.md) explains the ideas, and the [design](../design/phaser.md) has every rule.

## See also

- [LFO](core.mod.lfo.md), to sweep it from a cable
- [All-Pass Stage](core.filter.all-pass-stage.md), one stage, for building a phaser by hand
