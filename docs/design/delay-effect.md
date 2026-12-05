# Delay Specification

One finished delay module (`MT-DELAY-04`). It echoes a sound in six characters, in time with the music or in seconds, and bounces the repeats across the stereo field.

- **Kind:** living specification.
- **Status:** Agreed.
- **Decision behind it:** [ADR-0018](../adr/0018-clean-room-module-development.md) (clean room), [ADR-0020](../adr/0020-inferred-channel-count.md) (stereo ports), [ADR-0030](../adr/0030-panels-hide-controls-a-mode-does-not-use.md) (hidden controls), [ADR-0035](../adr/0035-pure-dsp-algorithms-in-loom-dsp.md) (algorithms in `loom-dsp`). No new ADR: the choices below are rules with their reasons.
- **Use case and requirements:** [FR-LIB-15](../product/requirements.md#5-module-library-lib), [FR-SIG-07](../product/requirements.md#1-signal-model-sig), [NFR-RT-01](../product/non-functional-requirements.md#real-time-safety-rt), [NFR-SND-02](../product/non-functional-requirements.md#sound-quality-and-determinism-snd). Catalogue: MT-DELAY-04, traits Timebase, Character, Mix and output.
- **Background:** [Echoes and reverberation](../learn/echoes-and-reverberation.md), [Delays and interpolation](../learn/delays-and-interpolation.md).
- **Prior art:** tape echoes, bucket-brigade echoes, and digital delays, named only to explain an idea. Each mode is designed from the sources under [Sources](#sources).
- **Issues:** [#1026](https://github.com/brylie/LoomDSP/issues/1026).
- **Code:** `crates/loom-dsp/src/echo.rs` (the soft limit, the heads, the wobble), `crates/loom-dsp/src/delay.rs` (the buffer), `crates/loom-modules/src/fx/delay.rs` (the module).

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
| Display values | `time_now`: the time the main head is moving to now, in seconds, after notes, the tempo, and the limits ([Time](#time)). `held`: 1 while that time is held at a limit, else 0. It is not named `time`, so a control command or a search for `time` finds the Time knob, not the readout |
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
| `time` | Time | 0.001 to 8 s | 0.375 s | Logarithmic. Not smoothed: rules 9 to 11 move the head | Time mode Seconds |
| `time_note` | Note | the Clock's note lengths from "1 bar" to "1/32 triplet" | 1/8 dotted | Choice | Time mode Notes |
| `feedback` | Feedback | 0 to 100% | 40% | Linear, smoothed 5 ms | All |
| `tone` | Tone | -1 to 1 | 0 | Linear, smoothed 10 ms. Value text "Dark 40%", "Flat", "Thin 40%" ([rule 18](#tone)) | All |
| `wobble` | Wobble | 0 to 100% | 30% | Linear, smoothed 10 ms | Tape, Analog |
| `diffusion` | Diffusion | 0 to 100% | 60% | Linear, smoothed 10 ms | Diffuse |
| `change` | Change | 0 Fade, 1 Glide | Fade | Choice. How the echoes move to a new time | Clean, Diffuse |
| `taps` | Taps | 1 to 4 | 1 | Integer (B3) | Clean, Tape, Diffuse, Analog |
| `interval` | Interval | 0 Octave up, 1 Fifth up, 2 Octave down | Octave up | Choice (B3) | Shimmer |
| `spread` | Spread | 0 to 100% | 0% | Linear, smoothed 10 ms. Its description: "0% keeps each side alone; 100% bounces the repeats from side to side" | All |
| `mix` | Mix | 0 to 1 | 0.3 | Linear, smoothed 10 ms. Equal power. No unit, as the Effect role's `mix` | All |
| `output` | Output | -24 to 24 dB | 0 dB | Smoothed 10 ms | All |

A shown condition names one choice parameter, as ADR-0030 allows. Hidden controls keep their values, assignments, and MIDI mappings.

### Signal path

For each side, every frame:

1. **Loop input.** `spread` moves the loop's input from each side alone toward the mono sum entering the left side ([Spread](#spread-and-ping-pong)).
2. **Write.** The loop input plus `feedback` times the crossed repeat goes through the mode's colour stage, then Tone, then the soft limit, and is written to the buffer.
3. **Read.** The main head reads the buffer `time` ago with the 4-point Catmull-Rom read of [delay](delay.md). Reverse reads with two heads that run backward (rule 22). Shimmer passes the main head's read through the pitch shifter (rule 23).
4. **Out.** `out = output × (cos(θ) × in + sin(θ) × wet)`, with θ = mix × π/2, where `wet` is the read (the sum of the taps, rule 26).

The colour stage sits on the write, so the first echo is already coloured, each repeat passes the colour once more, and several taps share one coloured buffer. Shimmer's shifter sits after the read instead, on the path that feeds both the output and the loop, so the first echo is already shifted and each repeat moves once more.

## Rules

### Both sides and the mix

1. **`in` and `out` are `Stereo`.** A mono cable reads on both sides, and `out` is always stereo ([stereo, rules 5, 7, and 12](stereo.md#rules)). *Why:* spread and ping-pong cross the sides, so the module must hold both.
2. **The mix is equal power:** dry × cos(θ), wet × sin(θ), θ = mix × π/2. *Why:* a delayed signal is mostly uncorrelated with the dry one, so their powers add. Equal power keeps the loudness the same across the knob. *Departure:* Dynamics uses a linear blend ([dynamics, rule 15](dynamics-eq-crossover.md#mix-and-output)), because its dry and processed signals are in phase. A delay's are not.
3. **`output` comes after the blend.** There is no level match. *Why:* matching the loudness would turn a building echo down as it grows.
4. **No time input.** Assignments modulate every knob (ADR-0014). *Why:* Tape's wobble covers the common use of a time input, and the Delay Line keeps one for exact swings.

### Time

5. **Time is seconds, or a note at the tempo now.** In Notes, the time is the Clock's note length ([clock](clock.md)) at the tempo and the time signature of the frame, read from the tempo, so it also works while the transport is stopped. The note list is the Clock's from "1 bar" down to "1/32 triplet".
6. **The longest time is 8 s.** A longer note time is held at 8 s and `held` is 1. Reverse holds at 4 s (rule 22). *Why:* 8 s is one 4/4 bar at 30 BPM, or two at 60, which ambient patches need. The buffer is sized once.
7. **Memory is allocated at `new`, never in `process`.** One buffer per side holds 8 s, plus 4 ms of headroom for Tape's wobble (rule 20), plus 4 samples: about 3.1 MB for both sides at 48 kHz and 12.3 MB at 192 kHz. Every mode's state (the diffusers, the loop filters, the two Reverse heads, the pitch shifter and its buffer) is allocated at `new` too, so a mode change allocates nothing (hard rule 1).
8. **The shortest time is 1 ms, and every read is at least 2 samples behind the write.** *Why:* the read comes before this frame's write, so the newest sample a 4-point read may use is 1 sample old ([delay, rule 6](delay.md#rules), the all-pass case). Some modes have a longer floor: Diffuse (rule 19) and Shimmer (rule 23). Time below a floor is held at the floor, and `held` is 1.

### Time changes

9. **The target is a whole number of samples.** The time after notes, the tempo, and the limits is rounded to the nearest sample. Every head moves toward that target by the mode's rule: Glide, Fade, or a window (rules 10 and 11). *Why:* a head that comes to rest on a whole sample reads the buffer exactly, so Clean's repeats are exact copies (rule 14).
10. **Tape and Analog glide.** The head's delay in samples follows the target through a one-pole smoother with a time constant of 250 ms in Tape and 100 ms in Analog, and snaps to the target when it is within 0.001 samples. The pitch bends while it moves. *Why:* a tape slowing down and a clocked chain with a new clock both bend the pitch ([Raffel and Smith 2010, section 4.1](#sources)). The tape's longer time is its inertia. Reverse takes a new time at its next half window (rule 22).
11. **Clean and Diffuse offer `change`: Fade or Glide, Fade by default. Shimmer always fades.**
    - **Glide:** as rule 10, with a time constant of 100 ms, so the pitch bends.
    - **Fade:** when no fade runs and the head is not on the target, a fade starts: the target differs by 1 sample or more, or the head sits between samples after a glide or after Tape's mode. So a head at rest in Fade always sits on a whole sample. A second head starts at the target, and the two crossfade with a raised cosine over `N = round(30 ms × f_s)` samples. The old head's level is `(1 + cos(π n / N)) / 2` at frame n of the fade, and the new head's is 1 minus that. While a fade runs, a new target waits until it ends. A moving time is therefore followed in steps of 30 ms. Glide follows it smoothly.
    - **The cost of a fade is bounded.** Both heads sit on whole samples, so each reads a buffer sample exactly. One output step is at most the largest step in the buffer plus `sin(π / (2N))` times the difference between the two heads: at 48 kHz, 0.0011 times that difference, and at 44.1 kHz, 0.0012 times. With a buffer that holds a sine of peak A, the extra step is at most `2A × sin(π / (2N))`.
    - **Shimmer** fades its main head whatever `change` holds. `change` is hidden there and keeps its value.
12. **There is no Jump.** *Departure:* the issue lists "jump". A head that jumps makes a click. Fade is a jump without the click, so a third choice would add only the click.
13. **A tempo change in Notes is a time change** and follows the same rules.

### Feedback and safety

14. **Feedback is 0 to 100%. At 100%, Clean and Diffuse with Tone at 0 hold their repeats while every value stays below the soft limit's knee** (0.5, rule 15), with Spread at 0 or 100%. Between those, the difference between the sides fades (rule 27). There is no setting above 100%. Clean's settled head reads whole samples, and Diffuse's all-passes keep every frequency's level, so neither loop loses anything. Diffuse's all-passes keep the level but not the peaks: one section's impulse response sums to `1 + 2g` in size, 1.84 at the default diffusion, so a loud burst can rise past the knee in the loop and lose a little on each pass there. Every other mode, and Clean or Diffuse with Tone not 0, loses a little on each pass, so its repeats fade at 100%: Tape and Analog through their filters, Reverse and Shimmer through their crossfaded heads and Shimmer's low-pass. A head that is gliding reads between samples and loses a little treble while it moves.
15. **A soft limit sits on every write.** It is exactly linear up to 0.5 (-6 dBFS). Above that it bends smoothly toward 1 and never passes it: `y = sign(x) × (0.5 + 0.5 × tanh((|x| - 0.5) / 0.5))`. Its slope is 1 at 0.5, so the bend has no corner. *Why:* Clean repeats stay exact at normal levels, while a loop at 100% with a loud input can never run away.
16. **A non-finite sample is written as 0**, as in the Delay Line, and the feedback product is flushed to 0 below 10⁻²⁰ ([delay, rules 4 and 9](delay.md#rules)). *Why:* a bad sample must not circulate, and a fading tail must not end in denormals.
17. **The output is bounded.** Every buffer sample is at most 1 in size (rule 15). A 4-point read can rise above its points by up to 1.25 times (the sum of the sizes of its weights, which is largest halfway between samples). The taps' levels sum to at most 2.5 (rule 26). So `|wet| ≤ 3.125`, and `|out| ≤ G × (|in| × cos(θ) + 3.125 × sin(θ))`, where G is `output` as a gain. By mode, the largest wet value is:

    | Mode | Largest wet | Why |
    |---|---|---|
    | Clean, Diffuse in Fade | 2.5 | heads on whole samples, 4 taps |
    | Clean, Diffuse in Glide, Tape, Analog | 3.125 | reads between samples, 4 taps |
    | Reverse | 1.25 | two heads whose levels sum to 1, one tap |
    | Shimmer | 1.25 | the main head reads whole samples, the shifter's two heads sum to 1, one tap |

### Tone

18. **Tone is a filter in the loop, exact at 0.** Below 0 it darkens the repeats, and above 0 it thins them: **positive Tone cuts bass**, not treble.
    - Below 0, a 12 dB/octave low-pass (SVF, Q 0.707) moves from 20 kHz at 0 to 1 kHz at -1: `f = 20 kHz × 0.05^|tone|`.
    - Above 0, a 12 dB/octave high-pass moves from 20 Hz to 1 kHz: `f = 20 Hz × 50^tone`.
    - The filter's output is blended with its input by `min(1, |tone| / 0.05)`, so at 0 the loop is untouched and the change near 0 has no step.
    - Each repeat passes the filter once more, so repeats grow darker or thinner as they go.
    - **Flat is easy to find.** 0 is the default and sits at the middle of the knob. There is no catch that holds a drag at the middle. Two resets reach it exactly:
      - **the pointer:** a double-click resets the knob to Flat, as on every one-number control ([panel widgets, shared rules](panel-widgets.md#shared-rules));
      - **the keyboard:** with the knob focused, typing 0 opens its value field holding 0, and Enter sets Flat ([panel widgets, typing a value](panel-widgets.md#typing-a-value)). The project has no separate reset key for a control; this is its keyboard path to a value.
    - A control that comes to rest at the middle's place also gives exactly 0, as every default does ([ui-layer, section 7, rule 5](ui-layer.md#7-the-accessibility-tree)).
    - **Value text** reads "Dark 40%" at -0.4, "Flat" at 0, and "Thin 40%" at 0.4, the share of the way to each end. A typed number still works: -0.4 gives Dark 40%. This is a new value-text option in `loom-core`, a pair of words for a value that has a centre, added in B2 and used by the help pages too.

### Diffuse

19. **Diffuse puts a chain of four Schroeder all-passes in its colour stage.**
    - Their lengths are 1.9, 2.9, 4.3, and 6.1 ms, each rounded to the nearest prime number of samples. The primes differ, so the lengths are mutually prime.
    - Their gain is 0.7 × diffusion.
    - The read is shortened by the chain's length, so the echo still comes at `time`.
    - The right side's lengths are 7% longer, rounded to their own primes, so the two sides decorrelate. Both sides share one time, so **the shortest time in Diffuse is the right chain's length plus 2 samples, about 16 ms, times the number of taps**: tap 1 must still read at least 2 samples behind the write. At 48 kHz that is 16.3 ms with one tap and 65 ms with four.
    - *Why:* each pass smears every repeat once more, so the echoes turn into a wash. Schroeder sections are flat in level ([JOS, Schroeder all-pass sections](#sources)). JOS calls 0.7 a typical gain. Dattorro (1997, Part 1, section 1.3.1) finds the best diffusion nearer 0.5 than 1, and gains near 1 buzz, so 0.7 is the top.

### Tape

20. **Tape puts a saturation and a loss filter in its colour stage, and moves the read head with a wobble.**
    - **Saturation:** `tanh`, at unity gain for small signals, before the soft limit.
    - **Loss:** a 12 dB/octave low-pass at 6 kHz (Q 0.5) and a 6 dB/octave high-pass at 40 Hz. *Why:* playback loses high frequencies more as they rise, and faster at a lower tape speed (Chowdhury 2019, eq. 13). The paper's full loss model is far darker than an echo wants, because a real machine corrects part of it with playback equalisation. So the spec fixes a filter that follows its trend, tuned by listening.
    - **Wobble moves the read, never the time.** The head's delay is the glided delay plus `wobble × depth × (wow + flutter)`, where:
      - **Wow** is `1.5 ms × sin(2π × 0.4 Hz × t)` plus `1.5 ms × r(t)`. r(t) is a seeded random value in [-1, 1], drawn once a second and joined to the next by a raised cosine, `r_k + (r_(k+1) - r_k) × (1 - cos(π u)) / 2` for u from 0 to 1 over the second.
      - **Flutter** is `0.05 ms × sin(2π × 6 Hz × t)`.
      - **depth** is `min(1, T / 30 ms)` for the glided time T, so the wobble never reaches the 2-sample floor at short times.
      - The offset is at most 3.05 ms. Its pitch change, the offset's slope, is at most 0.38% from the wow's sine, 0.47% from r(t), and 0.19% from the flutter: about 1% at 100% wobble.
      - The read is clamped between 2 samples and 8 s plus 4 ms, inside the buffer's headroom (rule 7).
    - *Why:* small changes in a motor's speed make the pitch drift, and a delay line moved in time models them (Chowdhury 2019, section 4.4). A bounded offset is used, not a speed that drifts, because a drifting speed adds up to a random walk with no bound. The depth is set for character, well beyond a tape machine in good order.
    - Hysteresis is not modelled. It needs a solver run several times a sample (Chowdhury 2019, section 3.2) for little gain in an echo.

### Analog (B3)

21. **Analog models a long clocked chain of storage cells, N = 4096.**
    - **The clock** for time T is `f_clock = N / (2T)` ([Raffel and Smith 2010, section 2.1](#sources)).
    - **The loop filter** is two 12 dB/octave low-passes in series, at `f_clock / 3`, held between 1.5 kHz and 16 kHz. Because the cutoff follows the clock, a longer time is darker. *Why:* a chain sampled at `f_clock` passes nothing above `f_clock / 2`, and its filters sit between a third and a half of it. Some echoes go as low as 1.5 kHz (Raffel and Smith, section 2.2). Tying the cutoff to the clock is their switched-capacitor variant.
    - **Roughness:** a polynomial with second and third harmonics, set so that a full-scale sine gets 4% distortion. That is 1% for every 1,024 stages (Raffel and Smith, section 4.4). It sits after the filters. At short times the cutoff is up to 16 kHz, so some of its harmonics land above half the sample rate and fold back. At 4% distortion they are about 28 dB down, and the loop filter cuts them again on every pass. A 20 Hz high-pass in the loop removes the DC its even term makes.
    - **Wobble:** the read moves by Tape's wow at half its depth, with no flutter, as a slow drift of the clock.
    - **No compander and no hiss.** *Why:* a compander exists to hide the chain's noise (section 3). A digital line has none. Hiss in a loop would never let the tail ring out.

### Reverse (B3)

22. **Reverse reads with two heads that run backward, driven by one shared window clock.**
    - **The window W** is the time, at most 4 s. *Why 4 s:* a head reads back across up to two windows, and the buffer is 8 s.
    - **The clock runs in halves of W / 2.** At the start of each half it reads the time, so a new W takes effect at the next half and never inside one.
    - **Within a half**, the clock's phase u runs from 0 to 1. The head that is rising has level `sin²(π u / 2)` and the head that is falling has `cos²(π u / 2)`, so the two levels always sum to 1, whatever W is. At the end of the half the roles swap.
    - **A head restarts when its level is 0**, at the start of its rising half. Its delay starts at 2 samples and grows by 2 samples every sample, so it reads backward at the speed of the tape, a pitch change ratio of -1 (Dattorro 1997, Part 2, section 4.4.3). It lives for two halves, so its delay ends at most at 2 samples plus 8 s.
    - *Why:* a splice crossfaded with raised-cosine quadrants has no click (Dattorro 1997, Part 2, section 6.2.12). One clock for both heads keeps the sum at 1 when W changes.
    - With feedback, a repeat is read backward again, so it plays forward. This is expected.
    - Reverse plays one tap.

### Shimmer (B3)

23. **Shimmer moves every repeat by the interval.** Its ratios are exactly 2 (octave up), 3/2 (fifth up), and 1/2 (octave down).
    - **The path:** the main head reads the buffer, by Fade (rule 11), and its read goes through the pitch shifter. The shifter's output is the wet signal and the repeat that feeds back. So the first echo is already shifted, and each repeat moves once more.
    - **The time:** the shifter's heads sit 30 ms behind its input on average, so the main head reads 30 ms sooner and the echo is centred on `time`. The shortest time in Shimmer is 30 ms plus 2 samples.
    - **A new interval** changes the heads' speed at once. Their windows keep running, so the read does not jump.
    - Shimmer plays one tap.
24. **Before an upward shift, the colour stage low-passes the loop at `0.45 × f_s / ratio`.** The filter is an 8th-order Butterworth low-pass, four 12 dB/octave SVF sections. Octave down has no filter.
    - *Why:* reading at twice the speed folds everything above a quarter of the sample rate, and repeats that climb by octaves would otherwise reach it in a few passes.
    - *Limit:* the band just above the fold point, `0.5 × f_s / ratio`, is cut only a few dB, so a little folding remains in the top of a shifted repeat. The filter cuts it again on every pass. At 0.45 × f_s and Octave up it is more than 45 dB down.
25. **The pitch shifter is a plain algorithm in `loom-dsp`:**
    - It has its own small buffer and two heads over a 60 ms window.
    - Each head's delay moves by `(1 - ratio)` samples per sample (Dattorro 1997, Part 2, section 4.4.3) and wraps between 2 samples and 60 ms.
    - The heads are crossfaded as in rule 22, so their levels sum to 1.
    - A shorter window flutters more, and a longer one smears more. 60 ms is the middle choice.
    - MT-FX-06 (Pitch shifter, #1011) wraps the same algorithm later.

### Taps (B3)

26. **`taps` = N splits the time into N taps.**
    - Tap k reads at `k × T / N`, rounded to a whole sample, and is heard at level `(N - k + 1) / N`, so the taps' levels sum to `(N + 1) / 2`.
    - All taps move together: in Fade every tap gets its second head at once and they share one crossfade, and in Glide they share one smoother.
    - The last tap, at T, is the one that feeds back, **at full level**: the loop takes its read before the `1 / N` it is heard at. So the repeats keep their level from `feedback` alone, whatever N is.
    - With one tap the module is a plain delay.
    - Reverse and Shimmer play one tap, and `taps` is hidden there.
    - *Why:* a short rhythm inside each repeat, from one control.

### Spread and ping-pong

27. **Spread s crosses the sides.**
    - **The loop's input:** `in_L = (1 - s) × x_L + s × (x_L + x_R) / 2` and `in_R = (1 - s) × x_R`. At 100% the mono sum enters the left side only. It is halved so a centred sound, the same on both sides, keeps its level. A sound on one side only drops 6 dB at 100%.
    - **The feedback is blended:** `fb_L = (1 - s) × y_L + s × y_R` and `fb_R = (1 - s) × y_R + s × y_L`. That is `M = (1 - s) × I + s × Swap`, whose gains are 1 for what the two sides share and `1 - 2s` for where they differ, so it never adds level and the loop stays bounded.
    - **At 0** each side echoes into itself.
    - **At 100%** a sound enters on the left. The first echo plays on the left, and the repeats go right, left, right: ping-pong, every repeat the same way up.
    - **In the middle** the difference between the sides fades on every pass, so the repeats move toward the centre. At 50% every repeat after the first is the same on both sides, like a mono delay. *Why accept it:* many rooms and phones play in mono. A crossing that kept the stereo width in the middle would have to make some repeats partly opposite in sign, and a centred sound's third repeat at 50% would then fall about 9.5 dB when the sides are summed. Repeats that drift toward the centre stay whole in mono.
    - *Why one knob:* a ping-pong switch beside a width knob would be two controls for one idea.

### Mode changes, seeds, and state

28. **A mode change keeps the buffer.**
    - The incoming colour stage is reset first, then crossfaded with the outgoing one over 30 ms with a raised cosine. The repeats already in the buffer take the new colour on their next pass.
    - A change in where the head reads, such as Diffuse's shorter read or Shimmer's 30 ms, is a Fade (rule 11).
    - Moving into or out of Reverse or Shimmer crossfades the old read path with the new one over 30 ms.
    - *Why:* the echo keeps playing through a change, as a performer expects.
29. **Every random motion has a fixed internal seed, and the right side's seed is offset from the left's.** The right side's sines start a quarter period later. There is no Seed parameter. *Why:* the output is bit-identical on every run (hard rule 3), and the two sides wobble apart.
30. **`reset` clears the buffers, the filters, and the heads, and snaps every smoother.** `param_glide` gives each smoothed parameter its time. `copy_state_from` takes over the buffers and every running state, so a replacement keeps the echoes.
31. **Block-size invariant.** Every smoother, head, window, and fade steps once per frame, so 1 frame or 512 give the same output (hard rule 2).

## Panel

- **The order:** header; the ports, `in` on the left and `out` on the right; a shape preview and the readout; a row of select lists; then two rows of knobs.
- **The select row:** Mode, Time mode, Note (in Notes), then Change (Clean and Diffuse) or Interval (Shimmer). The Note is a select list: a note length is a named choice ([panels, Choice names](panels.md#choice-names)).
- **First knob row:** Time (in Seconds), Feedback, Tone, then Wobble (Tape and Analog) or Diffusion (Diffuse).
- **Second knob row:** Taps (Clean, Tape, Diffuse, Analog), Spread, Mix, Output.
- **Rows close up.** A hidden control's row closes up and is centred again (ADR-0030). Each row holds at most four controls, and at least two in every mode and time mode (Mode and Time mode; Feedback and Tone; Spread, Mix, and Output), so no row ever empties. The tile is as wide as four controls, and its height is the same in every mode.
- **The shape preview** is the existing `Widget::shape`. It draws the repeats as a decaying row of peaks for the time, the feedback, and the taps. It is decoration only, and it is hidden from the accessibility tree.
- **The readout** is a `Readout` of width 12 whose text the module forms from the display values and the parameters, a new optional text function on the widget, added in B2 as `Shape` has its sampler.
  - Seconds: "375 ms". Notes: "1/8 dotted, 375 ms".
  - A time is whole milliseconds from 10 ms ("16 ms"), one decimal below ("1.4 ms"), and seconds with up to two decimals from 1 s ("1.5 s", "8 s"). The spoken line says it the same way.
  - Held: "held at 8 s", or "1 bar, held at 8 s" in Notes. The figure is the `time_now` display value, so it is the real limit: 8 s, 4 s in Reverse, or the floor in Diffuse and Shimmer, such as "held at 16 ms".
  - The readout is a node in the accessibility tree, with its text as its value, and its value is sent at most every 250 ms, as every live value is ([ui-layer, section 7](ui-layer.md#7-the-accessibility-tree)).
- **Until the face is built,** the tile's description in the accessibility tree carries the face's spoken line ([below](#the-taps-face-built-later)) after its neighbours ([canvas accessibility, rule 19](canvas-accessibility.md)), so a screen-reader player hears the repeats from B2 on.
- **The face is "none yet".** The Delay takes the **Taps** archetype ([module faces, The archetypes](module-faces.md#the-archetypes)), which is built in its own pull request (B6). Until then the preview stands in its place. The face's answers are written here now, so it is built to them.

### The Taps face (built later)

- **Draws:** stems along a time axis in ms and in beats. The first stem is at the time, and faded stems follow for the repeats, each at its level from feedback. With taps, the stems inside each repeat show too. Stems are drawn in the audio role's colour. Reverse and Shimmer draw only the first stem, because their repeats are not copies at fixed levels.
- **Handles:** the first stem moves along x (twin: Time, or Note in Notes mode, where it steps through the notes). The second stem moves along y (twin: Feedback). A focused handle moves as an arrow on its twin does, and Shift is finer ([module faces, rule 1](module-faces.md#rules)).
- **Spoken line, written first:** "Delay, Tape. 375 ms, a dotted eighth. Feedback 50%, 10 repeats above minus 60 dB."
  - The name is the module, the face, and the mode.
  - The time is said as the readout shows it, with "held at" when it is held: "Delay, Clean. Held at 8 s, 1 bar."
  - With more than one tap, the count follows the time: "375 ms, 4 taps."
  - The repeats are those whose level from feedback alone is above -60 dB: `ceil(log(0.001) / log(feedback))`, at least 1. A repeat exactly at -60 dB is not above it, so at 10% the count is 3. Feedback is said in percent.
  - At 0% the line says "Feedback 0%, no repeats."
  - At 100% it says "repeats hold" in Clean and Diffuse with Tone flat, and "repeats fade slowly" in the other modes.
  - Reverse and Shimmer say no count: "Delay, Shimmer, octave up. 375 ms. Feedback 50%."
  - In Seconds the note name is given only when the time is within 1% of a note at the tempo.
  - The line is read on focus and on change.
- **Reduced motion:** nothing moves. There is no playhead, so nothing changes.
- **Tokens:** the audio role colour, the existing face dim for the faded stems, and orange handles. No new token is expected. If one is needed, the face's pull request names it, with its kind and the 3:1 floor.

## Acceptance criteria

- [x] Registers as `loom.fx.delay` in `ALL`, passes `panels_follow_the_spec`, `parameters_in_hz_and_seconds_are_logarithmic`, and the named-choice test, and builds for `wasm32-unknown-unknown`. (test)
- [x] Clean, feedback 0, mix 1, a time of a whole number of samples: an impulse of 0.5, the soft limit's knee, comes out once, at exactly the time in samples, with value 0.5. A louder impulse comes out bent by the soft limit (rule 15). (unit test)
- [x] Clean, feedback 50%, Tone 0, spread 0, a whole-sample time, input below -6 dBFS: each repeat is exactly 0.5 times the last. (unit test)
- [x] Feedback 100%, Tone 0, Spread 0, whole-sample time: in Clean a burst at -7 dBFS, and in Diffuse a 10 ms burst at -40 dBFS, still has its level after 60 s, within 0.1 dB, and no buffer value passes 0.5. (unit test)
- [ ] Feedback 100%, full-scale stereo noise for 60 s, every mode, 4 taps where shown, output +24 dB: every output sample is finite and within rule 17's bound for its mode, and no buffer sample is above 1 in size. (unit test)
- [x] Feedback below 100%, every mode: after the input stops, the tail falls 60 dB within the time feedback alone predicts, plus 1 s. (unit test)
- [ ] Notes mode: at 120 BPM, "1/8 dotted" is 0.375 s, and at 20 BPM "1 bar" is held at 8 s with `held` 1. Diffuse with 4 taps and time 10 ms holds at four times its floor with `held` 1. (unit test)
- [x] Fade: a target 1 sample or more away starts a 30 ms raised-cosine crossfade, and a closer one does not. With the buffer holding a sine of peak A, no wet step is larger than the sine's largest step plus `2A × sin(π / (2N))`, at 44.1 and 48 kHz. Glide: the delay follows a one-pole smoother of 100 ms, or 250 ms in Tape. (unit test)
- [x] Tape: at 100% wobble, the read's offset is never more than 3.05 ms, its slope never more than 1.1%, and the read never closer than 2 samples, at times from 1 ms to 8 s. (unit test)
- [x] Spread 100%: an impulse on the left gives repeats on the left, right, left, right, each in one side only and each positive. Spread 50%, Clean: every repeat after the first is the same on both sides. (unit test)
- [x] Equal-power mix: with uncorrelated dry and wet at equal power, the output power at mix 0.5 is within 0.1 dB of the power at 0 and at 1. (unit test)
- [x] Mono input: both sides of `out` are equal at spread 0 in Clean. (unit test)
- [x] Tone's value text is "Dark 40%" at -0.4, "Flat" at 0, and "Thin 40%" at 0.4. The readout reads "1/8 dotted, 375 ms" at 120 BPM in Notes and "held at 8 s" when held. The shape preview is not in the accessibility tree, and the tile's description holds the spoken line after its neighbours. (unit test)
- [x] One reference render per mode in `crates/loom-modules/tests/reference.rs`, identical at block sizes 1, 77, and 512. (test)
- [x] `tests/no_alloc.rs`: every mode, while the mode, time, time mode, tempo, and every knob change, allocates nothing. (test)
- [x] `param_glide`, `copy_state_from`, and the normals tests pass for the module. (test)
- [ ] Analog (B3): a longer time is darker. The loop's low-pass is at `f_clock / 3`, held between 1.5 and 16 kHz. (unit test)
- [ ] Reverse (B3): a rising ramp comes out falling, windowed, and the two head levels sum to 1 at every frame, also across a change of time. (unit test)
- [ ] Shimmer (B3): a sine at 440 Hz comes back at 880 Hz, within 1 Hz, in the first repeat for Octave up. For Octave up, a sine at 0.45 × f_s is at least 45 dB down where it enters the shifter. (unit test)
- [x] A help page in `docs/modules/`, a module sheet looked at before review, the catalogue status, and one example patch per build pull request. The help page says that Clean's default Fade follows a turning time knob in 30 ms steps, while Glide and Tape bend the pitch. (checks)

## Out of scope

- **The Taps face** is built in its own pull request (B6). Until then the panel shows the shape preview, and the tile's description carries the spoken line.
- **Tape hysteresis** (rule 20) and **compander noise** (rule 21).
- **Self-oscillation above 100% feedback.** This module holds at 100% and goes no further.
- **Per-tap levels, times, and pans.** `taps` gives a fixed rhythm.
- **Freeze and buffer repeat** are their own modules: MT-FX-08 (#1014) and MT-FX-04.
- **A time input in seconds.** The Delay Line keeps one (rule 4).

## Sources

1. J. O. Smith III, *Physical Audio Signal Processing*, CCRMA, Stanford University, online book, sections "Schroeder Allpass Sections" and "Allpass from Two Combs". https://ccrma.stanford.edu/~jos/pasp/
2. J. Dattorro, "Effect Design, Part 1: Reverberator and Other Filters", *J. Audio Eng. Soc.*, vol. 45, no. 9, pp. 660-684, Sept. 1997. Section 1.3.1, input diffusers.
3. J. Dattorro, "Effect Design, Part 2: Delay-Line Modulation and Chorus", *J. Audio Eng. Soc.*, vol. 45, no. 10, pp. 764-788, Oct. 1997. Section 4.4.3, constant pitch change, with its note on reading backward. Section 6.2.12, the splicer and its raised-cosine crossfade.
4. C. Raffel and J. Smith, "Practical Modeling of Bucket-Brigade Device Circuits", *Proc. 13th Int. Conf. Digital Audio Effects (DAFx-10)*, Graz, 2010. Sections 2.1 (delay and clock), 2.2 (filters), 3 (compander), 4.1 (a changing clock), and 4.4 (distortion).
5. J. Chowdhury, "Real-Time Physical Modelling for Analog Tape Machines", *Proc. 22nd Int. Conf. Digital Audio Effects (DAFx-19)*, Birmingham, 2019. Eq. 13 (playback losses), section 3.2 (hysteresis), and section 4.4 (wow and flutter).
