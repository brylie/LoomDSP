# Bowed String Specification

A bowed string with its body, calculated as it is played: violin, viola, cello, double bass, viola da gamba, and erhu. One player, or a section.

- **Kind:** living specification.
- **Status:** Implemented. Agreed by Brylie, 2026-12-16.
- **Code:** `crates/kudelma-modules/src/acoustic/bowed.rs` and `section.rs`, with what they share in `bowing.rs`; the algorithm in `crates/kudelma-dsp/src/bowed.rs` and `bowed/section.rs`.
- **Catalogue entry:** MT-ACOUS-03. **Use case and requirements:** UC13, FR-LIB-32, NFR-PERF-09.
- **Evidence:** [the viola](../research/2026-12-16-viola.md), [its techniques](../research/2026-12-16-viola-techniques.md), [the string family](../research/2026-12-16-string-family.md), [string sections](../research/2026-12-16-string-sections.md), and [erhu, viola da gamba, and fiddle](../research/2026-12-16-erhu-viol-fiddle.md).
- **Advice taken:** the module designer's, 2026-12-16.
- **Background:** [How a bow sticks and slips](../learn/how-a-bow-sticks-and-slips.md).
- **Related:** [physical instruments](physical-instruments.md), [module faces](module-faces.md), [modulation](modulation.md).

## Goal

A keyboard plays a long viola note, and the bow turns when it runs out. Then the keys are let go, and a slow LFO becomes the arm that draws the bow. Nothing is recorded.

## Names and IDs

Two modules in the category Acoustic, with the same controls for the player:

| Module | ID | What it is |
|---|---|---|
| Bowed String | `core.acoustic.bowed-string` | One player for each voice |
| String Section | `core.acoustic.string-section` | Two to twelve players for each voice |

*Why two:* a section of eight costs eight times as much, and has three controls that one player does not need.

## Behaviour

### Ports

| Port | Kind | What it does | Unpatched |
|---|---|---|---|
| Pitch | Input | The note. It is followed at once, for slides and vibrato. | Middle C |
| Gate | Input | The bow is on the string and moves while the gate is high | Silent |
| Velocity | Input | How much of Speed the bow has, followed while the note is held. For Pizzicato, how far the string is pulled, read when the note starts. | 1 |
| Arm | Input | Where the arm is. Moving it draws the bow, with no gate needed. | Still |
| Out | Output | The sound, one channel for each voice | |
| Bow | Output | Where on the bow the string is, from 0 at its start to 1 at its end. Not on a section. | |
| Turn | Output | A trigger each time the bow begins to go the other way. Not on a section. | |

### Controls

