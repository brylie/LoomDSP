# Keyboard

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

A piano keyboard on the tile. Pressing keys plays notes on its own voices.

| | |
|---|---|
| ID | `core.control.keyboard` |
| Version | 1 |
| Family | Interface |
| Category | Control |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **Level** (`level`) | modulation | 0 | The loudness of each output voice, patched back from its envelope, for Quietest stealing. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Pitch** (`pitch`) | pitch | bipolar | The pitch of this voice's note. 0 is middle C. |
| **Gate** (`gate`) | gate | unipolar | High while this voice holds a note. |
| **Velocity** (`velocity`) | modulation | unipolar | The velocity of this voice's note, from 0 to 1. |
| **Pressure** (`pressure`) | modulation | unipolar | The pressure of this voice's note, from 0 to 1. |
| **Timbre** (`timbre`) | modulation | unipolar | The timbre of this voice's note, from 0 to 1. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Voices** (`voices`) | 1 to 16, whole numbers | 1 | Number of simultaneous voices. |
| **Mode** (`mode`) | Oldest, Quietest, Legato, or Retrigger | Legato | How notes steal voices, or how a single voice articulates notes. |
| **Octave** (`octave`) | -4 to 4, whole numbers | 0 | Moves the keys up or down by octaves: 0 plays C4 to B4. |
| **Velocity** (`velocity`) | 0.01 to 1 (shown as 1% to 100%) | 80% | How hard every key plays, from 1% to 100%. |
| **Key 1** (`key1`) | 0 to 1, whole numbers, not saved | 0 | Held while the C key is pressed. Never saved. |
| **Key 2** (`key2`) | 0 to 1, whole numbers, not saved | 0 | Held while the C sharp key is pressed. Never saved. |
| **Key 3** (`key3`) | 0 to 1, whole numbers, not saved | 0 | Held while the D key is pressed. Never saved. |
| **Key 4** (`key4`) | 0 to 1, whole numbers, not saved | 0 | Held while the D sharp key is pressed. Never saved. |
| **Key 5** (`key5`) | 0 to 1, whole numbers, not saved | 0 | Held while the E key is pressed. Never saved. |
| **Key 6** (`key6`) | 0 to 1, whole numbers, not saved | 0 | Held while the F key is pressed. Never saved. |
| **Key 7** (`key7`) | 0 to 1, whole numbers, not saved | 0 | Held while the F sharp key is pressed. Never saved. |
| **Key 8** (`key8`) | 0 to 1, whole numbers, not saved | 0 | Held while the G key is pressed. Never saved. |
| **Key 9** (`key9`) | 0 to 1, whole numbers, not saved | 0 | Held while the G sharp key is pressed. Never saved. |
| **Key 10** (`key10`) | 0 to 1, whole numbers, not saved | 0 | Held while the A key is pressed. Never saved. |
| **Key 11** (`key11`) | 0 to 1, whole numbers, not saved | 0 | Held while the A sharp key is pressed. Never saved. |
| **Key 12** (`key12`) | 0 to 1, whole numbers, not saved | 0 | Held while the B key is pressed. Never saved. |

## Panel

14 by 8 grid units.

- Keys: one octave, C to B, at **Octave** (`octave`); each key holds one of 12 parameters that are never saved
- Number: **Octave** (`octave`)
- Knob: **Velocity** (`velocity`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use the Keyboard to play notes with no MIDI controller at hand, or to try a voice while you build it. Press a key on the tile to hold its note, and drag across the keys to move it.

**Try this:** Shift-click three keys. They keep sounding after you let go, so you have both hands free to turn knobs. Press a key again to stop it.

With the keyboard of your computer:

- **Left and Right** move between the keys, and **Up and Down** move by an octave.
- **Space** plays the key while you hold it.
- **Enter** keeps it sounding. Backspace or Delete lets it go.

## Example patch

A saw synth with four voices. Press the keys, or hold a chord with Shift-click.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Keys to Saw"),
    modules: [
        PatchModule(id: 1, kind: "core.control.keyboard@1", params: {"voices": 4, "mode": "Oldest"}),
        PatchModule(id: 2, kind: "core.osc.oscillator@1", label: Some("Saw"), params: {"shape": "Saw"}),
        PatchModule(id: 3, kind: "core.mod.envelope@1"),
        PatchModule(id: 4, kind: "core.level.amplifier@1"),
        PatchModule(id: 5, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "pitch"), to: (2, "pitch")),
        PatchCable(from: (1, "gate"), to: (3, "gate")),
        PatchCable(from: (2, "out"), to: (4, "in")),
        PatchCable(from: (3, "out"), to: (4, "level")),
        PatchCable(from: (4, "out"), to: (5, "in")),
    ],
)
```

## Why it works this way

- **It plays one note at a time until you ask for more.** Turn Voices up in the inspector to play chords.
- **Every key plays equally hard.** A mouse cannot tell how hard you press, so the Velocity knob sets it for all keys.
- **Held keys are not saved.** A patch opens in silence, and does not start with a chord that someone left on.
- **Panic lets every key go,** also the ones you held with Shift-click.

The [design](../design/note-effects.md#keyboard-mt-ui-04) has every rule.

## See also

- [MIDI Note](core.io.midi-note.md), for a real keyboard
- [Envelope](core.mod.envelope.md), to shape each note
- [Note Monitor](core.display.note-monitor.md)
