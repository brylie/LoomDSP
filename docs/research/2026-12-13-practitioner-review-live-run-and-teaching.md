# Practitioner Review: Live Run and Teaching Check

- **Kind:** Research snapshot. Non-normative.
- **Date:** 2026-12-13, on `main` at 31a18d820.
- **Lens:** [Generative, voice by voice](2026-12-12-lens-generative-voice-by-voice.md).
- **Patches:** [drifting-bed.ron](../../patch-library/patches/drifting-bed.ron) (built live), [listening-voices.ron](../../patch-library/patches/listening-voices.ron).
- **Run with:** [Challenge 2, a patch that listens to itself](2026-12-13-practitioner-review-listening-voices.md). The first challenge is in [the pilot's snapshot](2026-12-12-practitioner-review-drifting-bed.md).

This covers steps 4 and 5 of the practitioner review for the generative lens card, which the pilot left for later. The live run rebuilds the first challenge in the running app, one voice at a time, and answers the card's L questions. The teaching check reads the help pages, explainers, and example patches for the card's T questions. It describes the technique only. Do not update this snapshot after it merges; write a new one.

## Method

- **The live run.** The release app ran with `--fake-audio --no-recovery --preferences FILE --record live.wav --control SOCKET`. Commands went one at a time over the [control channel](../design/control-channel.md), each answer read before the next. The run took 200 s.
- **The start.** The app has no prepared start, so the run opened a five-module file: Transport at 60 BPM, Scale and Tuning on C major, a Stereo Mixer into a Reverb (Hall, 14 s, mix 0.45), and Audio Out.
- **One voice at a time,** as the pilot patch has them: a drone, a chord source with a pad, an arpeggio, a bass, and then chance rests cut into the running arpeggio. After each voice the script waited 8 to 20 s before the next.
- **Steps are a person's steps.** A module added from the browser counts as one step (A, type, Enter), as do each cable and each setting. The drone's oscillator came through the browser (A, `saw`, Enter), and the chord source too (A, `chord seq`, Enter). The rest came by `add`, which places a tile where no person would, so the layout of this run says nothing about the app's placement.
- **Clicks.** For each change, `loom analyze live.wav --from A --to B` measured the largest step in the 4 s before it, the music's own, and in the 0.8 s around it. The recording's clock was set by the drone's first sound (33.71 s in the file, 33.95 s at the command's answer).
- **Canvas questions** come from screenshots of the running app, of this run and of the finished Drifting Bed at 1920 by 1200.
- **The teaching check.** A read-only sub-agent listed what each T question names, with lines. Every line this report cites was opened again before use.

**Limits.**

- Fake audio: no sound reached a device and nobody listened. The recording is what the engine played.
- The status bar showed a load spike after each addition (highest 644%, in red) with dropouts at 0. The machine was running other builds, and fake audio runs on a timer, so the number cannot be read as a real-time fault. A run on a real device would tell.
- The chord lane cannot be written over the control channel, so the run used the browser's Chord sequencer, whose chords are named (C, A minor, F, G7) and do not follow the scale. Writing a lane by hand was not counted.
- No assistive technology was used, and no person was watched.

## Summary

The practice can be performed live: five voices joined a playing piece with no click, and the way a learner adds them (browser, cable, setting) works. The cost is in settings, not in modules: an envelope or an arpeggiator needs several values changed from its defaults before it fits a slow piece. A listener cannot yet tell the voices apart on the canvas, because tile names, mixer channels, and the patch's notes are not shown. The teaching material says what most modules are for, but had no explainer that climbs one goal in levels, and no explainer ended with tasks; this run adds one.

