# Instrument Catalogue

The acoustic instruments Kudelma aims to play, in families, with their playing techniques and the order to build them.

- **Kind:** living plan. The outcome, the limits, and the way of working are in the [physical instruments specification](../design/physical-instruments.md).
- **Where the list comes from:** Brylie's research on General MIDI 1 and 2, the Western orchestra, and folk, regional, and historical instruments, given on 2026-12-15. It is sorted here by how the sound is made, as instruments that make sound in the same way share a model.
- **Where each instrument stands:** [instrument progress](instrument-progress.md): built, compared with a recording, refined, or accepted by ear.
- **Evidence for each model:** [coverage by mechanism](../research/2026-12-15-physical-modelling.md#coverage-by-mechanism).

## How to read it

Each family is one [module type](module-catalogue/acoustic-instruments.md), with a stable ID. The instruments are examples of its reach, not promises. [The order](#the-order) says which instrument comes first. A family can take several steps, and instruments that no step names follow once their family's first one is finished.

A name in this list is a working name. Before an instrument from a living tradition is built, its name, tuning, and techniques are checked with sources from that tradition ([limits](../design/physical-instruments.md#limits), rule 6).

## The order

Two things set the order:

- **Foundations.** Each step builds parts that later steps use again, so early work is never thrown away.
- **Music.** Each stage ends with instruments that belong together in a piece, so there is always something to play and to judge as a whole.

A step is finished when it passes its [gate](../design/physical-instruments.md#the-gate-of-a-step). The first instrument of a step comes first. The others are its near relatives, mostly the same code with other numbers.

**Places to stop, review, and merge:**

| When | What is committed or merged | What Brylie does |
|---|---|---|
| A step passes its gate | One or more commits on the stage's branch: the sketch or algorithm, its tests, scenes, and findings | Nothing. The work goes on. |
| A family's specification is agreed | Commits on the branch of the stage that is open: its modules, faces, help, and an example patch | Agrees to the draft, and plays the module in the app |
| A stage ends | One pull request with the whole stage: every step, the agreed modules, a scene where the stage's instruments play together, and improvements to the weakest | Reviews, merges, listens to the whole, and says what to improve |

The agent works at most one stage ahead of this review ([working without stopping](../design/physical-instruments.md#working-without-stopping), rule 4).

### Stage A. Things that ring by themselves

Hit or pluck them and let go. The player's movement is short, so these are the simplest to make convincing.

| Step | Instruments, the first one first | New foundation | Builds on | Used again in |
|---|---|---|---|---|
| A1 | **Marimba**, xylophone, vibraphone, glockenspiel | Tuned sets of modes, a mallet with hardness, damping, and even loudness over the range. Its module is the first to go the whole way from the lab to a patch, once its specification is agreed. | The modal bank in `kudelma-dsp` | A2, A4, B1 (bodies), D1 (hammer), E3, E4 |
| A2 | **Tubular bells**, singing bowl, kalimba, celesta | Modes that are not in tune with each other, pairs that beat, a thumb pluck | A1 | E3, E4 |
| A3 | **Nylon-string guitar**, harp, steel-string guitar, lute, koto, kora | The string, its stiffness and loss, the place and kind of pluck, and a body | A1 | B1, D1, D2, D3, E6 |
| A4 | **Timpani**, toms, bass drum, snare, frame and hand drums | A skin, pitch that falls after a hard hit, hand and stick strokes, snares | A1 | E4 |
| A5 | **Maracas**, shaker, tambourine, sleigh bells | Clouds of small hits | A1 | Breath and bow noise in B1 and C1 |

**Plays together:** a percussion group with guitar and harp.

### Stage B. The bow

| Step | Instruments, the first one first | New foundation | Builds on | Used again in |
|---|---|---|---|---|
| B1 | **Viola**, with one good long note | Friction, and the gesture layer: speed, force, and place that move together. An LFO can be the bow. The bow's length as a [cycle](../design/physical-instruments.md#breath-and-bow-are-cycles). | A3 | B2, C1, D3, E3 |
| B2 | **Viola** techniques: long, joined, short, and coloured notes | Techniques as settings, and switching between them while playing. *Pizzicato* comes from A3. | B1 | C1 to C4, D2 |
| B3 | **Cello**, violin, double bass | One model over a whole family of sizes | B2 | C1, C4 |
| B4 | **String section** | Many players who differ a little | B3 | C4, E5 |
| B5 | **Erhu**, viola da gamba, fiddle | Other bodies, bows, and tunings | B3 | D3 |

**Plays together:** a string quartet, then a string orchestra with harp and timpani.

### Stage C. Breath

| Step | Instruments, the first one first | New foundation | Builds on | Used again in |
|---|---|---|---|---|
| C1 | **Clarinet**, bass clarinet | Breath, with its [cycle](../design/physical-instruments.md#breath-and-bow-are-cycles), and tongue as gestures, a reed, a tube, and tuning that is corrected for each note | B2 | C2, C3, C4, E1 |
| C2 | **Flute**, piccolo, recorder, shakuhachi, pan flute | An air jet, breath noise, overblowing with a wide safe middle | C1, A5 | E1, E2 |
| C3 | **Oboe**, bassoon, saxophones, duduk | A cone, and a double reed | C1 | E1 |
| C4 | **Horn**, trumpet, trombone, tuba | Lips that follow the note, a bell, mutes, the bright edge of loud notes | C1 | E5 (the mouth as a tube) |

**Plays together:** a wind quintet (flute, oboe, clarinet, bassoon, horn), a brass quintet, then **the orchestra** ([what "done" means](../design/physical-instruments.md#for-the-orchestra)).

### Stage D. Strings that share one instrument

| Step | Instruments, the first one first | New foundation | Builds on | Used again in |
|---|---|---|---|---|
| D1 | **Cimbalom**, then piano | A hammer on a string, several strings for a note, and strings that ring together while a pedal is down | A1, A3 | D3, E6 |
| D2 | **Strummed guitar**, mandolin, banjo, harpsichord | A layer that knows every string: strums, rolls, fret positions | A3, B2 | E6 |
| D3 | **Tanpura**, sitar, hurdy-gurdy | A string that buzzes on its bridge, and strings that ring in sympathy | B1, D1 | |

**Plays together:** a piano trio, a guitar with a voice-like lead, and a drone with a melody.

### Stage E. The rest of the world's sounds

These depend less on each other, so their order can change. The hardest come last.

| Step | Instruments, the first one first | New foundation | Builds on |
|---|---|---|---|
| E1 | **Accordion**, harmonica, harmonium, sheng | A reed that sets its own pitch, bellows | C1 |
| E2 | **Small pipe organ** | Many pipes and stops at low cost | C2 |
| E3 | **Bowed vibraphone**, glass armonica, waterphone | Friction on modes | A2, B1 |
| E4 | **Tam-tam**, cymbals, steel pans | Parts that pass energy to each other | A2, A4 |
| E5 | **Choir on vowels** | A voice and a mouth | B4, C4 |
| E6 | **Electric guitar**, electric bass, electric piano | A pickup | A1, A3, D2 |

Steps D3 and E4 are likely to need recent methods, so they need a check first ([ADR-0087](../adr/0087-build-from-published-methods-free-of-known-patents.md)).

## The families

### Struck bars and bells (MT-ACOUS-01)

- **Orchestra:** marimba, xylophone, vibraphone, glockenspiel, celesta, crotales, tubular bells, church bells, carillon, triangle, woodblock, temple blocks, claves, castanets, cowbell, agogô, anvil, brake drum, mark tree.
- **Elsewhere:** kalimba, mbira, balafon, handpan, steel tongue drum, slit drum, singing bowls, gamelan keys and pots (saron, gender, gambang, bonang, kenong), bianzhong, stone chimes, angklung, music box, stone bars, glass and cloud chamber bowls.
- **Techniques:** hard and soft mallets, rolls, damped and dead strokes, pedal, motor vibrato, thumb plucks, harmonics.

### Plucked strings (MT-ACOUS-02)

- **Orchestra and familiar:** harp, pizzicato strings, nylon and steel guitar, 12-string guitar, ukulele, mandolin, banjo, resonator guitar, pedal steel, double bass.
- **East Asia:** pipa, liuqin, guzheng, koto, shamisen, gayageum.
- **South, West, and Central Asia:** sarod, oud, qanun, tar, saz, tanbur, rubab, cümbüş.
- **Africa:** kora, ngoni.
- **The Americas:** charango, ronroco, cuatro, guitarrón, vihuela, requinto, berimbau.
- **Europe:** bouzouki, balalaika, domra, panduri, zithers, Celtic harp, psaltery.
- **Early music:** lute, theorbo, baroque guitar, cittern, lyre, harpsichord, spinet, virginal.
- **Techniques:** finger, nail, and pick; place along the string; palm mute and dead notes; natural and pinch harmonics; hammer-on, pull-off, and slide; bends and vibrato; strums, rakes, and rolls; tremolo; snap pizzicato; slap and pop; body taps; pressing behind the bridge; buff stop and jack return on the harpsichord.

### Bowed strings (MT-ACOUS-03)

- **Orchestra:** violin, viola, cello, double bass, octobass.
- **Elsewhere and earlier:** erhu and its relatives (gaohu, zhonghu, dihu), sarangi, esraj, dilruba, kemenche, rebab, fiddle, viola da gamba, nyckelharpa, Hardanger fiddle, bowed psaltery, tromba marina, Stroh violin.
- **Long notes:** sustain with little, normal, or wide vibrato; tremolo, free or in time; harmonics.
- **Joined notes:** slurred legato, portamento, glissando, and a new bow on the same note.
- **Short notes:** *détaché*, *martelé*, *staccato*, *spiccato*, *ricochet*, *marcato*, *sforzando*.
- **Colours:** *sul tasto*, *sul ponticello*, *flautando*, *con sordino*, *col legno*, one chosen string, scrapes, and playing behind the bridge.

### Reeds (MT-ACOUS-04)

- **Single reed, tube:** E-flat, B-flat, bass, and contrabass clarinet.
- **Cone:** soprano, alto, tenor, and baritone saxophone; oboe, English horn, bassoon, contrabassoon; duduk, shawm, shehnai, suona, nagaswaram, bombarde, crumhorn, aulos; the chanters and drones of bagpipes.
- **Techniques:** tongued, accented, and soft attacks; legato; staccato and fast repeats; vibrato; bends and falls; flutter tongue, growl, slap tongue; multiphonics; breath and key noise; steady drones.

### Flutes (MT-ACOUS-05)

- **Orchestra:** piccolo, concert, alto, and bass flute.
- **Elsewhere and earlier:** recorders, pan flute, shakuhachi, dizi, xiao, bansuri, ney, Irish flute, tin and low whistle, Native American flutes, Andean flutes, ocarina, gemshorn, blown bottle.
- **Techniques:** breath attack, overblowing, vibrato, pitch bent with the breath, flutter tongue, finger re-attacks, cuts and rolls, key clicks, head vibrato and the explosive *muraiki* attack of the shakuhachi.

### Brass (MT-ACOUS-06)

- **Orchestra:** trumpet, piccolo trumpet, flugelhorn, French horn, tenor, bass, and contrabass trombone, Wagner tuba, tuba, cimbasso.
- **Elsewhere and earlier:** natural trumpet, sackbut, cornett, alphorn, didgeridoo, carnyx, cornu, and other horns of wood, bone, and bronze.
- **Techniques:** soft and accented attacks, repeated tongues, lip slurs, slide glissando, swells, *fortepiano*, falls, rips, and doits, flutter and growl, half valve, stopped horn, the bright edge of loud notes (*cuivré*), and straight, cup, Harmon, and hand mutes.

### Drums (MT-ACOUS-07)

- **Orchestra and kit:** timpani, concert bass drum, snare and field drums, tenor drum, toms, kick, tambourine.
- **Elsewhere and earlier:** congas, bongos, timbales, surdo, batá, bombo legüero, cajón, pandeiro, cuíca, djembe, dunun, water drum, darbuka, bendir, daf, bodhrán, tabla, mridangam, pakhawaj, ghatam, kanjira, dhol, dholak, taiko, kendhang, log drums.
- **Techniques:** centre, edge, and rim; stick, brush, mallet, and hand; open, muted, and slapped; rolls, flams, and ruffs; rim shot and side stick; pressure that bends the pitch; snares and buzzing rings; pedal glissando.

### Shaken (MT-ACOUS-08)

- Maracas, shakers, shekere, cabasa, sleigh bells, rattles, rainstick, sistrum, vibraslap, hand claps.
- **Techniques:** single shakes, rolls, swells.

### Scraped (MT-ACOUS-16)

- Güiro, washboard, ratchet.
- **Techniques:** long and short scrapes that follow a movement, in two directions.

### Struck strings (MT-ACOUS-09)

- Grand, upright, and felt piano, fortepiano, clavichord, concert cimbalom, yangqin, santur, hammered dulcimer, clavinet.
- **Techniques:** sustain, half, *una corda*, and *sostenuto* pedals; strings that ring in sympathy; soft and hard hammers; muted strikes; rolls; pressure vibrato on the clavichord; prepared strings; key, hammer, and pedal noise.

### Free reeds and pipe organs (MT-ACOUS-10)

- **Free reeds:** accordion, bandoneon, concertina, harmonica, harmonium, sheng, shō, bawu.
- **Organs:** positive, cathedral, and theatre organ, with stops, couplers, swell box, and tremulant.
- **Techniques:** bellows and breath swells, bends and hand vibrato on the harmonica, chiff, wind noise, drones.

### Buzzing and sympathetic strings (MT-ACOUS-11)

- Tanpura, sitar, surbahar, hurdy-gurdy, and the sympathetic strings of the sarangi, viola d'amore, and Hardanger fiddle.
- **Techniques:** drones, deep bends across the fret, the rhythmic buzz of the hurdy-gurdy's loose bridge.

### Rubbed solids (MT-ACOUS-12)

- Bowed vibraphone and crotales, glass armonica, Cristal Baschet, waterphone, musical saw, rubbed drum and gong.
- **Techniques:** slow swells, a wet finger, a rubber ball drawn over the surface.

### Gongs, cymbals, and steel pans (MT-ACOUS-13)

- Tam-tam, tuned gongs, opera gongs whose pitch rises or falls, gamelan gongs, crash, ride, splash, and suspended cymbals, hi-hat, hand cymbals, steel pans.
- **Techniques:** crash, choke, roll, swell, bow, scrape, bell and edge strikes, open, half-open, and pedalled hi-hat.

### Voices (MT-ACOUS-14)

- Soprano, alto, tenor, and bass, alone and as a choir.
- **Techniques:** vowels that change into each other, humming, legato, staccato, swells, whispers, breaths. Spoken rhythm and the singing styles of particular traditions need their own sources and come much later, if at all.

### Electric strings and tines (MT-ACOUS-15)

- Electric guitar and bass, fretless bass, electric pianos with tines or reeds, lap and pedal steel.
- **Techniques:** those of plucked strings, with pickup place, feedback, and the Drive module.

## What is left out

- **Synthesizer sounds** of General MIDI (leads, pads, drum machines, drawbar organ) and the theremin and ondes Martenot: Kudelma patches make them already. They belong in the patch library.
- **Sound effects** such as rain, a helicopter, or applause: they are patches too.
- **Sections** such as "first violins": they are several voices of one instrument ([question 4](../design/physical-instruments.md#questions-the-experiments-answer)).
- **Sacred and restricted instruments,** until someone from the tradition has been asked.

## What techniques have in common

Every technique above changes one of eight things. This is a first check on the gesture layer: it should reach all eight.

| Kind of technique | What it mostly changes in a model |
|---|---|
| Long notes | The movement: attack, level, vibrato, release |
| Joined notes | The pitch, while the sound goes on |
| Short notes and accents | The movement |
| Mutes and colours | A setting: place, mute, body, damping |
| Repeats and ornaments | The movement or the pitch, in a pattern |
| Plucked, struck, and strummed | What starts the sound, and the order of the strings |
| Noises and extremes | Added noise, or the same model pushed past its normal range |
| What the player holds | Pressure, speed, place, and pitch, moved live |
