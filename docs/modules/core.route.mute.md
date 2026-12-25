# Mute

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Silences a signal while its button is on, with a fade out and a fade in so it never clicks. While a cable is in the gate, the gate decides instead.

| | |
|---|---|
| ID | `core.route.mute` |
| Version | 1 |
| Family | Level and routing |
| Category | Route |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **In** (`in`) | audio | 0 | The signal to pass or silence. |
| **Mute gate** (`gate`) | gate | 0 | While a cable is in it, the gate decides over the button: high mutes, low plays. Pulled, the button decides again. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Out** (`out`) | audio | bipolar | The signal, or silence while muted, faded between the two. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Mute** (`mute`) | Off or On | Off | Silences the signal. While a cable is in the gate, the gate decides instead. |
| **Fade out** (`fade_out`) | 0, or 1 ms to 30 s, logarithmic | 0.005 s | The time a mute takes to fade the signal out to silence. At 0 it is instant, which clicks on audio. |
| **Fade in** (`fade_in`) | 0, or 1 ms to 30 s, logarithmic | 0.005 s | The time the signal takes to fade back in when the mute ends. At 0 it is instant, which clicks on audio. |

## Panel

11 by 3 grid units.

- Toggle: **Mute** (`mute`)
- Knob: **Fade out** (`fade_out`)
- Knob: **Fade in** (`fade_in`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use it to silence a part on stage without a click. The button mutes by hand. While a cable is in the **Mute gate**, the gate decides instead: high mutes and low plays, so a sequencer or an LFO can mute on time. The button then shows whether the gate mutes now, and takes no press. Pull the cable and the button decides again, as with Transport's **Run**.

**Fade out** and **Fade in** set each direction on its own, from 0 to 30 s. Both are 5 ms by default, long enough that nothing clicks and short enough to sound instant. Set a quick fade out and a long fade in for a cut that swells back. The gain follows a quarter sine, so a fade in is heard at once and ends with no corner. A change part way through a fade turns back from where it is, with no jump. At 0 the change is instant and clicks on audio, which suits chopping a signal with a fast gate. While the signal is fully muted, the output is exactly 0.

## Example patch

A saw that an LFO mutes for part of each cycle: it cuts quickly and swells back over 0.1 s.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Muted by an LFO"),
    modules: [
        PatchModule(id: 1, kind: "core.osc.oscillator@1", label: Some("Saw"), params: {"shape": "Saw"}),
        PatchModule(id: 2, kind: "core.mod.lfo@1", params: {"rate": 2.0}),
        PatchModule(id: 3, kind: "core.route.mute@1", params: {"fade_in": 0.1}),
        PatchModule(id: 4, kind: "core.level.amplifier@1", params: {"gain": 0.25}),
        PatchModule(id: 5, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "out"), to: (3, "in")),
        PatchCable(from: (2, "out"), to: (3, "gate")),
        PatchCable(from: (3, "out"), to: (4, "in")),
        PatchCable(from: (4, "out"), to: (5, "in")),
    ],
)
```

## See also

- [Mixer](core.mix.mixer.md)
- [Triggers and gates](../learn/triggers-and-gates.md)
