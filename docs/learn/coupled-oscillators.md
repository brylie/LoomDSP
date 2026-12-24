# Coupled oscillators

How separate rhythms fall into step when each one nudges the others, and how to hear it in a patch. For musicians who use Coupled Phases, and developers who build modules that pull on one another.

- **Kind:** explainer.
- **Used by:** [living systems](../design/living-systems.md) (Coupled Phases).
- **Related:** [Phase and cycles](phase-and-cycles.md), [Triggers and gates](triggers-and-gates.md).
- **Code:** `PulseCoupled` in `crates/kudelma-dsp/src/systems/pulse_coupled.rs`.

## Things that fall into step

Many things in nature keep a rhythm of their own and still end up together: fireflies in a tree that flash as one, the pacemaker cells of a heart, crickets, and an audience whose clapping turns into one beat. None of them has a conductor. Each one only feels the others and adjusts a little.

An **oscillator** is anything with a cycle, and **coupling** is how much each one feels the others. With no coupling, oscillators at slightly different rates drift apart and back, like two turn signals in traffic. With enough coupling, they **lock**: they keep one shared rate and fire together.

## One way to couple: a nudge at each firing

R. E. Mirollo and S. H. Strogatz (1990) studied the simplest kind. Each oscillator runs from 0 to 1 and **fires** when it reaches the top, then starts again. When one fires, it gives every other a small push forward.

The trick is in how far a push moves each one. Each oscillator has a hidden "charge" that rises quickly at first and then more slowly, like water filling a glass that widens toward the top. A push adds the same amount of charge to everyone. An oscillator near the top of its cycle is in the slow, flat part of the curve, so the push moves its phase a long way, often over the top: it fires at once, with the one that pushed it. An oscillator that has just fired is in the steep part, so it hardly moves.

| Where an oscillator is when another fires | What the same push does |
|---|---|
| Just fired | Moves it a little |
| Halfway | Moves it more |
| Nearly at the top | Pulls it over the top: it fires now, with the other |

Once two have fired together, they are at the same place and get the same pushes, so they stay together. Each group that forms pushes harder than one oscillator alone, so groups pull others in faster. Mirollo and Strogatz proved that for almost every starting pattern, all of them end up firing as one.

## Hearing it

Patch the four Fire outputs of Coupled Phases to four drum sounds.

1. **Pull at 0.** Four steady pulses at slightly different rates. The rhythm keeps changing as they drift past one another, and slowly comes back round.
2. **Pull a little up.** Some pulses start to land together, then slip apart again. The pattern has "almost" moments.
3. **Pull higher.** Within a few cycles, all four land on one beat and stay there.
4. **Spread up.** The rates are further apart, so the same pull no longer holds them. Raise the pull again to lock them.

The interesting music is near the edge, where they nearly lock: the groove tightens and loosens on its own. Reset brings back the start, so a good passage can be played again.

## Why it is built this way

- **Every rule is a few multiplies and one square root,** which every computer rounds the same way, so a seed gives the same rhythm on every machine.
- **A phase pulled over the top fires in the same frame** as the one that pulled it, and starts its next cycle from the same place. That is what "act as one" means in a patch: the triggers land on the very same sample.
- **Each phase keeps its own rate.** Mirollo and Strogatz's oscillators all ran at one rate. Real ones never do, and the fight between spread and pull is what makes the module playable.

## Sources

- R. E. Mirollo and S. H. Strogatz, "Synchronization of Pulse-Coupled Biological Oscillators", SIAM Journal on Applied Mathematics 50(6), 1990, pages 1645 to 1662. The model, the absorption of one oscillator by another, and the proof that they synchronise.
- S. H. Strogatz, *Nonlinear Dynamics and Chaos*, 2nd ed., 2015, for oscillators and locking in general.
