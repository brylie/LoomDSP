# Acoustic references for listening and measurement

Research proposal, 19 December 2026. Companion to the
[listening review](2026-12-19-acoustic-instrument-listening-review.md) at
[0c19c2b09](https://github.com/brylie/LoomDSP/commit/0c19c2b09fde46ef9953595470850f573dbf3564).
The [source inventory](2026-12-19-acoustic-reference-inventory.csv) records a
catalogue and rights check. That check used only public descriptions and
terms. It involved no download, audition or measurement of outside audio. The 37 listening judgements stand as
they were. Work on other branches was outside this review.

**Start with two musical questions.** Can a player turn the bow without
losing the line? Can we still hear the first bar under the second strike?
Both faults can be reproduced in LoomDSP today. A recording helps us judge
how much change sounds natural. A single beautiful note cannot answer
either question.

[First comparisons](#first-comparisons) · [All voices](#where-each-voice-needs-evidence) ·
[Sources and permissions](#choosing-a-source) · [New takes](#record-the-missing-gestures) ·
[Comparison procedure](#compare-the-same-gesture) · [Calibration](#can-the-existing-controls-get-closer) ·
[Ensemble test](#would-you-write-music-with-it)

## First comparisons

Begin with a small set. These are **16 catalogue entries** under
[University of Iowa grant from Lawrence Fritts](https://theremin.music.uiowa.edu/mis.html).
Expand each brace once per choice. All five pages list stereo 24-bit
44.1 kHz AIFF for these loud (`ff`) examples. Verify the header, pitch,
playing style and uncut duration before use. The overview's 96 kHz
description and the site's date groupings do not identify a particular file.

| Player and page | Exact names on the page | Question for the first listen |
|---|---|---|
| Manuel Tabora, [viola](https://theremin.music.uiowa.edu/MIS-Pitches-2012/MISViola2012.html) | `Viola.arco.ff.sul{C,G}.C4.stereo.aiff` | At the same pitch, what changes in the first bite and the ringing body on two strings? |
| Leonid Iogansen, [violin](https://theremin.music.uiowa.edu/MIS-Pitches-2012/MISViolin2012.html) | `Violin.arco.ff.sul{A,E}.E5.stereo.aiff` | Does an open E sound as reed-like as the stopped E on the A string? Ask before revealing the family. |
| Andrew Thierauf, [vibraphone](https://theremin.music.uiowa.edu/MIS-Pitches-2012/MISVibraphone2012.html) | `Vibraphone.{sustain,dampen,shortsustain}.ff.C4.stereo.aiff` | When can you hear the damper arrive? How does the tail change? |
| Andrew Thierauf, [marimba](https://theremin.music.uiowa.edu/MIS-Pitches-2012/MISMarimba2012.html) | `Marimba.{rubber,yarn,cord,roll,deadstroke}.ff.C4.stereo.aiff` | Keep the welcome rubber-on-wood sound. Can the hand change contact and stop the bar deliberately? |
| Andrew Thierauf, [hand percussion](https://theremin.music.uiowa.edu/MIS-Pitches-2012/MISHandPercussion2012.html) | `guiro.{away,toward}.ff.stereo.aiff` and `clave{1,7}.ff.stereo.aiff` | Does the scrape have a direction and a finish? Contrast a real clave with the Xylophone labelled Clave in the groove. |

Add a softer contrast from [Charletta Taylor's viola scales](https://theremin.music.uiowa.edu/MISviola.html),
`Viola.arco.sul{C,G}.mf.C4B4.aiff`. This page lists mono 16-bit 44.1 kHz
and several dynamics. Mark the individual notes. Compare dynamics within
one session first. A change of player, microphone and format confounds
any comparison with the stereo set.

**Add one performance.** Montserrat Pàmies-Vilà's
[2024 cello dataset, v1](https://zenodo.org/records/10696680) lists
`sound_player.wav` at 44.1 kHz and `DataMocap_Player.csv` at 240 frames/s.
Choose the human pass. Leave the two robot cases out. Read the score,
time base and marker definitions. Check synchrony, missing markers and
the bow's motion relative to the instrument. Bracket changes of direction
between frames, allowing for tracking and clock error. A frame spans
about 4.17 ms. Mark audible onsets independently before comparing times.
The [companion study, section 3 and figure 6](https://doi.org/10.1051/aacus/2024035)
uses three open strings. Direction changes and onsets need not coincide.
This is a way to find possible turns. It supplies neither bow force nor
a labelled series of smooth turns on one held viola note.

## Where each voice needs evidence

Every row points to a listening question. A catalogue match is a lead.
The [inventory](2026-12-19-acoustic-reference-inventory.csv) names the
source, rights evidence and limits. A gap here means we still need a
verified match for this test. Use the [map of shared parts](2026-12-19-acoustic-instrument-listening-review.md#which-improvements-travel-across-voices)
to choose a second voice that might change when the first is improved.

| Choices in the review | First comparison and missing gesture |
|---|---|
| Viola solo, Cello solo, Double bass solo | Use Iowa arco C4, E3/C3 and E2/C2 respectively. Compare smooth turns, intentional stops and the second attack separately. The bass also starts slowly. Check the room and microphone at low frequencies. |
| Violin solo | Compare Iowa E5 with a connected high phrase. Ask string, reed or brass, exposed and in the mix. Include a clean attack and a rough change of note at the same pitch and dynamic. |
| Erhu solo | [Berklee's accented D4 and A4](https://remix.berklee.edu/bisa-chinese-erhu-oneshots-accented/) and [Delayed (A4)](https://remix.berklee.edu/bisa-chinese-erhu-oneshots-vibrato/1/) separate onset from vibrato entry. Ask an erhu player for connected playing. |
| Viola da gamba solo | Ask a viol player for open and stopped notes on an identified instrument and tuning. A cello comparison leaves this question open. |
| Violin section, Viola section, Cello section, Double bass section, Viola da gamba section, Erhu section | Record several players together where appropriate. Compare staggered and coordinated changes, shared vowel and independent motion. Repeated copies of one player cannot validate a section. Ask players which groupings are idiomatic. |
| Vibraphone, Glockenspiel | Compare Iowa damper states and a named VCSL glockenspiel. Verify what Iowa calls Bells before using its G5 mallets. Record overlapping strikes with actual damping documented. |
| Marimba, Xylophone | Iowa mallet contrasts at C4 and G5 respectively. Keep short natural decay distinct from lost notes. |
| Tubular bells, Celesta, Singing bowl | Try VCSL tubular bells. Seek a documented celesta with pedal and a known bowl struck and rubbed separately. Check tail length and room. |
| Kalimba | [VCSL](https://versilian-studios.com/vcsl/) lists Kenya and Tanzania kalimbas and separate mbiras. Identify the actual tines, tuning, touch and damping with a player. Keep them distinct. |
| Güiro, Shaker, Maracas | Compare Iowa directions and a VCSL shaker with a fresh slow scrape and alternating hand strokes. Seek actual maracas for paired motion. Preserve the swing while testing the grunt. |
| Tambourine, Sleigh bells | Compare the two VCSL entries separately. Test a shake, a stop and the lingering jingles against the glassy clinks. |
| Snare drum, Tom, Bass drum, Timpani | Check VCSL kit and orchestral identities first. Listen for wire response, open versus damped tom, concert mallet bloom and roll, and a tuned timpani stroke. Record a pedal kick as a separate contrast. Keep the appealing long Tom. |
| Frame drum, Hand drum | [Berklee frame drum](https://remix.berklee.edu/bisa-middle-eastern-percussion-oneshots-framedrum/) offers Slap and Muffled among other strokes. Establish which instrument and touch the hand drum promises before judging it. |
| Nylon guitar, Steel guitar | Iowa same-pitch scales and GuitarSet microphone phrases below. Preserve both guitars in context. Test repeated release and overlap before changing brightness. |
| Harp, Kora, Lute, Koto | Check VCSL concert and folk harps separately. Seek players of each remaining instrument for idiomatic damping, repeated plucks and sympathetic ringing. A harp cannot validate all four. |

**Separate the string from the note.** On [Brian Penkrot's Raimundo 118](https://theremin.music.uiowa.edu/MISguitar.html),
find C4 and E4 in `Guitar.mf.sul{G,B}.C4B4.stereo.aif`. Add the open
string in `Guitar.mf.sul_E.E4B4.stereo.aif`. Check tuning and string
material before treating these as nylon. Compare the same pitch on
different strings, then neighbouring pitches on one string. Repeat with
consistent picking distance, finger or pick and effort on a fresh instrument.
The [LoomDSP sweep](2026-12-19-acoustic-instrument-listening-review.md#is-one-nylon-string-too-bright)
changes velocity and position separately. Its forced string was a test hook.

For steel use [GuitarSet 1.1.0](https://zenodo.org/records/3371780),
`audio_mono-mic.zip` plus `annotation.zip`. [Xi et al. (2018), page 2](https://guitarset.weebly.com/uploads/1/2/1/6/121620128/xi_ismir_2018.pdf#page=2)
describe nickel-wound steel strings, microphone and pickup. Listen to the
microphone for tone. Check inferred string and fret and confirm attacks
by ear. The deposit lists timing errors and a duplicated MIDI note.
Reserve entire players to test phrasing after tuning.

## Choosing a source

The CSV stands on its own. `report_row` preserves the order of the 19
original leads from *Open Acoustic Reference Recordings for Evaluating
LoomDSP's Physical Modelling Instruments*. Added sources use `extra`. The two original Iowa IDs point to representative
pages within the site's menu groups. Additional rows identify other
instruments. `checked_on` dates the catalogue review. Some entries rely on
indexed publisher text, flagged in the row. Access, current terms and
the bytes inside every download still need checking.

- **Priority 1** starts the continuity and contact work. **2** broadens
  the playing examples. **3** parks a lead or a future control.
- **use** nominates a candidate. **audit** in each local column means
  confirm that use for the exact file first. **hold** blocks that step
  under this plan pending resolution. **unknown** means evidence is
  missing and also blocks use. Free access alone settles none of these.
- **publish_audio** stays on hold throughout. Keep audio, archives,
  local derivatives, permission records and reconstructable analysis
  outside the tree and out of shared reports. Review attribution and
  permission for any public summary, plot or numerical setting separately.

### Check the exact release

Prefer our own cleared recordings, [CC0](https://creativecommons.org/publicdomain/zero/1.0/)
or Iowa's express project-use grant. They have different terms. Retain
credits for all. For [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/)
or [3.0](https://creativecommons.org/licenses/by/3.0/) keep the creator,
title, source, applicable notices and licence link. Describe edits and
give the required attribution when sharing. Verify the performance,
composition, recording, annotations and any database separately. Stop on
conflicting evidence. Ask the provider for written clarification.

[Berklee's archive](https://remix.berklee.edu/bisa/) links to CC BY 4.0.
Its [erhu](https://remix.berklee.edu/bisa-chinese-erhu/) and
[percussion](https://remix.berklee.edu/bisa-middle-eastern-percussion/)
pages specify CC BY. Retain the credits for player Yu Chun Chan, engineer
Josefina Ugarte and editor Asher Deverna for BISA's *Delayed (A4)* (2025),
and for player Stefanos Athinaios, engineer Keerthana Sudarshan and
producer Mike Parvizi for the percussion collection.

For this project, set aside [NC](https://creativecommons.org/licenses/by-nc/4.0/),
[NC-ND](https://creativecommons.org/licenses/by-nc-nd/4.0/),
[NC-SA](https://creativecommons.org/licenses/by-nc-sa/4.0/), unclear or
conditional terms until the intended use is resolved. This is a conservative
selection rule. It makes no general claim about private listening or
what constitutes an adaptation.

Two examples show why the checks matter.

- MTG's [356048](https://freesound.org/people/MTG/sounds/356048/) and
  [247743](https://freesound.org/people/MTG/sounds/247743/) list BY 3.0,
  violin D4, MIDI 50 and A at 442 Hz. LoomDSP calls D4 MIDI 62. Resolve
  the octave convention and measure the actual pitch. The second is
  deliberately poor bridge tone. These item notices do not cover the
  [Good-sounds database and annotations](https://zenodo.org/records/4588740),
  listed as BY-NC 4.0 by both the deposit and [MTG](https://www.upf.edu/web/mtg/good-sounds).
- [TinySOL 6](https://zenodo.org/records/3685367) offers ordinary isolated
  notes under BY 4.0. Select `N` for unaltered pitch. Set aside `T`
  (tuned) and `R` (resampled). [OrchideaSOL](https://zenodo.org/records/3740399)
  separates metadata from audio under Forum terms.

### Can I use samples I already own?

Under a Finnish and EU working assumption, a single observed frequency
or decay time is generally a fact. A recording, the performance, any
composition and a database can each carry separate rights. Buying a
library or keeping it on one computer does not settle permission for
every use. Check the exact release and end-user licence for listening,
automated analysis, extraction and publication separately. Never bypass
access controls. Keep only permitted, non-reconstructive aggregate
measurements from personal collections, with provenance.

Lawful access and the absence of an applicable rights reservation matter
for the general text and data mining exception. Check whether it applies
and any limits on purpose and retention. See [Directive 2019/790,
recitals 8 and 9 and article 4](https://eur-lex.europa.eu/eli/dir/2019/790/oj/eng)
and [Finland's Copyright Act, sections 13b, 45, 46 and 49](https://www.finlex.fi/fi/lainsaadanto/1961/404).
This is a research precaution, not legal advice or clearance of any library.
No personal collection is included here.

### Keep sampler comparisons separate

[VSCO 2 Community Edition](https://versilian-studios.com/vsco-community/)
lists original CC0 WAV at 44.1 kHz, 16 or 24 bits, and an SFZ option.
[VCSL's inclusion notes](https://github.com/sgossner/VCSL) identify extensive
overlap and reworked selections. Count one underlying session once.
Group by player, instrument, session and take as well as file hash.
A different format or edit can hide a duplicate.

If separately cleared for listening, play the same gesture through
[FreePats Spanish classical guitar](https://freepats.zenvoid.org/Guitar/acoustic-guitar.html)
in SF2 or SFZ. The [Salamander piano versions](https://freepats.zenvoid.org/Piano/acoustic-grand-piano.html)
are future controls. Record the player software, release and output path.
Treat the result as the sound of the whole playback system. Editing,
pitch shifting, loops and player effects can change contact and decay.
Avoid reading mappings or copying settings. Keep these trials out of
the acoustic target pool.

## Record the missing gestures

Agree in writing with the players, recordist and relevant rights holders
on local listening, measurement, storage, retention, credit and what
summaries may be shared. Ask separately about any public playback.
Use original phrases. Ask practitioners about instrument names, technique
and cultural limits. Stop and consult before approaching sacred or
restricted material. Pay and credit contributors as agreed.

For a first session, record unprocessed 24-bit 48 kHz WAV with fixed gain,
documented headroom, a stationary microphone and a room-tone take. Note
distance, angle, room, tuning, equipment, player, instrument and technique.
Keep the lead-in and let each tail reach the room floor. Record three or
more takes per condition where practical, alternating order. Keep a second
player or session aside. Ask for natural playing as well as controlled
events. Log the actual times and uncertainty.

1. **Bows.** Ask for a smooth change during an eight-second C4, then
   a deliberate separation and a damped stop. Follow with a quiet short
   stroke and a louder one at the same pitch, changing only the first
   stroke's length on the repeat. Mark bow direction independently, for
   example with a synchronised side view by consent. Repeat on high violin
   with steady and shaped pressure, and on low strings across a pitch
   change. Let players choose a practical bow speed. Avoid equating a
   MIDI number with physical pressure.
2. **Bars.** Record the first note alone, then repeats, fifths and octaves
   at 600 ms spacing with each bar free and deliberately stopped. On
   vibraphone log pedal down, release time and motor setting. On
   glockenspiel identify the real damping method. Vary mallet separately.
3. **Touch.** Record single and successive plucks on identified strings
   with open and muted releases. Record a slow then fast scrape both ways,
   a shaker start and stop, snare centre and edge, open and muted tom,
   and concert bass singles and rolls. Keep each implement identified.

## Compare the same gesture

### Keep a local record

Use one row per take, with separate rows for transformed copies and
renders. Link each copy to its parent. A minimal local record has these
fields, filled before a result is used.

| Record | Fields |
|---|---|
| Origin | Take ID, inventory ID, creator and credits, collection and item URLs, version, access date, original filename, SHA-256, player and session group |
| Permission | Terms URL, dated evidence, scope, decision and reviewer for listening, measurement and publication separately, restrictions, attribution, retention |
| Sound | Header format, rate, depth, channels, duration, microphone, processing, instrument, string, pitch and tuning, gesture, dynamic, event samples, uncertainty |
| Copy | Parent hash, decoder and version, channel choice, rate conversion, alignment offset, gain in dB, output hash |
| LoomDSP | Full commit, binary and patch or scene hashes, input events and seed, settings, safety, sample rate, block size, channel, output hash |
| Trial | Question, random order key kept separately, listener group, listening setup, windows, metric units, raw and matched results, exceptions, verdict |

Keep untouched originals. Check for clipping, cuts, loops, tuning,
noise floor and edits. Decode an authorised working copy to WAV at its
native rate without changing gain. Inspect both stereo channels before
choosing one. A mono sum can cancel sound. Document any conversion to a
common playback rate and compare spectra over a common usable bandwidth.
Align copies at marked contact while preserving original timing and tails.
Do not stretch a phrase or correct pitch to force agreement.

### Reproduce the LoomDSP side

Use the [tested viola scene](2026-12-19-acoustic-instrument-listening-review.md#a-turn-you-can-reproduce-today)
in a scratch directory with both baseline binaries on the path. After
creating `viola.scene` there, these commands work at the reviewed revision.

```sh
loom-lab render viola.scene --step 0.005 -o lab-test
loom-lab measure lab-test/viola.wav --from 3.7 --to 4.1 --step 0.005 -o measure-test
loom analyze lab-test/viola.wav --from 3.8 --to 4.0 --json
```

`measure` reads the first WAV channel. Its 5 ms step spaces rows. It
does not define the length or centre of every analysis window. `analyze`
can flag signal problems. Its short run here cannot assess steady DC or
judge a musical interruption. The scene and a MIDI performance have
different start conditions. Timed event batches, aligned control traces
and automated stem comparisons in the [tooling proposal](2026-12-19-acoustic-instrument-listening-review.md#proposed-tooling-in-order)
remain proposals. The following comparisons need separate passes and
offline analysis.

- **Viola continuity.** Repeat the [dry second stroke](2026-12-19-acoustic-instrument-listening-review.md#the-second-note-in-every-dry-clip)
  at 48 kHz, MIDI 60, velocity 45 from 100 to 290 ms, then 115 from
  700 to 890 ms. Keep the first gate. The baseline has a further turn at
  815.8 ms. Slide a complete 10 ms RMS window in one-sample steps within
  760–890 ms. Report the quietest centre and level in dBFS. Separately
  hold at 110 from 0.1 to 8.1 s. The first turn was at 3.89894 s.
  Compare 10 ms windows through ±100 ms of the actual turn, depth relative
  to the preceding stable stroke, time to recover, peak and any pitch
  jump. Check the key release too. Use Endless as a control. Compare
  acoustic smooth turns against deliberate stops at their own event times.
- **Bar carry.** Repeat the [allocation test](2026-12-19-acoustic-instrument-listening-review.md#where-the-first-bar-goes)
  with Let ring On, safety Off, MIDI 60 vibraphone or 79 glockenspiel.
  Strike at 100 and 700 ms, velocities 115 and 85, lengths 190 and
  320 ms. Test +0, +7 and +12 semitones. Subtract the time-aligned second
  alone from the one-voice pair and compare 720–920 ms RMS with the
  first alone and a unity sum of independent voices. Check linearity and
  clipping. This diagnoses the single voice taking over. For real takes,
  follow surviving first-bar partials above the room floor instead.
  Different performances will not null. Shared partials and restrikes
  can leave the result inconclusive.
- **Colour and contact.** Compare onset, stable tone and release separately.
  As a starting analysis at 48 kHz use a 1024-sample Hann window for
  changing colour and 4096 for stable partials, with 5 ms hops. These
  span about 21 and 85 ms. Match durations at other rates. Extend the
  window for bass and mark any smear across events. Report the frequency
  band, power weighting and noise floor. For the nylon test reuse the
  review's exact 0–80 and 200–280 ms power measurements. For the bow,
  check rasp at a note change with Hair on and off and with a steady
  control note. Avoid assigning pitch through weak, noisy or mixed
  attacks. Track inharmonic peaks individually. Report the observed
  decay range and stop at the floor rather than extrapolating a long tail.

Keep raw levels for dynamics and use identical gain across revisions
when checking a dip or lost tail. For timbre listening make separate
copies. Match by a constant gain per condition over the same active
phrase or stable passage, log RMS window and gain, then check perceived
level blind. Lower all copies together for headroom. Keep the gain
fixed across that condition's soft and loud notes. Avoid limiting and
normalising every attack. Uncalibrated recordings cannot establish
absolute acoustic loudness.

Use distributions across players, repeats and held-out sessions. A
one-cent tolerance, a fixed −23 LUFS target or −40 dB onset, a 10%
centroid difference, a 20% inharmonicity difference or a decay ratio
of 0.7–1.4 has no demonstrated status as a realism threshold here.
Choose event definitions from the gesture and noise floor. Check
sensitivity to moving the window. Relate a measured difference to a
repeatable audible judgement before changing a voice.

## Can the existing controls get closer?

Proposed pilot for a separate, local study. Start with `iowa-marimba` because the player
already likes the rubber mallet. **Keeping the default is a good result.**

1. After audit, compare rubber `ff` C4 and E4. Put G4 and C5 aside
   unopened. Reserve softer dynamics and another player's strokes for a
   second session. First render the [lab defaults](../../crates/kudelma-lab/src/solids.rs)
   at the same pitches. Hold effort, strike position, tube and mute
   fixed. Document the chosen velocity. A printed `ff` has no unique
   MIDI equivalent.
2. Check the range with `loom-lab sweep marimba hardness --hz 261.62558 --steps 5`
   and repeat with `ring`. Both commands were checked on LoomDSP alone.
   They print summaries. For listenable comparisons, vary scene settings
   and use `render` for each candidate and `measure` for each authorised
   reference WAV. Keep the note event and pre-roll fixed.
3. Try hardness 25, 50 and 75% crossed with ring 0.7, 1 and 1.4 times.
   The centre is stock. Add at most four intermediate pairs near the
   best compromises. Use the same candidate list and budget on every
   development note and revision. Choose refinements on development
   material only. Record which settings trade a better attack for a
   worse body or release.
4. Align at contact. Keep raw attack delay and level. On copies subtract
   one body-level offset in dB across the whole note. Compare the first 40 ms
   for rise time and broadband energy between peaks, 40–200 ms for
   prominent mode frequencies and relative levels, then each surviving
   mode's decay in dB/s above noise. Flag weak windows. Use harmonic
   bands for stable strings and measured peak bands for inharmonic bars.
   Noise between peaks can include room sound and spectral leakage.
5. Shortlist stock, the closest setting for each development note as a
   diagnostic upper bound within this search, and one setting that
   works across notes. Hear matched copies blind. Freeze the shared
   setting before testing held-out notes, dynamics, players and rolls
   against stock. Repeat in the playable patch. Keep no per-note fitted
   bank. Automated search, band comparison and blind playlists would
   need additional tooling.

Consider a default only if the shared setting travels well and keeps the
musical character. A repeatable register trend across players suggests a
smooth control mapping to test on fresh material. If even individual fits
miss the same audible feature, investigate the model or the gesture.
If microphone, labels or disagreement dominate, record insufficient
evidence. Log one row per comparison.
The row below illustrates an empty template only.

| Take IDs and split | Revision and settings | Attack ms and band dB | Body peaks Hz and dB | Tail dB/s and floor | Blind choice and trade-off | Decision |
|---|---|---|---|---|---|---|
| C4, E4 development / G4, C5 withheld | Stock vs frozen candidate | Pending | Pending | Pending | Pending | Unrun |

## Would you write music with it?

The musician found the ensembles in the [VCSL preview songs](https://versilian-studios.com/vcsl/)
especially natural and beautiful. They were less sure about individual
instruments. Keep this as a musician's listening impression. The
[publisher-linked playlist](https://soundcloud.com/samulis/sets/vcsl-demos)
displays all rights reserved. The collection's CC0 statement does not
establish rights to the compositions, performances or mixes. No demo
track was selected, copied or analysed.

1. Listen to the full opening four chords of [Pocket orchestra](2026-12-19-acoustic-instrument-listening-review.md#what-makes-pocket-orchestra-sound-like-a-toy),
   12 seconds at 80 BPM. Ask which line draws the ear, whether the
   players seem to respond to one another and whether the musician
   would write with it. Record enjoyment and willingness separately.
2. Keep pitches, parts, timing and seed fixed. Compare the original with
   one change at a time to touch, balance or room. Hear the strings,
   harp and percussion separately, then return to the whole. Ask again
   about repeating attacks and the high violin. A welcome change in
   blend can coexist with poor solo identification.
3. For an acoustic blend comparison, [The Spheres Dataset v1](https://zenodo.org/records/17347681)
   remains conditional on its BY-SA terms. The [study, section III](https://cris.tuni.fi/ws/portalfiles/portal/176041843/The_Spheres_Dataset_Multitrack_Orchestral_Recordings_for_Music_Source_Separation_and_Information_Retrieval.pdf#page=3)
   describes separately recorded parts following references. Ask whether
   a line can be followed through a mix. Reserve claims about spontaneous
   interaction for players recorded together.

Hide identities and counterbalance order. Ask players and composers
separately. Use blind A/B for preference and resemblance to a cleared
target. For discrimination give A, B and a hidden repeat X of one of
them. Ask which it was. Success can reflect the microphone or room.
It does not identify a better instrument. Include repeated controls,
allow uncertain judgements on resemblance and record reasons and times.
Set trial counts from the question and listener variability. Sixteen
attempts alone cannot certify realism.

For each [two-revision run](2026-12-19-acoustic-instrument-listening-review.md#compare-a-later-revision-with-this-baseline)
report the cue, both hashes, unchanged input, control result, individual
metric delta and uncertainty, blind response and any regression. Keep
improved, worse and inconclusive outcomes visible. Recheck a favourite
voice and the complete mix before recommending a new default.

## What may enter LoomDSP

Follow [ADR-0018](../adr/0018-clean-room-module-development.md),
[physical instruments](../design/physical-instruments.md) and
[instrument lab rules 7 and 8](../design/instrument-lab.md#rules).
Design from physical observations, published theory and our own tests.
Keep all instrument sound calculated, including excitation. Bring no
outside recordings, impulse responses, instrument definitions, code,
presets or copied tables into the design. Cite the recording and licence
for any proposed measured setting. This plan adds none.

Under [ADR-0087](../adr/0087-build-from-published-methods-free-of-known-patents.md),
name the method, source and year. Prefer effective methods published
more than 20 years ago. Document checks on newer methods or uncertain
combinations in the spec before merge. Brylie decides. Stop the affected
work on a concern and seek qualified advice or use an older alternative.
Avoid known live patents unless all users receive the necessary licence.
Age, independent implementation and permission to analyse a recording
provide no patent guarantee.
