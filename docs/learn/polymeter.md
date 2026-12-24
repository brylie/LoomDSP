# Polymeter

Why loops of different lengths make a pattern that keeps changing, when they meet again, and how a rate per loop changes that. For musicians and developers who are new to generative rhythm.

- **Kind:** explainer.
- **Used by:** [M2 modules specification](../design/p2-modules.md#multi-lane-sequencer-mt-seq-01).
- **Code:** `core.seq.lanes`, `crates/kudelma-modules/src/steps.rs` (`Rate`).

## The idea

Play a loop of 5 steps and a loop of 16 steps side by side, both moving one step on each beat. They start together. After 5 beats the short loop is back at its start, but the long one is on step 6. Each time round, the short loop lands on a new place in the long one. The pair sounds like one long pattern that slowly turns, though each loop is short and easy to edit.

This is **polymeter**: several loops share one pulse but have different lengths, so their starts drift apart and meet again later. It differs from **polyrhythm**, where the loops share one length but divide it into different numbers of beats, such as 3 against 2 in the same bar.

The module is [Multi-Lane Sequencer](../modules/core.seq.lanes.md).

## When the loops meet again

Two loops start together again after a number of steps that both lengths divide: their **least common multiple** (lcm). For 5 and 16 that is 80, since 5 and 16 share no factor. For 6 and 8 it is only 24, since they share a factor of 2. So lengths with no common factor give the longest cycle for their size, and that is why players often pick odd lengths such as 5, 7, or 13 against 16.

For more than two loops, take the lcm step by step: `lcm(a, b, c) = lcm(lcm(a, b), c)`. And the lcm comes from the greatest common divisor (gcd), which Euclid's algorithm finds quickly:

```text
lcm(a, b) = a / gcd(a, b) × b
```

Dividing before multiplying keeps the numbers small. Four loops of up to 64 steps can still give a cycle of millions of steps, which is longer than any piece, so the module says "More than 999 bars" past that.

## A rate per loop

A loop can also move faster or slower than the shared pulse: two steps per beat (×2), or one step every two beats (×½). A loop at ×2 against one at ×1 of the same length is a pattern and its double-time copy. ×3 and ×⅓ give triplet feels.

A loop of `steps` at rate `r` takes `steps / r` beats to come round. That is not always a whole number: 7 steps at ×2 take 3½ beats. To keep the lcm in whole numbers, count in twelfths of a beat. Every rate the module offers, ×¼, ×⅓, ×½, ×1, ×2, ×3, and ×4, makes `12 × steps / r` a whole number:

```text
L = lcm over the loops of (12 × steps / r)   twelfths of a beat
```

Then `L / 12` is the cycle in beats, and `L / (12 × division)` in bars. The module's spec checks two cases: 5 and 16 steps at ×1 give 80 steps, 5 bars at 16 steps a bar; 7 steps at ×2 and 12 at ×½, with two loops of 16 at ×1, give 336 steps, 21 bars.

## Moving in step

Each loop could keep its own count and add a step whenever its own time comes. But then small errors add up, and a ×2 loop could drift a sample away from the ×1 loop it should meet. Instead, the module works out each loop's count from the shared place every frame: `floor(place × division × r)`. A ×2 loop and a ×1 loop then change on the same frame wherever they meet, at any block size, and a transport jump lands every loop on the right step at once. See [phase and cycles](phase-and-cycles.md) for why a place beats a counter.

With a clock instead of a phase, there is no place between clocks. A ×2 loop then splits the last interval between clocks in two, and the next clock always lands it back on the shared count.

## References

- Euclid, *Elements*, Book VII, Propositions 1 and 2: the method for the greatest common divisor.
- Justin London, *Hearing in Time: Psychological Aspects of Musical Meter*, Oxford University Press, 2004: metre, and how listeners hear loops of different lengths against a pulse.
- Godfried Toussaint, *The Geometry of Musical Rhythm*, CRC Press, 2013: cyclic rhythms and how they combine.
