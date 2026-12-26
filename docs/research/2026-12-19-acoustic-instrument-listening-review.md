# Acoustic instruments under the hands

Listening review, 19 December 2026. Based on `origin/main` at
[`0c19c2b09fde46ef9953595470850f573dbf3564`](https://github.com/brylie/LoomDSP/commit/0c19c2b09fde46ef9953595470850f573dbf3564).
All findings and listening scores apply only to this baseline. Work in
progress on other branches was outside the review.
The experiments below were temporary. They change no patch, reference sound,
specification or decision.

For acoustic comparisons, use the [reference plan](2026-12-19-acoustic-reference-plan.md)
and [source inventory](2026-12-19-acoustic-reference-inventory.csv).
They describe a future listening test. No outside audio informed these scores.

**Two things break the illusion even when the tone is beautiful.** A viola
seems to lose a piece of a held note. A vibraphone forgets a ringing bar as
soon as the player strikes another. Both can sound like faults in playback.
Both happen in offline sound. Fix the way energy carries from one gesture to
the next first. Then listen again to the material of the instrument.

**What to preserve.** The musician would compose with all eight clean
voices in *Eight bells*. They reserved judgement on close acoustic
resemblance where they knew the originals less well. Marimba already
suggested rubber on wood. They liked both nylon and steel guitar in the
[plucked mix](../../patch-library/patches/six-plucked-strings-one-tune.ron)
and found the family fairly well modelled. Keep those core sounds.
Steel can wait for refinement despite its exposed-note score. Address
repeated touch, overlap and release before changing colour. The open Tom
and the rhythm of Shaken groove are also worth keeping.

The [instrument goals](../design/physical-instruments.md) set a demanding
test. Can someone recognise the sound with its name hidden, want to play it,
get a good first note, play it badly on purpose and recover? A spectrogram can
help explain a failed note. It cannot answer that question.

## A short listening route

Play these [library patches](../design/patch-library.md) from the start with
transport running. Listen quietly first. Times are seconds from playback,
including the start of the patch.

1. [Six bowed strings, one tune](../../patch-library/patches/six-bowed-strings-one-tune.ron).
   Listen to the violin's centre, the viola at 4.17, the cello at 7.92 and
   8.33, then the bass at 11.25 and 11.67. Where does a new pitch sound like
   a bow catching? Repeat directly from module 8 before the room.
2. [Vibraphone Motor](../../patch-library/patches/vibraphone-motor.ron) and
   [Eight bells, one tune](https://github.com/brylie/Kudelma/blob/a2441650716628496861987215b74a31c422ba98/patch-library/patches/eight-bells-one-tune.ron).
   Hum a long low note through the next higher strike. Listen for that same
   pitch, even when the room still rings.
3. [Shaken groove](../../patch-library/patches/shaken-groove.ron). Keep the
   first two bars looping. Mute the scraper, then the tambourine, then the
   part labelled Clave. Which change makes the band sound larger?
4. [Pocket orchestra](../../patch-library/patches/pocket-orchestra.ron).
   Enjoy the movement of the players. Then follow the harp alone. The harp
   and both sections have no Velocity cable. The moving violin Speed can
   suggest phrasing even when touch stays fixed.

[Listening order by score](#naturalness-with-the-names-known) ·
[How to repeat the listening](#signals-and-limits-of-the-review) ·
[Bow](#one-bow-three-different-problems) ·
[Bars](#where-the-first-bar-goes) ·
[Strings](#what-resonates-in-the-strings) ·
[Percussion](#how-large-is-the-percussion) ·
[Pocket orchestra](#what-makes-pocket-orchestra-sound-like-a-toy) ·
[First gate](#find-an-instrument-and-play-the-first-gate) ·
[Design proposal](#a-shared-design-for-playing-and-ringing) ·
[Which changes travel](#which-improvements-travel-across-voices) ·
[Tools](#make-the-next-review-repeatable) ·
[Development order](#what-to-try-and-what-to-release)

## Naturalness with the names known

These scores are the reviewer’s judgements of `0c19c2b09`, separate from the
musician’s priorities. They describe resemblance to the named acoustic sound.
They say nothing about musical value. No one took a blind test. Half points
allow ties between the anchors. Read from least to most convincing.

- **1** sounds clearly synthetic.
- **2** suggests the family but the named instrument is hard to believe.
- **3** is identifiable and plausible in some contexts.
- **4** convinces through most examples.
- **5** convinces through varied, exposed playing.

All 31 solo choices and six sections appear once. The short section excerpts
give much weaker evidence than a full performance. Individual bows, slightly
different tuning and beating give a group movement a solo lacks. Sections
also default to Endless. A group can hide the same vowel or a weak attack.
Treat impressions of instruments and traditions unfamiliar to the reviewer
as questions for their players, especially about touch, ornament and names.

| Score | Voice | Deciding cue | First musical test to try |
|---:|---|---|---|
| 1.0 | Güiro | A pitched grunt dominates the rhythm | Shape scrape speed through the long stroke and keep the two short answers |
| 1.5 | Vibraphone | A plain ping replaces the previous bar | Sustain the low bar through a rising fifth with the motor on |
| 1.5 | Kalimba | Rounded plip with little thumb or box | Separate tine release from a short box response in alternating thumbs |
| 1.5 | Bass drum | Deep tone with little sense of a mallet | Play a concert roll into a damped stop, then test a separate kit voice |
| 1.5 | Violin solo | Thin, pinched, sometimes like a horn | Keep the bow constant across strings and compare body decays |
| 1.5 | Double bass solo | A slow catch can swallow the note | Compare joined and detached low E to C at the tune's tempo |
| 2.0 | Glockenspiel | The whistle loses its predecessor | Keep the low metal ringing through an octave before adding more attack |
| 2.0 | Celesta | A plain chime with little felt | Compare soft and accented two-note figures with a short felt contact |
| 2.0 | Harp | A narrow, reedy centre | Let the chord ring under the melody, then check strong partials by register |
| 2.0 | Kora | Too easily heard as the other plucks | Have a player test independent strings and alternating hands |
| 2.0 | Timpani | Clear pitch but little impact | Test a short felt onset in a rising roll and retain the pitched bloom |
| 2.0 | Tom | Appealing open bend, little kit stick | Preserve the open sound and compare a damped fill with stick contact |
| 2.0 | Hand drum | Pitched pop repeats too neatly | Link slap brightness and stopping time in alternating open and closed hits |
| 2.0 | Maracas | A clipped pair for each gate | Compare softer return strokes in swung eighths |
| 2.0 | Viola solo | One key can sound twice | Unload the bow at the end of travel on a long C |
| 2.0 | Cello solo | A brassy edge catches at pitch changes | Ease the weight through E3 to C3 and keep the low core |
| 2.0 | Viola da gamba solo | Compact cello-like vowel | Compare decay across strings and test the C4 catch with a viol player |
| 2.0 | Erhu solo | Focused tone interrupted by turns | Keep the focus and test a player's slides across bow changes |
| 2.0 | Double bass section | Spread adds size but attacks still labour | Align the low pulse while allowing individual bows to settle |
| 2.0 | Erhu section | Several players share the same narrow colour | Ask players to compare individual slide timing against unison |
| 2.5 | Singing bowl | Lovely swell, little sense of rim contact | Compare a glancing strike into the long beat |
| 2.5 | Steel guitar | Clear edge, very uniform pick | Alternate release speed in repeated notes on one string |
| 2.5 | Lute | Soft guitar resemblance | Try quicker upper decay in a light repeated figure |
| 2.5 | Koto | Firm bite, little change after release | Test varied attack angle and deliberate bends with a player |
| 2.5 | Frame drum | Hollow tuned knock | Alternate rim and palm with active damping |
| 2.5 | Shaker | A hiss bounded too closely by the gate | Carry bead motion between weak throws |
| 2.5 | Tambourine | Distinct palm with glassy jingles | Stagger jingle decays behind the backbeat |
| 2.5 | Violin section | Lovely motion around a common vowel | Vary vibrato entry by phrase and check for thinness in unison |
| 2.5 | Cello section | More depth but a shared brass edge | Stagger weight recovery on a slurred descent |
| 2.5 | Viola da gamba section | Group motion helps more than body identity | Compare distinct body widths under a slow unison release |
| 3.0 | Xylophone | Woody tick, glassy as a high clave | Vary hard upper modes in a soft roll and audition a different clave sound |
| 3.0 | Snare drum | Crisp threshold rattle | Retain it through ghost notes with a little more head audible |
| 3.0 | Sleigh bells | Lively bright motion | Keep the scatter and soften only light shakes |
| 3.0 | Viola section | Convincing beating on a held note | Preserve the motion and compare individual endings |
| 3.5 | Marimba | Convincing soft rubber on wood | Keep this touch and compare a harder mallet in the upper register |
| 3.5 | Nylon guitar | Warm and useful, bright on particular notes | Compare the same note on two strings before changing its tone |
| 3.5 | Tubular bells | Complex, recognisable clang | Keep the late beating across the next strike |

## Signals and limits of the review

The listening and analysis were AI-assisted. Reviewers knew the identities.
The review covered excerpts from the six implemented
[acoustic modules](../product/module-catalogue/acoustic-instruments.md)
and 17 library examples using them. The review previews were mono at
24 kHz. Treat stereo placement, the deepest bass on small speakers and the
very top octave with care. Measurements used the original 48 kHz signals.
No outside performances served as comparison sounds. The review reels,
temporary probes and experimental settings are local listening aids. Only
the named library patches are part of the project.

**Dry keyboard recipe.** In a fresh patch use one [MIDI Note](../modules/core.io.midi-note.md)
voice in Legato, Gate and Velocity into the instrument, Pitch too except for
drums and shakers. Use its default settings apart from Instrument, then
Audio Out. Play channel 1, equal temperament, A4 at 440 Hz, C4 at MIDI 60.
The offline driver used 256-frame blocks, left output and Low latency safety.
For the individual listening clips each peak was scaled to 0.68. Compare
dynamics within a clip. Use unscaled floats for levels.

| Start in ms | Key relative to home in semitones | Velocity | Gate in ms |
|---:|---:|---:|---:|
| 100 | 0 | 45 | 190 |
| 700 | 0 | 115 | 190 |
| 1300 | 0 | 115 | 190 |
| 1900 | +7 | 85 | 320 |
| 2500 | 0 | 110 | 420, or 4000 for bows |

Home notes in instrument menu order were 60, 72, 65, 84, 60, 55, 67, 72
for bars, 55, 55, 60, 60, 62, 60 for plucks, and 67, 60, 48, 36, 50, 67
for bows. The default group was eight violas on 60. Each section also played
its corresponding solo key at 100 ms for 840 ms at velocity 95 and five
semitones higher at 1060 ms for 570 ms at 75. Unpatched drum Pitch uses
each skin's own note. The MIDI key cannot tune it in this setup.

**Check the player's route before judging the algorithm.** Hold C4 from
100 to 700 ms and start G4 at 500 ms. In mono Legato the gate stays up.
The marimba keeps C4 and nylon bends without a fresh pluck. Retrigger
restores the attack. It cannot give two independent tails. With Let ring
On, changing one isolated gate from 190 to 950 ms left the tested bars and
plucks identical. Off damped them. CC1 by itself left the plain renders
unchanged. Explicit MIDI Controller modulation worked. Offer a mapped
keyboard example with an audible purpose for the wheel.

Library examples used stereo CLI renders at 48 kHz, block 128, safety Off.
Safety Off still fades in and clips at the final output. No example in the
review exceeded 0.84 peak. For control traces and subtraction we bypassed
the DC blocker and limiter and checked the relevant range. The opening fade
can corrupt a control read as audio. A proper trace should precede it.

## One bow, three different problems

### A turn that sounds like a buffer underrun

The musician located this in *Six short pairs*, a settings comparison made
for the review. The viola starts 19.2 s into that reel. Subtract 19.2 to
rebuild just its 2.4 s passage from rest. The second version in the old
reel changed several controls. The new comparison below isolates pressure
relief on the same finite bow.

| Gate in reel seconds | MIDI key / velocity | Extra turn inside gate (s) | Original minimum (s) | Drop in dB, original → trial |
|---|---|---:|---:|---:|
| 19.30–19.52 | 60 / 60 | none | | |
| 19.70–19.94 | 60 / 115 | 19.858 | 19.875 | 32 → 7 |
| 20.10–20.36 | 67 / 96 | 20.243 | 20.252 | 28 → 6 |
| 20.50–21.20 | 60 / 110 | 20.647 | 20.664 | 34 → 6 |

The rests between gates belong to the music. The minima fall inside held
keys. For each extra turn take the quietest 10 ms RMS window fully inside
35 ms either side, stepping one sample. Report the window centre and the
drop from RMS 65 to 35 ms before the turn. The stock replay matched the
original dry float passage exactly.

Two events interact. A fresh detached stroke changes direction even after
a rest. The bow keeps its place. With little travel left the arm reverses
again almost immediately. In the five-gate recipe the second stroke turns
at 0.7002 and 0.8158 s. The last starts back at 2.5001, reaches an end
at 2.6899 and turns again at 6.4848. Lengthening the preceding gate by
200 ms moved the dip near 2.70 to 2.86 s. The [bow rules 10–12](../design/bowed-string.md)
anticipate turns and a drop in level. The size of the hole is a musical
problem even when every trigger is correct.

**Isolate a real turn.** From rest, hold MIDI 60 at 110 from 0.1 to 8.1 s
on the default viola. The first turn arrives at sample 187149 counting from
zero, 3.89894 s. No new gate. Within 100 ms either side no output sample
equals zero. The smallest magnitude is 0.0000011, far above subnormal
range. The largest adjacent step is 0.0281 compared with 0.0280 in the
preceding 200 ms. The offline result points to an amplitude collapse.
There is no sign here of a device underrun, hard reset or new discontinuity.

Follow [velocity into Speed](../../crates/kudelma-modules/src/acoustic/bowing.rs),
[the arm's travel](../../crates/kudelma-dsp/src/bowed/arm.rs) and
[the string and friction](../../crates/kudelma-dsp/src/bowed.rs) around
`under_bow` and the call to `arm.tick`. The arm slows under acceleration
limits. The larger of requested and actual speed still informs force.
Contact remains down, grip reaches one, level stays at 0.07122 and the
string's retention factor at 0.98445. The hair holds the string close to
still. A slow push survives while the periodic bridge motion nearly
vanishes. Both paths through [the body](../../crates/kudelma-dsp/src/bowed/wood.rs)
cut the slow component. The filter keeps running.

**Temporary trial.** On an automatic travel reversal with contact down,
multiply the force at contact by
`clamp(2 × abs(actual speed) / max(abs(requested speed), 0.00001) − 1, 0, 1)`.
Start when the travel direction target flips. End at key release or when
speed recovers to 99.99% of target magnitude. The existing string coasts
through the centre and the bow catches it again. Keep the two travelling
waves, body, losses, gain and arm. Bow position and Turn samples matched
the original throughout. The following trace uses identical gain. Force is
in model units, speed is instantaneous, and audio is 10 ms centred RMS.

| Offset from turn (ms) | Speed (m/s) | Force original → trial | Original (dBFS) | Trial (dBFS) |
|---:|---:|---:|---:|---:|
| −50 | 0.173 | 2.91 → 2.91 | −24.6 | −24.6 |
| −10 | 0.044 | 2.91 → 0 | −34.9 | −26.9 |
| 0 | −0.001 | 2.91 → 0 | −48.7 | −27.6 |
| 10 | −0.046 | 2.91 → 0 | −56.1 | −27.9 |
| 20 | −0.091 | 2.91 → 0.15 | −39.1 | −28.7 |
| 50 | −0.173 | 2.91 → 2.91 | −25.1 | −28.5 |

The change sounded like a small inflection. Searching all windows gives a
34.5 to 6.7 dB reduction in dip depth and 36.4 to 7.0 at the 2.690 s
turn in the five-gate test. For these longer notes compare against 90 to
50 ms before the turn. Slide by one sample, use the longer of 10 ms and
two periods, search within 16 periods either side, capped at 100 ms before
and 125 ms after. At 0.8–0.9 s after key-up C4 was near −79 dBFS in both.

First turns on violin E5, cello C3 and bass C2 also improved on this measure.
The bass peak in the search interval rose from 0.149 to 0.175. The trial's
settled pitch was within 1.1 cents of target across these notes and viola
C4 and G3. Use a Hann window 250–450 ms after each first turn, a
262144-point FFT and parabolic interpolation of the magnitude peak near
the fundamental. A six-cycle phase estimate briefly went about 97 cents flat on
viola G3 in the trial. Changing amplitude and weak periodicity make such
estimates uncertain. Listen for a scoop and vary the arrival phase before
accepting any curve. This test establishes a direction for work. Endless
removes the diagnostic event and cannot validate a better turn.

### The second note in every dry clip

Yes, a string can go on vibrating as the bow changes direction. The bow can
also take energy out. Aim for a perceptible exchange of strokes through a
continuous note, with a different result when the player deliberately
separates or damps it. Test that distinction on the five-gate recipe.
Leave the first, softer note in place. The second gate lasts from 700 to
890 ms. The table excludes the initial attack by searching from 760 to
890 ms for the quietest complete 10 ms window at one-sample steps.
These are unscaled Low latency outputs. Turn times come from a separate
control pass. The first direction changes around 700 ms are omitted.

| Voice / MIDI | Further Turn (ms) | Minimum centre (ms) | Default (dBFS) | Endless (dBFS) |
|---|---:|---:|---:|---:|
| Violin / 67 | 801.9 | 811.3 | −55.5 | −25.7 |
| Viola / 60 | 815.8 | 832.8 | −59.9 | −25.9 |
| Cello / 48 | 856.4 | 873.5 | −56.5 | −28.0 |
| Double bass / 36 | none | 776.4 | −67.6 | −67.6 |
| Viola da gamba / 50 | 847.8 | 882.2 | −59.5 | −27.3 |
| Erhu / 67 | 801.9 | 811.5 | −56.1 | −26.4 |
| Eight violas / 60 | no Turn port | 765.0 | −35.0 | same default |

Five losses coincide with travel. The gamba and cello have little time
left to recover. The bass needs a different test. It starts very near the
end, the requested direction flips back immediately, and speed stays
positive after starting from rest. It is still accelerating at 800 ms.
The old ring dies under high grip before the new stroke speaks. Both
settings give identical samples in the search interval. Even the pressure
trial acts on this start because it follows the direction target. Separate
that case from a real speed crossing in the next experiment.

The author recalls removing rebowing from the default section because of
these cutouts. The current [section](../../crates/kudelma-dsp/src/bowed/section.rs)
uses individual players. Its module still offers Turns. Hold eight violas
on C4 at 110 from 0.1 to 8.9 s. With Turns a group of little catches
interrupts the movement around 3.7–4.5 s. The quietest 25 ms RMS from
0.5 to 8.8 s, stepping 5 ms, was −36.4 dBFS against −36.6 for Endless.
An overall minimum misses the texture. Require a long finite section to
rebow independently without a row of pops, and a deliberate common
direction change to sound together when asked. Retain the Endless option.

### Sandpaper at a change of note

In *Six bowed strings* the rasp survived bypassing the room. The viola D4
at 4.167 s meets an end turn 79 ms later. The cello E3 and C3 at 7.917
and 8.333 s take 33 and 34 ms to reverse. The double bass E2 and C2 at
11.250 and 11.667 s take 84 and 93 ms. Listen also to gamba C4 at 15.0 s.
The closely spaced notes have only about 33 ms off. In the cello and bass
examples the old arm is still moving at 0.084–0.121 m/s when pressure
returns with the new pitch. This is a different problem from losing a
sustained note at the end of travel.

| Dry bass E2, first 383 ms | Turns | Endless |
|---|---:|---:|
| Hair 40% | −11.0 dB | −20.4 dB |
| Hair off | −10.9 dB | −20.6 dB |

For each window compare the waveform to itself delayed by one nominal
period rounded to samples. Divide the summed squared differences by the
summed squares of both aligned slices, then take 10 log10. Windows span
four periods or 20 ms, whichever is longer, with a 5 ms hop. More negative
means more repetition. Pitch motion also raises the difference. It measures
neither beauty nor bow noise directly.

Legato technique with finite travel and stock Hair gave −25.8 dB and a
less abrasive join, at the price of changing the articulation. Removing
Hair alone made the cello C3 less regular, from −15.7 to −2.5 dB. The
results implicate the way pressure, pitch and direction meet during
stick and slip. Keep deliberate bite available. Test an early easing of
weight when the old direction opposes the new stroke, then catch the new
pitch without waiting to deliver the gate. Check short rests, slurs,
accented separate bows and a deliberately overpressed stroke followed by
a clean one. Do not turn every passage into legato.

### Pressure that feels frozen

At fixed MIDI velocity the Speed multiplier stays fixed. Weight and contact
point can remain unchanged indefinitely. For the dry five-gate C4, the
range of consecutive 50 ms RMS levels from 3 to 6 s was 0.30 dB with Turns,
0.14 dB with Endless and 10.05 dB for the eight violas. Group beating
accounts for movement a solo cannot borrow.

In a temporary C4 hold at 110, keep the same pitch and three-second gate.
Interpolate each change with `3t² − 2t³` over the indicated interval,
holding between changes. Position here is the fraction of string length
from the bridge. Multiply speed by 110/127.

| Age since note-on (s) | Weight | Position | Speed before velocity (m/s) |
|---|---:|---:|---:|
| 0–0.04 | 0.40 | 0.100 | 0.200 |
| Settle by 0.36 | 0.32 | 0.116 | 0.164 |
| Lean in from 0.50 to 1.76 | 0.44 | 0.087 | 0.231 |
| Ease from 1.86 to 3.00 | 0.28 | 0.118 | 0.124 |

The shaped sound fell 3.5 dB between the 100 ms windows starting 1.7 and
2.9 s after onset. The flat one barely changed. Matched for whole-clip
RMS, the phrase had more direction without obvious extra scratch. Its
vowel changed little. The trial knew when the note would end. On a live
keyboard, let the initial effort settle and start the release at key-up.
Make the support optional and let a player's continuous movement take over.

The musician also preferred the wheel but still heard scratch or a muffled
horn. For a separate wheel test use Endless, Speed 0.145, C4 at 92 and a
CC1 rise from 0 to 115 and back over 1.6 s. Send it to Speed, Weight and
Position at modulation depths +0.12, +0.10 and −0.10. Around the crest,
140 ms RMS rose 2.6 dB against the unmoved control. Phrasing helps, while
the body still deserves its own test.

## Where the first bar goes

The musician caught the jump in the vibraphone and glockenspiel. The
original jump is seven semitones. Both a fifth and an octave expose the
same problem.

**A subtraction test.** With Let ring On and safety Off, play a first
note at 100 ms, velocity 115 for 190 ms. Strike the same pitch, a fifth
or an octave above at 700 ms, velocity 85 for 320 ms. Render the first
alone, the second alone at its original time, and both on one voice.
Subtract the second alone from the pair. For a control sum the two
independent voices at unity gain before listening attenuation. This
isolates allocation from any MIDI voice-stealing policy.

| Instrument | First MIDI key | First alone, RMS 720–920 ms (dBFS) |
|---|---:|---:|
| Marimba | 60 | −47.5 |
| Xylophone | 72 | −79.8 |
| Vibraphone | 60 | −29.2 |
| Glockenspiel | 79 | −28.7 |
| Tubular bells | 60 | −29.5 |
| Singing bowl | 55 | −28.0 |
| Kalimba | 67 | −51.6 |
| Celesta | 72 | −32.6 |

- **All eight lose the old pitch.** For both upward jumps the subtraction
  gave exactly zero from 720 ms through the end at 2 s. The same happened
  from 1.920 to 2 s on replaying the original dry sequence up to its fourth
  strike. Long rings make the loss obvious. The xylophone has little left.
- **All eight damp a same-pitch restrike.** The residual measured 5.86–6.06
  dB below the first alone in the table window, close to half amplitude.
  First-only renders with 190 and 950 ms gates matched. With independent
  voices the low note continues plainly under the high one.
- [The module](../../crates/kudelma-modules/src/acoustic/bars.rs) latches pitch
  on a rising edge. [Solid's turn_to](../../crates/kudelma-dsp/src/solids.rs)
  stops the old modal bank on pitch change. [Parting](../../crates/kudelma-dsp/src/share.rs)
  fades the last sample with a 1 ms time constant. That prevents a step but
  carries no oscillation. The [mallet](../../crates/kudelma-dsp/src/ring.rs)
  takes energy from a restruck bar. These are different operations.

Vibraphone Motor sends one Markov Pitch and Gate to one instrument.
Eight bells sends one lane and switches Instrument, then adds a room.
Neither assigns a distinct bar to each pitch. A quick demonstration can
alternate independent lanes and sum them. Increasing keyboard polyphony
can help when notes overlap, but check actual reuse after key-up.
The lasting solution should remember which physical bar is sounding.
Test the [Let ring promise](../design/bars-and-bells.md) across a melody.

**Preserve the soft mallet.** On the marimba's second C4 about 99.84% of
the first 100 ms of Hann-windowed spectral power lay within 30 Hz of the
largest bin, with bins 10 Hz apart. The reviewer wanted more contact. The
musician heard rubber on wood. Purity is a cue to investigate, with no
intrinsic penalty. Try a short hard contact only for the corresponding
choice of mallet. [Freed (1990)](https://pubmed.ncbi.nlm.nih.gov/2299041/)
studied perceived mallet hardness on metal objects. It motivates comparing
attacks but supplies no target for a wooden bar.

## What resonates in the strings

The musician heard too little neck and body across the strings, especially
the violin. The radiating sound can feel thin even with many resonances.

**Bows.** The string has travelling waves and losses. The nut and bridge
terminate waves. The body is a one-way cascade after the string. No
independent moving neck or bridge returns that body's response to the
string. The violin in [wood.rs](../../crates/kudelma-dsp/src/bowed/wood.rs)
has cuts at 150 and 5500 Hz. Even the direct path has the low cut. Its
peaks and dip are below. Higher Q means a narrower band. The source
distinguishes observed frequencies from chosen widths, gains and cuts.
Several instruments reuse similar patterns. Pitch-dependent level
compensation can temper peaks.

| Frequency (Hz) | Stock gain (dB) / Q | Trial gain (dB) / Q |
|---:|---:|---:|
| 275 | +8 / 4 | +9 / 7 |
| 405 | +6 / 6 | +4 / 8 |
| 460 | +8 / 6 | +6 / 9 |
| 620 | −8 / 4 | −2 / 3 |
| 816 | +5 / 5 | +6 / 3 |
| 2300 | +6 / 1 | +4 / 1.3 |

Feed a unit impulse then silence to the mixed filter at Body 80%. Divide
energy remaining after 20 or 50 ms by total energy through 200 ms. Stock
gave −39 and −77 dB. The trial gave −32 and −52 dB. This describes the
filter alone. With identical Endless bow travel across MIDI 55, 62, 67,
72 and 76 the trial sounded less pinched. The hollow horn quality remained.
Turning Body up alone helped unevenly. Check the compensation and the
incoming bridge signal separately before adding another resonator.

[Woodhouse (2005)](https://euphonics.org/wp-content/uploads/2022/03/BridgeHill.pdf)
examines the interaction of bridge and body around a broad high-frequency
feature. [Gough's violin supplement](https://acousticstoday.org/supplementary-text-violinacoustics-colin-e-gough/)
describes how the neck and fingerboard participate in vibration. These
observations justify listening for coupling. They do not prove that a
missing neck mode causes this particular vowel. First compare measured
widths, decay and a persistent, lightly driven body against the current
cascade. Compare adjacent notes through a resonance and the sound just
after the hand stops.

**Plucks.** [Plucked String](../../crates/kudelma-dsp/src/plucks.rs) places a
24-mode body in the excitation before two directions of string motion.
Nylon has six specified modes and seeded higher ones. The finger lands for
2 ms and the bank stops at release into the new pluck. No common body
keeps ringing across separate voices. Aligned first 100 ms Pearson
correlations of the two velocity-115 attacks were 0.9996–0.9999 across
the six plucks. Yet nylon rose 8.4 dB over the first 80 ms between fresh
45 and 115 attacks. Touch works. Try changing the place and release of
alternate strokes deliberately, retaining reproducibility.

**A useful control.** The musician liked the change of colour in
[Moving hand](../../patch-library/patches/moving-hand.ron). The Markov
source drives Pitch and Gate on the default nylon guitar. Velocity stays
at 1. The Hand LFO moves Position at 0.1 Hz with depth 0.5. Nail moves
Hardness at 0.03 Hz with depth 0.3. Compare the same sequence with each
assignment disabled in turn. This is a useful range to preserve and put
under the player's fingers.

### Is one nylon string too bright?

The musician found nylon quite good and suspected particular strings.
[The string choice](../../crates/kudelma-dsp/src/plucks.rs) in `Kind::string`
uses the highest open string at or below the note with a small tolerance,
shortening it for stopped notes. A chromatic scale changes both pitch and
string. To separate them, play each MIDI key 40–83 from rest at 45, 80 and
115, normal technique, usual hardness, Body 75%, free ring, physical
pluck fractions 0.10, 0.18 and 0.27. At each new open note also force the
previous string in `Plucked::tune` in isolation, using its length times
open Hz divided by played Hz. Hold the loudness calibration fixed. This
alternate fingering was a test hook, unavailable on the panel.

Measure the share of power above 2 kHz in dB over the first 80 ms and
again at 200–280 ms. Use a squared cosine taper on the final 2 ms and a
16384-point real FFT at 48 kHz. Values below use velocity 80 and place
0.18. Positive differences mean more upper energy on the new string.

| Boundary | Attack at boundary (dB) | Change from semitone below (dB) | Same pitch, new minus lower string (dB) | Same pitch in decay (dB) |
|---|---:|---:|---:|---:|
| A2 / 45 | −30.7 | +2.5 | +0.5 | +1.0 |
| D3 / 50 | −25.3 | +4.4 | +0.2 | +0.6 |
| G3 / 55 | −31.4 | −3.4 | −0.6 | −2.3 |
| B3 / 59 | −23.4 | +0.8 | −0.1 | −3.8 |
| E4 / 64 | −19.9 | +2.7 | +0.2 | +1.1 |

At usual place, changing only string shifted the attack by less than
0.7 dB across all three velocities. Changing place from 0.18 to 0.10 at
80 gave a median absolute change of 3.8 dB across the scale. The effect
can go either way. B3 deserves a decay comparison. D3 and E4 deserve
a slow three-note approach from below. A fixed band counts different
harmonics at different pitches, and body peaks can change the denominator.
Repeat with harmonic envelopes, matched level and a guitarist choosing
fingerings. Keep the warm baseline. A blanket treble cut risks dulling
already successful notes.

## How large is the percussion?

### Shaken groove

The musician loved the rhythm and heard little glass or plastic objects
and a duck-like grunt. Their target is the warmth of a relaxed drum
circle. That describes the feeling they want from a new voicing. Keep
the original swung pattern and its musical idiom intact. Let the hand
drum carry the pulse, with the scrape and dry grains behind it. Listen
for a whole cycle without a grunt or a distracting crystal clink.

Settings contribute. At 100 BPM and 58% swing take
the first 4.8 s. Keep gates, notes, velocity lanes and seeds unchanged.
Render the original, disconnect only module 7's output, and isolate it
through the same mixers. Before encoding, original minus muted minus solo
had a maximum absolute error below 0.00000004 on the left channel.
**The grunt is the güiro.** The five solos point to tambourine jingles
and the high xylophone labelled Clave for much of the clink. The latter is
a way of playing a rhythm with a bar, with no dedicated clave model.

In [shaken.rs](../../crates/kudelma-dsp/src/shaken.rs) a gate moves the stick
over 0.25 m. At steady speed 0.6 m/s with 5 mm spacing there are 120
crossings per second. Varying hit strength leaves a very regular pulse.
The maracas add 45% of the original throw at gate-off. A pair of strokes
is part of this rhythm. Preserve the swing as the hand and settling change.

An existing-control trial gave larger, softer sounds. These are raw patch
values on the indicated modules. Leave unlisted values as in the patch.

| Part | Trial settings |
|---|---|
| 5 Maracas | Size 1.36, Settling 1.65, Hardness 0.27, Beads 0.61, Ring 0.88 |
| 6 Tambourine | Size 1.34, Hardness 0.26, Ring 0.62, Beads 0.46, Settling 1.2 |
| 7 Güiro | Size 1.22, Hardness 0.23, Stroke 0.42 m/s, Notches 6.7 mm, Ring 0.56 |
| 9 Xylophone | Hardness 0.27, Position 0.68, Ring 0.22 |
| 10 Hand drum | Hardness 0.62, Ring 1.2, Damp 0.06 |
| 11 Shakers mixer | Levels 1–3 at 1.6, 0.75, 0.17 |
| 12 All mixer | Levels 2–3 at 0.47, 1.12 |

Across the whole excerpt the Hann-windowed power centroid fell from
2927 to 1575 Hz and raw RMS from −28.1 to −29.6 dBFS. At matched RMS
the clink receded. The clave still sounded synthetic. The trial changes
both tone and balance. It falls short of that warm target. Next hold mixer levels still and change each
instrument separately. Turning the güiro down alone from 0.45 to 0.14
made room but left the buzz.

### Which drum did the musician mean?

The musician likes the Tom and likened it to a medicine drum. That is a
listening analogy. It makes no claim about origin, community or ceremony.
Keep this open voice. A kit fill needs a more obvious stick and a short,
falling head sound. The [skin model](../../crates/kudelma-dsp/src/skins.rs)
already has short upper modes and a downward bend. Tom's Pitch drop scales
the excursion. Its 75 ms fall constant stays fixed.

A kit trial used Hardness 0.95, Position 0.29, Ring 0.68, Damp 0.05 and
Pitch drop 1.28. Send CC1 to Position with depth +0.15, 60 ms before each
120 ms hit. Try starts in ms of 100, 680, 1220, 1710, 1900, 2090 and
2720, velocities 80, 119, 119, 65, 92, 124 and 109, CC values 40, 70,
8, 112, 44, 80 and 66. Leave Pitch open. At matched RMS the fall was more
definite and the body shorter. The dry wooden tap remained weak.

**The current Bass drum is a concert drum.** The source for `BASS_DRUM`
specifies a 90 cm concert bass drum after Fletcher and Bassett (1978),
40 Hz usual note, 15 s first-mode ring parameter and 370 ms fall constant.
The [drum design](../design/drum.md) groups skins by how they work. Its
menu gives no clue about the intended ensemble. A kick is the kit bass
drum. Name the present voice Concert bass drum and explore Kick as a
distinct playing setup on the same skin, air and contact building blocks.
Only the present sound was scored.

- For concert playing, test a soft mallet bloom, loud separated blows and
  a roll into a hand stop. Preserve the large head's long response.
- For kit playing, compare a pedal beater bouncing clear with one buried
  against the head, then change muffling. Ask if quiet doubles read under
  the snare without losing bass weight. Gate-off currently does nothing
  on drums. A held beater needs an explicit contact or release rule.

For isolated 115 strokes, the 80 ms upper-band test used on nylon, here
including an extra 2 ms of pre-roll, gave Tom −58.8 dB, Bass drum −69.5
and Snare −3.8. The wires make the snare a poor target for other drums.
Test a short strike driving the existing upper modes before adding new
ones. Preserve the snare threshold and compare Snares 0.60 and 0.32 for
how much head comes through.

### The bright sound in Six drums and sleigh bells

The musician liked the otherworldly drums and found this one of the
more interesting mixes. The bells sounded artificial enough to suggest a
tambourine. In [this patch](../../patch-library/patches/six-drums-and-sleigh-bells.ron)
modules 6–11 are bass drum, snare, tom, timpani, frame and hand drum.
Module 12 is Shaker. **Module 13 is Sleigh bells.** There is no tambourine.
Solo 13 through mixer 15 and the original room, then mute just 13.
The bright, glassy clusters follow the bells. Over 12 s the two stereo
passes summed back to the full mix within 0.0000006 peak error. The
remaining groove keeps its interesting shape. Preserve that independence
of rhythm while testing a softer bell touch.

## What makes Pocket orchestra sound like a toy?

The musician identified this featured example as the source of the
plastic, General MIDI soundfont impression. The sound is calculated.
The comparison is about hearing the same gesture over and over. The
musician could also mistake the high violin in library mixes for a
saxophone. That is a family recognition problem to test in the high
register, even if a low note sounds convincing.

At 80 BPM play the first 12 s, four chords. In the
[patch wiring](../../patch-library/patches/pocket-orchestra.ron), module 4
drives both three violin parts of four players each and the six-voice harp
arpeggiator. The four cellos and timpani get the same root line down
two octaves. Only timpani and tambourine have Velocity cables. Tubular
bells, harp and both sections receive 1.0. The violins have Legato and
a shared 0.083 Hz modulation of Speed at depth 0.09.

For three passes keep just the inputs from 18 and 13, then 19, then
15–17 into mixers 20 and 21. Leave mixer 20 feeding 21 and preserve
the room. The stereo sum of these groups reproduced the original within
0.0000006 maximum sample error. Pooling channels and time, RMS was
−18.7 dBFS for bowed strings, −22.9 for harp and −26.8 for percussion.
The bowed group alone has that brassy vowel, especially when all parts
change together at 3 s. The harp alone has a very even line of rounded
attacks. The glitter on top belongs partly to the percussion. The mix
makes the regularity easy to hear.

**Same score, different touch.** A temporary variant retained all pitches,
chord shapes, gates, timing, panning and room settings. Use raw values.

| Part | Changes to audition |
|---|---|
| Harp | On module 6 use the unused third Value row, eight active eighths at 0.94, 0.64, 0.73, 0.82, 0.89, 0.69, 0.76, 0.58. Cable value3 to 14 Velocity. Position 0.57 and Hardness 0.43. |
| Cellos | On module 5 add a third Value row, four active bars at 0.84, 0.73, 0.95, 0.78. Cable value3 to 13 Velocity. |
| Violins | Set 12 Speed 0.183, Weight 0.36, Position 0.116, Vibrato 9 cents. Use module 8 depths +0.048, +0.023, −0.035 on Speed, Weight, Position. |
| Balance | Set inputs 1–3 of 20 to 0.78, 1.38, 0.97 and of 21 to 1.48, 0.75, 0.78. |

Raw RMS changed from −17.0 to −18.8 dBFS. At equal whole-take RMS the
harp had a little more lift and the jingle sat back. The improvement was
modest. The common vowel, simultaneous chord changes and precise pluck
grid still gave a keyboard impression. This combined trial cannot assign
the benefit to one control. Next audition balance alone, then touch alone,
then independent phrase shapes. Keep this as an honest example of what
25 voices can do together. For a first demonstration of acoustic realism,
also let the listener hear a single exposed player and the handoffs.

### A modulation study has a different job

The musician found the sweeping vowel in
[Arm on an LFO](../../patch-library/patches/arm-on-an-lfo.ron) especially
disruptive, like a phaser or a moving formant. There is no phaser,
formant filter or reverb module in the path. A 0.25 Hz triangle drives
Arm on an ungated C2 cello. A 0.07 Hz sine moves its Position at depth
0.25. A 0.125 Hz square gates four violas on G3. They use the section's
Endless default, despite the patch comment about automatic turns.
Both sources go straight through a mixer to Audio Out. Try fixing
Position, then solo the cello to separate the changing contact point from
the periodic changes of direction and the group beating. Present this
as a way to explore modulation. Lead an acoustic showcase with a phrase
whose motion a musician would choose.

## Find an instrument and play the first gate

A musician who searches for güiro should be able to add it, connect a gate
and hear a hand scraping a surface. They should not need a lesson in notch
spacing. This is the strongest reason to distinguish a named instrument
from the family of algorithms it uses.

The [module browser](../design/module-browser.md) and its
[implementation](../../crates/kudelma-app/src/browser.rs) search module names,
IDs, categories, families and descriptions. Individual selector values do
not get their own rows. The [descriptor](../../crates/kudelma-core/src/descriptor.rs)
has static ports, parameters and a panel. There is already useful
[conditional visibility](../adr/0030-panels-hide-controls-a-mode-does-not-use.md).
The [scraper](../../crates/kudelma-modules/src/acoustic/shaker.rs) can show
Notches and Stroke where the shaker shows Beads and Settling. The
[drum](../../crates/kudelma-modules/src/acoustic/drum.rs) reserves wire controls
for Snare. Relative controls can already mean a different physical contact
at the same knob position.

| Decision | One selector per family | Separate named module types | Named starting points on shared DSP |
|---|---|---|---|
| First sound | Often requires finding the right choice | Each type opens ready | Search the name and insert the voiced setup |
| Authentic controls | Hide irrelevant controls, keep common meanings | Any ports, units and techniques | Show a small surface, add a wrapper if meanings differ |
| Change while playing | Modulate Instrument with existing timing rules | Replace or route another type | Change exposed controls live, keep family switching in expert view |
| Saved identity | Family ID plus choice | Distinct type ID | Save concrete values and wiring, keep the entry name as context |
| Discovery | Compact but requires knowing the family | Many results, easy exact names | Group by family, find by instrument and playing role |
| Expression | Broad modulation, few tailored mappings | Can specialise every mapping | Include a useful gesture, allow direct control and editing |
| Test burden | Test every choice and transition | Contract and help tests for each type | Common algorithm tests plus first-gate and recall tests per entry |
| Cost | One chosen model per voice | Can share code, more descriptors and upkeep | Only inserted parts run, measure extra gesture and voice costs |

**Recommendation to prototype.** Group browsing by family and make each
instrument individually addable. Search should distinguish Concert bass
drum, Kick and the expert Drum entry. Keep the existing expert selectors
for patches like Eight bells. Adding an instrument is a deliberate setup
action. Modulating Instrument during a performance must never silently
load a preset, move other controls or erase assignments.

1. For a change of **values only**, compare two named variants of the same
   module. An insertion preset could set Instrument, tuning, controls and
   label in one undoable edit. This needs new browser entries, search
   ranking and a defined reset action. A user preset list is outside the
   current browser scope. Keep actual values in the patch so a changed
   catalogue cannot rewrite a saved performance.
2. For **wiring or a smaller panel**, prototype a copied
   [built-in sub-patch](../design/sub-patches.md#built-in-abstractions-agreed-2026-11-14)
   with exposed ports, gesture controls and optional wheel input. A user
   can save variants in their own library. The public patch library opens
   whole examples. It solves a different task from adding one voice.
   Avoid a Select full of running instruments just to name one. Built-in
   copies, linked user items and saved groups have different recall rules.
3. For **different signal meanings or state**, consider a dedicated module
   descriptor and thin wrapper sharing the family algorithms. A pedal
   governing independent bars or a beater remaining on a head needs
   behaviour that a renamed knob alone cannot supply. A new type requires
   catalogue and design agreement, help, panel and accessibility checks,
   modulation, reset and state-copy tests. Do not fork the solver.

Give the player a readable name, sounding range, active controls in musical
units, one short play instruction, keyboard access and a spoken description.
Expose deeper controls without resetting the sound. Offer a way back to
the initial voice and an undoable return to the edited one. A mapping
belongs to the inserted setup and must respect existing player assignments.
Show the actual instrument if someone changes it in the expert view.

### First-gate audition rule proposed for every named entry

Insert in a fresh patch, attach only Gate and output, then add Pitch where
appropriate and Velocity. Test the normalled note and an idiomatic middle
note at 45, 80 and 115, a short stroke, a long hold and a second pitch.
Use no effects or knob moves. Ask what spoke, how large it sounded, and
whether the second gesture and release made sense. Repeat with the wheel,
with an external control signal and after save and reopen. A sound that
only works in the arranged demo needs more work as a named entry.

| Entry | Starting behaviour to audition | Wider range to retain |
|---|---|---|
| Güiro | Test the softer groove settings alone with a quick catch, changing travel speed and a lift. Gate length controls travel up to the end. Velocity presses. Label Speed, Length and Pressure where supported. | Keep direct Motion even with no gate. Keep uniform motion and the full 0.1–2 m/s and 2–12 mm ranges for pitched effects. Independent length and continuous pressure need design. |
| Snare, open Tom and kit Tom | Leave Pitch open for each usual note. Start with the crisp wires or open bend, test the kit trial separately. | Retain wire tension, damping and 0–3 times pitch drop. Make the existing open Tom easy to find. |
| Concert bass drum and proposed Kick | Large mallet and a deliberate stop for one, clear pedal onset with selectable rebound for the other. | Keep long concert ring and extreme damping available. Do not assume one decay setting creates a pedal. |
| Vibraphone and marimba | Provide ringing capacity and a clear damper rule. Start marimba with its present soft contact. | Retain one-voice choking, deliberate short notes, motor modulation and hard mallets. |
| Nylon guitar | Normal pluck with the present 50% Position giving 18% of the string. Offer an easy move toward a rounder stroke. | Keep bridge-side plucks, snap and harmonics. Expose automatic or chosen string if built. |
| Violin | Start in a useful register with a supported bow, gentle settle and audible finite turns. Let the wheel lean into the note. | Keep raw Arm, signed Speed, intentional scratch and Endless. No hidden wobble when a player supplies expression. |

## A shared design for playing and ringing

This is an experiment plan within the [agreed mixed approach](../design/physical-instruments.md).
Keep the existing family solvers. Share small behaviours with a clear job.
In particular, separate the life of a gesture from the life of an object
that can vibrate after the hand leaves.

```text
key, gate, wheel, arm, Motion
            |
     player and gesture -----> string or bar choice, damper, pedal
            |                              |
       contact <------ local motion ------ |
            |                              |
       force or impulse ------------> vibrating object
            |                              |
       short contact sound           bridge, head or shell signal
            |                              |
            |                       body and radiation
            |                              |
            +------------ dry mix ---------+
                             |
                     optional room in patch
```

The local return arrow belongs inside a family solver where motion affects
contact. The first proposed body experiment passes sound forward only.
A two-way bridge changes pitch, stability and cost and deserves its own
evidence and review. A room cannot repair a string that stopped too soon.

| Part | Inputs and output | State, owner and update |
|---|---|---|
| Player | Gate edges, pitch, velocity, technique and continuous controls → intended speed, weight, place, throw or strike | Per hand or breath. Start events at the exact sample. Update curves each sample. Carry direction and effort through a phrase. |
| Object choice | Pitch, tuning, prior fingering, available strings, pedal → object ID, sounding length, damping target | Per instrument. Choose at an event, bend continuously on the same object. Prepare immutable register data off the audio thread. |
| Contact | Gesture and local velocity → bounded force or pulse, release and contact activity | Per contact. Track landing, friction, compression, crossing or collision at audio rate until lift. Keep arm travel separate from string phase. |
| Vibrating object | Force, length, stiffness and loss → bridge motion, modal outputs and remaining energy | Per string, bar, head or air column. Update waves or modes each sample, including after key-up. Retain phase on restrike. |
| Short sound of contact | Activity, material, relative speed and impact energy → brief shaped residual | Per contact. Drive short modes or filtered seeded excitation only while the event supplies energy. Give each a finite decay. |
| Body | Sum of compatible bridge or shell drives, size, mode widths, damping → radiated sound | Per physical instrument. Run beyond individual notes. Share a guitar body across its strings, keep independent violins separate. |
| Output | Direct and radiated paths, contact level, calibration → dry audio and optional diagnostics | Per instrument or explicit sum. Smooth trims, keep headroom and expose a dry bypass for comparisons. Place space downstream. |

**What each method buys.** Use physics when local motion changes the next
input, as when a string catches or a drumstick rebounds. Use short
synthesised components for the difference between the slow response and
a felt, nail or stick contact. Start with the existing modes driven by a
second, shorter part of the same force. Split a bounded amount of the
strike between the paths. Listen with that component alone, then remove
it from the mix. If it only adds fizz, remove it. Use ordinary DSP for
losses, radiation, level calibration and safe interpolation. Avoid adding
the same body twice when part of its response is already in a pluck.

**Gesture and transition rules to test.** Keep touched, driving, coasting,
damping and quiet distinguishable. Release excitation without clearing
the object. A damper changes its losses. On reversals keep phase and let
the player hear the catch without a new note. On a slur move the sounding
length smoothly. On a real string crossing give the new string its own
state. Use control movement to change the spectrum and timing together.
For example a faster scraper passes more ridges and hits each differently.
Keep seeded variation small, linked to a gesture and removable. A constant
controller should never secretly start a repeating vibrato.

**A bounded instrument for bars.** Prototype a fixed pool of modal banks
keyed by instrument and physical bar. Match an already ringing bar first,
then an idle bank, then the quietest released one. Break ties by age and
stable index. Define the all-held case explicitly, for example stealing
the oldest with a short, budgeted release. Continue tracking the pedal
after note-off. On pedal lift damp only released bars. A same-bar restrike
uses existing displacement and velocity. Changing pitch on another key
leaves the old pitch alone. Compare with separately routed voices before
building a pool. Count each bank and any spare fade state in the cost.
Never multiply a large internal pool by every external polyphonic voice
unnoticed. A bank shared across graph voices needs explicit routing or an
instrument-level owner. Today's module copies cannot infer such ownership.

**Other uses.** For plucks, keep independent strings and try a small common
body after their sum while reducing the overlapping commuted contribution.
For drums, link stick contact to head motion and test an air or shell mode
that outlives the beater. For shakers and scrapers, integrate one hand's
travel into many bounded impacts and leave them time to settle. On a
future wind, breath and tongue can share gesture timing, a reed and bore
can exchange pressure locally, and a small breath component can follow
flow. Compare a tongued note with a slur through a register break and a
breath stop. A reed needs its own contact law. No blown module is assumed
available here.

**Engineering boundary.** Keep reusable algorithms free of graph and UI
as in [ADR-0035](../adr/0035-pure-dsp-algorithms-in-loom-dsp.md). Try them
in the lab before deciding on crate or port boundaries. Leave ports,
normalled inputs, parameter smoothing and state transfer to modules.
Prepare capacity and coefficients on the control thread. Use fixed bounds
for simultaneous contacts and mode count. Recompute slow coefficients at
a fixed sample cadence with safe interpolation where measured acceptable.
Keep audio-rate inputs responsive, independent of host block boundaries.
Avoid lookahead, unbounded iteration and global state. Cache immutable
data, retire inaudible tails deterministically, flush denormals and test
complete reset, copy, panic and rapid instrument changes. Budget the
worst simultaneous tail, pedal and voice-steal load.

## Which improvements travel across voices?

A smoother bow change could help an entire string section. Giving one
bar time to ring could help all eight voices in Bars and Bells. Neither
change gives the violin a deeper body. **Share the behaviour that caused
the problem. Check every instrument that uses it.**

At the reviewed revision, [ADR-0035](../adr/0035-pure-dsp-algorithms-in-loom-dsp.md)
separates reusable calculations from playable modules. Two players can
run the same calculation with different histories. A string's motion,
the hand's position and the sound still ringing belong to particular
instances. Even [taking over a running channel's state](../adr/0022-copies-take-state-from-the-running-instance.md)
gives the new copy its own state from then on. Making several strings
drive one body would require an explicit owner and signal path.

The second column describes the baseline. The last two propose what to
try and what to protect. Use the [voice comparisons](2026-12-19-acoustic-reference-plan.md#where-each-voice-needs-evidence)
to pick a matching acoustic gesture for each test.

| What changes | Who uses it today | Likely reach and limit | Play before and after |
|---|---|---|---|
| Bow contact and travel | [Solo](../../crates/kudelma-modules/src/acoustic/bowed.rs) and each [section player](../../crates/kudelma-dsp/src/bowed/section.rs) own a [Bowed](../../crates/kudelma-dsp/src/bowed.rs) with its own string and bow history. | Relief at a finite travel limit can reach every player using Turns. The section starts on Endless. Neither a slow bass start without a turn nor a shared vowel follows from the reversal alone. | Compare the second stroke, sustained C4 and low bass entry. Check staggered and coordinated turns on a held chord. Preserve the section's motion and deliberate separation. |
| Pitch and ringing state | Each [Bars and Bells copy](../../crates/kudelma-modules/src/acoustic/bars.rs) owns one [Solid](../../crates/kudelma-dsp/src/solids.rs). Across all eight choices, `turn_to` keeps the same pitch and instrument but stops the old ringing modes on a new pitch. | Routing different bars to independent copies tests the benefit first. A bounded instrument could retain separate bars, re-strike the same object and obey damping. Extending Ring on one copy cannot preserve the old pitch. | Use the [two-strike test](#where-the-first-bar-goes), then lift the pedal. Protect short rubber contact on marimba and all eight clean colours in the mix. |
| Finger release and body | Each [Plucked String](../../crates/kudelma-modules/src/acoustic/plucked.rs) owns one [Plucked](../../crates/kudelma-dsp/src/plucks.rs). A new release clears its body modes. The body shapes the push into two string paths. [Bowed wood](../../crates/kudelma-dsp/src/bowed/wood.rs) colours the output. | A better landing or release can reach six plucks. String choice and losses still vary. Neither path supplies a common vibrating neck, two-way bridge or a set of sympathetic strings for separate copies. | Compare one pitch on two strings, a repeated pluck, a free neighbour and an intentional mute. Keep nylon and steel in the mix and the colour change in Moving hand. |
| Modes and short impacts | [Ring and Mallet](../../crates/kudelma-dsp/src/ring.rs) serve solids and [skins](../../crates/kudelma-dsp/src/skins.rs). Plucked bodies and [shaken objects](../../crates/kudelma-dsp/src/shaken.rs) also use Ring. The tambourine uses Mallet for the palm hit. [Modal Bank](../../crates/kudelma-dsp/src/modal.rs) uses a separate calculation. | Numerical changes to Ring travel widely. Its users own separate modes. Stick hardness, wire movement and scraper ridges belong to different mechanisms. | Sweep soft to hard impacts on a low drum and high bar. Check tuning and decay, then a soft guitar release and a tambourine shake without a palm hit. |
| Hands and instrument-specific contact | Each [drum](../../crates/kudelma-modules/src/acoustic/drum.rs) drives a Skin. Snare wires respond above a tension-dependent threshold. The [shaker module](../../crates/kudelma-modules/src/acoustic/shaker.rs) drives a Shaken. Its scraper counts notch crossings while the other choices throw beads. | A beater change may move the snare threshold crossing indirectly. A change to the güiro stroke can stay within the scraper. The pattern and balance belong to the patch. | Test soft and strong snare, open Tom and concert bass. Compare gate and Motion scrapes, then restore the unchanged Shaken groove. Protect the crisp snare, long Tom and swing. |
| Control mapping and measurement | The [module player](../../crates/kudelma-modules/src/acoustic/bowing.rs) scales bow speed with velocity. The [lab bow](../../crates/kudelma-lab/src/bowed.rs) receives a full stroke with level handled by the [lab player](../../crates/kudelma-lab/src/player.rs). [Signal checks](../../crates/kudelma-analysis/src/lib.rs) and [lab measurements](../../crates/kudelma-lab/src/sound.rs) observe the result. | Analysis can serve every family. Equal knob labels or MIDI values need not produce equal physical inputs. A better lab result still needs a playable test. | Match actual speed, weight, pitch, mode and gate history, then play the unmodified first gate and wheel. Keep the improvement in both dry sound and Pocket orchestra. |

### Decide where to change the sound

1. **Find the smallest cause.** If the dry voice works, isolate routing,
   touch and balance before changing the solver. If a normal gesture
   works only after adjustment, test a named starting setting. If a
   physical transition still fails across settings, test the family
   mechanism. Move a change into a common calculation only when its
   other users need the same behaviour.
2. **Freeze the choice.** Give stock and candidate the same inputs and
   search budget. Use [held-out notes and players](2026-12-19-acoustic-reference-plan.md#can-the-existing-controls-get-closer).
   Keep gains fixed for continuity checks and match levels separately
   for listening. Compare the intended improvement, the protected sound
   and one distant user of each changed calculation. Check the
   [ensemble separately](2026-12-19-acoustic-reference-plan.md#would-you-write-music-with-it).
3. **Count the actual work.** Run the [engineering checks](#engineering-checks-before-adopting-a-change)
   with identical seeds at blocks 1, 77 and 512. Verify zero audio-thread
   allocations. Measure worst callback time and memory with full sections,
   overlapping tails, external copies and repeated steals. Record the
   machine, rate and active counts beside the old and new results. If a
   shared change harms a protected voice, narrow it or keep the baseline.

## Make the next review repeatable

### A turn you can reproduce today

With the two release binaries on the path, run this in an empty scratch
directory. This scene and both commands were exercised at the reviewed
revision.

```sh
cat > viola.scene <<'EOF'
instrument = viola
seconds = 9
bow = Turns at its end
speed = 0.17322835
note = 0.1 8 261.62558 1
EOF
loom-lab render viola.scene --step 0.005 -o lab-test
loom analyze lab-test/viola.wav --from 3.8 --to 4.0 --json
```

Listen through 3.9 s. Inspect `viola.csv` in the same folder. At 3.910 s
the reported level was −54.9 dB. Yet the longest continuous interval
below −60 dBFS was just 2.48 ms. A quiet-run check misses most of the
perceived interruption. The [lab level](../../crates/kudelma-lab/src/sound.rs)
here is the RMS of 256 samples starting at each row times the square root
of two, expressed in dB. The 5 ms step is a hop. Pitch and spectrum use
different windows. Compare with the centred RMS in the turn test.

[The lab bow](../../crates/kudelma-lab/src/bowed.rs) starts a full stroke
and the lab handles velocity separately. The scene explicitly sets speed
to 0.2 × 110/127 and enables finite travel. This reproduces the symptom
without claiming sample identity to MIDI or the same seed. For a second
working check, `loom-lab sweep nylon-guitar place --hz 329.628 --steps 5`
holds E4 and varies physical place. It cannot force another string.

### What can already be reused

- [CLI render](../../crates/kudelma-cli/src/render.rs) renders a real patch to
  stereo float WAV, with rate, block and output safety options. Repeated
  `--note` uses velocity 100 and a gate covering 90% of each equal slot.
  [Analyze](../../crates/kudelma-cli/src/analyze.rs) reports levels, clipping,
  steps, DC and quiet intervals, accepts time ranges and JSON, and can fail
  checks. The low-pass DC check needs more than a second.
- [Instrument lab](../design/instrument-lab.md) scenes already have timed
  notes, velocity, overlapping voices, random and LFO controls. Render
  produces WAV, PNG, CSV and JSON. Sweep varies one control. Report can
  save and compare tuning, attack, level, stress and cost. Measure reads
  the first channel of a recording. Reuse
  [loom-analysis](../../crates/kudelma-analysis/src/lib.rs) and its
  [tone measurements](../../crates/kudelma-analysis/src/tone.rs) for pitch
  clarity, spectra, octave bands, partials, harmonic envelopes and decay.
- The [app control channel](../design/control-channel.md) supports note
  velocity and CC commands. Scripts with fake audio and recording exercise
  the player route. [Telemetry](../design/telemetry.md) serves a live
  display and may drop data. Neither is a substitute for a complete
  sample-indexed offline history. Keep the lab independent of the graph.

### Proposed tooling, in order

These are proposed capabilities. They need design before they become CLI
options or file formats.

1. **Play the same performance in the engine and lab.** Extend render
   around [offline playback](../../crates/kudelma-core/src/offline.rs). Read
   ordered note-on, note-off, CC, pitch bend, pressure and control points
   with channel, voice target where applicable and integer sample index.
   State how seconds round, how ramps interpolate and how ties are ordered.
   Validate queue capacity. Convert compatible lab scenes explicitly and
   report unsupported controls. Save effective events after conversion.
   Generate a matrix of pitch, fingering, velocity, position, articulation,
   seed and previous gate history. Include fresh starts and continuous
   runs. Label natural units separately from knob fractions.
2. **Capture what sounded and why.** Record selected float buses before
   safety, dry module output, original stereo mix and chosen safety output
   in one timeline. Add optional per-voice traces of incoming gate, pitch,
   velocity, effective settings, selected string or bar, bow speed, force,
   grip, travel, Turn, active modes, damping and steals. Time-stamp
   preallocated diagnostic buffers offline. Report missing samples and
   avoid file writes on the real-time thread. Export stems, mute one part
   while keeping all clocks running and compute the difference. Check
   alignment and a null before attributing a sound. Nonlinear mixing,
   shared effects or a limiter can invalidate subtraction.
3. **Measure around the event.** Add a shared analysis pass for centred
   RMS, onset delay, peak, step, exact-zero runs, local dip depth and
   duration, recovery, release and carried energy. Pair a waveform and
   annotated spectrogram with tabular values. Start with a short 10 ms
   envelope, a Hann spectrum of 20 ms for contact and 80–200 ms for
   sustained partials, stepping 5 ms. Save start, centre, length, hop,
   window, FFT size, units and channel. Use several periods on low notes.
   Show pitch confidence and gaps when weak. Track separate inharmonic
   peaks for bells and heads. Check centroids against relative bands and
   harmonic ratios. A short window smears pitch, a long one hides a cut,
   and padding cannot recover missing cycles. Flag phase bends near
   attacks for listening. Fit decay only after excitation stops.
4. **Leave a listenable report.** Keep untouched floats and levels.
   Produce identical-gain pairs for losses and a separate loudness-matched
   pair for tone, one gain per complete take with headroom. Record gain,
   match interval, stereo or fold-down, common time origin and cue samples
   for gates, turns, peaks and anomalies. Offer unlabelled shuffled clips,
   repeatable order, a reveal key and keyboard navigation. Include revision,
   patch and scene identity, settings, seed, rate, block, safety, taps and
   analysis version. Export machine-readable summaries, traces and deltas
   beside a small human-readable page. Keep recordings private.
5. **Catch regressions without grading taste.** Add compact fixtures for
   the second bow, a single sustained turn, each bar's same pitch, fifth
   and octave, a nylon boundary and a muted scraper. Test the measurement
   code on known sines, gaps, decays, weak pitch and overlapping tones.
   Compare results with versioned baselines across blocks and rates. Link
   failures to short clips. Keep [module references](../../crates/kudelma-modules/tests/reference.rs)
   and [patch checks](../../crates/kudelma-modules/tests/patches.rs) as separate
   tests of reproducibility. Never regenerate references to settle a
   musical disagreement.

### Compare a later revision with this baseline

1. Record both full commit IDs. Build each in isolation with the same
   toolchain and settings. Replay the same patch, timed events, history,
   seed, voicing, sample rate, block size, safety and taps on both.
   If a control changed meaning, record the translation and check the
   actual gesture before interpreting differences.
2. Keep raw audio and pair cues by event. Listen at common gain for
   continuity and at matched loudness with identities hidden for tone.
   Compare the same register, dry and in the arrangement.
3. Record one observation per row. Include units and the exact window.
   Mark improvement, regression, unchanged or inconclusive. Keep a
   musical objection visible even when the number improves.

| Baseline ID | Candidate ID | Gesture and cue | Metric and window | Before | After | Change | Listening note and verdict |
|---|---|---|---|---:|---:|---:|---|
| | | | | | | | |

## What to try and what to release

### Development order by musical impact

1. **One small experiment first.** Replay the isolated C4 turn and the
   four gates from Six short pairs with the existing solver. Compare
   stock, pressure relief, a rounded ramp and light remaining contact.
   Keep the arm, gain and event stream fixed. Reject approaches that
   trade a hole for a click, scoop, uncontrolled peak, stuck note or false
   Turn. Repeat at many arrival phases and with key-up during reversal.
   Separate near-end starts from true crossings. Retain player-driven
   reversals and intentional détaché. Then check all solos and long groups.
2. **Protect tails and the first sound.** Demonstrate independent ringing
   against single-voice bars, pedal up and down, rolls and exhausted
   capacity. Try a named güiro with a shaped stroke dry, then in the
   unchanged groove. Listen to the current and trial settings at the same
   level. Keep the clean bell tones. A wrong state transition can matter
   more than a low individual score.
3. **Distinguish families in exposed playing.** Test the high violin and
   body widths separately from bow effort. Compare pluck overlap and
   release before altering guitar colour. Test concert and kit gestures
   separately. Apply one change at a time, repeat with it disabled and
   keep the simpler design if listeners cannot hear the benefit.
4. **Extend only what transfers.** Try the gesture and decay controls on
   another family, count the cost, and document which controls have
   different meanings. Check the release and the next attack together.

### Listening protocol

Make our own recordings or obtain explicit permission for measurement
and private comparison. Record the player, instrument, tuning, fingering,
gesture, distance, room, gain, rate, licence and intended use. Keep the
sources local. Match articulation and register. Compare attack alone,
remaining sound and whole phrase. Avoid treating the room or microphone
as the instrument. For bows record how speed, weight and distance from
the bridge change together. [Demoucron, Askenfelt and Caussé (2008)](https://dael.euracoustics.org/confs/acoustics2008/data/articles/001373.pdf)
give context for observing those movements.

Randomise names and order for the acoustic example, baseline and trial.
Match perceived level over the same phrase and retain a common-gain pass
for velocity response. Include duplicates to see how consistent judgements
are. Ask players to name the family before offering choices, mark the
instant something feels false, then choose which they want to play. Repeat
dry, in a mix and at the keyboard. For high violin, log reed, saxophone,
brass and string answers by register, both solo and in the arrangement.
Ask practitioners about tuning, playing style and names. Report the
number of listeners, examples, disagreements and unresolved cases. Keep
recognition, preference and control separate. No listening score here is
a release threshold.

### Engineering checks before adopting a change

Follow the [instrument limits](../design/physical-instruments.md#limits),
[lab criteria](../design/instrument-lab.md), [module harness](../design/module-test-harness.md)
and [real-time requirements](../product/non-functional-requirements.md).

- Check normal settings over the normal range within 5 cents, including
  settled pitch after a turn. A normal attack from middle C up should speak
  in under 100 ms. Measure lower notes separately. Distinguish an acoustic
  onset from added processing delay. Introduce no hidden latency. Account
  separately for the [output stage](../design/output-safety.md), zero
  added latency for Low latency and Off, 2 ms for Clean.
- Re-render with the same patch and seed at blocks 1, 77 and 512 and check
  bit identity at a given rate. Stress rapid changes, silence, disconnected
  inputs, extreme and non-finite controls. Run the lab's 20 s random test
  with finite results and no hits on its limit. Check different seeds for
  comparable musical behaviour. Verify portable builds including WebAssembly.
- Compare 44.1, 48 and 96 kHz. The lab checks octaves from 62.5 Hz to
  8 kHz within 30 dB of the strongest, allowing 1.5 dB difference or 3 dB
  for random hits. Check full-velocity peak at most 0.5 and range of
  loudest 200 ms K-weighted levels within 6 dB. The
  [bow acceptance notes](../design/bowed-string.md#acceptance-criteria)
  already record high-register differences. Keep exceptions visible.
- At 48 kHz on the reference machine, target under 0.3% of real time for
  one voice with body, under 16% for 64, under 64 KB per voice and under
  100 KB family data. Count section players individually. Existing tests
  report 16.7% per 64 with 128 playing and about 18% with 512. Test 1, 4,
  16 and 64 copies plus full mixes and worst tails. NFR-PERF-09 remains
  a proposal. NFR-PERF-01 separately proposes under 25% of a core for
  reference patches at 48 kHz with 128-frame buffers.
- No allocation, freeing, locks, waiting, logging or system calls on the
  audio thread. Verify allocation checks and bounded queues. Confirm
  deterministic behaviour after reset, hot edits, voice copies and steals.

### Clean room and provenance

Use [ADR-0018](../adr/0018-clean-room-module-development.md) and
[ADR-0087](../adr/0087-build-from-published-methods-free-of-known-patents.md).
Design from physical observations, published theory and our own tests.
No other audio project's implementation, manual wording, interface,
presets, recordings or filter tables enter the design. Keep all sound
calculated. For any measured setting, name its source and licence.
Respect the origin of techniques and consult the relevant community
before pursuing a possibly sacred or restricted instrument.

Useful starting points already attributed by LoomDSP include the following.
These references describe the project's provenance. They do not imply
a new examination of every original paper.

| Existing work | Method and source year recorded in the project |
|---|---|
| [Bars](../design/bars-and-bells.md) and [drums](../design/drum.md) | Hertz (1882) for contact, Adrien (1991) for modes, Fletcher and Bassett (1978) and Dahl (1997) for drum behaviour |
| [Plucks](../design/plucked-string.md) | Karplus and Strong and Jaffe and Smith (1983) for strings, Smith (1993) for commuted synthesis, Woodhouse (2004) for guitar data |
| [Bow](../../crates/kudelma-lab/src/bowed.rs) | McIntyre, Schumacher and Woodhouse (1983) for stick and slip, Guettler (2002) for the start |
| [Shakers and scraper](../design/shaker.md) | Cook and Lakatos (2003) for impacts, van den Doel, Kry and Pai (2001) for scraping |

Separate evidence about acoustic behaviour from a method chosen to
implement it. Name each method, publication, year and independent
derivation in the design or code documentation. Prefer methods published
more than 20 years ago when they sound good. Neither age, a hybrid design
nor independent authorship clears patents. Before building a questionable
combination, stop that part and ask. Flag new friction and pressure laws,
bridge feedback, gesture inference and novel contact combinations for
review. For newer or uncertain methods record search terms, jurisdictions,
patent families, relevant claims, status, dates and findings in the design
before merge. Brylie decides. Seek qualified advice or choose an older
approach when doubt remains. A known live patent requires a licence
covering everyone using LoomDSP. Hold affected work until resolved.

The [Finnish PRH guidance](https://www.prh.fi/en/intellectualpropertyrights/patentit/theabcofpatenting/servicesanddatabases/searchservices/freedomtooperatereview.html)
describes the scope of a freedom-to-operate search.
[European Patent Convention Article 69](https://www.epo.org/en/legal/epc/2020/a69.html)
explains the role of claims, description and drawings. This review performs
no patent search and gives no legal assurance.

### Before featuring a sound in a public demo

- [ ] A player can find the named entry, play the first gate, vary touch,
      stop cleanly and recall the edited patch without a repair session.
- [ ] A dry exposed phrase, a repeated figure, a transition and the release
      hold up alongside the arrangement. No unintended holes, stolen
      ringing notes, conspicuous scraping or hidden limiting.
- [ ] The player can tell which controls, mappings, effects and playing
      choices produce the result. The demo uses the available sound and
      shows a useful gesture another musician can repeat.
- [ ] Relevant players have heard the sound and its name. Record where
      it is convincing, where it is uncertain and what listeners mistook
      it for. Label a creative interpretation honestly.
- [ ] Review the engineering evidence, listening notes, source and rights
      record together. Keep the enjoyable voices even if a different
      version is a closer imitation.

A clean bell that invites someone to compose is already valuable. The
promise worth protecting is that the next note they play will make as much
musical sense as the one that drew them in.
