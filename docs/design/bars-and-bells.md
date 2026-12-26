# Bars and Bells Specification

Two modules that calculate struck solids as they are played. **Bars** plays bars and tines: marimba, vibraphone, glockenspiel, kalimba, and more. **Bells** plays a tubular bell and a singing bowl.

- **Kind:** living specification.
- **Status:** Implemented. Agreed by Brylie, 2026-12-16. Split into two modules by Brylie, 2026-12-24, because bars and bells behave differently.
- **Catalogue entry:** MT-ACOUS-01. **Use case and requirements:** UC13, FR-LIB-32, NFR-PERF-09.
- **Evidence:** [Struck bars and bells](../research/2026-12-15-struck-bars-and-bells.md).
- **Advice taken:** the module designer's, 2026-12-15. The face and the icon are drawn on the design board, under "Acoustic instruments, stage A".
- **Background:** [How struck things ring](../learn/how-struck-things-ring.md).
- **Related:** [physical instruments](physical-instruments.md), [module faces](module-faces.md), [modulation](modulation.md).

## Goal

A keyboard plays a marimba, and it sounds even from the lowest bar to the highest. An LFO changes the mallet. A slow random source moves the place that is hit. A tubular bell beats as it dies, and a knob sets how fast. Nothing is recorded.

## Name and ID

| What | Bars | Bells |
|---|---|---|
| Name | Bars | Bells |
| ID | `core.acoustic.bars` | `core.acoustic.bells` |
| Category | Acoustic, in the Sources family | Acoustic, in the Sources family |
| Default instrument | Marimba | Tubular bells |

`core.acoustic.*` is the prefix of every calculated instrument. *Why:* `phys` already means moving bodies such as springs. *Why these names:* each says what rings. "Mallets" names the tool, and a kalimba has none.

### Which instrument goes where

| Instrument | Module | Why |
|---|---|---|
| Marimba, Xylophone, Vibraphone, Glockenspiel | Bars | A bar free at both ends, struck where the player chooses. The first three have a tube under each bar. |
| Celesta | Bars | Steel bars over boxes, struck by a hammer in one place. Its modes are a free bar's, 1 : 2.71 : 5.15 : 8.43. |
| Kalimba | Bars | A tine is a bar held at one end. Its modes are a clamped bar's, 1 : 5.63 : 15.8. |
| Tubular bells | Bells | Its modes come in pairs that beat, and its pitch is heard where no mode is. It hangs, and is struck in one place. |
| Singing bowl | Bells | A bowl whose modes come in pairs that beat. |

*Why split by the pairs:* a pair of modes that beat is what a bell does and a bar does not, and the algorithm draws the same line (`Instrument::beats`). The tubular bell stays on Bells: a tube is a bar in mechanics, but its modes beat in pairs, its pitch is heard where no mode is, and it has no Position or Resonator, so it behaves as a bell. *Why two modules, not one:* bars and bells behave differently, and share no control that only one of them has. With one module, half its controls were hidden for half its instruments.

## Behaviour

### Ports

Both modules have these ports.

| Port | Kind | What it does | Unpatched |
|---|---|---|---|
| Pitch | Input | The note, read when it is struck | Middle C |
| Gate | Input | A rising edge strikes. With Let ring off, its end damps. | Silent |
| Velocity | Input | How fast the mallet lands: louder and brighter | 1 |
| Out | Output | The sound, one channel for each voice | |

Any output can be assigned to any control, so the controls have no inputs of their own.

### Controls of Bars

| Control | Range | Default | What it does |
|---|---|---|---|
| Instrument | Marimba, Xylophone, Vibraphone, Glockenspiel, Celesta, Kalimba | Marimba | Which table of numbers plays |
| Hardness | 0 to 100% | 50% | The mallet, from soft yarn to hard plastic. On a kalimba, from the flesh of the thumb to the nail. 50% is the instrument's usual one. |
| Position | 0 to 100% | 84% | Where it is hit. 100% is the middle of the bar, 0% its end. Shown for the bars that are free at both ends: the marimba, the xylophone, the vibraphone, and the glockenspiel. |
| Ring | 0.2 to 3 | 1 | How long it rings, as a multiple of the real one's time |
| Damp | 0 to 100% | 0% | A mallet or a hand left on it. At 100% only a dead stroke is left. |
| Resonator | 0 to 100% | 100% | How far the tube under the bar is open. Shown for the marimba, the xylophone, and the vibraphone. |
| Let ring | Off, On | On | On: a note rings out. Off: it stops when the gate ends. |
| Octave | −4 to 4 | 0 | Shifts the pitch in octaves. In the inspector only. |

