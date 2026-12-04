# Echoes and reverberation

How a delay with feedback becomes an echo, why an echo loop needs a limit, how many delays feeding each other become a reverb, what a decay time means, and why the high sounds fade inside the loop.

- **Used by:** [Delay spec](../design/delay-effect.md), [Reverb spec](../design/reverb.md), [Module catalogue](../product/module-catalogue.md) (`MT-DELAY-04`, `MT-FX-01`).
- **Before this:** [Delays and interpolation](delays-and-interpolation.md), which explains the delay line itself.

## An echo is a delay that feeds itself

Send a sound into a delay line and you hear it once, a moment later. Now take the delay's output, turn it down to half, and add it back to the input. The first echo goes round again, quieter, and again, quieter still. That is an echo: one delay, one gain, and one loop.

The gain is the **feedback**. With feedback g, each repeat is g times the last, so after k repeats the level is gᵏ. A repeat is about -60 dB, close to inaudible, after `log(0.001) / log(g)` trips round the loop. At g = 0.5 that is about ten repeats, and at g = 0.9 about 66.

## Why the loop needs a limit

At g = 1 each repeat is as loud as the last, so the echoes never fade. Add new sound while it holds, and the old repeats and the new pile up. In a perfect loop the level would grow without end.

A limit in the loop stops that. The Delay's limit is exactly straight up to half of full scale and bends smoothly above it, so normal echoes pass untouched and only a loop that has filled up is held back. A hard clip would also hold the level, but it adds harsh harmonics every time round. The smooth bend adds only a little, and only to the loudest parts.

## Character comes from what happens on each trip

Anything inside the loop happens again on every repeat:

- **A low-pass** makes each echo darker than the last, as tape and old analog echoes do.
- **A slight curve** (saturation) rounds the loud parts a little more each time.
- **A slowly moving read point** bends the pitch, like a tape whose speed wanders. Musicians call the slow part wow and the fast part flutter.
- **An all-pass filter** keeps every frequency at the same level but shifts their timing, so a sharp click is smeared into a short burst. Each trip smears it more, and the echoes melt into a wash.

This is why a finished delay puts its colour inside the loop and not after it.

## Many delays feeding each other become a reverb

A room is full of echoes: sound bounces off every wall, and each bounce bounces again. Soon there are thousands of echoes a second, too dense to hear one by one. That dense, fading cloud is reverberation.

One delay loop gives one rhythm of echoes, which sounds like a flutter or a metallic ring. Many loops at different lengths, each feeding all the others, give echoes that multiply on every trip. This is a **feedback delay network**. The Reverb uses eight lines, and every line's output is mixed into every line's input by a matrix ([JOS, Feedback Delay Networks](https://ccrma.stanford.edu/~jos/pasp/Feedback_Delay_Networks_FDN.html)).

Three choices make it sound smooth:

- **The matrix keeps energy.** An orthogonal matrix moves energy between the lines without adding or losing any. All the fading then happens in one place, the filters, so the decay can be set exactly.
- **The lengths share no common factor.** If two lines were 100 and 200 samples long, their echoes would land together again and again. Lengths that are distinct prime numbers of samples put off any repeat of the pattern as long as possible.
- **The lengths move a little.** Even a good network rings at some frequencies. Moving each line's length by a fraction of a millisecond, slowly, smooths the ringing away (Dattorro, "Effect Design, Part 1", 1997, section 1.3.7). It is the reverb's version of a slow chorus.

Before the network, a few all-passes in a row smear the input. A drum hit then enters as a soft cloud instead of a sharp click, and the network does not send the click round as a clear repeat.

## What a decay time means

A reverb's **decay**, often written T60, is the time the tail takes to fall by 60 dB, from loud to about inaudible. A small room might be under a second, and a cathedral several seconds.

In the network, each line loses a little every time a sound passes through it. A line of M samples, at sample rate f_s, must lose `60 × M / (f_s × T60)` dB per pass. Then every path through the network, whatever lines it takes, falls 60 dB in the same time. That is why the Reverb can turn one Decay knob and get the same decay in every mode.

## Why high sounds fade faster, inside the loop

In a real room the air and soft surfaces swallow high frequencies faster than low ones, so the tail grows darker as it fades. In the network, each line's loss is a gentle low-pass instead of a plain gain, set so high sounds fade sooner. The Reverb's Damping control sets how much sooner, up to ten times.

A low-pass after the reverb would only make everything duller at once. Inside the loop it works over time: the start of the tail is bright, and the end is dark, as in a room.

## A spring is different

A spring tank sends sound along a coiled wire, and the wire carries low and high frequencies at different speeds. Each echo arrives smeared into a falling "chirp", which is the twang. A network of plain delays cannot make a chirp. Long chains of all-pass filters with a stretched delay can, because they delay each frequency by a different amount (Parker, "Efficient Dispersion Generation Structures for Spring Reverb Emulation", 2011). So the Reverb's Spring mode has its own structure.

## Reading further

- J. O. Smith III, *Physical Audio Signal Processing*, CCRMA, online: the chapter on artificial reverberation, free to read.
- J. Dattorro, "Effect Design, Part 1: Reverberator and Other Filters" and "Part 2: Delay-Line Modulation and Chorus", *J. Audio Eng. Soc.*, 1997: free on the author's CCRMA page.
