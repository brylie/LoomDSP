# How a bow sticks and slips

Why a bow that moves steadily makes a string swing hundreds of times a second, and why the same bow can also growl. [String Section](../modules/core.acoustic.string-section.md) is built on it.

## Friction that lets go

Push a heavy box across a floor. It is hard to start, and easier once it slides. Hair on a string is the same: it grips well while the two move together, and worse while they slide. Rosin makes that difference larger.

So the bow **sticks** to the string and pulls it aside. The string pulls back harder and harder, until the grip gives way. Then it **slips** back quickly, and the hair catches it again.

## The corner that keeps time

What decides when it slips? Not the bow. The string seems to swing as a whole, but in truth it has two nearly straight parts with one sharp corner between them. The corner runs along the string to the far end, turns, and comes back. Each time it passes the bow it knocks the string loose, so there is one slip in every round trip.

The trip takes as long as one swing of the note. So the length of the string keeps time, and the bow only feeds it. That is why a faster bow is louder, and not higher. This steady state is named after H. von Helmholtz, who saw the corner in the 19th century.

## Too light, right, too heavy

- **Too light.** The hair lets go before the corner comes. There are two slips or more in each trip, and the tone is thin and unsteady.
- **Right.** One slip for each trip.
- **Too heavy.** The corner can no longer knock the string loose each time. The trips lose their rhythm, and the note breaks into a growl.

How much weight is too much depends on the speed and the place of the bow. A faster bow may press harder, and one nearer the bridge may too. So in Kudelma **Weight** is a share of the most that the string bears right now, and one setting stays right while the bow moves. The note holds from about 10% to 60%. Above that it goes flat, because a heavy bow holds the string a little too long in each trip. Past 100% it growls.

On a real string, a bow that presses much too hard leaves only noise. Here the string never gets the whole of such a weight, so the trips keep some of their rhythm, and the note is still heard in the growl.

## Near the bridge, and far from it

Near the bridge the corner stays sharp, and a sharp corner holds many high partials. The sound is bright. Far from it the corner is rounder and the sound is softer. That is the **Position** control.

## A bow has an end

A bow is as long as it is. At its end it must turn, and while it turns it is slow, so the note dips. The faster it goes, the sooner that comes. A player plans phrases around it. Going there and back is a cycle like any other ([Phase and cycles](phase-and-cycles.md)).

## Why the body comes last

A [plucked string](plucked-strings.md) can have its body's sound put into the pluck, because a string and a body both answer in proportion: twice the push, twice the sound. A bow that slips is not like that. Twice the weight is another motion, not the same one louder. So the string must be worked out first, and the body shapes what comes from it.

## Ideas for a section

A [String Section](../modules/core.acoustic.string-section.md) is many bows at once. Some ways to play it:

- **A section that grows:** assign a slow LFO to **Players**. Whoever joins or leaves fades, so there is no click.
- **A soft bed:** **Technique** at Tremolo, **Position** far from the bridge, and some **Mute**.
- **A high, still veil:** **Technique** at High harmonic, with long notes.
- **New players for each note:** cable the gate into **Trigger** of a [Random](../modules/core.mod.random.md) too, and assign the random value to **Seed**.
- **Two sections:** give each its own **Seed**, and pan them apart.

## Further reading

- K. Guettler, "On the creation of the Helmholtz motion in bowed strings", *Acta Acustica* 88, 2002, on how a clean start needs the right speed and weight.
- J. O. Smith, *Physical Audio Signal Processing*, 2010, on bowed strings and waveguides.
