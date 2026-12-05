# Envelope Specification

How the Envelope (`loom.env.envelope`) turns a gate into a level: its modes, its six stages, its loop, and what happens when the mode changes while it plays.

- **Kind:** living specification.
- **Status:** Implemented (agreed in the navigator's D3 plan rulings, 2026-12-05).
- **Use case and requirements:** FR-LIB-04 (envelopes). Catalogue entry [MT-ENV-01](../product/module-catalogue.md).
- **Background:** [Envelopes](../learn/envelopes.md) explains the stages, why delay and hold exist, and why a looping envelope is a shaped LFO. [Triggers and gates](../learn/triggers-and-gates.md) explains the gate.
- **Prior art:** hardware and software envelope generators name their stages delay, attack, hold, decay, sustain, and release. We use the names and the order, not any product's design.
- **Source:** E-mu Systems, *SoundFont Technical Specification*, version 2.04, 2006: section 8.1.2, generators 33 to 38 (the volume envelope's delay, attack, hold, decay, sustain, and release), and section 9.1.7, Envelope Generators. It is cited only for the order of the six stages and for what delay and hold mean. [Sources and departures](#sources-and-departures) lists where we differ.
- **Issues:** [#35](https://github.com/brylie/LoomDSP/issues/35) (AD mode and curve), [#1027](https://github.com/brylie/LoomDSP/issues/1027) (AR, delay, hold, and loop).
- **Code:** the stage machine in `crates/loom-dsp/src/envelope.rs`; the module, its panel, and its preview in `crates/loom-modules/src/env.rs`.

## Goal

> I patch a gate into an Envelope and shape a note: a pluck with AD, a pad with ADSR, an organ with AR. A delay makes a second layer swell in after the first; a hold keeps a hit at full level before it falls; a loop turns the envelope into a shaped LFO that runs while I hold a key.

## Ports and parameters

| | |
|---|---|
| Input | `gate`: going high starts the envelope; in ADSR and AR, going low releases it |
| Output | `out`: the level, from 0 to 1 |
| Display | `level`: the level, for the light |

| Parameter | Range | Default | Shown in |
|---|---|---|---|
| `attack` | 0.0005 to 10 s, logarithmic | 0.01 | every mode |
| `decay` | 0.0005 to 10 s, logarithmic | 0.2 | ADSR, AD |
| `sustain` | 0 to 1 | 0.7 | ADSR |
| `release` | 0.0005 to 10 s, logarithmic | 0.3 | ADSR, AR |
| `mode` | 0 ADSR, 1 AD, 2 AR | ADSR | every mode |
| `curve` | -1 to 1 | 0 | every mode |
| `delay` | 0 to 5 s, linear | 0 | every mode |
| `hold` | 0 to 5 s, linear | 0 | ADSR, AD |
| `loop` | off or on | off | ADSR, AD |

- `delay` and `hold` are linear, so 0 is on the knob. *Why:* 0, no delay and no hold, is the common setting, and a logarithmic knob cannot reach it.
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
  - If a release is running when the gate rises, the release goes on falling through the delay, sample for sample as if the gate had not risen, and the attack starts from the level it has reached. *Why:* a held level would stop the fall in mid-air, and a jump to 0 would click (navigator, D3 plan r1).
  - A gate that falls again during that delay, in ADSR or AR, lets the same release go on: it does not start again.
  - From any other stage, the level holds.
  - A new rising gate during the delay starts the delay again. A release it carries goes on.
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

*Why:* with both at 0, every stage lands on the frame it did before delay and hold came, so an M1 patch sounds the same, sample for sample.

### Retrigger

A rising gate during the attack, the hold, the decay, the sustain, or the release starts the delay (or, with no delay, a new attack) from the present level. The attack takes the full `attack` time up to 1.

### Loop

- While the gate is high, the end of the decay starts the attack again, from the level the decay reached. The hold repeats; the delay does not.
- In AD the envelope cycles from 0 to 1 and back to 0. When the gate goes low, the cycle running finishes, and the envelope stops at 0.
- In ADSR it cycles between `sustain` and 1. The gate going low releases.
- Loop applies only at the end of a decay. Switched on during a sustain, it takes effect at the next note. *Why:* the sustain has no end to loop from; starting an attack the moment the switch moves would be a new rule of its own.
- AR has no decay, so the loop does not apply. Its stored value stays, and applies again when the mode goes back to ADSR or AD.

## Curve

Each timed stage has progress `x` from 0 to 1 over its time. The shaping power is `k = 2^(3 curve)`, from 1/8 to 8. A rising stage is `1 - (1 - x)^k` and a falling stage is `(1 - x)^k`, between its start and end levels. At curve 0 every stage is linear. Above 0 is a fast start with a slow tail, as on analogue envelopes, and below 0 a slow start. Delay, hold, and sustain are flat, so the curve does not touch them. *Why:* one number gives the plucked and the swelling shapes.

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
| Delay | low (AD only) | goes on, then attack and decay, then release | goes on | releases |
| Attack | high | goes on | goes on | goes on, then held 1 |
| Attack | low (AD only) | goes on, then decay, then release | goes on | releases |
| Hold | high | goes on | goes on | goes on, then held 1 |
| Hold | low (AD only) | goes on, then decay, then release | goes on | releases |
| Decay | high | restarts towards `sustain` | restarts towards 0 | attacks to 1 |
| Decay | low (AD only) | releases | restarts towards 0 | releases |
| Sustain (ADSR) | high | | decays to 0 | attacks to 1 |
| Held 1 (AR) | high | decays to `sustain` | decays to 0 | |
| Release | either | goes on | goes on | goes on |

- A delay that carries a running release, switched to a mode that releases, lets the same release go on.
- *Why "restarts" in a decay:* the decay's end depends on the mode, so keeping the old start and progress would make a click. The decay starts again from the present level towards its new end, over the decay time.

### A modulated mode

A modulated `mode` rounds to the nearest choice and is held inside 0 to 2. An assignment's depth is a share of the whole range, so a depth of 0.5 from ADSR reaches AD and a depth of 1 reaches AR. A modulated `loop` is on at 0.5 and above.

## Panel

- The shape preview first, 18 units wide, with the Level light at the end of its row.
- Then a row with the Mode list and the Loop toggle, with a free row under it, so the Loop caption under its switch keeps clear of the knobs' focus rings. The tile is 21 units wide and 11 tall.
- Then the seven knobs, in the order the stages run: Delay, Attack, Hold, Decay, Sustain, Release, and Curve last. *Why:* a player reads the envelope from left to right as it plays.
- A knob the mode does not use is hidden, and the others close up ([ADR-0030](../adr/0030-panels-hide-controls-a-mode-does-not-use.md)); the inspector says "Not used in" the mode.

### The preview

- It draws one cycle in the order the stages run: delay at 0, attack, hold at 1, decay, the sustain's plateau, and release, each only where the mode has it. AD has no plateau or release; AR has no hold or decay, and its plateau is at 1.
- Timed stages, the delay, and the hold use their times, each at least 12 percent of the total time or 30 ms, whichever is longer, so a short stage stays visible. The plateau is one fifth of the total time.
- A loop draws as one cycle. *Why:* a gate's length is not known, so how many cycles it plays is not known either.
- A knob that the mode hides does not change the drawing.

## Sources and departures

The source fixes the order of the six stages, and the meaning of a delay (a wait between the gate rising and the attack) and a hold (a time at full level between the attack and the decay). It is not followed in these ways:

- Each stage takes its set time from any start level. In the source, a decay and a release are rates for a full-scale change.
- A retrigger starts from the present level. In the source, the delay is at zero.
- A delay holds the present level, or carries a running release. In the source, the envelope is at zero during the delay.
- AD ignores the gate going low. In the source, a key-off always enters the release.
- The loop is our own.
- AR and AHD are subsets of the six stages, not modes of the source.
- Attack, decay, and release are bent by one `curve`. The source defines its own fixed shapes in decibels.

## Acceptance criteria

- [x] With no delay, no hold, and no loop, the envelope gives the same samples as the M1 envelope, bit for bit, through random gates, retriggers, resets, and changes between ADSR and AD, at three curves (`loom-dsp` test), and `envelope.wav` and `envelope_ad.wav` do not move.
- [x] A delay and a hold of 0, 1, and 480 frames land the attack's and the decay's first steps on the frames the frame rules give.
- [x] A release goes on through a delay sample for sample, also when the gate falls again during the delay.
- [x] A retrigger during a delay starts it again; the gate falling during a delay releases in ADSR and AR and does nothing in AD; the gate falling during a hold releases in ADSR and does nothing in AD.
- [x] AR rises to 1, holds it, and releases, whatever `hold`, `decay`, `sustain`, and `loop` say.
- [x] AD with loop cycles while the gate is high, with the hold and without the delay, and finishes its cycle when the gate falls; ADSR with loop cycles between `sustain` and 1.
- [x] Every cell of the mode-change table is free of clicks: no step larger than one frame of the steepest stage, at block sizes 1, 77, and 512.
- [x] A modulated `mode` reaches AD and AR, and a modulated `loop` turns the loop on.
- [x] Reference renders at block sizes 1, 77, and 512: all six stages with a release carried through a delay (`envelope_dahdsr`), AR with a retrigger in the release (`envelope_ar`), and AD with loop and retriggers in a delay, a hold, and a looped cycle (`envelope_loop`).
- [x] The preview draws the delay and the hold, AR's plateau at 1, and is not changed by a hidden knob.

## Out of scope

- The character trait (TR-05): plucked and slow, lagging responses.
- Velocity or key tracking of the times.
- A loop that runs after the gate falls, or a fixed number of loops.
