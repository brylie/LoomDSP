# Reverb Specification

One reverb module (`MT-FX-01`) with six characters: a room, a hall, a plate, a cloud, a spring, and a shimmer, built from a network of delays.

- **Kind:** living specification.
- **Status:** Agreed.
- **Decision behind it:** [ADR-0018](../adr/0018-clean-room-module-development.md) (clean room), [ADR-0020](../adr/0020-inferred-channel-count.md) (stereo ports), [ADR-0030](../adr/0030-panels-hide-controls-a-mode-does-not-use.md) (hidden controls), [ADR-0035](../adr/0035-pure-dsp-algorithms-in-loom-dsp.md) (algorithms in `kudelma-dsp`). No new ADR: the structure is a rule with its reasons ([rule 5](#structure)).
- **Use case and requirements:** [FR-LIB-09](../product/requirements.md#5-module-library-lib), [FR-LIB-15](../product/requirements.md#5-module-library-lib), [FR-SIG-07](../product/requirements.md#1-signal-model-sig), [NFR-RT-01](../product/non-functional-requirements.md#real-time-safety-rt), [NFR-SND-02](../product/non-functional-requirements.md#sound-quality-and-determinism-snd). Catalogue: MT-FX-01, traits Character, Mix and output.
- **Background:** [Echoes and reverberation](../learn/echoes-and-reverberation.md).
- **Prior art:** rooms, halls, plates, and spring tanks, named only to explain an idea. Each mode is designed from the sources under [Sources](#sources).
- **Issues:** [#1000](https://github.com/brylie/LoomDSP/issues/1000).
- **Code:** `crates/kudelma-dsp/src/reverb.rs` and its folder (the network, the diffusers, the early taps, the prime table, and Spring's loops in `reverb/spring.rs`), `crates/kudelma-dsp/src/pitch_shift/intervals.rs` (Shimmer's low-passes and shifters, shared with the Delay), `crates/kudelma-modules/src/fx/reverb.rs` and its folder (the module, its spoken line, and its face), and `crates/kudelma-modules/src/fx/blend.rs` (the blend every stage runs on).

<!-- Spec first: agree on this before building. Keep it true as the code is
     built. See README.md in this folder. -->

## Goal

> My plucked line sounds dry. I put a Hall after it and it sits in a space. I turn Decay up and the notes run into each other. For a pad I choose Cloud and turn Decay up further, and the chords blur into a wash. For a guitar-like sound I choose Spring, and it twangs. For a pad that glows, I choose Shimmer, and its tail climbs an octave.

## Behaviour

`core.fx.reverb`, name "Reverb", category Effect, family Filters and effects.

| | |
|---|---|
| Inputs | `in` (audio, `Stereo`, default 0) |
| Outputs | `out` (audio, `Stereo`) |
| Parameters | See the table below |
| Panel | See [Panel](#panel) |

### Modes

`mode` is a select list. [Choices go by name](port-and-parameter-text.md#choices-go-by-name), so a patch keeps its mode wherever a later one goes in the list.

| # | Mode | Its sound |
|---|---|---|
| 0 | Room | A small space with clear early reflections. |
| 1 | Hall | A large space. Its early reflections are wider and softer. |
| 2 | Plate | Bright and dense at once, with no early reflections. |
| 3 | Cloud | The densest and slowest-moving, with no early reflections. With Decay turned up, a wash. |
| 4 | Spring | The bouncing, twanging echoes of a spring tank. |
| 5 | Shimmer | A hall whose tail is partly moved by an interval and fed back, so it glows. |

### Parameters

| Parameter | Label | Range | Default | Mapping and notes | Shown in |
|---|---|---|---|---|---|
| `mode` | Mode | the six modes above | Hall | Choice | All |
| `size` | Size | 0 to 1, shown as 0 to 100% | 0.7 | Linear. Not smoothed as a value, as the Delay's Time is not: the lengths it sets glide ([rule 13](#changes-while-it-plays)) | All |
| `decay` | Decay | 0.1 to 60 s | 2.8 s | Logarithmic, smoothed 50 ms on its 0 to 1 position, the curve the engine glides on ([modulation, rule 9](modulation.md#rules)). The time for the tail to fall 60 dB at low frequencies | All |
| `pre_delay` | Pre-delay | 0 to 250 ms | 20 ms | On the [time mapping](modulation.md#parameter-mapping), so 0 is on the knob, smoothed 50 ms on its position. The read point then moves at most 0.5 ms per ms, so the jump between 0 and 1 ms at the bottom of the travel, by hand or by an assignment, never clicks, and a 0 to 250 ms turn lands in about 0.5 s. While the time moves, the pre-delayed sound shifts in pitch, like tape past a moving head: down to half speed, an octave, while it rises, and up to 1.5 times while it falls. The read point never stands still, so the tail is never fed one held sample. It is read between samples | All |
| `diffusion` | Diffusion | 0 to 1, shown as 0 to 100% | 0.7 | Linear, smoothed 10 ms | All but Spring |
| `damping` | Damping | 0 to 1, shown as 0 to 100% | 0.4 | Linear, smoothed 10 ms. How much faster high sounds fade | All |
| `modulation` | Modulation | 0 to 1, shown as 0 to 100% | 0.25 | Linear, smoothed 10 ms | All |
| `interval` | Interval | 0 Octave up, 1 Fifth up, 2 Octave down | Octave up | Choice. The Delay's list ([delay, Parameters](delay-effect.md#parameters)) | Shimmer |
| `shimmer` | Shimmer | 0 to 1, shown as 0 to 100% | 0.3 | Linear, smoothed 10 ms | Shimmer |
| `mix` | Mix | 0 to 1 | 0.25 | Linear, smoothed 10 ms. Equal power. No unit, as the Effect role's `mix` | All |
| `output` | Output | 0 to 3.98, shown as −∞ to +12 dB | 1 (0 dB) | Decibel mapping, smoothed 10 ms | All |

Shares are saved from 0 to 1 and shown as percents, and Output is saved as a gain and shown in decibels ([ADR-0076](../adr/0076-level-names-saved-values-and-parameter-jacks.md)). The rules below say "70%" for a share of 0.7. The Reverb is at version 2.

Interval and Shimmer show only in Shimmer, and Diffusion is hidden in Spring, which has no input all-passes. ADR-0030 hides only a control that does nothing.

**Choosing a mode never moves a knob.** Each mode sets its own internal lengths, reflections, and character ([rule 9](#the-modes)). The knobs keep the player's values, so one change of mode compares two characters with the same settings, and assignments and MIDI mappings on a knob never meet a hidden edit. Cloud's example patch and its help page set Decay to 20 s, to show the wash it is made for.

### Signal path

For each side:

1. **Pre-delay:** a delay line of up to 250 ms. Each sample written into it is guarded ([rule 16](#safety)).
2. **Early reflections,** in Room, Hall, and Shimmer: a tapped delay line read after the pre-delay ([rule 8](#structure)).
3. **Input diffusion,** in every mode but Spring: the pre-delayed input, scaled by 1/32 and passed through a DC blocker, goes through four Schroeder all-passes per side ([rules 5 and 6](#structure)). The diffusers take the pre-delayed input in parallel with the early reflections, not their sum, so the network is fed the same way in every mode.
4. **Late reverberation:** in every mode but Spring, an eight-line feedback delay network fed by both sides ([rule 5](#structure)). In Spring, the pre-delayed input, with no diffusion and no DC blocker, feeds each side's two loops instead ([rule 17](#spring)).
5. **Out:** wet is the early reflections plus the late part, or Spring's output. `out = output × (cos(θ) × in + sin(θ) × wet)`, with θ = mix × π/2.

## Rules

### Both sides and the mix

1. **`in` and `out` are `Stereo`.** A mono cable reads on both sides, and `out` is always stereo ([stereo, rules 5, 7, and 12](stereo.md#rules)). *Why:* one network spreads a sound across both sides, which two copies could not do.
2. **The mix is equal power:** dry × cos(θ), wet × sin(θ), θ = mix × π/2. *Why:* a reverberated signal is uncorrelated with the dry one, so their powers add, and equal power keeps the loudness even across the knob. *Departure:* Dynamics uses a linear blend ([dynamics, rule 15](dynamics-eq-crossover.md#mix-and-output)), because its dry and processed signals are in phase. A reverb's are not.
3. **`output` comes after the blend.** There is no level match: matching would turn a growing tail down.
4. **No Freeze.** An endless hold is Freeze, MT-FX-08, its own module in [#1014](https://github.com/brylie/LoomDSP/issues/1014). The longest decay is 60 s.

### Structure

5. **One feedback delay network (FDN) serves every mode but Spring.**
   - **The network:** eight delay lines. The value written to line i is `limit(u_i + Σ_j q_ij × h_j(y_j))`, where `y_j` is line j's read, `h_j` its absorption filter ([rule 11](#decay-damping-and-modulation)), `limit` the soft limit of [rule 15](#safety), and `u_i` the line's input ([JOS, FDN](#sources); Jot and Chaigne 1991).
   - **The matrix:** Q is the Kronecker product of the 2 × 2 normalised Hadamard matrix `H_2 / √2` and the 4 × 4 Householder matrix `A_4 = I - (1/2) × 1 1ᵀ`. Every entry has the same size, 1/(2√2).
     - It is orthogonal, because both factors are, so it keeps energy exactly. Every loss is then set by the filters.
     - Each `A_4` costs 7 additions and one multiply by 1/2, and `H_2` costs 8 additions: 22 additions in all. The 1/√2 is folded into the absorption gains.
     - *Why not the 8 × 8 Householder:* its diagonal dominates for N above 4, so the network drifts toward eight separate combs ([JOS, Householder feedback matrix](#sources)). The product keeps every line feeding every other at equal strength.
   - **The input:** the left side's diffused signal enters lines 0, 2, 4, and 6, and the right side's enters 1, 3, 5, and 7, each at gain 1/32. *Why so small:* the lines then run 24 dB below a network fed at 1/2, which shares each side's power evenly among its four lines, so they stay below the soft limit's knee ([rule 15](#safety)). The output scales back up. The 1/32 is applied before the diffusers, which is the same linear result, so the all-passes never hold a value near the input's guard ([rule 16](#safety)).
   - **The input is AC-coupled.** Each side's network input passes a DC blocker, the output safety's 5 Hz one-pole high-pass ([output safety](output-safety.md)), as the Delay's loop input does ([delay, rule 14](delay-effect.md#feedback-and-safety)). *Why:* the network keeps what it gets over the whole decay, so at a long decay an offset builds up toward the soft limit, and nothing else in the network removes it. The early reflections are not blocked: they are plain copies of the input, so an offset in them stays at the input's level and never builds.
   - **The output:** the late part of each side sums the eight line reads, taken before Cloud's in-line all-passes (rule 10), with the signs of one row of the 8 × 8 Hadamard matrix, scaled by 16/√8. The input's 1/32 and this 16 cancel to the level of a network fed at 1/2 and read at 1/√8. The sign for line j in row r is `(-1)` to the number of bits that r and j share. The left side uses row 1 (+, -, +, -, +, -, +, -) and the right side row 2 (+, +, -, -, +, +, -, -). The rows are orthogonal, so the two sides are uncorrelated.
   - **Plate** uses this network too, with its own lengths and diffusion.
   - *Why one network:* decay and damping are exact targets in it, whatever the lengths, so every mode is set by the same few numbers and tested once. Spring's sound comes from dispersion, which the network does not make, so Spring has its own structure ([rule 17](#spring)).
6. **Input diffusion** is four Schroeder all-passes per side, in series, at gain `0.7 × diffusion`.
   - *Why:* they turn a sharp attack into a dense cloud before it reaches the network, so a drum does not come back as strong repeating clicks (Dattorro 1997, Part 1, section 1.3.1).
   - 0 is no diffusion. Gains near 1 buzz, and the best diffusion is nearer 0.5 than 1 (Dattorro), so 0.7 is the top. JOS calls 0.7 a typical gain.
   - Their lengths are in the mode table ([rule 9](#the-modes)), rounded to prime numbers of samples. The right side's are 7% longer.
7. **Line lengths follow one rule.**
   - Line i of 8 has length `L_min × (L_max / L_min)^(i / 7)`, scaled by `0.25 + 0.75 × size`, then rounded to the nearest prime number of samples. Equal results move to the next prime.
   - Distinct primes are mutually prime. That puts off the first repeat of the pattern as long as possible ([JOS, choice of delay lengths](#sources)).
   - Each mode gives `L_min` and `L_max` at full size ([rule 9](#the-modes)).
   - *About density:* JOS gives a mode-density guide, a total delay of at least `0.15 × T60 × f_s` samples. The network meets it at the default Hall decay: Hall's eight lines at 70% size total about 0.46 s, and 2.8 s needs 0.42 s. Long decays rely on modulation to break up the ringing, as Dattorro finds it does ([rule 12](#decay-damping-and-modulation)). He also notes that the guide is not a hard rule.
8. **Early reflections** are a tapped delay line read after the pre-delay (JOS, early reflections).
   - The taps come from a fixed seed. Their times are spread over the mode's span, scaled by `0.25 + 0.75 × size`. Their levels fall as `1 / (1 + t / 20 ms)`, with seeded signs.
   - **The taps are stratified:** the span is cut into n equal slots, and each tap lies at a seeded place inside its own slot. So taps never clump, and they cover the span.
   - The right side's taps come from another seed, the left's plus a fixed offset (rule 19), so the sides differ.
   - The early part's level in the wet signal is 0.5.
   - Room has 8 taps over 2 to 35 ms, and Hall and Shimmer have 12 taps over 8 to 80 ms.
   - Plate and Cloud have none. *Why:* a plate gives dense echoes at once, with no separate reflections (Dattorro 1997, Part 1, section 1.2), and a cloud is meant to blur them.

### The modes

9. **Each mode is a set of numbers, not a set of knob values.**

   | Mode | Lines, `L_min` to `L_max` at full size | Input all-pass lengths | Early reflections | Modulation rates and depth | All-passes in the lines |
   |---|---|---|---|---|---|
   | Room | 9 to 31 ms | 1.3, 2.1, 3.3, 5.3 ms | 8 taps, 2 to 35 ms | 0.3 to 1.3 Hz, 0.5 ms | None |
   | Hall | 40 to 120 ms | 1.3, 2.1, 3.3, 5.3 ms | 12 taps, 8 to 80 ms | 0.3 to 1.3 Hz, 0.5 ms | None |
   | Plate | 7 to 48 ms | 1.7, 2.9, 4.7, 7.1 ms | None | 0.3 to 1.3 Hz, 0.5 ms | None |
   | Cloud | 60 to 180 ms | 5, 8, 13, 21 ms | None | 0.1 to 0.5 Hz, 1 ms | One per line, 3 to 11 ms |
   | Shimmer | as Hall | as Hall | as Hall | as Hall | None |

   These numbers are the spec's own. They come from the rules above and from listening, not from any product or paper.
10. **Cloud differs from Hall at any Decay**, not only by its longer lines:
    - **All-passes in the lines.** Each of Cloud's eight lines has one Schroeder all-pass inside the loop, after the line's read. The late output takes the line's read before this all-pass, so its bound (rule 16) holds: an all-pass keeps the level but can double a peak. Their lengths run from 3 to 11 ms in the same geometric steps as the lines, scaled by size and rounded to primes that differ from every other length. Their gain is `0.5 × diffusion`. They keep every frequency's level, so the network keeps its energy, and each pass smears the tail once more, so it thickens into a wash with no audible repeat. *Why:* diffusers inside the recirculating part of a reverberator remove the pattern of the recirculation (Dattorro 1997, Part 1, section 1.3.2). The absorption of rule 11 is set for the line's length plus its all-pass's length. From a decay of 1 s, Cloud's decay at 250 Hz is within about 5%. At full Diffusion, Cloud's input all-passes ring for about 0.4 s by themselves, so a shorter decay rings longer than set: about half again at 0.3 s and about double at 0.2 s.
    - **Slower, deeper modulation**, by the mode table: the tail drifts rather than shimmers.
    - **Longer input diffusion:** its four input all-passes are about four times Hall's, so an attack enters as a soft swell.

### Decay, damping, and modulation

11. **Decay and damping set each line's absorption filter.**
    - **The gain:** for a line of M samples at sample rate f_s, the filter's gain at low frequencies is `g′ = 10^(-3 M′ / (f_s × decay))`, where M′ is M plus the low-pass's delay at 0 Hz, `√2 / (2 tan(π f_c / f_s))` samples for this filter (none at damping 0). So every line, and every path through the network, falls 60 dB in the decay time.
    - **The damping target:** at 5 kHz the decay is `T60_high = decay × (1 - 0.9 × damping)`. So high sounds fade up to ten times faster. The filter's gain at 5 kHz, relative to g′, is `ρ = 10^(-3 M / f_s × (1 / T60_high - 1 / decay))`.
    - **The filter** is g′ times a 12 dB/octave Butterworth low-pass (a Multimode Filter, Q 1/√2). Its cutoff f_c is set so its gain at 5 kHz is exactly ρ. For the Multimode Filter's bilinear form, `|H(f)|² = 1 / (1 + (tan(π f / f_s) / tan(π f_c / f_s))⁴)`, so `tan(π f_c / f_s) = tan(π × 5 kHz / f_s) / (1 / ρ² - 1)^(1/4)`.
    - **At damping 0,** ρ is 1 and the low-pass is left out, so the filter is exactly g′.
    - **Damping leaving 0 is continuous.** As ρ nears 1, the cutoff rises without bound and the low-pass nears a plain pass. The Multimode Filter's integrator gain, `tan(π f_c / f_s)`, is held at 10⁴ or below. The term `1 / ρ² - 1` is worked out in 64-bit floating point as `exp_m1(6 ln(10) × M / f_s × (1 / T60_high - 1 / decay))`, so it keeps its precision when ρ is near 1.
    - **f_c is held at 1 kHz or above.** Where a shorter 5 kHz decay would need a lower cutoff, damping goes no further, and the 5 kHz decay is longer than the target. This happens only for long lines at short decays: at 70% size and damping 100%, Room reaches the target from a decay of 0.46 s, Plate from 0.70 s, Hall from 1.8 s, and Cloud from 2.7 s.
    - **What it gives:** the low-pass's gain is at most 1 at every frequency, so the filter's gain is at most g′ < 1. At 250 Hz, two octaves below the lowest cutoff, it loses less than 0.02 dB. Checked over every mode, size from 0 to 100%, decay from 0.1 to 60 s, damping from 0 to 100%, and rates from 44.1 to 192 kHz, counting each pass as the line's length plus the filter's delay at that frequency, and Cloud's in-line all-pass as its length: the decay at 250 Hz is within 0.1% of `decay`, and where f_c is not held, the 5 kHz decay is within 3% of its target.
    - *Why second order:* a first-order filter is too gentle. At Hall's defaults and damping 100%, the 5 kHz target needs about 18 dB more loss per pass than 250 Hz, and the best one-pole, one-zero filter that reaches it also cuts 250 Hz, which shortens the low decay by 22%. A second-order low-pass reaches the same target and leaves 250 Hz alone.
    - *Why 5 kHz and not half the sample rate:* a target at half the sample rate would make the same patch sound different at 44.1 and 96 kHz.
    - There is no tonal correction filter. *Why:* the darkening of the tail is what damping is for.
12. **Modulation moves each line's read point with a slow sine.** The rates are spread evenly over the mode's range (rule 9), with fixed phases spread round the cycle, and the depth is `modulation` times the mode's depth, at its peak. Reads use the Catmull-Rom read of [delay](delay.md).
    - Line i, shortest first, runs at `r_min + (r_max - r_min) × i / 7` and starts at `i / 8` of a cycle.
    - On a mode change the depth glides with the lengths (rule 14). Each line's rate changes at once and its phase runs on, so the read never jumps.
    - *Why:* a slow pitch change of a fraction of a millisecond breaks up the ringing of a fixed network (Dattorro 1997, Part 1, section 1.3.7). There it is on the order of 1 Hz, with a peak of about 8 samples at about 29.8 kHz. The sines are fixed, so the output is bit-identical (hard rule 3).

### Changes while it plays

13. **Size glides.** The line lengths, Cloud's in-line all-pass lengths, Spring's round trips, and the reflection times follow `size` through two one-pole smoothers in series, each with a 140 ms time constant: a critically damped glide that settles within 1% in about 0.93 s. The pitch bends a little while they move, smoothly, from no bend at the start of the move.
    - *Why two in series:* one one-pole moves fastest on its first frame, so its bend starts as a step, which a sine shows as a kink in its slope. Two in series start from rest, and the fastest step is `ΔL / (e × 0.14 s × f_s)` samples a sample, a third of the way in.
    - The smoother moves the length itself, read between samples. The rounding to a prime applies to the target only, never to each frame, so a gliding length passes smoothly through the numbers between primes.
    - A length snaps to its target once it is within 10⁻⁶ samples. The absorption filters are worked out again only while a value they use moves, from the gliding length without its modulation, so a settled network spends nothing on them.
    - The input all-passes do not follow size: their lengths are the mode's character (rule 9). They glide between modes (rule 14).
    - `size` itself is not smoothed, so `param_glide` reports no glide for it, as for the Delay's Time.
    - *Why:* a jump would click, and a short bend is the expected sound of a turned size knob.
14. **A mode change among the network's modes glides too.**
    - The line lengths, the input all-pass lengths, the filters, and the modulation depth move to the new mode's values through the same glide as size (rule 13).
    - **The parts that come and go are stages:** the early reflections, Cloud's in-line all-passes, and Shimmer's path (rule 18). Each runs on a share s that moves from 0 to 1, or back, with a raised cosine over 50 ms.
    - **The blend law is the Delay's** ([delay, rule 28](delay-effect.md#mode-changes-seeds-and-state)): a stage takes √s on its input and √s on its output, so a linear stage passes s in all. Cloud's in-line all-pass A then acts as `(1 - s) + s × A`, whose gain is at most 1, so rule 16's bound holds through the blend. The early reflections are reads of the pre-delay line with no memory of their own, so the old and new taps blend as `(1 - s) × old + s × new`.
    - **Shimmer's path** takes √s on its input, after g_s, and √s on its output, so it fades in as it comes and fades out as it goes. Its high-pass and its shifters run only while its share is above 0. They are reset once the share reaches 0 after the fade out, not when the change starts, because the shifters still hold up to 60 ms of the tail, which the fade plays out. Between Hall and Shimmer nothing else changes: the lengths, taps, and filters are the same.
    - **A stage that comes in is reset first.** A change back during a blend runs the same blend back from where it is, with no step and no reset. A change to a third mode keeps the stage with the larger share, as the Delay does. A stage is reset again only once its share has reached 0.
    - So the tail plays on through the change.
    - **The structure is a stage too:** the network or Spring. Changing to or from Spring blends the two by the same law over 50 ms. The new structure starts at once, empty, so there is no gap in the sound, and both run only during the blend. The structure that leaves stops when its share reaches 0, and it is cleared when it comes in again. *Why:* running both structures all the time would double the cost.

### Safety

15. **A soft limit sits on every write into a line,** the Delay's limit ([delay, rule 15](delay-effect.md#feedback-and-safety)): exactly linear up to 1 (0 dBFS), bending smoothly toward 2 above it, never passing it. So no line holds a sample larger than 2.
    - *Why:* with a long decay and a sustained input, the network stores the input's energy over the whole decay, and its level grows by tens of dB. At 60 s and full-scale noise it would pass the output's range many times over. The limit holds it.
    - *When it bends:* the lines are fed at 1/32 (rule 5). In a simulation of the network at 70% size with full-scale noise held at the input, no line passes 0.37 at the default 2.8 s decay in Room, Hall, Plate, or Cloud. At 20 s, Hall's and Cloud's lines stay below 0.5, and Room's and Plate's reach 0.95, just below the knee. So the bend touches only a decay longer than that, fed loud for a long time.
16. **The network cannot grow, and its output is bounded.**
    - The matrix is orthogonal, so it keeps energy. Every absorption filter's gain is at most g′ < 1 at every frequency, the all-passes keep the level, and the limit only makes a value smaller. So the tail always falls once the input stops.
    - In Shimmer the path adds gain, so this argument does not hold. Rule 18's simulation and the Shimmer decay test give its fall, and the soft limit its bound.
    - A non-finite sample is written as 0, and products below 10⁻²⁰ flush to 0 ([delay, rule 9](delay.md#rules)). Each line's absorption filter is reset when its input is 0 and its outputs are below 10⁻²⁰, since its state would otherwise shrink into subnormals and stay there. Shimmer's path flushes its values below 10⁻²⁰ too: what enters it and what it returns. Its high-pass is reset when its input is 0 and its output is below 10⁻²⁰. Once a side's path input has been 0 for twice the shifters' window, 120 ms, that side's shifters are cleared, since their low-passes would otherwise ring on in subnormals. So once a side's path has been silent for 120 ms, it holds no subnormal.
    - **The input is guarded** before it is written into the pre-delay: a non-finite sample becomes 0, and a finite one is held within ±10¹⁵, the guard every filter's input has ([dsp algorithms](dsp-algorithms.md)). The wet sum and `out` are held within the range of a finite `f32`, so a huge input never turns into infinity on the way out. A normal signal never reaches either bound, so neither is clipping.
    - **The bound:** a line holds at most 2 (rule 15), and a 4-point read rises above its points by at most 1.25 times. The late part sums eight reads at 16/√8, so `|late| ≤ 2 × 1.25 × 8 × 16 / √8 ≈ 113.1`. This is the worst case, a network filled to the limit; at the default settings the late part is within about 4 dB of the input's level. The early part is a sum of taps of the input, each at most 1 in level, read between samples while size moves, so `|early| ≤ 0.5 × 1.25 × n × max|in|` for n taps. For full-scale input, the largest wet value is:

      | Mode | Largest wet |
      |---|---|
      | Room | 113.1 + 5.0 = 118.1 |
      | Hall, Shimmer | 113.1 + 7.5 = 120.6 |
      | Plate, Cloud | 113.1 |
      | Spring | 59.2 (rule 17) |

      During a blend between the network and Spring (rule 14), the two take `√(1 - s)` and `√s` of the wet signal, which sum to at most `√(113.1² + 59.2²) ≈ 127.7`, plus the early part of the mode that has one: at most 127.7 + 7.5 = 135.2.

      And `|out| ≤ G × (max|in| × cos(θ) + wet × sin(θ))`, where G is `output` as a gain.

### Spring

17. **Spring is the parametric structure of Välimäki, Parker, and Abel, as Parker (2011, section 2) describes it.** It has two feedback loops per side.
    - **The low loop** makes the main chirps.
      - It has a cascade of M stretched first-order all-passes `A(z^k) = (a + z⁻ᵏ) / (1 + a z⁻ᵏ)` and a round-trip delay, in that order, as Parker's Figure 2 draws them. The sum of the input and the feedback enters the cascade, the cascade's output is written into the delay, and the delay's output, damped and times the gain, is the feedback.
      - The group delay of the cascade is `D(ω) = k M (1 - a²) / (1 + 2a cos(ωk) + a²)` (Parker 2011, eq. 4). With a above 0, its first peak is at `ω = π / k`, so `k = round(f_s / (2 f_C))` puts it near f_C.
      - The loop's output is the cascade's output, the value written into the delay, as in Figure 2. So the first thing a click gives is a chirp, and every echo after it is one more chirp. The output passes an 8th-order Butterworth low-pass at f_C (four 12 dB/octave Multimode Filter sections) to remove what lies above f_C, as the model's low-pass after the loop does.
    - **The feedback is subtracted** in both loops, as the minus sign at the sum in Parker's Figures 2 and 3 shows. *Why:* a loop's gain at 0 Hz is then `1 / (1 + g)`, about -6 dB at the longest decay, and its echoes alternate in sign. Added, it would be `1 / (1 - g)`, from about +40 dB to +54 dB at a 60 s decay, by size and loop, and Spring has no DC blocker. The size of g, which sets the decay and the bound, is the same either way.
    - **The high loop** makes the faint wide-band chirps. It has the same order as the low loop (Parker's Figure 3), with no low-pass after it. Its all-passes have a below 0, so its longest delay is at the lowest frequencies, as Parker (section 3.3) describes. It is mixed in at -20 dB.
    - **The spec's numbers:**
      - f_C is 4.5 kHz. Real springs rarely go above 5 kHz (Parker, section 3.2).
      - The stretch k must be whole, so f_C lands near 4.5 kHz, within 10% at every rate:

        | f_s | 44.1 kHz | 48 kHz | 88.2 kHz | 96 kHz | 192 kHz |
        |---|---|---|---|---|---|
        | k | 5 | 5 | 10 | 11 | 21 |
        | f_C | 4.41 kHz | 4.80 kHz | 4.41 kHz | 4.36 kHz | 4.57 kHz |

      - The low loop has a = 0.6 and M = 80. At 48 kHz its group delay runs from about 2 ms at DC to about 33 ms at f_C. That is the chirp. k grows with f_s, so the chirp's length in seconds stays about the same at every rate.
      - The high loop has a = -0.6, M = 40, and a stretch of `k_h = round(f_s / 48 kHz)`: 1 at 44.1 and 48 kHz, 2 at 88.2 and 96 kHz, and 4 at 192 kHz. Its delay curve over 0 to 24 kHz, in seconds, is then the same at 96 and 192 kHz as at 48 kHz, and the same at 88.2 kHz as at 44.1 kHz: about 3.3 ms at DC, falling toward high frequencies. The stretch repeats the curve above 24 kHz, out of hearing. *Why:* a patch sounds the same at every sample rate.
    - **Size** sets the low loop's round trip, from 20 to 80 ms. The high loop's round trip is 0.71 times the low loop's, so their echoes do not fall into one rhythm. The right side's round trips are 7% longer. A change of Size glides, as the network's lengths do (rule 13), so the spacing of the echoes moves smoothly and the tail bends a little in pitch.
    - **Decay** sets each loop's gain to `10^(-3 × T_loop / decay)`, so its echoes fall 60 dB in the decay time. Here T_loop is the loop's round trip plus its cascade's delay at DC.
    - **Damping** sets a 12 dB/octave low-pass (Multimode Filter, Q 1/√2) inside each loop, at `8 kHz × 0.25^damping`: from 8 kHz at 0 to 2 kHz at 100%.
    - **Modulation** moves each loop's round trip by `modulation × 0.5 ms × r(t)`, where r(t) is the random part of the Delay's wow ([delay, rule 20](delay-effect.md#tape)) with a new value every 0.5 s: seeded values joined by a raised cosine, with no sine. Each loop and side has its own seed. The model drifts its delays the same way.
    - **Each loop is fed at 1/16, and its write, the cascade's output, has the soft limit of rule 15,** for the same reason as the network's small input gain (rule 5). The wet signal is 16 times the low loop's write through its low-pass, plus 16 times the high loop's write at -20 dB. A write holds at most 2 (rule 15), and the low-pass's impulse response sums to at most 1.75 in size at every rate, so `|wet| ≤ 16 × 2 × (1.75 + 0.1) = 59.2`.
    - **Diffusion** is hidden.
    - **What it gives:**
      - At 250 Hz, the decay is within 10% of `decay` at 1, 2.8, and 20 s at sizes 0, 70, and 100%, and at 0.5 s at sizes 0 and 70%. At 0.5 s and full size only six echoes of the low loop fall 35 dB, and the decay reads about 11% long.
      - Near f_C the decay is not held. T_loop counts the cascade's delay at DC, about 2 ms at 48 kHz, but near f_C the cascade delays each pass by up to about 33 ms, so a loop makes fewer passes in the decay. In the octave at 4 kHz with damping 0, a 0.5 s decay reads up to 1.7 times as long at size 0, where the round trip is shortest, and 1.25 times at full size. At long decays it reads shorter than set instead: the damping low-pass, at 8 kHz even at damping 0, takes about 0.4 dB a pass near f_C, and that loss outweighs the longer passes. At a 60 s decay, the sound near f_C dies in about 6 to 13 s.
    - *Why this structure:* a spring's sound comes from dispersion, where low and high frequencies cross the spring at different speeds and each echo bends into a chirp. Long all-pass chains make that, and a network of plain delays does not.

### Shimmer

18. **Shimmer is the Hall network plus a pitch-shifted feedback path.**
    - **The path, per side:** the side's late output, times the path gain g_s, passes a 6 dB/octave high-pass at 150 Hz, the low-pass and the pitch shifter of the Delay ([delay, rules 24 and 25](delay-effect.md#shimmer-b3)), and is added to that side's input to the network.
    - **Where it enters:** where the dry input does, at the same scale: after the side's diffusers, times the input's 1/32 (rule 5). So g_s sets the loop's gain against the network's gain from its input to its late output, which the gain law below assumes. The path does not pass the diffusers or the DC blocker: its own high-pass already takes out the lowest sounds.
    - **The shifters run together.** All three intervals' shifters run while the path does, each on its own low-passed copy, so the one an interval change brings in already holds a full window of the tail. The path plays a weighted sum of the three outputs. On an interval change, the weights fade from where they are to all on the new interval, over 30 ms with a raised cosine, and they sum to 1 at every frame. A change back, or a third interval, during a fade starts a new fade from the weights at that frame, so no weight ever steps. *Why shares that sum to 1:* the outputs are at different pitches, so they do not correlate and the path dips up to 3 dB halfway, and up to about 5 dB when a third interval comes during a fade; shares that sum to 1 never raise the loop's gain. *Why three weights:* the Delay drops the smaller share at once when a third interval comes during a fade ([delay, rule 23](delay-effect.md#shimmer-b3)). In the Reverb the path at Shimmer 100% loops for seconds, so a step there is heard many times; a cable that sweeps Interval from Octave up to Octave down passes Fifth up in a few frames, and would step every time.
    - **The interval** is the Delay's: octave up, fifth up, or octave down, with ratios exactly 2, 3/2, and 1/2. The low-pass, an 8th-order Butterworth at `0.45 × f_s / ratio`, is left out for octave down.
    - **The gain law:** `g_s = 0.25 × shimmer × √(6 ln(10) × M_total / (decay × f_s))`, at most 0.5, where M_total is the total length of the eight lines in samples. It is worked out from the gliding lengths, without their modulation, and the smoothed decay and shimmer, so it moves smoothly with them.
    - *Why that law:* the network holds energy over its decay, so its power gain from an input to an output grows with the decay, about as `decay × f_s / (6 ln(10) × M_total)`, the share of its energy that one sample reads out. The square root cancels that growth, so the path puts back about the same share of the tail at every decay. At short decays the network's first pass weighs more than this estimate says, and the cap at 0.5 keeps the path from taking over.
    - *Why the high-pass:* a shift leaves the lowest sounds close to where they were, and the network's gain near 0 Hz is large, so without it they build up on every round. In a simulation with g_s at 0.63 and no high-pass, the tail grew by about 18 dB a second.
    - *What it gives:* in a simulation of this network at 70% size, damping 0, with a two-head shifter at each interval (octave up, fifth up, and octave down) and shimmer at 100%, over Room, Hall, Plate, and Cloud lengths at decays of 0.3, 1, 3, 10, 30, and 60 s, every tail fell 60 dB, within 1.01 to 2.09 times the decay. The longest, 2.09, is Cloud's lengths at 0.3 s, octave up. From 1 s up, every tail fell within 1.56 times the decay. Octave down, which moves energy toward the high-pass, fell within 1.97 times the decay at 0.3 s and within 1.18 times from 1 s up. At the knob's shortest decays the tail lasts longer than that: at 0.1 s it falls 60 dB in about 0.2 to 0.5 s. The loop's shortest pass, the lines plus the shifters' 30 ms mean delay, sets a floor that grows with Size, from about 0.2 s at 0% to 0.5 s at 100%, whatever the decay. So a Shimmer tail falls 60 dB within 2.5 times the decay or 0.6 s, whichever is longer, below 1 s, and within twice the decay from 1 s up.
    - The path is written into the lines through the soft limit of rule 15, so the bound of rule 16 holds.
    - *Why:* an upward shift fed back climbs and glows. Unchecked, it would build without end, because a long decay gives the network a large gain over time.

### Seeds and state

19. **Every random choice has a fixed internal seed, and the right side's seed is offset from the left's.** There is no Seed parameter.
20. **`reset` clears every line and filter and snaps every smoother.** `param_glide` gives each smoothed parameter its time, and `copy_state_from` takes over every running state.
21. **Block-size invariant.** Every smoother and modulator steps once per frame (hard rule 2).
22. **Memory is allocated at `new`:**
    - every line sized for its longest length (Cloud's, at full size, plus its all-pass and the modulation depth);
    - the pre-delay of 250 ms and the longest early-reflection line;
    - Spring's chains and the pitch shifter.

    The total is under 2 MB at 192 kHz. The build pull request states the exact figure.

## Panel

- **The order:** header; the ports, `in` on the left and `out` on the right; the Taps face, 7 units high; Mode at the left and Interval (Shimmer) at the right of one row under it, each with its caption, as the Delay's Mode is ([module faces, The band](module-faces.md#the-band)); then two rows of knobs.
- **The Space row:** Size, Decay, Pre-delay, Diffusion (all but Spring).
- **The Sound row:** Damping, Mod (Modulation), Shimmer (Shimmer), Mix, Output.
- **Rows close up.** A hidden control's row closes up and is centred again (ADR-0030). Each row holds at least one control in every mode (Size, Decay, and Pre-delay; Damping, Mod, Mix, and Output), so no row ever empties. The tile is 20 units wide and 16 high, five knob places of 4 units, the same in every mode, so a mode change never resizes the tile or moves the face (module designer, 2026-12-20).
- **Why two rows of four.** The knobs fall into what shapes the space and what shapes the sound, so a player finds a knob by its group. Brylie's call, 2026-12-18 (overhaul entry 6).

### The Taps face for the Reverb

- **The axis:** a fixed logarithmic time axis from 1 ms to 60 s, the Reverb's longest decay, so the picture never rescales as Decay turns.
- **Draws:** the pre-delay as a gap. Then, in Room, Hall, and Shimmer, the early reflections as stems after the gap, at the times and levels the audio uses, Size scaling their times. Heights are in dB, 0 at the top to -60 dB at the axis, for the stems and the tail alike, so one height is one level (module designer, 2026-12-20). A "−60 dB" label, small and in `text_dim`, stands just above the axis at the plot's left: the one sign that these heights are in dB while the Delay's are linear. Where a tap stands under it, the label is left out, so no stem cuts its words. Then the late part as a tail that falls from the end of the gap to -60 dB a decay later, its height in dB from full level at the top to -60 dB at the axis. The stems are in the audio role's colour, each with a dot on its top. Plate, Cloud, and Spring have no early reflections, so they draw the gap and the tail alone.
- **A crowd of reflections stays stems.** Reflections closer than `faces.taps.stem_gap` are thin stems, `faces.taps.crowd_width` wide, with no dot. Where two would touch, only the louder is drawn. A delay's crowd is many repeats of one sound and merges into one falling line. A reverb's crowd is a dozen separate echoes and stays as thin stems. So the Reverb draws no dashed line but the modulated tail.
- **The names.** "Pre-delay", "Early reflections", and "Tail" stand small at the plot's top, each over its part. "Damping" stands under the grey end of the tail, lifted a little off a thin line as long as the grey end, so the line does not cross its letters (`faces.taps.name_lift`). A name shows only where it is clear of every stem, the tail, and the handles. The face's hover text names all four at every setting, and the spoken line has their values.
- **Damping dims the tail.** The tail is in the audio role's colour for the share of it that `1 - damping` gives, then turns to the face dim over a short smooth fade, 15% of its length in many short pieces, and stays dim to its end, as Damping makes the high frequencies die first. So Damping 40% dims the last 40% of the line, and 100% dims all of it. Shares are measured along the line as drawn and not in time, since the time axis is a log scale. At damping 0 it is bright to its end. The tail is part of the still picture, built again only when a parameter changes.
- **Handles:** one at the tail's end, the -60 dB point, which moves along x (twin: Decay), and one at the end of the gap (twin: Pre-delay), centred on the tail's first point: the tail's full level stands one handle radius under the plot's top, where a handle at full level does (module designer, 2026-12-21). Their keys are the twins'. The Decay handle stands at the pre-delay plus the decay, where the tail ends, so it sits a little to the right of the decay alone.
- **Modulation is a dashed tail.** While an assignment moves Decay or Pre-delay, the tail at the values the engine plays is drawn dashed over the solid one in the assignment colour, as on the Dynamics' curve, and the face has no band ([module faces, The taps face](module-faces.md#the-taps-face)). With nothing modulated there is no dashed tail.
- **The running edge.** While sound comes in, a white dot runs down the tail at the decay's pace: from the start of the tail to its end in one decay. A run starts when either side's input passes -60 dB, and at its end starts again only if sound came in during it, so the edge finishes its pass after the input stops, then rests. The module reports where the edge is as the `edge` display value, from 0 at rest to 1 at the tail's end, and the overlay draws the dot each frame. Nothing is built again for it: one dot, no picture. At rest the face asks for no frames.
- **Spoken line:** "Reverb, Hall. Decay 2.8 s, pre-delay 20.0 ms, size 70%. Damping 40%: high sounds fade sooner. Left side shown." Times are said in the one format for seconds, as the Delay's readout says them: two decimals below 1 ms, one decimal from 1 to 100 ms, whole milliseconds to 1 s, and one decimal from 1 s ([module faces, The taps face](module-faces.md#the-taps-face); [delay, Panel](delay-effect.md#panel)). Size is a whole percent. In Shimmer it adds the interval after the mode, as the Delay's line does, then the amount: "Reverb, Shimmer, octave up. Shimmer 30%. Decay 2.8 s, pre-delay 20.0 ms, size 70%. Damping 40%: high sounds fade sooner. Left side shown." The damping is said in words because the tail's colour alone must not carry it. The face shows the left side's reflections, since the right side's differ, and says so. It is read on focus and on change.
- **Reduced motion:** the edge does not run. While sound comes in, the first tenth of the drawn tail is lit in `faces.now` white, as one solid segment over the line, as wide as it, on and off at most every 250 ms, as a light holds (module designer, 2026-12-20).
- **Tokens:** the audio role colour, the existing face dim (`text_dim`, which the faded stems use too, 6.21:1 on the well), the face's `now` white for the edge, and orange handles. The size `faces.taps.crowd_width` is a thin stem's.

## Acceptance criteria

- [x] Registers as `core.fx.reverb` in `ALL`, passes `panels_follow_the_spec`, `parameters_in_hz_and_seconds_are_logarithmic` (with `pre_delay` on the time mapping), and the named-choice test, and builds for `wasm32-unknown-unknown`. (test)
- [x] Pre-delay at the bottom of its travel: in Room at Mix 100% with a 220 Hz tone at 0.5, a pre-delay of 20 ms, then 0 at 1 s, then 20 ms at 2 s, bends the output by less than 0.03 (largest second difference) at block sizes 1, 77, and 512; an LFO assignment that crosses the bottom from a base of 5 ms stays under the same bound, scaled to its level (`the_predelay_reaches_0_without_a_click`, `an_assignment_across_the_bottom_of_the_predelay_does_not_click`). While the pre-delay rises from 0 to 250 ms, its read point moves forward at least half a sample per frame at block sizes 1, 77, and 512, and a reset while it moves lands it on the new time at once (`the_predelay_read_point_never_stands_still`, `a_reset_lands_the_predelay_at_once`).
- [x] The matrix is orthogonal: `QᵀQ = I` within 1e-6. The two output rows are orthogonal. (unit test)
- [x] Decay: for Room, Hall, Plate, and Cloud at decays of 0.5, 2.8, and 20 s, with modulation 0, and Cloud also at diffusion 100% and size 70%, whose in-line all-passes lengthen each pass, the impulse response's energy decay, measured in the octave band at 250 Hz, falls 60 dB in the decay time within 10%. Hall at 2.8 s with modulation 25% does too, so the moving lengths do not change the decay. Cloud from 1 s up is pinned at 1 s, size 100%, and 44.1 kHz, at diffusion 70% and 100%, within 5%. (unit test)
- [x] Cloud's short decays: at 0.5 s, diffusion 100%, and size 100%, at 44.1 and 48 kHz, the decay measured as above is at most 20% longer than set and at most 10% shorter, on both sides. At 0.3 s and diffusion 100%, at 44.1 and 48 kHz, it is at most 1.8 times the decay (rule 10). (unit test)
- [x] Damping: at damping 100%, size 70%, decay 2.8 s, and modulation 0, in Room, Hall, Plate, and Cloud, measured from a tone burst at the band's centre, in a third-octave band, because an impulse also rings the slower frequencies beside the band, which outlast it: the decay at 5 kHz is a tenth of the decay at 250 Hz within 15%, and the decay at 250 Hz is within 10% of 2.8 s. (unit test)
- [x] Absorption: over the grid of rule 11, the filter's gain is below 1 at every frequency, its 250 Hz decay is within 1% of `decay`, its 5 kHz decay within 5% of the target where f_c is not held, and f_c is never below 1 kHz. (unit test)
- [x] Headroom: full-scale stereo noise at size 70% and decay 2.8 s, in every mode, Shimmer at its default 30%: no line or spring loop holds a sample above 0.5, half the knee, so the limit never bends. (unit test)
- [x] Bounded: full-scale stereo noise for 20 s at decay 60 s and output +12 dB, every mode, Shimmer at Shimmer 100%: every output sample is finite and within rule 16's bound for its mode, and no line holds a sample larger than 2. The same with `size` swept by a 0.5 Hz sine from 0 to 100% throughout. After 20 s the network holds 99% of the energy of its steady level, so a longer input stores no more. After the input stops, the tail falls 60 dB within the decay plus 10%, and in Shimmer within twice the decay, by the slope of a straight line fitted to its level in dB, one second at a time, over the 10 s from 1 s after the stop. In every mode the RMS of the last of those seconds is at least 5 dB below the RMS of the second after the stop, the fall twice the decay gives in 10 s. (unit test)
- [x] Shimmer decay: damping 0 and shimmer 100%, at each interval, at 70% size and decays of 0.3, 1, 3, and 10 s, and at 0.1 s at sizes 0, 70, and 100%: the tail after an impulse falls 60 dB within 2.5 times the decay or 0.6 s, whichever is longer, below 1 s, and within twice the decay from 1 s up (rule 18). (unit test)
- [x] Shimmer's interval fade: at Shimmer 100%, a change, a change back 10 ms later, a third interval 10 or 20 ms later, and Interval swept from 0 to 2 in 20 ms each stay below the mode changes' click ceiling above 8 kHz (rule 18). (unit test)
- [x] Shimmer's path after silence holds no subnormal: its high-pass and what it returns are exactly 0, and its shifters hold nothing (rule 16). (unit test)
- [x] Shimmer's path is cleared only after its fade out, and comes back empty; a copy taken mid-fade plays on bit for bit (rule 14). (unit test)
- [x] Mono input at mix 1 gives a stereo output whose two sides correlate below 0.5. (unit test)
- [x] DC: a DC offset held at the input of Hall at decay 60 s does not build up in the network: the late part's DC stays below 0.001 (rule 5). (unit test)
- [x] Extreme input: NaN, infinity, and huge finite input in every mode give finite output, and the module recovers once the input is normal again, with no exception for finiteness (rule 16). (test)
- [x] Memory: the bytes allocated at `new` at 192 kHz stay under 2,000,000 (rule 22). (unit test)
- [x] Equal-power mix, as for the Delay. (unit test)
- [x] Line lengths are distinct primes at 44.1, 48, 96, and 192 kHz, at size 0 and 100%. (unit test)
- [x] One reference render per mode, identical at block sizes 1, 77, and 512. (test)
- [x] `tests/no_alloc.rs`: every mode, while the mode, size, decay, and every knob change, allocates nothing. (test)
- [x] `param_glide`, `copy_state_from`, and the normals tests pass for the module. (test)
- [x] The face draws Hall's twelve reflections and the tail, Plate, Cloud, and Spring the tail alone, Size scales the reflections, Damping dims the tail, the stems stand in dB, and the line says the damping and "Left side shown." (unit test)
- [x] The edge runs at the decay's pace while sound comes in and rests after a pass with none; it hears input above -60 dB; the overlay draws it as one dot on the tail, and nothing while it rests. (unit test)
- [x] Spring: at 44.1, 48, and 96 kHz, a click gives chirps whose peak group delay falls at f_C within 10% of 4.5 kHz, and repeat every T_loop, the round trip plus the cascade's delay at 0 Hz (rule 17). Successive echoes alternate in sign. (unit test)
- [x] Spring's DC: a DC offset held at the input of Spring at decay 60 s does not build up: the output's DC stays below the input's (rule 17). (unit test)
- [x] Spring's decay: at decays of 1, 2.8, and 20 s at sizes 0, 70, and 100%, and 0.5 s at sizes 0 and 70%, with modulation 0, the impulse response's energy in the octave at 250 Hz falls 60 dB in the decay within 10% (rule 17). (unit test)
- [x] A help page in `docs/modules/`, a module sheet looked at before review, the catalogue status, and one example patch per build pull request. Cloud's example patch and help page set Decay to 20 s. (checks)

## Out of scope

- **Freeze** is MT-FX-08, #1014.
- **The Taps face** is [#951](https://github.com/brylie/LoomDSP/issues/951).
- **A tonal correction filter** (rule 11).
- **Pre-delay in notes.** It is in seconds only.
- **A Width control.** Both sides always spread fully.
- **Convolution with recorded spaces** is MT-FX-09.

## Sources

1. J. O. Smith III, *Physical Audio Signal Processing*, CCRMA, Stanford University, online book. Sections "Feedback Delay Networks", "FDN Stability", "Householder Feedback Matrix", "Choice of Delay Lengths", "Mode Density Requirement", "Achieving Desired Reverberation Times", "Schroeder Allpass Sections", and "Early Reflections". https://ccrma.stanford.edu/~jos/pasp/
2. J.-M. Jot and A. Chaigne, "Digital Delay Networks for Designing Artificial Reverberators", 90th AES Convention, Paris, Feb. 1991, preprint 3030. Paywalled and not read: its network and absorption filters are used as JOS (source 1) presents them.
3. J. Dattorro, "Effect Design, Part 1: Reverberator and Other Filters", *J. Audio Eng. Soc.*, vol. 45, no. 9, pp. 660-684, Sept. 1997. Sections 1.2 (color), 1.3.1 (input diffusers), 1.3.2 (tank), and 1.3.7 (delay modulation).
4. J. Parker, "Efficient Dispersion Generation Structures for Spring Reverb Emulation", *EURASIP Journal on Advances in Signal Processing*, vol. 2011, article 646134, 2011. Section 2 (the parametric model), eq. 4, and sections 3.2 and 3.3.
5. V. Välimäki, J. Parker, and J. S. Abel, "Parametric Spring Reverberation Effect", *J. Audio Eng. Soc.*, vol. 58, no. 7/8, pp. 547-562, 2010. Paywalled and not read: its model is used as Parker (source 4) describes it.
