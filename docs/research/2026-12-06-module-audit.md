# Module design audit before 0.1.0

A dated research snapshot. It is evidence, not a decision.

- **Commit audited:** `f0f8e509f` on `main` (2026-12-06, "Shapers and Drive spec (#991) (#1075)"). It contains `b782d3742`.
- **Date:** 2026-12-06.
- **Scope:** the 77 built-in modules and 7 slot roles with a page in `docs/modules`, the 19 example patches, and the 2 library patches.
- **Rules followed:** read only; clean room (ADR-0018). No other project's code or manual was read.

## What was read and run

Read:

- `AGENTS.md` and the module catalogue.
- These specs, in the sections that cover a module audited: p1-modules, p2-modules, modulation (rules and parameter mapping), port-and-parameter-text, port-ranges, clock, oscillators, stereo, polyphony, sub-patches, delay, delay-effect, reverb, dynamics-eq-crossover, and scale-and-tuning. These were only searched, not read through: panels, panel-widgets, module-faces, and control-ranges.
- ADR-0007, 0043, 0066, and 0068. ADR-0014 was not read; its rules were read in the modulation spec.
- Every page in `docs/modules`, flattened by a script into one table of 84 pages, 262 ports, and 211 parameters, then sorted by word, unit, and ID.
- The descriptors and `process` code in `crates/loom-modules/src`, and the algorithms in `crates/loom-dsp/src` where behaviour was in doubt. Four read-only reviewers each took one family. For every finding from A-01 to A-18, the cited lines were then opened again. Lower findings rest on a reviewer's reading unless they give a render.
- Every patch in `examples/patches` and `crates/loom-app/library`.

Run (release build of `loom-cli` at this commit):

| Command | What it showed |
|---|---|
| `loom modules --markdown docs/modules --check` | "every help page is current" |
| `loom check` on all 21 patches | all exit 0 |
| `loom render` then `loom analyze` on small scratch patches | the numbers quoted in A-01, A-03, A-04, A-06, and A-27 |
| A reviewer's renders, not run again | the numbers quoted in A-13 and A-25 |

Not checked: panels on screen (no module sheets were rendered; panels were read from the help pages and descriptors), the inner DSP loops of Delay, Reverb, Ladder, and Crossover, MPE zones, and voice-count mismatches between inputs. Whether any name or text is too close to another product's (ADR-0018) was not checked either, because that needs their manuals, which this audit did not open.

Line numbers are at the audited commit. "Known N" means item N of the brief's list of known issues.

## Summary

| ID | Title | Severity | Freeze risk | Modules |
|---|---|---|---|---|
| A-01 | A choice saves as its position in the list | Must | High | every module with a choice; Clock, Delay, Gate Shaper, Envelope, Audio In first |
| A-02 | A share is 0 to 1 on most modules and 0 to 100 on a few | Must | High | Delay, Reverb, Clock, Pulse, Chance |
| A-03 | A level in dB is saved in two units, and the help page hides which | Must | High | Amplifier, Mixer, Audio In, Level Constant, Delay, Reverb, Dynamics, EQ |
| A-04 | Amplifier's exponential response has no ceiling above level 1 | Must | High | Amplifier |
| A-05 | Note lengths: "Rate" names a length, and "Note" names two things | Should | High | Clock, Delay, Gate Shaper, Transport |
| A-06 | Add, Subtract, and Divide fold a stereo cable to mono | Should | High | Add, Subtract, Divide |
| A-07 | Port and parameter IDs use three separator styles and two bare abbreviations | Should | High | Transport, MIDI Note, EQ, Delay, Gate Shaper, Remap, Crossover, XY Scope, Clock Divide, Logic |
| A-08 | The input that moves one step on has four names, and the first step after a reset has three rules | Should | High | Counter, Clock Divide, Euclidean Rhythm, Clock to Phase, Selector, Scale and Tuning, Chance |
| A-09 | Transport: "beat" means two things, and port IDs and labels cross over | Should | High | Transport |
| A-10 | Random fills the Modulator role but cannot move in a slot | Should | High | Random, Modulator role |
| A-11 | "Step" means four things, two of them inside Random | Should | High | Random, Selector, Scale and Tuning, Counter |
| A-12 | Scale and Tuning's Scale output does not fit any Select input | Should | High | Scale and Tuning, Selector |
| A-13 | An unpatched Euclidean Rhythm fires while the transport is stopped | Should | High | Euclidean Rhythm |
| A-14 | Slew's text is wrong, and its range does not suit pitch glide | Should | High | Slew |
| A-15 | Counter's default first step differs from its siblings and its own examples | Small | High | Counter |
| A-16 | Voice Mode saves four values, and two are always a fallback | Small | High | MIDI Note, Voice Assigner |
| A-17 | MIDI Controller's output is declared bipolar for a 0 to 1 source | Small | High | MIDI Controller |
| A-18 | Words with two jobs | Small | High | All-Pass, Dynamics, Scope, XY Scope, Level Meter, Spectrum, Button, Random, LFO |
| A-19 | SVF resonance packs most of its range into the last tenth | Small | High | SVF |
| A-20 | EQ slopes have no unit, and High cut goes past its own limit | Small | High | EQ |
| A-21 | On and off parameters come in two forms, and the unnamed ones are sliders in the inspector | Should | Low | Scope, XY Scope, Audio In, Button, Transport, Mixer, Logic |
| A-22 | Octave is not declared a whole number, but the module rounds it | Should | Low | Sine, Saw, Pulse, Triangle, Phase |
| A-23 | Two specs say labels are Title Case; the code uses sentence case | Should | Low | all |
| A-24 | AGENTS.md still gives the old gate threshold | Should | Low | all gate inputs |
| A-25 | An unpatched Phase Scale is not realigned by a transport reset | Should | Low | Phase Scale |
| A-26 | Help examples teach habits the modules do not support | Should | Low | LFO, Scale, Clamp, Subtract, Ladder, Slew pages; Synth voice |
| A-27 | Noise: pink and brown pass 1 often, not "a little" | Small | Low | Noise |
| A-28 | Linear time knobs with the default in the bottom 1% | Small | Low | Selector, MIDI Controller, Random, Gate Shaper |
| A-29 | Small text and status slips | Small | Low | several |
| A-30 | Whole-number controls are a Number on some tiles and a Knob on others | Small | Low | Selector, Scale and Tuning, MIDI Controller |

