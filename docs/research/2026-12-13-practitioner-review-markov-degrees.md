# Practitioner Review: Markov as Built, With Theory Presets, and With Saved Tables

- **Kind:** Research snapshot. Non-normative.
- **Date:** 2026-12-13, on `main` at 1423acc35 (after #1166 and #1165 merged).
- **Lens:** [Generative, voice by voice](2026-12-12-lens-generative-voice-by-voice.md), and the personas Ilmari, Tomas, Mira, Sanna, and Eero ([personas](../product/personas-and-use-cases.md)).
- **Patch:** [markov-learner.ron](../../patch-library/patches/markov-learner.ron).

This review compares three designs for Markov (MT-SEQ-10):

- **A, as built.** A table over exact pitches, learned from a Pitch and Played input, empty at the start and not saved ([generators](../design/generators.md#melody-chain-mt-seq-10)).
- **B.** A table over degrees of the patch scale. It starts from a theory preset, and learning is optional.
- **C.** B, plus learned tables saved in the patch. C needs module data that a module can write ([#311](https://github.com/brylie/LoomDSP/issues/311)).

It asks how someone with a working generative, live, sound design, or teaching practice would use each one. It also tests whether B's presets sound and measure more like a melody than Scale melody's random notes. Do not update this snapshot after it merges; write a new one.

## Method

- **Sources.** Read the published theory and corpus figures the presets rest on (see [Sources](#sources)):
  - Temperley 2006 and 2014 were read from the papers' own text.
  - The Krumhansl and Kessler profiles were read from a paper that prints them in full, because the 1982 scan could not be read as text.
- **Model.** Wrote a model of B in Python. Each next pitch gets the weight `key profile(degree) × proximity(move) × range(distance from the centre)`, over the scale's pitches in a two-octave span (15 states for a seven-note scale). This is Temperley's form, with his fitted folk-song variances (range 23, proximity 11, in semitones squared).
- **Variants measured.**
  - A seven-state degree-only variant, with each note placed at the nearest octave.
  - Two Python copies of Scale melody's note choice: Jump (uniform in the span, then quantised) and Walk (a bounded walk, 25% of the span).
  - All of them in major, natural minor, dorian, and major pentatonic. The measures use 20,000 notes, seed 11.
- **Listening files.** Rendered 96 notes of each line, seed 7, through one plain sine pluck, to WAV files for Brylie. The files are not in the repository; the script that makes them is kept with the review notes.
- **The real module.** Rendered the real A patch with `loom render examples/patches/markov-learner.ron --seconds 20` and measured it with `loom analyze --max-peak 0.8913 --max-dc 0.001 --max-silence 10 --silence-below -60`.
- **Lens reviewers.** Three read-only reviewers read the specs, the patch, and these measures, through:
  - the lens card and Ilmari;
  - Tomas and Mira;
  - Sanna and Eero.

  They answered the card questions for each option, with evidence. No reviewer spoke for a practitioner.

**Limits.**

- Only one lens card has been agreed (generative). The live, sound design, and teaching views come from the personas, not from cards.
- The Python lines are a model, not the module. B and C are not built, and no patch was built for them.
- No person has listened yet. Listening waits for Brylie.
- Second-order models were not measured. The order question rests on Temperley 2014's corpus results.
- The key-profile values are listener ratings (Krumhansl and Kessler), not the corpus profile Temperley fitted. His profile is printed as a figure, and its only value given in the text is degree 1 in major, at 18.4%.

## Summary

B is the design every lens reached for. It plays in key the moment it is added. It follows a key change, and it keeps playing after Panic. Its moves measure close to folk-song melodies: 62% of moves are 2 semitones or less (the corpus has more than half), and a 48-note stretch spans 14.7 semitones (the corpus mean range is 13.6). Scale melody's Jump gives 20% and 23.5. C adds what only saving gives: a shared patch, or a set reopened on stage, keeps what was taught. A's learning is the one thing only A does, but as the default it fails the first-voice step, a live set, and teaching.

Two findings change the shape of B:

- **Presets are styles, not modes.** Under this model, a mode changes only which pitches exist, and those come from the patch scale. Major, minor, and dorian measure the same (table below). What differs between corpora is the step size and the range. So presets should be styles, and the mode comes from the patch.
- **B is close to Walk.** Repeats and tonic share are almost the same; the range pull and the step share make the difference. So B's value over Scale melody rests on its table: one you can see, start from a style, teach, clear back to the style, and later save.

| Line (major, 20,000 notes) | Moves of 2 st or less | Range per 48 notes | Leaps of a 4th or more | Repeats | Tonic share | Turns after a leap |
|---|---|---|---|---|---|---|
| Folk-song corpus (Temperley 2006) | more than half | 13.6 st (whole melodies) | | | | |
| B, folk preset | 0.62 | 14.7 | 0.15 | 0.25 | 0.28 | 0.49 |
| B, degrees only (7 states, no range pull) | 0.60 | 19.7 | 0.16 | 0.24 | 0.22 | 0.40 |
| Scale melody, Jump | 0.20 | 23.5 | 0.67 | 0.07 | 0.14 | 0.69 |
| Scale melody, Walk | 0.52 | 20.8 | 0.23 | 0.24 | 0.27 | 0.43 |

The minor, dorian, and pentatonic lines differ from the major line by at most 0.06 on each measure, except as their scales differ (pentatonic has more repeats). Jump turns after a leap more often than the preset, because its leaps land at the edges of the range, where the only way is back. This is the effect von Hippel and Huron describe. So the turn-after-a-leap figure says little on its own.

### The card's questions

| # | A | B | C | Evidence |
|---|---|---|---|---|
| Q1 steps to an in-key voice | **No** | **Yes** | **Yes** | A is silent until taught ([generators](../design/generators.md#melody-chain-mt-seq-10)), so it needs a teacher and two cables more. B plays a preset at once, with the same steps as Scale melody. |
| Q2, Q3 one scale for all voices | **Yes, but** | **Yes** | **Yes** | A has no scale setting, so a key change does not move what it learned. B reads the patch scale through the follow edge ([scale and tuning](../design/scale-and-tuning.md#following-the-scale)). |
| Q14 per-note and per-run choices from one seed | **Yes, but** | **Yes, but** | **Yes** | The seed is in the inspector only. A and B lose what was learned per run; C saves it. |
| Q15 a voice rests | **No** | **No** | **No** | No option rests by itself; a Chance gate does it. |
| Q17 a shared patch plays on open | **Yes, but** | **Yes** | **Yes** | The A example plays because it relearns from a built-in melody (the render: peak −6.02 dBFS, longest quiet 0.046 s). What a person taught is lost. |
| L2 steps per voice | about 4 more than Scale melody | same | same | The teacher is the costly step. |
| T1, T4 the help teaches the purpose, a beginner reaches a playing patch | **Yes, but** | **Yes** | **Yes** | The example plays at once, but it teaches copying, not why a line sounds like a melody. |

## Stuck log

1. **A new Markov is silent** (A; Q1; default fights the idiom). A tile that makes no sound when added reads as broken, live and in class. B fixes this: unpatched Pitch and Played means "no teacher", and the chosen preset plays.
2. **What was learned ignores the key** (A; Q3; default fights the idiom). Every other pitch generator follows the patch scale.
3. **It needs a second sequencer to teach it** (A; Q2; awkward combination).
4. **Panic and reopening empty the table** (A; L1; state and persistence). On stage it goes silent. In B, Panic leaves the preset playing.
5. **A chord into Pitch makes one learner per voice** (A, B; polyphony surprise). This is stated in the spec, not in the help page.
6. **A note with no move out repeats for ever** (A; Q11; state and persistence). This cannot happen with a preset, which gives every state a way out.
7. **The seed is not on the panel** (all; Q14; default fights the idiom). Scale melody and Changing melody show it.
8. **Clear cannot be mapped to a controller** (all; state and persistence: a transient press is never saved or mapped). [Transient parameters](../design/transient-params.md) cannot be MIDI-learned. This conflicts with the face spec's line that "a Clear from a MIDI mapping skips the confirm", which is on the parked branch `claude/m3-markov-face` and not on `main`.
9. **A preset might look like a default made in code** (B; state and persistence: what a player saves). A's spec says a note made up in code would be a default the module makes itself (ADR-0043). B's spec must say why a chosen style is a saved parameter value, not a hidden normal.
10. **The help and explainers teach the mechanism, not the musical idea** (all; T1, T2, T7; Other). No explainer covers scale degrees or what makes a line sound like a melody. `markov-chains.md` and the example patch end with no homework.
11. **Undefined in B** (B; state and persistence): what happens when a played note is not in the scale, and when the patch scale's degree count changes (5, 7, 8, or up to 64 classes in a tuning).

The review first logged six items under "Other". Five of them were about what the instrument keeps or forgets, so Brylie added a sixth kind to the card's stuck log, **state and persistence**: what the instrument keeps or forgets across Panic, reopening, undo, and swaps, and what a player can save. Those five are logged under it above. Item 10, about teaching, stays under "Other".

## Recommended design (for Brylie to pick)

This is the review's recommendation. Nothing here is agreed.

- **States.** The patch scale's pitches in a register set as Scale melody sets it, with Lowest and Span in semitones, at most 16 states. The register is part of the state, because degrees alone lose the contour: is 7 to 1 a step up or a seventh down? Without a range pull, the degree-only line drifts to 19.7 semitones.
- **Order: first, over those states.** Temperley 2014 finds that the best folk-song model is a degree profile times a second-order interval model. It is 6% better than the 26-parameter Gaussian form, at 15,649 parameters, and degree bigrams and trigrams add nothing. A first-order table over register states already holds the profile, proximity, and range. Second order would need far more played notes to learn from. A "turn after a leap" option could come later.
- **Presets are styles, computed, never stored as tables.** Each style is a key profile plus a proximity and a range variance, applied to whatever scale the patch has. Four come from Temperley's fitted corpora (Table 2):

  | Style | Range variance | Proximity variance |
  |---|---|---|
  | Folk | 23 | 11 |
  | Hymn (chorale) | 19 | 7 |
  | Song (rock melodies) | 34 | 11 |
  | Wide (classical themes) | 50 | 15 |

  An **Even** style (uniform, which is Jump) is there for comparison and teaching. The key profile is the major profile when the scale has a class within 50 cents of 400 cents, and the minor profile otherwise. A degree is looked up by its nearest semitone from the root, and proximity is measured in cents, so any tuning works. The modes come from the patch scale. The code for these goes in `loom-theory` ([ADR-0067](../adr/0067-music-theory-lives-in-loom-theory.md)).
- **Learning blends in as counts on top of the style.** The style gives a prior worth N notes, set by a Weight control. Each learned move adds one count. So Clear returns exactly to the style, and Weight sets how fast teaching outweighs theory.
  - A played note outside the scale is learned at the nearest scale pitch, as Pitch Quantise snaps it.
  - When the degree count changes, the learned counts are set aside and the style plays alone. The counts come back when the count matches again, and the face says so.
  - Panic clears the learned counts in B and keeps the style. In C, Panic keeps the saved table.
- **The panel**, in the order Scale melody uses:
  1. the face;
  2. Style (a select list);
  3. Lowest and Span;
  4. Seed (a number);
  5. Learn (a toggle);
  6. Weight (a knob);
  7. Clear (back to style).

  The readout names degrees first, then the note: "Folk, major · degree 5 (G4) → 6 40%, 4 35%, 5 15%, …". Add "learned 12 moves, not saved" when there are learned counts.
- **Unpatched Pitch and Played** mean "no teacher", and the style plays. The style is a parameter the player chose, saved in the patch, so no value is made up for an input.
- **C follows #311.** Saving needs rules for size, for when the file changes while Learn is on, and for credit when the taught phrase is someone else's tune.

## Where the findings go

- Items 1 to 4, 6, 7, 9 and 11: the B design above, for Brylie to pick. Then a spec change in [generators](../design/generators.md#melody-chain-mt-seq-10) and a rework pull request.
- Item 5: a help page line in the rework.
- Item 8: settle it in the B spec, either a Clear that a controller can map (a change to the transient rule), or no controller Clear.
- Item 10: an explainer on what makes a line sound like a melody (degrees, steps, range, with these sources), and homework for `markov-chains.md` and the example patch, in the rework.
- Listening: Brylie compares the preset, degrees, Jump, and Walk lines in each scale.

## Sources

- Temperley, D. (2006). A probabilistic model of melody perception. *ISMIR 2006.* The Essen corpus: more than 6,000 melodies, mean range 13.6 semitones, more than half the moves 2 semitones or less, degree 1 in major 18.4% of notes. The range, proximity, and key-profile form.
- Temperley, D. (2007). *Music and Probability.* MIT Press, chapter 4.
- Temperley, D. (2014). Probabilistic models of melodic interval. *Music Perception* 32(1), 85–99. Table 1 gives cross-entropy by order on 6,208 Essen songs. Table 2 gives the best orders (scale degree 0, interval 2) and the fitted Gaussian variances for four corpora.
- Krumhansl, C. L., & Kessler, E. J. (1982). Tracing the dynamic changes in perceived tonal organization in a spatial representation of musical keys. *Psychological Review* 89(4). The profile values are as printed in Serra-Peralta, Serrà, and Corral (2021), arXiv:2104.04143, appendix II. That paper cites the minor profile through Krumhansl and Cuddy (2010).
- von Hippel, P., & Huron, D. (2000). Why do skips precede reversals? The effect of tessitura on melodic structure. *Music Perception* 18(1), 59–85.
- Brooks, F. P., Hopkins, A. L., Neumann, P. G., & Wright, W. V. (1957). An experiment in musical composition. *IRE Transactions on Electronic Computers* EC-6(3), 175–182. An early Markov melody generator trained on hymn tunes.
