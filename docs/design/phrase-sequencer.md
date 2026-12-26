# Phrase Sequencer Specification

A module that holds up to eight note phrases, A to H, and plays one at a time. The player, or any patched rule, chooses what plays next.

- **Kind:** living specification.
- **Status:** Agreed. Not built.
- **Decision behind it:** [ADR-0111](../adr/0111-a-note-cycle-plays-one-phrase.md) (a Note Cycle plays one phrase, and a Phrase Sequencer plays several). Builds on [ADR-0012](../adr/0012-arrangement-from-phase-driven-primitives.md), [ADR-0015](../adr/0015-one-transport-per-patch.md), [ADR-0043](../adr/0043-unpatched-means-normalled.md), [ADR-0066](../adr/0066-a-patched-phase-cable-always-wins.md), and [ADR-0081](../adr/0081-a-module-does-its-job-once.md).
- **Use cases and requirements:** UC8, UC10; FR-LIB-19 to FR-LIB-22.
- **Background:** [Phase and cycles](../learn/phase-and-cycles.md).
- **Issues:** [#52](https://github.com/brylie/Kudelma/issues/52), [#681](https://github.com/brylie/Kudelma/issues/681).
- **Related:** [Arrangement](arrangement.md), [stored notes](module-data.md#notes), [polyphony](polyphony.md), [clock](clock.md).

## Goal

> I write four short phrases. I move between them while I play, or I let the patch choose: each one twice, or any one at random. Sometimes I want to jump in the middle of a phrase, and land where the next one would be by now.

## Two phases, two jobs

**Bar phase says where in the phrase the music is. Select says which phrase plays.** Each can be a cable of its own, so a slow phase can walk through A to H while the notes keep their time.

## One phrase or several

- **Note Cycle plays one phrase** ([its specification](note-cycle.md)).
- **Phrase Sequencer plays several that take turns.** They share its voices, its cables, and its place, so it can show what comes next.
- **Phrases that sound together each get a Note Cycle.** With nothing in Play, every Note Cycle counts its loops from bar 1, so they are in step whatever their lengths.

## The module

| | |
|---|---|
| Inputs | `bar_phase` (default bar phase), `play` (gate, default high), `reset` (trigger, default the Transport's reset), `next` (trigger), `previous` (trigger), `random` (trigger), `select` (phase, takes no part with no cable) |
| Outputs | `pitch`, `gate`, `velocity` (bundles, [polyphony](polyphony.md)), `start` (trigger), `done` (trigger) |
| ID | `core.seq.phrases` |
| Parameters | `phrases`: how many there are, 1 to 8, default 1. `length_a` to `length_h`: 1 to 64 whole bars, default 2. `change_at`: Loop end (default), Bar, Beat, Now. `keep_place`: off (default), on. `stop_after`: Never (default), Rounds, Bars. `stop_count`: 1 to 256, default 4, shown for Rounds and Bars. `voices`: 1 to 16, default 8. In the inspector: `mode`, shown at 1 voice: Legato (default), Retrigger ([polyphony](polyphony.md#allocation), rule 20), and `seed` |
| Data | One clip of notes for each phrase, A to H |

With more notes than voices, the oldest gives way. *Why no Quietest:* it needs the loudness of each voice on an input of its own, and the tile has seven inputs already.

The notes are in the clips. The lengths are parameters, one for each phrase. *Why:* a clip has no length of its own ([module data](module-data.md#notes)), and phrases of different lengths are a main use.

## The tile

- **The face** is the notes of the phrase that plays, over its whole length, with the "now" line in white and the sounding notes in the lit green. It fits its height to the notes and names the highest and the lowest. Double-click, the corner mark, or Ctrl+Enter (Cmd+Return on a Mac) opens the [editor](note-editor.md).
- **Under the face:** previous, next, the letters A to H, and "+". The letter that plays is filled green. The marked one has a dashed green ring, and the words at the right say when: "B in 2 bars". A press on a letter marks it.
- **"+"** adds a phrase, as a copy of the one being edited. *Why:* a variation is the usual next step. With eight phrases it is not available. A new Phrase Sequencer holds one phrase of two bars, as a Note Cycle does.
- **Remove phrase** is in the menu of each letter, as one undo step. The phrases after it move up one letter. If it was marked, nothing is marked. If it was playing, the phrase that takes its letter plays on from the same place, as after a jump, or the last one if it had the last letter. The only phrase cannot be removed.
- **Copy phrase and Paste phrase** are in the menu of the face and of each letter. They take the notes and the length together, also to and from a Note Cycle. Paste replaces the phrase, as one undo step.
- **The bottom row:** Length (Number), Change at (list), Keep place (switch), Stop after (list), Voices (Number). With Rounds or Bars, a Number stands beside Stop after, and with Never the list takes its place. Length is the length of the phrase being edited.
- **24 grid units wide,** so the row fits.
- **Spoken:** "Phrase Sequencer. Phrase A of 3, 2 bars, 9 notes. B next, in 2 bars." A request is spoken once. The change itself is silent, so speech does not cover the music.

## Rules

### The place

1. **There is one running count, and each phrase wraps it by its own length.** The count is kept in quarter notes, as the transport and the clips are. This page gives it in bars, because that is what a player counts.

   - `count` is how far the music has come. With no cable on `bar_phase`, it is the transport's position. With a cable, see rule 8.
   - `anchor` is the count that stands for the start of bar 1 of a phrase.
   - The place in a phrase is `(count - anchor) mod L`, and is always 0 or more. `L` is the phrase's length in bars times the quarter notes in a bar.

   *Why:* the place is worked out from the position and never added up, so it does not drift while a phrase plays, and it is the same at every block size ([clock](clock.md#position)).

2. **Keep place decides whether a change moves the anchor.**

   | | Play rises | The phrase changes | Reset |
   |---|---|---|---|
   | **Keep place off** | The anchor moves to now. The phrase starts from its beginning. | The anchor moves to now. The next one starts from its beginning. | The anchor moves to now. |
   | **Keep place on** | The anchor stays. The phrase joins at the place where it would be by now. | The anchor stays. The next one goes on at the place where it would be by now. | The anchor moves to now. |

   At the start, and after the Transport's reset, the anchor is bar 1 of the song.

   **"Now" is a line of the music where there is one, and not a frame.** *Why:* a line nearly always falls between two frames. An anchor on the frame would lose a part of a frame at each change, and the parts add up.

   - A change at a loop end, a bar, or a beat puts the anchor on that line exactly.
   - A rise of Play or a Reset that comes up to 1 ms after a beat puts the anchor on that beat. *Why:* a patched hand-over answers one frame late (rule 16).
   - Any other rise of Play, Reset, or change at Now puts the anchor on its own frame.

   *Why off is the default:* when you start a phrase by hand, you expect its beginning.

3. **A longer phrase keeps its own place while a shorter one plays.** A is 8 bars, B is 4 bars, and Keep place is on:

   | The count, in bars | What plays | Place in A | Place in B |
   |---|---|---|---|
   | 5 | A, at its bar 6 | **bar 6** | bar 2 |
   | 5, after a change to B | B, at its bar 2 | bar 6 | **bar 2** |
   | 7 | B, at its bar 4 | bar 8 | **bar 4** |
   | 7, after a change to A | A, at its bar 8 | **bar 8** | bar 4 |
   | 8 | A, at its bar 1 | **bar 1** | bar 1 |

   So two bars after the jump from bar 6 of A, the music is back in A at bar 8, and not at bar 4.

4. **What moves the count, and what does not.**

   | What happens | The count and the anchor | The notes |
   |---|---|---|
   | The transport stops | The count holds. | They end. |
   | The transport runs again | The count goes on from there. | A note under the place starts (rule 6). |
   | The tempo changes | The position stays, so the place stays. Only the speed changes. | They sound on. |
   | The Transport's reset, or a MIDI Start | The count is 0 and the anchor is bar 1. The module reads this from the transport itself, so it holds also with a cable in Reset, a Constant at 0 included. | They end. If Play is high, the marked phrase starts (rule 11), also in a tile that is done. |
   | A trigger in the tile's Reset | The anchor moves to that frame. The transport does not move. | As above. |
   | Play goes low | The count runs on. | They end, unless Play was a trigger (rule 11). |
   | A new time signature | The count and the anchor stay. The place is wrapped again, because the bar, and so the loop, has a new length. | It is a jump: they end, and a note under the new place starts. |
   | The position jumps, by Locate or a host | The place follows the position. | It is a jump, as above. |
   | A length changes | The place is wrapped by the new length. | As a jump, if the place moved. |
   | Keep place is switched | The anchor stays until the next change or the next rise of Play. | They sound on. |

   *Why the tile's Reset moves only its own anchor:* one phrase can start again without the song going back to the top. Two tiles stay in step if the same cable goes to both.

5. **Two Phrase Sequencers with Keep place on have the same anchor, so they stay in step.** They need no cable between them. It does not matter when their Play gates rise. A cable in the Reset of only one of them takes it out of step, until the Transport's reset.

6. **After a jump, a note sounds if the place is inside it.** It starts on the frame of the jump and plays what is left of it. If the old and the new phrase both hold the same pitch there, the note goes on and is not struck again ([polyphony](polyphony.md#allocation), rule 23).

   *Why not wait for the next note:* a long chord would leave a hole of up to a whole loop. *The cost:* an attack that the phrase does not have at that place.

7. **To start fragments from the beginning of the loops,** patch the gate that goes into Play into Reset too. *Why a cable:* with Keep place on, Play alone joins the song's count. Both are useful, and the second needs no setting of its own.

### A cable in Bar phase

8. **One turn of the cable is one bar, as with the bar phase that the input reads without a cable.** The module counts the turns: `count` is the whole turns plus the phase, times the quarter notes in a bar.

   - A wrap forward adds a turn. A wrap backward takes one away, so a phase that runs backward plays the whole loop backward, and not each bar.
   - Length, Change at Bar, Stop after Bars, and "B in 2 bars" all count turns. Beat is a turn divided by the beats of a bar.
   - Keep place works as in rules 1 to 3, also for phrases of different lengths.
   - When a cable is plugged in, the whole bars stay and the phase comes from the cable. When it is pulled, the count is the transport's again.
   - The Transport's reset, or the tile's, moves the anchor to that frame, so the phrase starts from its beginning.

   *Why a bar and not a loop:* the phrases have different lengths, so only the bar is the same for all of them. And the input reads the bar phase when it is not patched. A cable from the Transport's Bar phase must then change nothing. Phase Ratio counts turns in the same way ([clock](clock.md#phase-ratio-details)). *The cost:* one slow ramp does not sweep a loop of 4 bars. For that, patch the ramp through a Phase Ratio at Multiply 4. A cable that jumps by more than half a turn is read as a wrap, so the count can be wrong after it, until a reset.

### What plays next

9. **One phrase plays, and one can be marked as next.** Next and Previous move the mark by one, and go round at the ends. They start from the marked phrase, or from the one that plays if none is marked. So two presses of Next go two on.

10. **Select marks a phrase when its step changes.** The step is `floor(select × n)` for `n` phrases, with `select` clamped to 0 to 1 and the result to `n - 1`, as Selector reads its own `select`. Step 0 is A. A value that is not a finite number changes nothing. *The name* is the one that Selector, Distributor, Chord Sequencer, and Multi-Lane Sequencer have for this job.

    - **The last request wins,** from a hand or a cable. While Select moves inside one step, it asks for nothing. So a press of Next holds until Select enters its next step.
    - **To mark the phrase that plays takes the mark away.** Select on its way to C, when Next has already brought C, changes nothing.
    - **A new number of phrases asks for nothing.** The step is read again in silence. *Why:* "+" must not change what plays.
    - **On one frame,** the order is Reset, Play, Previous, Next, Random, Select, and then the loop end. So a request on the frame of the loop end is in time.

    **With a cable in Select, the module waits 0.2 ms at each line before it decides** (rounded up to whole frames: 9 at 44.1 kHz, 10 at 48, 39 at 192). A line here is the start, a loop end, or the bar or beat of Change at. A change at Now does not wait.

    - *Why:* a phase that runs backward is exactly on the edge of a step at the line, and enters the next step a frame or two later. Without the wait, that request is late by a whole loop, and the order depends on the tempo.
    - *The cost:* the first notes of each loop, and Start, come 0.2 ms after the line. It is the same each time, and it never adds up, because the anchor is the line. The notes of the old loop still end on time. With no cable in Select, nothing waits.
    - *Why not take a late request back into the loop that has begun:* the old phrase has struck its first note, which is then cut short, and Start fires twice.
    - *Why not look ahead along the phase:* it guesses wrong at the start and where the phase turns round.

    **Random marks another phrase, and never the one that plays.** Each of the others is equally likely, from the module's seed, and one draw is used for each trigger. It is the rule of Selector's Random mode with Allow repeats off. With one phrase it does nothing. *Why in the module:* only the module knows which one plays and how many there are. A Reset starts the draws again, so the same patch gives the same order. *Why no setting for repeats:* the Random module into Select already allows them.

11. **Play starts the marked phrase.** That is the step of Select if it has a cable, else a request that came while Play was low, a triggered run included, else A. Reset does the same while Play is high, and it also starts a tile that is done. So a tile with nothing in Play can play again. Select is a switched input here (ADR-0043): with no cable it asks for nothing. *Why A:* a part sounds the same each time it comes back ([arrangement](arrangement.md#rules), rule 6).

    **A trigger starts a run that ends by itself.** Play was a trigger if it falls 1 ms or less after it rose, with no reset between the two, as in the [Note Cycle](note-cycle.md#rules), rule 4.

    - **With Stop after at Rounds or Bars,** the tile plays until that ends it (rule 15).
    - **With Never,** it plays the marked phrase to its end, and then `done` fires. The run ends at the first loop end, whatever is marked by then, and the mark stays for the next Play. With Keep place on, it joins the phrase at its place, and so plays what is left of it.
    - **A new rise of Play** starts a new run. **A reset** ends the run, because Play is low then, and `done` does not fire.
    - *Why:* the same cable into Play must not work in one module and be silent in the other.
    - **So one Done can go straight into the next tile's Play,** with no State Machine. And a cable from `start` to `next` makes each trigger play the next phrase.

12. **Change at says when the marked phrase takes over:** at the end of the loop that plays, at the next bar, at the next beat, or on the frame of the request. Bars and beats are those of the transport, or of the cable in Bar phase, and not of the phrase. *Why:* a phrase that starts off the beat must not pull the next change off the beat too.

13. **Start fires on each frame where the phrase that plays passes its beginning,** by going round or by starting there. With Keep place on, a change into the middle fires nothing. *Why it exists:* a rule needs to choose before the loop ends. A rule that hears of the end itself answers one sample late, after a feedback loop's delay (ADR-0002), and the change then waits a whole loop.

### Stopping, and handing over

14. **A round ends when the music comes back to A from another phrase,** by Next, Random, or Select. Previous and a pressed letter never count. In a tile with one phrase, each loop is a round.

15. **Stop after ends the tile by itself, after a number of rounds or bars.** It counts from the last time Play rose or a reset came. On the frame where the next round would begin, or where that many bars have passed, the gates are low, `done` fires, and the tile is silent until Play rises again, or a reset comes while Play is high (rule 11). A reset while Play is low, the tile's or the Transport's, keeps it silent: it moves the anchor and clears the count, and the next rise of Play starts the marked phrase. After a jump of the position, the bars that were left are still left.

    *Why in the tile:* a counter outside hears that the last round is over only when A has started again. It answers a sample later, and A's first note is then struck before the next block.

16. **Blocks follow each other through Done.** A State Machine holds the block that plays. Each Done goes into an Event, and each State gate into a Play. The loop of cables answers one frame late (ADR-0002). **So a block's first note is one frame late, and never two,** because the anchor is the line and not the frame (rule 2). A cable in Select adds its own 0.2 ms, which does not add up either. For fragments that last 32 bars, set Stop after to Bars and 32.

### A worked example: a slow phase chooses

Four phrases of 2 bars. Change at is Loop end. Phase Span (Repeat, Bars 16) goes into `select`, with or without one more module between them.

| Between Phase Span and Select | What plays, loop by loop |
|---|---|
| Nothing | A A B B C C D D |
| Phase Mirror, Turn at 0% | D D C C B B A A |
| Phase Warp, Bend, Amount 0.5 | A A A A B B C D |

- **The step changes on the line, or just after it,** and both are in time (rule 10).
- **Phrases of different lengths** still change only at their own loop ends, so a long one can pass a whole step of Select, and that step is not heard.

### A worked example: each one twice, then another at random

`start` goes into a Clock Divide (Division 2, Offset 1), and that goes into `random`. Change at is Loop end, and Keep place is off.

| The loop that starts | Start | Clock Divide | What is marked |
|---|---|---|---|
| A, first time | fires | is silent | nothing |
| A, second time | fires | fires | another one, C |
| C, first time, at the end of A | fires | is silent | nothing |

- **The lengths make no difference,** because `start` fires once for each loop, long or short.
- **With Keep place on, and phrases of different lengths, it goes wrong.** A change can land in the middle of a loop, where `start` does not fire, so the count is no longer "twice".
- **The Transport's reset reaches the Clock Divide with no cable** ([clock](clock.md#an-unpatched-reset-follows-the-song)), so both start again together. A cable into the tile's Reset must also go into the Clock Divide's Reset. If not, the count can start on the wrong one. A change by hand in the first loop does the same.

### Two blocks on one synth

Two Phrase Sequencers can play the same voices through a [Note Join](note-join.md). Nothing here needs it.

## Acceptance criteria

- [ ] With Keep place on, and phrases of 8 and 4 bars, the table in rule 3 holds on the exact frames (test).
- [ ] Two Phrase Sequencers of 3 and 4 bars, with Play gates that rise at different times and Keep place on, are each at the place the transport gives, on every frame, for 100 bars (test).
- [ ] A tempo change does not move the place. A stop holds it. Each row of rule 4 has a test.
- [ ] The Transport's Bar phase patched into `bar_phase` strikes the same notes on the same frames as no cable, from bar 1 and with no jump (test).
- [ ] A backward bar phase plays a loop of 4 bars backward as a whole (test).
- [ ] A rule fed by `start` changes the phrase at the end of that same loop (test).
- [ ] In the worked example, with phrases of 2, 1, 4, and 2 bars, each one plays exactly twice and is never followed by itself, for 200 changes (test).
- [ ] With Select held still, or moving inside one step, a press of Next still changes the phrase, until Select enters its next step (test).
- [ ] The three rows of the Select example play as written, from the first loop, at tempos from 40 to 300 BPM, at 44.1, 48, and 192 kHz, and with spans of 8 to 64 bars (test).
- [ ] With a cable in Select, no note of the old phrase starts at a line where the phrase changes, and Start fires once (test).
- [ ] "+" with a cable in Select changes nothing that plays (test).
- [ ] At a hand-over, no note of A sounds after the last round, and the first note of the next block sounds (test).
- [ ] A trigger into Play, with Never, plays the marked phrase once and fires Done on its loop end. With Rounds and with Bars, it plays until Stop after ends it (test).
- [ ] Two tiles, each with Done into the other's Play, take turns 100 times, and each ends on the exact frame of its bar line (test).
- [ ] A tile that is done starts again on a reset with Play high, and stays silent on one with Play low, for the tile's Reset and the Transport's (test).
- [ ] Stop after 32 bars fires Done on the frame 32 bars after Play rose, also when Play rose in the middle of a bar (test).
- [ ] After 100 hand-overs between two blocks of 32 bars, at 120, 123, and 97.3 BPM, each block ends on the exact frame of its bar line (test).
- [ ] After 1,000 changes at the loop end, the next loop still starts on the frame of its bar line (test).
- [ ] The output is the same at block sizes 1, 77, and 512 (reference test).

## Out of scope

- Recording from a keyboard (OQ-15).
- Several play positions over one phrase (Fugue, MT-SEQ-08).
- Audio loops.

## Details

- **The tile's Length** is that of the phrase being edited, because a value that changes by itself is hard to set.
- **Chance** is drawn once for a note each time the place comes to it, from the seed. A Reset starts the draws again.
- **A block that starts off the beat** keeps one frame of delay for each hand-over: about 2 ms in 100, at 48 kHz. A start by hand goes through a Clock Quantise first, as in [arrangement](arrangement.md#rules), rule 4.
