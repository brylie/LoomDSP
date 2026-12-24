# Measuring an instrument in motion

Research snapshot, 19 December 2026. It follows the
[listening review](2026-12-19-acoustic-instrument-listening-review.md) and the
[reference plan](2026-12-19-acoustic-reference-plan.md), and it describes the
tools in the [acoustic review guide](../dev/acoustic-review.md) as they are
at this date. The first two results measure LoomDSP's own output alone.
The third measures nine recordings of the University of Iowa Musical
Instrument Samples, named in the
[list](../../crates/kudelma-analysis/src/review/iowa.json) with their
credits and terms. No recording, and no part of one, is in the
repository.

## What the instruments are for

Four goals decide what is worth measuring:

1. **Light.** An instrument is a small program and a few numbers. It
   holds no recorded sound, and it costs little processor time.
2. **Beautiful.** People want to play it and to write for it.
3. **Easy to perform.** It answers the hand at once and in a way the
   player can learn.
4. **Dynamic.** A harder, softer, slower, or moving gesture changes the
   sound as it does on the real instrument, and not only its volume.

A waveform shows the first goal's cost and little else. A spectrogram
shows a single note well. Neither shows the fourth goal, since that is a
change between notes. So the tools now measure a note and also a row of
notes that differ in one thing.

## What is measured

| Question | Measure | Method and year |
|---|---|---|
| How fast does it speak? | Time for the 1 ms level to rise from a tenth to nine tenths of its highest | Rise time, as in Grey, *JASA* 61(5), 1977 |
| How bright is it? | Mean frequency weighted by power, 80 Hz to 12 kHz, in the attack and in the body | Spectral centroid: Grey and Gordon, *JASA* 63(5), 1978 |
| Is it a tone or a hiss? | Geometric mean of the power over its arithmetic mean, in decibels | Spectral flatness: Gray and Markel, *IEEE Trans. ASSP* 22(3), 1974 |
| Is it one event or many? | Hits a second, how uneven their spacing is, and how far their levels spread | Jumps of the short-time level: Schloss, Stanford report STAN-M-27, 1985 |
| Does a held note stay alive? | Rate and size of the strongest change of level from 1 to 20 Hz | One sine fitted at each rate through a Hann window (Harris, *Proc. IEEE* 66(1), 1978) |
| Does each harmonic move? | Spread of each harmonic's level over eleven windows | The review's motion test, already in use |
| Does the hand change the colour? | Level, brightness, and noise share of one note at six velocities | The measures above, on a ladder of notes |

Each is a few lines of arithmetic on the sound, with a test against a
made-up sound whose answer is known. The listening page shows them in a
table for every track, and `tracks.csv` holds them for a spreadsheet.

The lab already measures the single note more closely: pitch, each
harmonic over time, and the time each takes to fall by 60 dB
([instrument lab](../design/instrument-lab.md)). The review does not
repeat those.

## First result: how the 37 voices answer velocity

The tour plays one note of each voice at velocities 20, 40, 60, 80, 100,
and 127, and reads the first 300 ms of each from its onset. Each note is
measured on a render of its own. The ranges below are the softest note
against the hardest.

| Family | Level | Brightness |
|---|---|---|
| Eight bars and bells | 16 to 23 dB louder | 0.00 to 0.17 octaves higher |
| Six plucked strings | 16 to 17 dB louder | 0.04 to 0.18 octaves higher |
| Timpani, tom, bass, frame, and hand drums | 16 to 20 dB louder | 0.08 to 0.27 octaves higher |
| Snare drum | 19 dB louder | 2.4 octaves higher |
| Five shaken and scraped | 16 to 22 dB louder | 0.00 to 0.16 octaves higher |
| Six bowed solo strings | 9 to 11 dB louder | within 0.13 octaves |
| Six string sections | 8 to 16 dB louder | from 0.72 octaves lower to 0.25 higher |

Three things stand out.

