# Echoes and reverberation

How a delay with feedback becomes an echo, why an echo loop needs a limit, how repeats cross the sides, how a delay plays its echoes backward or at another pitch, how the effect is mixed with the dry sound, how many delays feeding each other become a reverb, why a reverb smears its tail inside the loop, what a decay time means, and why the high sounds fade inside the loop.

- **Used by:** [Delay spec](../design/delay-effect.md), [Reverb spec](../design/reverb.md), [Module catalogue](../product/module-catalogue.md) (`MT-DELAY-04`, `MT-FX-01`).
- **Before this:** [Delays and interpolation](delays-and-interpolation.md), which explains the delay line itself.

## An echo is a delay that feeds itself

Send a sound into a delay line and you hear it once, a moment later. Now take the delay's output, turn it down to half, and add it back to the input. The first echo goes round again, quieter, and again, quieter still. That is an echo: one delay, one gain, and one loop.

The gain is the **feedback**. With feedback g, each repeat is g times the last, so after k repeats the level is gᵏ.

Levels are measured in **decibels** (dB), a scale of ratios: every 20 dB down is a tenth of the level, so -60 dB is a thousandth. That is quiet enough to count as gone. A repeat reaches -60 dB after `log(0.001) / log(g)` trips round the loop: about ten trips at g = 0.5, and about 66 at g = 0.9.

## Why the loop needs a limit

At g = 1 each repeat is as loud as the last, so the echoes never fade. Add new sound while it holds, and the old repeats and the new pile up. In a perfect loop the level would grow without end.

A limit in the loop stops that. The Delay's limit is exactly straight up to full scale and bends smoothly above it, so normal echoes pass untouched and only a loop that has filled up is held back. A hard clip would also hold the level, but it adds harsh harmonics every time round. The smooth bend adds only a little, and only to the loudest parts.

## Character comes from what happens on each trip

Anything inside the loop happens again on every repeat:

- **A low-pass** makes each echo darker than the last, as tape and old analog echoes do.
- **A clocked chain** of storage cells, as in old analog echoes, passes the sound one cell on at each tick of a clock. A longer time needs a slower clock, and a chain sampled at that clock cannot carry anything above half of it, so its filters must sit lower. That is why such an echo gets darker as its time gets longer, and why the Delay's Analog mode ties its low-pass to the clock.
- **A slight curve** (saturation) rounds the loud parts a little more each time.
- **A slowly moving read point** bends the pitch, like a tape whose speed wanders. Musicians call the slow part wow and the fast part flutter.
- **An all-pass filter** lets every frequency through at the same level and changes only when each one arrives. So a sharp click, where all frequencies arrive at once, is smeared into a short burst. Each trip smears it more, and the echoes melt into a wash.

This is why a finished delay puts its colour inside the loop and not after it.

## Ping-pong: repeats that cross the sides

In a ping-pong delay the repeats bounce between the speakers. The sound enters one side, and each trip round the loop crosses to the other side, so the echoes go left, right, left.

The Delay's Spread knob brings the crossing in gradually. At 0 each side echoes into itself, and at 100% every repeat crosses. In between, each repeat is a blend of staying and crossing, so what differs between the two sides fades a little on every trip, and the repeats move toward the centre. Halfway, they sound like a mono delay.

That is on purpose. Many rooms and phones play in mono, which adds the two sides together. A crossing that kept the full width in the middle would have to turn some repeats partly upside down on one side, and those repeats would cancel when the sides are added. Repeats that drift toward the centre never cancel.

## Playing echoes backward

A delay line keeps the last few seconds of sound, so it can be read in any order. The Delay's Reverse mode reads it backward. A head starts at the newest sound and moves back through the buffer as time goes on, so a stretch as long as the Time comes out end first. When the head has gone back that far, it must jump to the newest sound again.

A jump in the middle of a sound would click. So two heads take turns, a new one starting every half stretch, and each one fades in and out with a raised cosine. Each head is silent where it jumps, and the two levels always add up to 1, so one head is heard while the other moves.

