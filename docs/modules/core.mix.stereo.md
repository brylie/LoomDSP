# Stereo Mixer

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Adds four signals into a stereo mix, each with its own level, mute, and pan, which balances a stereo input. For a mix with no pan, use Mixer.

| | |
|---|---|
| ID | `core.mix.stereo` |
| Version | 1 |
| Family | Level and routing |
| Category | Mix |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **In 1** (`in1`) | audio, stereo | 0 | A signal to mix, mono or stereo. A mono cable is panned and a stereo cable is balanced. |
| **In 2** (`in2`) | audio, stereo | 0 | A signal to mix, mono or stereo. A mono cable is panned and a stereo cable is balanced. |
| **In 3** (`in3`) | audio, stereo | 0 | A signal to mix, mono or stereo. A mono cable is panned and a stereo cable is balanced. |
| **In 4** (`in4`) | audio, stereo | 0 | A signal to mix, mono or stereo. A mono cable is panned and a stereo cable is balanced. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Out** (`out`) | audio, stereo | bipolar | The stereo sum of the inputs, each times its level and placed by its pan, muted inputs silent. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Level 1** (`level1`) | 0 to 2 (shown as −∞ to +6.0 dB), fader taper | 0.0 dB | How loud this input is in the mix. |
| **Level 2** (`level2`) | 0 to 2 (shown as −∞ to +6.0 dB), fader taper | 0.0 dB | How loud this input is in the mix. |
| **Level 3** (`level3`) | 0 to 2 (shown as −∞ to +6.0 dB), fader taper | 0.0 dB | How loud this input is in the mix. |
| **Level 4** (`level4`) | 0 to 2 (shown as −∞ to +6.0 dB), fader taper | 0.0 dB | How loud this input is in the mix. |
| **Mute 1** (`mute1`) | Off or On | Off | Silences this input. The input fades out over 5 ms. |
| **Mute 2** (`mute2`) | Off or On | Off | Silences this input. The input fades out over 5 ms. |
| **Mute 3** (`mute3`) | Off or On | Off | Silences this input. The input fades out over 5 ms. |
| **Mute 4** (`mute4`) | Off or On | Off | Silences this input. The input fades out over 5 ms. |
| **Pan 1** (`pan1`) | -1 to 1 (shown as L 100% to R 100%) | Centre | Where this input sits between left and right. Pan for a mono cable, balance for a stereo cable. |
| **Pan 2** (`pan2`) | -1 to 1 (shown as L 100% to R 100%) | Centre | Where this input sits between left and right. Pan for a mono cable, balance for a stereo cable. |
| **Pan 3** (`pan3`) | -1 to 1 (shown as L 100% to R 100%) | Centre | Where this input sits between left and right. Pan for a mono cable, balance for a stereo cable. |
| **Pan 4** (`pan4`) | -1 to 1 (shown as L 100% to R 100%) | Centre | Where this input sits between left and right. Pan for a mono cable, balance for a stereo cable. |
| **Solo 1** (`solo1`) | Off or On | Off | While any input is soloed, only soloed inputs are heard. Mute still wins. Fades over 5 ms, as a mute does. |
| **Solo 2** (`solo2`) | Off or On | Off | While any input is soloed, only soloed inputs are heard. Mute still wins. Fades over 5 ms, as a mute does. |
| **Solo 3** (`solo3`) | Off or On | Off | While any input is soloed, only soloed inputs are heard. Mute still wins. Fades over 5 ms, as a mute does. |
| **Solo 4** (`solo4`) | Off or On | Off | While any input is soloed, only soloed inputs are heard. Mute still wins. Fades over 5 ms, as a mute does. |

## Panel

15 by 14 grid units.