- **Most voices change volume and not colour.** The marimba, the
  vibraphone, the kalimba, the celesta, and the singing bowl have the
  same brightness at every velocity, to the hertz, and all but the
  singing bowl keep it within a few hertz in the first 30 ms too. On a
  struck bar a harder blow is a shorter contact, which reaches higher
  partials (Chaigne and Doutaut, "Numerical simulations of xylophones.
  I", *JASA* 101(1), 1997). The snare drum is the one voice where the
  hand clearly changes the colour.
- **The bowed solo strings have about half the level range of the
  others.** Every one of the 37 voices does get louder at every step.
- **Two of the six sections read darker when played harder**, the violins
  and the viols. Most of that is the softest step alone: from velocity 40
  to 127 the violin section's brightness moves by 0.08 octaves. So the
  softest note is mostly bow noise, and above it the colour does not
  follow the hand.

The table reads each note from rest. The tour also keeps the six notes
in one take, a second apart, and compares the same 300 ms of each note in
both. Where they differ, the voice carries something from one note to
the next.

- **The solo double bass is 8 dB quieter on its third and fifth notes**
  when they follow the others than when each starts from rest. The cello
  and the viola da gamba lose 2 dB on the same notes. The other three
  solo strings stay within 1.5 dB.
- **The sections are up to 6 dB louder in sequence**, since the players
  of the note before are still sounding.
- **Every struck, plucked, and shaken voice stays within 1.5 dB**, but for
  the singing bowl, which rings on under the next note by up to 2.6 dB.

An earlier reading of this table measured the six notes inside the take
alone, and so mixed the two questions: the double bass seemed not to get
louder with velocity. From rest it does, at every step, from -33.8 to
-23.3 dBFS. What it loses is on a note that follows another.

These are single notes at one pitch for each voice. They say where to
listen, and the listening decides.

## Second result: what each control does

The tour steps each continuous control of each voice through five
settings, in equal steps of the control's travel, with one note at each.
The names and ranges come from the modules' own descriptions, so a new
control is tested without a change to the tour. A control that a module
hides for an instrument, such as the snares of a tom, is left out. That
leaves 204 controls over the 37 voices.

- **None changes nothing.** Every control that a module shows for an
  instrument changes one note of it, by more than 60 dB below the sound.
  A control is compared at every setting, since one that crosses zero,
  such as the speed of a bow, sounds the same at both of its ends.
- **14 make most of their change in one step.** Bow weight on four solo
  strings and two sections, the striking position on three drums and
  two plucked strings, hardness on the singing bowl and the snare drum,
  and the ring of the tambourine.
- **Every control of a bowed voice that takes modulation is heard while
  a note is held.** None is read only when the note starts. The page
  keeps the six moved controls of the violin to hear.

## Third result: nine recordings against two voices

With the shared folder, the tour measures each listed recording and its
voice on the same note, held as long. All nine recordings are
fortissimo, so they place one point each.

| | Recording | Voice, velocity 20 to 127 |
|---|---|---|
| Marimba, rise time | 25 to 54 ms | 0.1 to 1.1 ms |
| Marimba, brightness of the body | 2 to 5 Hz above the note | at the note |
| Marimba, noise share of the attack | -57 to -65 dB | -106 to -110 dB |
| Violin, rise time | 48 to 239 ms | 61 to 79 ms |
| Violin, brightness of the body | 1930 to 3840 Hz | 1230 to 1630 Hz |
| Violin, noise share of the attack | -9 to -23 dB | -34 to -38 dB |

- **The marimba voice reaches its level in a millisecond**, and the
  recorded bars take 25 to 54 ms. The collection's pages give an
  anechoic chamber as the place of both recordings, so a room does not
  explain the slower rise. The tube under the bar may.
- **The violin voice is darker than the recorded one at every
  velocity**, by 0.3 to 1.5 octaves at its hardest, and its attack
  has far less noise. The recorded violin's rise time varies five-fold
  between notes, and the voice's hardly at all.

The recordings are one player and one instrument each, and only
fortissimo. Soft and medium recordings of the same notes would show
how a real instrument's colour follows the hand, which is the first
result's open question.

## What to measure next

1. **The cost.** Each tour case can carry the time its render took
   against the length of the sound, so a change that doubles the cost of
   a voice is seen in the same report as the change in its sound.
2. **Soft and medium recordings** of the notes that are listed loud, so
   the slope of a real instrument is known and not only one point. Each
   is fetched only after its terms are read and the maintainer agrees.
   The [reference plan](2026-12-19-acoustic-reference-plan.md) names the
   collections.
3. **Hits against a measured shaker.** The count, spacing, and level
   spread of the hits describe a shaken instrument in three numbers.
   Published measurements of real ones give the target.

## The shared folder of recordings

A recording is fetched once, by hand, into one folder outside every
checkout. `LOOM_REFERENCES` names the folder. The repository holds only
the list: the name of each file, its hash, its credit, its terms, and its
address. `loom-lab references` says which files are there. No command
fetches anything, and no recording, and no part of one, enters the
repository.
