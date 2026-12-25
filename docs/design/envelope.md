# Envelope Specification

How the Envelope (`core.mod.envelope`) turns a gate into a level: its modes, its six stages, its loop, and what happens when the mode changes while it plays.

- **Kind:** living specification.
- **Status:** Implemented (agreed in the navigator's D3 plan rulings, 2026-12-05).
- **Use case and requirements:** FR-LIB-04 (envelopes). Catalogue entry [MT-ENV-01](../product/module-catalogue.md).
- **Background:** [Envelopes](../learn/envelopes.md) explains the stages, why delay and hold exist, and why a looping envelope is a shaped LFO. [Triggers and gates](../learn/triggers-and-gates.md) explains the gate.
- **Prior art:** hardware and software envelope generators name their stages delay, attack, hold, decay, sustain, and release. We use the names and the order, not any product's design.
- **Source:** E-mu Systems, *SoundFont Technical Specification*, version 2.04, 2006: section 8.1.2, generators 33 to 38 (the volume envelope's delay, attack, hold, decay, sustain, and release), and section 9.1.7, Envelope Generators. It is cited only for the order of the six stages and for what delay and hold mean. [Sources and departures](#sources-and-departures) lists where we differ.
- **Issues:** [#35](https://github.com/brylie/LoomDSP/issues/35) (AD mode and curve), [#1027](https://github.com/brylie/LoomDSP/issues/1027) (AR, delay, hold, and loop).
- **Code:** the stage machine in `crates/kudelma-dsp/src/envelope.rs`; the module, its panel, and its preview in `crates/kudelma-modules/src/env.rs`.

## Goal

> I patch a gate into an Envelope and shape a note: a pluck with AD, a pad with ADSR, an organ with AR. A delay makes a second layer swell in after the first; a hold keeps a hit at full level before it falls; a loop turns the envelope into a shaped LFO that runs while I hold a key.

## Ports and parameters

| | |
|---|---|
| Input | `gate`: going high starts the envelope; in ADSR and AR, going low releases it |
| Outputs | `out`: the level, from 0 to 1. `end` (trigger): one frame when the envelope [ends](#end) |
| Display | `level`: the level, which the face stands for, to expose; `place`: where each voice is in its contour, for the dots |

| Parameter | Range | Default | Shown in |
|---|---|---|---|
| `attack` | 0.0005 to 10 s, logarithmic | 0.01 | every mode |
| `decay` | 0.0005 to 10 s, logarithmic | 0.2 | ADSR, AD |
| `sustain` | 0 to 1 | 0.7 | ADSR |
| `release` | 0.0005 to 10 s, logarithmic | 0.3 | ADSR, AR |
| `mode` | 0 ADSR, 1 AD, 2 AR | ADSR | every mode |
| `curve` | -1 to 1 | 0.5, a fast start with a slow tail, as a struck or plucked sound fades | every mode |
| `delay` | 0 to 5 s, linear, with ranges 0 to 0.1 s, 0 to 1 s, and 0 to 5 s | 0 | every mode |
| `hold` | 0 to 5 s, linear, with ranges 0 to 0.1 s, 0 to 1 s, and 0 to 5 s | 0 | ADSR, AD |
| `loop` | off or on | off | ADSR, AD |

- `delay` and `hold` are linear, so 0 is on the knob. *Why:* 0, no delay and no hold, is the common setting, and a logarithmic knob cannot reach it.
- Each has a range switch ([control ranges](control-ranges.md)): 0 to 0.1 s, 0 to 1 s (the default range), and 0 to 5 s. 0 is on every range. *Why:* on a linear 0 to 5 s knob the useful holds of a drum, 1 to 30 ms, would get less than one percent of the travel; the short range gives them the whole knob (navigator, #1073 build round 1, ruling 8).
- Times are not smoothed. A stage reads its time on every frame, so a modulated time takes effect at once.
- The new parameters come after the M1 ones, and `AR` after `AD`, so the index of every M1 parameter and choice stays as it was.
- `roles::ENVELOPE` is unchanged: `attack` and `release` are required, `decay` and `sustain` optional.

## Modes

- **ADSR** follows the gate: delay, attack, hold, decay to `sustain`, then the sustain level while the gate is high. The gate going low releases from the level it has.
- **AD** is a one-shot: delay, attack, hold, and decay to 0. The gate going low changes nothing, so a trigger (a one-sample gate) starts it too. `sustain` and `release` do not apply.
- **AR** rises to 1 while the gate is high and holds 1 until the gate goes low, then releases. `hold`, `decay`, `sustain`, and `loop` do not apply. *Why:* an AR is the shape of an organ key or a gate that fades in and out; a decay to a sustain of 1 would be the same with two knobs that do nothing.
- AHD is AD with a hold, and the six-stage envelope is ADSR with a delay and a hold. *Why:* two parameters give all five shapes the catalogue lists, and an M1 patch keeps its sound, since both default to 0.

## Stages

The stages run in this order: delay, attack, hold, decay, sustain, release.

- **Delay.** A rising gate starts it. The level holds where it was, and the attack starts when the delay has run.
  - If a decay or a release is running when the gate rises, it goes on falling through the delay, sample for sample as if the gate had not risen, towards the end it had, and the attack starts from the level it has reached. A fall that reaches its end holds there for the rest of the delay. *Why:* a held level would stop the fall in mid-air, and a jump to its end would click (navigator, D3 plan r1; #1073 build round 1, ruling 6).
  - A gate that falls again during a delay that carries a release, in ADSR or AR, lets the same release go on: it does not start again.
  - From any other stage (idle, an attack, a hold, a sustain), the level holds.
  - A new rising gate during the delay starts the delay again. A fall it carries goes on.
  - The gate going low during the delay releases from the present level in ADSR and AR. In AD it changes nothing.
- **Attack.** Rises from the level it starts at to 1, over the full `attack` time.
- **Hold.** After the attack reaches 1, the level stays at 1 for `hold`, then the decay starts. In ADSR, the gate going low during the hold releases. In AD the hold runs on. AR has no hold.
- **Decay.** Falls from 1 to `sustain` (ADSR) or to 0 (AD).
- **Sustain.** Holds `sustain` (ADSR) or 1 (AR) while the gate is high.
- **Release.** Falls from the level it starts at to 0.

Each timed stage (attack, decay, release) takes its set time from whatever level it starts at. *Why:* a retrigger does not click, and the time stays the knob's value.

### Frame rules

Delay and hold count whole frames: `N` is `delay` (or `hold`) times the sample rate, rounded to the nearest whole number. A stage with `N` of 0 takes no frame: it is passed in the same frame.

- The gate rises on frame `r`. The level holds on frames `r` to `r + N - 1`, and the attack's first step lands on frame `r + N`. With `N` of 0 that is frame `r`, as with no delay.
- The attack reaches 1 on frame `a`. The level is 1 on frames `a + 1` to `a + N`, and the decay's first step lands on frame `a + N + 1`. With `N` of 0 that is frame `a + 1`, as with no hold.
- A stage compares the frames it has spent with `N` on every frame, so a modulated delay or hold takes effect at once, and one that falls below the frames already spent ends the stage on that frame.

*Why:* with both at 0, every stage lands on the frame it did before delay and hold came, so an M1 patch at a curve of 0 and above sounds the same, sample for sample.

### Retrigger

A rising gate during the attack, the hold, the decay, the sustain, or the release starts the delay (or, with no delay, a new attack) from the present level. The attack takes the full `attack` time up to 1.

### Loop

- While the gate is high, the end of the decay starts the attack again, from the level the decay reached. The hold repeats; the delay does not.
- In AD the envelope cycles from 0 to 1 and back to 0. When the gate goes low, the cycle running finishes, and the envelope stops at 0.
- In ADSR it cycles between `sustain` and 1. The gate going low releases.
- Each timed stage takes whole frames, and the progress can add one frame where a time is not a whole number of frames, so a looped cycle can run about two frames longer or half a frame shorter than its stage times add up to. A loop drifts against a clock; it is not a tempo-locked LFO.
- Loop applies only at the end of a decay. Switched on during a sustain, it takes effect at the next note. *Why:* the sustain has no end to loop from; starting an attack the moment the switch moves would be a new rule of its own.
- AR has no decay, so the loop does not apply. Its stored value stays, and applies again when the mode goes back to ADSR or AD.

## End

`end` is high for one frame when the envelope finishes, as the [Function generator's](modulation-sources.md) `end` is. *Why:* one envelope can start the next, step a sequencer, or start itself again, with no comparator.

- **It fires on the frame the level reaches 0 at the end of the last stage:** the release in ADSR and AR, and the decay in AD. A decay to a `sustain` of 0 is not the end of an ADSR, as the release is still to come.
- **A gate that rises again before then cancels it.** Also when a delay follows, and the old fall reaches 0 in the delay. *Why:* the envelope did not end, a new note took it over.
- **With Loop on, each pass that falls to 0 fires it,** so `end` can count loops. In ADSR a pass falls to `sustain`, so this happens only with a `sustain` of 0.
- **At rest it is silent:** it never fires at load, after a reset, or while the level stays at 0.
- **Patched into its own `gate`,** with AD, it repeats the envelope: each pass is the delay, attack, hold, and decay. With Delay at 0, the cable's one frame of delay puts the new attack's first step on the frame after the end.

## Curve

Each timed stage has progress `x` from 0 to 1 over its time. The shaping power is `k = 2^(3 curve)`, from 1/8 to 8, between its start and end levels:

- At curve 0 and above (`k` of 1 or more), a rising stage is `1 - (1 - x)^k` and a falling stage is `(1 - x)^k`: a fast start with a slow tail, as on analogue envelopes.
- Below curve 0 (`k` below 1), a rising stage is `x^(1/k)` and a falling stage is `1 - x^(1/k)`: a slow start, the mirror of the shape above 0.
- At curve 0 every stage is linear. Delay, hold, and sustain are flat, so the curve does not touch them.

*Why:* one number gives the plucked and the swelling shapes. *Why the mirror below 0:* `(1 - x)^k` with `k` below 1 turns vertical at the end of a stage, so the last frame jumped by a quarter to a half of the stage's span, a click that Loop repeats on every cycle. The mirror's slope is never steeper than `1/k`, so no stage ends with a jump (navigator, #1073 build round 1, ruling 7). This changed the M1 shape below curve 0.

## Changing the mode

A change of `mode` while the envelope plays never makes the level jump. The rules:

1. A switch never moves the level. It changes only the stage or the stage's end.
2. Every change between ADSR and AD keeps the M1 rule, so M1 patches and their renders stay as they are.
3. To AR with the gate high: a decay or a sustain starts an attack from the present level to 1, over the attack time. A delay, an attack, or a hold goes on, and then AR's held 1 follows.
4. To AR with the gate low: a delay, an attack, a hold, a decay, or a sustain releases from the present level. Idle and a release go on.
5. From AR's held 1: to ADSR it decays to `sustain`, and to AD it decays to 0.
6. To ADSR or AD during a delay, an attack, or a hold: it goes on. The decay then follows the new mode, and if the gate is already low, ADSR releases after it.
7. A release goes on in every mode, and ends at 0.
8. The loop applies only at the end of a decay in ADSR or AD with the gate high.

What each stage does when the mode changes to the one in the column. "Goes on" means the stage keeps running as it was.

| Stage | Gate | To ADSR | To AD | To AR |
|---|---|---|---|---|
| Idle | either | goes on | goes on | goes on |
| Delay | high | goes on | goes on | goes on, then attack, then held 1 |
| Delay | low (AD only) | goes on, then attack, hold, and decay, then release | goes on | releases |
| Attack | high | goes on | goes on | goes on, then held 1 |
| Attack | low (AD only) | goes on, then hold and decay, then release | goes on | releases |
| Hold | high | goes on | goes on | goes on, then held 1 |
| Hold | low (AD only) | goes on, then decay, then release | goes on | releases |
| Decay | high | restarts towards `sustain` | restarts towards 0 | attacks to 1 |
| Decay | low (AD only) | releases | restarts towards 0 | releases |
| Sustain (ADSR) | high | | decays to 0 | attacks to 1 |
| Held 1 (AR) | high | decays to `sustain` | decays to 0 | |
| Release | either | goes on | goes on | goes on |

- A delay that carries a running release, switched to a mode that releases, lets the same release go on. A delay that carries a decay keeps its end through a mode change, so the level never jumps.
- *Why "restarts" in a decay:* the decay's end depends on the mode, so keeping the old start and progress would make a click. The decay starts again from the present level towards its new end, over the decay time.

### A modulated mode

A modulated `mode` rounds to the nearest choice and is held inside 0 to 2. An assignment's depth is a share of the whole range, so a depth of 0.5 from ADSR reaches AD and a depth of 1 reaches AR. A modulated `loop` is on at 0.5 and above.

## Panel

- The face first, the tile's full width: the contour ([module faces](module-faces.md#the-contour-form)). Its handles move the times and the sustain level, and a white dot shows where each playing voice is. *Why no Level light:* the dots show the level, on the shape that makes it (Brylie, 2026-12-18). The face stands for the `level` display, so it can still be exposed on a sub-patch, where it draws as a light (navigator, 2026-12-19).
- The Mode list and the Loop switch stand on the face, in its title band: Mode at the top left, Loop at the top right. In AR, Loop hides and Mode stays at the left. The tile is 21 units wide and 12 tall.
- Then the seven values, each a symbol over its number, in the order the stages run: Delay, Attack, Hold, Decay, Sustain, Release, and Curve last. *Why:* a player reads the envelope from left to right as it plays.
- A value the mode does not use is hidden, with its handle, and the others close up ([ADR-0030](../adr/0030-panels-hide-controls-a-mode-does-not-use.md)); the inspector says "Not used in" the mode.

### The face's shape

- It draws one cycle in the order the stages run: delay at 0, attack, hold at 1, decay, the sustain's plateau, and release, each only where the mode has it. AD has no plateau or release; AR has no hold or decay, and its plateau is at 1.
- In ADSR with Loop on, the plateau's place shows the cycle the loop repeats: a rise from `sustain` to 1, the hold, and a fall back to `sustain`. *Why:* a looping ADSR never sits at the sustain level while the gate is held, and the cycle shows the loop's range.
- Each stage takes its true time. The plateau takes a fixed quarter of the width (Brylie, 2026-12-18). A stage of 0 has no width. *Why not a least width:* times are relative, and a picture that stretches a short attack says it is longer than it is.
- A loop draws as one cycle. *Why:* a gate's length is not known, so how many cycles it plays is not known either.
- A value that the mode hides does not change the drawing.
- The module reports where it is as the `place` display value: its stage's number (delay 1, attack 2, hold 3, decay 4, sustain 5, release 6) plus how far through the stage it is, and 0 at idle. The face puts the dot there on the drawn shape.

## Sources and departures

The source fixes the order of the six stages, and the meaning of a delay (a wait between the gate rising and the attack) and a hold (a time at full level between the attack and the decay). It is not followed in these ways:

- Each stage takes its set time from any start level. In the source, a decay and a release are times for a 100% change (generators 36 and 38).
- A retrigger starts from the present level. In the source, a key-on starts the delay with the envelope at zero (section 9.1.7); it describes no retrigger from a running level.
- A delay holds the present level, or carries a running decay or release. In the source, the envelope is at zero during the delay.
- AD ignores the gate going low. In the source, a key-off always enters the release.
- The loop is our own.
- AR and AHD are subsets of the six stages, not modes of the source.
- Attack, decay, and release are bent by one `curve`. In the source, the volume envelope's attack is linear in amplitude (generator 34), and its decay and release are linear in decibels (generators 36 and 38).
- `sustain` is a level from 0 to 1. In the source, it is a decrease below the peak, in centibels of attenuation (generator 37).

## Acceptance criteria

- [x] With no delay, no hold, and no loop, the envelope gives the same samples as the M1 envelope, bit for bit, through random gates, retriggers, resets, and changes between ADSR and AD, at three curves of 0 and above (`kudelma-dsp` test), and `envelope.wav` does not move. A patch saved with curve 0 plays these same samples. `envelope_ad.wav`, at curve -0.3, moved once, with the new shape below curve 0.
- [x] A delay and a hold of 0, 1, and 480 frames land the attack's and the decay's first steps on the frames the frame rules give. At 44.1 kHz, 10.4 frames take 10 and 10.6 take 11, and a time set below the frames already spent ends the stage on that frame.
- [x] A release goes on through a delay sample for sample, also when the gate falls again during the delay. AD's decay goes on through a delay sample for sample, and a level that is not falling holds for the delay's frames.
- [x] A retrigger during a delay starts it again; the gate falling during a delay releases in ADSR and AR and does nothing in AD; the gate falling during a hold releases in ADSR and does nothing in AD.
- [x] AR rises to 1, holds it, and releases, whatever `hold`, `decay`, `sustain`, and `loop` say.
- [x] AD with loop cycles while the gate is high, with the hold and without the delay, with a hold at 1 in every cycle, and finishes its cycle as a held gate would when the gate falls during an attack; ADSR with loop cycles between `sustain` and 1.
- [x] Every one of the 44 cells of the mode-change table leads to the stage the table gives, goes on as it was where the table says so, settles where the new mode holds while the gate is high, and is free of clicks: no step larger than one frame of the steepest stage, at block sizes 1, 77, and 512.
- [x] At curve -1 and 1, in every mode and with loop on, no frame steps further than the curve's steepest slope allows.
- [x] A modulated `mode` reaches AD and AR, and a modulated `loop` turns the loop on.
- [x] Reference renders at block sizes 1, 77, and 512: all six stages with a release carried through a delay (`envelope_dahdsr`), AR with a retrigger in the release (`envelope_ar`), and AD with loop and retriggers in a delay, a hold, and a looped cycle (`envelope_loop`).
- [x] The preview draws the delay and the hold, AR's plateau at 1, and an ADSR loop's cycle in place of the plateau, and is not changed by a hidden knob.
- [x] `end` fires once, on the frame an AD's decay or an ADSR's or AR's release reaches 0, and not when the gate falls or at a sustain of 0. A retrigger cancels it, a loop fires it at each pass that reaches 0, and it is the same at block sizes 1, 77, and 512 (`env` tests).
- [x] `end` patched into its own `gate` repeats an AD every attack plus decay, with Delay and Hold at 0 (`tests/engine.rs`).

## Out of scope

- The character trait (TR-05): plucked and slow, lagging responses.
- Velocity or key tracking of the times.
- A loop that runs after the gate falls, or a fixed number of loops.