Five findings are the ones to settle first, because each is a rule for the whole library and not a fix to one module: A-01, A-02, A-03, A-07, and A-08.

## Findings

### A-01. A choice saves as its position in the list

**What is wrong.** A choice parameter is a whole number, and the patch saves the number. `PatchModule.params` is a map of name to `f32` (`crates/loom-patch/src/lib.rs:147`), and p1-modules.md rule 5 says "Choices are whole-number parameters with choice names... The tables list the names in order, from 0." So the patches read:

- `examples/patches/analog-taps.ron`: `"rate": 9.0` (Clock, 1/2), `"mode": 3.0, "time_mode": 1.0, "time_note": 6.0` (Delay: Analog, Notes, 1/4).
- `examples/patches/tape-echo.ron`: `"mode": 1.0` on the Envelope (AD) and on the Delay (Tape).

Three things follow.

1. **Every list's order freezes at 0.1.0.** A new choice can only go at the end. The open Envelope pull request (#1073) is a first case: it changes `.choices(&["ADSR", "AD"])` to `.choices(&["ADSR", "AD", "AR"])`, with AR at the end.
2. **The same note length has three numbers.** Clock's `rate` and Gate Shaper's `length_note` use the full list, so 1/4 is 12. Gate Shaper's `delay_note` puts "None" first (`gate/shaper.rs:15-18`), so 1/4 is 13. Delay's `time_note` cuts the first six names (`fx/delay.rs:36-38`, `NOTES_FROM = 6`), so 1/4 is 6. A value copied from one to another means a different note.
3. **A wrong number loads silently.** A scratch patch with `"mode": 9.0, "mix": 30.0` on `loom.fx.delay` passed `loom check` with exit 0 and no note, and rendered. An unknown name is refused ("unknown parameter `nosuch`", exit 1), so only the value is unchecked. Audio In's `pair` also starts at 1 (`io.rs:92`), where every other choice starts at 0.

**Why it matters.** After the freeze, no list can be put in a better order, and a patch file cannot be read by a person without the help page open.

**Proposed fix.** Two parts, and the first is cheap.

- Now: give Delay and Gate Shaper's delay the Clock's full list in the same order (put "None" last, or drop it, since Delay mode Seconds at 0 s already means no delay). Make `loom check` note a value outside a parameter's range.
- Before 0.1.0: let the patch file hold a choice by name, `"mode": "AD"`, and keep the number inside the engine. The loader maps the name to the index. Then lists can be reordered and grown for ever, and a rename of a choice is the only break.

**What it touches.** First part: two descriptors, three example patches, their reference renders, and two help pages. Second part: `loom-patch` (load and save), the patch spec, every example patch that sets a choice, and no module code.

**Open question.** Names in the file, or numbers with an "append only" rule written into p1-modules.md? Recommendation: names. The append-only rule costs nothing now but binds every future list.

### A-02. A share is 0 to 1 on most modules and 0 to 100 on a few

**What is wrong.** A share of a whole is saved as 0 to 1 on most modules: Resonance, Sustain, Drive, Chance, Random's Step, Pulse Width, and every Mix. Delay and Reverb save eight of theirs as 0 to 100 through a helper (`fx/delay.rs:125-140`, `percent()`, `max: 100.0, unit: "%"`; `fx/reverb.rs:100-118`), and Clock's Width is 1 to 99 % (`clock.rs:100-108`). So one module mixes both: `examples/patches/tape-echo.ron` has `"feedback": 55.0, "wobble": 60.0, "spread": 70.0, "mix": 0.4` on one Delay. Delay's Tone is a third form: saved -1 to 1, read as "Dark 100% to Thin 100%".

The clearest pair is Width: Pulse `width` is 0.01 to 0.99 (`osc.rs:167-176`) and Clock `width` is 1 to 99 %, for the same idea, the share of the cycle spent high.

**Why it matters.** A saved 0.5 is half on most modules and half a percent on these, so a value written by hand in a patch file, or sent by the control channel, is wrong by a factor of 100. An assignment is not affected: its depth is a share of the knob's travel on every parameter (modulation.md, rule 2).

**Proposed fix.** Save every share as 0 to 1, and show it as a percent. `ParamOptions` already has a display-only `percent` flag (`crates/loom-core/src/descriptor/param.rs:118-122`), though "A descriptor never sets it" today. Let a descriptor set it. Then Mix can read "30%" too, and the Effect role's `mix` still fits.

**What it touches.** The two `percent()` helpers, Clock Width, the nine parameters' processing (one divide each goes away), four example patches, reference renders for Delay, Reverb, and Clock, and the delay-effect and reverb specs.

**Open question.** Save 0 to 1 and show percent (recommended), or save 0 to 100 everywhere. The first matches ADR-0007's signal ranges, and most modules already do it.

### A-03. A level in dB is saved in two units, and the help page hides which

Adds to known 3.

**What is wrong.** Six kinds of parameter read in dB on the tile. They save in two units:

