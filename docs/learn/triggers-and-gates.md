# Triggers and gates

What a gate and a trigger are, why an input switches at two thresholds, why a Kudelma trigger lasts exactly one sample, why inputs count rising edges, and why a 1 ms pulse was rejected. For musicians and developers who wire events between modules.

- **Kind:** explainer.
- **Used by:** [ADR-0007](../adr/0007-polymorphic-signal-model.md#triggers) (signal model), [ADR-0068](../adr/0068-gate-inputs-switch-with-hysteresis.md) (the two thresholds), [port ranges](../design/port-ranges.md), [clock and transport specification](../design/clock.md), [arrangement specification](../design/arrangement.md).
- **Related:** [Phase and cycles](phase-and-cycles.md), which makes triggers from wraps.
- **Code:** `kudelma_core::signal::trigger`, `kudelma_core::signal::EdgeDetector`, `kudelma_core::signal::GateReader`.

## Gates and triggers

A **gate** is a level. It is high while something is true: a key is held, a note is on. Its length means something, because an envelope stays at its sustain level for as long as the gate stays high.

A **trigger** is an event. It says "now": a loop ended, a bar began, a clock ticked. Its length means nothing. Only the moment it starts matters.

Both travel on the same kind of cable, a yellow gate cable. A trigger has no type of its own. It is a gate that happens to be very short ([ADR-0007](../adr/0007-polymorphic-signal-model.md#triggers)). So any gate can be used as a trigger, and any trigger can open a gate.

## Rule 1: high above 0.2, low below 0.1

An input goes high when its value rises **above 0.2**, and goes low again only when it falls **below 0.1**. In between, it stays as it was. Outputs send exactly 1.0 or 0.0. Under the "1.0 = 10 V" model, that is high above 2 V and low below 1 V.

| Input | 0.0 | 0.15 | 0.25 | 0.15 | 0.05 | 0.15 |
|---|---|---|---|---|---|---|
| Reads | low | low | **high** | **high** | low | low |

So a gate of 10 V (1.0) and a gate of 5 V (0.5) are both high, and 0 V is low. NaN reads low. *Why 0.2 to rise:* many sources send a gate at about half scale, and a rule of "above 0.5" read a 5 V gate as low, so notes went missing. 0.2 is well clear of 0 V, so a quiet signal near zero does not open a gate by accident.

## Rule 2: a trigger is one sample long

A trigger output is 1.0 for exactly one sample and 0.0 on every other sample:

| Sample | 0 | 1 | 2 | 3 | 4 | 5 |
|---|---|---|---|---|---|---|
| Trigger | 0.0 | 0.0 | 1.0 | 0.0 | 0.0 | 0.0 |

*Why one sample:* it is the only length that is exact. The event happened on sample 2, and the cable says so.

### The wrong turn: a 1 ms pulse

Eurorack modules usually send triggers as short pulses of a few milliseconds, and a pulse that long is easy to see on a scope. A fixed pulse looks friendly, but it fails in two ways.

- **Close triggers merge.** At 48 kHz, 1 ms is 48 samples. Two triggers 20 samples apart would each start a 48-sample pulse, and the second starts while the first is still high. The input sees one long high, and so one trigger. A counter that counts bars would lose a bar. The arrangement features ([ADR-0012](../adr/0012-arrangement-from-phase-driven-primitives.md)) count triggers, so a lost trigger is a wrong bar count.
- **The length changes with the sample rate.** 1 ms is 48 samples at 48 kHz and 44.1 samples at 44.1 kHz. A fraction of a sample cannot be sent, so the pulse would differ by device. Kudelma promises the same output for the same patch ([determinism](../../AGENTS.md#hard-rules)).

The price of one sample is that it is invisible on a scope. That is a display problem, so the display solves it: scopes and cable activity stretch a trigger so people can see it. The signal on the cable stays one sample long.

## Rule 3: inputs count rising edges

An input does not ask "is the signal high?" for a trigger. It asks "is the signal high now, and was it low one sample ago?" That is a **rising edge**.

| Sample | 0 | 1 | 2 | 3 | 4 | 5 | 6 |
|---|---|---|---|---|---|---|---|
| Input | 0.0 | 1.0 | 1.0 | 1.0 | 0.0 | 1.0 | 0.0 |
| Rising edge | no | **yes** | no | no | no | **yes** | no |

A held gate counts once, when it starts. That is why a gate works as a trigger: a key that is held for a second still gives one event. And it is why a one-sample trigger works: it is high for one sample, and that sample follows a low one.

There is a minimum gap. Two triggers need at least one low sample between them. Two high samples in a row are one rising edge.

## When a pulse must be longer

A trigger says when something starts, and nothing about how long it lasts. An envelope with a sustain needs to know that, or the note ends as soon as it begins. Gate Shaper gives a trigger a length: each rising edge starts a gate as long as you set, in seconds or in notes, counted in whole samples. It can also start the gate later, and it fires a trigger when the gate ends, so one event can follow another.

Inside a patch that is the only reason to make a pulse longer, because every module looks at every sample. Outside it there is another. At 48 kHz one sample lasts about 21 µs. A hardware module that reads its trigger input once per millisecond can miss it.

Two things to know when you stretch a pulse:

- **The wrong turn above comes back.** If the next trigger arrives while the gate is still high, the two join, and the receiver sees one. Keep the length shorter than the gap between triggers.
- **A pulse exactly as long as the gap never goes low.** One gate ends on the sample the next one starts, so there is no low sample between them and no second rising edge (rule 3).

## The first sample

When a module starts, there is no sample before it. Kudelma counts the one before the first as **low**. An input that is high from the very first sample fires once, on sample 0. *Why:* the transport's bar trigger fires on the first sample of bar 1. If the first sample did not count, a patch that starts at the beginning of a bar would miss bar 1. After `Module::reset` the input counts as low again.

## Why two thresholds

With one threshold, a signal that hovers near it crosses it again and again. Take a slow LFO used as a gate, or an envelope with a little noise on it: each wobble across the line is a new rising edge, and a counter or a sequencer moves on many steps where you meant one. This is called **chatter**.

Two thresholds stop it. Once the input is high, a dip to 0.15 or 0.12 does not turn it off; it must fall below 0.1 first. Once it is low, a bump to 0.15 does not turn it on; it must rise above 0.2. A slow ramp from 0 up to 0.3 and back switches once on the way up, at 0.2, and once on the way down, at 0.1. Electronics calls this **hysteresis**, and a circuit that does it a Schmitt trigger.

The gap costs one bit of state for each input, which the module keeps from one sample to the next. So the result is the same at any block size, and a patch stays deterministic.

*Why the low threshold is 0.1 and not lower:* a common suggestion for modular gear is to fall back below about 0.1 V (0.01 here). That wider gap rejects more noise, but some slow sources never get that low. A unipolar LFO with a small offset, or an envelope that decays to a floor, may bottom out at 0.05: with a low threshold of 0.01 its gate would never close. 0.1 closes it, and gives up a little noise rejection for that ([ADR-0068](../adr/0068-gate-inputs-switch-with-hysteresis.md)).

### On and off parameters are not gates

A toggle or a switch parameter, such as a mute, is on at 0.5 and above, whatever moves it: the knob or a modulation assignment. It has one midpoint and no hysteresis. *Why:* the two thresholds are about voltages on a cable. A parameter's value sits in its own range, and its midpoint is where a switch flips. To drive a switch from a cable with the gate rule, patch the cable to a gate input.

## Windows and crossings

A gate input asks one question: is this signal high? Compare asks the same question about any signal against any threshold, B, and it can ask it in a few ways.

- **Above or below.** The plain test, with hysteresis as above: once A is past B, it must come back by the hysteresis amount before the gate falls. The threshold is B, not 0.2, and the band is a knob.
- **Equal.** Two continuous signals are almost never exactly equal, so "equal" means "within a tiny band": 0.00001 either side. That is far below a cent of pitch and far above the rounding of a number up to about 10, so a step counted by a Counter equals the same step typed into a knob.
- **Inside a window.** High while A is within a set distance of B, the window's half-width. Electronics builds this from two comparators, one for each edge of the window, joined by an And. A window gate tells you "the level is about right": an envelope in its sustain, a pitch near a target, an LFO near its middle.
- **Crossing.** Rises gives one pulse when A goes above B, and Falls one pulse when A goes below B. Each is an edge of an Above or a Below test, so the hysteresis still stops a noisy crossing from giving a burst of pulses. A crossing is an event, so these modes give triggers, one sample long, not gates.

The first sample matters here too. A Compare that starts while A is already above B has seen no crossing, so it fires nothing. That is the one place it differs from an edge detector, which fires when its input is high on its first sample: an edge detector reads a gate that may have been raised to start something, while a comparison that happens to be true has not crossed anything.

## In Kudelma

| Piece | What it does |
|---|---|
| `signal::trigger(fired)` | Gives 1.0 for the sample of the event, 0.0 otherwise. Every trigger output uses it. |
| `signal::EdgeDetector` | Finds rising edges on an input. Keep one in the module, call `rising` once per sample. Its state carries over between blocks, so the result does not depend on block size ([block-size invariance](block-size-invariance.md)). |
| `signal::GateReader` | Reads a gate input with the two thresholds: high above `GATE_HIGH` (0.2), low below `GATE_LOW` (0.1). Keep one per input, call `read` once per sample. `EdgeDetector` holds one, and its `is_high` gives the same level its edges come from. |

## Further reading

- [VCV Rack voltage standards](https://vcvrack.com/manual/VoltageStandards), on how gates and triggers are sent and read in a modular system, including the two thresholds of a Schmitt trigger.
