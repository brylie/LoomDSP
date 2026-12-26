# Chord changes, three ways

One musical goal, a piece whose chords change, built at three levels: a fixed order, then chance, then the patch's own memory. Each level keeps the same Chord Sequencer and changes only what tells it which step to play. For musicians who build pieces that play themselves.

- **Kind:** explainer.
- **Used by:** [Chord Sequencer](../modules/core.seq.chords.md), [Counter](../modules/core.clock.counter.md), [Compare](../modules/core.logic.compare.md).
- **Related:** [Chords and voicings](chords-and-voicings.md), [Repeatable randomness](repeatable-randomness.md), [Triggers and gates](triggers-and-gates.md).
- **Examples:** [Chord sequencer](../../patch-library/patches/chord-sequencer.ron), [Drifting Bed](../../patch-library/patches/drifting-bed.ron), [Listening Voices](../../patch-library/patches/listening-voices.ron).

## The part that stays the same

The Chord Sequencer holds a lane of chords, one per step, and plays one step at a time on its own voices. Write the roots as scale steps, and every chord follows the patch's scale. With Voice leading on, each step's voicing comes from the chord before it in the lane, so a step sounds the same at every level below, however it was reached. The voices that play it never change between the levels below: a pad on the whole chord, an arpeggio on its notes, a bass on its lowest note. Only the **Source** changes, the setting that says which step plays.

## Level 1: a fixed order

Source **Phase** follows the bar. With **Division** at 1, the lane moves one step a bar, in order, and starts again after **Steps** steps.

This is a progression, as a song has. It is easy to hear and easy to change: move a chord in the lane and the piece changes there. It never surprises you, which is its strength and its limit. A slow ambient piece in a fixed order of four chords repeats every four bars, and the ear soon knows it.

## Level 2: chance decides

Source **Select** plays the step that the **Select** input points at: 0 is the first step and 1 the last. Put a [Random](../modules/core.mod.random.md) on Select, and each trigger into Random picks a chord.

Two more modules make it musical:

- A [Counter](../modules/core.clock.counter.md) on a slow pulse fires **Wrap** every 4 pulses, so a change can only come on a phrase, never in the middle of one.
- A [Chance](../modules/core.gate.chance.md) between the Counter and Random lets some of those moments pass. At 0.7, about three phrases in ten keep their chord, so a chord sometimes stays for a long time.

Drifting Bed does exactly this. The chords are still the ones you wrote, so it stays in your harmony, but the order is new. The same seeds give the same order every time the patch opens: change a Seed to hear another ([Repeatable randomness](repeatable-randomness.md)).

## Level 3: the patch remembers

Chance forgets. Each pick is new, so a pattern you liked never comes back. A [Shift Register](../modules/core.logic.shift-register.md) remembers. In Gates mode with Source set to Loop, it holds a loop of high and low stages, and its **Stepped** output reads the first eight as one number from 0 to 1. Clock it on each phrase and put Stepped on the Chord Sequencer's Select: the chords now follow a loop that repeats.

Turn **Change** up a little, and now and then a stage flips on its way round the loop. The progression repeats long enough to learn, then shifts a little, then repeats the new version. That is close to how a player varies a part.

The patch can also choose *when* a change may happen. Compare in **Below** on a voice's envelope is high while that voice is silent. Use it as the trigger for the change, and a new chord or note arrives only while it cannot be heard. Listening Voices uses this for its low voice.

## Choosing a level

| Level | You hear | Use it when |
|---|---|---|
| Fixed order | The same progression, every time | The harmony is the point, as in a song |
| Chance | Your chords, in an order that never quite repeats | A bed should keep moving without a form |
| Memory | A pattern that repeats, then slowly changes | You want something to learn and then lose |

The levels mix. A fixed order can have chance rests, and a remembered loop can still skip a change by chance.

## Try

1. Open Drifting Bed. Set the Chance before the chord Random to 1, then to 0.3, and listen to how long each chord stays.
2. Replace that Random with a Shift Register in Gates mode, its Stepped output on the Chord Sequencer's Select, and its Clock on the Chance's output. Set Change to 10%.
3. Set the Chord Sequencer's Source to Phase and Division to 1. You now have a fixed order of the same chords. Which of the three do you want to listen to for an hour?
