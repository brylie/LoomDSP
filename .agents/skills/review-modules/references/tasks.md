# The Tasks check: what would a player miss?

The lenses compare modules with each other. This check asks something they cannot: can a person who knows synthesis well do the ordinary things here, find them by the word they know, and like what they hear first? A missing basic surprises that person, and costs trust in everything else.

- **Before a release:** every task.
- **After an overhaul:** the tasks that touch the families it changed.
- **For one module:** the tasks where a player would patch that module, or look for it first.

Run alone, it needs only the ground rules of `SKILL.md` and its sections 2 (the record), 4 (verify), and 5 (sort). It reads and reports; the one other file it changes is this one, for the last answers.

## 1. The tasks

Go through the table below. For each task, write one answer:

| Answer | When |
|---|---|
| **Yes** | One module does it. If only the word fails to find it, it is still Yes: note the word for section 3 |
| **Yes, but** | It takes extra modules or cables, or a step nobody would guess. Say what it costs |
| **No** | Nothing does it |
| **Not checked** | You have no evidence, or it needs a render you did not make |

- **Look for an assignment before you call anything missing.** Many jobs that seem to need a helper module are one drop of an output on a knob.
- **Every answer names a file and a line.** Reading the code is enough for a Yes, if you say that nobody ran it.
- **Try the help page's own recipe.** Follow its cables: does it do what it says for a chord, and on the first note?
- **Check the catalogue and open issues** before you call a gap new.
- Add a task when one is missing. Take it from textbooks and our use cases, never from another product's list (ADR-0018).
- **Write your own answer before you read the last one,** or you will tend to repeat it. Then compare: a task that got worse is a finding.

## 2. The defaults

For each module in scope:

- **What does a player hear when they add it and patch it once?** Silence, no change, or a harsh sound is a candidate. A utility may do nothing until it is set, no default is loud, and anything random is seeded.
- **What does each output give before its first event?** A player hears that value through whatever comes next: a glide, for example, starts from it.
- **For a module that listens to a device, which standard messages does it drop?** Read the `match`, and what falls through it.
- **What do our own patches change by hand?** Count, per parameter, how many patches set it and to what. A value that most of them set may be the better default. Count copies of one voice once, or one author's taste looks like a rule. Module IDs repeat inside a file with sub-patches, so count each level by itself.
- **Which helpers are wired again and again?** Count the small modules in front of each input and after each output. A helper that does the module's own job may belong inside it. One that does a second job stays out.
- **Is a yes or no question hidden in a list, or behind a cable?** If a player asks "can I turn this on?", they should see a switch where it matters.

## 3. The words

- Type each common word in the browser's search. Without a built app, follow `search` in `crates/kudelma-app/src/browser.rs`, ties included. A word that finds nothing, or finds the module below the first screen, is a finding. If a test holds the word list ([module browser](../../../../docs/design/module-browser.md)), start from it and add the words it lacks.
- Search the help pages for "not built", "yet", and "later", and check that each is still true.

## 4. Report

Put these in the audit's report: the table with the four counts, what changed since the last run, and the gaps in three groups: missing where a player looks for it (a workaround elsewhere does not move it out of this group), there but hard to find, and nice to have. Rank each group by how many players would meet it. Give each gap its severity and freeze risk as `SKILL.md` section 5 says, its smallest fix, and whether it needs a spec change. List what to leave out, with the reason, so it is not proposed again.

Then update the last answers below in the same pull request as the report. For a doubtful row, `practitioner-review` can build the patch.

## The table

Last run: 2026-12-25, at `4c49969de`, by reading only.

### Oscillators

| # | Task | Last answer |
|---|---|---|
| 1 | Hard sync | Yes, but |
| 2 | FM with a depth that moves | Yes, but |
| 3 | Pulse width modulation | Yes |
| 4 | Unison and detune | Yes, but |
| 5 | Sub oscillator | Yes, but |
| 6 | Glide between notes | Yes, but |
| 7 | Fine tuning in cents | Yes |

### Filters

| # | Task | Last answer |
|---|---|---|
| 8 | Envelope amount | Yes |
| 9 | Key tracking | Yes, but |
| 10 | Filter that sings in tune | Yes, but |
| 11 | Drive in the filter | Yes |
| 12 | Self-oscillation pitch across the whole range | Not checked |

### Envelopes

| # | Task | Last answer |
|---|---|---|
| 13 | Retrigger or legato | Yes |
| 14 | Looping envelope | Yes |
| 15 | Velocity to level | Yes, but |
| 16 | Stage times moved by a signal | Yes |

### LFOs and modulation

| # | Task | Last answer |
|---|---|---|
| 17 | LFO in time with the music | Yes, but |
| 18 | LFO start phase | Yes, but |
| 19 | LFO fade-in or one shot | Yes, but |
| 20 | Modulation amount set by another signal | Yes, but |

### Clocks and gates

| # | Task | Last answer |
|---|---|---|
| 21 | Swing | Yes, but |
| 22 | Divide a clock | Yes |
| 23 | Multiply an outside clock | Yes, but |
| 24 | Reset everything to beat one | Yes, but |
| 25 | Trigger length | Yes |
| 26 | Chance on a gate | Yes |
| 27 | Ratchets | Yes |
| 28 | Tap tempo | No |

### Sequencing and quantising

| # | Task | Last answer |
|---|---|---|
| 29 | Tie one step to the next | No |
| 30 | Slide on chosen steps | No |
| 31 | Accents | Yes |
| 32 | Chance per step | Yes |
| 33 | Transpose a sequence | Yes |
| 34 | Play backwards or back and forth | No |
| 35 | Quantise to a chosen scale | Yes, but |
| 36 | Sample and hold | Yes |

### Mixing

| # | Task | Last answer |
|---|---|---|
| 37 | Mute, solo and pan | Yes |
| 38 | Effect sends | Yes, but |
| 39 | Level meters | Yes |
| 40 | Master volume | Yes, but |

### Effects

| # | Task | Last answer |
|---|---|---|
| 41 | Echo in note lengths | Yes |
| 42 | Ping-pong echo | Yes |
| 43 | Freeze | No |
| 44 | Ducking | Yes |
| 45 | Dry and wet | Yes |

### Utilities

| # | Task | Last answer |
|---|---|---|
| 46 | Attenuvert and offset | Yes |
| 47 | Logic and a latch | Yes |
| 48 | Gate when a signal passes a level | Yes, but |

### Playing

| # | Task | Last answer |
|---|---|---|
| 49 | Pitch bend | Yes |
| 50 | Aftertouch | Yes |
| 51 | Sustain pedal | Yes, but |
| 52 | Mod wheel | Yes |
| 53 | Voice stealing | Yes |
| 54 | Panic | Yes |
| 55 | Glide only between tied notes | Not checked |
| 56 | Velocity curves | Yes, but |
| 57 | Play a chord on a module just added | Yes, but |
| 58 | Split or transpose the keyboard | Not checked |
