# Subharmonic Specification

The Subharmonic (`MT-SHAPE-04`): a module that follows the pitch of its input and plays a tone at a whole-number fraction of it.

- **Status:** Agreed, M3 (navigator, 2026-12-08).
- **Requirements:** a new catalogue entry, with no FR yet.
- **Background:** [Distortion and aliasing](../learn/distortion-and-aliasing.md), for why the tone is a sine from a phase and not a divided square.
- **Prior art:** octave dividers in bass effects and the sub-octaves of early synthesizers, named only to explain an idea. The design is our own derivation, from the period of a periodic signal and a phase that runs at a fraction of it.
- **Code:** the tracker and the phase are `kudelma_dsp::subharmonic` (`crates/kudelma-dsp/src/subharmonic.rs`), and the module is `crates/kudelma-modules/src/fx/subharmonic.rs`.

## Goal

> My bass line is thin. I add a Subharmonic after it, set Division to 2, and Mix to 40%. Now a sine an octave below follows every note, and gets quieter as the note dies away. At Division 3 the same line gains a low fifth below the octave.

## Module

`core.fx.subharmonic`, name "Subharmonic", category Effect, family Filters and effects. Description: "Follows the pitch of a single-note input and adds a sine at a half, a third, or a smaller fraction of it." Fills the [Effect role](../modules/core.role.effect.md) through `mix`.

| Port or parameter | Label | Range | Default | Notes |
|---|---|---|---|---|
| `in` (input) | In | audio | 0 | One note at a time: a bass, a voice, a lead. |
| `out` (output) | Out | audio | | The mix of the input and the sub tone. |
| `sub` (output) | Sub | audio | | The sub tone alone, before the mix. |
| `division` | Division | 2 to 8 | 2 | Whole numbers. The sub tone is the input's frequency divided by this. |
| `mix` | Mix | 0 to 1 | 0.5 | Shown as a percent. 0% is the input alone, and 100% the sub tone alone. |

## Rules

1. **The tracker finds the input's period** from its upward crossings of zero.
   - It reads a **detection copy** of the input: a one-pole high-pass at 20 Hz, then two Multimode Filter low-passes in a row at 1 kHz with Butterworth damping. *Why:* the harmonics of a bright note cross zero many times a cycle; the low-pass leaves the fundamental's crossings. The detection copy is never heard.
   - A crossing counts only after the copy has gone below `-h` since the last one, where `h` is 10% of the copy's envelope (a peak follower with a 50 ms fall). This hysteresis stops noise near zero from adding crossings.
   - The crossing's time is found between two samples by a straight line, to a fraction of a sample.
   - The **period** is the time between two crossings, in samples. A period outside 20 Hz to 2 kHz is ignored, and the last good one stays.
   - A period more than 12.5% (about two semitones) from the last, and the first period after `new`, `reset`, or a forgotten one (rule 5), is taken only when the next crossing confirms it, within 12.5% of it. Until then that crossing is not counted and does not lock the phase (rule 3), and the sub tone runs on. So a new note is found at its third crossing: about three of its cycles. *Why:* after an abrupt stop the detection copy rings back across zero once, about 19% early at 110 Hz, and a new note's first crossings can be short. A real glide of more than two semitones a cycle is followed one crossing later.
2. **The sub tone is a sine of a phase** `φ` that grows by `1 / (division × period)` each frame, `sin(2π φ)`. A sine has no harmonics, so nothing aliases.
3. **The phase locks to the input.** The tracker counts crossings, and at each one it finds the phase the sub tone should have: `(count mod division) / division` plus the frames since the input's own crossing, over `division × period`. Those frames are the frame's fraction past the copy's crossing, plus the detection filters' phase lag at the period's frequency, computed from their analogue prototypes at the warped frequency. So every `division` cycles of the input, the sub tone starts its cycle with the input's, not with the detection copy's, which crosses later.
   - The phase is never moved in one frame. The error, the shorter way round the cycle, is spread over the next input cycle as a small change of frequency, as a phase-locked loop does: `error / period` is added to `φ` each frame for `period` frames. So the error closes in about one period, and the sub tone never steps. When the pitch is steady the error is near 0. A jump between notes bends the sub tone into place over one cycle instead of clicking.
   - `φ` moves on every frame, a crossing's too, and the error is taken against the phase reached on that frame. *Why:* a phase that stood still on crossing frames lost one frame a cycle, an error of `1 / (division × period)` that grew past 0.01 above about 1 kHz.
   - Only the first lock after a period is found, and a new division's tone, which fades in from 0 (rule 7), set `φ` at once. Nothing steps: the first lock opens the gate over 10 ms (rule 5), so the tone starts from 0 at any phase and division.
   - *Why not set the phase:* a crossing during a stop, such as the detection copy's ring or a fading note's last transient, landed within 12.5% of the period at many stop phases and relocked the tone by up to 43% of its level in one frame.
