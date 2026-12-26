# Simple Delay and Diffuser Specification

Two time-domain building blocks (`MT-DELAY-02` and `MT-DELAY-03`) for echoes, chorus, flanging, reverbs, and plucked-string models.

- **Kind:** living specification.
- **Status:** Implemented
- **Decision behind it:** [ADR-0001](../adr/0001-lock-free-control-audio-boundary.md) (memory allocated on the control thread), [ADR-0002](../adr/0002-graph-execution-and-feedback.md) (feedback loops and one-sample delays), [ADR-0017](../adr/0017-primitives-traits-and-abstractions.md) (primitives and traits), [ADR-0018](../adr/0018-clean-room-module-development.md) (clean-room development), [ADR-0020](../adr/0020-inferred-channel-count.md) (stereo channel rules).
- **Use case and requirements:** [UC1](../product/personas-and-use-cases.md#uc1-build-an-instrument-from-primitives-mira-sanna), [UC2](../product/personas-and-use-cases.md#uc2-encapsulate-and-build-a-panel-mira-aino), [FR-LIB-06](../product/requirements.md#5-module-library-lib), [FR-SIG-07](../product/requirements.md#1-signal-model-sig), [NFR-RT-01](../product/non-functional-requirements.md#real-time-safety-rt), [NFR-RT-02](../product/non-functional-requirements.md#real-time-safety-rt), [NFR-SND-02](../product/non-functional-requirements.md#sound-quality-and-determinism-snd).
- **Background:** [Delays and interpolation](../learn/delays-and-interpolation.md): how a circular buffer works, why linear interpolation loses high frequencies, why the all-pass needs at least two samples of delay, and how to tune a delay loop.
- **Prior art:** hardware and modular delay lines with a voltage-controlled time input, and the all-pass for reverberation of Schroeder and Logan (1961) and Schroeder (1962). Described in our own words and names.
- **Issues:** [#40](https://github.com/brylie/LoomDSP/issues/40)
- **Code:** `crates/kudelma-dsp/src/delay.rs`, `crates/kudelma-modules/src/time.rs`, `crates/kudelma-modules/tests/reference/`, `crates/kudelma-modules/tests/no_alloc.rs`, `crates/kudelma-modules/tests/engine.rs`.

<!-- Spec first: agree on this before building. Keep it true as the code is
     built. See README.md in this folder. -->

## Goal

"I want a clean delay line whose time I can sweep smoothly by a few milliseconds with an LFO for chorus, or patch into a feedback loop with a filter to build an echo or a plucked string. And I want a delay-based all-pass so I can diffuse echoes into a reverb."

`MT-DELAY-02` and `MT-DELAY-03` are primitives. Each does one job well, so later effects (`MT-DELAY-04` Delay, `MT-DELAY-05` Modulated delay, `MT-FX-01` Reverb) and user patches can be built from them.

## Behaviour

### Simple Delay (`core.fx.simple-delay`, `MT-DELAY-02`)

- **Name:** `Simple Delay`
- **Category:** `Effect`
- **Description:** `"A delay line: it plays its input back after a set time, for echoes, chorus, and feedback. The time is set in seconds or as a note at the tempo, and the time input adds seconds to it."`
- **Panel:** `13 × 11` grid units: the taps face, `13 × 5`, at `(0, 0)`, right under it the two-way boxes for `time_mode` at `(0, 5)` and `quality` at `(7, 5)`, each 6 wide, and centred under them the knob for `time` at `(5, 8)` or, in its place in Notes, the select list for `note` at `(3, 8)`, 7 wide. *Why 13 wide:* it is the narrowest panel where "Seconds" and "Standard" both show whole and the time stays centred.
- **Face** (Implemented with #951): the taps face, on a fixed logarithmic axis from 0.1 ms to 2 s: one stem at the time, with the Time handle at height 1, clamped one handle radius below the plot's top, and a "Time 200 ms" readout, or in Notes the Note handle and "1/8 dotted, 375 ms", and a band to the time it uses while a cable or an assignment moves the time ([module faces, The taps face](module-faces.md#the-taps-face)).
- **Display value:** `time_now`, labelled `Time now`: the time in seconds it reads at on the last frame of each block, after the Time input and after the clamp to its shortest time, 1 sample, and its longest, the buffer's length. Its range is 0 to 2 s, and a readout says it in the one format for seconds. The face's stem and band read it. Like every display value, it keeps the module scheduled ([module faces, open point 13](module-faces.md#open-points)).

| Port | Direction | Label | Signal type | Polarity | Channels | Default | Description |
|---|---|---|---|---|---|---|---|
| `in` | Input | `In` | `Audio` | `Bipolar` | `PerChannel` | `0.0` | `"The signal to delay."` |
| `time` | Input | `Time` | `Modulation` | `Bipolar` | `Downmix` | `0.0` | `"Adds to the delay time, in seconds."` |
| `out` | Output | `Out` | `Audio` | `Bipolar` | `PerChannel` | `0.0` | `"The delayed signal."` |

| Parameter | Label | Range | Default | Unit | Mapping | Smoothing | Description |
|---|---|---|---|---|---|---|---|
| `time_mode` | `Time mode` | `Seconds`, `Notes` | `Seconds` | | Choices | None | `"Whether the time is set in seconds or as a note at the tempo."` |
| `time` | `Time` | `0.0001` to `2.0` | `0.2` | `"s"` | Logarithmic | `0.01` s | `"How long the signal is delayed."` Shown in Seconds |
| `note` | `Note length` | the shared note lengths, `4 bars` to `1/32 triplet` | `1/8 dotted` | | Choices | As `time` (rule 14) | `"How long the signal is delayed, as a note at the tempo, up to 2 seconds."` Shown in Notes |
| `quality` | `Quality` | `Standard`, `High` | `Standard` | | Choices, no modulation | 5 ms crossfade | `"How finely the delay reads between samples. Standard suits a fixed delay or a feedback comb. High keeps more treble on a sweeping delay, such as a chorus, flanger, or vibrato, and costs more CPU."` |

### Diffuser (`core.fx.diffuser`, `MT-DELAY-03`)

- **Name:** `Diffuser`
- **Category:** `Filter`
- **Description:** `"Delay-line all-pass filter. Passes all frequencies at equal steady-state level while smearing phase, for reverbs and diffusers."`
- **Panel:** `12 × 12` grid units: the taps face, `12 × 6`, at `(0, 0)`, the two-way box for `quality` at `(3, 6)`, and the knobs for `time` at `(2, 9)` and `gain` at `(7, 9)`. The face is signed: each half of the plot has half the height. *Why wider and taller than the Simple Delay's:* its two values fit side by side in one row, and the direct sound's stem shows below the axis.
- **Face** (Implemented with #951): the taps face, on a fixed logarithmic axis from 0.1 ms to 200 ms, with the axis at the plot's middle: its impulse response as stems, the stem at 0 in a column of its own before the axis, a negative stem below the axis and hollow, close stems merged into a dashed falling line, with the Time handle at the height of its first echo, `1 - gain²`, and a "Time 10.0 ms" readout, and a band while a cable or an assignment moves the time. The Feedback handle is a short bar on the tip of the stem at 0, named "Direct", so it goes down as the feedback rises ([module faces, The taps face](module-faces.md#the-taps-face)).
- **Display value:** `time_now`, as the Simple Delay's, after the clamp to its 2-sample floor and its longest time. Its range is 0 to 0.2 s.

| Port | Direction | Label | Signal type | Polarity | Channels | Default | Description |
|---|---|---|---|---|---|---|---|
| `in` | Input | `In` | `Audio` | `Bipolar` | `PerChannel` | `0.0` | `"The signal to pass through the filter."` |
| `time` | Input | `Time` | `Modulation` | `Bipolar` | `Downmix` | `0.0` | `"Adds to the delay time, in seconds."` |
| `out` | Output | `Out` | `Audio` | `Bipolar` | `PerChannel` | `0.0` | `"The all-pass filtered signal."` |

| Parameter | Label | Range | Default | Unit | Mapping | Smoothing | Description |
|---|---|---|---|---|---|---|---|
| `time` | `Time` | `0.0001` to `0.2` | `0.01` | `"s"` | Logarithmic | `0.01` s | `"Delay time of the all-pass loop."` |
| `gain` | `Gain` | `-0.95` to `0.95` | `0.5` | `""` | Linear | `0.005` s | `"Feedback and feed-forward coefficient. 0 is a plain delay."` |
| `quality` | `Quality` | `Standard`, `High` | `Standard` | | Choices, no modulation | 5 ms crossfade | `"How finely the delay reads between samples. Standard suits a fixed delay or a feedback comb. High keeps more treble on a sweeping delay, such as a chorus, flanger, or vibrato, and costs more CPU."` |

### Equations and order of operations

Both modules share one circular buffer and one reader. At Quality Standard it is the 4-point Catmull-Rom (cubic Hermite) read below; at High it is the 6-point Lagrange read of rule 11. Each frame $n$ runs these steps in order:

1. **Base parameter values.** The `time` knob is smoothed in its normalised 0 to 1 position over 10 ms (`ParamSpec::normalize` and `ParamSpec::denormalize`), matching the engine's `ParamFill` glide when an assignment is added or removed. On the all-pass, `gain` is smoothed linearly over 5 ms and clamped to $[-0.95, 0.95]$.

2. **Effective delay in samples (`f64`).** Let $t_{\text{knob}}[n]$ be the smoothed (or modulated) `time` parameter in seconds, $t_{\text{in}}[n]$ the `time` input sample in seconds, and $f_s$ the sample rate in Hz. Compute the delay in `f64`:

   $$d_{\text{raw}} = \big(t_{\text{knob}}[n] + t_{\text{in}}[n]\big) \cdot f_s$$

   $$d = \begin{cases} d_{\min} & \text{if } d_{\text{raw}} \text{ is NaN} \\ \operatorname{clamp}(d_{\text{raw}},\; d_{\min},\; N_{\max}) & \text{otherwise} \end{cases}$$

   where $N_{\max} = \lceil t_{\max} \cdot f_s \rceil$, and the minimum delay is:
   - $d_{\min} = 1$ sample for `core.fx.simple-delay`,
   - $d_{\min} = 2$ samples for `core.fx.diffuser`.

   Split $d$ in `f64` into an integer sample offset and a fractional part in `f32`:

   $$k = \lfloor d \rfloor \in \mathbb{Z}, \qquad t = d - k \in [0, 1)$$

3. **4-point Catmull-Rom cubic read** (Quality Standard). Let $b(m)$ be the sample in the circular buffer at age $m$ samples behind the current write index ($m = 0$ is the current write slot, $m = 1$ is the sample written on frame $n - 1$, and so on). Read the four points surrounding $d$:

   $$y_{-1} = b(k - 1), \quad y_0 = b(k), \quad y_1 = b(k + 1), \quad y_2 = b(k + 2)$$

   Evaluate the Catmull-Rom cubic polynomial in Horner form in `f32`:

   $$c_0 = y_0$$

   $$c_1 = \tfrac{1}{2}(y_1 - y_{-1})$$

   $$c_2 = y_{-1} - \tfrac{5}{2}y_0 + 2y_1 - \tfrac{1}{2}y_2$$

   $$c_3 = \tfrac{1}{2}(y_2 - y_{-1}) + \tfrac{3}{2}(y_0 - y_1)$$

   $$\operatorname{read}(d) = ((c_3 \cdot t + c_2) \cdot t + c_1) \cdot t + c_0$$

4. **Module step:**
   - **Simple Delay (`core.fx.simple-delay`):** write the incoming sample $x[n]$ at age $0$ first, then read at $d \ge 1$, then advance the write index:

     $$b(0) \leftarrow x[n], \qquad y[n] = \operatorname{read}(d)$$

     A non-finite $x[n]$ is written as $0$, so a bad input sample does not come out again one delay time later ([#127](https://github.com/brylie/LoomDSP/issues/127)).

   - **Diffuser (`core.fx.diffuser`):** read $r[n] = \operatorname{read}(d)$ first (since $d \ge 2$, $k - 1 \ge 1$, so all four points $b(k - 1), \dots, b(k + 2)$ are past state samples $w[n - 1]$ or older; at High the six points $b(k - 2), \dots, b(k + 3)$ are past state too, because High reads the Lagrange polynomial only from $d \ge 3$, where $k - 2 \ge 1$), flush denormals on the feedback product, compute the new state $w[n]$ (replacing non-finite $w[n]$ with $0$ so a bad input sample cannot circulate forever) and output $y[n]$, write $w[n]$ at age $0$, and advance the write index:

     $$r[n] = \operatorname{read}(d)$$

     $$f[n] = \begin{cases} 0 & \text{if } |g \cdot r[n]| < 10^{-20} \\ g \cdot r[n] & \text{otherwise} \end{cases}$$

     $$w[n] = \begin{cases} x[n] + f[n] & \text{if } x[n] + f[n] \text{ is finite} \\ 0 & \text{otherwise} \end{cases}$$

     $$y[n] = r[n] - g \cdot w[n]$$

     $$b(0) \leftarrow w[n]$$

### Worked example: a plucked string with a delay line in a loop

When you patch `core.fx.simple-delay` in a feedback loop with cables, the compiler runs the loop one sample at a time and requires a one-sample delay (`core.route.one-sample-delay`) in the cycle (ADR-0002). If you do not place one, the compiler inserts one automatically.

Suppose you build a Karplus-Strong plucked string (`patch-library/patches/plucked-string.ron`):
1. A short noise burst from `core.osc.noise` shaped by `core.mod.envelope` excites `core.math.add`.
2. The sum feeds `core.fx.simple-delay`, then a low-pass filter (`core.filter.multimode`) to soften each echo, a `core.level.depth-offset` with `factor` just below `1.0` (for example `0.985`), and `core.route.one-sample-delay` back into `core.math.add`.

The total delay around the loop is the sum of three parts:

$$\text{loop period} = t_{\text{delay}} + \frac{1}{f_s} + \tau_{\text{filter}}(f_0)$$

- $t_{\text{delay}}$ is the delay line's `time` setting.
- $1 / f_s$ is the extra sample from `core.route.one-sample-delay`.
- $\tau_{\text{filter}}(f_0)$ is the phase delay of the loop's low-pass filter at the fundamental frequency $f_0$.

Ignoring the filter, a string tuned to A3 ($f_0 = 220\text{ Hz}$) at $f_s = 48\,000\text{ Hz}$ has a period of $48\,000 / 220 \approx 218.18\text{ samples}$ ($4.5455\text{ ms}$). Subtracting $1\text{ sample}$ for `delay1` leaves $217.18\text{ samples}$, and subtracting the phase delay of `core.filter.multimode` at $220\text{ Hz}$ (about $4.28\text{ samples}$ when `cutoff` is $3\,500\text{ Hz}$ and `resonance` is $0.0$) leaves $212.90\text{ samples}$ ($\approx 0.004435\text{ s}$).

## Rules

1. **A `time` input in seconds in addition to the `time` knob.** The effective delay time is `knob + input`. *Why:* parameter modulation without cables (ADR-0014) scales depth across the knob's full logarithmic span (`0.1 ms` to `2.0 s`, over 14 octaves). Chorus, flanging, and vibrato need a small, exact swing such as $\pm 2\text{ ms}$ around any knob setting. A `time` port in seconds lets an LFO scaled by `0.002` add $\pm 2\text{ ms}$ anywhere on the dial.

2. **Delay memory is allocated once in the module factory, sized from `ParamSpec::max`.** Each buffer holds $\lceil t_{\max} \cdot f_s \rceil + 4$ floats (`~384 KB` mono for the 2 s delay line at 48 kHz, `~38 KB` mono for the 0.2 s all-pass). `ModuleConfig` is unchanged. When the sample rate changes, the host rebuilds the engine with the new `ModuleConfig`, so new buffers are allocated on the control thread. *Why:* hard rule 1 (`NFR-RT-01`, `NFR-RT-02`). Tying the buffer size to `ParamSpec::max` guarantees the knob and the buffer can never disagree.

3. **With a stereo input, the engine runs two copies (`PerChannel`), while `time` is downmixed (`Downmix`).** *Why:* stereo audio needs independent left and right delay buffers (`~768 KB` total for a stereo 2 s delay line at 48 kHz), while a single delay time keeps both channels at the same delay unless the user splits them on purpose ([stereo spec](stereo.md)).

4. **Catmull-Rom 4-point cubic interpolation, always on in M1.** *Why:* linear interpolation attenuates high frequencies whenever the delay sits between samples, which makes treble flutter during chorus sweeps and turns feedback loops dull (Laakso et al., 1996). Catmull-Rom (cubic Hermite) has continuous tangents ($C^1$) across sample boundaries, so sweeps stay smooth. It is Quality Standard, the default, so every saved patch sounds as before (rule 11).

5. **Read position, clamping, and splitting into $k$ and $t$ use `f64`; sample storage and interpolation math use `f32`.** *Why:* at `2.0 s` and `192 kHz`, the buffer index reaches `384,000`, where `f32` has a step size of `1/32` of a sample (`0.03125`). Computing the delay in `f64` keeps fractional steps smooth at every delay length and sample rate, while keeping the buffer in `f32` halves memory bandwidth.

6. **Minimum delay is 1 sample for `core.fx.simple-delay` and 2 samples for `core.fx.diffuser`.** Non-finite `NaN` on the `time` input maps to the minimum delay before clamping. *Why:* a 4-point cubic read centered between $k$ and $k + 1$ needs one newer sample at $k - 1$. In `core.fx.simple-delay`, $x[n]$ is written at age $0$ before the read, so $k \ge 1$ has $k - 1 \ge 0$. In `core.fx.diffuser`, age $0$ will hold $w[n] = x[n] + g \cdot \operatorname{read}(d)$, which is not known until after the read; clamping to $d \ge 2$ ($k \ge 2$) guarantees $k - 1 \ge 1$, so all four points are already known state values $w[n - 1], w[n - 2], \dots$ and the filter remains a true all-pass.

7. **Both modules are ordinary `ModuleRole::Dsp` modules.** External feedback loops made with cables must still pass through `core.route.one-sample-delay` (placed by the user or inserted by the compiler), which adds 1 sample to the loop period. The all-pass's internal feedback stays inside the module and does not form a graph cycle. *Why:* only a fixed 1-sample tap managed by the engine can break a cycle without making the schedule depend on block size or parameter values (ADR-0002, hard rule 2).

8. **Turning the `time` knob glides the read head over 10 ms and bends pitch.** *Why:* sweeping the read position changes the rate at which stored samples are read, just like changing tape speed. Choice of time-change behaviour (pitch glide, crossfade, or jump) belongs to the M3 finished delay (`MT-DELAY-04`).

9. **With `gain = 0`, `core.fx.diffuser` is a plain delay and is bit-identical to `core.fx.simple-delay` for the same delay in samples ($d \ge 2$).** Denormals in the all-pass are flushed to `0.0` only on the feedback product $g \cdot r[n]$ when $|g \cdot r[n]| < 10^{-20}$ (matching `safety.rs`). *Why:* flushing $w[n]$ itself would zero out quiet input samples even when $g = 0$. Flushing only $g \cdot r[n]$ stops idle reverb tails from decaying into denormals while leaving $g = 0$ exact. (Because the two `time` knobs have different maximums, setting the same number of seconds on both knobs can round by 1 ULP in normalised position; the bit-identical guarantee is for the same delay $d$ in samples.) It holds for every input up to ±1000 (+60 dB), where rule 12 holds the Diffuser's input and the Simple Delay's is not held.

10. **Fractional delays and `time` modulation colour high frequencies near Nyquist slightly.** *Why:* at an integer delay $D$ ($t = 0$), the Schroeder transfer function has $|H(e^{j\omega})| = 1$ at every frequency up to Nyquist. At fractional delays ($t \in (0, 1)$), the 4-point Catmull-Rom FIR interpolator has $|F_t(e^{j\omega})| \le 1$ across the spectrum with high-frequency attenuation near Nyquist (so the fixed-delay Schroeder all-pass never amplifies any steady-state frequency), without introducing extra filter state in the read head when `time` moves (Laakso et al., 1996).

11. **Quality picks the read: Standard is the Catmull-Rom cubic, High the 6-point, 5th-order Lagrange polynomial** ([DSP algorithms, Quality](dsp-algorithms.md#quality), [ADR-0074](../adr/0074-quality-standard-is-todays-sound.md)). High reads the six samples from $k - 2$ to $k + 3$ and keeps more of the top octave on a sweeping delay: at $t = 0.5$ it is -0.44 dB at a quarter of the sample rate where Catmull-Rom is -1.07 dB, and -5.29 dB at 0.4 of the rate where Catmull-Rom is -6.96 dB. It does not restore the top octave. Its read never gains ($|H| \le 1$ at every $t$ and frequency), so the Diffuser still never amplifies (rule 10). This is observed, not proven in general (Välimäki 1995, section 3.3.6, as Smith's *Physical Audio Signal Processing* cites it), and `neither_reader_amplifies` checks it on a grid.
    - **One shortest delay for both levels.** High needs two samples newer than $k$, so below 3 samples it reads Catmull-Rom, and from 3 to 4 samples it blends from the Catmull-Rom read to the Lagrange read by the distance past 3. Both modules use the same 3, though the Simple Delay could read one sample shorter, so rule 9 holds at both levels. Quality changes the colour, never the time: the clamps of rule 6 are the same at both levels. *Why the blend:* a plain switch at 3 samples bends a sweep as sharply as the Lagrange read bends at a whole sample; the blend keeps the read smooth where it starts.
    - **The longest delay.** At $k = N_{\max}$, High reads up to $k + 3$, which the four guard samples of rule 2 hold.
    - **A change crossfades over 5 ms** from the old read to the new, with linear gains, as the two reads are of the same samples and so correlated. A change back during a fade turns it round where it is. In the Diffuser the blended read feeds the loop. A MIDI-mapped change fades the same way as a change on the screen.
    - **No modulation.** Quality is not a modulation target; a MIDI mapping can still drive it (`ParamOptions::unmodulated`).
    - **When High helps:** a sweeping or modulated delay where the treble matters, such as a chorus, a flanger, or a vibrato. Standard is fine for a fixed delay or a feedback comb.

12. **The Diffuser holds its audio input to ±1000 (+60 dB) as it enters,** after the shared input guard, which holds a finite input at 300 dB. Below that it is exactly linear. The cable is untouched (ADR-0007), as for the long-ringing filters ([filters, rule 5](filters.md#rules)). *Why:* the loop loses only $-20 \log_{10}|g|$ dB per period, 2.2 dB a second at 95% and 200 ms, so the time a peak takes to ring down grows with its size. From +60 dB the output is back within 1 dB of a clean render in about 28 s at that setting, and in 0.14 s at the defaults; from 300 dB it would take over two minutes ([#587 measurements](../research/2026-12-12-spike-recovery-and-bell.md#587-recovery-after-a-huge-spike)). The Simple Delay has no feedback, so a huge peak leaves it after one delay time and it needs no hold.

13. **In Notes, the Simple Delay's time is a note at the tempo now.** It is the Clock's note length ([clock](clock.md)) at the tempo and the time signature of the frame, so it also works while the transport is stopped. The list and the words are the Delay's ([delay-effect, rule 5](delay-effect.md#time)). A note longer than 2 s is held at 2 s, which is 1 bar at 120 BPM, and the readout says so: "1 bar, held at 2.0 s". *Why not a longer buffer:* patches use many Simple Delays at once, inside voices, and 8 s would cost each of them four times the memory. *Why Seconds is the default:* the Simple Delay is a building block, and its short times inside loops, such as a string's, are not notes. The All-Pass has no Notes: its time spaces a diffuser, and is not an echo.

14. **A new tempo, note, or mode moves the time as a turn of the Time knob does** (rule 8): the read head glides there over 10 ms. In Notes, `time` keeps its value, and its assignments do nothing until Seconds plays again. *Limit:* while an assignment moves `time`, a change of mode starts from the knob's value and not from the assigned one, so the read head jumps by the difference. After a reset the line starts at its note's time with no glide.

15. **The Time input adds seconds in both modes**, to the held time in Notes. *Why:* a jack keeps one meaning, so a small swing around a dotted eighth is patched as a swing around 200 ms is.

## Acceptance criteria

- [x] Both modules register in `kudelma_modules::ALL`, pass `panels_follow_the_spec` and `parameters_in_hz_and_seconds_are_logarithmic`, and build for `wasm32-unknown-unknown`. (test)
- [x] Given an impulse into `core.fx.simple-delay` at an integer delay of $N$ samples, the output is `1.0` at sample $N$ and `0.0` everywhere else. (unit test)
- [x] Given a ramp or sine into `core.fx.simple-delay` at a fractional delay, the output matches the 4-point Catmull-Rom formula, and a slow sweep near 2.0 s at 192 kHz changes smoothly without `f32` stepping. (unit test)
- [x] Given negative values, sub-sample values, `NaN`, `+inf`, and `-inf` on the `time` input, `core.fx.simple-delay` clamps to $[1, N_{\max}]$, `core.fx.diffuser` clamps to $[2, N_{\max}]$, and every output sample is finite. (unit test)
- [x] Given `gain = 0` and the same delay in samples ($d \ge 2$), `core.fx.diffuser` produces output equal (`==`) to `core.fx.simple-delay`, including for quiet inputs down to $10^{-25}$. (unit test)
- [x] Given a steady-state sine wave at several frequencies into `core.fx.diffuser` with an integer sample delay and `gain = 0.6`, after settling for several hundred echo periods, the output RMS matches the input RMS within `1e-4` relative error. (unit test)
- [x] Given fractional delays ($t \in (0, 1)$) and audio-rate `time` and `gain` modulation (multi-tone, noise, square-wave sweeps, and wireless assignments) at extreme feedback gains (`±0.95`), both modules remain finite, bounded, and block-size invariant, and the all-pass tail decays after the input stops. (unit and engine tests)
- [x] Calling `reset()` on either module clears all buffered echoes to `0.0` and settles its parameter smoothers. (unit test)
- [x] Both modules have reference tests in `crates/kudelma-modules/tests/reference/` with audio-rate `time` modulation ($\pm 2\text{ ms}$) that pass block-size invariance across block sizes 1, 77, and 512. (test)
- [x] `crates/kudelma-modules/tests/no_alloc.rs` runs both modules while their `time` and `gain` parameters and `time` input change during playback, with zero allocations on the audio thread. (test)
- [x] Given `core.fx.simple-delay` patched in a cable feedback loop without `core.route.one-sample-delay`, the compiler reports 1 inserted delay, the echo period is `delay_samples + 1`, and the output is bit-identical at host buffer sizes 1, 32, 77, and 1024. (engine test)
- [x] Both modules declare `in: PerChannel`, `time: Downmix`, and `out: PerChannel`, and independent left and right delay and all-pass paths through the engine process each channel without crosstalk. (engine test)
- [x] Each read is exact on polynomials up to its degree (Catmull-Rom 2, Lagrange 5), exact on whole samples, matches the levels of rule 11 at $t = 0.5$ within 0.01 dB, and never gains on a grid of $t$ and frequency (`each_reader_is_exact_up_to_its_degree`, `each_reader_keeps_its_treble_halfway_between_samples`, `neither_reader_amplifies`). (unit test)
- [x] Below 3 samples High reads Catmull-Rom; it crosses 3 and 4 samples smoothly; at 3.25 and 3.75 samples it is a quarter and three quarters of the way from the Catmull-Rom read to the Lagrange read, and at 4.5 the plain Lagrange read; a fine scan from 2 to 6 samples finds no step; a High read at the longest delay, and half a sample under it, reads the six samples it should from the buffer; and the Diffuser at `gain = 0` equals the Simple Delay at both levels (`below_its_fallback_a_high_read_is_catmull_rom`, `a_high_read_crosses_its_fallback_smoothly`, `the_fallback_threshold_and_blend_are_pinned`, `a_high_read_has_no_step_from_2_to_6_samples`, `a_high_read_at_the_longest_delay_stays_inside_the_buffer`, `allpass_with_no_gain_is_a_delay_at_both_levels`). (unit test)
- [x] A Quality change on white noise crossfades over 5 ms with linear gains, at block sizes 1, 77, and 512, with no step larger than either level takes there; a change back turns the fade round; at the shortest delay a change does nothing; setting the same Quality again changes nothing; after a reset a line plays its Quality with no fade; a copy taken mid-fade plays as the original; a MIDI-mapped change plays the same as a screen change (`a_quality_change_crossfades_the_delay_lines_reads`, `a_quality_change_crossfades_the_allpass`, `a_quality_change_back_turns_the_fade_round`, `at_the_shortest_delay_quality_changes_nothing`, `a_repeated_quality_value_changes_nothing`, `a_reset_line_plays_its_quality_with_no_fade`, `a_copy_taken_mid_fade_plays_as_the_original`, `a_mapped_control_change_fades_quality_as_a_screen_edit_does`). (unit and engine tests)
- [x] Quality is a two-way box in the same row on both panels, Standard by default, and a modulation assignment to it is refused, also one a stack's spread generates, before the sync changes anything (`quality_is_the_same_setting_on_both_lines`, `an_unmodulated_choice_takes_no_modulation_but_takes_midi`, `a_spread_on_an_unmodulated_choice_is_refused_before_the_sync_changes_anything`). Every reference render of the Simple Delay, the Diffuser, the Delay, and the Reverb is unchanged, and `delay_high` pins the Simple Delay at High. (test)
- [x] `patch-library/patches/plucked-string.ron` passes `kudelma-cli check` with no compiler-inserted delays and renders a plucked note with `kudelma-cli render`. (CLI check)
- [x] After a spike held at 300 dB, the Diffuser is back within 1 dB of a clean render in under 0.25 s at its defaults and under 2 s at 95% feedback (`all_pass_rings_down_from_the_input_hold`), and below +60 dB its output is unchanged (`all_pass_is_unchanged_below_the_input_hold`). (test)
- [x] In Notes at 120 BPM, `1/8 dotted` is 0.375 s and `1/4 triplet` is 0.333 s, also with the transport stopped, and nothing sounds before the note's time (`a_note_is_its_length_at_the_tempo`).
- [x] At 40 BPM, `1 bar` is held at 2 s, `time_now` is 2, and the Time input still adds its seconds (`a_long_note_is_held_at_two_seconds`).
- [x] A change of tempo, note, or mode gives the same output, bit for bit, as the same turn of the Time knob (`a_change_in_notes_is_a_turn_of_the_knob`).
- [x] Notes plays the same at block sizes 1, 77, and 512 through a tempo change (`notes_play_the_same_at_every_block_size`), and a copy taken during a glide plays on as the original (`a_copy_in_notes_plays_as_the_original`).
- [x] In Seconds the output is as it was without Notes: the reference renders `delay` and `delay_high` do not change. (reference test)

## Out of scope

- **A frequency-based all-pass filter (`MT-FILTER-12`)** tuned by pitch for building phasers (`MT-FX-02`). Added to the module catalogue as a separate M3 entry.
- **A pitch input (`SignalType::Pitch`) for tuned delay lines.** Planned for string models and comb filters (`MT-FILTER-05`, `MT-SRC-10`).
- **Multi-tap, feedback, filtering, ping-pong, and time-change modes (`MT-DELAY-04`).** In the finished [Delay](delay-effect.md).
- **Patch-wide memory limits (`NFR-SEC-02`).** A per-module cap does not stop a patch from adding many delays; a patch-level memory budget belongs in its own specification and issue.
- **`Module::copy_state_from` (`ADR-0022`, [#229](https://github.com/brylie/LoomDSP/issues/229)).** Tracked in #229 and #23 alongside stereo copies.

## Open points

- **The face** (#951): Implemented in [module faces, The taps face](module-faces.md#the-taps-face) (its open point 18).

## References

1. M. R. Schroeder, "Natural Sounding Artificial Reverberation", *Journal of the Audio Engineering Society*, vol. 10, no. 3, pp. 219-223, 1962.
2. T. I. Laakso, V. Valimaki, M. Karjalainen, and U. K. Laine, "Splitting the Unit Delay: Tools for Fractional Delay Filter Design", *IEEE Signal Processing Magazine*, vol. 13, no. 1, pp. 30-60, Jan. 1996.
3. E. Catmull and R. Rom, "A Class of Local Interpolating Splines", in *Computer Aided Geometric Design*, R. E. Barnhill and R. F. Riesenfeld, Eds. New York: Academic Press, 1974, pp. 317-326.
4. J. O. Smith III, *Physical Audio Signal Processing*, Center for Computer Research in Music and Acoustics (CCRMA), Stanford University, https://ccrma.stanford.edu/~jos/pasp/.
5. J. O. Smith III, *Introduction to Digital Filters with Audio Applications*, CCRMA, Stanford University, https://ccrma.stanford.edu/~jos/filters/.
6. J. Dattorro, "Effect Design, Part 1: Reverberator and Other Filters", *Journal of the Audio Engineering Society*, vol. 45, no. 9, pp. 660-684, Sept. 1997.
7. M. R. Schroeder and B. F. Logan, "'Colorless' Artificial Reverberation", *IRE Transactions on Audio*, vol. AU-9, no. 6, pp. 209-214, Nov. 1961.
