# Delay Specification

One finished delay module (`MT-DELAY-04`). It echoes a sound in six characters, in time with the music or in seconds, and bounces the repeats across the stereo field.

- **Kind:** living specification.
- **Status:** Draft. It becomes Agreed when the B1 review round passes, and it never merges as Draft.
- **Decision behind it:** [ADR-0018](../adr/0018-clean-room-module-development.md) (clean room), [ADR-0020](../adr/0020-inferred-channel-count.md) (stereo ports), [ADR-0030](../adr/0030-panels-hide-controls-a-mode-does-not-use.md) (hidden controls), [ADR-0035](../adr/0035-pure-dsp-algorithms-in-loom-dsp.md) (algorithms in `loom-dsp`). No new ADR: the choices below are rules with their reasons.
- **Use case and requirements:** [FR-LIB-15](../product/requirements.md#5-module-library-lib), [FR-SIG-07](../product/requirements.md#1-signal-model-sig), [NFR-RT-01](../product/non-functional-requirements.md#real-time-safety-rt), [NFR-SND-02](../product/non-functional-requirements.md#sound-quality-and-determinism-snd). Catalogue: MT-DELAY-04, traits Timebase, Character, Mix and output.
- **Background:** [Echoes and reverberation](../learn/echoes-and-reverberation.md), [Delays and interpolation](../learn/delays-and-interpolation.md).
- **Prior art:** tape echoes, bucket-brigade echoes, and digital delays, named only to explain an idea. Each mode is designed from the sources under [Sources](#sources).
- **Issues:** [#1026](https://github.com/brylie/LoomDSP/issues/1026).
- **Code:** to come: `crates/loom-dsp/src/` (the loop parts below), `crates/loom-modules/src/fx/delay.rs`.

<!-- Spec first: agree on this before building. Keep it true as the code is
     built. See README.md in this folder. -->

## Goal

> I play a short pluck. I want its echoes on the dotted eighth, bouncing left and right, a little darker each time, and I want them to wobble like an old tape when I turn Wobble up. When I turn the time knob while it plays, I want to choose whether the echoes bend in pitch or fade to the new time.

`loom.time.delay` (Delay Line) stays the primitive for building effects ([delay](delay.md)). This module is the finished one.

## Behaviour

`loom.fx.delay`, name "Delay", category Effects, family Filters and effects.

| | |
|---|---|
| Inputs | `in` (audio, `Stereo`, default 0) |
| Outputs | `out` (audio, `Stereo`) |
| Display values | `time`: the time the main head is moving to now, in seconds, after notes, the tempo, and the limit ([Time](#time)). `held`: 1 while that time is held at its limit, else 0 |
| Parameters | See the table below |
| Panel | See [Panel](#panel) |

### Modes

`mode` is a select list. Choices are saved by number, so modes are listed in the order they are built, and a later mode never moves an earlier one.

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
| `time_mode` | Time mode | 0 Seconds, 1 Notes | Seconds | Choice | All |
| `time` | Time | 0.001 to 8 s | 0.375 s | Logarithmic | Time mode Seconds |
| `time_note` | Note | the Clock's note lengths from "1 bar" to "1/32 triplet" | 1/8 dotted | Choice | Time mode Notes |
| `feedback` | Feedback | 0 to 100% | 40% | Linear, smoothed 5 ms | All |
| `tone` | Tone | -1 to 1 | 0 | Linear, smoothed 10 ms. 0 is flat | All |
| `wobble` | Wobble | 0 to 100% | 30% | Linear, smoothed 10 ms | Tape, Analog |
| `diffusion` | Diffusion | 0 to 100% | 60% | Linear, smoothed 10 ms | Diffuse |
| `change` | Change | 0 Fade, 1 Glide | Fade | Choice. How the echoes move to a new time | Clean, Diffuse |
| `taps` | Taps | 1 to 4 | 1 | Integer (B3) | Clean, Tape, Diffuse, Analog |
| `interval` | Interval | 0 Octave up, 1 Fifth up, 2 Octave down | Octave up | Choice (B3) | Shimmer |
| `spread` | Spread | 0 to 100% | 0% | Linear, smoothed 10 ms. 100% is ping-pong | All |
| `mix` | Mix | 0 to 100% | 30% | Linear, smoothed 10 ms. Equal power | All |
| `output` | Output | -24 to 24 dB | 0 dB | Smoothed 10 ms | All |

A shown condition names one choice parameter, as ADR-0030 allows. Hidden controls keep their values, assignments, and MIDI mappings.

### Signal path

For each side, every frame:

1. **Loop input.** `spread` moves the loop's input from each side alone toward the mono sum entering the left side ([Spread](#spread-and-ping-pong)).
2. **Write.** The loop input plus `feedback` times the cross-fed repeat goes through the mode's colour, then the soft limit, and is written to the buffer.
3. **Read.** The head reads the buffer `time` ago with the 4-point Catmull-Rom read of [delay](delay.md). Reverse and Shimmer read with two heads (rules 21 and 24).
4. **Out.** `out = output × (cos(θ) × in + sin(θ) × wet)`, with θ = mix × π/2, where `wet` is the read.

The colour sits on the write, so the first echo is already coloured, each repeat passes the colour once more, and several taps share one coloured buffer.

## Rules

### Both sides and the mix

1. **`in` and `out` are `Stereo`.** A mono cable reads on both sides, and `out` is always stereo ([stereo, rules 5, 7, and 12](stereo.md#rules)). *Why:* spread and ping-pong cross the sides, so the module must hold both.
2. **The mix is equal power:** dry × cos(θ), wet × sin(θ), θ = mix × π/2. *Why:* a delayed signal is mostly uncorrelated with the dry one, so their powers add. Equal power keeps the loudness the same across the knob. *Departure:* Dynamics uses a linear blend ([dynamics, rule 15](dynamics-eq-crossover.md#mix-and-output)), because its dry and processed signals are in phase. A delay's are not.
3. **`output` comes after the blend.** There is no level match. *Why:* matching the loudness would turn a building echo down as it grows.
4. **No time input.** Assignments modulate every knob (ADR-0014). *Why:* Tape's wobble covers the common use of a time input, and the Delay Line keeps one for exact swings.

### Time

5. **Time is seconds, or a note at the tempo now.** In Notes, the time is the Clock's note length ([clock](clock.md)) at the tempo and the time signature of the frame, read from the tempo, so it also works while the transport is stopped. The note list is the Clock's from "1 bar" down to "1/32 triplet".
6. **The longest time is 8 s.** A longer note time is held at 8 s, `held` is 1, and the panel's readout says "held at 8 s". *Why:* 8 s is one 4/4 bar at 30 BPM, or two at 60, which ambient patches need. The buffer is sized once.
7. **Memory is allocated at `new`, never in `process`.** One buffer per side holds 8 s plus 4 samples: about 3.1 MB for both sides at 48 kHz and 12.3 MB at 192 kHz. Every mode's state (the diffusers, the loop filters, the two Reverse heads, the pitch shifter) is allocated at `new` too, so a mode change allocates nothing (hard rule 1).
8. **The shortest time is 1 ms**, and the read is at least 1 sample behind the write, as in the Delay Line ([delay, rule 6](delay.md#rules)). In Diffuse, the shortest time is the diffusers' own delay ([rule 18](#diffuse)).

### Time changes

9. **Tape and Analog glide.** The time moves to its target through a one-pole smoother in seconds: 250 ms in Tape, 100 ms in Analog. The pitch bends while it moves. *Why:* a tape slowing down and a clocked chain with a new clock both bend the pitch ([Raffel and Smith 2010, section 4.1](#sources)). The tape's longer time is its inertia.
10. **Reverse and Shimmer take a new time at their next window** (rules 21 and 24).
11. **Clean and Diffuse offer `change`: Fade or Glide, Fade by default.**
    - **Glide:** a one-pole smoother in seconds over 100 ms, so the pitch bends.
    - **Fade:** a second head starts at the new time, and the two crossfade over 30 ms with a raised cosine. While a fade runs, a new target waits until it ends. A moving time is therefore followed in steps of 30 ms. Glide follows it smoothly.
12. **There is no Jump.** *Departure:* the issue lists "jump". A head that jumps makes a click. Fade is a jump without the click, so a third choice would add only the click.
13. **A tempo change in Notes is a time change** and follows the same rules.

### Feedback and safety

14. **Feedback is 0 to 100%. At 100% Clean holds its repeats.** There is no setting above 100%. Every mode with a loss still fades at 100%: Tape and Analog with their filters, Diffuse with its all-passes and the Tone filter, and every mode when Tone is not 0.
15. **A soft limit sits on every write.** It is exactly linear up to 0.5 (-6 dBFS). Above that it bends smoothly toward 1 and never passes it: `y = sign(x) × (0.5 + 0.5 × tanh((|x| - 0.5) / 0.5))`. Its slope is 1 at 0.5, so the bend has no corner. *Why:* Clean repeats stay exact at normal levels, while a loop at 100% with a loud input can never run away.
16. **A non-finite sample is written as 0**, as in the Delay Line, and the feedback product is flushed to 0 below 10⁻²⁰ ([delay, rules 4 and 9](delay.md#rules)). *Why:* a bad sample must not circulate, and a fading tail must not end in denormals.

### Tone

17. **Tone is a filter in the loop, exact at 0.**
    - Below 0, a 12 dB/octave low-pass (SVF, Q 0.707) moves from 20 kHz at 0 to 1 kHz at -1: `f = 20 kHz × 0.05^|tone|`.
    - Above 0, a 12 dB/octave high-pass moves from 20 Hz to 1 kHz: `f = 20 Hz × 50^tone`.
    - The filter's output is blended with its input by `min(1, |tone| / 0.05)`, so at 0 the loop is untouched and the change near 0 has no step.
    - Each repeat passes the filter once more, so repeats grow darker or thinner as they go.

### Diffuse

18. **Diffuse puts a chain of four Schroeder all-passes on the write.**
    - Their lengths are 1.9, 2.9, 4.3, and 6.1 ms, each rounded to the nearest prime number of samples, which makes them mutually prime.
    - Their gain is 0.7 × diffusion.
    - The read is shortened by the chain's own delay, so the echo still comes at `time`. The shortest time in Diffuse is that delay, about 15 ms.
    - *Why:* each pass smears every repeat once more, so the echoes turn into a wash. Schroeder sections are flat in level ([JOS, Schroeder all-pass sections](#sources)). JOS calls 0.7 a typical gain. Dattorro (1997, Part 1, section 1.3.1) finds the best diffusion nearer 0.5 than 1, and gains near 1 buzz, so 0.7 is the top.
    - The right side's lengths are 7% longer, rounded to their own primes, so the two sides decorrelate.

### Tape

19. **Tape puts a saturation and a loss filter on the write, and moves the read head with a wobble.**
    - **Saturation:** `tanh`, at unity gain for small signals, before the soft limit.
    - **Loss:** a 12 dB/octave low-pass at 6 kHz (Q 0.5) and a 6 dB/octave high-pass at 40 Hz. *Why:* playback loses high frequencies more as they rise, and faster at a lower tape speed (Chowdhury 2019, eq. 13). The paper's full loss model is far darker than an echo wants, because a real machine corrects part of it with playback equalisation. So the spec fixes a filter that follows its trend, tuned by listening.
    - **Wobble:** the read head moves by `wobble × (wow + flutter)`. Wow is a smooth seeded random motion whose pitch deviation peaks near 1% at 100% wobble. Flutter is a 6 Hz sine whose pitch deviation peaks at 0.2%. *Why:* small changes in a motor's speed make the pitch drift, and a delay line moved in time models them (Chowdhury 2019, section 4.4). The depth is set for character, well beyond a tape machine in good order.
    - Hysteresis is not modelled. It needs a solver run several times a sample (Chowdhury 2019, section 3.2) for little gain in an echo.

### Analog (B3)

20. **Analog models a long clocked chain of storage cells, N = 4096.**
    - **The clock** for time T is `f_clock = N / (2T)` ([Raffel and Smith 2010, section 2.1](#sources)).
    - **The loop filter** is two 12 dB/octave low-passes in series, at `f_clock / 3`, held between 1.5 kHz and 16 kHz. Because the cutoff follows the clock, a longer time is darker. *Why:* a chain sampled at `f_clock` passes nothing above `f_clock / 2`, and its filters sit between a third and a half of it. Some echoes go as low as 1.5 kHz (Raffel and Smith, section 2.2). Tying the cutoff to the clock is their switched-capacitor variant.
    - **Roughness:** a polynomial with second and third harmonics, set so that a full-scale sine gets 4% distortion. That is 1% for every 1,024 stages (Raffel and Smith, section 4.4). It sits after the filters, so it does not alias. A 20 Hz high-pass in the loop removes the DC its even term makes.
    - **Wobble:** a slow seeded drift of the clock at half Tape's wow depth, with no flutter.
    - **No compander and no hiss.** *Why:* a compander exists to hide the chain's noise (section 3). A digital line has none. Hiss in a loop would never let the tail ring out.

### Reverse (B3)

21. **Reverse reads with two heads that run backward, each through a window of length W.**
    - W is `time`, at most 4 s, so Reverse's readout says "held at 4 s" above that.
    - A head's delay grows from 1 sample to 2W over its window, so it reads the last W seconds backward. Reading backward is a pitch change ratio of -1 (Dattorro 1997, Part 2, section 4.4.3).
    - The second head runs half a window behind the first.
    - Each head's level follows a raised cosine over its window, sin² and cos², so the two levels always sum to 1. *Why:* a splice crossfaded with raised-cosine quadrants has no click (Dattorro 1997, Part 2, section 6.2.12).
    - With feedback, a repeat is read backward again, so it plays forward. This is expected.
    - *Why 4 s:* a window of W needs 2W of buffer, and the buffer is 8 s.

### Shimmer (B3)

22. **Shimmer puts a pitch shifter on the write,** so each repeat moves by the interval once more. Its ratios are exactly 2 (octave up), 3/2 (fifth up), and 1/2 (octave down).
23. **Before an upward shift the loop is low-passed at `0.45 × f_s / ratio`.** *Why:* reading at twice the speed folds everything above a quarter of the sample rate, and repeats that climb by octaves would otherwise reach it in a few passes.
24. **The pitch shifter is a plain algorithm in `loom-dsp`:**
    - It has two heads over a 60 ms window.
    - Each head's delay moves by `(1 - ratio)` samples per sample (Dattorro 1997, Part 2, section 4.4.3) and wraps within the window.
    - The heads are crossfaded as in rule 21.
    - A shorter window flutters more, and a longer one smears more. 60 ms is the middle choice.
    - MT-FX-06 (Pitch shifter, #1011) wraps the same algorithm later.

### Taps (B3)

25. **`taps` = N splits the time into N taps.** Tap k reads at `k × T / N`, at level `(N - k + 1) / N`. The last tap, at T, is the one that feeds back. With one tap the module is a plain delay. *Why:* a short rhythm inside each repeat, from one control.

### Spread and ping-pong

26. **Spread s crosses the sides.**
    - The loop's inputs are `in_L = (1 - s) × x_L + s × (x_L + x_R) / 2` and `in_R = (1 - s) × x_R`.
    - The feedback is crossed: `fb_L = (1 - s) × y_L + s × y_R` and `fb_R = (1 - s) × y_R + s × y_L`.
    - At 0 each side echoes into itself. At 100% a sound enters on the left and its repeats go right, left, right: ping-pong.
    - *Why one knob:* a ping-pong switch beside a width knob would be two controls for one idea.

### Mode changes, seeds, and state

27. **A mode change keeps the buffer.** The repeats already in it take the new colour on their next pass, and the old and new colour stages are crossfaded over 20 ms. Moving into Reverse or Shimmer crossfades the read heads over 20 ms. *Why:* the echo keeps playing through a change, as a performer expects.
28. **Every random motion has a fixed internal seed, and the right side's seed is offset from the left's.** There is no Seed parameter. *Why:* the output is bit-identical on every run (hard rule 3), and the two sides wobble apart.
29. **`reset` clears the buffers, the filters, and the heads, and snaps every smoother.** `param_glide` gives each smoothed parameter its time. `copy_state_from` takes over the buffers and every running state, so a replacement keeps the echoes.
30. **Block-size invariant.** Every smoother, head, and window steps once per frame, so 1 frame or 512 give the same output (hard rule 2).

## Panel

- **The order:** header; the ports, `in` on the left and `out` on the right; a shape preview; a row of select lists; then two rows of knobs.
- **The shape preview** is the existing `Widget::shape`. It draws the repeats as a decaying row of peaks for the time, the feedback, and the taps, and it is decoration only.
- **The readout** shows the time in use, such as "375 ms" or "held at 8 s", from the `time` and `held` display values.
- **The selects:** Mode, Time mode, and Change or Interval (whichever the mode shows).
- **Knobs, first row:** Time or Note, Feedback, Tone, and Wobble or Diffusion.
- **Knobs, second row:** Taps, Spread, Mix, Output.
- **Size:** the tile is sized for the mode with the most controls, so it never grows when the mode changes ([module faces, Modes](module-faces.md#modes)).
- **The face is "none yet".** The Delay takes the **Taps** archetype ([module faces, The archetypes](module-faces.md#the-archetypes)), which is built in its own pull request. Until then the preview stands in its place. The face's answers are written here now, so it is built to them.

### The Taps face (built later)

- **Draws:** stems along a time axis in ms and in beats. The first stem is at the time, and faded stems follow for the repeats, each at its level from feedback. With taps, the stems inside each repeat show too. Stems are drawn in the audio role's colour.
- **Handles:** the first stem moves along x (twin: Time, or Note in Notes mode, where it steps through the notes). The second stem moves along y (twin: Feedback). A focused handle moves as an arrow on its twin does, and Shift is finer ([module faces, rule 1](module-faces.md#rules)).
- **Spoken line, written first:** "Delay, Tape. 375 ms, a dotted eighth. Feedback 50%, 10 repeats above minus 60 dB."
  - The name is the module, the face, and the mode.
  - The repeats are those whose level from feedback alone is above -60 dB: `1 + floor(log(0.001) / log(feedback))`.
  - At 100% the line says "repeats hold".
  - In Seconds the note name is given only when the time is within 1% of a note at the tempo.
  - The line is read on focus and on change.
- **Reduced motion:** nothing moves. There is no playhead, so nothing changes.
- **Tokens:** the audio role colour, the existing face dim for the faded stems, and orange handles. No new token is expected. If one is needed, the face's pull request names it, with its kind and the 3:1 floor.

## Acceptance criteria

- [ ] Registers as `loom.fx.delay` in `ALL`, passes `panels_follow_the_spec`, `parameters_in_hz_and_seconds_are_logarithmic`, and the named-choice test, and builds for `wasm32-unknown-unknown`. (test)
- [ ] Clean, feedback 0, mix 100%: an impulse comes out once, at exactly the time in samples, with value 1. (unit test)
- [ ] Clean, feedback 50%, Tone 0, input below -6 dBFS: each repeat is exactly 0.5 times the last. The soft limit is linear up to 0.5. (unit test)
- [ ] Feedback 100%, full-scale stereo noise for 60 s, every mode: every output sample is finite and below the stated bound, and no buffer sample is above 1 in size. (unit test)
- [ ] Feedback below 100%, every mode: after the input stops, the tail falls 60 dB within the time feedback alone predicts, plus 1 s. (unit test)
- [ ] Notes mode: at 120 BPM, "1/8 dotted" is 0.375 s, and at 20 BPM "1 bar" is held at 8 s with `held` 1. (unit test)
- [ ] Fade: a time change starts a 30 ms raised-cosine crossfade, and no output step is larger than the largest step of the input. Glide: the time follows a one-pole smoother of 100 ms, or 250 ms in Tape. (unit test)
- [ ] Spread 100%: an impulse on the left gives repeats on the right, left, right, each in one side only. (unit test)
- [ ] Equal-power mix: with uncorrelated dry and wet at equal power, the output power at mix 50% is within 0.1 dB of the power at 0% and at 100%. (unit test)
- [ ] Mono input: both sides of `out` are equal at spread 0 in Clean. (unit test)
- [ ] One reference render per mode in `crates/loom-modules/tests/reference.rs`, identical at block sizes 1, 77, and 512. (test)
- [ ] `tests/no_alloc.rs`: every mode, while the mode, time, time mode, tempo, and every knob change, allocates nothing. (test)
- [ ] `param_glide`, `copy_state_from`, and the normals tests pass for the module. (test)
- [ ] Analog (B3): a longer time is darker. The loop's low-pass is at `f_clock / 3`, held between 1.5 and 16 kHz. (unit test)
- [ ] Reverse (B3): a rising ramp comes out falling, windowed, and the two head levels sum to 1 at every frame. (unit test)
- [ ] Shimmer (B3): a sine at 440 Hz comes back at 880 Hz, within 1 Hz, in the first repeat for Octave up. Nothing above `0.45 × f_s` enters the shifter. (unit test)
- [ ] A help page in `docs/modules/`, a module sheet looked at before review, the catalogue status, and one example patch per build pull request. (checks)

## Out of scope

- **The Taps face** is built in its own pull request (B6). Until then the panel shows the shape preview.
- **Tape hysteresis** (rule 19) and **compander noise** (rule 20).
- **Self-oscillation above 100% feedback.** This module holds at 100% and goes no further.
- **Per-tap levels, times, and pans.** `taps` gives a fixed rhythm.
- **Freeze and buffer repeat** are their own modules: MT-FX-08 (#1014) and MT-FX-04.
- **A time input in seconds.** The Delay Line keeps one (rule 4).

## Sources

1. J. O. Smith III, *Physical Audio Signal Processing*, CCRMA, Stanford University, online book, sections "Schroeder Allpass Sections" and "Allpass from Two Combs". https://ccrma.stanford.edu/~jos/pasp/
2. J. Dattorro, "Effect Design, Part 1: Reverberator and Other Filters", *J. Audio Eng. Soc.*, vol. 45, no. 9, pp. 660-684, Sept. 1997. Section 1.3.1, input diffusers.
3. J. Dattorro, "Effect Design, Part 2: Delay-Line Modulation and Chorus", *J. Audio Eng. Soc.*, vol. 45, no. 10, pp. 764-788, Oct. 1997. Section 4.4.3, constant pitch change, with its note on reading backward. Section 6.2.12, the splicer and its raised-cosine crossfade.
4. C. Raffel and J. Smith, "Practical Modeling of Bucket-Brigade Device Circuits", *Proc. 13th Int. Conf. Digital Audio Effects (DAFx-10)*, Graz, 2010. Sections 2.1, 2.2, 3, and 4.4.
5. J. Chowdhury, "Real-Time Physical Modelling for Analog Tape Machines", *Proc. 22nd Int. Conf. Digital Audio Effects (DAFx-19)*, Birmingham, 2019. Eq. 13 (playback losses), section 3.2 (hysteresis), and section 4.4 (wow and flutter).

## Open points

None.