4. **The sub tone's level follows the input:** the sine times the input's level. The level is the full input's largest magnitude over its last cycle, between two crossings (not the detection copy's), taken at once when a larger one comes within a cycle, and followed with a 5 ms rise and a 50 ms fall. A period with no crossing also ends the window, so when the input stops, the largest magnitude since then, 0, becomes the level within two periods, and the sub tone falls with the 50 ms fall. With the trimmed lock (rule 3) and the gate (rule 5) it does so with no step, at any phase of the stop, abrupt or with a release of 1 to 10 ms. So a dying note's sub dies with it. *Why per cycle, not a peak follower:* a follower that falls for 50 ms between peaks drops about 16% over one cycle of 110 Hz, a ripple on the sub about 20 dB down, against the 40 dB the criteria ask.
5. **Before a period is known** (rule 1: three crossings after `new` or `reset`), `sub` is 0. A gate then opens linearly over 10 ms. *Why:* the first lock sets the phase, which at Division 3 and up, or at a high pitch, lies far from 0, so without the gate the tone would start with a step of up to its level. After 100 ms without a crossing the period is forgotten: the gate closes linearly over 10 ms to exact 0, and then the period is dropped, so the next note is measured afresh and the sub is silent until its period is found. By then the level has fallen for 100 ms, so the fade is short and quiet. *Why a fade, not a drop:* dropping the period stops the sub tone in one sample, a step of up to its level. *Why drop it at all:* keeping the old period until the level reached exact 0, about 2.3 s, made a new note play the old note's pitch for its first two or three cycles.
6. **The output:** `out = (1 - mix) × in + mix × sub`. `mix` fills the Effect role's `mix`.
7. **Division** changes at the next counted crossing, and the count starts again from there. The old sub tone runs on from its phase and fades out over 10 ms with linear gains (`blend::linear`), while the new one starts its cycle at that crossing and fades in, as a choice change does ([filters, rule 7](filters.md#rules-for-all-seven)). A change during a fade waits for the fade to end. *Why linear:* both tones start together at the crossing, near the same phase, so they are correlated, and equal-power gains raised the level by 2.6 dB (0.68 against 0.5) in the middle of the fade. *Why a fade:* the lock sets the new phase from the input's own crossing, which lies a detection lag before the copy's, so a switch without a fade jumped: by 16% of the level from 2 to 3 at 440 Hz, and by 43% from 2 to 8.
8. **Polyphony:** one tracker per voice and per stereo side. A chord into one copy gives an unsteady period; the help page says the module is for one note at a time.
9. **Face:** a [waveform](module-faces.md#the-waveform-face): one cycle of the sub tone, with the input's cycles that fit in it, and Division as a handle on its end. **Spoken line:** "Subharmonic, divide by 2. Mix 50%." With a period found: "Subharmonic, divide by 2, sub 55 Hz. Mix 50%."

## Panel

The panel is **11 × 8**: the face across the top, 11 × 5, then a Division number at (2, 5) and a Mix knob at (6, 5), centred. The two outputs are ports. *Why a number:* Division is a count, which the panel widgets give a number tile.

## Decisions

The navigator's rulings, 2026-12-08: a sine only (a band-limited square could come later); the `sub` output is included; the detection low-pass is fixed at 1 kHz.

## Out of scope

- Polyphonic pitch tracking.
- A pitch output. A pitch tracker module is its own catalogue entry if it is wanted.

## Acceptance criteria

- [x] A 110 Hz sine in, Division 2 and Mix 1: the output's peak is at 55 Hz, every other component is at least 40 dB under it, once locked (three input cycles). Division 3: 36.7 Hz. (unit test, kudelma-dsp)
- [x] A 110 Hz saw in: the same, within 1 cent of `f / division`. (unit test)
- [x] Lock: at every `division`-th upward crossing of a steady input, from 55 Hz to 1 kHz, the sub's phase is within 0.01 of 0. (unit test)
- [x] A stop at 16 phases of the input, at 55, 110, and 440 Hz, abrupt and with a 10 ms release: no step larger than twice the sub tone's own largest slope, and two periods and 50 ms after the stop the level is at most `e^-1` of what it was. (unit test)
- [x] A 55 Hz note after 0.2 s of silence that followed 110 Hz: no sub above 0.05 before the lock, a lock within three cycles, and then a pure sub at 27.5 Hz. (unit test)
- [x] A note out of silence at 110, 440, and 1000 Hz, Divisions 2, 3, 4, and 8: no step larger than twice the tone's slope plus the gate's. (unit test)
- [x] A Division change from 2 to 3 and from 2 to 8, at 110 and 440 Hz: no step larger than the old tone's slope plus the fade's, with linear gains. (unit test)
- [x] Silence in gives exact zeros out, from `new`, `reset`, and after the envelope falls. (unit test)
- [x] A reference render identical at block sizes 1, 77, and 512, and the registry-wide checks pass. (test)
- [x] The face draws as many input cycles as Division in one long wave, both end at the handle, a larger Division moves the handle right, and the row names the sub tone once it is found. (tests in kudelma-modules and kudelma-app)
- [x] Help page, catalogue status, module sheet. (review)

## Sources

- Our own derivation. The period from zero crossings with hysteresis is the method of any frequency counter; the low-pass before it is standard practice for finding a fundamental.
