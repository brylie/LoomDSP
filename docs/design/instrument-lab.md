# Instrument Lab Specification

A developer tool to play, see, and measure a sound algorithm on its own, without the Kudelma app.

- **Kind:** living specification.
- **Status:** Implemented, developer tooling. Agreed by Brylie on 2026-12-15, who then asked for playing it like an instrument, and for files an agent can read. Rule 2 (sketches) was added while building, because no algorithm crate held a whole instrument yet.
- **Use case and requirements:** Developer tooling. It supports FR-SDK-02 and FR-SDK-06.
- **Evidence:** [Physical modelling of acoustic instruments](../research/2026-12-15-physical-modelling.md). A [prototype](../research/2026-12-15-physical-modelling-lab/README.md) came first.
- **Related:** [DSP algorithms](dsp-algorithms.md), [module test harness](module-test-harness.md) (tests a finished module), [audio QA](audio-qa.md) (measures what the app plays).

- **Code:** `crates/kudelma-lab`, and the measurements in `crates/kudelma-analysis/src/tone.rs`. Commands: [commands](../dev/commands.md#the-instrument-lab).

## Goal

"I want to work on just the output of the algorithms. Let me set one in motion, and see and hear it at the same time, without starting the whole app."

Getting an instrument to sound right takes many small changes. Each should take seconds to hear, and a change that breaks the tuning should show at once.

An instrument must also be good to play, and only playing it shows that. And a coding agent works on these algorithms too. It cannot listen or watch a moving picture, so it needs the whole sound at once, as a still picture and as numbers.

## Behaviour

The lab has two parts that run the same algorithm code.

### The live page

One command builds the page and opens it in a browser. When the source changes, it builds again, and the page loads the new sound.

| Part | What it does |
|---|---|
| Instrument | A select list of the algorithms in the lab. It says which are sketches (rule 2). |
| Controls | One control for each of the instrument's settings, with its name, value, and unit. |
| Piano | Six octaves along the bottom of the window, always in view. The mouse, the computer keyboard, and a MIDI keyboard all play it, and each key that sounds is lit ([Playing](#playing)). |
| LFO | Moves one control, with a rate and a depth. |
| Spectrogram | Scrolls as the sound plays, with a logarithmic frequency axis. It stops when the sound has died away, so the last note stays on screen. |
| Envelopes | The level of the whole sound and of each of the first harmonics over time, so a harmonic that dies sooner than the rest can be seen. |
| Numbers | The measured pitch, its distance from the note in cents, the level, and a table with each harmonic's level and decay. |
| Compare | Opens a recording from the computer, plays it at the same loudness, and shows it in the same views, beside the algorithm. |
| Save what you played | Everything since the last silence, up to a minute, as a picture, a table, numbers, or a WAV file ([What an agent reads](#what-an-agent-reads)). |
| Scene | Saves and loads the settings as a scene file. |

When the source does not build, the page says so, shows the compiler's message, and keeps playing the last sound.

### Playing

| Played with | How |
|---|---|
| Mouse or touch | A press plays a key, harder nearer its front end. Sliding plays each key on the way. |
| Computer keyboard | The keys A to K play an octave, with the black keys on the row above. Z and X move the octave, and Space lets go. A slider sets their velocity. |
| Tab and arrows | The piano is one stop for the Tab key. The arrow keys move inside it, up and down by an octave. Enter or Space plays. |
| MIDI keyboard | Notes with velocity, the pitch wheel (2 semitones each way), the sustain pedal, and all notes off. The modulation wheel, a breath controller, and key pressure move one control, which a select list names. |

- Up to 8 notes sound at once. One more takes the oldest.
- **One note at a time** plays as one string or one breath does: a key pressed while another is down moves the pitch with no new attack, and letting go of it goes back. A struck instrument strikes each time.
- **Hold notes** keeps each note after its key is up.
- A struck instrument hits with the velocity. A blown or bowed one plays softer, down to a quarter of its level. *Why:* its loudness belongs to its breath or bow, and how velocity should move those is for each instrument's own specification.
- With a chord, the numbers are those of the last note.

### What an agent reads

The command writes four files for each scene or recording, and the page saves the same ones for what was played:

| File | What it holds |
|---|---|
| `.png` | One still picture of the whole sound: the spectrogram over the level of the sound and of each of 8 harmonics. Every picture has the same size and the same scales for pitch and level, so two can be compared. |
| `.csv` | A line every 50 ms: the pitch, the level, the brightness (the mean frequency), and the level of each harmonic. Text in columns is the shortest form a language model reads well. |
| `.json` | Everything, for a script: the summary, the strongest partials, each harmonic's highest level and decay, and the same lines as the table. |
| `.wav` | The sound itself, for other tools. |

It also prints a summary of about ten lines, which is enough for most questions. `--from`, `--to`, and `--step` look closer at one part, such as an attack. `sweep` moves one control over its range, and prints the pitch, level, brightness, and onset at each value, so a setting where an instrument stops speaking or jumps to another note shows as a line.

### The command

`kudelma-lab` renders scenes, measures them and recordings, and serves the page.

A **scene** is a small text file: one or more instruments, each with its settings, an LFO, a random source, and its notes. Notes that overlap play on separate voices. Each instrument has up to 16. Each line is a name, `=`, and a value, and a line that starts with `#` is a comment:

```text
instrument = viola
seconds = 4
speed = 0.2
lfo = weight 0.5 0.1
note = 0.0 3.5 196
```

An `lfo` is a control, a rate in hertz, and a depth as a share of the control's range. A `random` has the same three values, and moves its control to a new random place that many times a second, the same places every time. A `note` is a start, a length, a pitch, and a velocity: two times in seconds, a frequency from 30 to 5000 Hz, and how hard it is played from 0 to 1. The velocity is 1 when it is left out. A `level` in decibels turns one instrument up or down. Each further line that names an instrument starts the part of another one, so a scene can hold a whole group. The page shows the controls of the first. A setting that is left out has its default. A name or value the lab does not know is an error that names the line.

The report measures each instrument, and `measure` and `render` measure one sound:

| Measurement | Why |
|---|---|
| Pitch error over the range, hard and soft | A model can sound fine at one note and be out of tune at others. |
| Onset time | An attack that speaks too late feels wrong to play. |
| Level, and how many samples reached the limit | A model can build up when its controls move. |
| Loudness of each note, hard and soft | Some notes of an instrument can be much weaker than others. |
| The same notes at 44.1 and 96 kHz | A filter set for one rate changes the sound at another. |
| Random controls | The output stays finite and bounded. |
| Harmonic envelopes | The level and decay of each harmonic, for a scene or a recording. |
| Partials | The strongest steady parts of the sound and their pitches. A bell's or a drum's do not line up as harmonics. |
| Cost of 1, 4, 16, and 64 copies, and memory for each | An ensemble runs many at once. |

It can save a report, compare a run with a saved one, and say what changed. `render` and `sweep` take a `--rate` from 44,100 to 192,000. *Why not lower:* a period of the highest notes has too few samples to play them in tune.

`fit`, `map`, and `drive` are one fixed listening study, described in the [acoustic review guide](../dev/acoustic-review.md). `fit` plays the violin and the marimba at 13 pairs of settings against recordings that the developer has fetched, nine of the fifteen listed, picks one pair on two notes, and reports it on the notes it never saw. `map` shows every sound of a finished `fit` as a point to hear. `drive` plays one violin note through three body settings. Each writes a private listening page with audio into a new folder outside any Git checkout, and none writes a setting into an instrument. The recordings stay in one folder outside every checkout, named once in `KUDELMA_REFERENCES`, so every branch reads the same files. `references` lists which of them that folder holds, by hash, and where a missing one comes from ([the shared folder](../dev/acoustic-review.md#the-shared-folder-of-recordings)). No lab command fetches a file. The listening tour also uses a separate curated set of VCSL recordings when they are present. Room, microphone and processing are not established for each VCSL take.

An instrument has as many controls as it needs, at least one, and is measured at notes over its own normal range. A bell or a drum repeats at no pitch, so its tuning is that of the one partial that carries its pitch. A drum struck hard starts sharp and comes down, so each drum says when its pitch has settled, and it is read there.

**How the numbers are judged.** The [limits](physical-instruments.md#limits) leave three things to be put in numbers. The lab reads them so:

| Words | Measured as | Passes when |
|---|---|---|
| Even loudness | The K-weighted level of the loudest fifth of a second of each note at full velocity, over the normal range | The loudest and the softest note are within 6 dB |
| Nearly the same sound at another rate | The level in each octave from 62.5 Hz to 8 kHz over the whole note, against 48 kHz. An octave more than 30 dB below the loudest does not count. | No octave differs by more than 1.5 dB, or 3 dB for an instrument made of random hits |
| Room for other notes | The highest sample of one note at full velocity | At most 0.5 |

*Why 3 dB for random hits:* another rate draws other random numbers, so two runs at one rate differ by a decibel or two as well.

### Attack and ring in the offline review

Two strokes can have the same brightness when one holds a few high tones
and the other spreads its energy across many. In a level-matched case the
[offline review](../dev/acoustic-review.md) shows how the energy in each
frequency band changes after the sound starts. It also shows the frequency
of the strongest peak and how far it stands above the middle of the band.

The level in each band is relative to the whole sound over the first
80 ms of that track, before playback gain. Two percentages answer
different questions. The share of the whole sound in the same window
shows whether a band fades faster than the rest of the note. The share
of frequency bins that would carry the same energy if equally strong
shows whether the energy is concentrated in a few tones.

The review uses two time scales.

- Fixed windows from the onset show when the high end comes in and how
  long it lasts. The first windows are short enough to follow the blow.
  Later ones are long enough to show separate tones. Each band also has
  its own time to peak and to fall by 10 and 20 dB.
- The review estimates where the attack settles into the body and where
  the last sustained fall leaves a quiet tail. It compares band levels in
  these parts even when they come at different times in each track. It
  keeps the actual times beside them. A held note can have no tail and a
  click can have no steady body.

A reading stays blank when there is too little sound, time or frequency
resolution to support it. A quiet end can include the room. These are
measurements of the recording or model, with no score or claim that the
separate sources can be recovered.

For a case with a named pitch, a second set of bands follows multiples
of that pitch. It keeps the fundamental and the second multiple separate,
then groups the third and fourth together, the fifth to eighth and so on.
Each group includes all the sound in its range. A resonance there need
not be a harmonic. The same fixed bands locate the attack, body and tail
with or without a named pitch.

The page lets the listener hear the start, body and tail separately when
all the tracks reach that part. A case with its own listening cues keeps
them. The tables are available as text, in `report.json` and in `bands.csv`.
Unmatched performances keep their timing and their existing plots.

### Compare the motion of two levels

In a matched case the offline review compares two tracks every 5 ms
from their own onsets. Both keep their original clock. A short RMS
reading follows the start. A smoother reading spans 60 ms so a slow
string's individual cycles make less of a ripple. The time marks the
centre of a complete smooth window. A gap at either end stays blank.

The page shows both levels and the first minus the second. A positive
difference means the first is louder. The raw levels are in dBFS.
For the shape alone, each smooth curve is relative to its own peak.
A quiet end more than 48 dB down has no reliable difference. It stays
visible on the original curve. The table gives the time of each peak,
the last falls through the same levels below it and their time differences.
A track must stay below a level for at least 50 ms at the end for the
fall to count. The end of a file alone is no evidence of a fall.

On the shared stretch the review separates a slow bend in each curve
from changes that repeat. It does this for the difference too. It gives
the level range, the rate in Hz, peak depth in dB, cycles observed and
the share of variation explained by a wave. Readings cover the whole
stretch and its earlier and later parts. Two more stretches separate
the movement near the peak from the fade. Near peak is the longest
continuous time when both sounds stay within 10 dB of their own peak.
The fade starts after both last falls through that level. It ends at
the first gap. The review omits a stretch without three readings.

A short or steady stretch can have no rate. A rate is a clue. Even two
similar swells a little apart can give a large difference. The review
keeps the two original readings beside it. It makes no change to the
recording, playback or instrument.

The plots can be read one step at a time from the keyboard. The same
measurements are in `report.json`. The time series is in `curves.csv`.

### Follow the difference in each frequency band

The matched review keeps the level of each band at each complete
moving window, from onset to the end of the track. The width and step
are the same as for the peak and fade of that band. Time is the centre
of the window. Narrow low bands take longer to measure than high bands.
A wide window before a short attack can miss the attack.

The first track minus the second gives the signed difference in dB.
A positive difference means that the first track has more power in this
band at that time. The review shows three comparisons.

- Original levels include the recording gain.
- Shape measures each band from the smooth peak of the whole track.
  A weak upper band stays weak even if it is the loudest point of that band.
- Colour compares the share of the sound in the band at that instant.
  A change in level across all bands leaves this comparison unchanged.

A band beyond the original sample rate's Nyquist frequency is absent.
A reading more than 80 dB below the smooth peak of its track is absent
too. The review leaves the difference blank unless both readings exist.
It distinguishes a missing first reading from a missing second reading.
A silent, missing or cut-off note never acquires an invented tail.

The plot shows the fixed bands together and, where a note is given, the
groups of multiples. The reader can follow a single row with the keyboard
and read the two measurements and the difference. The tracks keep their
own lengths. The review exports the readings in `band-curves.csv` with
the start, centre and end time of each window. It keeps the original
summary tables and hides the comparisons in a blind listen.

### Compare with several real instruments

One recording is one player, one instrument and one room. A voice can
differ from it and still sound like the instrument. So the review can
hold a voice beside several real instruments of its kind. A case takes up
to six tracks, for instance the voice, the recording it aims at and
others of the same kind.

Four readings are worth following, in this order:

| Reading | What it can show |
|---|---|
| Peak above median | One tone stands clear of the rest of its band |
| Spread in band | The band holds a few tones, or many |
| Fall by 10 and 20 dB | A band rings longer or shorter than in the recordings |
| Band levels in the first 35 ms | A band of the blow is weak, strong or missing beside the whole sound of that track over its first 80 ms. It says nothing about how loud the track is. |

Read the level of a band beside its peak above the median. A quiet, clean
band in a dry voice stands clear more easily than the same band in a
recording with a room. After the attack, a band that is louder or falls
more slowly in the recording may be the room.

Say how many instruments a range rests on. Several takes of one
instrument count as one. Fewer than three instruments give no range.

The review gives no score, no verdict, no pass mark and no count of
differences. *Why:* in [our tests](../research/2026-12-22-can-a-scorecard-judge-a-voice.md)
one real drum differed from the others of its kind in more readings than
the bass drum versions that were turned down by ear, and accepted voices
kept large differences. The readings show where to look. The ear decides.

These four readings do not show whether a held note moves or stands
still. For that, read how the level and the second to sixth harmonics
move, the waver, and the [level curves](#compare-the-motion-of-two-levels).
None of the readings shows whether a voice sounds alive. Our tests also
missed the faults heard in two shakers.

### Check the note in a recording

A label names a key. The recording can be sharp, flat or on a different
note. For an isolated bowed or plucked string, the review estimates the
note of the recording and each voice it plays for listening. The pitch
search has no key as input. The spacing of the harmonics and the time
between repeats must agree in several parts of the sound. If the time
check counts two cycles as one, it repeats the search at twice the
sample rate. A lone peak, a short noise or two different notes do not
give a reliable pitch.

The tour keeps the comparison on the named key and its original measures.
It lists the two pitch readings, how often they agree and the distance
from the key in `pitch.csv`. A number without enough support stays blank.
The tour leaves drums, shakes and the unevenly spaced tones of struck bars
and bells out of this check.

When both readings are reliable and near the named key, the tour also
plays the string at the pitch of the recording. It sends a pitch bend to
the model and measures the result. Only a performance within five cents
of the measured note enters that listening comparison. The table keeps
misses too. The review never changes the recording or the tuning of the
instrument in a player's patch.

## Rules

1. **The lab runs the real algorithm crates,** never a copy. *Why:* a sound tuned in the lab must be the sound in the app.
2. **An instrument that no algorithm crate holds yet is a sketch.** Its code lives in the lab, the page and the report mark it as a sketch, and it names its method, source, and year like any algorithm ([ADR-0087](../adr/0087-build-from-published-methods-free-of-known-patents.md)). When the instrument gets its specification and its place in an algorithm crate, the sketch is deleted and the lab runs the real one. *Why:* a new instrument must be tried before it can be specified, and nobody should take a sketch for a finished algorithm.
3. **It starts no app, graph, or engine.** *Why:* that is the point of it. How an algorithm behaves as a module is the module test harness's job.
4. **The measurements live in `kudelma-analysis`,** and the lab calls them. *Why:* tests, the command, and the page then agree, and other work can use them.
5. **The lab is its own crate, and no shipped crate depends on it.** *Why:* tooling must not reach users or the engine.
6. **Quiet to start.** The page opens silent, at a low volume, with a limiter before the speakers. *Why:* an algorithm under work can jump to full level. The lab also holds every sample within 1.0, and counts the ones it held.
7. **A recording stays on the developer's computer.** The page uploads nothing. Audio goes into the repository only if its licence allows that, with its credit beside it. *Why:* respect for the people who made it.
8. **A recording is for measuring.** Use our own recordings, or ones whose terms allow the use. A setting drawn from one names the recording and its licence. No recorded audio goes into an instrument. *Why:* the instruments are calculated, and where their numbers come from must be clear.
9. **Every view can be reached from the keyboard, and its numbers read as text.** *Why:* the [accessibility rules](canvas-accessibility.md) hold for tools too, and agents read numbers better than pictures.

## Acceptance criteria

- [x] Given the same note at two gains, the raw difference shows the gain and the shape difference stays zero.
- [x] Given a note that swells at a known rate and a steady note, the review finds the rate in the first note and in the difference. It gives no rate for the steady note.
- [x] Given one note at two gains, the signed band level changes by the gain in dB. The shape and colour agree.
- [x] Given an overtone that starts above the other track and ends below it, the difference changes sign while the fundamental stays steady.
- [x] Given a cut-off recording, the other curve continues alone. There is no invented fall or difference after the cut.
- [x] A steady held sound and a repeating fade give a wave in the fade alone. A file cut during the held sound gives no fade.

- [x] Given a change to an algorithm, when the source is saved, then the page plays the new sound with no manual step, within 5 seconds of a small change.
- [x] Given a scene, when the page and the command play it at one sample rate, then no sample differs by more than 0.001 in the first second.
- [x] Given a test tone of known pitch, harmonics, and decay, when it is measured, then the pitch is within half a cent, each harmonic within 0.1 dB, and each decay within 2 percent.
- [x] Given a recording and an algorithm, when both are open, then their spectrograms and harmonic envelopes show on the same scales.
- [x] Given random controls for 20 s, when the command runs, then it reports any value that is not finite and any sample at the limit.
- [x] Given 64 copies, when the command runs, then it reports their share of real time and their memory.
- [x] Given a keyboard alone, when a person uses the page, then they can play a note, change each control, and read each measurement.

- [x] Given a MIDI keyboard, when keys are played, then chords sound, each note follows its velocity, and the pitch wheel, the pedal, and the modulation wheel act at once.
- [x] Given a scene or a recording, when the command measures it, then it writes a picture of the whole sound, a table, and a JSON file, and the page saves the same files for what was played.
- [x] An isolated tone and a band of noise at the same level show different peak heights. Changing playback level leaves the numbers alone. An incomplete window gives no measurement.
- [x] A delayed high tone over a lower note has its own time to peak. Known decays, short strokes, held notes and repeated attacks give the expected readings or gaps.
- [x] With a known pitch, the first two multiples keep their own levels when the pitch changes. Adding the pitch leaves the fixed readings and the times of the parts alone.
- [x] A string with a missing fundamental still gives the right note. A doubtful reading gives no pitch match. A note played to match a recording keeps the original comparison intact.

Checked by hand on 2026-12-15, in a browser: the rebuild (1.7 s), the same samples from page and command (3e-6 at most, over all nine instruments), the recording beside the instrument, the keyboard alone, and MIDI messages made by a script. A real MIDI keyboard is still to be tried. Tests check the rest.

## Out of scope

- Plotting modules, patches, or cables.
- Fitting settings to a recording automatically, and writing them into an instrument. It may come later, on the same measurements. `fit` only tries a fixed list of settings and reports how each compares.
- A public page for players. The lab suggests one could follow.
