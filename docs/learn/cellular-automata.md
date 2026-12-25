# Cellular automata

How a row of on and off steps can grow the next row from a tiny rule, why one number from 0 to 255 names every such rule, and why some rules give order and others look random. For musicians and developers who are new to generative rhythm.

- **Kind:** explainer.
- **Used by:** [Generators specification](../design/generators.md#growing-pattern-mt-seq-09).
- **Code:** the module `core.seq.growing-pattern` in [`crates/kudelma-modules/src/gate/automaton.rs`](../../crates/kudelma-modules/src/gate/automaton.rs), and the algorithm `kudelma_dsp::automaton` in [`crates/kudelma-dsp/src/automaton.rs`](../../crates/kudelma-dsp/src/automaton.rs).

## The idea

Take a row of 16 steps, each on or off. Make a new row from it. Each new step looks only at three steps of the old row: the one in the same place, and its left and right neighbours. A fixed rule turns those three into on or off. Do it again, and again. Each row is a bar of rhythm, and the rows together are a piece that grows from its first bar.

This is an elementary cellular automaton. Stephen Wolfram studied all of them in "Statistical Mechanics of Cellular Automata" (*Reviews of Modern Physics* 55, 1983).

## One number for the whole rule

Three steps, each on or off, can be in 8 cases. Read each case as a binary number, on as 1: off, off, off is case 0, and on, on, on is case 7. A rule says, for each of the 8 cases, whether the new step is on. That is 8 answers of yes or no, which is 8 bits: a number from 0 to 255.

Rule 30 is 00011110 in binary. Reading its bits from the right, cases 1, 2, 3, and 4 give an on step and the others give off. Every elementary rule is one of these 256 numbers, so a single number knob reaches all of them.

## The row is a ring

The first and last steps of a row also need two neighbours. In a loop of steps, the last step is followed by the first, so the module treats the row as a ring: step 1's left neighbour is the last step. A pattern that drifts off one end comes back at the other, as a rhythm that loops does.

## Four kinds of behaviour

Wolfram sorted the rules by what they do, starting from almost any row:

1. **They die or freeze.** Every step turns off, or the row stops changing. Rule 0 turns everything off. Rule 204 copies the row unchanged.
2. **They repeat.** The row settles into a short cycle, or a pattern that just moves along. Rule 184 moves each on step one place right when the next place is free, like cars in traffic.
3. **They look random.** The rows never settle and show no plain pattern. Rule 30 is the famous one: its middle column has been used as a random number source.
4. **They build structures.** Patterns that hold together and move, and meet each other. Rule 110 is the best known.

On 16 steps, from one on step at step 1, `x` for on and `.` for off:

```text
rule 30          rule 90          rule 110
x...............  x...............  x...............
xx.............x  .x.............x  x..............x
..x...........xx  ..x...........x.  x.............xx
xxxx.........xx.  .x.x.........x.x  x............xx.
x...x.......xx..  ....x.......x...  x...........xxxx
xx.xxx.....xx.xx  ...x.x.....x.x..  x..........xx...
```

Rule 90 grows a nested triangle: each step is on when exactly one of its neighbours was. It is Pascal's triangle with the odd numbers on.

## Why a row can die out

Under any even rule, case 0 (all three off) gives off, so a row with no on step stays silent forever. Many rules reach that row within a few bars. A module that went silent until someone reset it would be a trap on stage, so Growing Pattern starts again from its first row when that happens. This is a musical choice, not part of the theory.

## Same every time

From the same first row and the same rule, the rows are always the same: nothing in the rule is random. A random first row comes from the module's seed, so it too is the same on every load ([repeatable randomness](repeatable-randomness.md)).

## Further reading

- S. Wolfram, "Statistical Mechanics of Cellular Automata", *Reviews of Modern Physics* 55, 1983, pages 601 to 644.
- OEIS A051023, the middle column of rule 30.