| Parameter | Help page range | Saved as | Code |
|---|---|---|---|
| Amplifier `gain` | −∞ to +6.0 dB | linear gain, 0 to 2 | `level.rs:54-68`, `.decibels()` |
| Mixer `level1` to `level4` | −∞ to +6.0 dB | linear gain, 0 to 2 | `mix.rs:27-42` |
| Audio In `gain` | −∞ to +12.0 dB | linear gain, 0 to 4 | `io.rs:102-113` |
| Level Constant `level` | -60 to 12 dB | dB | `level.rs:179-189` |
| Delay, Reverb, Dynamics `output` | -24 to 24 dB | dB | `fx/delay.rs:294-300`, `fx/reverb.rs:222-228`, `dynamics.rs:174-181` |
| EQ gains, Dynamics threshold | dB | dB | `eq.rs:47` |

The decibel mapping that stores a linear gain is Agreed (modulation.md, Parameter mapping, 2026-12-05). The finding is not the mapping. It is that two storage forms live side by side under one unit, and the generated page shows only "dB".

Checked by render: a sine through Amplifier with `"gain": -6.0` gives a peak of 0.000000, silence, and `loom check` says nothing. The same sine through Reverb with `"mix": 0.0, "output": -6.0` gives 0.501187, which is -6.00 dBFS.

The same job also has three names and three tops: Gain (Amplifier +6, Audio In +12), Level (Mixer +6), and Output (the effects, +24).

p1-modules.md line 42 still says of Level Constant that the decibel mapping "comes later" as "a later change to the knob, not to the module". That mapping now exists, but it works on a stored linear gain, so adopting it would change the saved value. The line is no longer true.

**Why it matters.** Someone who reads "−∞ to +6.0 dB" and writes `-6` in a patch file gets silence. In the app there is no trap: a typed value is read as dB, and an assignment's depth is a share of the knob's travel (modulation.md, rule 2). The trap is in the file, the control channel, and a sub-patch's exposed range, such as `range: Some((0.0, 1.0))` on the Synth voice's `gain`.

**Proposed fix.**

- Cheap, do now: the help page gives the saved range for a decibel-mapped parameter, such as "0 to 2 (shown as −∞ to +6.0 dB)". This is `loom modules --markdown` only.
- Decide before the freeze: one stored form for a level trim. Either the effects' `output` and Level Constant move to linear gain with `.decibels()` (they then reach −∞), or the rule is written down: "a trim that only cuts and boosts a little is a linear gain; a value that is the module's result in dB is stored in dB".
- Pick one name for an output trim.

**What it touches.** First part: the help-page writer and 77 regenerated pages. Second part, if the effects move: three descriptors, their processing, the Effect chain library patch (`"output": 3.0`), and reference renders.

**Open question.** Does Level Constant stay in dB? It is the one module whose whole point is "a number in dB". Recommendation: keep it in dB, fix the stale spec line, and move the three `output` trims to the decibel mapping so every trim is alike.

### A-04. Amplifier's exponential response has no ceiling above level 1

**What is wrong.** `level.rs:106-117`:

```rust
let level = level.max(0.0);
...
// 60 dB of range: level 1 is 0 dB, level 0.5 is -30 dB.
loom_dsp::decibels::db_to_gain(EXP_RANGE_DB * (level - 1.0))
```

The level is held at 0 from below but not at 1 from above. In the Exponential response each 0.1 above 1 adds 6 dB. Checked by render: a Constant of 0.0001 into `in`, a Constant of 2.0 into `level`, `"response": 1.0`. The output peak is 0.100000, a gain of 1000 (+60 dB). The text says only "exponential over 60 dB" (`level.rs:72`), and the tests cover 0, below 0, 0.5, and no cable.

The Level Constant page suggests itself as "a steady level for an Amplifier". At its top, +12 dB (3.98), the exponential gain is about +179 dB.

**Why it matters.** An envelope plus velocity, or plus an LFO, passes 1 in ordinary patches. Here that is a jump of up to 1000 times inside the patch, before the output limiter.

**Proposed fix.** Hold the exponential curve at 1 for levels above 1, or let it continue linearly from there, as the Linear response does. Add a test at level 2. State the rule in the Level port's text.

**What it touches.** Four lines in `level.rs`, one test, the port description, and the Amplifier's reference render only if it plays above 1.

### A-05. Note lengths: "Rate" names a length, and "Note" names two things

**What is wrong.** One list of note lengths has four names.

- Clock: `rate`, "Rate", described as "The length of one cycle" (`clock.rs:89-91`). On the LFO, `rate` is "How many waves per second", in Hz (`lfo.rs:77-83`). So one word is a frequency on one module and a length on the other, and Clock's own text calls it a length.
- Gate Shaper: `length_note` "Note length" and `delay_note` "Note delay" (`gate/shaper.rs:109-123`).
- Delay: `time_note`, "Note" (`fx/delay.rs:205-206`).
- Transport: `denominator`, also labelled "Note", is the time signature's bottom number (`transport.rs:132-134`).

**Why it matters.** A player who has set a note length on the Delay looks for the same control on the Clock and the Gate Shaper, and finds three other names. On the Transport, "Note" is something else.

**Proposed fix.** One name for "a length as a note at the tempo" on every module, for example `note` with the label "Note length". Clock's becomes "Length" or "Note length". Transport's bottom number gets a label of its own, such as "Beat unit". See A-01 for the list itself.

**What it touches.** Four descriptors, three example patches that set Clock `rate`, two that set `time_note`, the clock and delay-effect specs, and help pages.

### A-06. Add, Subtract, and Divide fold a stereo cable to mono

**What is wrong.** Both inputs of Add, Subtract, and Divide are `Channels::Downmix` (`math.rs:68,77`, `:304,313`, `:387,396`). Multiply's `a` is `PerChannel` (`math.rs:197`), and so are Scale, Clamp, Remap, Slew, and Convert. stereo.md line 48 says a `Downmix` input "does not make the module run per channel".

Checked by render: a sine on the left side only of a Join, then the module, then Audio Out. Through Scale the file peaks at 1.00. Through Add it peaks at 0.50: the two sides were averaged.

The Subtract page suggests it to "remove one part of a mix by subtracting it".

