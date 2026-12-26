# Audio In

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Brings a pair of channels from the selected audio input into the patch.

| | |
|---|---|
| ID | `core.io.audio-in` |
| Version | 1 |
| Family | Interface |
| Category | I/O |

## Inputs

None.

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Out** (`out`) | audio, stereo | bipolar | The selected input pair, scaled by gain and mute. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Pair** (`pair`) | 1-2, 3-4, 5-6, or 7-8 | 1-2 | The input channel pair to read. |
| **Gain** (`gain`) | 0 to 4 (shown as −∞ to +12.0 dB) | 0.0 dB | Scales the input level. |
| **Mute** (`mute`) | Off or On | Off | Fades the input to silence. |

## Panel

14 by 3 grid units.

- Select: **Pair** (`pair`)
- Light: **Active** (`active`): Lit when the selected input pair carries sound.
- Knob: **Gain** (`gain`)
- Toggle: **Mute** (`mute`)
- Level meter: **Out** (`out`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use Audio In to bring a microphone or instrument into a patch. Pick the pair your interface uses. Use headphones or keep the gain low to avoid feedback.

## Example patch

Connects the first input pair to the audio output.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Live input"),
    modules: [
        PatchModule(id: 1, kind: "core.io.audio-in@1"),
        PatchModule(id: 2, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "out"), to: (2, "in")),
    ],
)
```

## See also

- [Stereo cables](../learn/stereo-cables.md)
- [Output safety](../learn/output-safety.md)
