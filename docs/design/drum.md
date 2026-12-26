# Drum Specification

A skin that is struck, calculated as it is played: timpani, tom, bass drum, snare drum, frame drum, hand drum, and the kick drum of a drum kit.

- **Kind:** living specification.
- **Status:** Implemented. Agreed by Brylie, 2026-12-16.
- **Catalogue entry:** MT-ACOUS-07. **Use case and requirements:** UC13, FR-LIB-32, NFR-PERF-09.
- **Evidence:** [Drums](../research/2026-12-15-drums.md), [Kit drums](../research/2026-12-21-kit-drums.md).
- **Advice taken:** the module designer's, 2026-12-15.
- **Background:** [How struck things ring](../learn/how-struck-things-ring.md).
- **Related:** [physical instruments](physical-instruments.md), [module faces](module-faces.md), [modulation](modulation.md).
- **Code:** `crates/kudelma-modules/src/acoustic/drum.rs`; the algorithm in `crates/kudelma-dsp/src/skins.rs`.

## Goal

A trigger plays a tom, and a hard one makes it fall in pitch. A random source moves the stick over the skin, so no two strokes are alike. Nothing is recorded.

## Name and ID

Drum, `core.acoustic.drum`, in the category Acoustic.

## Behaviour

### Ports

| Port | Kind | What it does | Unpatched |
|---|---|---|---|
| Pitch | Input | The tuning of the skin, followed while it rings, as a timpani's pedal does | The instrument's usual note |
| Gate | Input | A rising edge strikes | Silent |
| Velocity | Input | How hard: louder, brighter, and a deeper fall of pitch | 1 |
| Out | Output | The sound, one channel for each voice | |

### Controls

| Control | Range | Default | What it does |
|---|---|---|---|
| Instrument | Timpani, Tom, Bass drum, Snare drum, Frame drum, Hand drum, Kick drum | Tom | Which skin plays |
| Hardness | 0 to 100% | 50% | From felt to wood, or from the palm to the fingers. On the kick drum, from a soft felt beater to a hard plastic one. 50% is the usual one. |
| Position | 0 to 100% | 50% | Where it is struck: 0% at the rim, 100% in the middle. 50% is the instrument's usual place. On the snare drum, the stick catches the hoop below about 8%: a rimshot. |
| Pitch drop | 0 to 3 | 1 | How far a hard stroke falls, as a multiple of the real drum's fall |
| Ring | 0.2 to 3 | 1 | How long the main tone rings, as a multiple of its usual time. On bass drum, turn up to 3 for the long concert tail. |
| Damp | 0 to 100% | 0% | A hand on the skin. On bass drum, halfway gives a short, muffled stroke. Fully up stops the ring. |
| Snares | 0 to 100% | 60% | How loud the wires are. Shown for the snare drum. |
| Snare tension | 0 to 100% | 40% | Tighter wires need a harder stroke, and stop sooner. Shown for the snare drum. |
| Variation | 0 to 100% | 50% | How much one stroke differs from the next, as a player's do: its strength, its place and how hard the stick or beater lands. 0% repeats every stroke exactly. |
| Seed | 1 to 65535 | 1 | Picks the upper ring of the bass drum, the sound of the snare wires, and how the strokes vary. Each voice has its own repeatable pattern. |
| Octave | −4 to 4 | 0 | Shifts the pitch in octaves. In the inspector only. |

### Rules

