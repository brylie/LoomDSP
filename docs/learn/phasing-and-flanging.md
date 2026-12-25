# Phasing and flanging

Why adding a sound to a shifted copy of itself cuts notches into it, why a phaser's notches are spaced unevenly and a flanger's evenly, and what feedback does to them. For players who reach for the Phaser and want to know what Stages, Centre, Depth, and Feedback do.

- **Kind:** explainer.
- **Used by:** [Phaser specification](../design/phaser.md).
- **Related:** [Phase and cycles](phase-and-cycles.md), [Delays and interpolation](delays-and-interpolation.md), [Echoes and reverberation](echoes-and-reverberation.md), [Feedback loops](feedback-loops.md).
- **Code:** `core.fx.phaser` (`crates/kudelma-modules/src/fx/phaser.rs`) and its chain, `kudelma_dsp::filter::phaser`.

## 1. A sound plus a shifted copy

Take a sine and add it to a copy of itself. If the copy is in step, the sum is twice as loud. If the copy is half a cycle behind, every peak meets a trough, and the sum is silence. In between, the sum is somewhere between.

A real sound has many frequencies at once. Shift a copy of it, and each frequency is shifted by its own share of a cycle. Where the share is half a cycle, or one and a half, or two and a half, that frequency cancels. Everywhere else it passes. The result is a set of **notches**: narrow gaps in the spectrum.

The ear hears a still set of notches only faintly. When the notches move, the sound swirls, because the gaps sweep through its partials. That moving set of notches is both phasing and flanging. They differ in how the copy is shifted.

## 2. Flanging: a copy that is late

A delay makes the copy late by a fixed time, say 2 ms. A fixed time is a different share of a cycle for each frequency: half a cycle at 250 Hz, one and a half at 750 Hz, two and a half at 1250 Hz. So the notches sit at odd multiples of `1 / (2 × delay)`, **evenly spaced** like the teeth of a comb. This is a **comb filter**.

Move the delay time slowly, and all the teeth move together, closer as the delay grows. That is a **flanger**. With a delay near 10 to 30 ms and little feedback, the moving copy sounds like a second player: that is **chorus**.

## 3. Phasing: a copy turned by all-pass stages

An **all-pass stage** passes every frequency at full level but turns its phase. A first-order stage turns low frequencies a little, high frequencies nearly half a cycle, and exactly a quarter cycle at its **break frequency**. Unlike a delay, the turn does not grow without end: it stops at half a cycle.

Put `N` stages in a row, all at one frequency, and the turns add up to as much as `N` half cycles. Added to the dry sound, the chain cancels wherever its turn is an odd number of half cycles. There are `N / 2` such places below half the sample rate, so **4 stages make 2 notches** and 12 stages make 6.

These notches are **not evenly spaced**. They cluster around the break frequency, spread wider on a log scale. That is why a phaser sounds smoother and less pitched than a flanger: its notches do not line up with any harmonic series.

On the Phaser:

- **Stages** sets how many stages, so how many notches.
- **Centre** sets the break frequency in the middle of the sweep.
- **Depth** sets how many octaves the break frequency moves each way.
- **Rate** or **Note length** sets how fast it moves.
- **Mix** at 50% makes the dry sound and the chain equal, which gives the deepest notches. At 100% there are no notches at all: an all-pass chain alone only changes the phase, which the ear barely hears.

## 4. Feedback

Take the chain's output and add some of it back to its input, one sample later. The frequencies the loop turns back in step get louder, so sharp peaks grow between the notches, and the sound starts to ring. The notches do not get deeper. A notch is silent only where the chain is exactly as loud as the dry sound, and feedback changes the chain's level there, so the two no longer cancel in full. On the Phaser with 4 stages at 50% Mix, a notch is silent with no feedback, about 16 dB down at 50%, and about 13 dB down at 90%. It sounds deeper because the peaks beside it are louder.

Each stage has full level at every frequency, so the loop's gain is just the feedback amount. Below 100% it always dies away, and the Phaser stops at 90%. Near the top, the peaks can be 20 dB above the rest, so turn Output down when you turn Feedback up. A negative feedback amount raises the places where the notches were: at -50% they are only 6 dB down, and near -90% they are the peaks. This gives a hollower sound.

## 5. Stereo

If the right side's sweep runs ahead of the left's, the notches on the two sides are in different places at any moment. The sound seems to move around the head. The Phaser's **Stereo offset** sets how far ahead, from 0 to half a cycle.

## Further reading

- J. O. Smith III, *Introduction to Digital Filters with Audio Applications*, CCRMA, 2007, the chapter on all-pass filters, from the [reading list](README.md#reading-for-module-authors).
- J. Dattorro, "Effect Design, Part 2: Delay-Line Modulation and Chorus", *J. Audio Eng. Soc.* 45(10), 1997, on flanging and chorus.
