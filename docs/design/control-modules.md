# Control Modules Specification

Small modules that turn one kind of control signal into another: the Slope Detector, the Value Queue, Number to Bits, and Bits to Number.

- **Kind:** living specification.
- **Status:** Agreed, M3 (navigator, 2026-12-08).
- **Decision behind it:** [ADR-0068](../adr/0068-gate-inputs-switch-with-hysteresis.md) (hysteresis), [ADR-0043](../adr/0043-unpatched-means-normalled.md) (normals), [ADR-0072](../adr/0072-math-modules-are-single-purpose.md) (one job per module). No new ADR.
- **Use case and requirements:** NFR-SND-04. Catalogue: MT-ENV-05, MT-LOGIC-08, MT-LOGIC-09.
- **Background:** [Triggers and gates](../learn/triggers-and-gates.md), [Phase and cycles](../learn/phase-and-cycles.md).
- **Prior art:** none named. Each module is designed from its purpose and the sources given in its section.
- **Issues:** [#1009](https://github.com/brylie/LoomDSP/issues/1009).
- **Code:** `crates/kudelma-modules/src/env/slope.rs`, `logic/value_stack.rs`, and `logic/bits.rs`.

## Goal

> An envelope rises and falls, and a Slope Detector opens one gate while it rises and another while it falls, so the attack and the release can each trigger a sound. A Value Queue keeps the last eight notes I played and plays them back newest first. A Counter of eight steps drives Number to Bits, and its three bit gates play a binary rhythm.

## Rules for all modules here

The [rules for M1 modules](p1-modules.md#rules-for-all-modules-here) apply. Gate inputs switch with hysteresis: high above 0.2, low again below 0.1 ([ADR-0068](../adr/0068-gate-inputs-switch-with-hysteresis.md)). Triggers are rising edges. Gate outputs are 0 or 1.

## Slope Detector (MT-ENV-05)

`core.mod.slope`: says whether a signal is rising, falling, or still.

| | |
|---|---|
| Input | `in` (modulation, downmixed, default 0) |
| Outputs | `rising`, `falling`, `still` (gates). `slope` (modulation): how fast the input moves, in units per second |
| Parameters | `threshold`: 0.001 to 100 per second, default 0.1, logarithmic: the slowest change that counts as moving. `smoothing`: 0 to 1 s, default 0.01 s, on the time mapping: how long a change must last to count |
| Panel | A knob for each parameter |

- **The slope** is the backward difference times the sample rate, `(x[n] − x[n−1]) · fs`, the simplest estimate of a derivative (A. V. Oppenheim and R. W. Schafer, *Discrete-Time Signal Processing*, 3rd ed., 2010, on the discrete-time differentiator). It goes through a one-pole low-pass with time constant `smoothing`: `a = exp(−1 / (smoothing · fs))`, and at 0 there is no smoothing. The `slope` output is this smoothed value, held finite (ADR-0037). *Why smoothing:* noise and ripple at audio rate would flip the gates on every sample.
- **The gates** switch with hysteresis, as gate inputs do. `rising` goes high when the slope is above `threshold`, and low again when it falls below half of it. `falling` mirrors it below `−threshold`. `still` is high while neither is. **Exactly one of the three is high on every frame.** *Why:* a patch can use any one of them alone, and the three never disagree.
- **The first frame** has no sample before it, so it is still and the slope is 0. A reset does the same. *Why:* a module added during play must not fire `rising` from a jump out of 0.
- **An input that is not finite** holds the slope and the gates where they are. A slope too large for `f32` holds at the largest finite value ([ADR-0037](../adr/0037-finite-inputs-hold-at-the-largest-finite-value.md)), and Smoothing then brings it back, as from any other step.
- **Face:** time trace (the input faint, the slope bright, the threshold dashed), when that archetype is built ([#951](https://github.com/brylie/LoomDSP/issues/951)).

## Value Queue (MT-LOGIC-08)

`core.logic.value-queue`: stores values and gives them back, oldest first or newest first.

| | |
|---|---|
| Inputs | `in` (modulation, per channel, default 0). `push`, `pop`, and `clear` (gates, downmixed, default 0) |
| Outputs | `out` (modulation): the last value taken. `empty` and `full` (gates) |
| Parameters | `order`: Queue (default, first in first out), Stack (last in first out). `size`: 1 to 64, default 8, a whole number |
| Panel | A select list for `order` and a number for `size` |

- **On each frame, in this order: `clear`, then `pop`, then `push`.** A push stores `in` as it is on that frame. A pop takes the oldest value (Queue) or the newest (Stack) and holds it at `out` until the next pop. *Why pop before push:* a full Queue with one clock on both is then a fixed delay of `size` events, a shift register of values. A Stack with both plays its top and puts the new value in its place.
- **A pop on an empty store changes nothing,** and `out` holds. **A push on a full store is ignored.** `empty` and `full` say which, so a patch can react.
- **Lowering `size` loses nothing.** Values past the new size stay, and pushes are refused until pops bring the count below it. *Why:* a modulated size must not throw away what the player stored.
- **Changing `order`** keeps the values. Only the end that pops changes.
- **`clear`** empties the store and leaves `out` as it was. A new module, or a reset, starts empty with `out` at 0.
- **Memory:** a fixed array of 64 values, made when the module is built, so `process` never allocates. Each stereo side and each voice keeps its own store. A new right side takes the left side's store ([stereo](stereo.md), rule 25).
- **Face:** event lanes, when that archetype is built.

## Number to Bits and Bits to Number (MT-LOGIC-09)

`core.logic.to-bits` and `core.logic.from-bits`: turn a number into one gate per bit, and back.

| | Number to Bits | Bits to Number |
|---|---|---|
| Inputs | `in` (modulation, range 0 to 1, downmixed, default 0) | `bit1` to `bit8` (gates, downmixed, default 0) |
| Outputs | `bit1` to `bit8` (gates) | `out` (modulation, range 0 to 1) |
| Parameters | `bits`: 1 to 8, default 8 | `bits`: 1 to 8, default 8 |
| Displays | `code`: the code sent now, 0 to `2ⁿ − 1` | `code`: the code read now, 0 to `2ⁿ − 1` |
| Panel | The lamp column beside the bit outputs, a number for `bits`, and a readout of `code` under it | The lamp column beside the bit inputs, a number for `bits`, and a readout of `code` under it |

- **The code** of `n` bits is `floor(in × 2ⁿ)`, with `in` clamped to 0 to 1 and the code to `2ⁿ − 1`. `bit1` is the least significant bit. Outputs past `bits` stay at 0. An input that is not finite holds the code.
- **Back:** `out = code / 2ⁿ`, from the bits that are high. Inputs past `bits` are ignored. So the top code reads `1 − 2⁻ⁿ`, never 1, as the full scale of a binary-weighted converter is never reached (P. Horowitz and W. Hill, *The Art of Electronics*, 3rd ed., 2015, chapter 13; K. C. Pohlmann, *Principles of Digital Audio*, 6th ed., 2011, on quantisation).
- *Why 0 to 1 and floor:* a Counter's phase and Selector's `select` are the same "which one of N". A Counter of 8 steps into Number to Bits with 3 bits counts 0 to 7 in binary, and a round trip through both modules gives the input back, rounded down to `n` bits.
- *Why two modules:* each does one job, and its ports read one way ([ADR-0072](../adr/0072-math-modules-are-single-purpose.md)).
- **Face:** the lamp column, lit by a mask ([module faces](module-faces.md#the-lamp-column)). A cell beside each bit port in use, lit while that bit is high: on Number to Bits the bits it sends, on Bits to Number the bits it reads through the gate thresholds (ADR-0068), not a cable's raw level. The bit ports draw no labels; each keeps its name as its hover text. The `code` readout says the same number at once, since a binary picture is quick to see and slow to read. A face's display keeps the module scheduled while nothing is cabled to it ([module faces](module-faces.md), open point 13).

## Acceptance criteria

- [x] Slope Detector: a rising ramp opens `rising`, a falling one `falling`; exactly one gate is high on every frame; hysteresis stops chatter near the threshold; the first frame is still; `slope` is in units per second. Tests: `env::slope_tests`; reference `slope_detector`.
- [x] Value Queue: Queue gives the oldest first and Stack the newest; pop then push on one frame is a shift register; a pop on empty holds; a push on full is ignored; lowering `size` loses nothing; `clear` keeps `out`. Tests: `logic::value_stack_tests`; reference `value_stack`.
- [x] Number to Bits and Bits to Number: a Counter of 8 steps counts in binary; a round trip rounds down to `n` bits; bits past `bits` are 0; the top code reads `1 − 2⁻ⁿ`. Tests: `logic::bits_tests`, `control_modules::a_counter_of_eight_counts_in_binary`; references `to_bits` and `from_bits`.
- [x] Number to Bits and Bits to Number show their code: Number to Bits the code it sends, Bits to Number the code it reads through the gate thresholds, and 0 after a reset. Tests: `logic::bits_tests::number_to_bits_shows_the_code_it_sends`, `bits_to_number_shows_the_code_it_reads`.

## Out of scope

- Gray code and other codes. Bits are plain binary.
- A count output on the Value Queue.
