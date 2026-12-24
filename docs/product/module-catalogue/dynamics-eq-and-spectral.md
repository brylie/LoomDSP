# Dynamics, EQ, and spectral

Part of the [module catalogue](../module-catalogue.md), which says how to read an entry and how to change one.

| ID | Type | What it does | Traits | Phase | Req. | Status |
|---|---|---|---|---|---|---|
| MT-DYN-01 | Dynamics | Compresses, limits, gates, expands, or ducks, with a sidechain input that can come from another signal. Proposed: Limit with lookahead, and a filter on the detector. | Sidechain, Mix and output | M2 | FR-LIB-09 | Built (`core.fx.dynamics`); the proposed parts are not built |
| MT-DYN-02 | Transient shaper | Raises or lowers the attack and sustain of hits. | Mix and output | M3.5 | FR-LIB-15 | Planned |
| MT-DYN-03 | Multiband dynamics (abstraction) | A crossover with a dynamics slot on each band. | | M3.5 | FR-LIB-15 | Planned |
| MT-DYN-04 | De-esser (abstraction) | Turns down sharp "s" sounds only. Dynamics with a filter on its detector. | | M3.5 | New | Planned |
| MT-DYN-05 | Level split | Splits a sound into quiet and loud parts that add back to the input. | | M3.5 | New | Planned |
| MT-EQ-01 | EQ | A bell, two shelves, and two cuts. Presets give a one-knob tilt and a three-band cut. | | M2 to M3 | FR-LIB-15 | Built in part (`core.filter.eq`: no presets yet) |
| MT-SPEC-01 | Spectral filter | Filters and reshapes sound in the frequency domain. | Quality, Mix and output | M3.5 | FR-LIB-10 | Planned |
| MT-SPEC-02 | Spectral freeze and blur | Holds or smears spectral frames over time. | Mix and output | M3.5 | FR-LIB-10 | Planned |
| MT-SPEC-03 | Spectral split | Separates tonal from noisy parts, or attacks from sustain. | | M3.5 | FR-LIB-15 | Planned |
| MT-SPEC-04 | Vocoder (abstraction) | Puts the spectrum of one signal onto another, with two filter banks and envelope followers. | Sidechain | M3.5 | New | Planned |
