# Filters

Part of the [module catalogue](../module-catalogue.md), which says how to read an entry and how to change one.

| ID | Type | What it does | Traits | Phase | Req. | Status |
|---|---|---|---|---|---|---|
| MT-FILTER-01 | State variable filter | A resonant filter with low-pass, high-pass, band-pass, and notch outputs at once. | Character | M1 | FR-LIB-03 | Built (`core.filter.multimode`: low-pass, band-pass, high-pass, and notch outputs) |
| MT-FILTER-02 | Ladder low-pass | A resonant low-pass built from up to four stages, with a selectable slope and saturation in its feedback path. | Character, Quality | M1 to M3 | FR-LIB-03 | Built in part (`core.filter.ladder`, [M1 modules](../../design/p1-modules.md#ladder-low-pass-corefilterladder); its Quality is oversampling, which waits for #538) |
| MT-FILTER-03 | One-pole filter | First-order low-pass and high-pass, for smoothing and gentle tone control. | | M1 | FR-LIB-03 | Built (`core.filter.gentle`) |
| MT-FILTER-04 | Slope filter | Low-pass, high-pass, or all-pass with a selectable steepness. Proposed: blending its stages to give further response shapes. | | M3 | FR-LIB-03 | Built (`core.filter.slope`, [spec](../../design/filters.md)) |
| MT-FILTER-05 | Comb filter | A tuned delay with feedback that boosts or cuts a harmonic series. | | M3 | FR-LIB-15 | Built (`core.filter.comb`, [spec](../../design/filters.md)) |
| MT-FILTER-06 | Low-pass gate | A filter and an amplifier closed together by one control, for plucked and percussive tones. | Character | M3 | New | Built (`core.filter.low-pass-gate`, [spec](../../design/filters.md)) |
| MT-FILTER-07 | Crossover | Splits a signal into two or three frequency bands that sum to a flat level. | | M2 | New | Built (`core.filter.crossover`) |
| MT-FILTER-08 | Formant filter | A few resonant peaks spread evenly around a centre, for the vowel-like body of a voice. | | M3 | New | Built (`core.filter.formant`, [spec](../../design/filters.md#formant-mt-filter-08)) |
| MT-FILTER-09 | Filter bank | Many band-pass filters in parallel, fixed or tuned. With high resonance it is a resonator bank. | | M3 | FR-LIB-15 | Built (`core.filter.bank`, [spec](../../design/filters.md)) |
| MT-FILTER-10 | Quarter-Cycle Pair | Splits a signal into two outputs 90 degrees apart, for frequency shifting and envelope detection. | Quality | M3 | New | Built (`core.filter.quarter-cycle-pair`, [spec](../../design/filters.md)) |
| MT-FILTER-11 | Biquad | A general two-pole, two-zero filter set by coefficients, for building custom filters in a patch. | | M3 | New | Built (`core.filter.biquad`, [spec](../../design/filters.md)) |
| MT-FILTER-12 | All-pass stage | A first- or second-order all-pass filter tuned by pitch, for phasers and phase dispersion. | | M3 | FR-LIB-15 | Built (`core.filter.all-pass-stage`, [spec](../../design/filters.md)) |