| Control | Range | Default | What it does |
|---|---|---|---|
| Instrument | Violin, Viola, Cello, Double bass, Viola da gamba, Erhu | Viola | The body, the length of the bow, and how long the string rings |
| Technique | Détaché, Legato, Martelé, Staccato, Spiccato, Tremolo, Harmonic, High harmonic, Pizzicato | Détaché | What the bow or the hand does with a note ([techniques](#techniques)) |
| Speed | −0.6 to 0.6 m/s | 0.2 | How fast the bow moves. Below 0 it moves the other way. |
| Weight | 8 to 150% | 40% | How hard the bow presses, as a share of what the string bears. The note holds from about 10 to 60%. Past 100% it growls, and the note is still heard. |
| Position | 4 to 25% | 10% | Where the bow is, from the bridge |
| Bow length | Endless, Turns | Turns, and Endless on a String Section | What happens at the end of the bow |
| Body | 0 to 100% | 80% | From the string alone to the body alone. The string alone has the body's low cut and its high cut too. So the slow push of a bow that turns is not heard, and nothing sounds far above the body |
| Mute | 0 to 100% | 0% | A weight on the bridge |
| Hair | 0 to 100% | 40% | How rough the bow's hair is, which is its noise |
| Vibrato | 0 to 50 cents | 12 | How far the hand rocks the pitch up and down, about six times a second. At 0 the hand is still (rule 18). |
| Seed | 1 to 65535 | 1 | Picks the noise of the hair, how the hand drifts, and the players of a section. A new one begins with the next stroke (rule 15). |
| Octave | −4 to 4 | 0 | Shifts the pitch in octaves. In the inspector only. |

A section also has:

| Control | Range | Default | What it does |
|---|---|---|---|
| Players | 2, 3, 4, 6, 8, 12 | 8 | How many play |
| Difference | 0 to 100% | 50% | How much the players differ in tuning, time, bow, and body |
| Wander | 0 to 100% | 100% | How far each player's bow and pitch drift inside a held note (rule 19). At 0 they hold still. |
| Lean | 0 to 100% | 100% | How softly a slow Legato note begins (rule 20). At 0 every note starts as the bow alone starts it. |

*Why Wander and Lean are two:* one is about a note that is held, the other about how a note begins. A player who wants a held chord to live but a quick start, or the other way, needs them apart. Difference covers neither: it says how far the players are from each other, and these two happen inside each player over time. At Difference 0 the players still wander, each their own way.

### Techniques

The names are the ones that players and scores use. In plain words, Détaché is "separate", Legato "tied", Martelé "hammered", Staccato "detached", Spiccato "distinct", Tremolo "trembling", and Pizzicato "plucked". Martelé is near to what a score marks "marcato". The Bowed String's help page explains each, and the String Section's says which are held and which are short.

| Technique | What happens |
|---|---|
| Détaché | A new stroke for each note, as long as the note is held |
| Legato | The bow goes on, so the notes run into each other |
| Martelé | A hard, biting start and a short stroke |
| Staccato | A short stroke that the bow itself ends. It draws for 120 ms, or for nine waves of the pitch the note starts on when that is longer, as a low string needs more time to speak. Then the bow slows down and eases off for 200 ms, and comes to rest on the string. So the note fades, and the string is let go without a pluck. |
| Spiccato | The bow drops on the string and springs off, and the string rings a little |
| Tremolo | Very fast strokes, there and back, with a light bow (70% of the Weight) |
| Harmonic | A finger touches the middle of the string. It sounds an octave up. |
| High harmonic | A finger touches a quarter of the string, under a light bow. It sounds two octaves up, thin and soft. |
| Pizzicato | A finger plucks the string, nearer its middle than the bow would be. It rings for less than half as long as a bowed string does, because a soft finger stops it. |

### Rules

1. **Weight follows speed and position by itself,** so one setting fits every stroke. From about 10 to 60% the note holds.
2. **The bow gathers speed only as fast as gives a clean start.**
3. **A fast bow runs out sooner.** A viola's bow at 0.2 m/s lasts about 3 seconds.
4. **A still bow is silent.**
5. **Pitch stays true while Weight is below 60%.** Above that it goes flat and grows rough, and past 100% it growls. The note is still heard in the growl. *Why:* a real string pressed this hard loses its pitch, and becomes noise. No section plays so. So past 70% the weight comes ever nearer to a highest one, which is less near the bridge.
6. **Every note is about equally loud at the defaults.** Half of the loudness that a faster bow gives is evened out.
7. **A note takes its technique when it starts,** and keeps it. A change is heard at the next note.
8. **Martelé, staccato, and spiccato strokes are played to their end,** however short the key is down.
9. **An instrument can play outside its normal range,** where the limits are not promised. The pitch stops at 30 Hz and at 4,410 Hz. Octave adds whole octaves to the note, on the pitch as it is read, so a slide still follows. It acts at once, as Pitch does, and a note it pushes past those limits stops there. In the highest notes of the violin, viola, and erhu, the tone changes a little with the sample rate. A High harmonic gets there soonest, as it sounds two octaves up: it goes no higher than 4,410 Hz, and at 3,520 Hz it is 4 to 12 cents flat. Far below a violin's body, the heaviest and fastest bow passes full scale by a few percent: 1.06 at 30 Hz. *Why:* such a growl is noise near 3 kHz, where the violin's body is at its strongest ([against recordings](#against-recordings)).
10. **Each player in a section is a whole instrument.** Nothing is copied or blurred. The bows of a section are endless unless Bow length says Turns. *Why:* the players of a real section turn their bows at moments of their own, so that a listener hears no turn. A bow that turns drops its note by 13 to 30 dB for a moment, and twelve of them are heard as popping.
11. **Bow goes up with one stroke and down with the next.** It tells the place on the bow, so a patch can see the turn coming. An endless bow goes up, or down when Speed is below 0 or the arm moves back. After each length it goes on from the other end.
12. **Turn fires when the bow really begins to go the other way:** at its end, when the arm turns, with each turn of a Tremolo bow, and when Speed crosses 0. With Bow length at Turns, a new stroke turns it too, also one after a rest, as long as the bow has at least a tenth of its length ahead of it that way. With less, the stroke goes on the way it has room, as a player near the end of the bow does, and Turn does not fire. *Why:* a stroke that starts into the end of the bow turns at once, and the note starts with that turn. Measured on the double bass, such a note was 8 dB quieter over its first 300 ms than the same note from rest. The tenth is our own number. It does not fire for a Legato note, which goes on in the same bow, or for the first note. An endless bow has no end and goes on the same way with a new stroke, so only the arm, Speed, and Tremolo turn it.
13. **A new Instrument plays at once,** and what rang fades in a few milliseconds. *Why not at the next note, as on a plucked string:* an arm that moves has no note to wait for.
14. **Players who join or leave a section fade in 20 ms,** and the level follows how many are heard. A player who joins uses the first player's technique until the next note. Their bow starts at the same place and goes the same way. In a Tremolo each player trembles at their own pace, up to 15% from 6.5 times a second, so the bows of a section never turn together for long.
15. **The same Seed gives the same sound.** Each voice has its own noise and its own players, and the Seed decides how each player differs. A new Seed begins with the next note, for the noise of the hair and for the players alike. With the arm alone it begins when the bow next starts, from rest or as it turns, at most 20 times a second. *Why not at once:* other players bring other bodies, which must be built. An LFO on Seed would build them at every sample, and nothing would sound. So a random value for each note gives new players for each note.
16. **A section is about as loud as one player,** so one module can take the other's place. At the usual settings it is 2 to 4 dB softer (measured 2026-12-16; the [first sketch](../research/2026-12-16-string-sections.md) was 4 to 7 dB softer). *Why not the same:* twelve players who move as one must stay below full scale. At full bow speed and the usual Weight they come to 0.45 at most, and with a heavy one to 0.7 at most, from each instrument's lowest note up. A peak above 0.8 bends softly and never reaches full scale. A heavy, fast bow hardly comes to the bend within the range, and an arm that is thrown about does. Far below the range, where nothing is promised (rule 9), a heavy, fast bow would pass full scale without it: twelve erhus come to 1.1 at 42 Hz, with the bow near the bridge.
17. **The bodies of the erhu and the viola da gamba are our own numbers,** and the help page says so plainly.
18. **The hand is never quite still.** A player rocks the finger on the string, and the pitch swings with it. On a Bowed String the swing starts 80 ms after each note and grows to its width over 250 ms, as the finger lands and then begins to rock. It rocks 5.8 times a second, each Seed at a pace of its own within 5%. Its pace drifts by up to 4% and its width by up to 20%, and between the swings the pitch wanders by up to 13% of the width, a new drift every 0.45 s. In a String Section each player's hand rocks at 5.6 times a second, at most 0.7 apart, and the hands rock from the start of a note. A Harmonic and a High harmonic have no vibrato: the finger only touches the string. A patched pitch moves the note as well. *Why on by default:* players do it without thinking, and a held note without it stands still ([against recordings](#against-recordings)). *Where the numbers come from:* string players swing by 0.2 to 0.35 of a semitone from top to bottom (J. Meyer, "Zur Klangwirkung des Streicher-Vibratos", *Acustica* 76, 1992), so 12 cents either way is inside their range. The pace is the median of 116 held notes in the pieces of the CNSM violin dataset, where the hands rock 5.4 to 6.1 times a second and swing 25 to 36 cents either way. The wait, the growth, and the drifts are our own numbers.
19. **In a section, each player's bow and hand drift slowly inside a held note.** The bow's speed and weight drift by up to 15% either way, its place by up to 10%, and the pitch by up to 3 cents, at Wander 100%. Each drift moves smoothly to a new chance value, one every 0.7 to 1.1 s, at a pace of each player's own. The Seed picks every player's drifts. Wander scales all four, and at 0 a player does not drift at all. *Why:* in the Iowa violin takes the strong partials of a held note stand 2.8 to 4.4 dB from a smooth line ([against recordings](#against-recordings)). Eight violins of a section stood 1.5 dB from it without the body's small resonances, 2.1 dB with them, and 2.3 dB with the drift too. The drift goes through the bow and the hand, so each partial moves as a real string's does, along the body's resonances, and no filter is laid on top. *Where the numbers come from:* the sizes are our own, inside the takes' movement of 0.7 to 4.4 dB and 2 to 8 cents.
20. **A slow Legato note in a section leans in.** Its bow starts at a quarter of its speed and 60% of its weight, and comes to the whole of both over 200 to 400 ms, each player in a time of their own. The players also come in spread twice as wide as for other notes: over up to 120 ms at Difference 100%, and 60 ms at the usual 50%, where other notes spread over 60 and 30 ms. At Lean 100% the first chord of a slow phrase rises in about 200 ms, where it rose in about 75 ms. The Iowa takes rise in 48 to 239 ms, and the first notes of the CNSM violin scales in 220 ms (median). A note is a gate that rises, as for every technique.
    - **The technique and how soon the note came decide it.** Only Legato leans. Détaché, Martelé, Staccato, Spiccato, Tremolo, both Harmonics, and Pizzicato keep the start they have, at every Lean. A Legato note leans fully when the last note began 0.75 s or more before it. When the last began 0.25 s or less before, it does not lean at all, and starts as it does at Lean 0. In between, the lean grows smoothly with the time. Lean scales how far down the bow starts and how much wider the players spread. A note that leans less also spreads less.
    - **The first note after silence leans fully,** as does the first note the module plays: with no last note, the time counts as long.
    - **Each voice hears only its own notes.** A polyphonic section runs as one copy for each voice ([polyphony](polyphony.md), rule 4), and a copy sees only its own pitch, gate, and velocity. So "the last note" is the last note in that voice. In one voice, a quick run speaks in time. Spread over several voices, it does not: a new note takes the voice that has been free the longest (polyphony, rule 19), so a run of eight notes a second over eight voices comes to each voice about once a second, and each copy hears a slow phrase and leans fully. For a quick run on several voices, turn Lean down, or assign Velocity to Lean with a negative depth, so a soft key leans fully and a hard one hardly at all. Each voice reads its own velocity. Lean's help text gives this as a tip.
    - *Why the time since the last note:* a quick run must speak in time, and a run is notes that come soon after each other. *Why not velocity:* Velocity unpatched is 1, so a rule on velocity would turn the lean off for anyone who has not patched it. Velocity also already sets the bow's speed through the note (Ports), so a soft key already begins softly. *Why only Legato:* the other strokes are the quick and hard ones, and they were not heard with a lean. *Why not more for several voices:* telling a polyphonic run from a slow phrase needs the time since the last note in any voice, which only the module that hands out the voices knows. *Where the numbers come from:* our own, from a listening round (Brylie, 2026-12-24). The 0.25 and 0.75 s limits are our own.

### Face

The part of the string next to its bridge, where the bow goes: a third of it, broken off at the right by two short strokes. A band shows how far the string swings. It opens from the bridge.

The bow crosses the string at Position, and the handle there moves Position alone. The bow slides as it is drawn. The string touches its one end when none of it is used, and its other end when all of it is, so the player sees the turn coming. It is an outline when the string is still, and filled while it sounds. It is wider when Weight is higher, and past 100% it has teeth on both edges. An endless bow is as high as the face.

A section shows one thin bow for each player, side by side round Position. They all move as the first player's does. *Why not each on its own:* the face shows how many play and when the bows turn. How far the players are apart is heard.

A section's face tells its six instruments apart. It shows all six strings, one above another, by their lowest note from the top: Erhu, Violin, Viola, Viola da gamba, Cello, Double bass. Their names stand in one column at the left, in the small text, the chosen one in `surfaces.text` and the others in `surfaces.text_dim`. Every string starts at one bridge, just right of the names, and they grow longer and thicker down the column, in order of size, not to scale: the shortest is 55% as long as the longest, so it still holds a bow, and they are from 1.5 to 4 px thick. The shortest is at the top, so it ends before the words at the top right. The other five are still lines in `surfaces.text_dim`, so they never read as a signal.

The chosen string is drawn whole, from its bridge to its nut, in a row twice as high as the others. A row is a seventh of the plot's height and the chosen one two sevenths. It carries what one string shows above: the bows at Position, the swing band, and Position's handle. Position is a share of each string's own length, so the handle stands farther right on a longer string. It has no body behind it: in a row that low it would only be clutter. The readout is Position's, "Position 30%", and the words at the top right stay.

The section's face is 7 units high, one more than a Bowed String's, so the six rows have room.

With Technique at Pizzicato there is no bow, and the band has its corner at Position, like the handle. The hand itself plucks 2.5 times as far from the bridge, and never farther than 45% of the string: from Position 18% up it stays there. *Why not draw it there:* the corner would leave the handle that moves it, and the third of the string that is drawn is too short for the highest positions. Speed, Weight, Hair, and Bow length do nothing then.

The words at the top right are the one thing a player most needs to know. The first of these that is true is shown:

1. "Rings 600 ms" when the string is plucked.
2. "Still" when Speed is 0.
3. "Growls" when Weight is past 100%.
4. "Endless" when the bow of a Bowed String has no end. A section's bows are endless as a rule, so a section says how many play.
5. "8 players" on a section.
6. "Bow 3.2 s", how long one bow lasts at this Speed.

## Against recordings

The string gives a wave whose partial `n` is `1/n` as high as the first, a sawtooth, at every Weight, Position, Speed, and Hair: measured on the string alone, the brightness moves by 0.02 octaves over these controls. So the body's tone filter alone sets how bright a note is. What a recorded note has above or below a sawtooth is the body's, the player's, and the room's together.

**Method.** One rule for the recording and for the voice. The note starts where its level first passes 40 dB under its peak. Brightness is the mean frequency from 80 Hz to 12 kHz, weighted by power (J. M. Grey and J. W. Gordon, 1978), over the first 80 ms for the attack and from 180 to 550 ms for the body. The rise is the time from a tenth to nine tenths of the highest level in the first 300 ms (J. M. Grey, 1977). Both are the review tour's own measures ([comparing offline](../dev/acoustic-review.md)). The level of each partial over the steady part, against a sawtooth, was read with a script of our own in the same way for both.

**Recordings.** The fortissimo arco takes of the University of Iowa Musical Instrument Samples (University of Iowa Electronic Music Studios), measured on 2026-12-20: five of the violin, two of the viola, two of the cello, and two of the double bass. The violin's numbers are fitted to all five of its takes, also to the two that the review's list keeps in reserve, so none of them is a test that the fit has not seen. The repository holds none of them, only these numbers.

Brightness, as the voice at velocity 127 against the take, in octaves. Below 0 the voice is duller.

| Take | Recorded, attack and body | Ours, attack and body | Rise: recorded, ours |
|---|---|---|---|
| Violin E5, E string | 3,455 and 2,167 Hz | −0.75 and −0.06 | 119 ms, 69 ms |
| Violin E5, A string | 1,816 and 1,933 Hz | +0.18 and +0.10 | 48 ms, 69 ms |
| Violin G5 | 2,426 and 2,049 Hz | −0.55 and −0.31 | 239 ms, 67 ms |
| Violin A5 | 2,323 and 3,844 Hz | −0.40 and −1.12 | 204 ms, 71 ms |
| Violin C6 | 2,424 and 2,391 Hz | −0.21 and −0.19 | 91 ms, 64 ms |
| Viola C4, C string | 451 and 456 Hz | −0.03 and 0.00 | 281 ms, 62 ms |
| Viola C4, G string | 605 and 747 Hz | −0.45 and −0.71 | 203 ms, 62 ms |
| Cello C3 | 337 and 326 Hz | −0.25 and 0.00 | 63 ms, 39 ms |
| Cello E3 | 236 and 312 Hz | +0.26 and −0.10 | 233 ms, 37 ms |
| Double bass E1 | 158 and 142 Hz | +0.07 and +0.19 | 200 ms, 123 ms |
| Double bass A1 | 170 and 156 Hz | −0.02 and +0.10 | 160 ms, 110 ms |

What the takes showed, and what follows from it:

- **Violin.** The partials of the five takes stand 3 to 10 dB over a sawtooth from 1.6 to 6.3 kHz, against the first partials near 800 Hz, and fall from there by about 6 dB in each third of an octave. So the bridge's hill is 10 dB at 3 kHz, and the high cut is at 8 kHz. A hill of 6 dB at 2,300 Hz under a cut at 5,500 Hz lies 6 to 10 dB under the takes from 3 to 10 kHz, and leaves the body of each note 0.3 to 1.5 octaves duller than its take.
- **Double bass.** The partials of the two takes fall under a sawtooth from 250 Hz up: by 9 dB near 800 Hz and by 14 dB near 2 kHz, against those from 80 to 160 Hz. So the body has a shallow, wide dip of 3 dB at 700 Hz in the place of a bridge's hill, and its high cut is at 2,000 Hz. With a hill of 6 dB there and a cut at 2,500 Hz, both notes are half an octave brighter than the takes. These numbers follow the two takes, so the match in the table is no test of them: no other take of a double bass was measured. By the tour's measure of noise its attack is 7 to 14 dB more like noise than the takes. That measure counts the fall of the high partials too, and not only the noise of the hair.
  A dip of 9 dB at 1 kHz under a cut at 1,700 Hz fits the body of the two takes more closely, within 0.1 octaves, and their attack less closely. It is not used. *Why:* each note is made equally loud, so a body that gives so little above 800 Hz has its high notes and harmonics made much louder, and the push of the bow under them with them. With that body, random settings in the lab come to full scale. With this one they come to 0.91, and a section to 0.92.
- **Every instrument.** A fifth of the sound is the string alone, at the usual Body. If it passed beside the body's high cut, a partial above the cut would never be more than 14 dB under the string's own. In the takes of the cello and the double bass they lie 20 to 50 dB under it from 4 kHz up. So the string alone goes through the high cut too, and every curve goes on falling above its cut.

Open, and why:

- **Violin A5** is 1.1 octaves duller in its body. In that take the fifth and sixth partials, at 4.4 and 5.3 kHz, are as high as the first. A wide hill that gave A5 so much would make C6 brighter than its take. A narrow peak fitted to one take of one violin would be that violin, not a violin.
- **The violin's steady noise** goes through the hill too. At the usual Hair it lies inside the spread of the takes, and 2 to 5 dB over three of them.
- **The violin's attack** is 0.2 to 0.75 octaves duller than the four E string takes. Their first 80 ms are mostly the noise of the bow before the string speaks, 10 to 23 dB more like noise than ours. The takes also rise more slowly than the voice, in 48 to 239 ms against 64 to 71 ms: a fortissimo player leans into the note. A String Section's slow Legato notes lean in (rule 20) and rise about as slowly as the takes. A Bowed String still rises in 64 to 71 ms.
- **The viola's G string take** is 0.7 octaves brighter than its C string take at the same pitch. One voice has one colour for a pitch, and it follows the C string.
- **The cello and the viola fall faster than the voice** above 1 and 2.5 kHz, by 10 to 15 dB, in these takes. The brightness does not show it, since little power lies there. Their bodies do not follow these takes there.
- **Movement inside a held note.** Inside the steady part of a take, the level of each strong partial (within 20 dB of the strongest) moves by 0.7 to 4.4 dB and the pitch by 2 to 8 cents, as standard deviations. A test wave with a known movement reads back rightly, and noise as strong as in the takes moves a still wave by 0.5 dB at most. On five violin takes, the movement faster than half a second is 1.2 to 2.9 dB, and neighbouring partials stand 2.8 to 4.4 dB from a smooth line. Over twelve violin notes from A4 to E6 at the defaults, the voice moves by 1.6 dB and stands 3.0 dB from a smooth line (medians), and its pitch by 6.7 cents. Without its hand, a held note moves by 0.1 to 0.2 dB, as a wave that does not change through a filter with a few wide peaks does. Two things make the movement, and both are needed. A real body has dozens of narrow resonances above 1 kHz, which a violin's tone needs (M. V. Mathews and J. Kohut, "Electronic simulation of violin resonances", *JASA* 53, 1973), and a pitch that wanders moves each partial up and down the side of one (C. E. Gough, 2005). So the body has many small resonances ([recipe](#recipe)), and the hand rocks (rule 18). The held notes of the CNSM violin scales, played without vibrato, move by only 0.5 to 1.1 dB. A section of eight violins with the small resonances and its drift (rule 19) moves by 2.8 dB faster than half a second, stands 2.3 dB from a smooth line, and its pitch by 4.7 cents. Eight players who beat against each other move the level already, so what the drift adds is partials that stand apart.
- **A harder bow is no brighter.** Velocity changes the level of a note and hardly its colour: 699 Hz at velocity 20 and 788 Hz at 127 on one violin note, a sixth of an octave. On a real string a heavier bow makes a sharper corner and more high partials (L. Cremer, 1981). There are only fortissimo takes to measure, so this waits.

## Recipe

Two travelling waves, friction that sticks and slips and lags a little, a limit for the weight, a tone filter for the body, and the body's many small resonances after it.

The small resonances come from a network of four delays, 5 to 9 ms long on a violin and longer on a larger body, mixed by a Hadamard matrix. Each delay has a low-pass filter in its loop, so a resonance dies sooner the higher it is (J. Stautner and M. Puckette, "Designing multi-channel reverberators", *Computer Music Journal* 6, 1982; J.-M. Jot and A. Chaigne, "Digital delay networks for designing artificial reverberators", AES 90th Convention, 1991). Near 1 kHz they die in 60 ms and near 4 kHz in 21 ms, as the bridge admittance of the three violins of the CNSM dataset does: 55 and 20 ms. No frequency dies slower than half as long again as near 1 kHz, so where one low-pass filter cannot fit both times, the lowest ones never ring on for seconds. Only what lies above 400 Hz on a violin goes in, as below that the few body resonances stand apart, and the tone filter gives them. Above it, the plain sound gives way to the network: 80% of its power's root at the usual Body. That share is fitted to the movement of the Iowa violin takes ([against recordings](#against-recordings)). Where the plain sound and the network meet out of step, a narrow dip holds a partial down, as on a real body: at the usual Body about 3% of the frequencies above 400 Hz are 15 dB down or more, and the viola's D5 loses its fundamental that way. In the CNSM violin scales, 2% of the held notes above 400 Hz have a fundamental 15 dB or more below their next three partials. The erhu's skin has none of these resonances. Nothing goes back from the body to the string. The table that evens the notes (rule 6) uses the network's exact answer at each partial, averaged over a semitone, as the hand rocks the note across that much. The tops of the violin's and the double bass's filters are fitted to recordings ([against recordings](#against-recordings)). The friction's curve and the clean start are from K. Guettler, "On the creation of the Helmholtz motion in bowed strings", *Acta Acustica* 88, 2002, which a research agent read.

The first texts on the rest were not opened: M. E. McIntyre, R. T. Schumacher, and J. Woodhouse, 1983, on the waves; J. C. Schelleng, 1973, on the weight; and E. Rabinowicz, 1958, and A. Ruina, 1983, on friction that lags. Our tests measure the pitch, the attack, and the weight that the string bears.

## Acceptance criteria

- [x] Each instrument meets the [limits](physical-instruments.md#limits), and each semitone of its normal range is within 5 cents. A section counts its cost and memory for each player. One player with a still hand costs 0.29% of real time, and 64 of them 15.7%. The body's small resonances cost about a sixth of that. At its usual Vibrato of 12 cents the hand costs about 7% more: 64 players of a ten-second tune cost 15.8% with it and 14.8% without. 64 players in sections are over the limit of 16%: about 2 to 5% more than one player each. A section's drift and lean (rules 19 and 20) are worked out once every 32 samples, with a few multiplies for each player in each sample: the same slow phrase of 32 players, timed in turns with and without them, differed by less than the machine's own noise, about 6%. *Why:* every hand rocks, so the pitch of each string moves all the time, and its delays follow it. While a hand rocks round the same note, the string keeps its loss filter and the delay that filter adds, and the reading weights are worked out again only once the delay has moved by 0.008 samples: four times the fastest movement in each sample that still counts as slow. That makes a player a little dearer than a single string. These small differences in sound are known too. The lab's tolerances stay as they are, and the modules ship with them (Brylie, 2026-12-16):
  - **Nearly the same sound at 96 kHz.** The lab proposes 1.5 dB in each octave. The highest notes differ by more: the violin 5.0 dB, the viola 1.3 dB, the erhu 3.1 dB, and 3.4 dB at 44.1 kHz. The violin's highest note sits on the steep side of a dip between two small resonances, so the few cents its pitch differs from rate to rate change its level. Sections of violins differ by 3.3 dB, of violas by 1.8 dB, and of double basses by 2.0 dB. *Why:* a period of a high note has few samples, so the slip and the body's highest cut differ a little from rate to rate. At 44.1 kHz all but the erhu are within 1.5 dB.
  - **Even loudness in a section.** The softest and the loudest note of the violins are 7.1 dB apart, and of the violas 7.0 dB, over the lab's tolerance of 6 dB. The cellos are 3.9 dB apart, and the double basses 5.0 dB. The players' drift (rule 19) changes, by chance, how the players beat against each other, mostly through its few cents of pitch: on one note it moves a section of violas by up to 4.7 dB. Without it the violins were 4.8 dB apart and the double basses 7.1 dB. One player is 0.9 to 3.6 dB: the violin 3.6 dB, as the small resonances make some notes stronger than others, as on a real body. *Why:* players who differ come together and drift apart by chance.
- [x] The small resonances die as a violin's do (`the_resonances_die_as_a_violins_do`), keep the level (`the_network_keeps_the_level`), and their exact answer is what a sine gets at every rate and size (`the_exact_answer_is_what_a_sine_gets`).
- [x] The hand waits for the finger (`the_swing_waits_for_the_finger`), rocks about 5.8 times a second by about its width (`the_hand_rocks_as_a_players_does`), alike at every rate (`the_hand_rocks_alike_at_every_rate`), and at Vibrato 0 leaves the note exactly as it is (`a_still_hand_leaves_the_note`).
- [x] At Wander 0 and Lean 0 a section sounds as it did before them, with the body's small resonances: the render `string_section` had then is kept, and matched (`string_section_still`). It is not the sound of the String Section before the small resonances, which change it at every setting.
- [x] A held note drifts more than a still one (`a_held_note_wanders`), and its pitch by no more than 3 cents (`the_pitch_wanders_little`).
- [x] A slow Legato note leans in and comes to its whole bow (`a_slow_legato_note_leans_in`), and so does the first note after silence (`the_first_note_after_silence_leans`).
- [x] A quick Legato run in one voice does not lean (`a_quick_run_speaks_in_time`), and every other technique is exactly the same at every Lean (`only_legato_leans`).
- [x] The same run, eight notes a second, handed round eight voices as Note input hands them out: at Lean 100% each voice leans, as rule 20 says, and at Lean 0 every note starts as the bow alone starts it (`a_run_over_eight_voices`).
- [x] A keyboard alone plays it, and so does an LFO on Arm alone.
- [x] A bow at Weight 150% keeps the note in its growl (`a_growl_keeps_its_note`), more weight is never less (`more_weight_is_never_less`), and a heavy bow still speaks (`a_heavy_bow_still_speaks`).
- [x] Staccato fades while the bow slows down, and is then gone, sooner than Spiccato (`staccato_is_short`), speaks on the lowest note of each instrument (`a_low_staccato_speaks`), and High harmonic is softer than a bowed note (`a_high_harmonic_is_soft`).
- [x] An arm that moves after any stroke starts the string gently (`an_arm_starts_gently_after_any_stroke`).
- [x] An LFO on any control makes no click.
- [x] Bow runs from 0 to 1, and Turn fires once for each turn.
- [x] A change of Technique during a note is not heard in that note.
- [x] Output is the same for every block size and every run.
- [x] The violin's body is within a third of an octave of four of its five Iowa takes in brightness, and the double bass's within a fifth of an octave of both ([against recordings](#against-recordings)). The body's curves hold it (`the_violin_is_bright_up_to_six_kilohertz`, `the_double_bass_falls_from_its_low_partials`, `the_plain_wave_has_the_high_cut`).
- [ ] Octave 0 plays as before, bit for bit; Octave −1 on middle C plays the C below, within 1 cent where the instrument is in tune; and a note pushed past the range plays as the range rule says.

## Out of scope

Bowed chords on one voice, strings that ring in sympathy, and the erhu's own strokes and finger slides.
