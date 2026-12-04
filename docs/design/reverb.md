# Reverb Specification

One reverb module (`MT-FX-01`) with six characters: a room, a hall, a plate, a cloud, a spring, and a shimmer, built from a network of delays.

- **Kind:** living specification.
- **Status:** Draft. It becomes Agreed when the B1 review round passes, and it never merges as Draft.
- **Decision behind it:** [ADR-0018](../adr/0018-clean-room-module-development.md) (clean room), [ADR-0020](../adr/0020-inferred-channel-count.md) (stereo ports), [ADR-0030](../adr/0030-panels-hide-controls-a-mode-does-not-use.md) (hidden controls), [ADR-0035](../adr/0035-pure-dsp-algorithms-in-loom-dsp.md) (algorithms in `loom-dsp`). No new ADR: the structure is a rule with its reasons ([rule 5](#structure)).
- **Use case and requirements:** [FR-LIB-09](../product/requirements.md#5-module-library-lib), [FR-LIB-15](../product/requirements.md#5-module-library-lib), [FR-SIG-07](../product/requirements.md#1-signal-model-sig), [NFR-RT-01](../product/non-functional-requirements.md#real-time-safety-rt), [NFR-SND-02](../product/non-functional-requirements.md#sound-quality-and-determinism-snd). Catalogue: MT-FX-01, traits Character, Mix and output.
- **Background:** [Echoes and reverberation](../learn/echoes-and-reverberation.md).
- **Prior art:** rooms, halls, plates, and spring tanks, named only to explain an idea. Each mode is designed from the sources under [Sources](#sources).
- **Issues:** [#1000](https://github.com/brylie/LoomDSP/issues/1000).
- **Code:** to come: `crates/loom-dsp/src/` (the network, the diffusers, the spring chain), `crates/loom-modules/src/fx/reverb.rs`.

<!-- Spec first: agree on this before building. Keep it true as the code is
     built. See README.md in this folder. -->

## Goal

> My plucked line sounds dry. I put a Hall after it and it sits in a space. I turn Decay up and the notes run into each other. For a pad I choose Cloud, and the chords blur into a wash that hardly ends. For a guitar-like sound I choose Spring, and it twangs.

## Behaviour

`loom.fx.reverb`, name "Reverb", category Effects, family Filters and effects.

| | |
|---|---|
| Inputs | `in` (audio, `Stereo`, default 0) |
| Outputs | `out` (audio, `Stereo`) |
| Parameters | See the table below |
| Panel | See [Panel](#panel) |

### Modes

`mode` is a select list. Choices are saved by number, so modes are listed in the order they are built.

| # | Mode | Its sound | Built in |
|---|---|---|---|
| 0 | Room | A small, short space with clear early reflections. | B4 |
| 1 | Hall | A large, long space. Its early reflections are wider and softer. | B4 |
| 2 | Plate | Bright and dense at once, with no early reflections. | B4 |
| 3 | Cloud | Very dense and slow, for washes that hardly end. | B4 |
| 4 | Spring | The bouncing, twanging echoes of a spring tank. | B5 |
| 5 | Shimmer | A hall whose tail is partly moved up by an interval and fed back, so it glows and rises. | B5 |

### Parameters

| Parameter | Label | Range | Default | Mapping and notes | Shown in |
|---|---|---|---|---|---|
| `mode` | Mode | the six modes above | Hall | Choice | All |
| `size` | Size | 0 to 100% | 70% | Linear, glides over 200 ms ([rule 12](#changes-while-it-plays)) | All |
| `decay` | Decay | 0.1 to 60 s | 2.8 s | Logarithmic. The time for the tail to fall 60 dB at low frequencies | All |
| `predelay` | Pre-delay | 0 to 250 ms | 20 ms | Linear, glides over 50 ms | All |
| `diffusion` | Diffusion | 0 to 100% | 70% | Linear, smoothed 10 ms | All but Spring |
| `damping` | Damping | 0 to 100% | 40% | Linear, smoothed 10 ms. How much faster high sounds fade | All |
| `modulation` | Modulation | 0 to 100% | 25% | Linear, smoothed 10 ms | All |
| `interval` | Interval | 0 Octave up, 1 Fifth up | Octave up | Choice (B5) | Shimmer |
| `shimmer` | Shimmer | 0 to 100% | 30% | Linear, smoothed 10 ms (B5) | Shimmer |
| `mix` | Mix | 0 to 100% | 25% | Linear, smoothed 10 ms. Equal power | All |
| `output` | Output | -24 to 24 dB | 0 dB | Smoothed 10 ms | All |

The four modes of B4 use every control, so none is hidden in them. ADR-0030 hides only a control that does nothing.

**Choosing a mode does not move a knob.** Each mode sets its own internal lengths, reflections, and character ([rule 9](#the-modes)). The knobs keep the player's values, so one change of mode compares two characters with the same settings.

### Signal path

For each side:

1. **Pre-delay:** a delay line of up to 250 ms.
2. **Early reflections,** in Room and Hall only: a tapped delay line read after the pre-delay ([rule 8](#early-reflections)).
3. **Input diffusion:** four Schroeder all-passes per side ([rule 6](#input-diffusion)).
4. **Late reverberation:** an eight-line feedback delay network fed by both sides ([rule 5](#structure)).
5. **Out:** wet is the early reflections plus the late part. `out = output × (cos(θ) × in + sin(θ) × wet)`, with θ = mix × π/2.

## Rules

### Both sides and the mix

1. **`in` and `out` are `Stereo`.** A mono cable reads on both sides, and `out` is always stereo ([stereo, rules 5, 7, and 12](stereo.md#rules)). *Why:* one network spreads a sound across both sides, which two copies could not do.
2. **The mix is equal power:** dry × cos(θ), wet × sin(θ), θ = mix × π/2. *Why:* a reverberated signal is uncorrelated with the dry one, so their powers add, and equal power keeps the loudness even across the knob. *Departure:* Dynamics uses a linear blend ([dynamics, rule 15](dynamics-eq-crossover.md#mix-and-output)), because its dry and processed signals are in phase. A reverb's are not.
3. **`output` comes after the blend.** There is no level match: matching would turn a growing tail down.
4. **No Freeze.** An endless hold is Freeze, MT-FX-08, its own module in [#1014](https://github.com/brylie/LoomDSP/issues/1014). The longest decay is 60 s.

### Structure

5. **One feedback delay network (FDN) serves every mode but Spring.**
   - **The network:** eight delay lines. The input of line i is `u_i + Σ_j q_ij × h_j(y_j)`, where `y_j` is line j's output and `h_j` its absorption filter ([JOS, FDN](#sources); Jot and Chaigne 1991).
   - **The matrix:** Q is the Kronecker product of the 2 × 2 normalised Hadamard matrix and the 4 × 4 Householder matrix `A_4 = I - (1/2) × 1 1ᵀ`. Every entry has the same size, 1/(2√2).
     - It is orthogonal, because both factors are, so it keeps energy exactly. Every loss is then set by the filters.
     - It costs 7 additions for each `A_4` and one multiply per line.
     - *Why not the 8 × 8 Householder:* its diagonal dominates for N above 4, so the network drifts toward eight separate combs ([JOS, Householder feedback matrix](#sources)). The product keeps every line feeding every other at equal strength.
   - **Stereo:** the left side's diffused input enters lines 0, 2, 4, and 6, and the right side's enters 1, 3, 5, and 7. The left output sums all eight lines with the signs of one Hadamard row, and the right with another row, scaled by 1/√8.
   - **Plate** uses this network too, with its own lengths and diffusion.
   - *Why one network:* decay and damping are exact targets in it, whatever the lengths, so every mode is set by the same few numbers and tested once. Spring's sound comes from dispersion, which the network does not make, so Spring has its own structure ([rule 15](#spring-b5)).
6. **Input diffusion** is four Schroeder all-passes per side, in series, at gain `0.7 × diffusion`.
   - *Why:* they turn a sharp attack into a dense cloud before it reaches the network, so a drum does not come back as strong repeating clicks (Dattorro 1997, Part 1, section 1.3.1).
   - 0 is no diffusion. Gains near 1 buzz, and the best diffusion is nearer 0.5 than 1 (Dattorro), so 0.7 is the top. JOS calls 0.7 a typical gain.
   - Their lengths are in the mode table ([rule 9](#the-modes)), rounded to prime numbers of samples. The right side's are 7% longer.
7. **Line lengths follow one rule.**
   - Line i of 8 has length `L_min × (L_max / L_min)^(i / 7)`, scaled by `0.25 + 0.75 × size`, then rounded to the nearest prime number of samples. Equal results move to the next prime.
   - Distinct primes are mutually prime. That puts off the first repeat of the pattern as long as possible ([JOS, choice of delay lengths](#sources)).
   - Each mode gives `L_min` and `L_max` at full size ([rule 9](#the-modes)).
   - *About density:* JOS gives a mode-density guide, a total delay of at least `0.15 × T60 × f_s` samples. The network meets it at the default Hall decay: Hall's eight lines at 70% size total about 0.46 s, and 2.8 s needs 0.42 s. Long decays rely on modulation to break up the ringing, as Dattorro finds it does ([rule 10](#decay-damping-and-modulation)). He also notes that the guide is not a hard rule.
8. **Early reflections** are a tapped delay line read after the pre-delay (JOS, early reflections).
   - The taps come from a fixed seed. Their times are spread over the mode's span, scaled by size. Their levels fall as `1 / (1 + t / 20 ms)`, with seeded signs.
   - The right side's taps come from another seed, so the sides differ.
   - The early part's level in the wet signal is 0.5.
   - Room has 8 taps over 2 to 35 ms, and Hall has 12 taps over 8 to 80 ms.
   - Plate and Cloud have none. *Why:* a plate gives dense echoes at once, with no separate reflections (Dattorro 1997, Part 1, section 1.2), and a cloud is meant to blur them.

### The modes

9. **Each mode is a set of numbers, not a set of knob values.**

   | Mode | Lines, `L_min` to `L_max` at full size | Input all-pass lengths | Early reflections |
   |---|---|---|---|
   | Room | 9 to 31 ms | 1.3, 2.1, 3.3, 5.3 ms | 8 taps, 2 to 35 ms |
   | Hall | 40 to 120 ms | 1.3, 2.1, 3.3, 5.3 ms | 12 taps, 8 to 80 ms |
   | Plate | 7 to 48 ms | 1.7, 2.9, 4.7, 7.1 ms | None |
   | Cloud | 60 to 180 ms | 5, 8, 13, 21 ms | None |
   | Shimmer (B5) | as Hall | as Hall | as Hall |

   These numbers are the spec's own. They come from the rules above and from listening, not from any product or paper.

### Decay, damping, and modulation

10. **Decay and damping set each line's absorption filter exactly.**
    - Each filter is the first-order form `h(z) = g′ × (1 - p) / (1 - p z⁻¹)`, so its gain at DC is g′ (JOS, orthogonalised first-order delay filter design).
    - For a line of M samples at sample rate f_s, `g′ = 10^(-3 M / (f_s × T60_low))`, where T60_low is `decay`.
    - The pole p is set so the gain at 5 kHz is `R = 10^(-3 M / (f_s × T60_high))`, with `T60_high = decay × (1 - 0.9 × damping)`. So high sounds fade up to ten times faster.
    - From `|h(e^{jω₀})|² = R²`, with `c = cos(ω₀)`: `(g′² - R²) p² - 2 (g′² - R² c) p + (g′² - R²) = 0`. Its two roots multiply to 1, and p is the one in [0, 1).
    - *Why 5 kHz and not half the sample rate:* a target at half the sample rate would make the same patch sound different at 44.1 and 96 kHz. JOS gives the form for DC and half the sample rate. This keeps the form and moves the second point.
    - There is no tonal correction filter. *Why:* the darkening of the tail is what damping is for.
11. **Modulation moves each line's read point with a slow sine.** The rates are spread evenly from 0.3 to 1.3 Hz, with fixed phases spread round the cycle, and the depth is `modulation × 0.5 ms` peak. Reads use the Catmull-Rom read of [delay](delay.md), which never amplifies ([delay, rule 10](delay.md#rules)).
    - *Why:* a slow pitch change of a fraction of a millisecond breaks up the ringing of a fixed network (Dattorro 1997, Part 1, section 1.3.7). There it is on the order of 1 Hz, with a peak of about 8 samples at about 29.8 kHz. The sines are fixed, so the output is bit-identical (hard rule 3).

### Changes while it plays

12. **Size glides.** Line lengths, all-pass lengths, and reflection times follow `size` through a one-pole smoother over 200 ms, and the pitch bends a little while they move. *Why:* a jump would click, and a short bend is the expected sound of a turned size knob.
13. **A mode change among the network's modes glides too.** The lengths and filters move to the new mode's values over 200 ms, and the early reflections crossfade over 50 ms, so the tail plays on. Changing to or from Spring fades the old structure's output out over 50 ms, and the new one starts empty. *Why:* running both structures at once during a change would double the cost.

### Safety

14. **The network cannot grow.**
    - The matrix is orthogonal, so it keeps energy, and every absorption filter's gain is at most g′ < 1 at every frequency.
    - The read never amplifies.
    - So the loop gain is below 1 for any finite decay, and the tail always falls.
    - A non-finite sample is written as 0, and products below 10⁻²⁰ flush to 0 ([delay, rule 9](delay.md#rules)).

### Spring (B5)

15. **Spring is the parametric structure of Välimäki, Parker, and Abel, as Parker (2011, section 2) describes it.** It has two feedback loops per side.
    - **The low loop** makes the main chirps.
      - It has a round-trip delay and a cascade of M stretched first-order all-passes `A(z^k) = (a + z⁻ᵏ) / (1 + a z⁻ᵏ)`, followed by a low-pass at the transition frequency f_C.
      - The group delay of the cascade is `D(ω) = k M (1 - a²) / (1 + 2a cos(ωk) + a²)` (Parker 2011, eq. 4). Its first peak is at `ω = π / k`, so `k = round(f_s / (2 f_C))` puts it at f_C.
    - **The high loop** makes the faint wide-band chirps, with unstretched all-passes (k = 1), at -20 dB.
    - **The spec's numbers:**
      - f_C is 4.5 kHz. Real springs rarely go above 5 kHz (Parker, section 3.2).
      - The low loop has a = 0.6 and M = 80. At 48 kHz, k = 5, so its group delay runs from about 2 ms at DC to about 33 ms at f_C. That is the chirp.
      - The high loop has a = 0.6 and M = 40.
    - **Size** sets the round trip, from 20 to 80 ms. The right side's round trip is 7% longer.
    - **Decay** sets the loop gain to `10^(-3 × T_loop / decay)`, so the echoes fall 60 dB in the decay time. Here T_loop is the round trip plus the cascade's delay at DC.
    - **Damping** lowers a low-pass in the loop from 8 kHz to 2 kHz.
    - **Modulation** drifts the round trip slowly, as the model's random modulation does.
    - **Diffusion** is hidden.
    - *Why this structure:* a spring's sound comes from dispersion, where low and high frequencies cross the spring at different speeds and each echo bends into a chirp. Long all-pass chains make that, and a network of plain delays does not.

### Shimmer (B5)

16. **Shimmer is the Hall network plus the pitch shifter of [delay, rule 24](delay-effect.md#shimmer-b3) in a feedback path.** A share `shimmer` of the late output is low-passed at `0.45 × f_s / ratio`, shifted by `interval`, and added to the network's input. The ratio is exactly 2 or 3/2.
    - The path has the soft limit of [delay, rule 15](delay-effect.md#feedback-and-safety). Its gain falls as the decay rises, so the shifted path alone falls 60 dB within twice the decay.
    - *Why:* an upward shift fed back climbs and glows. Unchecked, it would build without end, because a long decay gives the network a large gain over time.

### Seeds and state

17. **Every random choice has a fixed internal seed, and the right side's seed is offset from the left's.** There is no Seed parameter.
18. **`reset` clears every line and filter and snaps every smoother.** `param_glide` gives each smoothed parameter its time, and `copy_state_from` takes over every running state.
19. **Block-size invariant.** Every smoother and modulator steps once per frame (hard rule 2).
20. **Memory is allocated at `new`:**
    - every line sized for its longest length (Cloud's, at full size, plus the modulation depth);
    - the pre-delay of 250 ms and the longest early-reflection line;
    - Spring's chains and the pitch shifter.

    The total is under 2 MB at 192 kHz. The build pull request states the exact figure.

## Panel

- **The order:** header; the ports, `in` on the left and `out` on the right; a shape preview; a row of select lists; then two rows of knobs.
- **The shape preview** is the existing `Widget::shape`. It draws the tail's level in dB over time: the pre-delay gap, then a falling line that reaches -60 dB at the decay. It is decoration only.
- **The selects:** Mode, and Interval (Shimmer).
- **Knobs, first row:** Size, Decay, Pre-delay, Diffusion.
- **Knobs, second row:** Damping, Modulation or Shimmer, Mix, Output.
- **Size:** the tile is sized for the mode with the most controls.
- **The face is "none yet".** The Reverb takes the **Taps** archetype, which is built in its own pull request (B6). B1 adds the Reverb to the archetype's list in [module faces](module-faces.md#the-archetypes).

### The Taps face for the Reverb (built later)

- **Draws:** the pre-delay as a gap on a time axis. Then, in Room and Hall, the early reflections as stems. Then the late part as a falling envelope that reaches -60 dB at the decay. The envelope is drawn in the audio role's colour, and the stems with the existing face dim.
- **Handles:** one at the -60 dB point, which moves along x (twin: Decay), and one at the end of the gap (twin: Pre-delay). Their keys are the twins'.
- **Spoken line, written first:** "Reverb, Hall. Decay 2.8 s, pre-delay 20 ms, size 70%." It is read on focus and on change.
- **Reduced motion:** nothing moves, so nothing changes.
- **Tokens:** the audio role colour, the existing face dim, and orange handles. No new token is expected.

## Acceptance criteria

- [ ] Registers as `loom.fx.reverb` in `ALL`, passes `panels_follow_the_spec`, `parameters_in_hz_and_seconds_are_logarithmic`, and the named-choice test, and builds for `wasm32-unknown-unknown`. (test)
- [ ] The matrix is orthogonal: `QᵀQ = I` within 1e-6. (unit test)
- [ ] Decay: for each B4 mode at decays of 0.5, 2.8, and 20 s, the impulse response's energy decay, measured in octave bands at 250 Hz, falls 60 dB in the decay time within 10%. (unit test)
- [ ] Damping: at damping 100%, the decay at 5 kHz is a tenth of the decay at 250 Hz, within 15%. (unit test)
- [ ] Bounded: full-scale stereo noise for 60 s at decay 60 s, every mode, gives only finite output below the stated bound. After the input stops the tail falls 60 dB within the decay plus 10%. In Shimmer, within twice the decay plus 2 s. (unit test)
- [ ] Mono input gives a stereo output whose two sides correlate below 0.5. (unit test)
- [ ] Equal-power mix, as for the Delay. (unit test)
- [ ] Line lengths are distinct primes at 44.1, 48, 96, and 192 kHz, at size 0 and 100%. (unit test)
- [ ] One reference render per mode, identical at block sizes 1, 77, and 512. (test)
- [ ] `tests/no_alloc.rs`: every mode, while the mode, size, decay, and every knob change, allocates nothing. (test)
- [ ] `param_glide`, `copy_state_from`, and the normals tests pass for the module. (test)
- [ ] Spring (B5): a click gives chirps whose peak group delay falls at f_C within 10%, and repeats at the round-trip time. (unit test)
- [ ] A help page in `docs/modules/`, a module sheet looked at before review, the catalogue status, and one example patch per build pull request. (checks)

## Out of scope

- **Freeze** is MT-FX-08, #1014.
- **The Taps face** is built in its own pull request (B6).
- **A tonal correction filter** (rule 10).
- **Pre-delay in notes.** It is in seconds only.
- **A Width control.** Both sides always spread fully.
- **Convolution with recorded spaces** is MT-FX-09.

## Sources

1. J. O. Smith III, *Physical Audio Signal Processing*, CCRMA, Stanford University, online book. Sections "Feedback Delay Networks", "FDN Stability", "Householder Feedback Matrix", "Choice of Delay Lengths", "Mode Density Requirement", "Achieving Desired Reverberation Times", "First-Order Delay-Filter Design", "Orthogonalized First-Order Delay-Filter Design", "Schroeder Allpass Sections", and "Early Reflections". https://ccrma.stanford.edu/~jos/pasp/
2. J.-M. Jot and A. Chaigne, "Digital Delay Networks for Designing Artificial Reverberators", 90th AES Convention, Paris, Feb. 1991, preprint 3030. Paywalled and not read: its network and absorption filters are used as JOS (source 1) presents them.
3. J. Dattorro, "Effect Design, Part 1: Reverberator and Other Filters", *J. Audio Eng. Soc.*, vol. 45, no. 9, pp. 660-684, Sept. 1997. Sections 1.2 (color), 1.3.1 (input diffusers), and 1.3.7 (delay modulation).
4. J. Parker, "Efficient Dispersion Generation Structures for Spring Reverb Emulation", *EURASIP Journal on Advances in Signal Processing*, vol. 2011, article 646134, 2011. Section 2 (the parametric model), eq. 4, and section 3.2.
5. V. Välimäki, J. Parker, and J. S. Abel, "Parametric Spring Reverberation Effect", *J. Audio Eng. Soc.*, vol. 58, no. 7/8, pp. 547-562, 2010. Paywalled and not read: its model is used as Parker (source 4) describes it.

## Open points

1. **A high decay for Cloud.** The ruling asks for Cloud's default decay to be high, but a parameter has one default, and this spec says a mode change moves no knob. *Pick:* keep that rule. Cloud gets its wash from its long lines and heavy diffusion at any decay, and the help page and the example patch show it at 20 s. *Alternative:* choosing Cloud sets Decay to 20 s as one undo step. That is a hidden edit, and it makes a fair comparison of two modes impossible.
