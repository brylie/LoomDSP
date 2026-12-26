# Chorus and flanging

Why a delay whose time moves bends the pitch, why a short swept delay mixed with the dry sound flanges and a longer one choruses, and what through-zero means. The [Modulated delay](../design/modulated-delay.md) does all of these.

## A moving read bends the pitch

A delay line writes one sample each tick and reads an older one some time behind. When that time stays still, the copy is the sound, late. When the time grows, the read falls behind the write and plays the memory slower than it was written: the copy's pitch drops. When the time shrinks, the read catches up and plays faster: the pitch rises. It is the Doppler effect of a sound source moving away or toward you.

How far the pitch moves depends on how fast the delay changes. A delay swept by a sine, `d(t) = D (1 + a sin(2π f t))`, changes at most `2π f a D` seconds per second, so the pitch moves by a ratio of up to `1 ± 2π f a D`. At D = 12 ms, a = 0.3, and f = 0.8 Hz, that is about 1.8%, a third of a semitone. A small, slow wobble is the vibrato that the copy alone gives.

## Adding the dry sound makes notches

Add the sound to a copy of itself `d` seconds late, in equal parts. A tone whose period fits a half-number of times into `d` arrives with its copy upside down and cancels. Those tones sit at `1/(2d)`, `3/(2d)`, `5/(2d)` and so on: evenly spaced notches, a comb. At d = 1 ms the first is at 500 Hz and the next every 1 kHz.

When `d` sweeps, the whole comb slides up and down together. With `d` from about 1 to 10 ms the notches are far enough apart to hear as a moving tone colour, the jet-like sweep of a **flanger**. Feedback, sending the copy back into the delay, adds sharp peaks between the notches, and the sweep rings. The notches themselves get less deep, because the copy no longer has the same level as the dry sound there ([Phasing and flanging](phasing-and-flanging.md#4-feedback)).

## A longer delay sounds like more players

With `d` from about 10 to 30 ms the notches crowd too close to hear as a colour. What you hear instead is the copy's slight pitch wobble against the dry sound: two players a little out of tune and time. That is **chorus**. Several copies, each swept on its own phase, sound like a section: an **ensemble**. A copy that drifts at random, slowly, rather than in a steady sweep, sounds like a second take of the same part: **doubling**.

## Through zero

A flanger's delay can only shrink to zero: the copy can never be earlier than the sound. So the notches can sweep down only to `1/(2d)` at the shortest delay, never through the whole spectrum. If the dry sound is delayed too, by the middle of the sweep, the copy can be earlier or later than it. As the copy passes the dry sound, their delay difference goes through zero, so the lowest notch, at `1/(2d)`, rises past the top of hearing. At zero the two are the same sound: they add, no notch is left, and the full sound comes through for a moment. Then the notches sweep back down. That sweep through the whole spectrum is the sound of **through-zero flanging**. If one of the two is turned over first, they cancel at zero instead, and the sound drops out for a moment. The Modulated delay adds them. The price is that the whole output is late by the dry sound's delay.

## Read more

- J. Dattorro, "Effect Design, Part 2: Delay-Line Modulation and Chorus", *J. Audio Eng. Soc.* 45(10), 1997.
- U. Zölzer (ed.), *DAFX: Digital Audio Effects*, 2nd ed., Wiley, 2011, chapter 2.