### Controls of Bells

| Control | Range | Default | What it does |
|---|---|---|---|
| Instrument | Tubular bells, Singing bowl | Tubular bells | Which table of numbers plays |
| Hardness | 0 to 100% | 50% | The mallet, from soft to hard. 50% is the instrument's usual one. |
| Ring | 0.2 to 3 | 1 | How long it rings, as a multiple of the real one's time |
| Damp | 0 to 100% | 0% | A mallet or a hand left on it. At 100% only a dead stroke is left. |
| Beats | 0 to 4 Hz | 1 Hz | How fast the pairs beat: the singing bowl's lowest pair beats this many times a second, and the tubular bell's, which sits higher, about 1.4 times as fast, with higher pairs faster still. |
| Let ring | Off, On | On | On: a note rings out. Off: it stops when the gate ends. |
| Octave | −4 to 4 | 0 | Shifts the pitch in octaves. In the inspector only. |

A bell is struck in one place, so Bells has no Position. It has no tube under it, so it has no Resonator.

### Rules

1. **Controls are relative to the instrument.** *Why:* a new Instrument then moves no knob, and sounds right at the defaults. Position is the one exception: it is the true place on the bar. *Why:* every bar has the same end and the same middle, so one number means the same place on each.
2. **A control that an instrument does not have is hidden** (ADR-0030). A control that no instrument of a module has is not on that module.
3. **A new Instrument, Pitch, Octave, Hardness, or Position acts at the next strike.** The other controls act at once, with no click. *Why:* a bar that rings cannot become another bar.
4. **A strike adds to what rings, and takes half of it first.** *Why:* the mallet rests on the moving bar. So a roll builds up a little, and stays bounded. This holds at the same pitch. A strike at a new pitch ends the old ring, with a short fade: one voice is one bar or one bell, and it has one pitch. Notes ring over each other on several voices, as on the real instrument, so a player who wants that gives the note source more voices, as MIDI Note's **Voices**.
5. **Every note is equally loud at the defaults,** to the ear and over the instrument's range. Notes outside that range still play. Octave adds whole octaves to the note, on the pitch the strike reads, and a note it pushes past the range plays as any other.
6. **Techniques are the controls,** with no list: a damped stroke is Damp, mallets are Hardness, a roll is repeated gates, and a pedal is Let ring.
7. **The vibraphone's motor is an LFO assigned to Resonator.** *Why:* the real motor opens and shuts the tubes. An example patch shows it.
8. **The numbers of an instrument** are partials, ring times, touch times, and tubes, each with its source in the code.
9. **The two modules play one algorithm,** `kudelma_dsp::solids`. An instrument sounds the same, bit for bit, on its own module as it did when one module held all eight. *Why:* the split changes what a player sees, not what rings.

### Face

