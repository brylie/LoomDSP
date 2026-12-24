# Physical Instruments Specification

Acoustic instruments that Kudelma calculates as they are played: strings, reeds, pipes, bars, bells, drums, and more. No recordings.

- **Kind:** living specification.
- **Status:** Outcome, limits, and way of working Agreed by Brylie, 2026-12-15. The recipe of each instrument and the final architecture are open on purpose ([Who decides what](#who-decides-what)). The struck, plucked, shaken, and bowed families have modules. The blown ones do not yet.
- **Use case and requirements:** UC13, FR-LIB-32, NFR-PERF-09.
- **Decisions behind it:** [ADR-0087](../adr/0087-build-from-published-methods-free-of-known-patents.md) (published methods), [ADR-0018](../adr/0018-clean-room-module-development.md) (clean room), [ADR-0035](../adr/0035-pure-dsp-algorithms-in-loom-dsp.md) (algorithms apart from modules).
- **What to build, and in which order:** the [instrument catalogue](../product/instrument-catalogue.md).
- **Evidence:** [Physical modelling of acoustic instruments](../research/2026-12-15-physical-modelling.md) and [What the instrument lab found](../research/2026-12-15-instrument-lab-findings.md).
- **Tool:** the [instrument lab](instrument-lab.md).

## Goal

A musician patches and plays a whole orchestra, and instruments from many other traditions, as living parts of a modular patch. A slow LFO bows a viola. A random source blows a flute. A keyboard plays a marimba. Forty players sound together on a laptop.

Sampled instruments cannot do this. They take gigabytes, and they only replay what somebody recorded. A calculated instrument takes almost no space and answers every movement.

This is a large goal, and it is meant to be. It is reached by many small steps, each worth having alone, and by not giving up on an instrument until it is good.

Kudelma is a gift, so these instruments must be safe to give: our own code, from published methods, with sources named.

## What "done" means

### For one instrument

1. **It is recognised.** A musician who hears it without its name can tell what kind of instrument it is, and wants to play it. Brylie's ear decides.
2. **It plays well from a keyboard.** A plain note from MIDI sounds good with no other cable. Velocity and the modulation wheel do something musical.
3. **It plays well from a patch.** Each thing a player moves, such as bow speed, bow force, breath, or where a string is plucked, can be moved by any signal while the note sounds, with no click.
4. **Wrong playing sounds like wrong playing.** A bow pressed too hard scratches and a flute blown too hard jumps to its octave. The instrument never gets stuck, and a normal setting brings it back.
5. **It has its techniques.** The player picks a playing technique, such as *pizzicato* or *staccato*, and can change it while playing.
6. **It meets the [limits](#limits).**

### For the orchestra

A patch in the library plays a short piece with at least 24 instrument voices from six families, live, inside NFR-PERF-01's budget. A second one plays itself from LFOs and random sources, with no notes from outside.

## Limits

The numbers come from what the prototypes already reach, with room for what is missing. They are measured in the lab, at 48 kHz, on the reference machine of NFR-PERF-01.

| Limit | Value | Today's sketches |
|---|---|---|
| Cost of one voice with its body | Under 0.3% of real time | 0.07% to 0.25% |
| Cost of 64 voices | Under 16% of real time | 3% to 12%. 64 players in sections: 16.7% when 128 play, and about 18% when 512 play, which is over ([why](bowed-string.md#acceptance-criteria)). |
| Memory of one voice | Under 64 KB | 1 to 20 KB |
| Data one family adds to the program | Under 100 KB | None |
| Pitch, over the instrument's normal range, at its normal settings | Within 5 cents | Struck, plucked, and bowed: 0 to 4 cents. Blown: up to 12. |
| Time a normal attack needs to speak | Under 100 ms from middle C up. Lower notes may take longer, as real ones do. | From middle C up, struck, plucked, and bowed: 0 to 25 ms, and each player of a section 65 ms. Blown: up to 260 ms. Lower bowed notes: up to 215 ms. |
| Random controls for 20 s | No value that is not finite, and no sample at the lab's limit | Finite. Of the instruments, only the brass sketch reaches the limit. |
| Sample rates | The same pitch and nearly the same sound at 44.1, 48, and 96 kHz | Struck, plucked, and shaken: within 4 cents, and 2.3 dB in each octave. Bowed: within 4.2 cents and 3.3 dB. Blown: within 12 cents, and up to 14 dB. |

**A section counts its limits by the player.** Each player is one voice, for cost and for memory. *Why:* each one is a whole instrument, so eight players do the work of eight voices.

An instrument that needs more than this may still be worth it. Then its specification says why, and Brylie decides.

These rules hold too:

1. **No recorded audio,** in the program, in a patch, or as an excitation. Small tables of numbers, such as the pitches of a bell's partials and how long each rings, are allowed, with their source named. *Why:* such numbers describe an instrument. They are not a recording of one.
2. **Recordings may be measured,** as rule 8 of the [instrument lab](instrument-lab.md#rules) says: our own, or ones whose terms allow it.
3. **Published methods, with the source and year named.** A method from the last 20 years needs the check in ADR-0087 before it merges.
4. **Clean room.** Read papers, books, and standards. Never read another project's source code, and use no outside library for the sound.
5. **The hard rules of `AGENTS.md` hold in full:** real-time safety, block-size invariance, determinism with seeded noise, and code that builds for WebAssembly.
6. **Names with respect.** An instrument from a living tradition gets its own name, tuning, and techniques from sources of that tradition. One that is sacred or restricted stays out until someone from that tradition has been asked.

## The approach: mixed on purpose

Full physical detail is not the aim. The aim is an instrument that sounds right and plays right for the least work. So each part of an instrument uses the simplest method that convinces the ear:

| Part | Usual choice | Simpler choice, when the ear agrees |
|---|---|---|
| The player's movement | A curve of force, speed, or breath through the note | An envelope |
| What makes the sound start: bow, reed, lips, air jet, pluck, mallet | The physics of the contact, as it decides how the instrument answers | A shaped pulse or noise |
| What rings: a string or an air column | A delay line with a loss filter | A few modes |
| What rings: a bar, a bell, a skin | A bank of modes | Fewer modes |
| The body of a plucked string | Its answer in the pluck, before the string | A tone filter after the string |
| The body of a bowed string, the bell, the room around the bridge | A tone filter: peaks, dips, and cuts in a row | An EQ |
| Breath, bow hair, keys, frets | Filtered noise that follows the movement | A short burst |
| A section of players | Several voices with small differences | Fewer voices and an ensemble effect |

Physics earns its cost where the player touches the instrument, because that is where it answers back. Ordinary synthesis and filters do the rest, many of which `kudelma-dsp` already has.

## Breath and bow are cycles

A player breathes in and out. A bow goes down and up. Bellows open and close. Each is a cycle with a limited length, and it shapes music: phrases are as long as a breath. Kudelma is built on phase, and a phase is such a cycle. So an instrument that is blown, bowed, or pumped has one:

1. **The cycle is a phase,** from 0 to 1: how much of the breath, the bow, or the bellows is used. The player can see it, and the patch can read it.
2. **Playing uses it up.** The model works out the flow of air or the speed of the bow in any case, and that is what drains the supply. A loud note ends sooner, and no extra rule is needed for it.
3. **So a long note is a gentle one.** Soft breath lasts longer, and it also gives fewer and weaker high harmonics, as the model already does. Length, loudness, and tone belong together, as they do for a real player.
4. **At the end, the player turns.** The bow changes direction. The breath is taken anew, which needs a moment of silence. Where the notes leave a gap, the breath is taken there.
5. **The patch can follow it.** A trigger marks each turn, so other parts can breathe with the player.
6. **The patch can lead it.** A phase from elsewhere can drive the cycle. One slow phase can then make a whole section breathe, or bow together.
7. **Players in a section need not breathe together.** Small differences between them keep a long chord sounding without a gap.
8. **Endless is a choice.** Drones, bagpipes, organs, and players who breathe in circles never stop, and some patches must not.

An instrument that is struck or plucked has no such cycle.

The way this reaches the player, as ports and controls, is for each family's specification. The bow tries it first (step B1), then the breath (step C1).

*Why:* Kudelma makes living systems, and nothing is closer to life than breath.

## Recommended architecture

This is a starting point with its reasons, not a decision. The first instruments test it, and an ADR settles it ([below](#who-decides-what)).

```mermaid
flowchart LR
    notes[Notes, cables, LFOs] --> gesture[Gesture<br/>a technique as curves]
    gesture --> exciter
    subgraph one[One module, solved together in each sample]
        exciter[Exciter<br/>bow, reed, lips, jet] <--> resonator[Resonator<br/>string, tube, bar, skin]
    end
    resonator --> body[Body]
    body --> out[Audio]
```

1. **Three layers of code.**
   - `kudelma-dsp` keeps single algorithms that are useful alone: delay lines, filters, the modal bank, and new ones such as a friction curve.
   - A new crate, `kudelma-physical`, holds whole instruments: exciter and resonator together, bodies, gestures, and the numbers of each instrument. It follows the same rules as `kudelma-dsp` and depends on it.
   - `kudelma-modules` wraps them, as it wraps every algorithm.
   - *Why a new crate:* an instrument joins many algorithms and carries data, while `kudelma-dsp` holds one algorithm at a time. A separate crate also lets other projects use the instruments alone. No `kudelma-math` crate is needed until two crates need the same mathematics.
2. **One module for each family, not for each instrument.** The player picks the instrument from a select list: violin, viola, cello, double bass. Instruments of one family share code and differ in numbers. *Why:* a new instrument is then a new set of numbers, and the module browser stays short.
3. **The exciter and the resonator are one module.** A bow and its string push on each other within one sample, and a cable between two modules adds a delay of one sample. That is the exception [ADR-0081](../adr/0081-a-module-does-its-job-once.md) allows for parts that work together by design.
4. **The body of a string is not a bank of modes that the string drives.** A plucked string has its body in the pluck. A bowed string has a tone filter after it. That filter may be a module of its own, so that other sounds can use a violin's body too. *Why:* a string and a body both answer in proportion to a pluck, so the body may come first. A bow that slips does not, so a bowed string's body comes after it ([plucked strings](../research/2026-12-15-plucked-strings.md#sources)).
5. **The gesture is a layer of its own.** A note says "play this pitch, this hard". A violin needs bow speed, force, and position that move together through the note. The gesture layer turns the first into the second. A technique is a set of numbers in that layer, and a cable into a control takes over from it. *Why:* the lab shows that a plain note makes a poor attack, and that most techniques are movements, not new models.
6. **Techniques are reached in more than one way:** a select list on the module, which a cable, a mapping, or a key can also move. How exactly is open.

## Way of working

Each instrument is an experiment until it sounds right. This loop keeps experiments short and honest:

1. **Choose** the next instrument from the [catalogue](../product/instrument-catalogue.md#the-order). Among instruments that are built, [instrument progress](../product/instrument-progress.md) says which is furthest from its recordings.
2. **Read** the published work on it, and write down the sources.
3. **Sketch** it in the lab. Where two recipes look possible, sketch both and compare their sound, cost, and tuning.
4. **Listen and measure.** Play it. Read its report, its picture, and a sweep of each control. Compare it with a recording where the terms allow.
5. **Put it on the [listening list](#working-without-stopping)** once the numbers are good. Good numbers do not prove a good sound, so Brylie's ear has the last word.
6. **Write down what was learned,** also what failed, in a dated snapshot in `docs/research/`, one for each family.
7. **Finish it.** Pass the [gate](#the-gate-of-a-step), and draft the family's specification, with the recipe, its sources, its controls, and its techniques. Once it is Agreed, move the code from the sketch to its crate with tests, delete the sketch, and build the module, its face, its help, and an example patch.

Finish the first instrument of a step before its relatives. *Why:* the first one tests the whole way from the lab to a patch, and the rest are then mostly numbers.

### The gate of a step

The [catalogue](../product/instrument-catalogue.md#the-order) orders the work in steps, where later ones use what earlier ones built. A weak early step weakens everything after it, so a step is finished only when:

1. its first instrument meets the [limits](#limits) over its normal range, soft and loud;
2. each of its controls has been swept, and the note holds over the middle of every range;
3. its picture and numbers have been compared with published measurements, or with a recording whose terms allow it, and the differences are written down;
4. it plays from a keyboard alone, and from an LFO and a random source, in scenes kept in the repository;
5. the new foundation has tests of its own, and names its method, source, and year;
6. every earlier instrument does as well as before: `kudelma-lab report --against` compares it with a report saved from `main` on the same machine, or, for one that an earlier step of the same stage added, from the last commit of that step;
7. its snapshot in `docs/research/` is written, and it is on the listening list.

The relatives of the first instrument meet points 1 to 4 too.

**The gate is a gate of the lab.** A step that passes it is finished, with no module yet, and the next step can start. Its commits hold the sketch or the algorithm, its tests and scenes, and its snapshot. A stage is one pull request with at least one commit for each step, and its description holds the draft of each family's specification that is not yet agreed.

**The module follows.** When Brylie agrees to the specification of a family, building its modules, faces, help, and example patch goes before any new step, in a pull request of their own. *Why:* the instruments of a stage can then merge and be heard in the lab while the modules are built.

### Working without stopping

A coding agent can work through the whole order alone, with [natural places to stop, review, and merge](../product/instrument-catalogue.md#the-order). These rules keep it going, and keep it honest:

1. **One step at a time, in order,** each in one or more commits of its own. A stage is one pull request, ready for review when the whole stage is finished. It may open as a draft before that, and it does so when the first specification is drafted, so the draft has a place. Branch from `main`. A stage that needs an unmerged one branches from that stage's branch, and says so in its pull request. *Why:* the steps of a stage are judged together, and fewer, bigger reviews cost Brylie less time.
2. **Brylie's listening does not block the next step.** Each stage's pull request has a listening list: which scenes to play, how to play the instrument in the lab, what to listen for, and what the agent is unsure of. Never write that something sounds good. An agent cannot hear; write what was measured.
3. **What Brylie hears comes first.** When Brylie says that an instrument needs work, that goes before any new step.
4. **The agent works at most one stage ahead of Brylie's review.** After that it improves what exists instead of adding more. *Why:* a wrong foundation is cheap to change under one stage and costly under three.
5. **At the end of each stage, look back.** Play the stage's instruments together in one scene. Then improve the weakest one before the next stage.
6. **When a step does not pass after three different recipes,** write down what was tried and what went wrong, mark the step as waiting, and take the next one that does not build on it.
7. **Never change a limit, a test, or a saved report to make a step pass.** Propose the change, with the evidence, and wait for Brylie.
8. **Stop and ask** before building a method that may not pass the check in ADR-0087, adding a dependency, using a recording with unclear terms, or building an instrument that may be sacred or restricted. The rest of the work goes on.
9. **Modules wait for agreement, and steps do not.** Sketches, algorithms, and research need none. A specification that is not yet agreed stays in the description of the stage's pull request, not in a file, because `main` holds only agreed ones. Go on with the next step while it waits.

The work is finished when every step has passed its gate, and Brylie has listened to each instrument and agreed.

## Who decides what

| Question | Who decides |
|---|---|
| Which algorithm, how many modes, which curve, how the parts are split inside a crate | The developer, by experiment, and the research snapshot says why |
| The order of the relatives within a step, and of the steps in stage E | The developer |
| Any other change to the order of the steps | The developer proposes it, with the reason. Brylie decides. |
| `kudelma-physical` or another split, and the shape of the gesture layer | The developer proposes an ADR once the bow (step B2) and the breath (step C1) have both been tried on it. Brylie decides. Before that, instruments of stage A may leave the lab into `kudelma-dsp`, as the modal bank did. |
| What a player sees: modules, ports, controls, ranges, techniques, names, faces | The family's specification, Agreed by Brylie, after the module designer's advice |
| Whether an instrument sounds good enough | Brylie |
| A method that may not pass the check in ADR-0087, or a limit that cannot be met | Brylie |

The developer does not stop to ask about the first two rows. A wrong turn in a sketch costs little.

## Questions the experiments answer

1. Does one gesture layer serve bow, breath, and lips, or does each need its own?
2. How does a technique reach a note: a select list, a key, a cable, or a value for each note?
3. Do friction, reeds, and lips make aliasing that can be heard, and does that need a higher rate inside the model?
4. How many players does a section need before it sounds like one?
5. What does a whole voice cost inside the engine, with its gesture and its cables?
6. How do strings that share one instrument work: a strummed guitar, a piano with its pedal down, a sitar's sympathetic strings?
7. Can a light model give a believable gong or cymbal?
8. Which module category and ID prefix do the instruments take? `phys` already means moving bodies such as springs. Settled: `core.acoustic.*`, in the Sources family ([Bars and Bells](bars-and-bells.md#name-and-id)).
9. How does the [cycle of breath and bow](#breath-and-bow-are-cycles) feel best: is an endless supply the normal setting, how does a note change as the supply runs low, and what happens to a note that is held past its end?

## Acceptance criteria

For each family:

- [ ] Given its instruments at their normal settings, when the lab measures them, then each one meets the [limits](#limits), or its specification says why not.
- [ ] Given a MIDI keyboard and nothing else, when a person plays, then every note speaks, and velocity changes it.
- [ ] Given an LFO on any control that sounds smooth on the real instrument, when it plays for a minute, then there is no click and the instrument does not get stuck.
- [ ] Given an instrument with a [cycle](#breath-and-bow-are-cycles), when a note is played softly and then loudly, then the loud one uses up the breath or the bow sooner, and the patch can read the phase of both.
- [ ] Given each technique in its specification, when the player switches to it while playing, then the next note uses it.
- [ ] Given the same patch and the same seed, when it renders twice, then the files are equal bit for bit, for any block size.
- [ ] Its specification names each method, its source, and its year.
- [ ] Brylie has listened to it and agreed.

For the orchestra:

- [ ] The two patches under [For the orchestra](#for-the-orchestra) are in the patch library and stay inside the budget.

## Out of scope

- Sample playback. The [Buffer Reader](buffer-reader.md) does that.
- A copy of one particular instrument, player, or product.
- Words and speech for voices. Vowels come first.
- Rooms and microphones. Reverb and EQ modules do that.
- Plugins. The crates stay free of the app and of devices, so plugins can use them later.