- Fader: **Pan 1** (`pan1`)
- Fader: **Pan 2** (`pan2`)
- Fader: **Pan 3** (`pan3`)
- Fader: **Pan 4** (`pan4`)
- Fader: **Level 1** (`level1`)
- Fader: **Level 2** (`level2`)
- Fader: **Level 3** (`level3`)
- Fader: **Level 4** (`level4`)
- Toggle: **Mute 1** (`mute1`)
- Toggle: **Mute 2** (`mute2`)
- Toggle: **Mute 3** (`mute3`)
- Toggle: **Mute 4** (`mute4`)
- Toggle: **Solo 1** (`solo1`)
- Toggle: **Solo 2** (`solo2`)
- Toggle: **Solo 3** (`solo3`)
- Toggle: **Solo 4** (`solo4`)
- Level meter: **Out** (`out`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use the Stereo Mixer to bring up to four sounds together and give each one a place between left and right. For more than four, patch one mixer into another.

**Try this:** play the example patch and turn Pan 3. The hat moves across, and it stays as loud on the way. Then press Solo 1 to hear the kick alone.

## Example patch

Three drums across the stereo field: the kick in the centre and raised 3 dB, the snare a little left, and the hat to the right. This is the example patch [Panned Drums](../../patch-library/patches/panned-drums.ron).

```ron example
// A drum loop placed across the stereo field by the Stereo Mixer.
// This patch plays on its own. If the transport is stopped, turn on Run.
//
// Three Euclidean Rhythms follow the bar: the kick on every beat, the
// snare on beats 2 and 4, and the hat on the offbeat eighths. Each drum is
// mono, so its Pan knob places it: the kick in the centre, the snare a
// little left, and the hat to the right.
//
// A mono input in the centre is 3 dB lower on each side than through the
// Mixer, so the kick's level is raised to make up for it. Turn a Pan knob
// to move a drum. Patch a stereo cable into In 4 (nothing is patched there
// yet), such as a Join, and its Pan knob becomes a balance: it passes both
// sides at unity in the centre.
Patch(
    version: 1,
    metadata: Metadata(
        name: "Panned Drums",
        description: "A synthesised drum loop placed across the stereo field by the Stereo Mixer: the kick in the centre, the snare a little left, and the hat to the right.",
        authors: ["Kudelma contributors"],
        tags: ["drums", "stereo", "mixing"],
        license: "CC0-1.0",
        self_playing: true,
    ),
    modules: [
        // The patch transport: 120 BPM, 4/4, running.
        PatchModule(id: 1, kind: "core.clock.transport@1", position: Some((0.0, 1460.0))),
        // Kick: every beat.
        PatchModule(id: 2, kind: "core.gate.euclidean@1", label: Some("Kick"), params: {"hits": 4.0}, position: Some((0.0, -300.0))),
        PatchModule(id: 3, kind: "core.mod.envelope@1", label: Some("Kick level"), params: {"mode": "AD", "attack": 0.0005, "decay": 0.3, "curve": 0.6}, position: Some((360.0, -300.0))),
        PatchModule(id: 4, kind: "core.mod.envelope@1", label: Some("Kick pitch"), params: {"mode": "AD", "attack": 0.0005, "decay": 0.05, "curve": 0.6}, position: Some((360.0, -680.0))),
        PatchModule(id: 5, kind: "core.osc.oscillator@1", label: Some("Sine"), params: {"octave": -2.0}, position: Some((880.0, -680.0))),
        PatchModule(id: 6, kind: "core.level.amplifier@1", label: Some("Kick amp"), params: {"gain": 0.7}, position: Some((1180.0, -300.0))),
        // Snare: beats 2 and 4.
        PatchModule(id: 7, kind: "core.gate.euclidean@1", label: Some("Snare"), params: {"hits": 2.0, "rotation": 4.0}, position: Some((0.0, 280.0))),
        PatchModule(id: 8, kind: "core.mod.envelope@1", label: Some("Snare level"), params: {"mode": "AD", "attack": 0.0005, "decay": 0.14, "curve": 0.6}, position: Some((360.0, 280.0))),
        PatchModule(id: 9, kind: "core.osc.noise@1", params: {"seed": 7.0}, position: Some((880.0, 280.0))),
        PatchModule(id: 10, kind: "core.filter.multimode@2", label: Some("Snare tone"), params: {"cutoff": 1800.0, "resonance": 0.0923772}, position: Some((1180.0, 280.0))),
        PatchModule(id: 11, kind: "core.level.amplifier@1", label: Some("Snare amp"), params: {"gain": 0.6}, position: Some((1500.0, 280.0))),
        // Hat: the offbeat eighths.
        PatchModule(id: 12, kind: "core.gate.euclidean@1", label: Some("Hat"), params: {"hits": 4.0, "rotation": 2.0}, position: Some((0.0, 880.0))),
        PatchModule(id: 13, kind: "core.mod.envelope@1", label: Some("Hat level"), params: {"mode": "AD", "attack": 0.0005, "decay": 0.04, "curve": 0.6}, position: Some((360.0, 880.0))),
        PatchModule(id: 14, kind: "core.osc.noise@1", params: {"seed": 11.0}, position: Some((880.0, 880.0))),
        PatchModule(id: 15, kind: "core.filter.multimode@2", label: Some("Hat tone"), params: {"cutoff": 7000.0, "resonance": 0.0479128}, position: Some((1180.0, 880.0))),
        PatchModule(id: 16, kind: "core.level.amplifier@1", label: Some("Hat amp"), params: {"gain": 0.35}, position: Some((1500.0, 880.0))),
        // The mix: the kick centred at +3 dB, the snare 30% left, the hat
        // 60% right.
        PatchModule(id: 17, kind: "core.mix.stereo@1", params: {"level1": 1.41, "pan2": -0.3, "pan3": 0.6}, position: Some((1800.0, 280.0))),
        PatchModule(id: 18, kind: "core.io.audio-out@1", position: Some((2140.0, 280.0))),
    ],
    cables: [
        PatchCable(from: (2, "trigger"), to: (3, "gate")),
        PatchCable(from: (2, "trigger"), to: (4, "gate")),
        PatchCable(from: (5, "out"), to: (6, "in")),
        PatchCable(from: (3, "out"), to: (6, "level")),
        PatchCable(from: (7, "trigger"), to: (8, "gate")),
        PatchCable(from: (9, "out"), to: (10, "in")),
        PatchCable(from: (10, "band_pass"), to: (11, "in")),
        PatchCable(from: (8, "out"), to: (11, "level")),
        PatchCable(from: (12, "trigger"), to: (13, "gate")),
        PatchCable(from: (14, "out"), to: (15, "in")),
        PatchCable(from: (15, "high_pass"), to: (16, "in")),
        PatchCable(from: (13, "out"), to: (16, "level")),
        PatchCable(from: (6, "out"), to: (17, "in1")),
        PatchCable(from: (11, "out"), to: (17, "in2")),
        PatchCable(from: (16, "out"), to: (17, "in3")),
        PatchCable(from: (17, "out"), to: (18, "in")),
    ],
    modulation: [
        // The kick's pitch falls two octaves in its first 50 ms.
        PatchModulation(source: (4, "out"), target: (5, "tune"), depth: 0.25),
    ],
)
```

## Why it works this way

- **A mono sound in the centre is 3 dB lower on each side** than through the plain Mixer. Two speakers play it there, and one at the end of the knob. This way it sounds as loud in both places. Raise its level by 3 dB to match the plain Mixer.
- **A stereo sound is balanced, not panned.** It has its own left and right, so the centre changes nothing. The knob only turns down the side that you turn away from.
- **In mono, the centre gets louder.** If someone hears your mix on one speaker, a sound in the centre is 3 dB louder than one at a side. Check your mix in mono.
- **Mute wins over Solo.** An input that is muted stays silent when you solo it.

[Stereo cables](../learn/stereo-cables.md) explains the ideas, and the [design](../design/p1-modules.md#stereo-mixer-coremixstereo) has every rule.

## See also

- [Mixer](core.mix.mixer.md), when you do not need left and right
- [Pan](core.mix.pan.md), to place one sound
