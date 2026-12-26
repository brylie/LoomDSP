# Noise

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

White, pink, or brown noise. The same Seed value repeats the same noise sequence.

| | |
|---|---|
| ID | `core.osc.noise` |
| Version | 1 |
| Family | Sources |
| Category | Oscillator |
| Fills roles | [Sound source](core.role.source.md) |

## Inputs

None.

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Out** (`out`) | audio | bipolar | Noise with about the same RMS level in every colour. Pink and brown put more of it in the bass, so they sound quieter than white. White stays within -1 to 1; pink and brown often pass 1 and can reach about 3. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Seed** (`seed`) | 1 to 65535, whole numbers | 1 | Picks the noise pattern. The same seed gives the same noise. |
| **Colour** (`colour`) | White, Pink, or Brown | White | White is even across the spectrum. Pink falls 3 dB per octave, and brown falls 6 dB per octave. |

## Panel

11 by 9 grid units.

- Spectrum slope face
- Select: **Colour** (`colour`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use Noise for sounds without a pitch, such as wind, breath, or the body of a snare, or as a random source for Sample and Hold.

White noise is flat across the spectrum, pink falls 3 dB per octave, and brown falls 6 dB per octave, so each sounds darker than the last. The seed picks the pattern: the same seed gives the same noise in every render.

## The picture

The face shows how loud the noise is from low to high frequencies. The colour you chose is the bright line, and the other two are dashed behind it. A line that falls means softer highs, so the sound is darker.

## Example patch

Filters pink noise with a resonant filter to create wind textures.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Wind Noise"),
    modules: [
        PatchModule(id: 1, kind: "core.osc.noise@1", params: {"colour": "Pink", "seed": 42}),
        PatchModule(id: 2, kind: "core.filter.multimode@2", params: {"cutoff": 500, "resonance": 0.195737}),
        PatchModule(id: 3, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "out"), to: (2, "in")),
        PatchCable(from: (2, "band_pass"), to: (3, "in")),
    ],
)
```

## See also

- [Sample and Hold](core.mod.sample-hold.md)
- [Multimode Filter](core.filter.multimode.md)
