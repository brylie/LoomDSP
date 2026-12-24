# Plucked strings

How a short loop of delay turns a click of noise into a plucked string, and why higher notes die sooner. The [String model](../design/sound-source-built-ins.md#string-model-mt-src-10) is built this way, and so is the [Plucked String](../modules/core.acoustic.plucked-string.md) module, which adds a real pluck and a body.

## A string is a loop

Pluck a string and a bump runs along it, reflects at each end, and comes back. The time for one trip there and back is one period of the note. So a string behaves like a delay line one period long whose output feeds its input: whatever goes in comes round again and again, once a period, and so it sounds at that pitch.

Fill such a loop with a short burst of random noise and you hear a pitched tone at once. The noise is the same each time round, so it repeats at the period, and a repeating wave is a note. The burst only sets how the note starts.

## The loss in the loop

A real string loses energy each trip, and it loses its high harmonics fastest: a pluck starts bright and turns mellow. In the loop this is a gain below 1 (the string's **ring**) and a gentle low-pass (its **damping**). Each trip the sound gets a little quieter and a little darker. Karplus and Strong's first loop used the simplest low-pass, the average of two neighbouring samples, and it already sounded like a string.

A low-pass also delays the sound a little, which would make the loop longer and the note flat. The Comb Filter subtracts that delay from its line, so the loop stays in tune however dark it is.

## Why higher notes die sooner

The loss happens once per trip. A note an octave higher makes twice as many trips each second, so at the same loss per trip it dies twice as fast. This is what real strings do too: the high strings of a piano or a harp ring shorter than the low ones. That is why the String model's Ring is a loss per trip and not a time.

## Where you pluck

Pluck a string exactly in the middle and it cannot vibrate in any shape that has a still point there. Those shapes are the even harmonics, so the tone goes hollow. Pluck at a third of the length and every third harmonic is missing. Near the end, almost every harmonic is there, and the tone is bright. Jaffe and Smith copy this with a comb on the noise burst that cuts the harmonics the pick point lacks.

## How hard you pluck

A harder pluck is louder and also brighter. The String model makes the burst through a low-pass gate: a longer burst is brighter and noisier, a shorter one softer and darker.

## A real pluck

A burst of noise is a stand-in. A finger does something simpler: it pulls the string aside at one place and lets go. That corner splits in two, and they run apart, one each way. The bridge feels a push that lasts as long as the pluck is far from it. So a pluck near the bridge gives a short push, which is bright, and one in the middle a long push, which is round. A soft fingertip lets go slowly and rounds the corners, and a pick does not. The string pulls the bridge back, too, for the rest of each turn, so over one turn the two cancel. A push alone would leave the sound leaning to one side for as long as the note rings, which nobody hears but which uses up room in the mix. Plucked String starts the loop with this push and the pull back.

## Two directions

A string swings up and down, and also from side to side. The body takes more from one direction than from the other. So one part of the note dies soon, and the rest rings on, quieter. That is why a guitar note falls fast at first and then slowly.

## The body first

A bare string moves little air. It shakes a body, and the body's own short ring colours every note. It seems that the body must come after the string. But both answer in proportion to what drives them, so the order does not matter: string then body gives the same as body then string. If the body comes first, its answer is part of the pluck. Then only the string's loop is left to run, which costs far less. This is called commuted synthesis. A bow does not work that way ([How a bow sticks and slips](how-a-bow-sticks-and-slips.md)).

## The first sound and the tail

Listen to a nylon guitar or a harp from the instant the finger lets go.
The bright part of a note can fall away while the string still rings.
The module gives the first movement of the board and the quieter tail
different rates of decay. Two short bands of noise stand for the sound
of the finger against the string. The same stroke repeats exactly.

Try a normal pluck, then turn Body down and play it again. Body at zero
leaves the bare string. When the control is up, the board colours the
wave that leaves the string. This extra sound stays outside the delay
loop, so it cannot change the string's tuning as the note fades.

## Further reading

- J. Woodhouse, "On the synthesis of guitar plucks", *Acta Acustica* 90, 2004, on what a string loses and how a body answers.
- D. Chadefaux and others, "Experimentally based description of harp plucking", *JASA* 131(1), 2012, on how a finger lets go.
- K. Karplus and A. Strong, "Digital Synthesis of Plucked-String Timbres", *Computer Music Journal* 7(2), 1983.
- D. A. Jaffe and J. O. Smith, "Extensions of the Karplus-Strong Plucked-String Algorithm", *Computer Music Journal* 7(2), 1983.
- J. O. Smith, *Physical Audio Signal Processing*, 2010, on the Karplus-Strong algorithm.
