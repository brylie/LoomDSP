# Pitch and scale

Part of the [module catalogue](../module-catalogue.md), which says how to read an entry and how to change one.

| ID | Type | What it does | Traits | Phase | Req. | Status |
|---|---|---|---|---|---|---|
| MT-PITCH-01 | Pitch math | Moves a pitch by octaves, semitones, scale steps, or a frequency ratio; adds a second pitch; and spreads a pair around the result. Proposed: keeping a pitch inside a chosen register, by moving it in octaves or by scaling. | Scale awareness | M3 | FR-LIB-13 | Built (`core.pitch.math`, [spec](../../design/note-effects.md#pitch-math-mt-pitch-01)) |
| MT-PITCH-02 | Pitch quantiser | Snaps a pitch signal to the nearest note of a scale, or of the notes being held. A slowly wandering value sampled on a clock and quantised makes a melody that stays in key. Working name on the design canvas: Quantizer. Proposed: a mode that holds a level until the input has moved far enough, then jumps, and sends a trigger whose size is the jump. | Scale awareness | M3 | FR-LIB-29 | Built (`core.pitch.quantise`; [spec](../../design/p2-modules.md#pitch-quantiser-mt-pitch-02)); the keys grid for its own scale is not built |
| MT-PITCH-03 | Scale and Tuning | Sets the patch-wide scale and tuning (equal divisions, just ratios, imported tuning files) that pitch modules follow. Can be changed live by a trigger. | | M3 | FR-LIB-29 | Built (`core.pitch.scale`, built-in tunings; [spec](../../design/scale-and-tuning.md)); the keys grid and Scala import are not built |
| MT-PITCH-04 | Pitch tracker | Estimates the pitch of incoming audio. Proposed: a rough, cheap estimate from zero crossings as a first mode. | | M3.5 | New | Planned |
| MT-PITCH-05 | Pitch Mirror | While its gate is high, turns each pitch over about a middle note, in scale steps or exactly, so it mirrors a melody or a whole chord. Proposed: the original and the mirror on outputs of their own, to blend or switch between; a middle taken from the key, halfway between the root and its fifth, as negative harmony does; and a choice to keep each mirrored note near its original. | Scale awareness | M3 | New | Idea |
