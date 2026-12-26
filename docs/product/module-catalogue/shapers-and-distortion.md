# Shapers and distortion

Part of the [module catalogue](../module-catalogue.md), which says how to read an entry and how to change one.

| ID | Type | What it does | Traits | Phase | Req. | Status |
|---|---|---|---|---|---|---|
| MT-SHAPE-01 | Wave Shaper | Bends a signal through a transfer curve to add harmonics. Curves include soft and hard clipping, saturation, folding, rectifying, polynomial curves that pick a harmonic of a sine, and a user-drawn curve. | Character, Quality, Mix and output | M3 | FR-LIB-09 | Built in part (`core.distort.wave-shaper`: every curve but the user-drawn one, which waits for #281, [shapers](../../design/shapers.md); oversampling, the Quality trait, waits for #538) |
| MT-SHAPE-02 | Bit and rate reducer | Lowers bit depth and sample rate on purpose, for digital grit. | Mix and output | M3 | New | Built (`core.distort.reducer`, [shapers](../../design/shapers.md#bit-reducer-mt-shape-02)) |
| MT-SHAPE-03 | Ring and amplitude modulator | Multiplies two signals, with a blend from dry through amplitude modulation to ring modulation. | | M3 | New | Built (`core.fx.ring`, [shapers](../../design/shapers.md#ring-modulator-mt-shape-03)) |
| MT-SHAPE-04 | Subharmonic generator | Derives tones at whole-number fractions of the input frequency. | | M3 | New | Built (`core.fx.subharmonic`, [spec](../../design/subharmonic.md)) |