With feedback, each repeat is turned round again: the first echo plays backward, the second forward, the third backward. At 100% feedback the two heads always read one stretch apart, so the loop is a comb. Some pitches repeat at full level and the ones between fade. The tail fades very slowly and settles into a buzz, a clearer one at short times. A long sound keeps more of its level than a short one.

## Moving the pitch with two heads

A read point that moves changes the pitch, as a tape played faster sounds higher. If the delay grows shorter by 1 sample on every sample, the head moves at twice the speed of the sound being written, and everything comes out an octave up. If it shortens by half a sample, the pitch rises by a fifth (a ratio of 1.5). If it grows by half a sample, the head moves at half speed, an octave down.

The delay cannot shorten for ever. When the head reaches the newest sound, it must jump back. A pitch shifter uses the same two heads as Reverse, inside a short window (60 ms in the Delay): each head's level comes from its place in the window, so it is silent where it jumps. The window must be long enough to hold a cycle of a low note, and short enough that the echo does not smear.

The Delay's Shimmer mode puts a pitch shifter in the loop, so every repeat moves by the interval again. A chord climbs an octave on each trip and fades as it rises.

## Why the low-pass comes before an upward shift

A digital signal can only hold frequencies up to half its sample rate, the **Nyquist limit**. A shift up an octave doubles every frequency. A tone at 30% of the sample rate becomes 60%, above that limit, and it **folds** back down to 40%. The folded tone was never in the music and is out of tune with it. In a loop it is shifted and folds again on the next trip.

Once a tone has folded, it sits among the wanted ones, and no filter can take it out. So the filter must come first. Before Octave up the Delay cuts everything above 22.5% of the sample rate, and before Fifth up everything above 30%: 45% divided by the ratio, so that after the shift nothing comes near the limit. These are steep 8th-order low-passes, so the cut is deep by the time a tone could fold.

A shift down halves every frequency, so nothing folds and Octave down needs no low-pass. Instead, each trip moves the lowest sounds further down, below hearing, where they only fill the loop. A 20 Hz high-pass in Shimmer's loop removes them.

## Mixing the echoes with the dry sound

A Mix knob blends the dry sound with the effect. A plain blend turns one down by as much as it turns the other up, so halfway each is at half level. When the two are the same signal, as in a filter, the halves add back to the whole. Echoes and reverberation are a different, later signal, so their *powers* add instead of their levels, and a plain blend sounds about 3 dB quieter in the middle.

The Delay and the Reverb use an **equal-power** blend: the dry level is cos(θ) and the effect's is sin(θ), with θ going from 0 to a quarter turn across the knob. The squares of the two always add up to 1, so the knob changes the balance and not the loudness.

## Many delays feeding each other become a reverb

A room is full of echoes: sound bounces off every wall, and each bounce bounces again. Soon there are thousands of echoes a second, too dense to hear one by one. That dense, fading cloud is reverberation.

