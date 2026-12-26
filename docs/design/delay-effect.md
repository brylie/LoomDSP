# Delay Specification

One finished delay module (`MT-DELAY-04`). It echoes a sound in six characters, in time with the music or in seconds, and bounces the repeats across the stereo field.

- **Kind:** living specification.
- **Status:** Agreed.
- **Decision behind it:** [ADR-0018](../adr/0018-clean-room-module-development.md) (clean room), [ADR-0020](../adr/0020-inferred-channel-count.md) (stereo ports), [ADR-0030](../adr/0030-panels-hide-controls-a-mode-does-not-use.md) (hidden controls), [ADR-0035](../adr/0035-pure-dsp-algorithms-in-loom-dsp.md) (algorithms in `kudelma-dsp`). No new ADR: the choices below are rules with their reasons.
- **Use case and requirements:** [FR-LIB-15](../product/requirements.md#5-module-library-lib), [FR-SIG-07](../product/requirements.md#1-signal-model-sig), [NFR-RT-01](../product/non-functional-requirements.md#real-time-safety-rt), [NFR-SND-02](../product/non-functional-requirements.md#sound-quality-and-determinism-snd). Catalogue: MT-DELAY-04, traits Timebase, Character, Mix and output.
- **Background:** [Echoes and reverberation](../learn/echoes-and-reverberation.md), [Delays and interpolation](../learn/delays-and-interpolation.md).
- **Prior art:** tape echoes, bucket-brigade echoes, and digital delays, named only to explain an idea. Each mode is designed from the sources under [Sources](#sources).
- **Issues:** [#1026](https://github.com/brylie/LoomDSP/issues/1026).
- **Code:** `crates/kudelma-dsp/src/echo.rs` (the soft limit, the heads, Analog's roughness, Reverse's heads in `Reverser`), `crates/kudelma-dsp/src/pitch_shift.rs` (Shimmer's `PitchShifter`) and `pitch_shift/intervals.rs` (`Intervals`: Shimmer's low-passes and its three shifters), `crates/kudelma-dsp/src/delay.rs` (the buffer), `kudelma_dsp::filter::butterworth_dampings` (Analog's loop filter and Shimmer's low-passes), `kudelma_dsp::filter::tone` (Tone), `crates/kudelma-dsp/src/tape.rs` (Tape's saturation and loss, and the wobble, which the Tape module shares, [Tape](tape.md#the-shared-algorithm)), `crates/kudelma-modules/src/fx/delay.rs` (the module), with its colour stages in `fx/delay/colour.rs`, the 30 ms blend that mode and interval changes share in `fx/blend.rs`, and its words, readout, and preview in `fx/delay/text.rs`.

<!-- Spec first: agree on this before building. Keep it true as the code is
     built. See README.md in this folder. -->

## Goal

> I play a short pluck. I want its echoes on the dotted eighth, bouncing left and right, a little darker each time, and I want them to wobble like an old tape when I turn Wobble up. When I turn the time knob while it plays, I want to choose whether the echoes bend in pitch or fade to the new time.

`core.fx.simple-delay` (Simple Delay) stays the primitive for building effects ([delay](delay.md)). This module is the finished one.

## Behaviour

`core.fx.delay`, name "Delay", category Effect, family Filters and effects.

| | |
|---|---|
| Inputs | `in` (audio, `Stereo`, default 0) |
| Outputs | `out` (audio, `Stereo`) |
| Display values | `time_now`: the time the main head is moving to now, in seconds, after notes, the tempo, and the limits ([Time](#time)). `held`: 1 while that time is held at a limit, else 0. `read_now`: the time the main head reads now as it glides, before the wobble, in seconds. `wobble_now`: the wobble's offset of the left side's read now, in seconds, signed, 0 outside Tape and Analog. The last two draw the Tape form's heads ([module faces, The Tape form](module-faces.md#the-tape-form)); four is the most a module has. It is not named `time`, so a control command or a search for `time` finds the Time knob, not the readout |
| Parameters | See the table below |
| Panel | See [Panel](#panel) |

### Modes

`mode` is a select list. [Choices go by name](port-and-parameter-text.md#choices-go-by-name), so a patch keeps its mode wherever a later one goes in the list.

| # | Mode | What each repeat does | Built in |
|---|---|---|---|
| 0 | Clean | An exact copy. | B2 |
| 1 | Tape | Darker and a little saturated, with a slow pitch wobble. | B2 |
| 2 | Diffuse | More smeared than the last, until the echoes become a wash. | B2 |
| 3 | Analog | Darker and rougher, more so at long times. | B3 |
| 4 | Reverse | Plays backward. | B3 |
| 5 | Shimmer | Moves by an interval, an octave up by default. | B3 |

### Parameters

| Parameter | Label | Range | Default | Mapping and notes | Shown in |
|---|---|---|---|---|---|
| `mode` | Mode | the six modes above | Clean | Choice | All |
| `time_mode` | Time mode | 0 Seconds, 1 Notes | Notes | Choice. *Why Notes:* every patch has a transport, and echoes in time with it are what a player expects first | All |
| `time` | Time | 0.001 to 8 s | 0.375 s | Logarithmic. Not smoothed: rules 9 to 11 move the head | Time mode Seconds |
| `note` | Note length | the shared note lengths, "4 bars" to "1/32 triplet" | 1/8 dotted | Choice | Time mode Notes |
| `feedback` | Feedback | 0 to 1, shown as 0 to 100% | 0.4 | Linear, smoothed 5 ms | All |
| `tone` | Tone | -1 to 1 | 0 | Linear, smoothed 10 ms. Value text "Dark 40%", "Flat", "Thin 40%" ([rule 18](#tone)) | All |
| `wobble` | Wobble | 0 to 1, shown as 0 to 100% | 0.3 | Linear, smoothed 10 ms | Tape, Analog |
| `diffusion` | Diffusion | 0 to 1, shown as 0 to 100% | 0.6 | Linear, smoothed 10 ms | Diffuse |
| `change` | Change | 0 Fade, 1 Glide | Fade | Choice. How the echoes move to a new time | Clean, Diffuse |
| `taps` | Taps | 1 to 4 | 1 | Integer (B3) | Clean, Tape, Diffuse, Analog |
| `interval` | Interval | 0 Octave up, 1 Fifth up, 2 Octave down | Octave up | Choice (B3) | Shimmer |
| `spread` | Ping-pong | 0 to 1, shown as Off, 1% to 100%, and Full | 1 | Linear, smoothed 10 ms. *Why Full:* repeats that bounce from side to side make a new delay sound wide at once. At 50% they gather in the centre (rule 27). *Why the label:* "ping-pong" is the word players use for the setting at Full, and the one they search for; the parameter name stays `spread`. *Why Off and Full:* the ends are the two settings players use, and the words say what happens. Only exactly 0 and 1 read as the words. Its description: "Sends the repeats from side to side. Full is ping-pong: each repeat on the other side. Off keeps each side echoing into itself. In between, the repeats gather toward the middle." | All |
| `mix` | Mix | 0 to 1 | 0.3 | Linear, smoothed 10 ms. Equal power. No unit, as the Effect role's `mix` | All |
| `output` | Output | 0 to 3.98, shown as −∞ to +12 dB | 1 (0 dB) | Decibel mapping, smoothed 10 ms | All |

Shares are saved from 0 to 1 and shown as percents, and Output is saved as a gain and shown in decibels ([ADR-0076](../adr/0076-level-names-saved-values-and-parameter-jacks.md)). The rules below say "100%" for a share of 1. The Delay is at version 2.

A shown condition names one choice parameter, as ADR-0030 allows. Hidden controls keep their values, assignments, and MIDI mappings.

### Signal path

For each side, every frame:

1. **Loop input.** Each side's input passes a DC blocker (rule 14), then `spread` moves the loop's input from each side alone toward the mono sum entering the left side ([Ping-pong](#ping-pong)). The dry path is not blocked.
2. **Write.** The loop input plus `feedback` times the crossed repeat goes through the mode's colour stage, then Tone, then the soft limit, and is written to the buffer.
3. **Read.** The main head reads the buffer `time` ago with the 4-point Catmull-Rom read of [delay](delay.md). Reverse reads with two heads that run backward (rule 22). Shimmer passes the main head's read through the pitch shifter (rule 23).
4. **Out.** `out = output × (cos(θ) × in + sin(θ) × wet)`, with θ = mix × π/2, where `wet` is the read (the sum of the taps, rule 26).

The colour stage sits on the write, so the first echo is already coloured, each repeat passes the colour once more, and several taps share one coloured buffer. Shimmer's shifter sits after the read instead, on the path that feeds both the output and the loop, so the first echo is already shifted and each repeat moves once more.

## Rules

### Both sides and the mix

1. **`in` and `out` are `Stereo`.** A mono cable reads on both sides, and `out` is always stereo ([stereo, rules 5, 7, and 12](stereo.md#rules)). *Why:* spread and ping-pong cross the sides, so the module must hold both.
2. **The mix is equal power:** dry × cos(θ), wet × sin(θ), θ = mix × π/2. *Why:* a delayed signal is mostly uncorrelated with the dry one, so their powers add. Equal power keeps the loudness the same across the knob. *Departure:* Dynamics uses a linear blend ([dynamics, rule 15](dynamics-eq-crossover.md#mix-and-output)), because its dry and processed signals are in phase. A delay's are not.
3. **`output` comes after the blend.** There is no level match. *Why:* matching the loudness would turn a building echo down as it grows.
4. **No time input.** Assignments modulate every knob (ADR-0014). *Why:* Tape's wobble covers the common use of a time input, and the Simple Delay keeps one for exact swings.

### Time

5. **Time is seconds, or a note at the tempo now.** In Notes, the time is the Clock's note length ([clock](clock.md)) at the tempo and the time signature of the frame, read from the tempo, so it also works while the transport is stopped. The note list is the shared one, from "4 bars" down to "1/32 triplet". A note longer than the 16 s limit is held there, as a slow tempo holds one (rule 6).
6. **The longest time is 8 s in Seconds, the end of the Time knob, and 16 s in Notes.** A longer note is held at 16 s and `held` is 1. Reverse holds at 8 s in both (rule 22). *Why:* a long, spacey echo of 1, 2, or 4 bars must stay in time, and a held one does not. In 4/4, 16 s is 4 bars down to 60 BPM, 4 bars dotted down to 90, and 2 bars dotted down to 45. The knob ends at 8 s, so each place on it is a time a hand can set with care. The buffer is sized once.
7. **Memory is allocated at `new`, never in `process`.** One buffer per side holds 16 s, plus 4 ms of headroom for Tape's wobble (rule 20), plus 4 samples: about 6.1 MB for both sides at 48 kHz and 24.6 MB at 192 kHz. Every mode's state (the diffusers, the loop filters, the two Reverse heads, Shimmer's three pitch shifters and their buffers, about 69 KB for both sides at 48 kHz) is allocated at `new` too, so a mode change allocates nothing (hard rule 1). A reset clears no buffer: the line keeps count of what it wrote since, and older samples read as 0. *Why:* a panic, and a swap that brings new voices, reset a Delay on the audio thread, where clearing 6 MB would take longer than a block.
8. **The shortest time is 1 ms, and every read is at least 2 samples behind the write.** *Why:* the read comes before this frame's write, so the newest sample a 4-point read may use is 1 sample old ([delay, rule 6](delay.md#rules), the all-pass case). Some modes have a longer floor: Diffuse (rule 19), Reverse (20 ms, rule 22), and Shimmer (rule 23). Time below a floor is held at the floor, and `held` is 1. *Why Reverse's 20 ms:* each half window is one splice, so below 20 ms the splices come more than 100 times a second and the echo is a buzz, not a sound played backward.

### Time changes

9. **The target is a whole number of samples.** The time after notes, the tempo, and the limits is rounded to the nearest sample. Every head moves toward that target by the mode's rule: Glide, Fade, or a window (rules 10 and 11). *Why:* a head that comes to rest on a whole sample reads the buffer exactly, so Clean's repeats are exact copies (rule 14).
10. **Tape and Analog glide.** The head's delay in samples follows the target through a one-pole smoother with a time constant of 250 ms in Tape and 100 ms in Analog, and snaps to the target when it is within 0.001 samples. The pitch bends while it moves. **A step is at most 0.5 samples per sample**, so the pitch stays between 0.5 and 1.5 times and the read never runs backward through the buffer. So a long jump glides for a long time: 1 ms to 8 s takes about 16 s, and to 16 s about 32 s. Fade is the way to jump (rule 11). *Why:* a one-pole step is a share of the distance, so across seconds it would move the read faster than the write, and the echo would play backward. *Why:* a tape slowing down and a clocked chain with a new clock both bend the pitch ([Raffel and Smith 2010, section 4.1](#sources)). The tape's longer time is its inertia. Reverse takes a new time at its next half window (rule 22).
11. **Clean and Diffuse offer `change`: Fade or Glide, Fade by default. Shimmer always fades.**
    - **Glide:** as rule 10, with a time constant of 100 ms, so the pitch bends.
    - **Fade:** when no fade runs and the head is not on the target, a fade starts: the target differs by 1 sample or more, or the head sits between samples after a glide or after Tape's mode. So a head at rest in Fade always sits on a whole sample. A second head starts at the target, and the two crossfade with a raised cosine over `N = round(30 ms × f_s)` samples. The old head's level is `(1 + cos(π n / N)) / 2` at frame n of the fade, and the new head's is 1 minus that. While a fade runs, a new target waits until it ends. A moving time is therefore followed in steps of 30 ms. Glide follows it smoothly.
    - **The cost of a fade is bounded.** Both heads sit on whole samples, so each reads a buffer sample exactly. One output step is at most the largest step in the buffer plus `sin(π / (2N))` times the difference between the two heads: at 48 kHz, 0.0011 times that difference, and at 44.1 kHz, 0.0012 times. With a buffer that holds a sine of peak A, the extra step is at most `2A × sin(π / (2N))`.
    - **Shimmer** fades its main head whatever `change` holds. `change` is hidden there and keeps its value.
    - **`change` reaches only the modes that show it.** Reverse's main heads, which it keeps in place for when Reverse is left, also fade. *Why:* a Glide left set in Clean would otherwise bend Shimmer's pitch, or leave Reverse's main heads between samples.
12. **There is no Jump.** *Departure:* the issue lists "jump". A head that jumps makes a click. Fade is a jump without the click, so a third choice would add only the click.
13. **A tempo change in Notes is a time change** and follows the same rules.

### Feedback and safety

14. **Feedback is 0 to 100%. At 100%, Clean and Diffuse with Tone at 0 hold their repeats while every value stays below 0 dBFS, the soft limit's knee** (rule 15), with Ping-pong at 0 or 100%. Between those, the difference between the sides fades (rule 27). There is no setting above 100%. Clean's settled head reads whole samples, and Diffuse's all-passes keep every frequency's level, so neither loop loses anything. Diffuse's all-passes keep the level but not the peaks: one section's impulse response sums to `1 + 2g` in size, 1.84 at the default diffusion, so a loud burst can rise past the knee in the loop and lose a little on each pass there. Every other mode, and Clean or Diffuse with Tone not 0, loses a little on each pass, so its repeats fade at 100%: Tape and Analog through their filters, and Shimmer through its shifter's crossfaded heads, its low-passes, and its 20 Hz high-pass. **Reverse nearly holds**, as Clean does. Its two heads always read one window W apart, so whatever repeats every W, which means the frequencies k/W, reads the same on both heads and passes with a gain of 1. The crossfade loses level only between those frequencies. So a tail at 100% settles into a slowly fading comb, which is a buzz at short times. How far the tail fades depends on what was played: a long sound keeps more of its level than a short one, because more of it repeats every W. After a 0.2 s burst at Time 1 s the tail is about 5 dB down a minute later, and after a 2 s burst about 1 dB. A head that is gliding reads between samples and loses a little treble while it moves.
    - **The loop's input is AC-coupled.** Each side's input passes a DC blocker, the output safety's one-pole high-pass at 5 Hz ([output safety](output-safety.md)), before Ping-pong and the write. The dry path is not blocked. Clean's echoes are exact copies of the blocked input, not of the input itself. *Why:* the loop adds what it gets on every pass, so an offset grows by `1 / (1 - feedback)`: tenfold at 90%. A pulse wave at 10% width has an offset of 80% of its peak, and at 90% feedback its echoes would climb past the knee and be bent. A sound has no use for its offset in an echo.
15. **A soft limit sits on every write.** It is exactly linear up to 1 (0 dBFS). Above that it bends smoothly toward 2 and never passes it: `y = sign(x) × (1 + tanh(|x| - 1))`. Its slope is 1 at 1, so the bend has no corner. *Why:* Clean repeats stay exact at every level a signal is meant to have, while a loop at 100% with a loud input can never run away.
16. **A non-finite sample is written as 0**, by the soft limit itself, as in the Simple Delay, and the feedback product is flushed to 0 below 10⁻²⁰ ([delay, rules 4 and 9](delay.md#rules)). *Why:* a bad sample must not circulate, and a fading tail must not end in denormals.
17. **The output is bounded.** Every buffer sample is at most 2 in size (rule 15). A 4-point read can rise above its points by up to 1.25 times (the sum of the sizes of its weights, which is largest halfway between samples). The taps' levels sum to at most 2.5 (rule 26). So `|wet| ≤ 6.25` in every mode but Shimmer. By mode, the largest wet value is:

    | Mode | Largest wet | Why |
    |---|---|---|
    | Clean, Diffuse in Fade | 5 | heads on whole samples, 4 taps |
    | Clean, Diffuse in Glide, Tape, Analog | 6.25 | reads between samples, 4 taps |
    | Reverse | 2.5 | two heads whose levels sum to 1, one tap |
    | Shimmer, Octave up | 5.0 | the main head reads whole samples, the 0.225 f_s low-pass raises a peak by at most its L1 norm, 2.00, and the shifter's 4-point reads by 1.25: 2 × 2.00 × 1.25 |
    | Shimmer, Fifth up | 5.4 | as Octave up, with the 0.3 f_s low-pass's L1 norm, 2.16: 2 × 2.16 × 1.25 |
    | Shimmer, Octave down | 2.5 | no low-pass: 2 × 1.25 |

    The Shimmer rows assume a main head on whole samples. After Tape, Analog, or a Glide, the main head still reads between samples until its fade ends, and the warm shifters keep 60 ms of those reads, so for about 90 ms Fifth up can reach 2 × 1.25 × 2.16 × 1.25 = 6.75. **So the overall bound is 6.75:** `|out| ≤ G × (|in| × cos(θ) + 6.75 × sin(θ))`, where G is `output` as a gain. During a mode or interval blend the shares sum to 1, so the largest wet value is the larger of the two rows.

    These bounds are reached only by a loop pushed past 0 dBFS. The engine's output safety then limits what reaches the speakers ([output safety](output-safety.md)).

### Tone

18. **Tone is a filter in the loop, exact at 0.** Below 0 it darkens the repeats, and above 0 it thins them: **positive Tone cuts bass**, not treble.
    - Below 0, a 12 dB/octave low-pass (Multimode Filter, Q 0.707) moves from 20 kHz at 0 to 1 kHz at -1: `f = 20 kHz × 0.05^|tone|`.
    - Above 0, a 12 dB/octave high-pass moves from 20 Hz to 1 kHz: `f = 20 Hz × 50^tone`.
    - The filter's output is blended with its input by `min(1, |tone| / 0.05)`, so at 0 the loop is untouched and the change near 0 has no step.
    - Each repeat passes the filter once more, so repeats grow darker or thinner as they go.
    - **Flat is easy to find.** 0 is the default and sits at the middle of the knob. There is no catch that holds a drag at the middle. Two resets reach it exactly:
      - **the pointer:** a double-click resets the knob to Flat, as on every one-number control ([panel widgets, shared rules](panel-widgets.md#shared-rules));
      - **the keyboard:** with the knob focused, typing 0 opens its value field holding 0, and Enter sets Flat ([panel widgets, typing a value](panel-widgets.md#typing-a-value)). The project has no separate reset key for a control; this is its keyboard path to a value.
    - A control that comes to rest at the middle's place also gives exactly 0, as every default does ([ui-layer, section 7, rule 5](ui-layer.md#7-the-accessibility-tree)).
    - **Value text** reads "Dark 40%" at -0.4, "Flat" at 0, and "Thin 40%" at 0.4, the share of the way to each end. Only exactly 0 reads "Flat". Any other value reads at least 1%, so -0.004 reads "Dark 1%", because the filter already blends in (above) and the repeats no longer hold at 100%. A typed number still works: -0.4 gives Dark 40%. It is a value-text option in `kudelma-core`, a pair of words for a value that has a centre, and the help pages use it too.

### Diffuse

19. **Diffuse puts a chain of four Schroeder all-passes in its colour stage.**
    - Their lengths are 1.9, 2.9, 4.3, and 6.1 ms, each rounded to the nearest prime number of samples. The primes differ, so the lengths are mutually prime.
    - Their gain is 0.7 × diffusion.
    - The read is shortened by the chain's length, so the echo is centred on `time`: the chain smears it around that time, and its direct part, the all-passes' first output, arrives early by the chain's length.
    - The right side's lengths are 7% longer, rounded to their own primes, so the two sides decorrelate. Both sides share one time, so **the shortest time in Diffuse is the right chain's length plus 2 samples, about 16 ms, times the number of taps**: tap 1 must still read at least 2 samples behind the write. At 48 kHz that is 16.3 ms with one tap and 65 ms with four.
    - *Why:* each pass smears every repeat once more, so the echoes turn into a wash. Schroeder sections are flat in level ([JOS, Schroeder all-pass sections](#sources)). JOS calls 0.7 a typical gain. Dattorro (1997, Part 1, section 1.3.1) finds the best diffusion nearer 0.5 than 1, and gains near 1 buzz, so 0.7 is the top.

### Tape

20. **Tape puts a saturation and a loss filter in its colour stage, and moves the read head with a wobble.**
    - **Saturation:** `tanh`, at unity gain for small signals, before the soft limit, with first-order antiderivative anti-aliasing. Each output is `(F(x_n) - F(x_(n-1))) / (x_n - x_(n-1))` with `F(x) = ln cosh(x)`, the integral of `tanh`, and `tanh((x_n + x_(n-1)) / 2)` when the two inputs are within 10⁻⁵ of each other (Parker et al. 2016, eq. 9, eq. 10, and eq. 20). `ln cosh` is computed as `|x| + ln(1 + e^(-2|x|)) - ln 2`, so it never overflows. At low levels the stage is the average of two samples (section 4 of the paper): a delay of half a sample on each pass, which the time does not correct, and a treble loss that the loss filter counts as its own (below). *Why:* `tanh` makes harmonics with no upper limit, and those above half the sample rate fold back as tones that are not in the music. The anti-aliased form folds back far less at the cost of one more `ln` and `exp` a sample.
    - **Loss:** a 12 dB/octave low-pass at 6 kHz and a 6 dB/octave high-pass at 40 Hz. **The saturation's two-sample average is part of the loss.** It passes `cos(π f / f_s)` at f: at 48 kHz, -0.69 dB at 6 kHz, -2 dB at 10 kHz, and -6 dB at 16 kHz. So the low-pass's Q is `0.5 / cos(π × 6 kHz / f_s)`, 0.541 at 48 kHz, and the two together are 6 dB down at 6 kHz on each pass, as a Q of 0.5 alone would be. Above 6 kHz they fall a little faster than the low-pass alone. *Why:* playback loses high frequencies more as they rise, and faster at a lower tape speed (Chowdhury 2019, eq. 13). The paper's full loss model is far darker than an echo wants, because a real machine corrects part of it with playback equalisation. So the spec fixes a filter that follows its trend, tuned by listening. The cutoff is held at 0.45 f_s, and the Q at 0.707 at most, the most a 12 dB/octave low-pass takes with no peak. So "6 dB down at 6 kHz" holds from a rate of 24 kHz up; below that the loss is darker, and it never has a peak. *Why the Q is held:* at 8 and 11.025 kHz the full make-up would be Q 3.2 at the held cutoff, which lifts the saturation's harmonics near it by about 7 dB.
    - **Wobble moves the read, never the time.** The head's delay is the glided delay plus `wobble × depth × (wow + flutter)`, where:
      - **Wow** is `1.5 ms × sin(2π × 0.4 Hz × t)` plus `1.5 ms × r(t)`. r(t) is a seeded random value in [-1, 1], drawn once a second and joined to the next by a raised cosine, `r_k + (r_(k+1) - r_k) × (1 - cos(π u)) / 2` for u from 0 to 1 over the second.
      - **Flutter** is `0.05 ms × sin(2π × 6 Hz × t)`.
      - **depth** is `min(1, T / (N × 30 ms))` for the glided time T and N taps, the first tap's time over 30 ms, so the wobble never reaches the 2-sample floor at short times.
      - **The amount glides** to `wobble × depth` over 250 ms, for the taps the heads move to, so turning Wobble or entering Tape does not step the pitch. When the heads settle at once (a load or a reset), the amount starts at `wobble × depth` for the time they settle on. At every frame the amount used is at most `depth`, for each set of taps, so a time that shortens while the amount glides still never reaches the floor.
      - **Leaving Tape or Analog** leaves every tap where its wobble put it, each set of taps by its own offset, and a running fade goes on. The amount starts again from 0, on that frame too, so a mode with a wobble of its own does not take the old amount for one frame. *Why:* the read would jump by the whole offset for one frame, a click that the loop would write back.
      - The offset is at most 3.05 ms. Its pitch change, the offset's slope, is at most 0.38% from the wow's sine, 0.47% from r(t), and 0.19% from the flutter: about 1% at 100% wobble.
      - The read is clamped between 2 samples and 16 s plus 4 ms, inside the buffer's headroom (rule 7).
    - *Why:* small changes in a motor's speed make the pitch drift, and a delay line moved in time models them (Chowdhury 2019, section 4.4). A bounded offset is used, not a speed that drifts, because a drifting speed adds up to a random walk with no bound. The depth is set for character, well beyond a tape machine in good order.
    - Hysteresis is not modelled. It needs a solver run several times a sample (Chowdhury 2019, section 3.2) for little gain in an echo.

### Analog (B3)

21. **Analog models a long clocked chain of storage cells, N = 4096.**
    - **The clock** for time T is `f_clock = N / (2T)` ([Raffel and Smith 2010, section 2.1](#sources)).
    - **The loop filter** is two 12 dB/octave low-passes in series, at `f_clock / 3`, held between 1.5 kHz and the lower of 16 kHz and 0.45 f_s, as Tone's is. Together they are a 4th-order Butterworth low-pass: Q 1.3066, then Q 0.5412, from its pole angles `(2k + 1) π / 8` ([Smith, *Introduction to Digital Filters*](#sources)). One pass is 3 dB down at the cutoff. Because the cutoff follows the clock, a longer time is darker. The filters' settings change only when the cutoff moves by more than 0.1%, so a glide does not recompute them on every frame. *Why:* a chain sampled at `f_clock` passes nothing above `f_clock / 2`, and its filters sit between a third and a half of it. Some echoes go as low as 1.5 kHz (Raffel and Smith, section 2.2). Tying the cutoff to the clock is their switched-capacitor variant.
    - **Roughness:** `p(u) = u + a·u² + b·u³`, with `a = 2hf`, `b = -4hf`, `h = 0.04 / √2`, and `f = 1 / (1 + 3h)` (a ≈ 0.052, b ≈ -0.104). A full-scale sine gets 2.83% of each harmonic against its fundamental, 4% distortion in all. That is 1% for every 1,024 stages (Raffel and Smith, section 4.4). It sits after the filters.
    - **Its input is bounded:** `u = bend(x, knee 1, ceiling 1.5)`, the soft limit's shape (rule 15) with a lower ceiling. It is exact below 1, so the 4% holds at full scale. It keeps any input, however large, within 1.5, inside the range where p rises, about -1.63 to 1.96, and it has no corner. *Why:* the stage takes the input plus the repeat, which has no bound of its own, and past -1.63 the cubic turns back down, so without `bend` a louder input would come out quieter.
    - **No anti-aliasing.** At short times the cutoff is up to 16 kHz, so some of the roughness's harmonics land above half the sample rate and fold back. At 4% distortion they are about 28 dB down, and the loop filter cuts them again on every pass. *Why:* an antiderivative method, as Tape's (rule 20), adds a two-sample average to every pass, which would pull the loop's response away from the cutoff the clock sets.
    - **A 20 Hz high-pass** in the loop, after the roughness, removes the DC its even term makes.
    - **Wobble:** the read moves by Tape's wow at half its depth, with no flutter, as a slow drift of the clock. Its depth comes from the first tap's time, as Tape's does (rule 26).
    - **No compander and no hiss.** *Why:* a compander exists to hide the chain's noise (section 3). A digital line has none. Hiss in a loop would never let the tail ring out.

### Reverse (B3)

22. **Reverse reads with two heads that run backward, driven by one shared window clock.**
    - **The window W** is the time, from 20 ms to 8 s, held at either limit with `held` 1 (rules 6 and 8). *Why 8 s:* a head reads back across up to two windows, and the buffer is 16 s.
    - **The clock runs in halves of H = round(W / 2) samples**, at least 1, so every restart falls on a frame. At the start of each half it reads the time, so a new W takes effect at the next half and never inside one.
    - **Within a half**, the clock's phase u = n / H runs from 0 toward 1. The head that is rising has level `sin²(π u / 2)` and the head that is falling has 1 minus that, `cos²(π u / 2)`, so the two levels always sum to 1, whatever W is, with one sine a frame. At the end of the half the roles swap.
    - **A head restarts when its level is 0**, at the start of its rising half. Its delay starts at 2 samples and grows by 2 samples every sample, so it reads backward at the speed of the tape, a pitch change ratio of -1 (Dattorro 1997, Part 2, section 4.4.3), on whole samples. It lives for two halves, so over its life its level is a Hann window. A head born in a half of H_1 and falling in one of H_2 ends below `2 + 2(H_1 + H_2)` samples, so even across a change of window it reads within 16 s plus 2 samples, inside the buffer.
    - **On entry the falling head starts at `2 + 2H`** at level 1, as if it had already lived one half, so Reverse starts at full level. Until 1.5 windows after the input begins, a head still reads back to before it, which is silence.
    - **The heads run while Reverse is heard:** in Reverse, and while a blend fades it out. They start only from no share, on entry or on the frame the heads settle after a load or a reset. So a change back within 30 ms finds them where they were (rule 28). Both sides share one clock.
    - **A 20 Hz one-pole high-pass** is Reverse's colour stage. *Why:* Reverse plays DC and the lowest lows at a gain of 1, so a loop at full feedback would hold them.
    - *Why:* a splice crossfaded with raised-cosine quadrants has no click (Dattorro 1997, Part 2, section 6.2.12). One clock for both heads keeps the sum at 1 when W changes.
    - *Limit:* the levels sum to 1, so on material that differs between the two heads the sum dips 3 dB at each crossover, a swell at `2 / W`. That is the price of a loop that stays bounded: levels with equal power would raise the loop's gain to √2 at each crossover. At very short times the swell is a buzz.
    - With feedback, a repeat is read backward again, so it plays forward. This is expected.
    - Reverse plays one tap.
    - **What a player hears.** Reverse plays one echo and has no wobble. Taps, Change and Wobble come back when you leave Reverse, with the values you set. Reverse swells at each splice. At very short times it turns into a buzz. At 100% feedback Reverse fades very slowly and settles into a buzz.
    - **To hear it at its best:** Play short notes. Set Time to 1 s and Mix to 50%. Each note's echo swells into the note.

### Shimmer (B3)

23. **Shimmer moves every repeat by the interval.** Its ratios are exactly 2 (octave up), 3/2 (fifth up), and 1/2 (octave down).
    - **The path:** the main head reads the buffer, by Fade (rule 11), and its read goes through the pitch shifter for the interval. The shifter's output is the wet signal and the repeat that feeds back. So the first echo is already shifted, and each repeat moves once more.
    - **Three shifters, kept warm.** Each side has one shifter per interval, each with a fixed ratio, and all three run in every mode on their own sources (rule 24). So when Shimmer starts, or its interval changes, the shifter that comes in already holds a full window of its source: it never meets an unwritten edge of its buffer, and never folds back the history another interval wrote.
    - **The time:** the shifter's heads sit `2 + W / 2` samples behind its input on average (rule 25), 1441 samples at 48 kHz, so the main head reads that many samples sooner, rounded to a whole sample, and the echo is centred on `time`. Where W is odd, as at 22.05 kHz, the mean falls halfway between samples, so the echo is half a sample early. Before Octave up and Fifth up, the low-pass delays the echo a little more at low frequencies: 3 samples and about 2 (rule 24). The shortest time in Shimmer is the rounded mean plus 2 samples, about 30 ms.
    - **A new interval** crossfades the outgoing shifter's output with the incoming one's over 30 ms with a raised cosine, with plain shares that sum to 1. A second change within the 30 ms follows rule 28: back to the interval fading out turns the blend round, and a third interval drops the one with the smaller share, a step of at most half the difference between the two shifters' outputs. The repeats already in the buffer keep the pitch they reached, and the next pass moves them by the new interval.
    - Shimmer plays one tap.
    - **What a player hears.** The repeats climb once per pass and get darker as the low-pass cuts them. Octave up is darker than Fifth up, by design. The echo is a little soft. A new Interval shifts the next repeat. Repeats already in the loop keep their pitch and fade away. At 100% feedback the repeats fade slowly, as the low-pass and the shifter keep a little loss on each pass.
24. **Before an upward shift, a low-pass at `0.45 × f_s / ratio` sits between the main head and its shifter:** 0.225 f_s before Octave up and 0.3 f_s before Fifth up. Each is an 8th-order Butterworth low-pass, four 12 dB/octave Multimode Filter sections. Octave down takes the main head's read directly. Shimmer's colour stage, on the write, is a 20 Hz one-pole high-pass, as Reverse's is.
    - *Why:* reading at twice the speed folds everything above a quarter of the sample rate, and repeats that climb by octaves would otherwise reach it in a few passes. *Why on the read:* each shifter then takes only what it can shift without folding, and the buffer keeps the whole band for the other intervals and modes.
    - **The low-passes and the shifters run in every mode,** on the main head's last tap, so they are settled when Shimmer starts. They are cleared only by `reset`.
    - *Why the high-pass:* Octave down hands each repeat's energy down an octave, so at high feedback it all passes below 20 Hz on its way out; the high-pass takes it out there.
    - *Limit:* the band just above the fold point, `0.5 × f_s / ratio`, is cut only a few dB, so a little folding remains in the top of a shifted repeat. The filter cuts it again on every pass. At 0.45 × f_s and Octave up it is more than 45 dB down. Octave down's 4-point read leaves images: with 0.4 f_s in, an image sits at 0.3 f_s, about 8 dB under the wanted tone.
25. **The pitch shifter is a plain algorithm in `kudelma-dsp`:**
    - It has its own small buffer of 60 ms, and two heads over a window W of that buffer's longest delay less 2 samples: 2878 samples at 48 kHz. Its ratio is fixed.
    - Each head's delay d moves by `(1 - ratio)` samples per sample (Dattorro 1997, Part 2, section 4.4.3) and wraps inside `[2, 2 + W)`. The second head stays W/2 from the first.
    - The first head's level is `sin²(π (d - 2) / W)`, and the second's is 1 minus that, its own `sin²` because it sits half a window away. So the levels sum to 1, and a head's level on the frame it wraps is at most `sin²(π |1 - r| / W)` within f32 rounding, about 10⁻⁶.
    - It reads, then writes, so its mean delay is exactly `2 + W / 2` samples.
    - *Limit:* a steady tone comes out as lines `2 |1 - r| f_s / W` apart: 33.4 Hz for Octave up, and 16.7 Hz for Fifth up and Octave down. The strongest line is the one nearest r times the tone.
    - A shorter window flutters more, and a longer one smears more. 60 ms is the middle choice.
    - MT-FX-06 (Pitch shifter, #1011) wraps the same algorithm later.

### Taps (B3)

26. **`taps` = N splits the time into N taps.**
    - Tap k reads at `k × T / N`, rounded to a whole sample, and is heard at level `(N - k + 1) / N`, so the taps' levels sum to `(N + 1) / 2`.
    - All taps move together. In Fade every tap gets its second head at once and they share one crossfade. In Glide every tap moves toward `k × T / N` by the same one-pole share, all scaled alike so that no tap moves more than 0.5 samples per sample (rule 10), so the taps converge to their ratios, keep them, and arrive together. Taps that start on rounded samples, off their ratios by up to half a sample, reach them as they go, with no jump. When they arrive, an inner tap left between samples fades to its whole sample over the shared 30 ms, so taps at rest always read the buffer exactly. *Why:* rounding it there at once would jump it by up to half a sample, a click on high frequencies.
    - **A change of `taps` is a Fade**, in Glide too: the new taps start on the second heads at their new times and levels, and both sets crossfade over the shared 30 ms raised cosine. While a fade runs, a new count waits, as a new time does.
    - **The shortest time is the mode's floor times N** (rule 8), so the first tap still reads at the floor: with 4 taps, 8 samples in Clean, and four times the right chain plus 2 in Diffuse.
    - Tape's and Analog's wobble moves every tap by the same offset, and its depth comes from the first tap's time, `T / N` (rules 20 and 21). While taps fade, each set's wobble uses its own first tap's depth, so the change of depth falls inside the fade.
    - The last tap, at T, is the one that feeds back, **at full level**: the loop takes its read before the `1 / N` it is heard at. So the repeats keep their level from `feedback` alone, whatever N is.
    - With one tap the module is a plain delay.
    - Reverse and Shimmer play one tap, and `taps` is hidden there.
    - *Why:* a short rhythm inside each repeat, from one control.

### Ping-pong

27. **Ping-pong s crosses the sides.**
    - **The loop's input:** `in_L = (1 - s) × x_L + s × (x_L + x_R) / 2` and `in_R = (1 - s) × x_R`. At 100% the mono sum enters the left side only. It is halved so a centred sound, the same on both sides, keeps its level. A sound on one side only drops 6 dB at 100%.
    - **The feedback is blended:** `fb_L = (1 - s) × y_L + s × y_R` and `fb_R = (1 - s) × y_R + s × y_L`. That is `M = (1 - s) × I + s × Swap`, whose gains are 1 for what the two sides share and `1 - 2s` for where they differ, so it never adds level and the loop stays bounded.
    - **At 0, Off,** each side echoes into itself.
    - **At 100%, Full,** a sound enters on the left. The first echo plays on the left, and the repeats go right, left, right: ping-pong, every repeat the same way up.
    - **In the middle** the difference between the sides fades on every pass, so the repeats move toward the centre. At 50% every repeat after the first is the same on both sides, like a mono delay. *Why accept it:* many rooms and phones play in mono. A crossing that kept the stereo width in the middle would have to make some repeats partly opposite in sign, and a centred sound's third repeat at 50% would then fall about 9.5 dB when the sides are summed. Repeats that drift toward the centre stay whole in mono.
    - *Why one knob:* a ping-pong switch beside a width knob would be two controls for one idea.

### Mode changes, seeds, and state

28. **A mode change keeps the buffer.**
    - The incoming colour stage is reset first, then crossfaded with the outgoing one over 30 ms with a raised cosine. Each stage takes the square root of its share on its input and again on its output, `√l × colour(mode, √l × x) + √(1 - l) × colour(from, √(1 - l) × x)` for the level l. So a stage that starts from rest meets a signal that rises from 0 with its level, a stage going out is silent on its last frame even while its memory, such as Diffuse's all-passes, still rings, and a linear stage passes its share in all, so Clean stays exact. The repeats already in the buffer take the new colour on their next pass.
    - **A second change within the 30 ms goes on from the level now.** A change back to the mode being left runs the same blend back, with no step and no reset. A change to a third mode keeps the stage with the larger share, and the new mode, reset, takes the other's place at the same level. Only the stage dropped then steps, by about its share of the signal.
    - A change in where the head reads, such as Diffuse's shorter read or Shimmer's 30 ms, is a Fade (rule 11).
    - **Moving into or out of Reverse or Shimmer crossfades the old read path with the new one** over the same 30 ms, with the same level l: `l × new + (1 - l) × old`, on both the wet signal and the repeat. This is the colour blend's law, not a departure from it: for a linear stage, `√l × √l = l`. A read has no memory to clear, so the square roots are not needed. Levels with equal power would give the loop a gain of √2 at the middle of the blend, and at entry the two reads start correlated: Reverse's falling head is 2 samples from the main head's.
    - **A third mode within the 30 ms drops the read with the smaller share** at once, as it drops a stage. The wet signal then steps by `l × (new read - dropped read)`, with l at most 0.5: at most half the difference between the two reads, which rule 17's rows bound.
    - Shimmer's interval blend (rule 23) runs by these same rules, with one blend for both.
    - *Why:* the echo keeps playing through a change, as a performer expects.
29. **Every random motion has a fixed internal seed, and the right side's seed is offset from the left's.** The right side's sines start a quarter period later. There is no Seed parameter. *Why:* the output is bit-identical on every run (hard rule 3), and the two sides wobble apart.
30. **`reset` clears the buffers, the filters, and the heads, and snaps every smoother.** `param_glide` gives each smoothed parameter its time. `copy_state_from` takes over the buffers and every running state, so a replacement keeps the echoes.
31. **Block-size invariant.** Every smoother, head, window, and fade steps once per frame, so 1 frame or 512 give the same output (hard rule 2).

## Panel

- **The order:** header; the ports, `in` on the left and `out` on the right; the Taps face, 24 × 6 units ([below](#the-taps-face)); a row of choices; then two rows of controls.
- **The select row:** Mode, Time mode, Note (in Notes), then Change (Clean and Diffuse) or Interval (Shimmer). Time mode and Change are two-way boxes. The Note is a select list: a note length is a named choice ([panels, Choice names](panels.md#choice-names)).
- **First knob row:** Time (in Seconds), Feedback, Tone, then Wobble (Tape and Analog) or Diffusion (Diffuse).
- **Second row:** Taps (Clean, Tape, Diffuse, Analog), Ping-pong, Mix, Output. Taps is a Number, because a count of things is a Number, not a knob ([module audit](../research/2026-12-06-module-audit.md), A-30); it stands one grid row below the knobs' top, so its box is level with their dials and its caption is clear of the first row's captions.
- **Rows close up.** A hidden control's row closes up and is centred again (ADR-0030). Each row holds at most four controls, and at least two in every mode and time mode (Mode and Time mode; Feedback and Tone; Ping-pong, Mix, and Output), so no row ever empties. The tile is as wide as four controls, and its height is the same in every mode.
- **The Echo time text** is the `time_now` display's own text (`DisplaySpec::text`), which the module forms from the display values and the parameters. The display's label is "Echo time", so it and the Time knob differ by name in the accessibility tree. A sub-patch's surface that exposes `time_now` shows it as a text readout of width 12.
  - Seconds: "375 ms". Notes: "1/8 dotted, 375 ms".
  - A time is in the one format for seconds ([module faces, The taps face](module-faces.md#the-taps-face)): two decimals below 1 ms, one decimal from 1 to 100 ms ("16.0 ms", "1.4 ms"), whole milliseconds to 1 s ("375 ms"), and one decimal from 1 s ("1.5 s", "8.0 s"). The spoken line says it the same way.
  - Held: "4 bars, held at 16.0 s" in Notes, or "held at" and the time alone in Seconds. The figure is the `time_now` display value, so it is the real limit: 16 s, 8 s in Reverse, or the floor in Diffuse and Shimmer, such as "held at 16.0 ms".
  - On a surface the text readout is a node in the accessibility tree, with its text as its value, and its value is sent at most every 250 ms, as every live value is ([ui-layer, section 7](ui-layer.md#7-the-accessibility-tree)).
- **The face** is the **Taps** archetype ([module faces, The archetypes](module-faces.md#the-archetypes)), built with [#951](https://github.com/brylie/LoomDSP/issues/951).

### The Taps face

- **Spoken line, written first:** "Delay, Tape. 375 ms, a dotted eighth. Feedback 50%, 10 echoes above minus 60 dB."
  - The name is the module, the face, and the mode.
  - The time is said as the readout shows it, with "held at" when it is held: "Delay, Clean. Held at 16.0 s, 4 bars."
  - With more than one tap, the count follows the time: "375 ms, 4 taps."
  - The echoes are counted from the first, which is at full level, and are those whose level from feedback alone is above -60 dB: `ceil(log(0.001) / log(feedback))`, at least 1. An echo exactly at -60 dB is not above it, so at 10% the count is 3: the first echo, one at -20 dB, and one at -40 dB. Feedback is said in percent.
  - At 0% the line says "Feedback 0%, 1 echo." The count follows the feedback itself, as the face's stems do, not the rounded percent: at 0.4% the line says "Feedback 0%, 2 echoes above minus 60 dB.", since the second echo is at -48 dB. A count of one is always said as "1 echo".
  - At 100% it says "repeats hold" in Clean and Diffuse with Tone flat, and "repeats fade slowly" in the other modes. It says "repeats hold" only when the feedback is exactly 100%, as Tone reads "Flat" only at exactly 0: at 99.6% the figure reads 100% but the repeats still fade.
  - Reverse and Shimmer say no count: "Delay, Reverse. 375 ms. Feedback 50%." and "Delay, Shimmer, octave up. 375 ms. Feedback 50%." Held: "Delay, Reverse. Held at 4.0 s. Feedback 50%." At exactly 100% they add "repeats fade slowly".
  - In Seconds the note name is given only when the time is within 1% of a note at the tempo.
  - The line is read on focus and on change. It reads the display values from the same reading as the readout, so the two always agree, and it changes as a live value does, at most every 250 ms ([ui-layer, section 7](ui-layer.md#7-the-accessibility-tree)).
  - A Delay in a slot says its line on the slot's tile, which draws its panel.
- **How it is drawn** (Agreed with #951): [module faces, The taps face](module-faces.md#the-taps-face) gives the fixed logarithmic axis from 1 ms to 8 s, the ticks, the linear stem heights, the merge, the band, the readouts, and the handles that meet. Stem k of repeat r sits at `r × T + k × T / N` at `feedback^r × (N - k + 1) / N`, because the tap at T feeds back at full level (rule 26). T is the time the module moves to, from the same function its processing uses, so a held time and a mode's floor draw true. The Time handle sits at the Time knob's value, at the height `1 / N`; when T is held or floored, it sits off the stem at T, with no guide line, and the readout, its hover text, its description, and the words say "held at" and T. The Feedback handle moves up and down, on the first stem of the second repeat; its description says "the height of the second repeat". Reverse and Shimmer draw no second repeat, so there the Feedback handle is a hollow mark at (2T, feedback), its description says "the level the next pass comes back at", and the face says "Repeats follow the mode." In Notes mode the Note handle takes Time's place, and the focus moves with it: it sits at the note's own length, steps through the select's order, and snaps to the note whose true place is nearest when dragged. A mark past 8 s sits at the end with an arrow. A band to `time_now` shows only while an assignment moves the time.
- **The face replaces the preview** (Agreed with #951, Implemented with #951): it takes the place of the shape preview and the Echo time readout. Its readouts say "Time 375 ms" or "Note 1/8 dotted, 375 ms", and "Feedback 50%". The spoken line is in the face's node, which is in the tree at every zoom, and not in the tile's description. The Echo time text stays with the module, on its `time_now` display value, so a sub-patch's surface that exposes `time_now` still reads "1/8 dotted, 375 ms" and "4 bars, held at 16.0 s", through the display's own text (`DisplaySpec::text`).
- **Ping-pong** (Agreed with #951): both sides share one time, so the face draws every repeat. When Ping-pong is above Off, the description and S add what it does to the sides (rule 27), with the knob's own text: "Ping-pong Full: repeats alternate sides."; above 50%, "Ping-pong 75%: repeats alternate sides and move to the centre."; at 50%, "Ping-pong 50%: repeats after the first are centred."; and below 50%, "Ping-pong 40%: repeats move to the centre."
- **What tells the modes apart:** the shape of the repeats ([module faces, The taps face](module-faces.md#the-taps-face), The stems). In Clean they are plain stems. In Tape they stand a little early or late by Wobble, each with a tick at its even place, until the Tape form below is built. In Diffuse they are bars that widen by Diffusion on each pass. In Analog their dots get smaller on each pass. The dry sound is a stem at the axis start, named "Dry".
- **Tape mode** (Agreed, Brylie, 2026-12-12; not built yet): the face draws a closed loop of tape on a linear time axis, a write head, and a read head at each tap, which glide with the time and wobble with Wobble on a stated scale. Echoes born at the write head from the input travel along the tape, and come back fainter by the feedback each time they pass the last head ([module faces, The Tape form](module-faces.md#the-tape-form)). Time sits over the tape and Feedback over the write head. The spoken line adds the wobble: "Wobble 30%, the read moves up to 0.9 ms. The heads' swing is drawn larger than the axis."
- **Reduced motion:** there is no playhead. The stems are a still picture. In Tape mode the tape is a still snapshot each second, the heads hold still with no wobble, and a glide steps every 250 ms. Otherwise only the band moves, under an assignment on the time, and with reduced motion it steps every 250 ms. A tempo ramp, such as an assignment on the tempo in Notes mode, redraws the stems and the beat ticks at most every 250 ms with reduced motion, and at most every 100 ms without; an edit of the tempo or the time signature redraws them at once ([module faces, The taps face](module-faces.md#the-taps-face)).
- **Tokens:** the audio role colour, the existing face dim for the faded stems and the dry sound, and the look of every handle. The sizes `faces.taps.stem_least`, `faces.taps.adrift`, and `faces.taps.smear` shape the stems.

## Acceptance criteria

- [x] Registers as `core.fx.delay` in `ALL`, passes `panels_follow_the_spec`, `parameters_in_hz_and_seconds_are_logarithmic`, and the named-choice test, and builds for `wasm32-unknown-unknown`. (test)
- [x] Clean, feedback 0, mix 1, a time of a whole number of samples: an impulse of 1, the soft limit's knee, comes out once, at exactly the time in samples, with value 1 after the loop's DC blocker: every sample of the echo equals the blocked impulse (rule 14). An impulse of 1.5 comes out as the soft limit of the blocked one (rule 15). (unit test)
- [x] Clean, feedback 50%, Tone 0, spread 0, a whole-sample time, input below 0 dBFS: each output sample is exactly the blocked input one time ago plus 0.5 times the output one time ago. (unit test)
- [x] Feedback 100%, Tone 0, Ping-pong 0, whole-sample time: in Clean a burst at -7 dBFS, and in Diffuse a 10 ms burst at -40 dBFS, still has its level after 60 s, within 0.1 dB, and no buffer value passes 1. (unit test)
- [x] Feedback 100%, full-scale stereo noise for 60 s, every mode and every interval, 4 taps where shown, output +12 dB: every output sample is finite and within rule 17's bound for its mode, and no buffer sample is above 2 in size. Tape to Shimmer at Fifth up stays within 6.75. (unit test)
- [x] Feedback below 100%, every mode: after the input stops, the tail falls 60 dB within the time feedback alone predicts, plus 1 s, and not much faster: the energy after four echoes is still at least 0.65 of what feedback alone predicts in Tape, 0.85 in Analog for a burst at about 300 Hz, well under its loop's cutoff, and 0.95 in Clean and Diffuse. (unit test)
- [x] Notes mode: at 120 BPM, "1/8 dotted" is 0.375 s, "4 bars" at 60 BPM, "4 bars dotted" at 90, and "2 bars dotted" at 45 are exactly 16 s and not held, and at 20 BPM "2 bars" is held at 16 s with `held` 1. An impulse comes back after 16 s to the sample, the same at block sizes 1, 77, and 512 (`long_notes_reach_16_seconds`, `a_four_bar_echo_comes_back_after_16_seconds`). Diffuse with 4 taps and time 10 ms holds at four times its floor with `held` 1. (unit test)
- [x] Taps: with 4 taps an impulse comes out at T/4, T/2, 3T/4, and T at levels 1, 3/4, 1/2, and 1/4, and the next repeat keeps the feedback's level. A change of `taps` crossfades within the Fade bound. In Glide, inner taps reach their whole samples with no click on a 10 kHz sine. Leaving Tape or Analog with 4 taps does not step, to Clean or to the other. In Tape and Analog, Taps 1 to 4 at 60 ms and full wobble crossfades within the Fade bound, and leaving Tape while taps fade lets the fade go on. (unit test)
- [x] Fade: a new time starts a 30 ms raised-cosine crossfade whenever the head is not at rest on the target (rule 11), and the echo lands at the new time to the sample. With the buffer holding a sine of peak A, no wet step is larger than the sine's largest step plus `2A × sin(π / (2N))`, at 44.1 and 48 kHz. Glide: on the module, the echo follows a one-pole smoother of 100 ms in Clean, or 250 ms in Tape, and a jump from 375 ms to 8 s never plays backward. (unit test)
- [x] Tape: at 100% wobble, the read's offset is never more than 3.05 ms, its slope never more than 1.1%, and the read never closer than 2 samples, at times from 1 ms to 8 s. On the module, at 1 ms, 3 ms, 8 s, and 16 s, the offset stays within `depth × 3.05 ms` from the first frame. (unit test)
- [x] Ping-pong Full: an impulse on the left gives repeats on the left, right, left, right, each in one side only and each positive. Ping-pong 50%, Clean: every repeat after the first is the same on both sides. (unit test)
- [x] Equal-power mix: with uncorrelated dry and wet at equal power, the output power at mix 0.5 is within 0.1 dB of the power at 0 and at 1. (unit test)
- [x] Mono input: a mono cable into `in`, through the engine, gives equal sides of `out` at spread 0 in Clean. (unit test)
- [x] A pulse wave at 10% width and 90% feedback, for 10 s, never reaches the knee: the loop's DC blocker keeps its offset out (rule 14). (unit test)
- [x] Tone at -1 and +1 filters each pass by the Multimode Filter's own magnitude response, within 0.1 dB. Diffuse at 100% diffusion smears an echo over many samples, and at 0% gives one impulse. (unit test)
- [x] A mode change into or out of Diffuse gives no step in the output, with a loud input running, and nor does one that comes back within 30 ms. One that goes on to a third mode steps by no more than the dropped stage's share of the input. Every mode, with a change to the next mode, is identical at block sizes 1, 77, and 512. (unit test)
- [x] Tape's saturation folds back at least 10 dB less than a plain `tanh` for a full-scale 10 kHz sine at 48 kHz. Tape's loss per pass, the average included, is 6 dB down at 6 kHz, within 0.1 dB, at 44.1 and 48 kHz. At 8 kHz it has no peak: from 200 Hz up it only falls, and never rises above 0 dB. (unit test)
- [x] Tone's value text is "Dark 40%" at -0.4, "Flat" at 0 only, "Dark 1%" at -0.004, and "Thin 40%" at 0.4. The readout reads "1/8 dotted, 375 ms" at 120 BPM in Notes and "held at 16.0 s" when held, in the one format for seconds, also on a sub-patch's surface. The face takes the shape preview's place, and the face's node holds the spoken line, at every zoom, also for a Delay in a slot, while the tile's description does not (`the_delays_face_says_its_line_and_its_tile_does_not`). The line changes only with a new reading of the display values. (unit test)
- [x] One reference render per mode in `crates/kudelma-modules/tests/reference/`, identical at block sizes 1, 77, and 512. (test)
- [x] `tests/no_alloc.rs`: every mode, while the mode, time, time mode, tempo, and every knob change, allocates nothing. (test)
- [x] `param_glide`, `copy_state_from`, and the normals tests pass for the module. (test)
- [x] Analog (B3): a longer time is darker. The loop's low-pass is at `f_clock / 3`, held between 1.5 kHz and the lower of 16 kHz and 0.45 f_s: one pass is 3 dB down at the cutoff, at 0.1 s and at 1 s, through the module. At 8 kHz it has no peak. The roughness rises over every input the stage can get, and a full-scale sine's first echo has 4% distortion. At 100% feedback no DC builds up. (unit test)
- [x] Reverse (B3): a rising ramp comes out falling, windowed, and the two head levels sum to 1 at every frame, also across a change of time. A Delay created in Reverse does so from its first window. Its window is held between 20 ms and 8 s. At 100% feedback after a 0.2 s burst at Time 1 s, the tail stays bounded, never grows past its first second, is at least 3 dB down 57 s later, and holds no DC and nothing building below 20 Hz. A change into or out of Reverse, and one back within 30 ms, stays within the Fade bound. (unit test)
- [x] Shimmer (B3): for a sine at 440 Hz in the first repeat, the strongest line is the one nearest 880 Hz, and each head reads at exactly twice the speed; Fifth up and Octave down likewise at their ratios. For Octave up, a sine at 0.45 × f_s is at least 45 dB down where it enters the shifter, and 0.3 f_s at least 30 dB; for Fifth up, 0.4 f_s at least 45 dB. A change of interval with 0.4 f_s playing folds nothing back: the 0.2 f_s line is at least 45 dB under. A change into, out of, or within Shimmer stays within the Fade bound, and Clean to Reverse to Shimmer within 15 ms within rule 28's bound. At 100% feedback, Octave down's tail is bounded, never grows, and holds no DC. (unit test)
- [x] A help page in `docs/modules/`, a module sheet looked at before review, the catalogue status, and one example patch per build pull request. The help page says that Clean's default Fade fades to a new time, while Glide and Tape bend the pitch. (checks)

## Out of scope

- **Tape hysteresis** (rule 20) and **compander noise** (rule 21).
- **Self-oscillation above 100% feedback.** This module holds at 100% and goes no further.
- **Per-tap levels, times, and pans.** `taps` gives a fixed rhythm.
- **Freeze and buffer repeat** are their own modules: MT-FX-08 (#1014) and MT-FX-04.
- **A time input in seconds.** The Simple Delay keeps one (rule 4).

## Sources

1. J. O. Smith III, *Physical Audio Signal Processing*, CCRMA, Stanford University, online book, sections "Schroeder Allpass Sections" and "Allpass from Two Combs". https://ccrma.stanford.edu/~jos/pasp/
2. J. Dattorro, "Effect Design, Part 1: Reverberator and Other Filters", *J. Audio Eng. Soc.*, vol. 45, no. 9, pp. 660-684, Sept. 1997. Section 1.3.1, input diffusers.
3. J. Dattorro, "Effect Design, Part 2: Delay-Line Modulation and Chorus", *J. Audio Eng. Soc.*, vol. 45, no. 10, pp. 764-788, Oct. 1997. Section 4.4.3, constant pitch change, with its note on reading backward. Section 6.2.12, the splicer and its raised-cosine crossfade.
4. C. Raffel and J. Smith, "Practical Modeling of Bucket-Brigade Device Circuits", *Proc. 13th Int. Conf. Digital Audio Effects (DAFx-10)*, Graz, 2010. Sections 2.1 (delay and clock), 2.2 (filters), 3 (compander), 4.1 (a changing clock), and 4.4 (distortion).
5. J. Chowdhury, "Real-Time Physical Modelling for Analog Tape Machines", *Proc. 22nd Int. Conf. Digital Audio Effects (DAFx-19)*, Birmingham, 2019. Eq. 13 (playback losses), section 3.2 (hysteresis), and section 4.4 (wow and flutter).
6. J. D. Parker, V. Zavalishin, and E. Le Bivic, "Reducing the Aliasing of Nonlinear Waveshaping Using Continuous-Time Convolution", *Proc. 19th Int. Conf. Digital Audio Effects (DAFx-16)*, Brno, 2016. Eq. 9 (first-order antiderivative anti-aliasing), section 2.3 and eq. 10 (the case of nearly equal inputs), section 4 (its half-sample delay), and section 5.1 with eq. 20 (`tanh` and `ln cosh`).
7. J. O. Smith III, *Introduction to Digital Filters with Audio Applications*, CCRMA, Stanford University, online book, section "Butterworth Lowpass Poles and Zeros". https://ccrma.stanford.edu/~jos/filters/Butterworth_Lowpass_Poles_Zeros.html
