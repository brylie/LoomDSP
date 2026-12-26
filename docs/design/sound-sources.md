# Sound Sources Specification

Sources that are not a plain oscillator: a sine that sweeps from one frequency to another, a bank of modes that rings like a body, a tone built from many partials, and the signal of a chaotic system. For players who want a sound with a shape of its own from one module, and for anyone who needs a test signal.

- **Kind:** living specification.
- **Status:** Swept sine and Modal resonator Implemented, 2026-12-13, and Additive oscillator Implemented, 2026-12-14, and its version 2 on 2026-12-25, as agreed with the navigator (M3, [#1005](https://github.com/brylie/LoomDSP/issues/1005)). Chaotic source follows in its own section.
- **Use case and requirements:** UC1, FR-LIB-01, FR-LIB-15 (modal resonator), NFR-SND-03.
- **Background:** [phase and cycles](../learn/phase-and-cycles.md), [pitch at 0.1 per octave](../learn/pitch.md), [block-size invariance](../learn/block-size-invariance.md).
- **Issues:** [#1005](https://github.com/brylie/LoomDSP/issues/1005).
- **Code:** algorithms in `crates/kudelma-dsp/src/sweep.rs`, `crates/kudelma-dsp/src/modal.rs`, and `crates/kudelma-dsp/src/additive.rs`; modules in `crates/kudelma-modules/src/osc/sweep.rs`, `crates/kudelma-modules/src/osc/modal.rs`, and `crates/kudelma-modules/src/osc/additive.rs`.

## Goal

> I want one module that makes a sound with nothing patched, and does something a plain oscillator cannot: rises like a riser, rings like a bar, or never quite repeats.

## Rules for these sources

1. **Each makes a sound with nothing patched** (ADR-0043), except the Modal resonator. Every input reads its declared default, and the module runs from the first frame, as every module enters its first step on the first frame. *Why:* a player adds a source and hears it at once. The Modal resonator is a body that rings only when something excites it: its `in` and `strike` read 0 with no cable, so it is silent until a strike or a sound reaches it (Modal resonator, rule 1).
2. **Algorithms live in `kudelma-dsp`** (ADR-0035), with tests against their theory. The modules add ports, parameter mapping, and guards.
3. **Counted in frames,** never in blocks (hard rule 2).
4. **A bound for any input** (ADR-0037). Each section names its bound. A setting or input that is not a finite number moves nothing.
5. **State is handed over on a swap** (ADR-0022): each module's state is plain data that `copy_state` copies.

## Swept sine (MT-SRC-05)

`core.osc.sweep`, Oscillator. A sine whose frequency moves from Start to End over a set time, for test signals, risers, and effects.

**Theory.** An exponential sweep (A. Farina, "Simultaneous Measurement of Impulse Response and Distortion with a Swept-Sine Technique", 108th AES Convention, 2000) spends the same time on each octave: at position `p` from 0 to 1 through the sweep, its frequency is `f(p) = Start × (End / Start)^p`. A linear sweep (J. O. Smith, *Mathematics of the Discrete Fourier Transform*, 2nd ed., 2007, the linear chirp) spends the same time on each hertz: `f(p) = Start + (End − Start) × p`. The wave is `sin(2π φ)`, where the wave's phase `φ` rises by `f / sample rate` each frame. The module takes `φ` from that sum, frame by frame, not from the closed form Farina gives, so the frequency can change mid-sweep and the wave never jumps.

| Port | Kind | Unpatched | What it does |
|---|---|---|---|
| Trigger (`trigger`) | Gate in | 0 | A rising edge starts the sweep again from Start. |
| Phase (`phase`) | Phase in | Own position | The position in the sweep, 0 to 1. A cable replaces the own position. |
| Out (`out`) | Audio out, −1 to 1 | | The sine. |
| Done (`done`) | Trigger out | | Fires when the sweep reaches End. Not named End, which is the parameter. |
| Pitch (`pitch`) | Pitch out | | The frequency now, at 0.1 per octave, so a filter can follow the sweep. |

| Parameter | Range | Default | Notes |
|---|---|---|---|
| Start (`start`) | 1 Hz to 20 kHz, logarithmic | 20 Hz | The frequency at position 0. |
| End (`end`) | 1 Hz to 20 kHz, logarithmic | 20 kHz | The frequency at position 1. End below Start sweeps down. |
| Time (`time`) | 10 ms to 60 s, logarithmic | 2 s | How long one sweep takes on the own position. |
| Curve (`curve`) | Exponential, Linear | Exponential | Equal time per octave, or per hertz. |
| Loop (`loop`) | Off, On | On | What the own position does at End. |

Rules:

1. **It runs from the first frame.** With nothing patched, the own position starts at 0 on the first frame and rises by `1 / (Time × sample rate)` each frame. *Why:* a source makes a sound with nothing patched (rule 1 above). The trigger reads 0 with no cable, so nothing restarts it.
2. **With Loop on it starts again at Start,** and `done` fires on that frame. The position wraps, carrying what passed 1, so the sweeps keep their length at any sample rate.
3. **The wave never steps.** A loop, a trigger, and a change of any setting change only the frequency, never the wave's phase `φ`, so the output is continuous. *Why:* the jump from End back to Start must not click (navigator, 2026-12-13: no fade, keep the phase continuous). There is no fade at either end: as a test signal the sweep stays exact, and a patch can shape it with an envelope.
4. **With Loop off it sweeps once, then falls silent.** At End, `done` fires, and the sine keeps End's frequency until its phase reaches the next zero crossing (`φ` at a whole or half cycle). The output is then 0 until a trigger. *Why:* stopping mid-cycle would be a step in the wave. With nothing patched, it then sweeps once from load.
5. **A trigger restarts the own position, with Loop on or off.** A rising edge sets the position to 0. After a silence, the wave starts from `φ = 0`, so it starts without a step.
6. **A phase cable replaces the own position,** like a normalled jack. The position is the cable wrapped to 0 to 1, and `done` fires when it wraps: a jump of more than half in either direction, so a phase running backward wraps too, and on the first frame only at position 0. This is the shared wrap rule (`WrapDetector`, [phase and cycles](../learn/phase-and-cycles.md)), so `done` counts the same cycles as every other module that follows a phase. `trigger`, `time`, and `loop` do nothing while the cable is there, and the own position holds. *Why:* a bar phase from the transport gives a sweep a bar long, so timing in beats needs no switch of its own (TR-02, navigator ruling, 2026-12-13).
7. **Bounds.** The frequency is held below half the sample rate (the phase step of `Phasor::step_for`). Start and End stay in their range, and Time in its range, on a modulated value too. A setting that is not a finite number keeps the last good one, and a phase cable that is not a finite number holds the position.
8. **Pitch out** is `log2(f / middle C) × 0.1`, the frequency the wave plays on that frame, also while it is silent (End's).
9. **Face:** the path from Start to End, with a dot where the sweep is now ([the sweep face](module-faces.md#the-sweep-face)). Under it stand a [two-way box](panel-widgets.md#two-way-box) for Curve and a toggle for Loop, then Start, End, and Time.

## Modal resonator (MT-SRC-06)

`core.acoustic.resonant-body`, Oscillator. A bank of tuned modes that rings like a string, a bar, a plate, a drum skin, or a tube when it is struck or fed a sound. It rings on its own from a trigger, so it is a drum voice with one cable.

**Theory.** A body that vibrates rings as a sum of modes: each a sine at its own frequency that dies away at its own rate (J. O. Smith, *Physical Audio Signal Processing*, 2010, modal synthesis). Each mode here is a two-pole resonator, `y[n] = 2r cos θ · y[n−1] − r² · y[n−2] + sin θ · e[n]`, with `θ = 2π f / sample rate` and `r = e^(−σ / sample rate)`. An impulse `e = 1` gives `rⁿ sin((n+1)θ)`: a sine of height 1 that falls by `σ` nepers a second. A body sets the modes' frequencies as ratios to the first (N. H. Fletcher and T. D. Rossing, *The Physics of Musical Instruments*, 2nd ed., 1998; P. M. Morse, *Vibration and Sound*, 1948). Where a body is struck sets how loud each mode rings: a mode's height there, its mode shape.

| Port | Kind | Unpatched | What it does |
|---|---|---|---|
| In (`in`) | Audio in | 0 | A sound that excites the modes. |
| Strike (`strike`) | Gate in | 0 | A rising edge strikes the body: an impulse into every mode. |
| Pitch (`pitch`) | Pitch in | 0 (middle C) | The first mode's pitch, 0.1 per octave. |
| Out (`out`) | Audio out | | The modes' sum. |

| Parameter | Range | Default | Notes |
|---|---|---|---|
| Body (`body`) | String, Bar, Plate, Membrane, Tube | String | The modes' frequency ratios and shapes. |
| Modes (`modes`) | 1 to 32, whole | 16 | How many modes ring. |
| Tune (`tune`) | −48 to 48 semitones | 0 | As the oscillators'. |
| Octave (`octave`) | −10 to 10, whole | 0 | As the oscillators'. |
| Decay (`decay`) | 10 ms to 30 s, logarithmic | 1.5 s | The first mode's time to fall 60 dB. |
| Damping (`damping`) | 0 to 1 | 0.5 | How much faster the higher modes die. |
| Position (`position`) | 0.02 to 0.5 | 0.2 | Where the body is struck, from near its edge (0.02) to its middle (0.5). |

The bodies, with `k` from 1 and position `p`:

| Body | Ratios to the first mode | Shape at `p` |
|---|---|---|
| String, fixed at both ends | 1, 2, 3, ... (`k`) | `sin(kπp)` |
| Bar, free at both ends | `(β_k / β_1)²`: 1, 2.757, 5.404, 8.933, ..., where `cos β cosh β = 1` | The free-free beam shape at `p` (Morse), scaled to 1 at the ends |
| Plate, square and simply supported | `(m² + n²) / 2`: 1, 2.5, 4, 5, 6.5, ... | `sin(mπp) sin(nπp)` on the diagonal, summed over every `(m, n)` with that frequency |
| Membrane, circular and fixed at its rim | `j_mn / j_01`: 1, 1.593, 2.136, 2.295, ..., the zeros of the Bessel function `J_m` | `J_m(j_mn · (1 − 2p))`, on one line from the rim (`p` = 0) to the centre (`p` = 0.5) |
| Tube, closed at one end | 1, 3, 5, ... (`2k − 1`) | `sin((2k − 1)πp / 2)`, from the open end |

Rules:

1. **A strike rings with nothing else patched.** A rising edge on `strike` adds an impulse of 1 to every mode, so with only a trigger the module rings like a struck body. *Why:* the module is a drum voice in one (navigator ruling, 2026-12-13: keep `strike`).
2. **`in` is scaled so each mode's gain at its own frequency is 1.** The resonator's gain at `θ` is `sin θ / ((1 − r) · |1 − r e^(−2jθ)|)`, and the input reaches each mode times its inverse, so a sine at a mode's frequency comes out at its own level, whatever the decay or the mode's pitch. A heavily damped low mode peaks a little away from `θ`, a little above 1, so this is not a peak gain of 1. *Why:* the gain at `θ` is thousands at a long decay. For a high mode with a long decay the inverse is close to `2(1 − r)`, but with that alone a 20 Hz mode with a 10 ms decay would come out about 9 dB short.
3. **The sum is scaled by the strike gains.** The output is `Σ g_k y_k / Σ |g_k|` over the modes that ring, where `g_k` is the mode's shape at Position, so a strike peaks near 1 at any Modes, Position, or Body.
4. **Damping.** A mode's decay rate is `σ_k = σ_1 (1 − d + d · ratio_k²)`, with `σ_1 = ln(1000) / Decay` and `d` the Damping. At 0 every mode falls at the first mode's rate; at 1 the rate grows with the square of the frequency. *Why:* real bodies lose energy in this form, a constant part and a part that grows with the square of the frequency (J. Bensa et al., "The simulation of piano string vibration", *JASA* 114(2), 2003).
5. **A mode at or above 0.45 of the sample rate is silent,** and its state is cleared, so it starts at rest if a lower pitch brings it back. *Why:* a resonator at Nyquist aliases. 0.45 is the filters' own limit (filters.md, rule 2).
6. **Coefficients follow their inputs frame by frame.** A pitch, a setting, or a modulation computes the coefficients again on the frame it changes, never once per block (hard rule 2). The modes' state is kept, so a pitch bend glides the ring.
7. **A Body change clears every mode,** because the old ring belongs to another body. A smaller Modes clears the modes it drops.
8. **Bounds.** `in` is held at ±1000, as the filters' ringing input (`guard_ringing`). A setting that is not a finite number keeps the last good one, a pitch that is not a number keeps the last good pitch, and a mode whose state is not finite starts again at rest. A state smaller than 10⁻²⁰ is set to 0, so a ring ends in exact silence and never runs on subnormal numbers (filters.md, rule 6).
9. **Not the Filter Bank.** The Filter Bank (MT-FILTER-09) splits a sound passing through into even bands. The Modal resonator rings at a body's own ratios, with a decay in seconds, and makes a sound from a trigger alone.
10. **Face:** the tones it rings with, on the response curve's stems form ([module faces](module-faces.md#the-response-curves-stems-form)): how loud each rings stands up, and how long hangs down. The tile is 16 by 11 units, with a 16 by 5 face over Body and Modes, then Tune, Octave, Position, Damping, and Decay.

## Additive oscillator (MT-SRC-03)

**Status:** Agreed and Implemented, version 2, with [#1005](https://github.com/brylie/Kudelma/issues/1005). Brylie agreed to the design of the look, and to the sound after listening (2026-12-25). The version goes up because a saved Slope changes meaning ([port and parameter text](port-and-parameter-text.md), rule 5 on saved values): version 1's Slope `s` is `1 − s` here.

`core.osc.additive`, Oscillator, version 2. A tone built from up to 64 sine partials whose levels the player draws, tilted brighter or darker, with odd or even partials turned down, spread above the harmonics like a stiff string, and drifting slowly when the player wants a shimmer. It is an oscillator with an own phase: it takes the same `pitch`, `phase`, `phase_mod`, and `sync` inputs and the same Tune and Octave as Sine ([oscillators](oscillators.md)), and fills the Sound source role.

**Theory.** Any periodic tone is a sum of sines at whole multiples of its fundamental (J. O. Smith, *Spectral Audio Signal Processing*, 2011, sums of sinusoids). Partial `k` here plays `−sin(2π (k φ + δ_k))`, where `φ` is the fundamental's phase in cycles and `δ_k` is the partial's own offset. Stretch moves partial `k` to `r_k = k √(1 + B k²)` times the fundamental, the inharmonicity of a stiff string (N. H. Fletcher and T. D. Rossing, *The Physics of Musical Instruments*, 2nd ed., 1998, the stiff string). Each frame, `δ_k` gathers the partial's extra cycles, `(r_k (1 + drift_k) − k)` times the fundamental's step, so the frequency is `r_k` times the fundamental while the wave at any one frame is still a function of `φ`.

| Port | Kind | Unpatched | What it does |
|---|---|---|---|
| Pitch (`pitch`) | Pitch in | 0 (middle C) | As the oscillators'. |
| Phase (`phase`) | Phase in | Own phase | As the oscillators': a cable replaces the own phase. |
| Phase mod (`phase_mod`) | Phase in | 0 | As the oscillators': moves the read, so partial `k` moves `k` times as far, as a harmonic does. |
| Sync (`sync`) | Phase in | 0 | As the oscillators': each wrap restarts the own phase, band-limited. |
| Out (`out`) | Audio out | | The tone. A saw drawing peaks near 1.2 with the partials in line, as the Oscillator's Saw does, and near 2 once they have drifted apart at 0.3. A flat drawing peaks higher, up to 4.77 with every bar full, and to 6.5 with Stretch (rule 1). |

| Parameter | Range | Default | Notes |
|---|---|---|---|
| Tune (`tune`), Octave (`octave`) | as the oscillators' | 0 | |
| Partials (`partials`) | 1 to 64, whole | 64 | How many partials play. |
| Slope (`slope`) | −2 to 2 | 0 | Tilts the drawing: partial `k` times `k^slope`. Up is brighter: 1 is 6 dB more for each octave, and −1 is 6 dB less. Over the default drawing, 1 is flat, and −1 falls as `1/k²`, which with Balance at −1 (odd partials only) is a triangle's magnitude spectrum. |
| Balance (`balance`) | −1 to 1 | 0 | Odd partials times `min(1, 1 − balance)`, even ones times `min(1, 1 + balance)`: −1 plays the odd ones only, 1 the even ones only. |
| Stretch (`stretch`) | 0 to 1 | 0 | `B = 0.01 × stretch²`. At 1 the 10th partial is `√2` times as high as a harmonic, a bell-like spread; a piano's strings lie near `B` = 0.0001 to 0.001. The first partial rises too, by 9 cents at 1. |
| Drift (`drift`) | 0 to 1 | 0.3 | Each partial's frequency wanders by up to `drift × 1%`. |
| Seed (`seed`) | 1 to 65535, whole, in the inspector | 1 | Picks the drift. |

Data slot: **Partial levels** (`levels`), a pattern of one value lane with 64 steps. Step `k` is partial `k`'s level, a plain gain from 0 to 1. Its default is `1/k`, a saw's spectrum.

Rules:

1. **The Saw's level, with a ceiling on power.** A full bar plays at `2/π`. When the root of the summed squares of the levels, after Slope and Balance, is above `π/√6`, all of them are turned down together to that. `π/√6` is an ideal saw's, so the tone's power never passes an ideal saw's. With nothing left to play, the tone is silent.
   - *Why `2/π`:* the partial `k` of the [Oscillator's](oscillators.md) Saw is `(2/π) / k`, so a saw drawing is as loud as the Saw. The Saw and the Sine below are that module's shapes.
   - **The Saw's way up.** The Saw rises, and its series is `−(2/π) sin(2π k φ) / k`, so every partial here is a sine upside down. *Why:* an Additive with Drift at 0 and a Saw at one pitch then add as one tone. The other way up they would cancel almost to silence. On a low note the Additive is darker, as the Saw goes on past the 64th partial: that is 3.5 kHz at 55 Hz and 14 kHz at 220 Hz. It costs the match with the Sine: one partial alone is the Sine upside down, so those two cancel instead.
   - *Why a ceiling and not a division:* at or under a saw's power, a bar that moves changes its own partial and no other, and a quiet drawing stays quiet. A Slope that darkens a saw drawing leaves partial 1 at its level, as a filter that closes does. Above it, raising a bar turns the others down.
   - **What it costs: peaks.** Every bar full is a train of pulses, whose partials all add at one point. It peaks at 4.77, 13.6 dB over full scale. Stretch can line the partials up at any point, and the sum of the levels, 6.5, is the limit. A ceiling on the peak instead would make a full drawing 12 dB quieter, move the other partials more, and need the wave's peak found again at each change. The player turns a flat drawing down after the module, and the help page says so.
   - **The ceiling does not know the pitch.** It counts every partial that is drawn, also those that rule 2 fades out. So a bright drawing gets quieter as the pitch rises: every bar full loses 2 dB of power from C4 to C5 and 5 dB to C6, and with Slope at 2 as well, 11 and 26 dB. The default drawing loses under 0.6 dB up to C8. *Why:* the wave, the marks, and the levels then stay the same for every note a voice plays.
   - **This is Kudelma's own choice.** A tool that builds a table once from its partials can rescale the wave to 1. These levels are drawn while the tone plays, so a rescale would move every other partial.
2. **Partials fade at the top of the band.** A partial at `f` plays at full level below 0.40 of the sample rate, at none from 0.45, and on a straight line between, from the speed the wave is read at this frame: the fundamental's, with the change of `phase_mod` in it (oscillators.md, rule 14). *Why:* a rising pitch, or a deep phase modulation, never folds a partial back down as an alias, and while the pitch glides none jumps in or out. By the fundamental's speed alone, a sine of 0.3 cycles on `phase_mod` at middle C leaves alias power 21 dB under the default tone, and by the read's 56 dB. 0.45 is the filters' own limit (filters.md, rule 2).
3. **Harmonic and still, a phase cable reads it as a table.** With Stretch and Drift at 0, every `δ_k` is exactly 0, and the tone at a phase depends only on that phase and its speed. After Stretch or Drift has moved them, this holds again 2 s after the partials are back on the harmonics (rule 5), or at once after a reset or a new seed. *Why:* like the other oscillators, a phase cable drives and shapes it (oscillators.md, rules 1 and 2).
4. **The offsets move by the fundamental's step,** the own phase's while it plays, and the cable's step to the shorter side while a cable does. `phase_mod` moves the read only, not `δ_k`, so a `sync` cable that never wraps plays the same bits as none (oscillators.md, rule 19), and running backward moves `δ_k` back. In the fade band the own phase's speed and a Phase Generator's cable can differ in their last bits, so there an own phase is not always the same, bit for bit, as a Phase Generator in front (a departure from oscillators.md, rule 1).
5. **Drift is slow and seeded.** Each partial follows its own gradient noise (`kudelma_dsp::gradient_noise`, layer `k`), from its own seeded place along it so the partials never pass 0 together, at 0.3 lattice points a second, worked out every 32 frames by a frame count, never per block. The seed comes through the module's declared stream, so stereo sides and voices drift apart (TR-07). *Why:* the partials of a real instrument are never quite steady, so a still sum can sound synthetic. Brylie wants these sources to sound alive (navigator ruling, 2026-12-13). A whole-number seed repeats exactly.
   - **Back in line in 2 s.** When Drift is 0, and Stretch is 0 too, each partial's offset glides to 0 the shorter way over 2 s, counted in frames, and is then exactly 0. An offset of exactly half a cycle, where both ways are as long, always glides down to 0. The glide starts and ends gently. After Stretch it starts once the ratios are the harmonics' again, within 64 frames (rule 13). Turning either up again ends the glide where it is. With Stretch above 0 there is no line to go back to, so the offsets go on from where they are. A reset or a new seed puts them back at once. *Why:* a knob at 0 means off, so the still tone must come back. At once would click, and 2 s bends a partial by at most 0.375 Hz: 12 cents at 55 Hz, and less than full Drift does above 37.5 Hz.
6. **Drift defaults to 0.3.** Each partial wanders alone, for a slow shimmer on long, held sounds. *Why 0.3:* the partials of a real instrument are never quite steady, so a new Additive sounds alive at once (Brylie, by listening, 2026-12-25). At 0 the tone is the still one, and no drift is worked out.
   - **What it costs: repeated notes, as in a bass line, each start with a different wave,** and the output does not repeat exactly. The player turns Drift to 0 for that, as for a slow modulator. Two Additives with the same Seed that start together drift alike, and the help page says so.
   - **What it costs: step with the Saw.** Partial 1 wanders too, by up to 5 cents, so an Additive layered with a steady oscillator moves in and out of step with it, within some seconds, and their bass comes and goes. The player sets Drift to 0 to layer them, and the help page says so.
   - **What it costs: peaks.** The power stays the same, but the partials meet in new ways, so the default's peak grows from 1.16 to usually about 1.3 and at times about 2, 5 dB more. Straight into Audio Out, the limiter then turns such a peak down by about 7 dB, where the still tone asks for 2.3 dB. The help page says to turn the tone down first. *Why not a lower level:* the bars would no longer match the Saw's level (rule 1).
7. **Hard sync restarts the fundamental's phase, not the offsets.** With Stretch or Drift above 0, the partials keep their offsets through a restart, so a synced tone changes a little from cycle to cycle. The synced tone is filtered as a whole and plays two samples late (oscillators.md, rule 21). With one partial it keeps 0.6% of a naive synced wave's alias power, as Sine does, and with 16 partials up to the top of the band under 1.5%.
8. **A sine of fixed arithmetic.** Each partial uses `kudelma_dsp::additive::sine`, the Taylor series of `sin` to the `θ¹¹` term on a quarter cycle (M. Abramowitz and I. A. Stegun, *Handbook of Mathematical Functions*, 1964, 4.3.65), within 6 × 10⁻⁸ of `sin`, from `+`, `−`, `×`, `abs`, `copysign`, and `floor` only. *Why:* it gives the same bits on every machine, and costs about half of `f64::sin` (rule 9). Slope's power of `k` comes from `kudelma_dsp::exact` for the same reason.
9. **Cost.** One voice of a new Additive, with 64 partials and Drift at 0.3, takes about 1.9% of an M1 Pro core at 48 kHz, about 2% with Slope moving, and about 3.5% under sync. Drift is 0.2% of it. Eight voices take about 14%, and 16% with Slope moving. 16 partials cost half as much as 64. The `additive` group of `cargo bench -p kudelma-modules` runs one Additive into Audio Out, 128 frames a block. The levels are worked out every 32 frames, not every frame (rule 13), as that is one power per partial. A recursive oscillator per partial would be cheaper, but cannot be read from a phase cable.
10. **Bounds.** A setting that is not a finite number keeps the last good one, and the bank refuses one out of its range. A pitch is held as the oscillators hold it (oscillators.md, rule 5). A step that is not finite moves nothing.
11. **The drawing is the tone.** With Slope and Balance at 0, the drawn levels are the partials' levels relative to each other. *Why:* what the player sees is what plays, and no other setting limits a bar.
12. **Partials above the count** are silent and not drawn. Their levels are kept, and come back when Partials grows.
13. **The levels move on straight lines.** They are worked out every 32 frames, counted in frames and never in blocks, and each partial's gain, with the ceiling of rule 1 in it, moves on a straight line to the next. Stretch's ratios move in the same way, so a partial that it takes past the top of the band fades out. So a change of Slope, Balance, Partials, or Stretch, by hand or by modulation, takes 32 to 64 frames, about 1 ms. A drawn level also glides over 5 ms when its data arrives. A patch opens, and a reset starts, with no glide. *Why:* a gain that jumps is a click, and 0.7 ms between points follows any envelope. A straight line between two points under the ceiling stays under it.
    - **What it costs: modulation at audio rate.** At 48 kHz these four are read 1,500 times a second, so a modulator above 750 Hz comes out as a slower one. Modulate the pitch, `phase_mod`, or the level after the module at audio rate instead.
14. **Every voice and both stereo sides share one drawing.** Only the pitch of a voice and the drift set them apart.
15. **The panel** is the module's wave above its bars, in one sunk well, with Slope, Balance, Stretch, and Drift under it. Tune, Octave, and Partials stand [beside the inputs](panels.md#tile-layout-68), in the rows of Phase, Phase mod, and Sync. The bars are the step grid's [bars layout](panel-widgets.md#the-bars-layout) on `levels`, as long as Partials, with "partial" as the unit. Their sounding marks are the levels after Slope and Balance, before the ceiling of rule 1.
16. **The wave is of the partials in line,** the way up that they sound. The [Waveform face](module-faces.md#the-waveform-face) draws one cycle of the drawn partials as whole multiples that start together, after Slope and Balance and the ceiling of rule 1. Stretch, Drift, and the fade at the top of the band do not change it. *Why:* with any of them the output has no cycle that repeats, so no still picture would be true.
    - The face says so in the band between the wave and the bars, **"Partials in line"**, only while it matters: while Drift or Stretch is above 0, or while the partials glide back (rule 5). The module tells the face that they glide, as the two knobs at 0 do not show it. A screen reader then hears "Partials in line." after the face's name. The help page says that Stretch and Drift move the partials apart, so the output's shape differs. *Why only then:* with both at 0 and the partials in line, the picture is the output. A new Additive says it, as its Drift is up.
    - The picture and the sound take their levels from one function in `kudelma-dsp`.

## Acceptance criteria

Swept sine:

- [x] It renders the same at block sizes 1, 77, and 512, and matches its reference render (`crates/kudelma-modules/tests/reference/`: `sweep`).
- [x] An exponential sweep takes the same number of frames for each octave, and a linear one for each equal step in hertz, within one frame (`kudelma-dsp` `sweep` tests).
- [x] The wave has no step at a loop, at a trigger, or at a change of Curve: the largest step between frames is no larger than the sine's own slope allows at the higher of the two frequencies (`sweep` tests).
- [x] With nothing patched it makes a sound from the first frame; Once falls silent at a zero crossing after End and fires `done` once; a trigger restarts it (`osc::sweep` tests).
- [x] A phase cable sets the position, and `done` fires at its wrap (`osc::sweep` tests).
- [x] It does not allocate, hold a non-finite value, or leave an input's normal unread (`tests/no_alloc.rs`, `tests/non_finite.rs`, `tests/normals.rs`).
- [x] It has a help page in `docs/modules/`.

Modal resonator:

- [x] It renders the same at block sizes 1, 77, and 512, and matches its reference render (`modal`).
- [x] Each body's table meets its defining equation: the bar's `cos β cosh β = 1`, the membrane's `J_m(j) = 0`, and the plate's sums of squares (`kudelma-dsp` `modal` tests).
- [x] A struck mode rings at its frequency and falls 60 dB in its decay time, and Damping makes the higher modes fall faster (`modal` tests).
- [x] With one mode, a sine into `in` at its frequency comes out within 1 dB of its own level, at a short and a long decay (`modal` tests).
- [x] A strike with nothing else patched rings; a mode above 0.45 of the sample rate is silent (`osc::modal` tests).
- [x] It does not allocate, hold a non-finite value, or leave an input's normal unread.
- [x] It has a help page in `docs/modules/`.

Additive oscillator:

- [x] It renders the same at block sizes 1, 77, and 512, with Stretch and Drift moving, and matches its reference render (`additive`).
- [x] A stretched partial sounds at `k √(1 + B k²)` times the fundamental and not at the harmonic; odd only leaves no energy at the even harmonics (`additive` tests).
- [x] A partial is silent from 0.45 of the sample rate (`additive` tests).
- [x] Synced, the tone passes its own free peak only by the ripple of a restart, under a tenth (`tests/sync.rs`).
- [x] Drift stays within 1%, moves slowly, out of step between partials, and repeats for a seed (`additive` and `osc::additive` tests).
- [x] The polynomial sine is within 10⁻⁷ of `sin` (`additive` tests).
- [x] It runs its own phase, takes `phase_mod` at input 2, and passes the shared hard sync tests: a `sync` that never wraps changes no bit, and synced it keeps under 3% of a naive synced wave's alias power, and under 1.5% with one partial (`tests/own_phase.rs`, `tests/sync.rs`).
- [x] It does not allocate, hold a non-finite value, or leave an input's normal unread.
- [x] It has a help page in `docs/modules/`.

Additive oscillator, version 2:

- [x] With Drift at 0, the default is the Saw's Fourier series cut at 64, `−(2/π) sin(2π k φ) / k`, at every phase, and at 110 Hz it differs from the Oscillator's Saw only by the partials above the 64th, 22 dB down.
- [x] A new Additive drifts at 0.3. Two with the same Seed play the same bits, and another Seed sets them apart.
- [x] A patch with an untouched drawing has no data in its file.
- [x] From the default, turning one bar down changes no other partial, and every bar at half gives half the tone.
- [x] The root of the summed squares of the drawn gains never passes `(2/π) × (π/√6)` at any drawing, Slope, or Balance, in the middle of a change too, and the tone never passes the sum of its gains.
- [x] Over the default drawing, Slope at 1 gives equal levels, and at −1 gives `1/k²`.
- [x] Every bar at 0 is silence, with no value that is not finite.
- [x] A drawn change, and a step of Slope, Balance, Partials, or Stretch, makes no step larger than its line allows.
- [x] It renders the same at block sizes 1, 77, and 512 while the drawing and Slope change (new reference `additive_levels`).
- [x] Partials 16, then 8, then 16 brings partials 9 to 16 back as drawn.
- [x] After Drift returns to 0 the tone equals one that never drifted, bit for bit, once 2 s have passed, with no step above the usual at the change, at block sizes 1, 77, and 512.
- [x] Drift turned up in the middle of the glide does not jump, a state handover keeps the glide, and a partial exactly half a cycle away always takes the same side.
- [x] The wave and the marks move with a drawn bar during the drag, and take their levels from the function the sound uses.
- [x] "Partials in line" shows while Drift or Stretch is up and while the partials glide back, and at no other time.
- [x] A patch with version 1 opens the module as an unknown one, and the rest of the patch plays.
- [x] It does not allocate, hold a non-finite value, or leave an input's normal unread.

## Out of scope

- A fade at the ends of the sweep (ruled out, rule 3).
- A Time in beats: the `phase` input covers it (rule 6).
- The inverse filter Farina uses to measure a system. A sweep here is a source; measuring belongs to the analysis tools.
- Additive: levels for groups of partials (Brylie, 2026-12-24: one row, with no divisions), a modulated single partial, a morph between two drawings, a level above 0 dB, a tone control on the top partials, and a Quality switch.
- Modal: bodies other than the five, a mode table the player draws, a stiffness that bends a string's ratios, and coupling between modes.
