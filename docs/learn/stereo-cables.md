# Stereo cables

Why Kudelma works out which cables carry stereo instead of making every cable stereo, why most modules run as two copies, what happens when stereo meets an input that wants mono, and why a mono sound is panned but a stereo one is balanced.

- **Specification:** [Stereo cables](../design/stereo.md)
- **Decision:** [ADR-0020](../adr/0020-inferred-channel-count.md)

## What a stereo signal is

A stereo signal is two signals that belong together: one for the left speaker and one for the right. Where a sound seems to sit between the speakers depends on how the two differ.

| Left | Right | What you hear |
|---|---|---|
| 0.5 | 0.5 | A sound in the centre. |
| 0.5 | 0.0 | A sound on the left. |
| 0.5 | 0.4 | Slightly left of centre. |
| 0.5 | -0.5 | Wide and hollow, hard to place. |

In Eurorack, stereo is two cables: one per side, often into a "dual" module that has two of everything. That works, but a stereo chain of five modules is ten cables and five dual modules, and turning one cutoff knob means turning two.

## Why not stereo on every cable

Most cables in a modular patch are not audio. They carry LFOs, envelopes, pitch, gates, and phases. An LFO is the same on both sides, so a stereo LFO cable is two copies of the same numbers. Computing it twice wastes CPU and memory, and in a large patch the waste is most of the work.

So Kudelma lets stereo exist only where something makes it: a stereo sample, a panner, a stereo reverb. From there it spreads only through inputs that ask for it, which are usually audio inputs. A module that receives stereo there runs once per side, so all its outputs become stereo, even an envelope or a gate it makes from the audio. Control inputs and modulation never start this on their own: a stereo cable into a cutoff input is averaged to one value, and the LFO cables around it stay mono.

## Why it is worked out when the patch compiles

The engine could look at the samples and ask "are left and right the same?". That would make the CPU cost change with the music. A patch that runs fine in a quiet passage could overload in a loud one, mid-performance. The audio thread needs to know its work in advance.

The patch itself already holds the answer. If a stereo source feeds a filter, the filter's output is stereo, whatever the samples are. So the engine works out every cable's width once, on the control thread, when the patch changes. Then the audio thread just runs the plan.

A recording is the one source whose width is in its data. A Buffer Reader that holds a stereo loop is stereo, and the patch writes down how many channels the loop has. So the width is known before the audio has loaded, or when the file is missing, and opening a patch never changes it. Only loading or clearing the audio does ([ADR-0070](../adr/0070-a-module-can-widen-by-its-audio.md)).

## Why most modules run as copies

A filter does not care about stereo. Filtering the left side and filtering the right side are two separate jobs that happen to use the same knob settings. So the engine runs two copies of the filter, one per side, each with its own memory of past samples. The module's code is the same mono code it always was.

This is the same idea as a dual module in Eurorack, except the engine does the doubling, and both copies share one panel.

Some modules do care about both sides at once:

- A **panner** turns one signal into two.
- A **stereo reverb** mixes the sides on purpose, to sound wide.
- A **linked limiter** must turn both sides down together, or the sound would lean to one side when it acts.

These declare stereo ports and handle both channels themselves. The engine never copies them.

## When stereo meets a mono input

A filter's cutoff input wants one number per sample. What should it read if a stereo cable arrives?

The obvious answer is to add the two sides. It fails for the most common case, a mono sound sent to both speakers:

| Left | Right | Left + Right | (Left + Right) / 2 | Left only |
|---|---|---|---|---|
| 0.5 | 0.5 | 1.0 (twice as loud) | 0.5 | 0.5 |
| 0.5 | 0.0 | 0.5 | 0.25 | 0.5 |
| 0.0 | 0.5 | 0.5 | 0.25 | 0.0 (lost) |

Adding doubles the centred signal, which is a jump of 6 dB. Taking the left side silently loses anything panned right. The mean keeps a centred signal at its level and hears both sides, so Kudelma downmixes audio to mono with the mean. (This is not wave folding, which bends a waveform to add harmonics. A downmix only mixes the two sides.)

A fourth method is common in broadcast: equal power, `(left + right) / √2`. Two unrelated signals, such as the two sides of a wide reverb, add up in power rather than in level, so dividing by √2 keeps their loudness. But a centred mono signal comes back 3 dB louder. Patches feed control inputs with LFOs and envelopes far more often than with reverb tails, so Kudelma keeps the mean.

### A downmix can cancel

If the two sides are opposite, the mean is zero:

| Left | Right | Mean |
|---|---|---|
| 0.5 | -0.5 | 0.0 |

This is not a bug in the downmix. It is what happens when any stereo signal with opposite sides is played on one speaker, and why some wide stereo effects vanish on a phone speaker. If a control input seems dead when fed from a wide stereo source, this is likely why. Patch from one side with a split, or from a mono point earlier in the chain.

### Not every signal is a level

The mean is right for a level: audio, an LFO, an envelope. Pitch works too, because the mean of two pitches is the pitch halfway between them. Two other signal types break it.

**Gates.** A gate input goes high above 0.2 ([triggers and gates](triggers-and-gates.md)). Take a gate that is open on the left side only:

| Left | Right | Mean | Maximum |
|---|---|---|---|
| 1.0 | 0.0 | 0.5 (high, at half level) | 1.0 (high) |
| 1.0 | 1.0 | 1.0 | 1.0 |
| 0.0 | 0.0 | 0.0 | 0.0 |

