# Effect Built-ins Specification

How the built-in effects made from existing modules work: the Envelope filter, and the Tremolo, Harmonic tremolo, and Auto-pan.

- **Kind:** living specification.
- **Status:** Implemented, M3. Agreed with the navigator on Brylie's handover of 2026-12-13, from the designs of plan round 1 for [#999](https://github.com/brylie/LoomDSP/issues/999) (2026-12-08).
- **Decision behind it:** none of its own. A built-in is an ordinary sub-patch shipped with the app ([built-in abstractions](sub-patches.md#built-in-abstractions-agreed-2026-11-14)).
- **Use case and requirements:** FR-LIB-15. Catalogue entries [MT-FX-03 and MT-FX-15](../product/module-catalogue/time-effects.md).
- **Background:** [Dynamics detection](../learn/dynamics-detection.md) for the level the filter follows.
- **Prior art:** envelope-controlled filters and wah pedals are common in guitar effects and synthesizers. We use the idea and our own names, not any product's design.
- **Issues:** [#999](https://github.com/brylie/LoomDSP/issues/999).
- **Code:** `crates/kudelma-app/library/Envelope filter.ron`, `Tremolo.ron`, `Harmonic tremolo.ron`, and `Auto-pan.ron`, each with its twin in `patch-library/patches/`; behaviour tests in `crates/kudelma-modules/tests/envelope_filter.rs` and `tremolo.rs`.

## Goal

A player can make a filter follow how hard they play, or a pedal, and make a sound throb or move across the stereo field, without patching each part by hand. Opening a built-in shows how it is made.

## Envelope filter (MT-FX-15)

A built-in abstraction: a sub-patch shipped with the app, listed in the module browser and inserted as a copy ([built-in abstractions](sub-patches.md#built-in-abstractions-agreed-2026-11-14)).

- **Ports:** inputs `in` (the sound) and `sweep` (0 to 1, normal 0), which opens the filter on top of the playing, for a wah pedal; output `out`.
- **Inside:**

| Module | Kind | Values | Wiring |
|---|---|---|---|
| Level | `core.mod.envelope-follower` | attack 5 ms, release 80 ms | Sub-patch Input `in` into `in`; out to Sensitivity |
| Sensitivity | `core.level.depth-offset` | factor 0.25 | out to Opening `a` |
| Sweep span | `core.level.depth-offset` | factor 0.4 | Sub-patch Input `sweep` into `in`; out to Opening `b` |
| Opening | `core.math.add` | | out to Wah `cutoff` |
| Wah | `core.filter.multimode` | cutoff 300 Hz, resonance 0.5 | Sub-patch Input `in` into `in`; `band_pass` to Trim |
| Trim | `core.level.amplifier` | gain 0.2 | out to Sub-patch Output `out` |

- **Surface, in order:** `amount` (Sensitivity's factor, 0 to 0.5), `cutoff` (100 to 2000 Hz), `res` (0 to 1), `attack` (1 to 100 ms), `release` (10 ms to 1 s).
- **Panel** (designed, 17 by 9 units): knobs Amount, Cutoff, and Resonance in the first row; Attack and Release under them, centred. The exposed name stays `res`, as on the Synth voice; the caption spells it out, and the hover text names the Wah's resonance.

Rules:

1. The cutoff jack reads pitch, 0.1 per octave. So the filter sits `10 × (amount × level + 0.4 × sweep)` octaves above `cutoff`. At the most amount, 0.5, a full-scale level of 1 opens it five octaves. A sweep of 1 opens it four.
2. The sound is the band-pass output. *Why:* a wah's voice is a resonant band-pass whose centre moves (Zölzer, DAFX, wah-wah filter). An auto-wah moves the same band by the input's level. The Multimode Filter has one output for each response and no choice parameter, so a response choice cannot be exposed. A low-pass auto-filter is a Filter slot or Multimode Filter patched by hand.
3. The band-pass peak rises with the resonance: about 2 times at 0.3, 5 times at 0.5, and 10 times at 0.7. Trim at 0.2 brings a tone at the band's centre back to its own level at the default resonance. *Why a fixed trim:* without it the defaults raise the band by 14 dB, and a player who drops the built-in into a chain hears a jump. **The level still moves with `res`,** as on any resonant band-pass: at the centre it is about 20 dB down at 0, 8 dB down at 0.3, level at 0.5, and 6 dB up at 0.7. Away from the centre the band passes less. *Why the trim does not follow `res`:* `res` is a parameter, not a signal, so no cable can carry it to the trim. A player who turns `res` up sets the level after the built-in.
4. `sweep` unpatched reads its normal of 0 (ADR-0043), so only the playing moves the filter. For a wah, set `amount` to 0 and cable an expression pedal (a MIDI Controller) into `sweep`. *Why the name:* the input does not replace the playing; it adds to it, and sweeping the filter is what it does.

## Tremolo, Harmonic tremolo, and Auto-pan (MT-FX-03)

Three built-ins, one job each. Each is a sub-patch shipped with the app and inserted as a copy. A built-in cannot switch between paths by a named choice ([sub-patches](sub-patches.md#out-of-scope)), so the three are separate tools a player finds by name.

All three share these:

- **Ports:** input `in`; output `out`.
- **The LFO** (`core.mod.lfo`) runs at its rate, over a time, or over a note length at the tempo. `cycles` is how many waves play over each note length, or over each cycle of a Phase cable. Its shape is a choice: sine, triangle, ramp up, ramp down, or square.
- **Surface, in order:** `rate`, `rate_mode`, `time`, `note`, `cycles`, `shape`, then the amount: `depth` for the two tremolos and `width` for Auto-pan.
- **Panel** (designed, the same for all three): Rate mode, Note length, and Shape in the first row; under them how fast, as Rate, Time, and Cycles, then Depth (or Width). The controls the Rate mode does not use are dimmed, as on every designed panel: still editable, with hover text that says why ([panels](panels.md)).

### Tremolo

| Module | Kind | Values | Wiring |
|---|---|---|---|
| Swing | `core.mod.lfo` | rate 5 Hz, amount 0.5, offset 0.5 | out to Swung `level` |
| Swung | `core.level.amplifier` | gain 1 | Sub-patch Input `in` into `in`; out to Depth `b` |
| Depth | `core.mix.crossfade` | Linear, mix 0.5 | Sub-patch Input `in` into `a`; out to Sub-patch Output `out` |

Rules:

1. Swing's output `u` runs from 0 to 1. At depth `d` the gain is `(1 - d) + d·u`, so it swings between `1 - d` and 1. *Why:* depth 0 leaves the sound alone, and depth 1 swings it down to silence and back.
2. The rate's range is 0.1 to 20 Hz, and the default is 5 Hz. *Why:* a few cycles a second is heard as a throb in the level. Up toward 20 Hz and past it the modulation's sidebands are heard as roughness, and then as new tones, as ring modulation (Zölzer, chapter 3).

### Harmonic tremolo

| Module | Kind | Values | Wiring |
|---|---|---|---|
| Split | `core.filter.crossover` | Two bands, split 800 Hz | Sub-patch Input `in` into `in`; `low` to Low swing, `high` to High swing |
| Swing | `core.mod.lfo` | rate 4 Hz, amount 0.5, offset 0.5 | out to Low swing `level` and Flip `in` |
| Flip | `core.level.depth-offset` | factor -1, offset 1 | out to High swing `level` |
| Low swing, High swing | `core.level.amplifier` | gain 1 | out to Bands `in1` and `in2` |
| Bands | `core.mix.mixer` | levels 0 dB | out to Depth `b` |
| Depth | `core.mix.crossfade` | Linear, mix 0.7 | Sub-patch Input `in` into `a`; out to Sub-patch Output `out` |

Rules:

3. The low band swings with `u` and the high band with `1 - u`, so one rises while the other falls. Flip computes `1 - u` for every shape. *Why not the LFO's +180° output:* for a ramp it is the wave half a cycle on, not the wave flipped.
4. **The split is fixed at 800 Hz.** *Why:* the effect needs a split in the middle of the sound, where the low and high bands carry about equal weight for a guitar or a keyboard. 800 Hz sits in that middle, and a fixed split keeps the surface to the four controls every tremolo shares. A player who wants another split opens the built-in and turns Split's knob.
5. At depth 0 the sound passes dry. At depth 1 the two bands alternate fully.

### Auto-pan

| Module | Kind | Values | Wiring |
|---|---|---|---|
| Sweep | `core.mod.lfo` | rate 0.5 Hz, amount 0.7 | out to Place `pan` |
| Place | `core.mix.pan` | pan centre | Sub-patch Input `in` into `in`; out to Sub-patch Output `out` (stereo) |

Rules:

6. Sweep's output runs from `-width` to `width`, into Pan's pan jack, which adds it to the centred knob. Pan places a mono sound with an equal-power law, so the two sides' power adds to the input's at every position ([stereo](stereo.md)). *Why the pan jack and not two amplifiers:* two linear gains would dip the sound 3 dB in the middle of each sweep.
7. `width` is the LFO's Amount, from 0 to 1. At 1 the sound moves from full left to full right.
8. A stereo input is balanced, not panned, as Pan treats any stereo cable.

## Acceptance criteria

- [x] A tone two octaves above the cutoff passes more than twice as strongly when the input is loud as when it is soft (`a_louder_input_opens_the_filter`).
- [x] With `amount` 0, a sweep of 1 opens the filter four octaves: a 4.8 kHz tone passes at least four times as strongly as with the sweep at rest, near the band's peak (`the_pedal_opens_the_filter_four_octaves`).
- [x] At the defaults, a tone at the 300 Hz centre comes out at its own level within 0.5 dB (`a_tone_at_the_centre_keeps_its_level`).
- [x] Tremolo: a steady 0.5 swings between 0.25 and 0.5 at depth 0.5, and between 0 and 0.5 at depth 1 (`tremolo_swings_between_one_less_depth_and_one`).
- [x] Harmonic tremolo: the levels of a tone two octaves below the split and one two octaves above it move in opposite directions, with a correlation below -0.8 (`harmonic_tremolo_swings_the_bands_in_turn`).
- [x] Auto-pan: for a steady 0.5, the power of the two sides adds up to 0.25 within 0.001 at every frame, and at width 1 the left side reaches both full and silent (`auto_pan_keeps_the_loudness_as_it_moves`).
- [x] Each example patch holds its built-in's definition, and no tile overlaps and no caption is cut (`each_example_patch_holds_its_builtins_definition`, `builtins_have_no_overlap_and_no_cut_caption`).

## Out of scope

- A choice of filter response on the surface (rule 2).
- One built-in that switches between Tremolo, Harmonic tremolo, and Auto-pan ([sub-patches](sub-patches.md#out-of-scope)).
- A stereo offset between the two sides' tremolo.

## Sources

- U. Zölzer (ed.), *DAFX: Digital Audio Effects*, 2nd ed., Wiley, 2011, chapter 2, "Filters and delays", the wah-wah filter: a band-pass with a moving centre frequency. Chapter 3, "Modulators and demodulators": tremolo as amplitude modulation by a low-frequency wave, and panning.