Bars has the [body form](module-faces.md#the-body-form), and Bells the [bells form](module-faces.md#the-bells-form), which adds the bell's tones and its beat. On Bars a band around the body shows how far it swings, and shrinks as the note dies; on Bells the tones grow with the swing. The ring time is shown in seconds. It is the time that is heard, with Ring, Damp, and the tube counted in. With reduced motion the band steps four times a second. With many voices it shows voice 1, as every face does ([one voice](module-faces.md#one-voice)).

- **Bars.** The body and the place it is hit. A line is the bar or the tine. A dot is Position, and drags. On the celesta and the kalimba, which are struck or plucked in one place, there is no dot, and the body takes its row.
- **Bells.** A tube that hangs by its cord, or a bowl on its foot, with the mallet at its edge. Beside it, a stem for each tone, two close stems for each pair, and below, one line of the slowest pair's beat. A bell is struck in one place, so there is no Position dot; the one dot is Beats, on the beat line, and drags.

## Recipe

Modal synthesis, a raised-cosine touch whose time follows Hertz's law of contact (a steeper law for the marimba's wound mallets, [below](#the-marimba-against-recordings)), the shapes of a free bar, and loudness evened with the K-weighting of ITU-R BS.1770. The ratios of the marimba's modes are from T. D. Rossing, J. Yoo, and A. Morrison, "Acoustics of percussion instruments: An update", *Acoust. Sci. & Tech.* 25(6), 2004, which was read.

The methods are older, and their first texts were not opened: J. M. Adrien, 1991, for modal synthesis, H. Hertz, 1882, for the contact, and P. M. Morse, 1948, for the bar. Our own tests check what rests on them. The [evidence](../research/2026-12-15-struck-bars-and-bells.md#sources) names the source of each instrument's numbers.

### The marimba against recordings

The marimba's third mode and its mallet are set against two open collections. Each mode is read as a straight fall in decibels and followed back to the blow, so a few milliseconds of doubt about the onset are a few decibels of doubt here.

**Fortissimo notes** of the [University of Iowa Musical Instrument Samples](https://theremin.music.uiowa.edu/mis.html), played by Andrew Thierauf. The table gives where a mode starts against the first mode, in decibels, for the recording and for ours at a full blow of the usual mallet.

| Note and mallet | Second mode, recorded | Second mode, ours | Third mode, recorded | Third mode, ours |
|---|---|---|---|---|
| C2, yarn | on a node | −9 | −9 | +6 |
| C3, yarn | −14 | −9 | +2 | +3 |
| C4, yarn | −12 | −11 | −13 | −14 |
| C5, yarn | −29 | −20 | −37 | −29 |
| C6, yarn | −31 | −29 | gone | −57 |
| C4, cord | on a node | | −10 | |
| C4, rubber | on a node | −9 with the hardest | −5 | +3 with the hardest |
| E4, rubber | −18 | | −8 | |
| G4, rubber | −12 | | −17 | |
| C5, rubber | −15 | −11 with the hardest | −19 | −3 with the hardest |

The recorded third mode rings 0.06 to 0.08 as long as the first on C4. Ours rings 0.06 as long.

**Soft, medium, and loud strokes** of the marimba in the [Versilian Community Sample Library](https://versilian-studios.com/vcsl/) (CC0), on seven notes. Its files are named an octave under the pitch they sound. From loud to soft, about 28 dB of level, the second mode loses 8 to 30 dB against the first and the third loses 20 to 47 dB. Ours, over the 18 dB from a full blow to a sixth of its speed: 8 to 27 dB and 14 to 20 dB.

Seven choices follow. Each is a departure that the recordings ask for, and each holds for the marimba alone.

- **The third mode is two and a half times as loud as the first** for a blow that wakes all alike. *Why:* a higher mode sends more sound out for the same swing, and no shorter touch alone reaches the recorded click.
- **The third mode rings 0.06 as long as the first,** where I. Bork's figure, as others quote it, is a tenth.
- **The usual mallet is at 67% of the way from the softest to the hardest,** and touches a bar for two thirds of a millisecond in a full blow.
- **One mallet touches every bar for as long,** where the other instruments' mallets get shorter up the keyboard. *Why:* the recorded player used one pair of yarn mallets from C2 to C6, and the click fades up the keyboard as a touch of one length makes it fade. In a full blow the touch is never longer than half a swing of the note, since the bar pushes the mallet off as it comes back. The half is our own round number. A softer blow still touches longer than that, by the law below, because the recorded soft strokes lose their upper modes on the high notes too. So from about C6 up, Hardness changes little.
- **A softer blow touches longer than Hertz's law says:** the touch follows the speed to the power −0.375, where Hertz gives −0.2. *Why:* a wound head stiffens as a harder blow presses the winding flat. The number is our own fit to the soft and loud strokes above.

- **A bar loses its sound in step with its pitch:** the first mode falls by 0.6 nepers a second, and by 0.0122 more for each hertz of the note. The other instruments keep the law of A. Chaigne and V. Doutaut, a fixed loss and one that grows with the square of the pitch. *Why:* a fixed loss ends every low bar after the same time, and the recorded bars ring longer the lower they are, for 3 to 5 s in the two lowest octaves. A loss in step with the pitch is a bar that loses the same share of its sound in every swing, a Q of about 260. The number is our own fit to the ring times below.
- **The second and third modes are at 4 and 10 times the note,** as a maker tunes them, where one measured bar gives 3.92 and 9.24. The third starts to slide down at E4. *Why:* the recordings have them at 3.99 to 4.03 and at 9.9 to 10.3 from C2 to C4, and the third at 8.1 to 8.6 on C5.

How long the first mode takes to fall by 60 dB, in seconds:

| Note | Recorded, Iowa | Ours |
|---|---|---|
| C2 | 5.0 to 5.4 | 4.9 |
| C3 | 3.0 to 3.3 | 3.1 |
| C4 | 1.5 to 1.6, three mallets | 1.8 |
| E4 | 1.6 | 1.5 |
| G4 | 1.3 | 1.3 |
| C5 | 1.0, two mallets | 1.0 |
| C6 | 0.5 | 0.5 |

The upper modes ring as a share of the first, so they ring longer on the low bars too. The recorded second mode rings for 1.0 s on C2 and C3, and the third for 0.7 s and 0.3 s.

Two players and two instruments stand behind these numbers, and the two instruments differ: the Versilian marimba rings two to three times longer than the Iowa one on every note, 5.7 s on G3 and 2.2 s on C5. Ours follows the Iowa one, and Ring reaches the other. Two things stay open. On C2 the third mode starts 16 dB lower in the one Iowa take than ours. The low loud notes of the Versilian marimba start it level with the first mode or up to 9 dB over, as ours do, so ours stays. And the recorded fourth mode is near 19 times the note on the low bars, where ours is at 16.27.

### The strike on the glockenspiel

The glockenspiel has a bright first sound and a longer note. A short contact excites the upper bending modes of the steel bar. Those modes die away much faster than the first one. A softer blow stays in contact longer and leaves less of the high sound. See C. Gough, [Musical Acoustics](https://www.math.ucdavis.edu/~saito/data/auditory/gough_musical-acoustics.pdf), 2007, figures 15.121 and 15.122.

The ratios of the upper modes vary with bar length. The mallet also wakes
four short tones and a band of noise around the sounding C6. They follow
the damper. A change of note cuts them off with the rest of the sound.
Separating tones from filtered noise follows X. Serra and J. O. Smith,
"Spectral modeling synthesis", *Computer Music Journal* 14(4), 1990.

The mallet, the strengths of the modes, their ratios and how fast they
die away are our own fit to [VCSL](https://versilian-studios.com/vcsl/)
1.2.2-RC (CC0), measured in 2026. The glockenspiel files named G4, C5,
C6 and C7 play an octave higher. The fit uses the first 80 ms, then the
ring from 180 to 550 ms and later. The recording can include room sound.

## Acceptance criteria

- [x] Each instrument meets the [limits](physical-instruments.md#limits). Measured by `kudelma-lab report`, which plays the same code; the numbers are in the [evidence](../research/2026-12-15-struck-bars-and-bells.md).
- [x] A keyboard alone plays it, and velocity changes loudness and brightness (`velocity_is_loudness_and_brightness`).
- [x] An LFO from 1 to 10 Hz on any control that acts at once makes no click. A jump, which is faster, makes none (`a_jump_makes_no_click`).
- [x] A choice of Instrument moves no other control, and waits for the strike (`some_controls_wait_for_the_strike`).
- [x] Output is the same for every block size and every run (`any_block_size_plays_the_same`).
- [ ] Each instrument sounds the same, bit for bit, on its own module as it did on the one module before the split. The reference renders do not change.
- [ ] Bars offers only its six instruments and Bells only its two, and neither has a control that none of its instruments uses.
- [ ] Octave 0 plays as before, bit for bit; Octave −1 on middle C plays the C below, within 1 cent where the instrument is in tune; and a note pushed past the range plays as the range rule says.
- [x] The Bells face draws the tones and the beat from the module's own tables and Beats, not from a stored drawing.
- [x] On both bells a drag keeps the Beats dot under the pointer, and a press on the dot changes nothing.
- [x] The hover text and the spoken line give Beats and the slowest pair's rate, linked, and the Beats help text says what it sets on each instrument.

## Out of scope

Twisting modes, bowed bars (MT-ACOUS-12), gongs and cymbals (MT-ACOUS-13), and sympathetic ringing between bars.