The mean still reads as high, but at half the gate's level. A module that passes the gate on, or uses it as a level, such as a gate into an amplifier, gets half of what was sent. The maximum keeps the gate open when either side is open, at its full level, which is what a player expects. So a gate input downmixes with the maximum. It works for triggers too: a trigger on either side comes through.

**Phases.** A phase runs from 0 up to 1 and then wraps, so 0.9 and 0.1 are close together on the circle, 0.2 apart across the wrap:

| Left | Right | Plain mean | Shorter-way mean |
|---|---|---|---|
| 0.2 | 0.4 | 0.3 | 0.3 |
| 0.9 | 0.1 | 0.5 (the far side) | 0.0 |
| 0.25 | 0.75 | 0.5 | 0.0 (a tie, decided by a fixed rule) |

The plain mean of 0.9 and 0.1 is 0.5, half a cycle away from both. To get the right answer, find the difference the short way round (from 0.9 forward to 0.1 is +0.2), go half of it from the left side, and wrap: 0.9 + 0.1 = 1.0, which wraps to 0.0. When the sides are exactly half a cycle apart, both ways round are as short, so the rule always picks the same one. The output stays the same on every run.

A module author never picks the method. They declare an input `Downmix`, and its signal type decides.

### Why "downmix" and not "average"

"Average" sounds exact, but it is not. The mean, the median, and the mean round a circle are all averages, and gates do not use an average at all. "Downmix" names what the input does, which is make one channel from two. The table in the spec says how.

## Copies of random things

Two copies of a noise source with the same seed give the same numbers on both sides. That is mono that only looks like stereo. So a copy can ask which channel it is, and a module with a seed mixes the channel into it. The left and right sides then differ, and the patch still gives the same result every time it runs. There are two exceptions. Selector's numbers choose a route, not a signal, so both sides make the same picks, or a stereo signal would come apart. Both sides make the same picks unless a stereo modulation source is assigned to a Selector parameter ([ADR-0036](../adr/0036-a-seeded-route-keeps-both-sides-together.md)). Voice spread's numbers belong to a voice. In Random mode each voice gets one fixed offset, like its own detune, so both sides of a voice get the same offset ([ADR-0045](../adr/0045-a-seeded-value-of-a-voice-is-the-same-on-both-sides.md)). For a wide detune, with the sides apart, use two Voice spreads with different seeds, one per side, into a Stereo Join.

## Pan and balance

To place a mono sound between the speakers, a pan gives it to both sides at two gains. The obvious gains, `1 - x` and `x`, sum to 1, but in a room, two speakers playing the same sound reach the ear about as power adds, not as amplitude adds. At the centre each side is 0.5, and the power, 0.5² + 0.5², is half of what it is at either end: the sound dips by 3 dB as it crosses. The constant-power law uses a quarter circle instead: `cos θ` and `sin θ`, whose squares always sum to 1. At the centre each side is 0.707, which is −3 dB, and the sound keeps its loudness as it moves.

| Pan | Linear left, right | Constant power left, right |
|---|---|---|
| Hard left | 1, 0 | 1, 0 |
| Centre | 0.5, 0.5 (−6 dB each, a dip) | 0.707, 0.707 (−3 dB each) |
| Hard right | 0, 1 | 0, 1 |

A stereo sound is different: it already has its place on each side. Panning it would take 3 dB off both sides in the centre. A balance leaves the centre at unity and only lowers the side it turns away from. This is why the [Stereo Mixer](../modules/core.mix.stereo.md) pans a mono cable and balances a stereo one.

One more thing follows from constant power. If the stereo mix is summed back to mono, a centred sound gives 0.707 + 0.707 = 1.41, 3 dB more than a sound panned hard to one side, which gives 1.

## Mid and side

A stereo pair can be written another way: as what the two sides share and how they differ. The **mid** is the mean, `(left + right) / 2`, and the **side** is half the difference, `(left − right) / 2`. Adding them gives the left side back, and taking the side from the mid gives the right.

A sound in the centre is the same on both sides, so it is all mid and has no side. A sound on one side only is half mid and half side. Reverb and room sound, which differ on each side, live mostly in the side.

This is what Width works on. It keeps the mid and scales the side: at 0 there is no side left, so both speakers play the mid and the sound is mono; at 100% nothing changes; above it the differences grow and the sound spreads out, while a centred voice stays where it is. A mono cable has no side at all, so Width cannot widen it: there is no difference to make bigger.

Kudelma takes the mean, not the sum divided by √2, so the mid is the same number a stereo cable [downmixes](#when-stereo-meets-a-mono-input) to. Mid/Side Split gives the two parts on mono cables, so a filter or a compressor can work on one of them, and Mid/Side Join puts them back together. The idea is old: A. D. Blumlein patented sum and difference stereo in 1931.

## How other systems do it

- **Eurorack:** two cables and dual modules. Nothing is automatic, and nothing is hidden.
- **VCV Rack:** one cable can carry several channels, mostly for polyphony. Each module decides what to do with them, so the behaviour is per module.
- **Bitwig Grid:** signals are stereo by default, so the player rarely thinks about it, and mono signals still travel as two channels.

Kudelma sits between these. Like Grid, the player does not manage stereo. Like Eurorack, a mono cable costs one channel.