One delay loop gives one rhythm of echoes, which sounds like a flutter or a metallic ring. Many loops at different lengths, each feeding all the others, give echoes that multiply on every trip. This is a **feedback delay network**. The Reverb uses eight lines, and every line's output is mixed into every line's input by a matrix ([JOS, Feedback Delay Networks](https://ccrma.stanford.edu/~jos/pasp/Feedback_Delay_Networks_FDN.html)).

Three choices make it sound smooth:

- **The matrix keeps energy.** An orthogonal matrix moves energy between the lines without adding or losing any. All the fading then happens in one place, the filters, so the decay can be set exactly.
- **The lengths share no common factor.** If two lines were 100 and 200 samples long, their echoes would land together again and again. Lengths that are distinct prime numbers of samples put off any repeat of the pattern as long as possible.
- **The lengths move a little.** Even a good network rings at some frequencies. Moving each line's length by a fraction of a millisecond, slowly, smooths the ringing away (Dattorro, "Effect Design, Part 1", 1997, section 1.3.7). It is the reverb's version of a slow chorus.

Before the network, a few all-passes in a row smear the input. A drum hit then enters as a soft cloud instead of a sharp click, and the network does not send the click round as a clear repeat.

## Smearing inside the loop

The all-passes before the network smear the input once. The network then sends that smeared sound round its loop, and every trip lands on the same set of line lengths. With a long decay the ear can start to hear that pattern as a faint, steady flutter.

The Reverb's Cloud mode also puts one all-pass inside each line's loop, after the line is read. An all-pass keeps every frequency's level, so the loop keeps its energy, and only the absorption filters make the tail fade. But it delays each frequency by a slightly different time, so every trip round the loop smears the tail once more. After a few trips no pattern is left to hear, and the tail thickens into a wash (Dattorro, "Effect Design, Part 1", 1997, section 1.3.2).

Two details make this safe and exact:

- **The output is read before the all-pass.** An all-pass keeps the level over time, but for a moment it can make a peak up to twice as high. Reading the line before it keeps the output within the same bound as the other modes.
- **The decay counts the all-pass's length.** A trip round a Cloud line takes the line's length plus the all-pass's, so each line's absorption is set for both. The all-pass's delay moves a little around its length from one frequency to the next, so some frequencies ring a little longer than others.

Cloud's input all-passes are also about four times as long as Hall's, so an attack enters as a soft swell. At full Diffusion, Cloud's input all-passes ring for about 0.4 s by themselves, so a shorter decay rings longer than set: about half again at 0.3 s and about double at 0.2 s.

## The first echoes tell the size of a space

Before the dense tail, a few separate echoes arrive: the first bounces off the nearest walls, the floor, and the ceiling. They come within a few tens of milliseconds, and the ear reads the size of the room from their timing. Close together, they say a small room. Spread out, they say a large hall.

The Reverb's Room and Hall modes play these **early reflections** from a tapped delay line: copies of the input, read at set times and each a little quieter the later it comes ([JOS, Early Reflections](https://ccrma.stanford.edu/~jos/pasp/Early_Reflections.html)). Room's come within about 35 ms, and Hall's spread out to about 80 ms. Size stretches them with the network. A plate is a sheet of metal, not a room, so it has no walls to make these first echoes: Plate mode has none, and its sound is dense from the start.

**Pre-delay** is the gap before all of this. In a large hall, the sound reaches you straight from the player well before the first wall answers, and that gap is part of how large the hall feels. A longer pre-delay also keeps the start of a voice or a drum hit clear, in front of its reverb.

## What a decay time means

A reverb's **decay**, often written T60, is the time the tail takes to fall by 60 dB, from loud to about inaudible. A small room might be under a second, and a cathedral several seconds.

In the network, each line loses a little every time a sound passes through it. A line of M samples, at sample rate f_s, must lose `60 × M / (f_s × T60)` dB per pass. Then every path through the network, whatever lines it takes, falls 60 dB in the same time. That is why the Reverb can turn one Decay knob and get the same decay in every mode.

## Why high sounds fade faster, inside the loop

In a real room the air and soft surfaces swallow high frequencies faster than low ones, so the tail grows darker as it fades. In the network, each line's loss is a low-pass instead of a plain gain, set so high sounds fade sooner. The Reverb's Damping control sets how much sooner, up to ten times.

A low-pass after the reverb would only make everything duller at once. Inside the loop it works over time: the start of the tail is bright, and the end is dark, as in a room.

## A spring is different

A spring tank sends sound along a coiled wire, and the wire carries low and high frequencies at different speeds. That is called **dispersion**. It smears each echo into a "chirp": a quick sweep in pitch, as the frequencies arrive one after another. That is the twang. In the model the Reverb uses, the low sounds come out first and the higher ones follow, up to about 4.5 kHz, so this model gives an upward sweep. A network of plain delays cannot make a chirp, because a plain delay holds back every frequency by the same time.

### Making a chirp from all-passes

An all-pass filter keeps every frequency's level but delays each by its own time. One first-order all-pass delays some frequencies only a little more than others. A chain of many does the same many times over, and the differences add up to tens of milliseconds: enough to hear as a sweep (Parker, "Efficient Dispersion Generation Structures for Spring Reverb Emulation", 2011).

Each all-pass in the chain is **stretched**: its one-sample delay is replaced by k samples. That squeezes its delay curve into a k-th of the band and repeats it, so the longest delay falls at `f_s / (2k)`. Choosing k from the sample rate puts that point near 4.5 kHz, the top of a real spring's range, at every rate. The Reverb's Spring mode passes each echo through 80 such all-passes, so at 48 kHz the lowest sounds are held back about 2 ms and the sounds near 4.5 kHz about 33 ms. A steep low-pass after the loop removes what lies above 4.5 kHz, where the stretched curve repeats.

### The loop round the chain

The chain sits in a feedback loop with a delay line, and every trip round the loop gives one more echo, each one more chirp. Size sets the delay, so a small spring bounces fast and a large one slowly. A second, quieter loop with a shorter chain adds faint chirps across the whole band.

The feedback is subtracted, not added, as in Parker's drawing of the structure. So each echo comes back upside down from the last, and a steady offset at the input cannot build up round the loop: the loop's gain at 0 Hz is below 1, whatever the decay. Added, a long decay would raise an offset by tens of decibels, and the spring would need a DC blocker.

## Shimmer: a reverb that feeds its own tail back, moved

The Reverb's Shimmer mode takes a share of the hall's tail, moves it by the interval with the same pitch shifters as the Delay's Shimmer ([above](#moving-the-pitch-with-two-heads), and the [Delay page](../modules/core.fx.delay.md)), and adds it back into the hall's lines. The moved sound rings in the hall, and part of it is moved again, so a held chord grows a glow an octave above itself, then another above that, each fainter.

Moving the tail back into the hall adds energy, so the tail lasts longer than the decay. How much it adds depends on the decay too. A hall with a long decay holds each sound for many trips, so the same share of the tail is a larger signal. The path's gain shrinks as the decay grows, by the square root of the decay, so the path puts back about the same share of the tail at every decay. Then the tail falls 60 dB within about twice the decay. At the shortest decays it can still last up to half a second: the moved tail needs several trips round the loop to die away, and each trip takes the lines' length plus the shifters' delay, about 30 ms on average.

A shift leaves the lowest sounds close to where they were, and the hall holds them well. Fed back on every pass, they would build up. A gentle high-pass at 150 Hz ahead of the shifters keeps the lows out of the path. The hall still holds them.

## Something to try in each mode

The [Reverb](../modules/core.fx.reverb.md) keeps your knobs when you choose a mode, so each of these is a few turns away.

- **Room:** play short drum hits or plucks, with Decay at 0.6 s and Mix at 30%. The sound moves into a room around you.
- **Hall:** play slow chords, with Decay at 2.8 s. Raise Pre-delay to 40 ms, and the start of each chord stays clear in front of the hall.
- **Plate:** play a voice or a snare, with Damping at 20% and Decay at 1.5 s. A bright shine sits behind it.
- **Cloud:** play held chords, then raise Decay from 2.8 s to 20 s.
- **Spring:** play short, sharp notes, and raise Mix to hear the twang.
- **Shimmer:** hold a chord, and raise Shimmer slowly.

## Reading further

- J. O. Smith III, *Physical Audio Signal Processing*, CCRMA, online: the chapter on artificial reverberation, free to read.
- J. Dattorro, "Effect Design, Part 1: Reverberator and Other Filters" and "Part 2: Delay-Line Modulation and Chorus", *J. Audio Eng. Soc.*, vol. 45, 1997.
- J. Parker, "Efficient Dispersion Generation Structures for Spring Reverb Emulation", *EURASIP Journal on Advances in Signal Processing*, 2011, article 646134: the spring's loops and stretched all-pass chains, free to read.
- C. Raffel and J. Smith, "Practical Modeling of Bucket-Brigade Device Circuits", *Proc. DAFx-10*, Graz, 2010: how a clocked chain of storage cells delays, filters, and colours a sound.
