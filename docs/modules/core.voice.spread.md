# Voice Spread

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Gives each voice its own offset from one control. On a one-voice cable it does nothing.

| | |
|---|---|
| ID | `core.voice.spread` |
| Version | 1 |
| Family | Level and routing |
| Category | Voice |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **In** (`in`) | modulation | 0 | The signal to offset. Each voice gets its own offset. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Out** (`out`) | modulation | bipolar | The input plus this voice's offset times the amount. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Amount** (`amount`) | -10 to 10. Control ranges -0.01 to 0.01, -0.1 to 0.1, -1 to 1, -10 to 10 (default -0.01 to 0.01) | 0.0003 | How far apart the voices are. Each voice adds its offset times this amount. |
| **Mode** (`mode`) | Even, Series, or Random | Random | Even spreads the voices from minus to plus the amount, Series steps them from 0 up to the amount, and Random gives each voice its own random offset, from minus to plus the amount. |
| **Drift** (`drift`) | 0 to 1 (shown as 0% to 100%) | 30% | In Random mode, lets each voice's offset wander slowly around its place, by up to this share of Amount. The Seed picks the wandering. |
| **Seed** (`seed`) | 1 to 65535, whole numbers | 1 | Picks the offsets and each voice's wander in Random mode. The same seed gives the same ones. |

## Panel

12 by 8 grid units.

- Voice fan face, with handles on **Amount** (`amount`)
- Select: **Mode** (`mode`)
- Knob: **Amount** (`amount`)
- Knob: **Drift** (`drift`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use Voice spread where every voice of a bundle should get its own value from one knob. On a pitch cable it detunes the voices of a chord, or the unison copies of one note.

- **Even** places the voices evenly from minus the amount to plus the amount. Voice 1 gets minus the amount and the last voice gets plus the amount. With an odd number of voices, the middle one stays where it is.
- **Series** steps the voices from 0 up to the amount. Voice 1 stays where it is and the last voice gets the whole amount.
- **Random** gives each voice a fixed share of the amount, from minus to plus, picked by the seed. The same seed gives the same shares every time the patch loads. Raising the voice count keeps the shares of the voices you already have, so they do not move.

**Drift**, in Random, lets each voice's offset wander slowly around its place, by up to this share of the amount. At 30%, the default, the voices of a held chord beat against each other in a pattern that keeps changing, as players who are never quite in tune do. At 0 the offsets hold still. The wander moves to a new value about every 2 seconds and never steps. The seed picks it, so it is the same every time the patch plays. Even and Series have no Drift: they are for exact places, such as voices an octave apart or phases an eighth apart.

On a one-voice cable it does nothing in every mode, so it can sit in a patch before the patch is polyphonic. Drift does nothing there either.

Pitch is 0.1 per octave, so one cent is about 0.0000833. Pick the range -0.01 to 0.01 in the inspector to set an amount that small; a 1% step on that knob is 2.4 cents.

- 5 cents: 0.00042
- 10 cents: 0.00083
- 20 cents: 0.00167
- 1 semitone: 0.00833

A stereo voice gets the same offset on both sides. For a wider sound, with the sides apart, spread each side with its own Voice spread and seed, and join them.

## Example patch

Four voices from MIDI Note, each detuned by its own random amount of up to 6 cents. Play a chord to hear the voices drift apart.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Detuned chord"),
    modules: [
        PatchModule(id: 1, kind: "core.io.midi-note@1", params: {"voices": 4}),
        PatchModule(id: 2, kind: "core.voice.spread@1", params: {"mode": "Random", "amount": 0.0005}, ranges: {"amount": (-0.01, 0.01)}),
        PatchModule(id: 3, kind: "core.osc.oscillator@1", label: Some("Saw"), params: {"shape": "Saw"}),
        PatchModule(id: 4, kind: "core.mod.envelope@1", params: {"attack": 0.005, "release": 0.4}),
        PatchModule(id: 5, kind: "core.level.amplifier@1", params: {"gain": 0.2}),
        PatchModule(id: 6, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "pitch"), to: (2, "in")),
        PatchCable(from: (2, "out"), to: (3, "pitch")),
        PatchCable(from: (3, "out"), to: (5, "in")),
        PatchCable(from: (1, "gate"), to: (4, "gate")),
        PatchCable(from: (4, "out"), to: (5, "level")),
        PatchCable(from: (5, "out"), to: (6, "in")),
    ],
)
```

## See also

- [Voices and polyphony](../learn/voices-and-polyphony.md)
- [Repeatable randomness](../learn/repeatable-randomness.md)
- [Voice Merge](core.voice.merge.md)
- [MIDI Note](core.io.midi-note.md)
- [Polysynth patch](../../patch-library/patches/polysynth.ron)