1. **Controls are relative to the instrument,** so a new Instrument moves no knob.
2. **Instrument, Hardness, and Position act at the next stroke.** The others act at once, with no click.
3. **The note is the pitch the drum settles on.** A hard stroke starts above it.
4. **A stroke takes half of what rings first,** so a roll builds up a little and stays bounded.
5. **There is no list of techniques.** A slap is a hard hand near the rim, and a bass stroke is a soft one in the middle.
6. **The gate's end does nothing.** Damp stops a drum.
7. **Pitch is a switched input.** With no cable, each drum plays its own usual note, and what rings keeps its note until the next stroke. *Why:* one number cannot be the usual note of a bass drum and of a hand drum, and a drum with no tuning cable has to sound like itself. A cable tunes it in the usual way, so a timpani plays a melody.
8. **The hand drum is a mix of two measured drums,** so it carries no tradition's name.
9. **Ring and Damp do different jobs.** Ring sets the free decay. Damp takes energy from what is already ringing. On bass drum, a hand in place at the next stroke also weakens the lowest mode and brings out a thump near twice the note. Moving the hand after the blow never changes the pitch or brings back lost energy.
10. **The same seed repeats the same performance.** It picks the fine detail of the snare wires, the upper ring of the bass drum, and how the strokes vary. Changing it leaves the skin ringing.
11. **Variation is a player's hand.** Each stroke lands a little harder or softer, a little nearer the rim or the middle, and with a slightly harder or softer touch than the one before. At 100% the strength moves by up to 18% (about 1.5 dB), the place by up to 5% of the knob and the hardness by up to 10%, most often by less. The hardness moves the high tones most: two takes of one VCSL stroke differ by 2 to 4 dB in each third of an octave above 1 kHz, and much less below. The draws come from the seed. At 0% every stroke with the same velocity is the same. *Why:* a real player never strikes twice alike, and an exact repeat sounds like a machine. Velocity still sets the accent, so a programmed rhythm keeps its shape.
12. **A rimshot is a stroke at the rim.** On the snare drum, a stick that lands within the outer 12% of the way to the middle also hits the metal hoop, and the hoop and shell ring with many close tones from 360 to 1400 Hz. At the rim itself the hoop takes most. This is not a separate technique: it is a place, as rule 5 says.
13. **The kick drum has two skins and the air between them.** Its lowest mode splits in two: one where the skins move together, near the note, and a stronger one 1.43 times higher where they move apart. Something soft inside rests on the batter skin, so the skin dies fast and the punch is short. The beater's click is the skin's own high modes, which the felt or plastic wakes and the filling stops within a few milliseconds.
14. **Octave moves the note by whole octaves.** With a cable in Pitch it adds to the cable's note, so a slide still follows. With none it moves the drum's usual note. It acts at once, as Pitch does.
15. **The note stops at 8 Hz and at 20,000 Hz,** a cable's note and a moved usual note alike. A mode of the skin at 45% of the sample rate or above is left out. *Why:* these are the limits the module already has, written down so that Octave adds no rule of its own.

### Face

