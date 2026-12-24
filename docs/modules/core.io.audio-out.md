# Audio Out

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Sends a mono or stereo signal to the audio output.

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

None.

## Panel

- Level meter: **In** (`in`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Every patch you want to hear ends in Audio Out. It sends its input to the selected audio output.

A mono cable plays on both sides. A stereo cable keeps its two sides. The output stage protects your speakers before the sound leaves the app (see the output safety settings in Preferences).

## Example patch

Connects a sine oscillator directly to the stereo output.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Direct Output"),
    modules: [
        PatchModule(id: 1, kind: "core.osc.sine@1"),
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
