# Compare acoustic instruments offline

These are developer listening tests. They exercise the existing engine and
lab from outside the application. No settings go back into the instruments.
The original [listening review](../research/2026-12-19-acoustic-instrument-listening-review.md)
describes one historical revision. Measure each new build on its own.

[Explore the sound map](#explore-the-sound-map) to hear every tested setting.

## What to check

- A dry tour plays the same gestures across voices. Keep the controller,
  turn and ringing checks separate from the music. Compare a previous
  tour at identical gain and verify its unscaled renders before reuse.
- Compare local recordings with a model by ear and by time and frequency.
  The original timing and levels remain available. A gain change for
  listening never changes the numbers. Weak or short sounds can leave
  pitch-dependent measurements unavailable.
- A bounded search tests one setting across pitches. Choose on development
  notes before scoring reserved notes. Keep the best per-note result
  separate. Do not copy fitted values into a release.
- An E5 probe compares one bow stroke through three body settings.
  Require an exact stock match first.

Keep all inputs and outputs on the developer's machine. Start with a new
private folder outside version control for each command. A report contains
audio even when it looks like an ordinary HTML file. Never publish or
commit it. Review [recording permissions](../research/2026-12-19-acoustic-reference-plan.md#choosing-a-source)
first. The optional download script below fetches recordings only when asked.

## Start with two sounds

Follow [Build and test](../../CONTRIBUTING.md#build-and-test) first, and
run from the root of the checkout. The review is Rust code with no other
tools: the measurements and the page are in
[kudelma-analysis](../../crates/kudelma-analysis/src/review.rs), `kudelma review`
plays the engine, and `kudelma-lab` runs the study of one instrument alone.
The two functions give the commands short names for the rest of this guide.
The first run builds both in release mode.

```sh
scratch=$(mktemp -d)
review() {
    cargo run --release -q -p kudelma-cli -- review "$@"
}
lab() {
    cargo run --release -q -p kudelma-lab -- "$@"
}
review demo -o "$scratch/demo"
review compare "$scratch/demo/E5-Steady.wav" "$scratch/demo/E5-Moving.wav" --hz 659.255 -o "$scratch/pair"
```

Open the printed `listen.html` in a browser. Start quietly. Play the versions
in order, or choose any two and shuffle A/B. Write down what changed before
you reveal the labels. Compare E5 with G5 in the demo. Check whether the
overtones move even when the pitch stays the same. The shuffle hides the
labels and plots. Duration and the sound itself may still give clues.

Both commands work offline, and neither reads a recording or plays an
instrument.

For your own files replace the two paths and give the expected pitch
in Hz for an exposed pitched note. Omit `--hz` for percussion or mixtures.
Use two to six mono or stereo WAVs per case (8 to 192 kHz, 10 ms to 60 s,
at most 128 MiB each), with samples as 8, 16, 24 or 32-bit whole numbers
or 32-bit floats. For several cases save a JSON list beside the WAVs
and use `review compare --set "$scratch/demo/set.json" -o "$scratch/set"`.
The tracks of a case keep the order of the file. The example uses files
from the demo.

```json
[
  {"title":"First stroke","hz":659.255,"tracks":{"A":"E5-Steady.wav","B":"E5-Moving.wav"}},
  {"title":"Next pitch","hz":783.991,"tracks":{"A":"G5-Steady.wav","B":"G5-Moving.wav"}}
]
```

## Follow a frequency band through a note

Open **Attack, body and tail by frequency band** in a matched comparison.
Play the start, middle or late part, then choose a band. The cue buttons
use the same times on every track. They appear only when all tracks reach
the end of the interval. A case with its own cues keeps them. A browser
can play a little past a cue. All the measurements use exact frame counts
before playback gain, in Rust, on the left channel.

Try 1250 to 2500 Hz on a drum. Look at 35 to 85 ms after the strike.
Choose **Level** to follow the rise and fall of a band. Choose
**Share of this window** to compare its share of the sound when the
two attacks differ in strength. A quiet tail can have a large share in
one band. Check its level as well.

Choose **Spread in band** to see how widely the energy is shared
among frequencies. A small value can mean a few strong ringing tones.
Compare the same window and band on each track. Choose
**Peak above median** to see whether a single tone stands out. Two strikes
can be equally bright while one has a few clear tones in that band and
the other has a broad hiss. Change to **Strongest frequency** to follow a
peak across windows. The strongest bin can belong to a different tone
each time. The display does not track the identity of a partial.

For a pitched comparison, the last entries follow the note. For example,
the band marked **3–4 × note** on a 200 Hz string runs from 500 to 900 Hz.
This keeps the third and fourth multiples together when the note changes.
The boundaries lie halfway between consecutive multiples. The review
groups 1, 2, 3 to 4, 5 to 8, and so on up to 128. It uses only complete
groups below 20 kHz. These levels include every sound in the band.
For instance a bell can ring between multiples.

The gap is the ratio of the highest to the median power across frequency
bins **in one window**, in dB. It tops out at 140 dB. A longer window
separates more tones. Compare the gap between tracks at the same time.
The positions on the page are equally spaced so the short first windows
are easy to read. The window edges are 0, 12, 35, 85, 150, 310, 550,
1000, 1800 and 3000 ms from onset.

### What the numbers mean

- Each band level is in dB relative to the mean power of the first 80 ms
  of the whole sound. This gives every window of a track the same zero.
  A silent or incomplete reference gives no table for that track. A slow
  attack can give positive levels later.
- The window share is the percentage of that window's power in the band.
  The denominator includes the full spectrum, even outside the bands.
  A pitch group can overlap a fixed band. Do not add the two.
- The spread is an effective number of bins as a percentage of all the
  bins in that band. Divide the power in each bin by the band power.
  Square those fractions, sum them and take the reciprocal. This is
  [Hill's number of order two, 1973](https://ricottalab.com/wp-content/uploads/2015/10/hill-1973.pdf),
  applied here to power. Four equal bins out of a hundred give 4%.
  A narrow peak can cover several bins. This does not count the physical
  modes of the instrument. Spread needs the same resolution as a peak.
- Each complete interval uses a symmetric Hann window and a 65,536 point
  Fourier transform. The sum of one side of the power spectrum is doubled
  and divided by the transform length and the sum of the squared weights.
  The bands are octaves down from 20 kHz to 78.125 Hz, then 20 to 78.125 Hz.
  A band must fit below half the original sample rate and reach −80 dB.
  It needs 1.5 times the reciprocal of the window duration in Hz for level
  and eight times for a peak. Zero padding cannot improve that resolution.
  See [Harris, 1978](https://www.scp.byu.edu/docs/pdf/Harris1978windows.pdf).
- The first three seconds also pass through moving Hann windows, stepped
  by a quarter of their width. They last 80 ms below 156.25 Hz, 20 ms up
  to 625 Hz and 10 ms above. The peak time is the centre of the loudest
  window. The two falls count from there to the first drop by 10 or 20 dB
  that stays within 3 dB of that target or lower for at least 50 ms.
  An incomplete fall stays blank. This gives high tones their own times,
  a distinction made by [Grey, 1977](https://sites.music.columbia.edu/cmc/courses/g6610/fall2019/week3/Grey_1977_Multidimensional_perceptual_scaling_of_musical_timbres.pdf).
- For groups of multiples the timing window follows the width of the
  band. At least 400 Hz gets 10 ms, 150 to under 400 Hz gets 20 ms, and
  narrower bands get 80 ms. Only fixed bands locate the parts of a note.
- A second table follows each note's own timing. In 20 ms windows, look
  for the first rise to 90% of the highest amplitude in the first 300 ms.
  The body starts when the sound then stays within 18 dB of that peak
  for 30 ms and at most 18% of the power changes bands in each 10 ms.
  For this test pool the bands below 312.5 Hz. The search ends at 500 ms.
  The tail starts 18 dB below the strongest window, after the last return
  to within 12 dB. The level must be within 60 dB of the peak then and
  20 ms later, with at least 100 ms left to check for another stroke.
  The body and tail readings cover their first 250 ms at most.
  These timing choices and thresholds are our own for this review (2026).

Use the fixed windows to check the timing estimates. A long bow, a second
hit, a room or a recording cut short can all change them. They cannot say
how much of a tail came from the room. Keep dry and room trials separate.
The estimates place no limits on a voice. `report.json` holds the windows
under each matched track's `envelope`. `bands.csv` has one row per window
and band, with empty cells for missing readings. The band timing columns
repeat for each window of that band. For a group of multiples, the final
columns give the note in Hz and the first and last multiple. Keep both
files with the private run.

### Compare with several real instruments

Put the voice, the recording it aims at and up to four other real
instruments of the same kind in one case of a `--set` file. Read the peak
above the median, the spread, the falls and the first 35 ms, in that order.
For a held note read its [motion and waver](#read-the-plots-and-check-a-run) as well.
The [specification](../design/instrument-lab.md#compare-with-several-real-instruments)
says how to read them and what they cannot show. The review gives no score.
[Two tests of a scorecard](../research/2026-12-22-can-a-scorecard-judge-a-voice.md)
failed, and the snapshot says why.

## Play a build

Allow several hundred MB per tour. A tour takes about a minute once
the command is built.

```sh
review tour -o "$scratch/before"
lab drive -o "$scratch/stroke"
```

Run the next command in the root of another revision that has `kudelma
review`, in the same shell. Keep the earlier directory intact.

```sh
review tour --against "$scratch/before" -o "$scratch/after"
```

The [tour](../../crates/kudelma-cli/src/review/tour.rs) renders the 36 choices in
the review and the current library patches that name acoustic modules.
Choose **Dry** or **Library** to hear Current and Previous at linked gain.
Each matching prior WAV is checked against its hash in `tour.json`.
Compare the recorded patch and events if the inputs changed. A change to
library music may obscure a model improvement. Other sets are fresh
diagnostics of the current build. On a revision without `kudelma review`, use
`compare` with separately rendered WAVs. The tour reads the library from
`patch-library/patches`, and the patches with an instrument that is held back
from `examples/held`; give `--library DIR` to read another folder.
It reads the recordings of [the shared folder](#the-shared-folder-of-recordings)
when `KUDELMA_REFERENCES` or `--references DIR` names it, and runs the same
without one.

| Set | What to listen for | Where to check |
|---|---|---|
| First listen | Six defaults, six sections and six short pairs. Jump to Viola at 19.2 s, default then trial. Try Endless on Six bowed strings and a quieter shaker on Shaken groove. | Reels use per-voice peaks or per-version phrase RMS. Pair trials can change several controls. The two library edits run on temporary copies. Check for skipped edits in the header. |
| Dry and Second stroke | Soft, loud, repeated, up a fifth, back home. The second gate runs from 700 to 890 ms. Compare with Endless. | `second_minimum` is the quietest complete 10 ms in 760 to 890 ms. Check `turn_frames` separately. A dip can begin before a turn. |
| Performance | A long viola bow, CC1 against a flat stroke, or two overlapping keys in Legato and Retrigger modes | Loop each turn. Inspect the 200 ms around it for the minimum and largest adjacent sample step. CC1 moves speed, weight and position together. |
| Ringing | Repeat the same bar, then test jumps of 7 and 12 semitones with Let ring On. | Compare one voice with the sum of two independent strikes. Compare the first alone against the pair minus the second alone at 720 to 920 ms. Retrigger state can change the second attack too. |
| Dynamics | One note of each of the 36 choices at velocities 20, 40, 60, 80, 100 and 127, a second apart. Does a harder hand change the colour, or only the volume? | `dynamics.csv` has one row for each note: its peak, the level, brightness and noise share of its first 300 ms from the onset, and the brightness of its first 30 ms, where a harder blow shows first. Each note is measured on a render of its own, from rest. `in_sequence_change_db` is how much louder the same 300 ms are inside the take, where the note follows the softer ones: more than 3 dB from 0 either way, the voice carries something from one note to the next, and the case says so. The header of each case gives the change from the softest to the hardest. A level that does not rise, or a brightness that falls, is worth a look. |
| Controls | **Jump**: one note at five settings of a control, in equal steps of its travel. Is the change spread over the travel, or all in one step? **Moved**: a violin note held while the wheel takes one control over its whole range, against the same note at rest. **Only at the start of a note**: any bowed voice whose held note does not follow the wheel. | `controls.csv` has one row for each setting of each continuous control that the module shows for each choice, and `control-changes.csv` one row for each control. `most_apart_db` is the largest difference of any setting from the lowest, against the sound itself: below −60 the control changes nothing on one note, and the flag is `no change`. A control that the module hides for an instrument, such as the snares of a tom, is not tested, so a `no change` is a control that is shown and does nothing. The flag is `jump` when the level changes by 3 dB or the brightness by a quarter octave, and one step holds three quarters of all the change. The `moved_` columns are the bowed voices' held note against the same note with the wheel at rest: the difference, the change of level and brightness at the end of the move, and the largest sample step while it moves against the largest of the note at rest, in decibels (empty when either has no step). The page's header counts the controls that change nothing. |
| Against a recording | A recording of the shared folder, then its voice at velocities 40, 80 and 127, matched in level. Bars and plucks get a short gate. Other voices get a gate based on the recording duration. | `references.csv` has the rise time, and the brightness and noise share of the attack and the body, of the recording and of the voice at all six velocities. Only measures that do not depend on level, and that are read before the shortest note ends, are there: a recording's level is not calibrated to ours. A recording is one player and one instrument, so it places one point. The Iowa recordings are fortissimo. VCSL adds selected single takes and named articulations. Their effort, room and microphone are not matched to the model. The note under each case says whether the recording lies inside the voice's own range. |
| At the recorded pitch | The same recording against a [string played at its measured pitch](#compare-at-the-recorded-pitch). | `pitch.csv` keeps the measured pitches, the bend and the remaining difference in cents. |
| Library | Start with a whole phrase of Pocket orchestra. Listen again after the dry choices. | Separate enjoyment of the arrangement from instrument identity. Check the mix in stereo. |

The tour's `render` function plays timed MIDI through the real engine
at 48 kHz in blocks of up to 256 frames and records the left output.
Four event fields are time in ms, key, velocity and length in ms. Three
fields are time in ms, controller and value. Drums and shakers omit pitch.
Dry tests use normal output safety except for turn telemetry and the bar
subtraction tests, and the control tests, which compare the engine's own
numbers. Safety Off still has the engine's final clip. The
library uses the stereo render of `kudelma render`. Inspect the unscaled `audio/` files
and `tour.json` for the event history. Browser cue boundaries are approximate.

## Compare at the recorded pitch

A recording labelled C3 need not be at the frequency a keyboard plays for
C3. A change of pitch can sound like a change of tone. For an isolated
bowed string or pluck, try **At the recorded pitch** first. Then listen to
**Against a recording** to hear how far the normal key is from the take.
The recording is the same in both. The second performance of the model
uses the pitch wheel. No bend is needed within one cent.

The review estimates the note of each sound separately. It only uses
the catalogue key after that. `pitch.csv` has the evidence for the
recording, the normal key at each of the three listening velocities and
every extra render. Look at these columns together.

- `windows` counts slices of the note. `agreed` counts those where the
  spacing of the harmonics and the repeating wave give the same answer
  to within 12 cents. `spacing_hz` and `period_hz` are the medians on
  those slices. `spread_cents` covers the middle 80% of the spacings.
- `pitch_hz` is the median spacing when at least three slices agree,
  at least half the slices agree, and the spread is under 60 cents.
  Otherwise it stays blank. Check the note by hand. A missing first
  harmonic is fine if the others give the spacing. A single sine is
  insufficient for both checks.
- `from_key_cents` and `from_recording_cents` are positive when sharp.
  If either pitch is a semitone or more from the key, check the take
  and octave. The review does not try to repair a wrong label.
- `bend` is the signed MIDI wheel value, with 8,192 steps for two
  semitones. It accounts for any drift of the original voice as well
  as the tuning of the player. `matched` marks the sounds used in the
  second comparison. A voice that misses the measured note by more
  than five cents stays out. The original measurements in
  `references.csv` always use the normal key.

The review does not infer a string pitch for bars, bells, drums or
shakes. On a bar, check which mode carries the note. A loud high mode
can be far from a whole multiple of it.

### How the pitch is found

On a copy, cut rumble below 29 Hz and trim both ends at 28 dB below
the strongest 5 ms, using the same rule as the [onset](#follow-a-frequency-band-through-a-note).
Use up to seven 250 ms windows through the sound, at least a third of a
window apart. Search 28 to 1,800 Hz in two ways.

1. Find up to 32 strong peaks below 12 kHz through a Hann window.
   Each of the loudest twelve could be any of the first 24 harmonics.
   For each candidate spacing, count how closely the peaks fit whole
   multiples. Let each multiple vote once. Give the loudest, closest
   peaks the most weight. Refine the spacing from the peaks it explains.
   Require at least two multiples and reject a close rival at an octave,
   a fifth or three times the pitch. The idea of fitting partials to
   multiples follows [Maher and Beauchamp (1994)](https://cmp.ischool.illinois.edu/beaucham/papers/JASA.04.94.pdf).
   The weights and thresholds are our own choices for the review.
2. In the middle 100 ms, find the period by the lab's normalised
   autocorrelation (Rabiner, 1977). This search keeps the full 48 kHz
   sample rate. At 880 Hz a cycle lasts about 54.55 samples. The nearest
   whole sample fits two cycles much better than it fits one. If the time
   reading is an octave below the spacing to within 12 cents, insert a
   point halfway between each pair by cubic interpolation (Catmull and
   Rom, 1974). Search the whole range again at 96 kHz. The two readings
   still have to agree.

These are checks on isolated notes. They cannot separate a chord,
prove which string the player used, or recover the player's gesture.

## Inspect one bow stroke

`lab drive` plays one violin E5 with the body filter mixed in at 0%, at the
stock 80%, and at 100%. Body 0% still has a cut filter. The
[probe](../../crates/kudelma-lab/src/study/drive.rs) plays the bowed string
directly, with the lab's seed and a gate from frame 4800 to 58800. It stops
if its stock stroke is not the lab's own render of the note, sample for
sample. Review the gesture and the defaults if it stops.

Only the audition and its plots use a second-order 65 Hz high-pass on all
three. `drive.csv` gives unfiltered level after mean removal, mean, the
3.6 to 12 kHz share of 80 Hz to 12 kHz and H2, H3 and H6 relative to H1.
Peaks use ±25 Hz around nominal multiples. Check weak tails by ear. Attack
and body use 0 to 80 and 180 to 550 ms from frame 5040, 5 ms after key-down.
Compare the stock stroke separately with an 800 ms lean on speed, weight
and place. Neither needs recordings.

The signal before the body filters is not in this comparison. It is inside
the algorithm, and the lab reads only what an instrument's public settings
give.

## Test one setting across pitches

This optional study needs the fifteen original AIFF files listed in the
[Iowa manifest](../../crates/kudelma-analysis/src/review/iowa.json). Check the
[collection terms](https://theremin.music.uiowa.edu/mis.html), credits and
instrument pages before obtaining the files yourself. Save each `source`
under its exact `file` name in one private folder outside every checkout,
and name that folder once in `KUDELMA_REFERENCES`, in your shell's own
settings. Every branch and worktree then reads the same files. Each file has to match the
listed SHA-256 and 44.1 kHz stereo 24-bit format. Investigate any
mismatch. Do not silently substitute another take.

```sh
lab fit --gesture -o "$scratch/study"
```

### Coverage and gaps

The dry tour covers all 36 solo and section choices. The reference cases are
a smaller starting set. Iowa supplies violin, viola, cello, double bass
and marimba. VCSL adds bars and bells, plucked strings, drums and
shakers. VCSL room, microphone and processing
are not verified, so do not assume an anechoic recording.

The added Iowa strings are loud isolated strokes, not labelled bow changes.
They cannot verify a smooth turn. Compare the viola C4 on two strings, and
the cello and bass at both pitches. [Check the tuning](#compare-at-the-recorded-pitch)
and listen to the gesture before interpreting the numbers. No single player
is an ensemble reference. Erhu, viola da gamba, guitar and true ensemble
recordings remain gaps in this curated tour, with the other voices that
[have no recording](#credits). Use the dry section examples
and obtain separately verified, permissioned performances for those gaps.

### The shared folder of recordings

Set the folder once, for example in `~/.zshrc` or `~/.bashrc`. The path
is your own choice. Nothing in the repository names it.

```sh
export KUDELMA_REFERENCES="$HOME/kudelma-references"
```

Fetch the listed Iowa recordings into this folder. The script checks
each SHA-256, reuses matching files and refuses to overwrite a changed file.

```sh
python3 scripts/download_references.py iowa
```

To collect VCSL, use the following command. The source archive is about 5 GB.
It saves the ZIP under `vcsl/`, extracts only audio into `vcsl/audio/`,
and records file and archive hashes in `vcsl/manifest.json`. To use an
existing publisher ZIP, append `--archive /path/to/VCSL.zip`. Repeated
runs verify extracted files. Selected VCSL files join the tour when present.
They do not enter the fixed Iowa fit.

```sh
python3 scripts/download_references.py vcsl
```

Both commands need Python 3 and curl. They accept `--folder` instead of the environment variable. They
require network access for missing downloads and reject a folder in Git.
The Iowa recordings remain directly in the shared folder for `lab fit`.

Then ask what the folder holds, from any checkout:

```sh
lab references
```

```text
ready    Marimba.rubber.ff.C4.stereo.aif  (University of Iowa Electronic Music Studios / Andrew Thierauf)
missing  Violin.arco.ff.sulA.E5.stereo.aif  (University of Iowa Electronic Music Studios / Leonid Iogansen)
         terms  https://theremin.music.uiowa.edu/mis.html
         from   https://theremin.music.uiowa.edu/sound%20files/MIS%20Pitches%20-%202014/Strings/Violin/Violin.arco.ff.sulA.E5.stereo.aif
1 ready, 1 missing, 0 changed
```

- **ready**: the file is there and its bytes are the listed ones.
- **missing**: the file is not there. Read the terms, then save the
  address under the listed name yourself.
- **CHANGED**: a file of that name has other bytes. The command fails,
  since a measurement of it would be credited to the wrong recording.

`lab references DIR` checks another folder. `fit`, `map` and
`review tour` read the same variable, and take another folder as an argument, after the study for
`map`. With no folder and no variable, each lab command stops and names the
variable, and the tour reads no recording and says so in its header. A
folder that is named and is not there stops the tour. A
recording of the list that is a WAV file is read as one; the Iowa AIFF
files have their own reader. The lists are the [Iowa manifest](../../crates/kudelma-analysis/src/review/iowa.json),
the [additional Iowa strings](../../crates/kudelma-analysis/src/review/iowa-strings.json),
and the [curated VCSL manifest](../../crates/kudelma-analysis/src/review/vcsl.json).
VCSL files retain their paths under `vcsl/audio`. Missing files are skipped
in the tour and reported. A different hash stops the comparison.
The fixed `fit` and `map` retain their Iowa notes and splits. The fit checks the listed Iowa files and uses nine in its search.

#### Credits

Every recording that is measured comes from an openly licensed
collection, and each collection is credited here, also where its licence
does not ask for it. The recordings stay out of the repository: they are
only measured.

| Collection | Licence | What is measured |
|---|---|---|
| [University of Iowa Musical Instrument Samples](https://theremin.music.uiowa.edu/mis.html), Electronic Music Studios, University of Iowa | The collection's own grant of free use in any project | Marimba, fortissimo, played by Andrew Thierauf: C4, E4, G4 and C5 with rubber mallets, C2, C3, C4, C5 and C6 with yarn mallets, and C4 with cord mallets. Violin, arco, fortissimo: E5, G5, A5 and C6 on the E string and E5 on the A string, played by Leonid Iogansen. |
| [Versilian Community Sample Library](https://versilian-studios.com/vcsl/), Versilian Studios | CC0 | Marimba, struck soft, medium and loud: the files named F1, C2, G2, F3, C4, G4 and F5, which sound an octave higher. They set how the marimba's mallet follows the speed of a blow ([bars and bells](../design/bars-and-bells.md#the-marimba-against-recordings)). They are not in the Iowa list, and no lab command reads them. |
| [CNSM Dataset](https://doi.org/10.5281/zenodo.18696785), Hugo Pauget Ballesteros | CC BY 4.0 | The bridge admittance of three violins: how fast the body's resonances above 1 kHz die, which sets the decay of the bowed body's small resonances. Its scales and pieces are measured too: how much a held note moves, and the pace and width of the players' vibrato ([bowed string](../design/bowed-string.md)). |
| [Dataset to: "A Comparative Study of 3D-Printed Cello Bridges. Which One Comes Closest to the Original?"](https://doi.org/10.5281/zenodo.20797149), Montserrat Pàmies-Vilà and Alexander Mayer | CC BY 4.0 | Nothing yet. Kept to measure the cello's bridge later. |
| [Dataset for the assessment of presence and performance in an augmented reality environment for motor imitation learning: a case-study on violinists](https://doi.org/10.5281/zenodo.8147435), Adriaan Campo, Aleksandra Michałko, Bavo Van Kerrebroeck and Marc Leman | CC BY 4.0 | Nothing yet. Only the labelled motion capture, the analysed data and the scores are kept, to measure how fast the bow moves through strokes and bow changes. |

The tour reads and plays the left channel of each reference.

The tour includes 21 selected [VCSL](https://versilian-studios.com/vcsl/)
(CC0) takes. Kalimba, glockenspiel, hard and soft vibraphone mallets,
harp, shaker, sleigh bells, tambourine, snare, tom and frame drum
have one take each. Bass drum has a damped and an open stroke.
Xylophone, tubular bells and timpani have a soft and a loud take each.
The hand drum has a soft and a loud take of a real
drum near its note, a high bongo. Treat each as one example. The takes
may contain room sound, microphone colour, editing and processing. The
recording environment is not verified as anechoic. A short shake or scrape
does not establish a sustained gesture. The tour's gate and MIDI key may
not reproduce the player's touch or tuning. The comparison is an aid to
listening, not a realism score.

The pitch of each pitched take is measured, and the list gives it. The
kalimba, glockenspiel, vibraphone and xylophone files are named an octave
below the note they sound:

| Take | Named | Measured | Key |
|---|---|---|---|
| Kalimba | C#4 | 561 Hz, a C#5 that is 21 cents sharp | 73 |
| Glockenspiel | C5 | 1054 Hz, C6 | 84 |
| Vibraphone, both mallets | A4 | 880 Hz, A5 | 81 |
| Xylophone, soft and loud | C5 | 1056 Hz, C6 | 84 |
| Harp | D4 | 292 Hz, D4 | 62 |
| Tubular bells, soft and loud | C4 | Fourth mode at 525 Hz, so C4 is heard | 60 |

In each bar the measured tone is the lowest strong partial, with nothing
an octave under it, so it is the fundamental. The kalimba take also
carries the other tines, which ring along: after half a second a tine at
499 Hz is the strongest, so read its body measures with care. A tube's
note is heard an octave below its fourth mode, as the voice also places
it. VCSL's other set of tubular bells is named an octave lower for the
same modes, and is not listed.

The tour lets a bar go after 190 ms, and the body is measured from 180 to
550 ms, while each take rings on freely. The vibraphone and the tubular
bells have dampers in the voice. What the early release does to their
body measures was not measured, so read those with care. The attack is
measured before the release.

A drum in the tour gets no pitch, so it plays its own usual note and the
key is only a trigger. A take is chosen near that note, so that brightness
is compared on a like note:

| Voice | Its own note | Take | Measured tone |
|---|---|---|---|
| Timpani | 172 Hz | Drum 4 of the first set | 169 Hz |
| Hand drum | 313 Hz | High bongo, open stroke | 300 Hz |

The two bass drums differ in how the skin rings. Bass Drum 1 has a short
thump near 85 Hz. The tour sets Damp to 50% to bring out the thump near
84 Hz. Bass Drum 2 has a long low ring. The tour sets Ring to 3 with
Damp at zero. The normal bass drum has Ring at 1. The tour shows the
settings under each comparison and saves them in the patch for each track.

The hand drum is a mix of two measured drums and no one real drum
([drum](../design/drum.md)), so no take is its own instrument. The bongo
is the nearest in note. VCSL's darbuka is nearer to its skin, but its low
stroke measures 144 Hz, more than an octave under the voice, and the
tour's reader does not read the form of its files. It is not listed. The
tom, snare, frame drum and bass drum takes were not chosen by note.

Ten voices have no recording in the tour. VCSL holds no take of them,
and the Iowa list of instruments and its pages for guitar, bells,
xylophone and hand percussion were
read for them too:

- **Celesta, singing bowl, maracas, steel guitar, lute:** neither
  collection has one. VCSL's Nepalese hand bells are not a bowl, its
  cabasa and shakers are not maracas, and the lute stop of its
  harpsichord is not a lute.
- **Koto, kora, erhu:** neither collection has one, and another
  instrument does not stand in for one of a living tradition. VCSL's Dan
  Tranh is not a koto.
- **Viola da gamba:** neither collection has one, and a cello is not a
  viol.
- **Nylon guitar:** the Iowa collection has a classical guitar. Its files
  are not in the list, and most of them hold several notes each.

Two more collections are agreed as sources but not listed here:
[VSCO 2 Community Edition](https://versilian-studios.com/vsco-community/)
(CC0), and the
[FreePats Spanish Classical Guitar](https://freepats.zenvoid.org/Guitar/acoustic-guitar.html)
(CC0). The two Versilian collections share many recordings. A recording
is listed once, under the collection it was fetched from, and never
counted twice in one study or one comparison. No commercial library is
used.

Omit `--gesture` to skip the E5 probe. The study plays the lab's own
instruments in the same program, and writes the hash of that program in
each `*-lock.json`.
Read the [search](../../crates/kudelma-lab/src/study.rs) and the saved
`.scene` files for the exact candidates. This is a fixed experiment that
the [instrument lab](../design/instrument-lab.md#the-command) runs. It
writes no setting into an instrument.

| Voice | Development | Reserve | Stock in this test |
|---|---|---|---|
| Rubber marimba | C4, E4 | G4, C5 | Hardness 50%, ring ×1 |
| Violin on E | E5, G5 | A5, C6 | Weight 40%, place 10%, finite travel |

The separate E5 on A tests string choice. Stock specifies the review
controls even if later defaults change. Lab notes start at 100 ms with full
strike, using A440. The marimba gate is 500 ms. Violin gate length follows
the reference's estimated active duration. A labelled loud take can grow
throughout a stroke. Room, microphone, string and touch can all change the
result.

1. Test nine pairs of controls and four neighbours of the best development
   pair. Average the two development notes equally. Write the choice and
   candidate list to each `*-lock.json` before scoring the reserve.
2. Compare stock, the same frozen choice on every note, and the per-note
   minimum among these 13 candidates. Per-note results measure how far
   those controls can reach. Keep the reserve out of selection.
3. Inspect the separate attack, body and level errors in each family CSV.
   Compare pitch in cents and the relative tail level in the family JSON
   separately. Listen for changes to the attack you want to keep. A lower
   mean can hide a regression.
4. Repeat with the same inputs on another build. A fresh search can choose
   different controls. Compare identical settings by matching the saved
   scenes first. Use `compare` for selected WAVs. If a candidate helps only
   one register, collect new notes before suggesting a mapping.

Each gap is a mean absolute difference in dB. The overall gap averages
three terms equally. Attack and body use Hann power shares from 80 Hz
to 12 kHz in four bands divided at 1.5, 3.5 and 5.5 times each sound's
detected pitch. Shares have a −45 dB floor. Marimba uses 0 to 40 and
40 to 200 ms, violin 0 to 80 and 180 to 550 ms. The third term uses 40 ms
RMS windows relative to body RMS at 0, 80, 200, 400 and 600 ms (550 ms
last for violin). None of these terms scores acoustic realism.

## Explore the sound map

Both `demo` and `fit` write a separate `map.html` beside `listen.html`.
Open it directly or follow the link in the player. The demo gives two
pitches and nine ways to change a sixth harmonic. The study lets you hear
every tested pair, including settings that did poorly in the search.
Each page works on its own offline. Both contain private audio.

If you already have a complete `fit` folder, make a map in a new directory
without another search. The map checks each lock against the study's own
record of its revision and program, and each scene and sound against its
hash. Keep the original AIFF files available
for both microphones. Use the shell setup from [Start with two sounds](#start-with-two-sounds).

```sh
lab map "$scratch/study" -o "$scratch/map"
```

1. **Start in Sound.** The opening violin view shows four E-string
   recordings as diamonds and 52 model strokes as circles. Choose E5,
   try a numbered setting, then compare the recording. Select a point to
   play it or use the keyboard to reach its button. Hover is silent.
   Use Shuffle A/B to listen before revealing which is which.
2. **Switch to Controls.** One point is one actual render at the current
   pitch. Try the same bow weight at several contact points. The numbers
   match the buttons, even if measured sounds overlap. No parameter values
   are inferred for the recording. Select another pitch to keep the same
   controls. Use the collection menu for E5 on the A string or marimba.
3. **Check the microphone.** The right channel changes both the recording
   you hear and its coordinates. It uses the left channel's onset, active
   duration and fundamental for the same windows and band boundary.
   Neither model coordinates nor the fit change. Both channels and all
   settings share a headroom adjustment per note after RMS matching.
4. **Listen beyond the distance.** The nearest buttons use ordinary
   straight-line distance from this recording on the two sound axes in dB.
   Axis scales may differ on screen. The study chose Frozen on three other
   error terms using only development notes. Exploring the reserve does
   not update that choice. Once it informs another design decision, choose
   new reserve material.

For violin, read across for the upper-band share in the attack (0 to 80 ms)
and up for body share (180 to 550 ms) minus attack share. A value above
zero means the upper band gains relative power. The band starts at 5.5
times the detected body fundamental and ends at 12 kHz. The denominator
covers 80 Hz to 12 kHz. Both use the study's Hann power calculation.
A hollow point marks the −45 dB floor. Its change is uncertain and it
does not enter the nearest list.

For marimba, high-band shares often hit that floor. The table keeps them
visible. The map uses RMS level in the attack (0 to 40 ms) and tail
(450 to 600 ms), each in dB relative to the body (40 to 200 ms).

[Map generation](../../crates/kudelma-lab/src/study/sound_map.rs) reads the
study metadata, saved locks, scenes and WAVs. It checks hashes and control
identities. Supply a complete local run you trust. Missing, mismatched,
silent or too-short material can stop the run. `map.json` identifies the
analysis and audio revisions, settings, channels in left then right order,
clip indices, gains, onset and padding in 48 kHz frames. The numbered
buttons start at 1, the study's array indices at 0. Only single notes
play here. The [proposal for performing a path](../research/2026-12-19-playing-a-path-through-timbres.md)
discusses a future creative interface.

## Read the plots and check a run

- The analysis channel is left or mono, resampled to 48 kHz. Local WAV
  and library playback retains stereo. The fit uses left only. The map also measures right.
  Check channel balance and background sound before trusting the plots.
- Onset is the first 5 ms block within 28 dB of peak block RMS. The last
  block within 12 dB estimates the end. For matched comparisons the player
  pads to align attacks and aims for −21 dBFS RMS over the first 600 ms
  available, or the stated stroke duration. It leaves very quiet signals
  alone. Common attenuation caps previews at 0.78 peak before 16-bit
  encoding. The 10 ms RMS plot and spectral plots precede playback gain.
  Each spectrum has its own peak. Compare levels separately.
- For a stable pitch the [motion test](../../crates/kudelma-analysis/src/review/signals.rs)
  uses eleven 80 ms windows starting 120 through 520 ms after onset, 40 ms
  apart. It shows the 10th to 90th percentile span of unwindowed RMS in dB
  and each harmonic level relative to H1. A Hann FFT finds the fundamental
  near the expected pitch. Harmonic number n uses a peak within 3 × n Hz
  of that multiple. A short note, drift, noise or a missing fundamental
  can invalidate the comparison. Dashes mean unavailable. Do not interpret
  the test on chords, inharmonic bars or a change of note.
- The [texture table](../../crates/kudelma-analysis/src/review/texture.rs)
  reads each track from its onset. **Attack ms** is the rise of the 1 ms
  level from a tenth to nine tenths of its highest in the first 300 ms.
  **Bright** is the mean frequency from 80 Hz to 12 kHz weighted by power,
  in the first 80 ms and from 180 to 550 ms. **Noise** is the spectral
  flatness of the same two windows in dB: a clear tone is far below −20,
  and a hiss is near −2.5. **Hits /s** counts each jump of 6 dB within
  4 ms in the first two seconds, no further than 40 dB below the loudest
  2 ms and at least 8 ms after the hit before. **Uneven** is the standard
  deviation of the time between hits over its mean: 0 is a steady pulse,
  and hits at random times are near 1. **Waver** is the strongest change
  of the 10 ms level from 1 to 20 Hz after 150 ms, with any straight rise
  or fall taken out. The hits are for shaken and scraped sounds. A held
  note is one hit. Dashes mean unavailable. The same ten values are the
  last columns of `tracks.csv`.
- Keep `report.json`, `tracks.csv`, `curves.csv`, `band-curves.csv`, the run directory and original inputs
  together. They identify the revision, local changes flag, analysis
  versions, hashes, levels and settings. A dirty flag cannot identify
  local edits. Use clean commits for comparisons. Every command requires
  a new directory outside Git, including retries.

### Follow the difference through a note

In a matched case choose two tracks with **Compare**. Put the model
first to see how much it adds or loses at each instant. The review
keeps elapsed time from each onset. It never stretches a shorter note.
Move the reading with the arrow keys or click the plot. **Original
levels** gives dBFS before playback gain. A difference in microphone
gain affects that reading. **Shape** sets each smooth peak to zero,
so a difference of +3 dB means the first track retains 3 dB more of
its own peak at this instant.

The [curves](../../crates/kudelma-analysis/src/review/curves.rs) use
the same mono channel as the spectra. In `curves.csv` each pair occurs
once, in track order. Each row gives the start of a 5 ms RMS window
and the centre of a 60 ms Hann average of power. The smooth readings
begin at 30 ms. Empty cells mean an incomplete window or a difference
too close to silence to trust. Reversing the pair on the page reverses
the signs. A positive time difference means the first track reaches
that point later. The last fall below each level needs another 50 ms
below it. Cutting a clip short can hide a fall.

For a held string try **Near peak** and **Selected stretch**. For a
strike compare **Earlier**, **Later** and **Fade**. The first two are
halves of the longest unbroken overlap within 48 dB of both peaks.
Near peak uses 10 dB instead. Fade starts after the later of the two
confirmed 10 dB falls and stops at the first gap. The dotted lines show
the slow bend over the selected stretch. A held sound can have several
swells. One attack or a late reflection can mimic part of a cycle.

The [wave fit](../../crates/kudelma-analysis/src/review/curves/waves.rs)
removes a quadratic bend from the readings and from each sine and
cosine. It fits those two waves together by least squares. See
[Lomb (1976)](https://bayes.wustl.edu/Manual/LeastSquaresLomb.pdf)
and [Scargle (1982)](https://bayes.wustl.edu/Manual/Scargle_paper_ii.pdf).
Our search covers 0.3 to 18 Hz in steps of an eighth of a cycle over
the stretch. A peak needs 2½ cycles, 0.15 dB of depth and 12% of the
variation left after the bend. The page shows up to three peaks at
least a cycle apart. Each fits the same data. The percentages do not
add up to a total. Window averaging reduces the measured depth of
fast changes. Compare the rate on each track before attributing one
in the difference to the instrument. A shift in timing alone can
produce a strong wave in the difference.

The tests use made-up tones only, and run with the other tests of their
crates.

```sh
cargo test -p kudelma-analysis review
cargo test -p kudelma-cli review
cargo test -p kudelma-lab study
```

For a browser check, disconnect the network, open the demo and change
pitch. Switch rapidly between A and B. Only one should play. Reveal the
pair and check the spans. In the tour, loop a turn and seek to the viola
cue. Confirm the music and the playhead advance at the same rate.

### Read the signed change in each band

Under **Which bands change**, pick a band or click its row. The two
curves below it use the same colours as the tracks. The numbers use
the first track minus the second. Changing their order reverses the sign.
Choose **Original level** for a gain difference. **Shape** removes one
gain per track. **Share** removes the gain of each individual window.
It shows whether an upper band weakens more than the rest of the sound.

For example, if the whole note is 6 dB lower at this instant and its
upper band is 9 dB lower, the upper band has lost 3 dB of its share.
Look at the level as well. A share can rise as both sounds die away.

**Read band** steps through the centres of complete Hann windows. The
10, 20 and 80 ms windows step by 2.5, 5 and 20 ms. The longer windows
smooth fast changes. The plot spans both sounds and never stretches
either one. A thin stripe records just one track above the floor.
Silence, the end of a clip and a band beyond the original Nyquist
frequency can all leave gaps. If a clip has no full 60 ms window it has
no smooth peak for the floor.

In `band-curves.csv`, read the time in `centre_ms` and check the window
bounds. The three differences are `delta_db`, `shape_delta_db` and
`share_delta_db`. The two levels sit beside each difference. A blank
cell gives no evidence about the sign. The power calculation uses the
same transform as [the band measurements](#what-the-numbers-mean) and
the share uses the full power under the same squared window. The
moving readings continue beyond the three seconds of the summary.
