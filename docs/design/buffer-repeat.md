# Stutter Specification

How Stutter loops a slice of the sound while a gate is high, and slows the sound to a halt while another gate is high.

- **Kind:** living specification.
- **Status:** Implemented, M3. Agreed with the navigator on Brylie's handover of 2026-12-13, from the designs of plan round 1 for [#999](https://github.com/brylie/LoomDSP/issues/999) (2026-12-08).
- **Decision behind it:** none of its own. It builds on [ADR-0068](../adr/0068-gate-inputs-switch-with-hysteresis.md) (how a gate input is read), [ADR-0022](../adr/0022-copies-take-state-from-the-running-instance.md) (state on a swap), and [ADR-0043](../adr/0043-unpatched-means-normalled.md) (an unpatched gate is low).
- **Use case and requirements:** FR-LIB-09. Catalogue entry [MT-FX-04](../product/module-catalogue/time-effects.md).
- **Background:** [Stutter and tape stop](../learn/stutter-and-tape-stop.md). [The Delay](delay-effect.md), whose line and note lengths it shares.
- **Prior art:** stutter, beat-repeat, and tape-stop effects are common in live electronic sets. We use the ideas, from their theory, and our own names.
- **Issues:** [#999](https://github.com/brylie/LoomDSP/issues/999).
- **Code:** `crates/kudelma-modules/src/fx/buffer_repeat.rs`. It uses `kudelma_dsp::delay::DelayLine` and `kudelma_core::signal::GateReader`.

## Goal

> I hold a pad and the last sixteenth of the drums stutters in place. I turn Length down while I hold it, and the stutter gets faster. I let go and the beat is back, with no click. I hit another pad and the whole mix slows to a halt, like a turntable switched off.

## Stutter (MT-FX-04)

`core.fx.stutter` (Stutter), category Effect, family Filters and effects. Traits: Timebase, Mix and output. It fills the Effect role.

| | |
|---|---|
| Inputs | `in` (audio, `Channels::Stereo`, default 0). `repeat` (gate, `Channels::Downmix`, default 0): while high, the slice repeats. `stop` (gate, `Channels::Downmix`, default 0): while high, the sound slows to a halt. |
| Output | `out` (audio, `Channels::Stereo`) |

| Parameter | Label | Range | Default | Shown |
|---|---|---|---|---|
| `time_mode` | Time mode | Seconds, Notes | Seconds | always |
| `length` | Length | 10 ms to 2 s, logarithmic | 125 ms | in Seconds |
| `note` | Note length | the note lengths of the Delay, 4 bars to 1/32 triplet | 1/16 | in Notes |
| `reverse` | Reverse | Off, On | Off | always |
| `stop_time` | Stop time | 50 ms to 4 s, logarithmic | 1 s | always |
| `mix` | Mix | 0 to 100% | 100% | always |
| `output` | Output | silent to +12 dB | 0 dB | always |

### Rules

1. **A buffer for each side.** The module records into a slice buffer of 4 s for each side, with room for a splice before and after it. Every buffer is allocated when the module is made, never while it plays. A slice longer than 4 s, as a long note at a slow tempo gives, is cut to 4 s. A slice is never shorter than two splices (4 ms), so its seams never overlap.
2. **The repeat gate.** The gate is read with hysteresis, as every gate input is (ADR-0068). When it rises, the slice starts at that frame. For the first Length the output is the sound itself, which is being recorded as the slice. Then the slice plays again and again from its start. *Why:* the repeat starts the moment the player asks, with no wait and no jump. A start on the grid comes from a clock gate into `repeat`.
3. **Length during a repeat.** Length, or the note at the tempo, is read when the gate rises, and again at each loop start. A shorter Length shortens the loop from its next start, to the first part of what was recorded. A longer one cannot pass what was recorded. *Why:* turning a stutter from 1/8 to 1/16 to 1/32 while holding it is the main gesture.
4. **Reverse.** With Reverse on, each repeat after the first plays the slice from its end to its start. Reverse is read at each loop start, so turning it mid-pass waits for the next seam and never clicks.
5. **Splices.** Each loop seam has a 2 ms splice: the new pass rises as `sin²` while the last pass, carried on past its seam, falls as `cos²`, so the two gains add to 1. The first seam carries on into the sound recorded just after the slice; a seam after a backward pass carries on into the sound recorded just before it. When the gate falls, the sound returns over the same splice.
6. **The stop gate.** When `stop` rises, the read slows from speed 1 to 0 over Stop time, the speed falling evenly, as a tape or a turntable losing power, with the pitch falling with it. The read is a Catmull-Rom read of a delay line whose delay grows by `1 - speed` each frame; at the halt it is half of Stop time behind. Over the last 5% of the speed the level falls with the speed, so the halt is silent with no step. The output stays silent until `stop` falls; then the sound returns over a 5 ms `sin²` fade.
7. **Both at once.** The stop reads what the repeat gives, so a stop during a repeat slows the repeat.
8. **Mix and Output.** Mix blends the dry sound and the repeated or slowed sound, linearly. At its default of 100% the effect replaces the sound. Output sets the level after the mix, up to +12 dB. Both glide over 10 ms.
9. **Frames, not time.** Every rule counts frames, so the output is the same at any block size, and the same patch gives the same bits.
10. **The picture.** The module publishes what its [face](module-faces.md#the-slice-form) shows as a [read-out](telemetry.md#module-read-outs): what is heard, as the lowest and highest sample of short steps, the caught slice, and where it is read. The picture never changes the sound. It is published at most 60 times a second, and only while sound or a slice moves in it, which the display value `picture_moves` says.

### Panel

17 × 11 units, every row centred:

- Row 0: the face, 17 × 5 units, in [the slice form](module-faces.md#the-slice-form). Its handle is Length in Seconds and Note length in Notes.
- Row 5: select Time mode, select Note length (in Notes only), and toggle Reverse.
- Row 8: knobs Length (in Seconds only), Stop time, Mix, and Output.

## Acceptance criteria

- [x] With no gate the sound passes bit for bit (`with_no_gate_the_sound_passes`).
- [x] The first Length after the gate rises is the sound; later passes repeat it from its start (`the_slice_repeats_from_its_start`).
- [x] Reverse plays each repeat after the first backwards (`reverse_plays_the_slice_backwards`).
- [x] On a sine whose slice does not end where it began, no step is much larger than the sine's own, forwards or backwards, and the sound is back once the splice ends (`the_seams_are_spliced`).
- [x] Turning Reverse mid-repeat never clicks (`turning_reverse_mid_repeat_waits_for_the_seam`).
- [x] A shorter Length shortens the loop at its next start (`a_shorter_length_shortens_the_loop_at_its_next_start`).
- [x] In Notes the slice is the note at the tempo, cut to 4 s (`in_notes_the_slice_follows_the_tempo`, `a_slice_is_two_splices_to_four_seconds`).
- [x] A stop is an eighth of Stop time behind halfway, silent after Stop time, with no step larger than the sound's (`a_stop_slows_to_silence_over_stop_time`), and the sound returns after it (`the_sound_returns_after_a_stop`).
- [x] A stop during a repeat slows the repeat (`a_stop_during_a_repeat_slows_the_repeat`).
- [x] Mix 0 is the dry sound whatever the gates do (`mix_zero_is_the_dry_sound`).
- [x] The same bits at block sizes 1 and 512 with both gates moving (`any_block_size_gives_the_same_bits`), and against a reference render forwards and backwards (`tests/reference/buffer_repeat_*.wav`).
- [x] A copy taken mid-repeat carries the repeat on (`a_copy_carries_a_live_repeat`).
- [x] No allocation in `process` or `copy_state_from`, no lasting NaN, reset, and glides (`tests/no_alloc.rs`, `tests/non_finite.rs`, `tests/reset.rs`, `tests/param_glide.rs`).
- [ ] The picture listens, catches the slice for its first Length, goes round with it, and listens again (`the_picture_follows_the_gate`), and its length is the sound's in Seconds and in Notes (`the_face_and_the_sound_agree_on_the_length`). In silence nothing is published (`silence_publishes_nothing`).

## Out of scope

- A gate that rises again inside the 2 ms return splice, or a stop that rises again inside the 5 ms return fade, starts at once and does not finish the fade.
- A speed-up after a stop (a tape start). The sound returns at speed 1 over a short fade.
- Repeats quantised to the transport's grid inside the module. A clock gate into `repeat` gives that.

## Sources

- U. Zölzer (ed.), *DAFX: Digital Audio Effects*, 2nd ed., Wiley, 2011, chapter 6, "Time-segment processing": looping segments of a recording and splicing them with crossfades.
- J. Dattorro, "Effect Design, Part 2: Delay-Line Modulation and Chorus", *J. Audio Eng. Soc.* 45(10), 1997: reading a delay line at a moving place with interpolation, the varispeed read of the stop.
- J. O. Smith, *Physical Audio Signal Processing*, W3K, 2010, "Variable delay lines": that a read whose delay grows by `1 - speed` each frame plays at `speed`.
- The `sin²` and `cos²` splice and the even fall of speed, from first principles.
