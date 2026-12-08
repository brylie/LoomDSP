# Subharmonic Specification

The Subharmonic (`MT-SHAPE-04`): a module that follows the pitch of its input and plays a tone at a whole-number fraction of it.

- **Status:** Agreed, M3 (navigator, 2026-12-08). Not built yet: the whole module.
- **Requirements:** a new catalogue entry, with no FR yet.
- **Background:** [Distortion and aliasing](../learn/distortion-and-aliasing.md), for why the tone is a sine from a phase and not a divided square.
- **Prior art:** octave dividers in bass effects and the sub-octaves of early synthesizers, named only to explain an idea. The design is our own derivation, from the period of a periodic signal and a phase that runs at a fraction of it.
- **Code:** the tracker and the phase are `loom_dsp::subharmonic` (`crates/loom-dsp/src/subharmonic.rs`), and the module is `crates/loom-modules/src/fx/subharmonic.rs`.

## Goal

> My bass line is thin. I add a Subharmonic after it, set Division to 2, and Mix to 40%. Now a sine an octave below follows every note, and gets quieter as the note dies away. At Division 3 the same line gains a low fifth below the octave.

## Module

`loom.fx.subharmonic`, name "Subharmonic", category Effect, family Filters and effects. Description: "Follows the pitch of a single-note input and adds a sine at a half, a third, or a smaller fraction of it." Fills the [Effect role](../modules/loom.role.effect.md) through `mix`.

| Port or parameter | Label | Range | Default | Notes |
|---|---|---|---|---|
| `in` (input) | In | audio | 0 | One note at a time: a bass, a voice, a lead. |
| `out` (output) | Out | audio | | The mix of the input and the sub tone. |
| `sub` (output) | Sub | audio | | The sub tone alone, before the mix. |
| `division` | Division | 2 to 8 | 2 | Whole numbers. The sub tone is the input's frequency divided by this. |
| `mix` | Mix | 0 to 1 | 0.5 | Shown as a percent. 0 is the input alone, 1 the sub tone alone. |

## Rules

1. **The tracker finds the input's period** from its upward crossings of zero.
   - It reads a **detection copy** of the input: a one-pole high-pass at 20 Hz, then two SVF low-passes in a row at 1 kHz with Butterworth damping. *Why:* the harmonics of a bright note cross zero many times a cycle; the low-pass leaves the fundamental's crossings. The detection copy is never heard.
   - A crossing counts only after the copy has gone below `-h` since the last one, where `h` is 10% of the copy's envelope (a peak follower with a 50 ms fall). This hysteresis stops noise near zero from adding crossings.
   - The crossing's time is found between two samples by a straight line, to a fraction of a sample.
   - The **period** is the time between two crossings, in samples. A period outside 20 Hz to 2 kHz is ignored, and the last good one stays.
2. **The sub tone is a sine of a phase** `φ` that grows by `1 / (division × period)` each frame, `sin(2π φ)`. A sine has no harmonics, so nothing aliases.
3. **The phase locks to the input.** The tracker counts crossings, and at each one it sets `φ` to `(count mod division) / division` plus the frames since the input's own crossing, over `division × period`: the frame's fraction past the copy's crossing, plus the detection filters' phase lag at the period's frequency, computed from their analogue prototypes at the warped frequency. So every `division` cycles of the input, the sub tone starts its cycle with the input's, not with the detection copy's, which crosses later.
   - When the pitch is steady, the set value equals the phase already reached, so nothing jumps. When the pitch glides, the step is the drift over one input cycle: small for a slow glide, and at most a click for a jump between notes, where the input's own attack covers it.
4. **The sub tone's level follows the input:** the sine times the input's level. The level is the full input's largest magnitude over its last cycle, between two crossings (not the detection copy's), taken at once when a larger one comes within a cycle, and followed with a 5 ms rise and a 50 ms fall. So a dying note's sub dies with it, and silence gives exact zeros. *Why per cycle, not a peak follower:* a follower that falls for 50 ms between peaks drops about 16% over one cycle of 110 Hz, a ripple on the sub about 20 dB down, against the 40 dB the criteria ask.
5. **Before the first period is known** (two crossings after `new`, `reset`, or 100 ms without a crossing), `sub` is 0.
6. **The output:** `out = (1 - mix) × in + mix × sub`. `mix` fills the Effect role's `mix`.
7. **Division** changes at the next crossing that ends the old division's cycle, where `count mod old_division` is 0, and the count starts again from there. Both phases are 0 at that crossing, so the sub tone does not jump: it only bends, by less than 2% of its level, as the new one moves more slowly from it. A change waits at most `old_division` cycles of the input.
8. **Polyphony:** one tracker per voice and per stereo side. A chord into one copy gives an unsteady period; the help page says the module is for one note at a time.
9. **Face:** none yet; it takes the Time trace, with the input faint and the sub tone bright. **Spoken line:** "Subharmonic, divide by 2. Mix 50%." With a period found: "Subharmonic, divide by 2, sub 55 Hz. Mix 50%."

## Panel

Two controls on one row: a Division number and a Mix knob, and the two outputs. *Why a number:* Division is a count, which the panel widgets give a number tile.

## Decisions

The navigator's rulings, 2026-12-08: a sine only (a band-limited square could come later); the `sub` output is included; the detection low-pass is fixed at 1 kHz.

## Out of scope

- Polyphonic pitch tracking.
- A pitch output. A pitch tracker module is its own catalogue entry if it is wanted.

## Acceptance criteria

- [ ] A 110 Hz sine in, Division 2 and Mix 1: the output's peak is at 55 Hz, every other component is at least 40 dB under it, once locked (two input cycles). Division 3: 36.7 Hz. (unit test, loom-dsp)
- [ ] A 110 Hz saw in: the same, within 1 cent of `f / division`. (unit test)
- [ ] Lock: at every `division`-th upward crossing of a steady input, the sub's phase is within 0.01 of 0. (unit test)
- [ ] Silence in gives exact zeros out, from `new`, `reset`, and after the envelope falls. (unit test)
- [ ] A reference render identical at block sizes 1, 77, and 512, and the registry-wide checks pass. (test)
- [ ] Help page, catalogue status, module sheet. (review)

## Sources

- Our own derivation. The period from zero crossings with hysteresis is the method of any frequency counter; the low-pass before it is standard practice for finding a fundamental.
