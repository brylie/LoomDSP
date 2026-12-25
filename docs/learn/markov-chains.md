# Markov chains

How a table of "what followed what" can play a melody that sounds like the one it learned from but never quite repeats, why counting moves is all it takes to fill the table, and how a table can start from what melodies in general do. For musicians and developers who are new to generative melody.

- **Kind:** explainer.
- **Used by:** [Generators specification](../design/generators.md#melody-chain-mt-seq-10).
- **Code:** the styles in `kudelma_theory::melody` ([`crates/kudelma-theory/src/melody.rs`](../../crates/kudelma-theory/src/melody.rs)), the module `core.seq.melody-chain` in [`crates/kudelma-modules/src/gate/markov.rs`](../../crates/kudelma-modules/src/gate/markov.rs), and the table `kudelma_dsp::markov::Chain` in [`crates/kudelma-dsp/src/markov.rs`](../../crates/kudelma-dsp/src/markov.rs).

## The idea

Play a short line: C, D, E, C, D, G, C. Now write down, for each note, which note came next:

| After | Came next |
|---|---|
| C | D, D |
| D | E, G |
| E | C |
| G | C |

To make a new line, start on C and look at its row. C was always followed by D, so play D. D was followed by E once and G once, so toss a coin. Say E. E was always followed by C. And so on.

The new line only ever makes moves the old line made, and it makes them about as often. So it keeps the character of the old line: its steps, its leaps, its home note. But the coin tosses send it a different way each time, so it never quite repeats.

This is a first-order Markov chain, named after Andrey Markov, who studied chains of chance events in 1906. "First order" means the next note depends only on the note now, not on the notes before it.

## Counting is learning

The table needs chances: after D, how likely is E? The simplest answer is to count. If D was followed by E three times and by G once, then E gets 3 out of 4 and G gets 1 out of 4. T. W. Anderson and L. A. Goodman showed in 1957 that this ratio is the best estimate from what was heard ("Statistical Inference about Markov Chains", *Annals of Mathematical Statistics* 28).

So learning is adding one to a count each time a note follows another. The more you play, the closer the chances come to your habits.

## Picking a note

To pick from a row, line up its moves one after another, each as long as its count: E takes 3 places and G takes 1. Pick a place at random, with every place equally likely. E is under 3 of the 4 places, so it comes up 3 times in 4. Randomness that is the same every time the patch opens comes from a seed ([repeatable randomness](repeatable-randomness.md)).

## What makes a line sound like a melody

A table filled from nothing plays nothing, and a table filled from random notes plays random notes. But melodies in general have habits, and researchers have counted them in thousands of songs. Three habits matter most (D. Temperley, *Music and Probability*, 2007):

- **Most moves are small.** In over 6,000 European folk songs, more than half of all moves are 2 semitones or less: a step, a repeat, or a half step. Leaps happen, but rarely.
- **A line stays in its range.** The same songs span 13.6 semitones on average, a little over an octave. A line that has climbed high tends to come back down. After a leap to the top of its range, the only way left is back, which is why a leap is so often followed by a turn (P. von Hippel and D. Huron, 2000).
- **Some notes are home.** In a key, the root, the fifth, and the third are heard as stable, and the others lean toward them. C. L. Krumhansl and E. J. Kessler measured this in 1982 by asking listeners how well each note fits after a key is set: the "key profile".

Multiply the three together and you get a chance for every move: from the note now, how likely is each note in the register? That is a Markov table too, but filled from theory instead of from one tune. Temperley found that this simple product predicts real melodies nearly as well as tables with thousands of counts.

How tight each habit is depends on the music. Hymn tunes move in the smallest steps and stay in the narrowest range; classical themes leap more and roam wider. Melody Chain's styles (Folk, Hymn, Song, and Wide) use the sizes Temperley measured in each kind of music. **Even** turns the habits off, so every note of the range is equally likely. Play Even, then Folk, and you hear what the habits add.

A key is not a style. Major, minor, and dorian lines move by the same habits; only their notes differ, and those come from the patch scale.

### Theory first, then what you play

When Melody Chain learns, each move you play adds one count on top of the style. **Weight** says how many moves the style is worth: at 16, sixteen moves you played out of a note count as much as the style, so the line slowly takes on your habits. At 0, a note you have played from follows only you. Clear takes the line back to the style alone. Statisticians call this a prior: what you believe before you hear anything, which the evidence then shifts (A. Gelman and others, *Bayesian Data Analysis*, 2013).

## What the table cannot do

- **It has no memory past one note.** A phrase that rises for four notes and then falls can turn round after any note, because each move only knows the note before it. Longer phrases need a higher order, which looks at two or more notes back. Its table grows fast.
- **Its notes are the register's.** Melody Chain plays the scale's notes between Lowest and Lowest plus Span. A note you play outside the range is moved by octaves into it, and a note between scale notes is learned as the nearest one.

## In Kudelma

The module **Melody Chain** plays its style from the first step, in the patch scale, and follows a key change at its next step. While **Learn** is on, each note on its `played` gate adds one move from the note before. What it learns is not saved yet: closing or reopening the patch, or Panic, forgets it, and the style plays on. Open the example `markov-learner.ron` to hear Folk, with moves learned from the built-in Changing melody on top.

C. Ames surveys the use of Markov chains for melody in "The Markov Process as a Compositional Model: A Survey and Tutorial" (*Leonardo* 22, 1989).

## Try it

1. Write down a tune you know, eight notes long, and make its "came next" table by hand. Which note has the most moves out?
2. In `markov-learner.ron`, turn Learn off and switch Style between Even and Folk. Count how many of 16 moves are steps in each.
3. Set Weight to 0, turn Learn on, and let it learn for a bar. Then press Clear. What changes, and what stays?
4. Set Span to 5 and then to 36 with Folk. Where does the line spend its time?
