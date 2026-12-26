# Audio Out

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Sends a mono or stereo signal to the audio output, at the level you set.

| | |
|---|---|
| ID | `core.io.audio-out` |
| Version | 1 |
| Family | Interface |
| Category | I/O |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **In** (`in`) | audio, stereo | 0 | The signal to play. A mono cable plays on both sides. |

## Outputs

None.

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Level** (`level`) | 0 to 2 (shown as −∞ to +6.0 dB) | 0.0 dB | How loud this module plays, before output safety. At 0 dB the sound is unchanged. |

## Panel

- Level meter: **In** (`in`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Every patch you want to hear ends in Audio Out. It sends its input to the selected audio output.

A mono cable plays on both sides. A stereo cable keeps its two sides. To make the whole patch louder or quieter, set Level in the inspector. At 0 dB the sound is unchanged. The meter on the tile shows the level after it. The output stage protects your speakers before the sound leaves the app (see the output safety settings in Preferences).

## Example patch

Connects a sine oscillator directly to the stereo output.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Direct Output"),
    modules: [
        PatchModule(id: 1, kind: "core.osc.oscillator@1", label: Some("Sine")),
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
- [Stopping a stream without a click](../learn/stopping-a-stream.md)