**Why it matters.** Summing two stereo signals with Add loses the image, with no sign on the tile. The neighbour module would have kept it.

**Proposed fix.** Make `a` and `b` `PerChannel` on the three. Known 1 is already editing Add, so this fits in the same change.

**What it touches.** Six lines of descriptor, the stereo spec's table, and three reference renders if they use stereo.

### A-07. Port and parameter IDs use three separator styles and two bare abbreviations

**What is wrong.** There is no written rule for the form of a port or parameter name. (There is one for a data slot's name: "only lowercase letters, digits, and _", `crates/loom-core/src/registry/tests.rs:1469`.) Of 217 distinct names:

- **Hyphen, 3:** `bend-range` (MIDI Note), `bar-phase`, `beat-phase` (Transport).
- **Underscore, 25:** `time_mode`, `time_note`, `length_mode`, `delay_note`, `low_cut`, `mid_q`, `high_split`, `in_low`, `out_high`, `x_out`, `y_out`, and others.
- **Joined:** `handoff`, `predelay`, `out90`, and the numbered `level1`, `root1`, `in1`.
- **Abbreviations:** `n` for Clock Divide's "Division" (`logic.rs:63`), and `op` for Logic's "Operation" (`logic.rs:436`), where Compare and Memory use `mode`.
- **One odd pair:** XY Scope names its thru outputs `x_out` and `y_out` (`display.rs:123,132`). Every other module that passes a signal through names the input and output alike: `gate` and `gate`, `phase` and `phase`, and five pairs on Voice Assigner.

Module IDs use hyphens (`sample-hold`, `step-select`, `audio-in`).

**Why it matters.** These names are what a patch file, a control-channel command, and a MIDI mapping are written in. They are the part that freezes.

**Proposed fix.** One rule in port-and-parameter-text.md: "A name is lower case, whole words, joined by a hyphen; a number follows its word with no separator." Hyphens match module IDs. Then one rename pass: the 25 underscore names, `n` to `division`, `op` to `mode` or `operation`, `x_out` and `y_out` to `x` and `y`. Add a registry test for the rule.

**What it touches.** About 30 names in descriptors (the `param_index("...")` constants fail the build until updated, which is the point of them), every patch and help page that uses them, the panel-widgets spec for XY Scope, and the Effect role if `mix` companions change. No behaviour.

**Open question.** Hyphen or underscore. Recommendation: hyphen, to match module IDs. Underscore would be the smaller edit (3 names move instead of 25), if size matters more.

### A-08. The input that moves one step on has four names, and the first step after a reset has three rules

**What is wrong.**

Names for the same job, a rising edge that moves one step on:

| Module | Input | Code |
|---|---|---|
| Counter, Clock Divide, Random | `trigger` | `logic/counter.rs:24`, `logic.rs:34`, `rand.rs:61` |
| Euclidean Rhythm, Clock to Phase | `clock` | `gate.rs:62`, `phase/from_clock.rs:24` |
| Selector | `step` | `route.rs:47` |
| Scale and Tuning | `next` | `pitch/scale.rs:50` |

Chance's inputs are `trigger1` to `trigger4` but are described as "trigger or gate", and the lane passes the gate's full length.

What the first edge after a reset does:

- Selector always waits: `Mode::Step if self.waiting => self.waiting = false` (`route.rs:288`). The first edge plays input 1.
- Euclidean Rhythm in Clock mode also waits (p2-modules.md line 97).
- Counter has a choice, `first`, and defaults to Moves (see A-15).
- Scale and Tuning always moves (`pitch/scale.rs:355-356`). Its own help page tells the player to cable Playing to Reset to get scale 1 on bar 1.

**Why it matters.** The same bar clock into three modules gives three different first bars.

**Proposed fix.** One input name, and one rule. Recommendation: `clock`, labelled "Clock", for an input that expects a steady pulse and moves a position; `trigger` stays for "do the thing once" (Random, Sample and Hold, Envelope). The rule: after a reset, the first clock plays the first step. Scale and Tuning then needs no workaround.

**What it touches.** Four descriptors, the arrangement, p2-modules, and scale-and-tuning specs, `wandering-in-key.ron` (its Reset cable becomes unneeded), help examples, and reference renders for Scale and Tuning and Counter.

### A-09. Transport: "beat" means two things, and port IDs and labels cross over

**What is wrong.**

- `numerator` is labelled "Beats": "how many beats in a bar" (`transport.rs:121-123`). The `beat-phase` output rises "once per quarter-note beat" (`transport.rs:63-66`), whatever the bottom number is. In 6/8, Beats is 6 and On beat fires 3 times a bar.
- Port `bar-phase` is labelled "Bar", and port `bar` is labelled "On bar". The same for beat. So the `bar` in a patch file is not the jack the tile calls "Bar".
- Parameters `numerator` and `denominator` are labelled "Beats" and "Note".

**Why it matters.** The Transport is in every patch. A reader of a patch file picks the wrong port by name.

**Proposed fix.** Make IDs follow labels: `bar-phase` "Bar phase", `on-bar` "On bar", `beats`, `beat-unit`. Decide whether the beat outputs follow the bottom number (then 6/8 gives 6), or stay quarter notes and are called "Quarter".

**What it touches.** One descriptor, the clock spec, every patch that cables a Transport output (three examples), and the `PortDefault` transport signals only if the meaning of beat changes.

**Open question.** Should Beat follow the time signature's bottom number? Published music theory counts the beat of 6/8 as either the eighth (6) or the dotted quarter (2), never the quarter (3). Recommendation: follow the bottom number, since that is what the "Beats" knob already promises.

### A-10. Random fills the Modulator role but cannot move in a slot

**What is wrong.** `rand.rs:185`: `roles: &[FillsRole::of(&roles::MODULATOR)]`. The Modulator role has no inputs (`docs/modules/loom.role.modulator.md`: "Inputs: None"), and sub-patches.md says "The slot's ports are the role's ports". Random only changes on a rising edge of `trigger` (`rand.rs:361`). So a Random swapped into a Modulator slot holds its start value for ever.

Two role parameters also have no module behind them: Modulator `amount` (neither LFO nor Random has it) and Sound source `level` (no oscillator has it).

**Why it matters.** The swap list offers a choice that gives a dead control. Not rendered; read in code.

**Proposed fix.** Give the Modulator role an optional `trigger` input, which the LFO ignores (or uses for a restart later). Otherwise drop Random's claim. Remove or fill the two unused role parameters.

**What it touches.** `roles.rs`, one descriptor line, the role page, and sub-patches.md.

### A-11. "Step" means four things, two of them inside Random

**What is wrong.**

- Random: the Mode choice "Step" (each trigger picks a new value, `rand.rs:111`) and the parameter `step`, "The largest move of a walk" (`rand.rs:149-151`), which Step mode does not use.
- Selector: an input `step` and a Mode "Step" (`route.rs:47,95`).
- Scale and Tuning: a Mode "Step".
- Counter, Euclidean Rhythm, Step Select: `steps`, the positions in a cycle.

**Why it matters.** "Turn up Step" on Random means nothing in Step mode.

**Proposed fix.** Random: Mode "Jump" and "Walk", and the parameter `walk-size`, "Walk size". Selector's input is covered by A-08. Taste, same module: Random's "Shape" is a distribution (Uniform, Centred), and LFO's "Shape" is a waveform; "Spread" or "Distribution" would say it.

**What it touches.** One descriptor, two example patches (`hall-pluck.ron`, `wandering-in-key.ron`), and the p2-modules spec.

### A-12. Scale and Tuning's Scale output does not fit any Select input

**What is wrong.** Three ways to say "which one of N":

- A phase: step k of n is k/n. Counter's output, Step Select's input.
- A share: `floor(select × count)`, held to the range. Selector's `select` (`route.rs:300`) and Scale and Tuning's own `select` (`pitch/scale.rs:345`). This agrees with the phase form.
- A whole number: Scale and Tuning's `scale` output, `scale[i] = self.active as f32`, 0 to 7 (`pitch/scale.rs:364`).

So the module's own output cannot drive its own kind of input. Cabled to a Selector's Select, scale 1 picks input 1 and every other scale picks the last input.

Counter's phase into Selector's Select does step in order when Steps equals Count (checked in arithmetic for 2 to 8 by a reviewer; not rendered).

**Why it matters.** The obvious patch, "switch a chord set with the scale", picks wrong with no error.

**Proposed fix.** Output the active scale as k / Scales, a phase, like Counter. Declare Selector's `select` as `Span(0.0, 1.0)`, as Scale and Tuning's is, and use one sentence for both descriptions.

**What it touches.** One line of processing, the port's range and text, the scale-and-tuning spec, and one reference render.

### A-13. An unpatched Euclidean Rhythm fires while the transport is stopped

**What is wrong.** Euclidean Rhythm never reads the transport (`gate.rs:244`, `_ctx`), and it enters a step on the first frame (`gate.rs:276-279`). Clock guards with `playing && self.wrap.wrapped(phase)` (`clock.rs:250`), and Phase Trigger resets while its default input is stopped (`phase.rs:245-250`).

Checked by render (a reviewer's scratch patch): the trigger into a Counter, with the transport held stopped for 0.5 s. Euclidean Rhythm's count was 1 at 0.3 s, while stopped, and still 1 after the start. Clock and Phase Trigger read 0 while stopped and 1 from the start frame.

The code matches its spec: p2-modules.md line 102 says "In Phase mode, the first frame counts as entering its step". The same spec adds a wait in Clock mode to avoid this.

**Why it matters.** Stop, Reset, Run plays the kick when Reset is pressed, and not on bar 1.

**Proposed fix.** While `phase` reads its default, treat a stopped transport as "before the first step", as Phase Trigger does. Update the spec line.

**What it touches.** `gate.rs`, the spec, a test, and the reference render of `broken-pulse.ron` if its first frame changes.

### A-14. Slew's text is wrong, and its range does not suit pitch glide

**What is wrong.** Slew is a constant-rate limiter (`crates/loom-dsp/src/slew.rs:60`: `self.out + 1.0 / (rise * sample_rate)`). Its summary says "Times are per 1.0 of change, so a glide takes the same time on any signal" (`level.rs:778`). The first half is right. The second is not: at a constant rate, a larger jump takes longer. What is the same is the speed.

The help page's example is "Adds pitch glide between incoming MIDI notes" with `{"rise": 0.1, "fall": 0.1}`. Pitch is 0.1 per octave, so that glides an octave in 10 ms and a semitone in under 1 ms. The default, 0.05 s, is 5 ms per octave. Only the top decade of the knob (1 to 10 s) gives a glide a player can hear. These timings are arithmetic from the code, not a render.

**Why it matters.** Glide is the first thing a player uses a slew for, and the example does not audibly glide.

**Proposed fix.** Text now: "the same speed on any signal; a larger jump takes longer", and set the example near 1 to 2 s. Before the freeze, decide whether glide needs its own form.

**What it touches.** Text: one descriptor line and one help page. The larger choice: a mode or a second module, with a spec.

**Open question.** Options: (a) leave Slew as it is and document "for pitch, use 1 s and up"; (b) add a Mode, "Rate" and "Time", where Time reaches any target in the set time; (c) a Glide module in the pitch family with time per octave. Recommendation: (b). Constant time is the common meaning of portamento on a synthesizer, and it costs one choice.

### A-15. Counter's default first step differs from its siblings and its own examples

`logic/counter.rs:75-85`: `first` defaults to 0, "Moves": the first trigger moves to the second step. Both help examples that use a Counter set `"first": 1` (`docs/modules/loom.logic.counter.md:76`, `loom.logic.step-select.md:80`). Selector and Euclidean Rhythm play the first step on the first clock. A beat clock into a new Counter starts on step 2.

**Proposed fix.** Default to Stays, or remove the choice under the one rule of A-08. **Touches:** one default, the arrangement spec, and one reference render.

### A-16. Voice Mode saves four values, and two are always a fallback

Spec'd, so a taste item with a freeze cost. `mode` is "Oldest, Quietest, Legato, or Retrigger" (`voice.rs:45`). With one voice, Oldest and Quietest play as Legato. With more, Legato and Retrigger play as Oldest (`crates/loom-dsp/src/voice.rs:50-51`, polyphony.md rule 20). So `{"voices": 8}` alone saves Legato and plays Oldest, and a later "legato with many voices" could not reuse the saved value. The descriptor already limits the list by voice count (`.choices_by_count("voices", 2)`, `voice.rs:46`), so the issue is the saved number, not the tile.

**Proposed fix.** Two parameters: `steal` (Oldest, Quietest) and `articulation` (Legato, Retrigger). **Touches:** MIDI Note, Voice Assigner, polyphony.md, and four example patches. **Open question:** the maintainer's call; the current form is simpler on the tile.

### A-17. MIDI Controller's output is declared bipolar for a 0 to 1 source

`midi.rs:483-484` declares `out` bipolar, "as the widest case", because Pitch bend is -1 to 1 and Controller and Aftertouch are 0 to 1. It follows p1-modules.md line 315. A port's polarity steers how an assignment is drawn and mapped, so one port cannot be right for both.

**Proposed fix.** A separate `bend` output, so each port declares the truth. Minor, same file: MIDI Note divides bend by 8192 (`midi.rs:205`) and MIDI Controller by 8191 above centre (`midi.rs:611`). **Touches:** one descriptor, the spec section, and the help page.

### A-18. Words with two jobs

One list. Each is small alone; a rename is High freeze only where the name is an ID.

- **Gain** (adds to known 3): All-Pass `gain` is a feedback coefficient from -0.95 to 0.95 (`time.rs:124-131`). Dynamics has an output port `gain`, a factor from 0 to 1. Suggest `feedback` on All-Pass and `reduction` on Dynamics.
- **Hold:** a time on Dynamics, an Off and On choice on Spectrum, and a live gate on Button.
- **Window and Time:** the span a display shows is "Window" on Level Meter (a choice) and Scope (seconds), and "Time" on XY Scope, where four other modules use Time for a delay.
- **Level and Slope on Scope:** they are the trigger's level and edge. Elsewhere Level is loudness and Slope is a filter's steepness. "Trigger level" and "Edge" would say it.
- **Range:** the edge value on XY Scope, and the most the gain can fall on Dynamics.
- **Side:** the label of Dynamics' `sidechain` input reads as left or right on a stereo module. "Sidechain" fits the tile at this width, or "Key".
- **Lowpass:** SVF and One-Pole labels say "Lowpass" and "Highpass"; the descriptions say "low-pass" and "high-pass".

### A-19. SVF resonance packs most of its range into the last tenth

Taste, with arithmetic behind it. `filter.rs:188-190`: damping is `2.0 - 1.98 * resonance`, so Q is 0.5 at 0, 0.62 at the default 0.2, 1.0 at 0.5, 4.6 at 0.9, and 50 at 1. The default has no peak at all (Q is below 0.707), though the text says "Boosts the frequencies near the cutoff".

**Proposed fix.** Map resonance evenly in the logarithm of Q, a common choice for a resonance control, or keep the map and raise the default so a new filter has a small peak. **Touches:** the map, every patch that sets `resonance` (most examples), and reference renders. That cost is why it must be decided before the freeze or left for good.

### A-20. EQ slopes have no unit, and High cut goes past its own limit

`eq.rs:66`: `.choices(&["Off", "12", "24"])`, where Ladder has `"12 dB", "18 dB", "24 dB"` (`filter.rs:602`). `eq.rs:153` lets High cut reach 22,000 Hz, but the code holds every frequency at 0.49 of the sample rate (`eq.rs:193,430`), so at 44.1 kHz the last part of the knob does nothing. Low cut's default is 40 Hz with its slope Off, so the first turn of that knob does nothing either.

**Proposed fix.** Name the choices "12 dB" and "24 dB". Cap High cut at 20 kHz, as `high_freq` is. **Touches:** one descriptor; a label is Low freeze, the range is High.

### A-21. On and off parameters come in two forms, and the unnamed ones are sliders in the inspector

**What is wrong.** Spectrum `hold` and Dynamics `match` are choices named "Off" and "On". Scope `auto`, XY Scope `rotate`, Audio In `mute`, Button `on`, Transport `run`, Mixer `mute1` to `mute4`, and Logic `invert` are whole numbers from 0 to 1 with no names. The help pages read "Off or On" for the first kind and "0 to 1, whole numbers" for the second.

The inspector treats them differently: `crates/loom-app/src/inspector.rs:661-667` returns a slider when a parameter has no choices, and a switch only when `is_off_on()` holds, which needs the exact names (`param.rs:548`). So every unnamed one is a slider there, by the code; this was not seen on screen. A test pins the slider for one of them (`crates/loom-app/src/tests.rs:1979`). Both forms save 0 or 1, so the patch does not change.

**Proposed fix.** Add `.choices(&["Off", "On"])` to the unnamed ones, or make `is_off_on` true for any unnamed whole number from 0 to 1, as the derived panel already does. **Touches:** descriptors or one function, one app test, and the help pages.

### A-22. Octave is not declared a whole number, but the module rounds it

`own_phase.rs:31-40`: `OCTAVE_PARAM` has `options: ParamOptions::DEFAULT`, with no `.integer()`. `own_phase.rs:127`: `self.octave = octaves.round();`. oscillators.md says "`octave` 1.4 plays the same as `octave` 1". So the knob can show and save 1.4 oct while 1 plays, and the help page does not say "whole numbers".

**Proposed fix.** Add `.integer()`. **Touches:** one line and five help pages. Saved patches play the same.

### A-23. Two specs say labels are Title Case; the code uses sentence case

port-and-parameter-text.md rule 4: "A label is a short display name in Title Case". p1-modules.md rule 2: "Labels are the name in Title Case unless noted". A search of the descriptors finds one multi-word label in Title Case, "Bend Range", which is known 7. Every other is sentence case: "Low cut", "Time mode", "Gate hand-off", "First trigger", "Note length". Module names are Title Case, and that rule is tested.

**Proposed fix.** Change the two spec lines to "sentence case" and add the registry test that module names already have. **Touches:** two spec lines and one test.

### A-24. AGENTS.md still gives the old gate threshold

`AGENTS.md:86`: "Gates are high above 0.5." ADR-0068 (Accepted, 2026-12-05) replaced that: an input goes high above 0.2 and low below 0.1. The requirements, the glossary, the designer brief, and `docs/learn/triggers-and-gates.md` are all updated. AGENTS.md is the one page every agent reads first, and the brief for this audit repeated the old number.

**Proposed fix.** One sentence in AGENTS.md. Related and optional: a trigger output shows as "gate" on every help page, because there is no trigger signal type, by design (ADR-0007). A descriptor flag for "one-sample pulse" would let the page say "trigger". Every output named Trigger, On bar, On beat, Jump, Wrap, Start, End, or Accent was found to be one sample, and every Gate held.

### A-25. An unpatched Phase Scale is not realigned by a transport reset

`phase.rs:501` takes `_ctx` and counts wraps only from its input. Checked by render (a reviewer's scratch patch): Divide 4, a reset at 2.5 s. At 2.6 s Phase Scale read 0.2624 and a Clock at "4 bars" read 0.0124. The help note promises "a phase that wraps once every four bars", and after a reset that phrase starts on an arbitrary bar.

**Proposed fix.** While the input reads its default, zero the wrap count on `transport.jumped()`, or say in the notes to cable Jump into Reset. Its `phase` port text also leaves out "With no cable, it follows the bar", which its siblings say. **Touches:** a few lines, a test, and the text.

### A-26. Help examples teach habits the modules do not support

- **Full-scale signals into cutoff jacks** (adds to known 6). The jack adds pitch with no depth control (`filter.rs:271`). The LFO page cables `out` (-1 to 1, so 10 octaves each way) straight into SVF `cutoff`. The Scale, Clamp, Subtract, and Ladder pages do the same with 0 to 1 signals. The filter sits pinned at its limits. The Add page does it right, with a factor of 0.01.
- **Multiply as a VCA in help pages** (adds to known 1). Thirteen pages under `docs/modules`, besides Multiply's own, use `loom.math.mul` with `gain`, among them Voice Spread, Selector, Random, Chance, and Macro. Known 1 names the seven example patches; these pages need the same pass. In `polysynth.ron`, `fm-feedback.ron`, and `subtractive.ron`, some Multiplies are attenuators (LFO depth, envelope amount), not VCAs, so they become Scale, not Amplifier.
- **Slew's glide example** does not glide (A-14).
- **A magic number where a module exists.** `crates/loom-app/library/Synth voice.ron` has `loom.math.constant` with `"value": 0.008333333`, labelled "Fine tune span": one semitone in pitch units. Pitch Constant at 1 st is that value, with its meaning on the tile.
- **An ADSR with sustain 0 where AD is meant.** `effect-chain.ron` and `plucked-string.ron` set `"sustain": 0.0` on an ADSR for a pluck. The newer patches use `"mode": 1.0`.

**Proposed fix.** Fix the examples in the same pass as known 1. **Touches:** help page notes, two example patches, one library patch (and its twin, `synth-voice.ron`, which a test keeps equal).

### A-27. Noise: pink and brown pass 1 often, not "a little"

`osc.rs:324`: "White stays within -1 to 1; pink and brown can peak a little above." Checked by render over 4 s, at a gain of 0.2: pink peaked at 0.4895 and brown at 0.4048, so the raw peaks were 2.45 and 2.02. The colours are matched in loudness, which is a good choice; the sentence is what is wrong.

**Proposed fix.** "Pink and brown often pass 1 and can reach about 2.5." **Touches:** one sentence.

### A-28. Linear time knobs with the default in the bottom 1%

Selector Fade is 0 to 1 s with a default of 0.005 (`route.rs:108-117`, "Not logarithmic: 0 must be reachable"). MIDI Controller Smoothing is 0 to 0.5 s, default 0.005. Random Glide is 0 to 5 s. Gate Shaper Delay is 0 to 2 s. The useful values all sit at the very start of the travel. `ParamMapping` has Linear, Logarithmic, and Decibels only.

**Proposed fix.** A time mapping that reaches 0, as the decibel mapping reaches −∞: 0 at the bottom, then logarithmic from a floor. It fits beside #951. Saved values keep their meaning, so this can wait.

### A-29. Small text and status slips

- **Catalogue:** MT-IO-02 Audio input reads "Specified", but `loom.io.audio-in` is built and has a help page.
- **Dynamics spec:** dynamics-eq-crossover.md line 58 says "`io.is_connected` decides". The code uses `!io.uses_default(...)` (`dynamics.rs:368`), which is what AGENTS.md asks for. Fix the spec line.
- **All-Pass page:** See also links `[Delay](loom.time.delay.md)`. That module is "Delay Line"; "Delay" is `loom.fx.delay`. Its `time` text, "Delay time of the all-pass loop", is jargon beside Delay Line's "How long the signal is delayed".
- **Voice Assigner notes** say "Note input" and "Voice assigner"; the modules are "MIDI Note" and "Voice Assigner".
- **Memory:** `logic.rs:544` calls Data mode "a D latch". The code samples A on B's rising edge (`logic.rs:632`), which is a flip-flop. A latch passes its input while the clock is high, which is Sample and Hold's Track. Its ports A and B carry three meanings by mode.
- **Compare:** "one short pulse" is exactly one sample (`logic.rs:349`); Pitch Quantiser and Scale and Tuning say "one-sample pulse". Hysteresis is fixed at 0 to 1 while Width has control ranges; on a pitch signal an octave is 0.1.
- **Convert:** the port text is "The converted value." It does not say that Hz is raw Hz on the cable (middle C gives 261.63), that level to dB uses the absolute value and stops at -120 dB, or that pitch is held at 1.0.
- **Remap** does not say what equal In low and In high give (Out low, `level.rs:671-673`).
- **Clock Divide** does not say that an Offset of N or more counts as N - 1 (`logic.rs:137`). **Euclidean Rhythm** does not say that a Rotation at or above Steps goes round.
- **Slew and One-Pole** both "smooth control signals". Neither page says which to pick: a constant rate, or a curve that slows as it arrives.
- **Code only:** `phase/warp.rs:178` passes `Smoothed::new(default, 0.005, sample_rate)` with the last two arguments swapped. It is harmless today because the two are multiplied.

### A-30. Whole-number controls are a Number on some tiles and a Knob on others

Number: MIDI Note `voices`, Voice Split `first`, Counter `steps`, MIDI Controller `controller`. Knob: Selector `count`, Scale and Tuning `scales`, and MIDI Controller `channel`, beside the Number on the same tile. Read from the descriptors; not seen on screen. **Proposed fix:** a count of things is a Number. **Touches:** three panels.

## Patterns

Rules a spec could adopt. Each would have prevented a class of findings above.

1. **A patch file names a choice; the engine numbers it.** (A-01)
2. **One list, one order.** Modules that share a list of values share the whole list, with the same numbering. (A-01, A-05)
3. **A share of a whole is saved as 0 to 1 and shown as a percent.** (A-02)
4. **The help page gives the saved range, then how it reads.** (A-03)
5. **A level trim is a linear gain with the decibel mapping; a value that is itself a level in dB is saved in dB.** One name for an output trim. (A-03)
6. **Gain is a loudness in dB. A plain multiplier is a Factor. A loop's own gain is Feedback.** (A-18, known 3)
7. **Rate is how often, in Hz. A length is a Time in seconds or a Note length at the tempo.** (A-05)
8. **A port or parameter name is lower case, whole words, joined by a hyphen; a number follows its word.** A registry test checks it. (A-07)
9. **A thru output has its input's name.** (A-07)
10. **An input that moves a position one step on is `clock`. An input that makes one thing happen is `trigger`. `reset` goes back to the start, and the first clock after it plays the first step.** (A-08, A-15)
11. **"Which one of N" travels on a cable as a phase: item k is k / N.** (A-12)
12. **A module that follows the bar by default starts, stops, and jumps with the transport.** (A-13, A-25)
13. **An input held at a floor is held at a ceiling too, wherever a curve is exponential.** (A-04)
14. **A module that suits audio runs per channel.** `Downmix` is for an input that only steers. (A-06)
15. **An on and off parameter is a choice named Off and On.** (A-21)
16. **A parameter the code rounds is declared a whole number.** (A-22)
17. **A help example that cables into a parameter's jack scales the signal first.** (A-26, known 6)
18. **A module that fills a role works with only the role's ports.** A registry test can check that every required input of the module is in the role. (A-10)
19. **A word has one job per module, and a mode never shares a name with a parameter.** (A-11)

## What looked right

Worth keeping as the model for new modules.

- **The help pages are generated and current.** The `--check` run passed, and every patch passes `loom check`. This audit could start from a table because of it.
- **ADR-0043 holds.** Every `is_connected` or `uses_default` use found is on the ADR's list of switched inputs and in `tests/normals.rs`: Transport Run, Dynamics sidechain, Logic's inputs, Chance's lanes, LFO and Euclidean Rhythm phase. Amplifier `level`, Multiply `b`, and Divide `b` declare a default of 1 and make no value in code.
- **Jacks that share a parameter's name add in the parameter's own unit:** filter Cutoff adds pitch, Delay Line and All-Pass Time add seconds, Phase Shift Offset adds cycles.
- **The phase family.** Every phase module names its ports `phase` in and `phase` out, follows the bar with no cable, guards NaN, and says so in one sentence. Counter into Step Select lands every step in its gate.
- **Trigger and gate outputs** are true to their names everywhere checked: one sample, or held.
- **Dynamics and Delay hide what a mode ignores,** and the text says which parameters each mode uses. Mix laws are stated: equal power on Delay and Reverb, linear on Dynamics.
- **Named choices are select lists.** A search of `crates/loom-modules/src` outside the test modules finds no radio or segmented widget.
- **Sibling panels match.** The four oscillators and Phase share Tune and Octave in one order. The four filters each have a response curve face with handles on the knobs below it.
- **Edge cases are guarded and written down:** Divide near zero (1e-9, the same in code, text, and catalogue), Remap with equal ends, Clamp and Random with crossed limits (they swap, and the text says "One end"), Crossover with crossed splits, Phase Wrap on NaN.
- **Seeds.** Noise, Chance, Random, Selector, and Voice Spread all have `seed`, 1 to 65535, with the same sentence.
- **Module names** are Title Case with a test, and summaries are plain and short.
- **The newer example patches** (`broken-pulse`, `hall-pluck`, `tape-echo`, `wandering-in-key`, `glass-chords`) use Amplifier as the VCA, the AD mode for plucks, and assignments for filter movement, and their comments match their wiring. They are the model for the older ones.