The skin from above, as a true circle. A dot is Position, and drags across from the left rim to the middle. A ring round it is the mallet: wide and faint for a soft one, small and bright for a hard one. Rings spread from the dot as far as the skin swings, up to the rim, and shrink back as the sound dies. On the snare drum, two straight lines across the skin are the wires, and they grow thick when they rattle. The readout is Position alone. The kick drum is drawn as the other skins, until the designer gives it its own look. The words at the top right are how long the skin rings, with Ring and Damp counted in ([the body form](module-faces.md#the-body-form)).

## Recipe

The low modes of the round skin each have a pitch, a level and a time to fall by 60 dB. A hard blow stretches the skin and raises these pitches together. See H. Fletcher and I. G. Bassett, "Some experiments with the bass drum", *JASA* 64(6), 1978, figure 1 and tables II and III, and S. Dahl, "Spectral changes in the tom-tom related to striking force", *TMH-QPSR* 38(1), 1997.

On tom, bass drum and snare drum, a few short tones stand for clusters of higher modes. They follow the tuning cable but stay still during the fall. Sweeping each through the fall would give one clear sliding note where the recording has many close tones. The tom has a short strong mode at 1.75 times the note.

On the bass drum, four bands of seeded noise stand for the close modes that keep ringing after the blow. Each fades at its own rate. The mallet excites them and a hand stops them with the skin. The room is separate. The idea of adding filtered noise to tones comes from X. Serra and J. O. Smith, [Spectral Modeling Synthesis](https://mtg.upf.edu/node/251), 1990. The band levels and decay times are our own fit to VCSL Bass Drum 2. The muffled stroke is our own fit to VCSL Bass Drum 1.

At 40 Hz, the lowest mode of the bass drum takes four seconds to fall by 60 dB. Ring at 3 gives twelve seconds. At half Damp, the thump near 84 Hz grows as two short modes start in opposite directions and one dies away first. Only the next strike takes this shape. The hand also takes energy from every mode and band already ringing.

The snare wires leave the skin only above a threshold. Their return takes time, so the stick speaks before the rattle. The wires can keep moving after the skin falls below the threshold. Tighter wires land sooner and need more movement to lift them.

The wires also take energy from the skin. The wires that land on the lower skin take a little of its motion in every sample, so the skin dies sooner and has no single clear tone. Wires at rest on the skin take a quarter as much as thrown ones. With Snares at 0 they take none, and the skin rings as it does with the wires off. In VCSL Snare Drum, Modern 1, v6, the skin near 200 Hz dies about nine times faster with the wires on than with them off. The model's dies about six times faster. The method is our own.

The standard texts on the skin (P. M. Morse, 1948) and on modal synthesis (J. M. Adrien, 1991) were not opened. A test checks the skin's numbers. The [evidence](../research/2026-12-15-drums.md#sources) names the source of each drum's numbers.

### The kick drum

The kick drum is the bass drum of a drum kit: 50 to 56 cm across, with a batter skin, a skin in front, and the air shut between them. The air couples the two skins, so the lowest mode splits in two, as on the tom and the snare drum (T. D. Rossing, *Physics Today*, March 1992). Its usual note is 50 Hz, and it is the strongest part of the sound. A partner mode just above it dies within 0.1 s, so the low end falls fast at first and then rings on a little. A soft filling lies on the batter skin, so every mode dies within half a second. The beater is a felt or plastic head that touches for 4 ms (soft felt) down to 0.08 ms (hard plastic). A harder beater wakes more of the skin's high modes: the click. A hard blow starts about 15% sharp and settles within 0.1 s.

The levels and rings are our own fit to the kick of Karoryfer Big Rusty Drums, velocity layers 10 and 11, rr1 (CC0, by Karoryfer Samples, measured in 2026), a kit kick with a felt beater. Its own note is lower, near 30 Hz: the pitch cable reaches it. The model's third-octave levels in its first 100 ms are within about 5 dB of the recording's from 50 Hz to 4 kHz. Its high tones fall by 20 dB in 4 to 5 ms, against 2 to 5 ms in the recording. The whole sound falls by 20 dB in about 0.06 s, against 0.03 s in the recording. VCSL Bass Drum 1, a damped orchestral drum, checks the spread between two strokes.

### The rimshot

The hoop and shell of the snare drum are 32 tones, drawn from 360 to 1400 Hz with steps that never repeat. They take 0.6 to 0.3 s to fall by 60 dB, and the higher ones are weaker. The numbers are our own fit to VCSL Snare Drum, Modern 3, rimshot v2 and v4, rr1, against HitSN v5. There, a rimshot adds many close peaks in that range, 10 to 20 dB above a plain stroke, which ring for 0.5 to 1.2 s. The model's rimshot is 5.6 dB louder than its plain stroke in the octave at 1 kHz, against 7.5 dB in the recording. Its added tones stand 17 to 20 dB above their neighbours, against 11 to 22 dB in the recording.

### Strikes against recordings

The fitted levels, times and mallet settings are our own fit to the left channel of these [VCSL](https://versilian-studios.com/vcsl/) 1.2.2-RC recordings (CC0), measured in 2026. A second take checks the fit where there is one. The labels for strength belong to the recordings. They give an order, not an exact velocity.

| Drum | Takes used for the fit | What sets the numbers |
|---|---|---|
| Tom | Tom 1, high, stick, v2 to v4, rr1 | The short thump over the note and the change in the blow from soft to hard |
| Bass drum, open | Bass Drum 2, ff, mf1, mp1 | The strength of the low modes, the spread of peaks in each octave and how the octaves die away |
| Bass drum, hand on the skin | Bass Drum 1, v3, v5, v7, rr1 | The strong thump and the fall in level after it |
| Snare drum | Snare Drum, Modern 1, HitSN v3, v6 and v9 and HitNS v2 and v6, rr1. Modern 3, HitSN v4, rr1 and rr2 | The skin with the wires off, then the delay, colour and decay of the rattle with the wires on, and how much faster the skin dies with them. The weight of the skin near 160 to 200 Hz |
| Snare drum, rimshot | Snare Drum, Modern 3, rimshot v2 and v4 and HitSN v5, rr1 | The tones of the hoop and shell |
| Kick drum | Karoryfer Big Rusty Drums, kick, velocity layers 10 and 11, rr1 (not VCSL). Bass Drum 1, v5, rr1 and rr2 | The note, the third-octave levels, and how fast the beater's click dies. The spread between two strokes |

The four bands on the open bass drum centre on 350, 700, 1400 and 2800 Hz at the usual tuning. They take 1.65, 0.80, 0.51 and 0.25 seconds to fall by 60 dB at Ring 1. Their centres follow the pitch cable. Their times scale with the square root of Ring, so the extra time at the top of the control goes mainly to the low note.

The dry model leaves out the room. A room can keep high frequencies in a recording after the instrument itself has stopped making them. The [tour](../dev/acoustic-review.md#play-a-build) compares a dry voice with the recording as it stands.

The review tour compares Bass Drum 1 with Damp at 50% and Bass Drum 2 with Ring at 3. Other controls keep their defaults. The usual bass drum has no hand on the skin and a shorter free ring than the concert drum.

## Acceptance criteria

- [x] Each instrument meets the [limits](physical-instruments.md#limits), with the pitch read once it has settled. The [lab](instrument-lab.md) measures the octave levels at 44.1 and 96 kHz against 48 kHz. The largest differences are 1.2 dB for the snare, 0.3 dB for the kick drum, 1.0 dB for the bass drum and 0.6 dB for the tom. The snare's pitch is checked with Snares at 0, where it is within 0.1 cent. *Why:* with the wires on, they damp the skin so much that its tone has no single pitch, as on a real snare (VCSL Snare Drum, Modern 1, SN against NS), and a reading with them on comes out 25 to 80 cents off. The lab reads the snare's pitch with Snares at 0, and its other measurements with the wires on.
- [x] A hard stroke falls in pitch, and a soft one hardly does.
- [x] A very soft stroke on the snare drum does not rattle the wires.
- [x] A hand halfway on the bass drum brings out the thump. Ring at 3 keeps more of the low note after two seconds than Ring at 1.
- [x] An LFO on any control that acts at once makes no click.
- [x] Output is the same for every block size and every run.
- [x] The kick drum's third-octave levels in its first 100 ms are within 6 dB of the Karoryfer kick from 50 Hz to 4 kHz, and it falls by 20 dB within 0.15 s.
- [x] A harder beater makes a brighter kick.
- [x] On the snare drum, the skin near 200 Hz dies at least four times faster with Snares at the default than at 0.
- [x] On the snare drum, a stroke at the rim is at least 5 dB louder in the octave at 1 kHz than one at the usual place.
- [x] At Variation 0, two strokes with the same velocity are identical. Above 0, they differ, and the same seed repeats them.
- [ ] Octave 0 plays as before, bit for bit; Octave −1 on middle C plays the C below, within 1 cent where the instrument is in tune; and a note pushed past the range plays as the range rule says.
- [ ] With no cable in Pitch, Octave 1 plays the drum's usual note one octave up.

## Out of scope

The sound of the shell alone (a cross-stick), brushes, rubbed drums, the tabla's loaded skin, cymbals, and gongs. Sacred drums are not made.
