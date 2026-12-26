# M1 Module Ports and Parameters Specification

The ports, parameters, ranges, defaults, and behaviour of the M1 modules that bring no new engine rules, so each can be built from its catalogue entry without guessing.

- **Kind:** living specification.
- **Status:** Agreed on merge. Each section is ready to build.
- **Decision behind it:** none. It follows [ADR-0007](../adr/0007-polymorphic-signal-model.md) (signals), [ADR-0016](../adr/0016-ports-and-parameters-carry-their-own-text.md) (port and parameter text), and [ADR-0018](../adr/0018-clean-room-module-development.md) (clean room).
- **Use case and requirements:** UC1, FR-LIB-01, FR-LIB-03, FR-LIB-04, FR-LIB-05, FR-LIB-07, FR-MIDI-01, FR-SIG-04.
- **Background:** [Phase and cycles](../learn/phase-and-cycles.md), [How a ladder filter sings](../learn/ladder-filter.md), [Stereo cables, Pan and balance](../learn/stereo-cables.md#pan-and-balance).
- **Prior art:** none named. Every module is designed from its purpose and from published theory (textbooks and papers), cited where it matters.
- **Issues:** [#303](https://github.com/brylie/LoomDSP/issues/303) (Constant), [#173](https://github.com/brylie/LoomDSP/issues/173) (Phase wrap and fold), [#39](https://github.com/brylie/LoomDSP/issues/39) (Compare, Logic, Memory), [#38](https://github.com/brylie/LoomDSP/issues/38) (Mixer, Crossfade, Clamp, Scale), [#1027](https://github.com/brylie/LoomDSP/issues/1027) (Compare's other modes, Remap), [#37](https://github.com/brylie/LoomDSP/issues/37) (Sample and hold, Slew), [#36](https://github.com/brylie/LoomDSP/issues/36) (LFO), [#35](https://github.com/brylie/LoomDSP/issues/35) (Envelope AD), [#34](https://github.com/brylie/LoomDSP/issues/34) (Ladder low-pass), [#33](https://github.com/brylie/LoomDSP/issues/33) (One-pole), [#30](https://github.com/brylie/LoomDSP/issues/30) (Controller input).
- **Code:** `crates/kudelma-modules/src`.

Modules in the clock family (Transport, Clock, Phase Ratio) are in [clock.md](clock.md#modules).

## Goal

> I build the subtractive tutorial patch. I need a gate from a comparison, a slow wobble, a hold, and a filter that sings. Each module has the ports and knobs its name suggests, and the same patch sounds the same at any buffer size.

## Rules for all modules here

1. **Names follow the catalogue, IDs follow the category.** A module ID is `core.<slug>.<name>`, where the slug is the category's from the table in [port and parameter text, Module IDs and categories](port-and-parameter-text.md#module-ids-and-categories) (ADR-0075).
2. **Every port and parameter has a `label` and a one-sentence `description`** ([port and parameter text](port-and-parameter-text.md)). The tables below give names only. Labels are the name in sentence case unless noted.
3. **Parameters that change a value over time are smoothed over 5 ms,** unless the table says otherwise. *Why:* a knob turn must not click (the existing `Constant` and `Depth and Offset` do the same).
4. **A module added with non-default values starts at those values.** See [live patching, rule 7](live-patching.md#rules).
5. **Choices are whole-number parameters with choice names** ([panels](panels.md#choice-names)). The tables list the names in order. A patch file holds the name ([choices go by name](port-and-parameter-text.md#choices-go-by-name)).
6. **Each module follows the [module checklist](../../CONTRIBUTING.md#adding-a-module)** and has a reference test at block sizes 1, 77, and 512.
7. **A result of finite inputs that overflows holds at the largest finite value of its sign** ([ADR-0037](../adr/0037-finite-inputs-hold-at-the-largest-finite-value.md)). This covers Amplifier, Mixer, Crossfade, Depth and Offset, and the four arithmetic modules here. A non-finite input still passes through.

## Constant family (MT-LEVEL-01)

The catalogue type is built as two modules: Constant, for a plain number or a level in decibels, and Pitch Constant. *Why a unit on Constant:* a player who needs a fixed value looks for one Constant, and the text of the value says its unit ([ADR-0109](../adr/0109-one-constant-for-a-number-or-a-level.md)).

| Module | Output | Parameter | Range | Default |
|---|---|---|---|---|
| `core.math.constant` Constant | `out`: the number, or the level as a linear factor | `unit` | Number, Decibels | Number |
| | | `value`, on Number | Offers the [control ranges](control-ranges.md) | 0 |
| | | `level`, on Decibels | -60 to 12 dB, linear mapping in dB | 0 dB |
| `core.pitch.constant` Pitch Constant | `out` (pitch signal): 0.1 per octave. Beside the value the tile reads the pitch as a note name, "E4 +20¢" | `semitones` | -48 to 48 | 0 |

- On Number the output is `value`. On Decibels it is `10^(level/20)`. Pitch output is `semitones / 120`. *Why:* ADR-0007 gives the standard units of cables.
- `value`, `level`, and `semitones` smooth over 5 ms and follow the ordinary [parameter mapping](modulation.md#parameter-mapping).
- **A number and a level are two parameters, not one that changes its meaning.** *Why:* a parameter's range, mapping, and unit are fixed ([descriptor rules](panels.md#module-panels-on-tiles-m1)), so modulation, a MIDI mapping, and a saved file never read a number in the wrong unit.
- **Only the one shown counts.** The other keeps its number and its modulation, and does nothing to the output.
- **A change of `unit` fades** from one result to the other in 5 ms, on a straight line. *Why:* 0 and 0 dB are 0 and 1 at the output, and the step would click.
- **Unit stands in the inspector only,** first, above the value. The tile shows `value` or `level` in one place at one width. *Why:* it is set once, when the Constant is placed, and the value on the tile already says "dB".
- **Level is stored in dB with the linear mapping,** so a drag on it is even in dB and the lowest setting is -60 dB (a factor of 0.001). It stays in dB: the level is the module's result, a number of dB read as written, not a trim on a signal ([saved values](port-and-parameter-text.md#levels-and-saved-values), rule 3). *Why:* a value in dB needs no other mapping to sound right, and a constant has no signal to silence.
- **Ratio is dropped from MT-LEVEL-01.** Nothing says what a ratio outputs, and a ratio is `semitones / 12` through [Convert](https://github.com/brylie/LoomDSP/blob/main/crates/kudelma-modules/src/math.rs) when needed. The catalogue entry changes to match.

## Phase Wrap and Fold (MT-PHASE-08)

One module, `core.phase.wrap`, with a `mode`. *Why one:* both bring any number into 0 to 1, differ only in what happens past the edges, and share a tile ([merge rule](../adr/0017-primitives-traits-and-abstractions.md)).

| | |
|---|---|
| Input | `in` (any signal, default 0) |
| Output | `out` (phase, always in 0 to 1) |
| Parameter | `mode`: 0 Wrap (default), 1 Fold |
| Panel | A number line face, a select list for `mode` |

- **Wrap:** `out = x - floor(x)`. So 1.25 gives 0.25, -0.25 gives 0.75, and exactly 1 gives 0. If the `f32` result rounds to 1, it becomes 0. *Why:* a phase is always in [0, 1) ([clock.md](clock.md#signals-derived-from-the-transport)).
- **Fold:** `t = x - 2 × floor(x / 2)` (so `t` is in [0, 2)), then `out = t` if `t <= 1`, else `2 - t`. So 0 gives 0, 1 gives 1, 1.25 gives 0.75, 2 gives 0, and -0.25 gives 0.25. Fold's range is [0, 1], closed. *Why:* a fold has no wrap point, it turns around, so both edges are reachable values.
- NaN and infinity give 0. *Why:* a phase module must not pass NaN on to oscillators.
- No state, so the output is the same at any block size.

## Gate logic (MT-LOGIC-01 to 03)

Gate inputs go high above 0.2 and low again below 0.1 ([ADR-0068](../adr/0068-gate-inputs-switch-with-hysteresis.md)). Outputs are exactly 0.0 or 1.0.

### Compare `core.logic.compare`

| | |
|---|---|
| Inputs | `a` (default 0), `b` (default 0) |
| Output | `gate` |
| Parameters | `mode`: 0 Above (default), 1 Below, 2 Equal, 3 Window, 4 Rises, 5 Falls. `hysteresis`: 0 to 1, default 0. `width`: 0 to 10, default 0.1, with control ranges 0 to 0.1, 0 to 1 (the default), and 0 to 10, shown in Window only. `threshold`: −10 to 10, default 0, signed, with control ranges −0.1 to 0.1, −1 to 1 (the default), and −10 to 10 |
| Panel | Its [time trace](module-faces.md#the-time-trace) across the top, then a select list for `mode`, and knobs for `threshold`, `hysteresis`, and `width` |

| Mode | `gate` |
|---|---|
| Above | High while `a` is above the level. |
| Below | High while `a` is below the level. |
| Equal | High while `a` is within 0.00001 of the level. |
| Window | High while `a` is within `width` of the level: the level is the centre, and `width` is the half-width. |
| Rises | One pulse, one sample long, on the frame where `a` crosses above the level. |
| Falls | One pulse, one sample long, on the frame where `a` crosses below the level. |

- **The level is `b` plus `threshold`.** Every mode compares `a` with it, so all six speak of one level. With no cable in `b`, the level is `threshold` alone, as `b`'s normal is 0. *Why:* `b` stays a true normal ([ADR-0043](../adr/0043-unpatched-means-normalled.md), rule 2), so a cable plugged into `b` or pulled from it fades in a straight line over 5 ms ([live patching](live-patching.md#rules), rule 9). A straight line crosses `a` only when `a` lies between the old level and the new one, so a plug or a pull never fires a pulse that the levels do not call for. A knob plus a cable is also how a cutoff or a pitch works.
- **`threshold` is not smoothed,** as `hysteresis` and `width` are not, and is read each frame. *Why:* a gliding level moves a crossing later than the knob says.
- **Four tests run on every frame, in every mode:** Above, Below, Equal, and Window. Each keeps its own state with its own hysteresis. The level modes output their own test. Rises fires on the frame where the Above test goes high, and Falls on the frame where the Below test goes high, so both fire at the level and are ready again once `a` is back across the band. *Why:* a mode switch then never looks like an edge, and a noisy crossing gives one pulse, not a burst.
- **Hysteresis** widens a test once it is high, so a noisy signal near the threshold does not chatter. Above stays high until `a` falls `hysteresis` below the level; Below until `a` rises that far above it. Equal and Window stay high until `a` is more than their band plus `hysteresis` from the level, on either side.
- **Equal** has a fixed band of 0.00001 (a tenth of a millivolt at 1.0 = 10 V). *Why:* it is far below a cent of pitch (0.1 / 1200, about 0.00008), and far above the rounding of an `f32` up to about 10, so a step read back from a Counter's phase equals the value typed into a knob. Above about 128, the steps of an `f32` are wider than the band, so Equal there is exact equality.
- **Window's** `width`: a width below 0.00001 counts as 0.00001, so a window is never narrower than Equal. Its knob is linear, with range switches for fine and wide windows ([control ranges](control-ranges.md)).
- **After a reset, the first frame sets all four tests and fires nothing.** *Why:* a Compare patched in while `a` is already above the level must not fire a stray pulse. This differs from `signal::EdgeDetector`, which fires when its input is high on its first frame.
- A modulated `mode` is rounded to the nearest choice and held inside 0 to 5. An assignment's depth is a share of the whole range, so it reaches all six choices.
- The output keeps the name `gate` in every mode, and its description names both behaviours.
- Out of scope: a soft threshold that a signal below it sometimes passes. It is an idea in the [catalogue](../product/module-catalogue.md), not part of this module.
- Background: [triggers and gates](../learn/triggers-and-gates.md#windows-and-crossings). Source: P. Horowitz and W. Hill, *The Art of Electronics*, 3rd ed., Cambridge University Press, 2015, the chapter on comparators (hysteresis and the window comparator).

### Logic `core.logic.logic`

| | |
|---|---|
| Inputs | `a` and `b`, labelled A and B (gates, default 0) |
| Output | `out` |
| Parameters | `mode`: 0 And (default), 1 Or, 2 Xor. `invert`: 0 or 1, default 0 |
| Displays | `inputs`, a Gate mask of A and B (A in bit 0); `out`, a Gate |
| Panel | A select list for `mode`, a toggle; a lamp column beside A and B, and a gate lamp beside Out ([module faces](module-faces.md#the-lamp-column)) |

- **Two inputs** (Agreed: Brylie, 2026-12-24). No library patch or help example joined more than two. To join more gates, chain modules, with `invert` only on the last.
- **Only connected inputs count.** An unconnected input is ignored, not low. *Why:* one input alone must work, for Not. `PortIo::is_connected` reports cables only, which is the point here.
- With no connected input, the result before `invert` is low.
- **One input alone** is that input, in every mode: And, Or, and Xor of one gate are the gate. **Not** is one connected input with `invert` on. Nand, Nor, and Xnor are the three ops with `invert` on.
- **Lamps.** The `inputs` display lights the cell of each connected input that was high at any frame since the last read; an input with no cable never lights, and its cell has no slot. The `out` display lights Out's lamp the same way.

### Memory `core.logic.memory`

| | |
|---|---|
| Inputs | `a`, `b` (default 0) |
| Output | `out` (gate) |
| Parameter | `mode`: 0 Set/Reset (default), 1 Toggle, 2 Data |
| Display value | `state` (a level), drawn as a lamp beside `out` ([A lamp beside one jack](module-faces.md#a-lamp-beside-one-jack)) |

What the inputs mean, and their labels, depend on the mode ([a label that follows a mode](port-and-parameter-text.md#a-label-that-follows-a-mode)):

| Mode | `a` | `b` |
|---|---|---|
| Set/Reset | Set: a rising edge turns `out` on | Reset: a rising edge turns `out` off |
| Toggle | Toggle: a rising edge flips `out` | Reset: a rising edge turns `out` off |
| Data | Data: a gate | Clock: on a rising edge, `out` takes the level of `a` |

- Rising edges use `signal::EdgeDetector`. `out` starts low.
- **Reset wins** when set (or toggle) and reset rise on the same frame. *Why:* a stop signal should never lose to a start signal.
- The state is the same at block sizes 1, 77, and 512, including edges on the first and last frame of a block.
- Switching mode keeps the state. *Why:* changing a setting should not look like an event.
- The latch that cycles through N states is [MT-LOGIC-04](https://github.com/brylie/LoomDSP/issues/175), a counter, in M3.

## Arithmetic (MT-MATH-01)

Four modules, each with inputs `a` and `b` and an output `out`, and no parameter ([ADR-0072](../adr/0072-math-modules-are-single-purpose.md)).

| Module | `out` | `b` with no cable |
|---|---|---|
| Add `core.math.add` | `a + b` | 0 |
| Subtract `core.math.subtract` | `a − b` | 0 |
| Multiply `core.math.multiply` | `a × b` | 1 |
| Divide `core.math.divide` | `a ÷ b`, or 0 while `b` is within 1e-9 of zero | 1 |

- **Each does its arithmetic and nothing else.** A fixed scale or offset is Depth and Offset, below. Loudness is the Amplifier. A parameter's depth is its [modulation assignment](modulation.md). *Why:* a gain or an offset inside an arithmetic module would be a second copy of each of these, and it leads patches to use Multiply for loudness.
- `a` with no cable reads 0, so each module is useful with one cable: Multiply with only `a` passes it, and Add with only `a` passes it.
- A result of finite inputs that overflows holds at the largest finite value (rule 7). Divide's guard near zero keeps infinity off the cable: a guard, not a scale.
- **`a` and `b` run per channel** ([stereo](stereo.md), rule 4). A stereo cable into either input keeps its two sides: Add sums two stereo mixes side by side, and Subtract removes one part of a mix from the same side. *Why:* these modules carry audio as often as control, and a downmix would fold a mix to mono with no sign on the tile.
- **Panels are small.** Add and Subtract show their [number line](module-faces.md#the-number-line) only, Divide its number line with its two counts, and Multiply its [time trace](module-faces.md#the-time-trace), A faint, B dashed on the same scale, and the product bright.

## Mixing and shaping (MT-MIX-01, MT-MIX-02, MT-LEVEL-02, MT-LEVEL-03, MT-LEVEL-05)

### Amplifier `core.level.amplifier`

| | |
|---|---|
| Inputs | `in` (audio, per channel, default 0), `level` (default 1) |
| Output | `out` |
| Parameters | `gain`: 0 to 2, default 1, shown in dB, smoothed over 5 ms. `response`: 0 Linear (default), 1 Exponential |
| Panel | A two-way box for `response`, a knob for `gain` |

- `out = in × curve(level) × gain`. Loudness lives here ([ADR-0072](../adr/0072-math-modules-are-single-purpose.md)).
- **The curve.** A level below 0 counts as 0, which is silence in both responses. From 0 to 1, Linear is the level itself, and Exponential runs over 60 dB: level 1 is 0 dB, level 0.5 is −30 dB.
- **Above 1 both responses are linear:** the curve is the level, so a level of 2 doubles the signal. *Why:* an envelope plus velocity, or plus an LFO, passes 1 in ordinary patches. The exponential formula would go on rising 6 dB for each 0.1 there, up to 60 dB at level 2. Linear above 1 meets both curves at 1 with no step, and the output limiter is not the only guard.
- A result of a finite input that overflows holds at the largest finite value (rule 7).

### Mixer `core.mix.mixer`

| | |
|---|---|
| Inputs | `in1` to `in4` (default 0) |
| Output | `out` |
| Parameters | `level1` to `level4`: 0 to 2, default 1. `mute1` to `mute4`: 0 or 1, default 0. `solo1` to `solo4`: 0 or 1, default 0 |
| Panel | The Levels face ([module faces](module-faces.md#the-levels-face)): four strips, each a fader whose slot is its input's meter, over a two-state button M (mute) and a two-state button S (solo), and the output's meter at the right. 15 × 12 |

- `out = sum(in_n × level_n × heard_n)`. Level and the heard state are smoothed together over 5 ms, so a mute or a solo fades. *Why:* a hard mute clicks on stage.
- **Solo** (Brylie, 2026-12-18: "quick solo as well as mute"). While any strip is soloed, only soloed strips are heard. Mute wins over solo: a strip both soloed and muted is silent, and still counts as a solo, so the other strips stay silent too. So `heard_n = !mute_n && (solo_n || no strip is soloed)` (`mix::strip_heard`, which the face uses too, so a dark slot never disagrees with the sound). This is the usual rule of a mixing desk's solo-in-place, applied to the strip's sum only: there is no separate listen bus. A modulated solo counts from 0.5 up, as a mute does, and NaN counts as off.
- Four inputs, as the tile stays small. A bigger mix is two mixers in a row. For pan, use the [Stereo Mixer](#stereo-mixer-coremixstereo); the two share their strips (level, mute, the open state, and the sum) in code.
- Inputs keep their channel count ([stereo](stereo.md)): each is summed per channel.

### Stereo Mixer `core.mix.stereo`

| | |
|---|---|
| Inputs | `in1` to `in4`, `Stereo` (default 0) |
| Output | `out`, `Stereo` |
| Parameters | `level1` to `level4`, `mute1` to `mute4`, and `solo1` to `solo4`, as on the Mixer. `pan1` to `pan4`: −1 (left) to 1 (right), default 0, read as "L 40%", "Centre", and "R 40%", smoothed over 5 ms. *Why letters:* a focused knob shows its value whole in its 3 units, and "Right 100%" does not fit. A screen reader says the same text, as there is no separate spoken value. A player may type the side as its letter or its word: "L 40" and "Left 40" are the same |
| Panel | The Mixer's strips with a pan bar on top, a horizontal fader 3 units wide with no caption, so a strip reads top to bottom: pan, fader, number, M, S. The output's meter shows both sides. M and S have no caption; a screen reader names each control with its strip, "Pan 1", "Mute 1", and "Solo 1". 15 × 14 |

- **The Mixer with a pan on each strip.** Level, mute, and solo work as on the Mixer, with the same sum (rule 7). A search for "mixer" in the browser shows both, and each description points to the other. *Why a second module:* a pan needs a stereo output, and a `Stereo` port is never copied ([stereo](stereo.md), rule 5). A stereo output on the Mixer would make everything after every Mixer run twice, in every patch that has one. Every port here is `Stereo`, so nothing is copied, and a mono cable into a `Stereo` input costs nothing (rule 12). It runs per voice, as any module does ([polyphony](polyphony.md), rule 4).
- **A mono cable is panned** with the constant-power law: `left = cos θ`, `right = sin θ`, `θ = (pan + 1)·π/4` (C. Roads, *The Computer Music Tutorial*, MIT Press, 1996; U. Zölzer (ed.), *DAFX*, 2nd ed., Wiley, 2011; `kudelma_dsp::blend::pan`). At the centre each side is −3 dB, so a centred mono source is 3 dB quieter than through the Mixer. *Why constant power:* a sound panned across keeps its loudness, where a linear law dips 3 dB at the centre. In a mono downmix, the mean of the two sides ([stereo](stereo.md), rule 11), a centred source then sits 3 dB above a hard-panned one.
- **A stereo cable is balanced.** At the centre both sides pass at unity. Turned right, the left side falls by `cos(pan·π/2)` and the right stays at unity; turned left is the mirror (`kudelma_dsp::blend::balance`, from first principles). *Why it differs from the pan* ([Pan and balance](../learn/stereo-cables.md#pan-and-balance)): a stereo source already has its image, and the pan law would take 3 dB off both sides of a centred stereo return. The pan knob's hover text says so: "Pan for a mono cable, balance for a stereo cable."
- **Telling the widths apart.** The module asks `PortIo::is_stereo_input` ([stereo](stereo.md), rule 18). When a cable's width changes, each side's gain glides from one law to the other with the input's 5 ms cable fade, with the same one-pole smoothing as the levels, so it is 99.3% of the way at the fade's end. A patch that opens with a stereo cable starts as a balance, with no glide.
- **The pan glides as a position** over 5 ms, and the gains are taken from it, so a pan sweep keeps the law at every step. The pans and the levels report their glide (`param_glide`).

### Crossfade `core.mix.crossfade`

| | |
|---|---|
| Inputs | `a`, `b` (default 0) |
| Output | `out` |
| Parameters | `mix`: 0 to 1, default 0.5. `curve`: 0 Equal power, 1 Linear (default) |
| Panel | A horizontal fader, and a select list for `curve` |

- `mix` 0 is all `a`, 1 is all `b`. A [modulation assignment](modulation.md) can drive `mix`, so there is no `mix` input.
- **Equal power:** `out = a × cos(mix × π/2) + b × sin(mix × π/2)`. **Linear:** `a × (1 - mix) + b × mix`.
- *Why Linear by default:* most crossfades blend a sound with its own processed copy: a dry sound and an effect, or a tremolo's depth. Two related signals add in amplitude, so Linear keeps their level, and equal power rises by up to 3 dB in the middle. At mix 0 and 1 both laws pass a cable unchanged.
- *When equal power is right:* two unrelated sounds, or a dry sound and a long echo, add in power, so a linear blend dips by 3 dB in the middle.

### Clamp `core.level.clamp`

| | |
|---|---|
| Input | `in` |
| Output | `out` |
| Parameters | `low`, `high`: both −10 to 10 and offer the [control ranges](control-ranges.md). Defaults −1 and 1 |

- `out` is `in` limited to the range between the two limits.
- **If `low` is above `high`, the limits swap.** *Why:* silence or a stuck value would be a bad surprise, and a modulated limit can cross the other.
- NaN becomes 0 before clamping. *Why:* Clamp is the tool for making a signal safe.

### Depth and Offset `core.level.depth-offset`

| | |
|---|---|
| Input | `in` |
| Output | `out` |
| Parameters | `depth`: −10 to 10, default 1. `offset`: −10 to 10, default 0. Both are smoothed over 5 ms and offer Depth and Offset's [control ranges](control-ranges.md), starting on −1 to 1 |
| Panel | Its number line face with two rulers, 11 by 3 grid units, and the two knobs under it: a tile 11 by 6, compact beside the modules that shape sound (Brylie, 2026-12-06) |

- `out = in × depth + offset`. A depth of −1 inverts. Bipolar to unipolar is depth 0.5 with offset 0.5.
- **Depth and Offset is the attenuverter** ([ADR-0072](../adr/0072-math-modules-are-single-purpose.md)). A fixed depth before a cable input, or a flip, is a Depth and Offset. Loudness is the Amplifier, and a parameter's own depth is its modulation assignment.
- **The depth reaches 10** on a wider range, so a signal can be raised, not only lowered. On the default range, −1 to 1, the knob is an attenuverter: left flips the signal, the middle silences it, right passes it.
- **The offset is in the input's unit:** on a pitch, 0.1 is one octave.
- A result of a finite input that overflows holds at the largest finite value (rule 7). A non-finite input follows IEEE rules.
- Mapping one range onto another is Remap, below. Depth and Offset's description says so, and the module browser searches descriptions, so "range" and "map" find Remap.

### Remap `core.level.remap`

| | |
|---|---|
| Input | `in` |
| Output | `out` |
| Parameters | `in_low`, `in_high`, `out_low`, `out_high`: each −10 to 10, offering the control ranges, smoothed over 5 ms. Defaults −1, 1, 0, 1 |
| Panel | Its number line face, with the four numbers under it |

- **The map** takes `in_low` to `out_low` and `in_high` to `out_high`, in a straight line: `out = out_low + ((in − in_low) × (out_high − out_low)) / (in_high − in_low)`. With the defaults (minus 1 to 1 onto 0 to 1) it turns a bipolar signal into a unipolar one. *Why a module of its own:* a range is set by its ends, and Scale by a factor and an offset. Mapping minus 1 to 1 onto 0 to 10 with Depth and Offset means working out a depth of 5 and an offset of 5. Four range ends are a different tile from a factor and an offset.
- **Crossed ends flip the signal.** `out_low` above `out_high`, or `in_low` above `in_high`, inverts the map.
- **No clipping.** An input outside the input range maps past the output range. Clamp limits a signal, and cables are never clipped (ADR-0007).
- **An input range of zero width** (`in_low` equals `in_high`) gives `out_low` for every finite input. Close to zero width, the map is very steep, and a result that overflows holds at the largest finite value of its sign (rule 7). So when a smoothed `in_low` slides across `in_high`, a finite input gives a finite output on every frame.
- **The product is taken before the division**, so finite inputs never give NaN, even at a width too small for a normal `f32`. A non-finite input follows IEEE rules: NaN gives NaN, and an infinite input gives an infinity of the map's sign, or NaN where the map is flat (`out_low` equals `out_high`, or zero width).
- **Its face** is a number line with two rulers on one scale and a band on each: the input's from `in_low` to `in_high` above, and the output's from `out_low` to `out_high` below ([module faces](module-faces.md#the-number-line)). Each of the four ends is a handle to drag. The input's dot and the output's sit on their rulers, with a line between them. *Why one scale:* a wider band below then means a stronger signal, and a dragged end does not move its own ruler.

## Sample and Hold, and Slew (MT-RAND-02, MT-LEVEL-04)

### Sample and Hold `core.mod.sample-hold`

| | |
|---|---|
| Inputs | `in` (default 0), `trigger` (default 0) |
| Output | `out` |
| Parameter | `mode`: 0 Sample (default), 1 Track |
| Panel | Its [time trace](module-faces.md#the-time-trace) across the top, and a select list for `mode` centred under it |

- **The mode is a setting,** not chosen by what is patched. *Why:* `is_connected` reports cables only, and a module that picks its behaviour from the cables would change when a cable is removed, which is hard to see.
- **Sample:** on a rising edge of `trigger`, `out` takes the value of `in` on the same frame, then holds. **Track:** while `trigger` is high, `out` follows `in`; when it goes low, `out` holds.
- `out` starts at 0. The held value is the same at block sizes 1, 77, and 512.
- With a noise source on `in`, this is the classic stepped random signal.

### Slew `core.level.slew`

| | |
|---|---|
| Input | `in` |
| Output | `out` |
| Parameters | `rise` and `fall`: 0.0005 to 10 s, logarithmic, default 0.05 s |

- **The time is per unit of change:** `rise` is the time to go up by 1.0, `fall` the time to go down by 1.0. The output moves toward `in` at a constant rate of `1 / time` per second, and stops on arrival. *Why:* cables have no fixed range ([port ranges](port-ranges.md)), so "the full range" has no meaning. Per unit means the same on every signal, and a pitch glide of one octave (0.1) takes a tenth of `rise`.
- The first frame after the module is created or reset sets `out` to `in`, with no ramp. *Why:* a new slew must not sweep from 0.
- Per-sample, so block size changes nothing.

## LFO (MT-MOD-01)

`core.mod.lfo`: a slow periodic signal, at a rate, over minutes to days, or a note length at the tempo.

| | |
|---|---|
| Inputs | `phase` (phase, default the module's own phase), `reset` (gate, default 0, downmixed) |
| Outputs | `out` (bipolar, −1 to 1 at the default `amount` and `offset`; the Wavetable shape plays its table as stored, which can pass 1), `out90`, `out180`, and `out270` (the same wave a quarter, a half, and three quarters of a cycle ahead; labels "Out +90°", "Out +180°", and "Out +270°"), `phase` (the 0 to 1 phase being used) |
| Parameters | `rate_mode` ("Rate mode"): 0 Hertz (default), 1 Time, 2 Notes. `rate`: 0.01 to 50 Hz, logarithmic, default 1. `time` ("Time"): how long one wave lasts, 1 minute to 7 days, logarithmic, default 10 min. `note` ("Note length"): one of the Clock's 24 note lengths, straight, dotted, or triplet, default 1 bar. `cycles`: whole number 1 to 16, default 1. `start` ("Start"): where in its cycle the wave begins, 0% to 100% (saved 0 to 1), default 0. `shape`: 0 Sine (default), 1 Triangle, 2 Ramp up, 3 Ramp down, 4 Square, 5 Wavetable ([wavetables](wavetables.md#the-lfos-wavetable-shape)). With Wavetable come a `table` slot and a `position` knob, 0 to 1, default 0, shown only for this shape. `amount`: −1 to 1, default 1. `offset`: −1 to 1, default 0. `skew`: −100% to +100% (saved −1 to 1), default 0, its arc from 0 |
| Panel | 20 × 12. A [Waveform face](module-faces.md#the-waveform-face) across the top, 20 × 6, with handles for `offset`, `amount`, and `skew`; under it, what is set: a select list each for `rate_mode` (5 units), `note` (7, in Notes only), and `shape` (8, as each shape has its icon before its name), so "4 bars triplet" and "Ramp down" are not cut; then what is played, one row of value boxes, each with a symbol: `rate`, `time`, or `cycles`, one of them shown at a time in one place ([a shared place](panels.md#a-shared-place)), `amount`, `offset`, `skew`, and, with the Wavetable shape only, `position`. The first place is 6 units wide, so "23 h 59 min" is not cut, Skew 4, so "+100%" keeps its unit, Position 4, so the row fills the panel, and the others 3. *Why the first place always says how fast:* a control that hides there would make Amount, Offset, and Skew slide when the mode changes, and those are the knobs a player turns |

- **Hertz:** an internal phase moves at `rate` waves a second while `phase` has no cable. **Time:** it moves at one wave per `time`. **Notes:** the phase follows the transport, `cycles` waves over each `note`, so the used phase is `fract(p × cycles)`, with `p` the place in the note length ([clock](clock.md#signals-derived-from-the-transport)). At 1 bar `p` is the bar phase, bit for bit. A whole `cycles` keeps the wave continuous where the note length starts again. *Why Cycles beside a note length:* the list has no 5 or 7 waves to a bar.
- **Time is for waves too slow for hertz** ("0.0000116 Hz" is one wave a day). Its values read in minutes, hours, and days, "3 h 20 min" ([one format for times](module-faces.md#the-taps-face)). It is a choice on the LFO and no module of its own, since the shapes, Amount, Skew, Reset, the outputs, and the face are the same (ADR-0081). `time` is not smoothed: a new time changes how fast the phase moves, never where it is.
- **A very slow wave keeps its time.** The phase is an `f64`. At 192 kHz it drifts at most 0.1 s in a wave of a day and 4 s in one of 7 days, less than an audio clock 50 parts per million off, which is 4.3 s off after a day (`a_very_slow_wave_keeps_its_time`). The outputs round to `f32` last, so a sine of a day moves in steps no larger than the least step an `f32` has near 1 (`a_wave_of_a_day_moves_in_tiny_steps`).
- **The `phase` output never reads 1.** It is held at the last `f32` below 1. *Why:* before a wave of a day wraps, the nearest `f32` is 1 for some milliseconds, and 1 is no place in the cycle (`the_phase_of_a_wave_of_a_day_stays_below_one`).
- **A cable in `phase` drives the LFO in every mode** ([ADR-0066](../adr/0066-a-patched-phase-cable-always-wins.md)). The used phase is then `fract(phase × cycles)`, until a **Reset** moves its start, and `rate`, `time`, and `note` are ignored. The mode picks the source only while `phase` is unplugged. A voice past a narrower cable counts as unplugged. *Why:* a patched jack always does something, as a normalled jack does, so phase follows one rule on every module.
- **There is no Clock input.** Another clock goes through Clock to Phase into `phase`. *Why:* a phase cable already carries both the tempo and the place in the cycle, so a second jack would say the same thing.
- **The own phase goes on from the last phase used.** While the LFO follows a phase, in Notes or by a cable, its own phase holds the phase it last used. Pulling the cable in Hertz or Time, or switching from Notes to one of them, continues the wave from there, with no jump, and so does a change between Hertz and Time. A change to Notes, or of the note length, goes to the place in the bar. *Why:* as when Euclidean rhythm changes its source, the module goes on from where it is ([P2 modules](p2-modules.md#euclidean-rhythm-mt-gate-02)).
- In Notes with nothing connected, the output holds when the transport stops. Hertz and Time keep running.
- **What an unplugged `phase` plays** shows in the inspector, in the port's hover text, and to a screen reader, by the mode: "Not connected, runs at its own rate." in Hertz, "Not connected, runs over its own time." in Time, and "Not connected, follows the tempo." in Notes. *Why:* the words name what plays now, not only the port's default.
- **What a cable does** shows in the same three places: the port says "Connected, drives the module in every mode.", and the `rate_mode`, `rate`, `time`, `note`, and `start` rows say "Not used while a phase cable is connected". *Why:* a player who sees a Rate knob would otherwise not know why the knob does nothing.
- **`cycles` shows on the tile in Notes only** (ADR-0030), as `rate` shows in Hertz only and `time` in Time only. A cable in every mode applies `cycles`; the inspector lists it in every mode. *Why:* which controls show follows the stored mode, which cannot see a cable, and showing `cycles` in Hertz would put a dead knob on every unplugged LFO.
- **Shapes** are at their middle at phase 0. The sine, the triangle, and ramp up rise through 0 there, ramp down falls through it, and the square jumps up, so a sine and a triangle line up. The built-in wavetables follow the same rule ([wavetables](wavetables.md#built-in-tables), rule 18): sine `sin(2πp)`; triangle `1 − 4·|fract(p + 0.25) − 0.5|`; ramp up `2·fract(p + 0.5) − 1`; ramp down is its negation; square is +1 for `p < 0.5` and −1 after.
- `out90`, `out180`, and `out270` are the same shape at `fract(p + 0.25)`, `fract(p + 0.5)`, and `fract(p + 0.75)`. A sine on `out` and `out90` into an XY scope draws a circle. The four quarters drive a quadrature pan or a four-voice chorus. With `skew` at 0, for the sine, the triangle, and the square, `out180` is `out` inverted; for the ramps, or with a skew, it is not, so it is an output of its own. *Why quarters only:* any other offset is Phase Shift between a phase and the LFO's `phase` input, so the LFO has no phase offset control; its `offset` moves the level, not the phase ([Phase and cycles](../learn/phase-and-cycles.md#restarting-and-spreading-a-cycle)).
- **Amount and Offset** set the level of the four wave outputs: each is `amount × wave + offset`. A negative `amount` turns the wave upside down, and 0 leaves a flat line at `offset`. The main use is a 0 to 1 LFO: `amount` 0.5 and `offset` 0.5, with no other module after it. Labels "Amount" and "Offset". The `phase` output does not change: it stays the 0 to 1 phase being used. *Why not the phase:* the phase drives other modules' cycles, and a scaled phase would no longer wrap at 1.
- **Skew** (Brylie's decision, 2026-12-18) moves where the peak falls in the cycle. 0% is even. Below 0 the wave rises faster and falls slower, above 0 the reverse. Label "Skew", read as a percent.
  - **One rule for every shape.** The phase is bent in two straight lines (`kudelma_dsp::phase::warp::skew_at_corner`, the bend the Clock's swing uses), in a cycle that starts where the shape begins to rise from its lowest point: the trough at phase 0.75 for the sine and the triangle, the rising edge at phase 0 for the square, the jump at phase 0.5 for the ramps, and the frame's phase 0 for the Wavetable shape. That cycle's half-way point moves to `0.5 + 0.5 × skew`, and the shape is read through the bent phase (`SlowWave::skewed`). So the sine's and the triangle's peak moves while the trough stays put, a triangle at +100% becomes a rising ramp and at −100% a falling one, a square becomes a pulse high for `0.5 + 0.5 × skew` of the cycle, and a ramp rises in two slopes. *Why from the lowest point:* bent from phase 0, a sine and a triangle would only trade the widths of their two halves, and the peak would not move.
  - `out90`, `out180`, and `out270` read the same bent wave at their quarters, so they stay copies of `out`. The `phase` output is not bent.
  - **The limit.** While the wave runs at its own rate, the shorter part of the bent cycle never lasts less than 0.5 ms, its length at 95% and the top rate, 50 Hz. In Hertz and Time with no phase cable the largest skew is `1 − rate / 1000 Hz`, with the rate one wave per `time` in Time: 95% at 50 Hz, 99.9% at 1 Hz. While a phase drives the LFO, in Notes or by a cable, it knows no rate, so the limit is 95%, and the part can be shorter under a source faster than 50 Hz. *Why:* an edge of one sample clicks; a slope of 0.5 ms does not, and at slow rates ±100% is a real ramp.
  - It holds no state, gives the same output at every block size, glides over 5 ms as `amount` does, and reports its glide (ADR-0022). At exactly 0 the wave is read unbent, bit for bit, so a patch saved before Skew loads at 0% and plays as it did.
- **Nothing is clamped.** An `offset` that pushes the wave past ±1 leaves it there, as every cable carries any value (ADR-0007). *Why:* a clamp would bend the wave into a shape the player did not choose. Folding or clipping a wave is the job of a shaper after the LFO.
- **Amount and Offset both glide** over 5 ms, as `rate` does, so a turn of either knob makes no step. Each reports its glide (ADR-0022). The defaults give the same values as the wave without them, so a patch made before them plays as it did.
- **The face** draws one cycle of the wave the outputs give, with `amount`, `offset`, and `skew`, on a −1 to 1 axis, with a dot at the phase now (the `phase_now` display value). Any part past ±1 is cut at the edge of the well. The Wavetable shape is drawn from its table. While a cable drives `phase`, the face draws the cycle the LFO really played instead ([module faces](module-faces.md#the-waveform-face)).
- **Reset.** A rising edge on `reset` (ADR-0068 thresholds) restarts the wave in every mode. All four outputs read their quarters from the wave's beginning on that frame: from Start in Hertz and Time, and from phase 0 while the LFO follows a phase. The jump is not smoothed: a reset is meant to be heard as a restart, and a Slew after the LFO softens it. A high on the first frame counts as an edge, as the Phase Generator's does ([P2 modules](p2-modules.md)). The input is read on every frame in every mode, so a gate held high across a change of mode, or across a pulled phase cable, does not reset again: the wave runs on from the last phase it used. Each voice has its own edge and phase, so a polyphonic gate restarts each voice's LFO on its own note.
  - **While the LFO follows a phase,** in Notes or by a cable, the used phase is `fract((phase − origin) × cycles)`. `origin` is the input's place in its cycle at the last reset, from 0 up to 1, and 0 before the first. *Why inside one cycle:* a huge value on the cable would otherwise swallow every later phase, and the wave would stand still. So the wave starts at the reset and goes on at its source's speed. The source does not move, nor does anything else that reads it. With no reset the output is `fract(phase × cycles)`, bit for bit. A reset on a frame whose phase is not finite sets `origin` to 0.
  - **`origin` goes back to 0 when the LFO follows something else:** a cable goes in or out, or the mode or the note length changes with no cable. Turning `rate_mode` under a cable changes nothing, because the cable plays in every mode.
  - **Back in line with the bar.** With no cable, `origin` also goes back to 0 when the transport jumps: a return to bar 1, a new time signature, or a new song position. *Why:* a song that starts from the top then sounds the same each time. The bar phase jumps on that frame anyway, so this adds no click of its own. With a cable, only a reset or a new source moves `origin`, because the cable may not come from the transport.
  - *Why it works while following:* each note can then start the wave from the same place at a speed that fits the tempo, with one cable.
- Shapes 0 to 4 are not band-limited. *Why:* an LFO is slow. For audio rate use the oscillators. The Wavetable shape uses the band-limited reader of the oscillator ([wavetables](wavetables.md)), which at LFO rates plays the table as stored.
- **Start says where a wave of its own begins,** in Hertz and Time: when the patch opens, when the module is added, when the audio device changes, and at a **Reset** (`a_wave_of_its_own_begins_at_start`). The patch saves it as any setting, so the same patch always starts the same. *Why:* a wave of a day may have to begin at a chosen place, and 0 alone gives only its beginning.
  - **Turning it does not move a wave that runs.** It is read when the wave next begins. *Why:* a turn of the knob would otherwise make the wave jump (`a_turn_of_start_does_not_move_the_wave`).
  - **While the LFO follows a phase,** in Notes or by a cable, the place comes from outside and Start does nothing (`start_does_nothing_while_the_wave_follows`). A schedule swap goes on exactly where the wave is.
  - **It is in the inspector only.** *Why:* it is set once, not played.
  - **Set to now** is a small button on its row. It copies the place the wave is in into Start, as one undo step, and the status bar says "Start set to 37%". A screen reader hears "Set to now, Start", so the name holds the words on the button (WCAG 2.2, SC 2.5.3). It is there while Start is in use, so not in Notes and not with a cable in `phase` (`set_to_now_copies_the_waves_place_into_start`). With more than one voice it copies the first voice's place. *Why a button and not every save:* a file would otherwise change only by being played.
- Its output is the same at any block size: the phase is advanced one sample at a time in `f64`.
- **Panic leaves a wave in Time where it is** ([panic](panic.md)). In Hertz it begins again at Start. *Why:* an LFO is not what makes a player press Panic, and a wave of a day sent back to its beginning is a long loss. `reset()` goes by the rate mode of the last frame played, with modulation, so a new module begins at Start (`panic_goes_by_the_rate_mode_that_plays`). The controller's reset of one module makes the same call, so it does not start a wave in Time again either; the Reset input does (`panic_leaves_a_wave_in_time_where_it_is`).
- **Spread** (TR-04) is no control on the LFO. Each voice gets its own phase by a route: LFO A in Hertz, its `phase` output into Phase Shift's `phase`; MIDI Note's `gate` into Voice Spread in Series mode, into Phase Shift's `offset`; Phase Shift's output into LFO B's `phase`. For N voices 1/N of a cycle apart, Voice Spread's `amount` is (N − 1)/N, because Series steps from 0 up to the amount. *Why the gate:* Voice Spread needs a cable of N voices to know N, and a gate adds 0 or a whole cycle, which moves no phase. The `phase` input's hover text points to this route, and the example patch `lfo-phase-spread.ron` is built from it, with 8 voices and an amount of 0.875 ([Phase and cycles](../learn/phase-and-cycles.md#restarting-and-spreading-a-cycle)). It spreads voices, not the two sides of a stereo pair.
- The shape source trait from the catalogue is not built in M1.

## Envelope (MT-ENV-01)

The Envelope, `core.mod.envelope`, has its own specification: [Envelope](envelope.md). It covers its three modes (ADSR, AD, and AR), its six stages with delay and hold, its loop, its curve, and what happens when the mode changes while it plays.

## Filters (MT-FILTER-02, MT-FILTER-03)

Both follow `core.filter.multimode`: an `in` port, a `cutoff` input in pitch units added to the `cutoff` parameter (so the cable and a knob combine), cutoff in Hz, logarithmic, smoothed over 10 ms. The ladder spans 20 to 20000 Hz. The one-pole goes down to 1 Hz, for smoothing. All three have a `pitch` input, a `key_track` switch, and a `key_track_amount` ([Key track](filters.md#key-track)).

### Multimode Filter resonance `core.filter.multimode`

- **Resonance steps the Q evenly in its logarithm.** The damping is `k = 2 × 100^(−resonance)` and `Q = 1/k`, so Q runs from 0.5 at 0 to 50 at 1, and each tenth of the knob multiplies Q by the same amount (about 1.58). *Why:* a straight line in `k` packed most of the audible change into the last tenth of the knob (module audit, A-19).
- **The default 0.2 gives a small peak:** Q ≈ 1.26, so the low-pass is 1.98 dB up at the cutoff and peaks 2.73 dB up just below it.
- The Multimode is at version 2 for this change. An old patch's resonance converts as `r_new = log10(2 / (2 − 1.98 r_old)) / 2`, which keeps its Q ([ADR-0076](../adr/0076-level-names-saved-values-and-parameter-jacks.md)).

### Gentle Filter `core.filter.gentle`

| | |
|---|---|
| Input | `in`, `cutoff` (pitch, default 0) |
| Outputs | `low_pass`, `high_pass` |
| Parameter | `cutoff`: 1 to 20000 Hz, logarithmic, default 1000 |

- First order, 6 dB per octave. `high_pass = in − low_pass`.
- **The cutoff is smoothed like the Multimode Filter, and the coefficient follows the smoothed value each sample.** *Why:* one rule for every filter. A cable into `cutoff` is applied per sample.
- At the cutoff frequency both outputs are 3 dB down (the −3 dB test, at 100 Hz, 1 kHz, and 10 kHz).

### Ladder low-pass `core.filter.ladder`

| | |
|---|---|
| Input | `in`, `cutoff` (pitch, default 0) |
| Output | `out` |
| Parameters | `cutoff`: 20 to 20000 Hz, logarithmic, default 1000. `resonance`: 0 to 1, default 0.2. `drive`: 0 to 1, default 0. `slope`: a choice, 0 12 dB, 1 18 dB, 2 24 dB (default) |
| Panel | A response curve face, a select list for `slope`, a switch for `key_track`, knobs for the rest |

- **One module with a slope setting, not several modules.** The slope picks how many one-pole stages sit in the loop: 2, 3, or 4. *Why:* a player who wants a gentler filter should not have to swap modules, and the stages are the same code. The 6 dB slope is the [one-pole filter](#gentle-filter-corefiltergentle), which has no resonance.
- Cascaded one-pole low-pass stages with feedback from the last stage of the chosen length back to the input. `out` is that last stage.
- **Resonance scales the feedback gain `k`.** `k = resonance × k_max`, with `k_max` 4.2 at 24 dB, 8.4 at 18 dB, and 8 at 12 dB. *Why:* for N identical stages, the loop reaches self-oscillation when `(1 + s)^N = -k` has a root on the imaginary axis. That is `k = 4` for N = 4 (at the cutoff) and `k = 8` for N = 3 (at 1.7 times the cutoff). The 24 and 18 dB values are 5% above those limits, so at `resonance` 1 those slopes do self-oscillate: at the limit itself the loop only keeps an oscillation that is already there, and the tanh pulls it below, so it dies away. Two stages never reach it: at `k = 8` the 12 dB slope has a peak of about +4 dB, which is a strong resonance but not a whistle.
- **No gain compensation.** The low end thins as resonance rises, as on a classic ladder. *Why:* it is part of the character the catalogue entry describes. A player who wants the level kept raises `drive` or follows the filter with an amplifier.
- A saturating curve (tanh) sits in the feedback path: the loop input is `drive gain × in − k × tanh(out)`. `drive` scales the input into the first stage by a gain from 1 to 8 (0 to +18 dB), even in dB: 0 is clean, 1 pushes the loop hard. *Why:* saturation limits the self-oscillation to a stable level and gives the sound its character.
- **The loop has no unit delay** (zero-delay feedback). Each stage is a trapezoidal one-pole, so the loop is solved for its input each sample. The tanh is replaced by its secant through the origin at the last output, so the solve stays one division and can only lower the loop gain. *Why:* a unit delay in the loop moves the peak away from the cutoff at high frequencies and changes the self-oscillation limits.
- **Changing `slope` while playing** keeps the stage states and does not reset them. A stage that was not in the loop keeps running. The output of the old tap and the output of the new tap crossfade over 10 ms. During the crossfade the feedback gain is `resonance × min(old k_max, new k_max)`, so neither loop goes past its own self-oscillation limit. The gain never jumps: when the new `k_max` is lower, the gain first moves down to it over up to 10 ms with only the old tap heard, and then the taps crossfade. When it is higher, the taps crossfade first and the gain then moves up over up to 10 ms. *Why:* a live switch must not click, restart the sound, or burst into oscillation. Moving the tap at once while `k_max` ramps would let the 4-stage loop run with `k` above 4 for part of the 10 ms, for example when going from 18 dB to 24 dB. A jump in the gain is a jump in the output, so it would click.
- Designed from published theory only (ADR-0018): Stilson and Smith, "Analyzing the Moog VCF with Considerations for Digital Implementation" (1996), and V. Zavalishin, "The Art of VA Filter Design", revision 2.1.2, 2020 (stage and feedback topology, zero-delay form). Cite them in the code and the pull request.
- **Stability.** The cutoff is clamped to 0.45 of the sample rate. NaN and infinity in the input give 0 and clear the stage state. No allocation.
- No oversampling in M1, so heavy drive can alias. The catalogue's Quality trait is the place for it later.

## Controller input (MT-IO-04)

`core.io.midi-controller`: one module for the type, with a `source` setting. *Why one module:* the ports are the same kind and the tile is similar ([merge rule](../adr/0017-primitives-traits-and-abstractions.md)).

| | |
|---|---|
| Output | `out` |
| Parameters | `source`: 0 Controller (default), 1 Pitch bend, 2 Aftertouch. `controller`: whole number 0 to 127, default 1. `channel`: whole number 0 to 16, default 0 (all). `smoothing`: 0 to 0.5 s, default 0.005, on the [time mapping](modulation.md#parameter-mapping) |
| Panel | A select list for `source` and a number for `controller` in one row; a number for `channel` and a knob for `smoothing` in the next ([panels](panels.md), principle 11) |

| Source | Output |
|---|---|
| Controller | The value of controller number `controller`, from 0 to 1 (`value / 127`) |
| Pitch bend | The 14-bit bend, from −1 to 1, with the centre (8192) at 0. Below the centre it is divided by 8192 and above by 8191, so both ends are reached exactly |
| Aftertouch | Channel pressure, from 0 to 1 |

- The output port is declared bipolar, as the widest case ([port ranges](port-ranges.md)). *Why:* a port's polarity is part of its static descriptor.
- **Bend is not scaled to semitones here.** The MIDI Note module already applies its bend range to pitch. This module gives the raw wheel.
- A value change takes effect at the event's sample offset; smoothing then runs from that sample, so the output is the same at any block size. Before any message arrives the output is 0 (bend centred).
- `channel` works as on MIDI Note: 0 listens to all 16, 1 to 16 to one.
- **Smoothing** is a one-pole glide that gets about 99% of the way to a new value in `smoothing` seconds, the same law as parameter smoothing. 0 jumps at once. The knob is on the [time mapping](modulation.md#parameter-mapping): 0 at the bottom, then logarithmic from 1 ms, so the short times get most of the travel.
- The module keeps the last value of all 128 controller numbers, so turning `controller` shows that controller's last value at once.
- Per-note expression is [MT-IO-05](../product/module-catalogue.md), M2.

## Acceptance criteria

Every module also needs the checklist items in rule 6 above. The module-specific checks:

- [x] Constant on Decibels outputs 1.0 at 0 dB and 0.5012 at −6 dB, and on Number exactly `value`. Tests: `a_level_in_decibels_is_a_factor`, `a_number_is_the_value_itself`; reference `level_constant`.
- [x] A change of `unit` fades in 5 ms with no jump, the same at any block size, and the hidden parameter keeps its number. Tests: `a_change_of_unit_fades`, `a_hidden_setting_keeps_its_number`.
- [ ] Pitch Constant at 12 semitones outputs 0.1.
- [ ] Phase Wrap and Fold give the values in the rules for −0.25, 0, 0.25, 1, 1.25, and 2, and 0 for NaN and infinity.
- [ ] Compare hysteresis does not chatter on a signal with noise smaller than the band. Logic ignores unconnected inputs. Memory edges land on the same frame at block sizes 1, 77, and 512, and reset wins a tie.
- [x] Compare's Equal, Window, Rises, and Falls each follow a modulated `mode`; Rises and Falls fire once per crossing of a noisy ramp, at `b`; a mode switch with steady inputs and the first frame after a reset fire nothing; Equal holds a Counter's step 0.7 equal to a typed 0.7. Tests: `compare_follows_a_modulated_mode_to_equal`, `..._to_window`, `..._to_rises_and_falls`, `rises_and_falls_fire_once_per_noisy_crossing_at_b`, `a_mode_switch_with_steady_inputs_fires_nothing`, `the_first_frame_after_a_reset_fires_nothing`, `equal_holds_a_counters_step_equal_to_a_typed_value`; references `compare_window`, `compare_rises`, `compare_falls` at block sizes 1, 77, and 512.
- [x] Compare's `threshold`: with nothing in `b`, each of the six modes compares `a` with `threshold`, at −0.5, 0, and 0.5; with a cable in `b`, the level is `b` plus `threshold`; a modulated `threshold` gives the same output at block sizes 1, 77, and 512. Tests: `compare_threshold::with_no_cable_each_mode_compares_a_with_threshold`, `with_a_cable_the_level_is_b_plus_threshold`, `threshold_is_read_each_frame`, `a_modulated_threshold_moves_the_level`.
- [x] With `threshold` at 0.5 and `a` steady at 0.3, plugging a constant 0.6 into `b`, or pulling it, keeps Above low through the 5 ms fade, and Rises and Falls never fire, at block sizes 1, 77, and 512. Test: `compare_threshold::plugging_or_pulling_b_fires_nothing`.
- [x] At `threshold` 0, every Compare test and the references `compare_window`, `compare_rises`, and `compare_falls` are unchanged. Tests: the Compare tests in `modulated_choices` and `reference/logic_set`, unedited, and the three references, whose files this change does not touch.
- [x] Remap maps its defaults from −1 to 1 onto 0 to 1; crossed ends invert; a zero-width input range gives `out_low`; a smoothed `in_low` sliding across `in_high`, and a width too small for a normal `f32`, give only finite output from a finite input; a non-finite input follows the rules above. Tests: `the_defaults_turn_bipolar_into_unipolar`, `crossed_ends_invert`, `a_zero_width_input_range_gives_out_low`, `in_low_sliding_across_in_high_gives_only_finite_output`, `a_subnormal_width_gives_only_finite_values`, `an_overflow_holds_at_the_largest_finite_value`, `a_non_finite_input_follows_ieee_rules`; reference `remap`.
- [x] Stereo Mixer: a mono input at the centre is −3 dB on each side and all on one side at each end, with its power held; a stereo input passes at unity at the centre and loses only its far side; levels, mutes, and the sum match the Mixer; the output is the same at block sizes 1, 77, and 512; a change of width glides with the cable fade on both sides, and a patch that opens on a stereo cable starts as a balance; a pan move glides over 5 ms from its frame with the power held on every frame; "L 40" and "Left 40" both type in; a screen reader names the controls "Pan 1" and "Mute 1". Tests: `stereo_mixer::a_mono_input_is_panned_with_the_constant_power_law`, `a_stereo_input_is_balanced`, `levels_mutes_and_the_sum_match_the_mixer`, `block_sizes_give_the_same_output`, `a_change_of_width_glides_over_the_cable_fade`, `a_pan_types_in_as_a_letter_or_a_word`, `live_changes::a_pan_glides_from_its_frame_at_constant_power`, `a11y::tests::the_stereo_mixers_pans_and_mutes_name_their_strip`; reference `stereo_mixer`.
- [x] Mixer solo: for each of the 16 mute and solo states of two strips the output matches the rule, and each is the same at block sizes 1, 77, and 512; a solo fades over 5 ms as a mute does; the Stereo Mixer solos on both sides. Tests: `mixer_solo::each_of_the_16_states_matches_the_rule`, `each_state_is_the_same_at_every_block_size`, `a_solo_fades_like_a_mute`, `the_stereo_mixer_solos_on_both_sides`, `mute_wins_and_solo_silences_the_rest`; reference `mixer_solo`.
- [x] Mixer mute fades over 5 ms. Crossfade equal power gives 0.7071 of each side at mix 0.5, linear gives 0.5. Clamp swaps crossed limits and turns NaN into a value inside the limits. Depth and Offset inverts at depth −1. Tests: `mixer_mute_fades`, `crossfade_laws_at_the_middle`, `clamp_limits_swaps_and_cleans_nan`, `scale_inverts_and_offsets`.
- [x] Depth and Offset's depth and offset reach −10 to 10, start on −1 to 1, and offer −0.01 to 0.01 before the wide list; every Depth and Offset in the examples loads on the range it should; a new Depth and Offset plays its depth from its first frame. Tests: `scale_holds_a_result_that_overflows` (depth ±10), `scales_ranges_are_the_wide_list_with_a_finer_one_first`, `every_example_scale_loads_on_its_intended_range`, `first_values::a_new_scale_starts_at_its_factor`.
- [x] Depth and Offset holds a finite result that overflows at the largest finite value, keeping its sign, and passes a non-finite input by IEEE rules; its depth and offset each glide over 5 ms from the frame of a change. Tests: `scale_holds_a_result_that_overflows`, `a_non_finite_input_still_passes_through`, `live_changes::a_smoothed_parameter_glides_from_its_frame`.
- [x] Amplifier above level 1 is linear in both responses, and the exponential curve meets the line at 1 with no step. Tests: `above_level_1_both_responses_are_linear`, `the_exponential_curve_meets_the_line_at_1_with_no_step`.
- [x] Add, Subtract, Multiply, and Divide run `a` and `b` per channel: a stereo cable keeps its sides at block sizes 1, 77, and 512. Tests: `math_stereo::a_left_only_stereo_a_keeps_its_sides`, `math_stereo::a_stereo_b_keeps_its_sides`.
- [x] Sample and Hold captures on the same frame at all three block sizes. Slew moves at `rise` and `fall` seconds per 1.0, so a larger jump takes longer at the same speed, and a new module starts at its input. Tests: reference `sample_hold` at block sizes 1, 77, and 512, `rises_and_falls_at_a_constant_rate`, `a_larger_jump_takes_longer_at_the_same_speed`, `starts_at_its_input`.
- [x] In Notes with nothing connected the phase is the transport's over the note length, for all 24 lengths, in 4/4, 3/4, and 7/8, at block sizes 1, 77, and 512, and at 1 bar the bar phase bit for bit (`notes_follow_the_transport_at_every_length`). A new note length is in line with the bar, also after a reset (`a_new_note_length_is_in_line_with_the_bar`).
- [x] A new time, and a change between Hertz and Time, go on from where the wave is (`a_new_time_does_not_move_the_wave`).
- [x] An LFO in Hertz with no cable ignores the bar phase; a cable on `phase` drives it in every mode, `cycles` included; pulling the cable, or switching from Notes to Hertz, runs on from the last phase used (`free_lfo_ignores_an_unplugged_phase_and_block_size`, `a_phase_cable_drives_a_free_lfo`, `a_pulled_cable_runs_on_from_the_last_phase`).
- [x] `out180` and `out270` are `out` read at a phase moved by exactly a half and three quarters of a cycle, for every shape (`offset_outputs_are_the_wave_at_a_shifted_phase`).
- [x] A rising `reset` restarts a free LFO on that frame at block sizes 1, 77, and 512; a held gate restarts it once; a second rise after the gate falls restarts it again; a high first frame restarts it; a gate held across a switch from Notes to Hertz, or across a pulled phase cable, does not (`a_held_reset_does_not_restart_at_a_change_of_source`); two voices with different gates keep different phases (`reset_restarts_a_free_lfo_on_its_frame` and the tests beside it, `lfo_reset` reference render).
- [x] In Notes and with a phase cable, a rising `reset` gives phase 0 on its frame, and again one input cycle later, at `cycles` 1, 3, and 16 and block sizes 1, 77, and 512. With no reset the phase is the source's (`reset_restarts_a_followed_phase`). A new source is followed from its own place, a bad phase on the reset's frame recovers, and a graph swap keeps the start (the tests beside it).
- [x] An LFO in Notes restarted in the middle of a bar is in line with the bar again after a return to bar 1 and after a new time signature, at block sizes 1, 64, and 385 (`a_restarted_synced_lfo_is_in_line_again_after_a_jump`).
- [x] In the `lfo-phase-spread.ron` example, 8 voices, LFO B in voice k plays the shared free phase plus (k − 1)/8 of a cycle on every frame of 2 s after the output's 10 ms fade-in, before, during, and after a held chord of 8, at block sizes 1, 77, and 512 (`the_phase_spread_example_keeps_each_voice_an_eighth_apart`).
- [x] A huge value on `reset` is a real rising edge, so it restarts the wave, and a reset that falls on a huge `phase` starts the cycle at another place; the extreme-value test lists both as exceptions that stay bounded. The wave moves again as soon as the phase is back to normal (`a_reset_on_a_huge_phase_recovers`).
- [x] An unplugged `phase` says "runs at its own rate" in Hertz; a cabled one says it drives the module, and `rate_mode`, `rate`, `time`, and `note` say they are not used; a pull takes the words back. The inspector, the hover text, and the screen reader say the same (`a_phase_input_says_what_plays_with_and_without_a_cable`).
- [x] Envelope AD mode measures the attack and decay times, retriggers in attack and in decay without a click, and matches at all three block sizes. The Envelope's other criteria are in [its specification](envelope.md#acceptance-criteria).
- [x] The one-pole outputs are 3 dB down at their cutoff. The ladder is about 12, 18, and 24 dB per octave steeper above the cutoff for each `slope`. At resonance 1, the 24 dB slope self-oscillates at the cutoff and the 18 dB slope at about 1.7 times it. The 18 dB check uses cutoffs below about 0.29 times the sample rate, because above that 1.7 times the cutoff is past Nyquist and the oscillation cannot appear. The 12 dB slope does not self-oscillate (its peak is about 4 dB above its own DC gain with feedback, not above unity). It stays finite at any input, and a `slope` change while playing is click-free and does not burst into oscillation.
- [x] Controller input lands CC, bend, and aftertouch events on the sample of their offset at block sizes 1, 77, and 512.

## Out of scope

- Constant ratio; LFO shape source; ladder oversampling; per-note expression.

## Open points

- The Envelope `curve` and the new decay shape change how `adsr` sounds. Review the reference renders by ear in the pull request that builds it.
- Four inputs for Mixer is a tile-size choice. If four proves too few, add a second module rather than a variable port count (ports are static).