| # | Question | Answer | Evidence |
|---|---|---|---|
| L1 | Each voice, cable, or change joins without a click | Yes | Largest step before and around each change: drone 0 and 0.0035 (from silence); pad 0.0052 and 0.0046; pad pitch and gate 0.0058 and 0.0054; arpeggio 0.0177 and 0.0167; bass 0.0241 and 0.0245; the re-route into chance rests 0.0412 and 0.0262. No change steps past the music around it. The whole recording's largest step is 0.0415, in the music, at 162.4 s. |
| L2 | Steps per voice, and the costliest | Yes, but | Drone 12 (4 modules, 5 cables, 3 settings). Chord source and pad 16 (5, 6, 5). Arpeggio 18 (4, 6, 8). Bass 13 (4, 6, 3). Chance rests 16 (4, 6, 6). 75 steps for five voices. Settings cost most: the pad's envelope needed 4 changes from its defaults (0.01, 0.2, 0.7, 0.3 s to 4, 10, 0.2, 6 s), and the arpeggio needed 8 across its 4 modules. |
| L3 | Find which module makes which part; voices as groups; named mixer channels | Yes, but | In Drifting Bed the rows group the voices. But tiles show type names ("Triangle 10", "Amplifier 14"): labels are stored and not yet drawn (#526). The Stereo Mixer's inputs read In 1 to In 4 and cannot be named. The patch's comments, which say which row is which, are not shown in the app (#512). |
| T1 | Help pages say what the module is for, musically | Yes, but | Quantise (`loom.pitch.quantise.md`, "Put a pitch through it to keep it in key"), Chord ("plays a progression of chords on its own voices"), Shift Register ("patterns that repeat and slowly change"), and Envelope Follower ("let one sound move another") do. Counter and Compare said only what they compute. **Fixed here:** each now has a paragraph on its musical use, pointing to an example patch. |
| T2 | An explainer that teaches one goal at several levels | No, then fixed | None existed. [Chords and voicings](../learn/chords-and-voicings.md) is the nearest, with one level. **Fixed here:** [Chord changes, three ways](../learn/chord-changes-three-ways.md): a fixed order, chance, and a shift register's loop, with a change that waits until it cannot be heard. |
| T3 | Tell a shared example's voices apart from labels and layout | Yes, but | Drifting Bed has a comment per row and a row per voice, as does Listening Voices. Both now carry tile labels (Pad, Arpeggio, Bass, Drone; Lead, Answer, Low voice, Noise voice), which show once #526 lands. In the app today only the layout tells them apart. |
| T4 | A beginner reaches a playing, in-key patch in a few minutes | Yes, but | [Getting started](../guide/getting-started.md) said that some patches play on their own but named none, and its first example needs a held note. **Fixed here:** it names Wandering in Key and Drifting Bed. Opening one is about 5 steps from launch. |
| T5 | Cable colours tell audio, modulation, pitch, and gates apart | Yes | [Visual system](../design/visual-system.md#signal-colours-and-shapes), Implemented. Seen in the live run: cyan audio, orange pitch, yellow gate cables from the Chord sequencer, and POLY marks on the voices that carry chords. |
| T6 | A surprise is explained where it happens; a scope before use | Yes, but | The inspector says what an unpatched input reads where it is met ("Level: Not connected, reads 1", seen on Amplifier 61). [Normals](../learn/normals.md) explains inputs already wired inside a module. Getting started shows Add scope on an output. But no page says that a bipolar signal into an Amplifier's Level is cut to 0 for half its cycle: [Amplifier](../modules/core.level.amplifier.md) says only "Values below 0 count as 0". |
| T7 | Examples and explainers end with tasks | Yes, but | 16 of 35 example patches have a "Try" in their comments, including both challenge patches. None of the 48 explainers had tasks. **Fixed here:** the new explainer ends with three. |

## Stuck log

1. **`connect` could not reach a sub-patch tile** (L2; Other: the control channel). The Chord sequencer from the browser is a sub-patch tile. `connect` from `43:pitch` answered "no module 43", though `locate` found the port and a pointer `drag` made the cable. **Fixed here:** `connect` and `disconnect` reach the ports of sub-patch tiles, slots, and port tiles, as a dragged cable does, with a spec line and a test.
2. **Settings cost more than modules** (L2; default fights the idiom, mildly). The envelope's defaults suit a pluck, not a pad; every slow voice needed its envelope set by hand. A note: defaults serve every kind of patch.
3. **Tile names, mixer channels, and patch notes are not shown** (L3, T3; Other: canvas). #526 draws labels, #512 shows the patch's notes, and #953 groups tiles on the canvas. Naming a mixer's channels is the same need, a listener telling the voices apart, so it joins #526.
4. **No help for a bipolar signal into Level** (T6; minor). A note, and a candidate for a short line in the Amplifier's help in a later pass.
5. **Load spikes after additions** (L1; not judged). See Limits.

## Where the findings go

- **Fixed in this pull request:** item 1; T1 (Counter, Compare), T2 and T7 (the new explainer), T4 (Getting started).
- **Already filed:** #526 (labels), #512 (patch notes), #953 (canvas groups).
- **Added to #526 (item 3):** a mixer's channels get names, saved in the patch, shown beside each input and level, and read by a screen reader. Until then the tile could show the name of the module feeding each input.
- **For Brylie to try on a real device:** add a module to a playing patch and watch the load figure, to see whether the spike in Limits is real.
- **Notes:** items 2 and 4.

The lens card's shape held for this run. One question did not fit its five kinds twice (items 1 and 3 here, item 1 in challenge 2): tool and display gaps. Whether the card needs a sixth kind for them is a question for Brylie.
