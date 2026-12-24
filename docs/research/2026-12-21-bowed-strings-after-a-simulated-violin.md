# Bowed strings: ideas from a simulated violin

- **Kind:** Research snapshot. Non-normative.
- **Date:** 2026-12-21, on `main` at bfe0f854e.
- **Used by:** the bowed string spec ([bowed-string.md](../design/bowed-string.md)), step 1 below.

The maintainer heard a simulated violin and Baroque quartet, described in a blog post of December 2026 ("Simulated violin", virtu.is). It sounds more alive than our Bowed String. This snapshot lists the ideas behind it, the published sources it cites, which ideas we adopt, what each costs per voice, and in what order we build them. We read only the post and the papers. The post links no code.

## What the simulation does

- One coupled system of string, bridge and body, solved for its resonances and stepped at 96 kHz.
- Two transverse polarisations, torsion, and bending stiffness on each string.
- A friction law that depends on the temperature of the rosin, after Smith and Woodhouse (2000) and Woodhouse (2003).
- A finger modelled as two contact points about 8 mm apart.
- A rule-based player that moves the bow and the hand at 3 kHz.
- Sympathetic strings and a wolf note, which follow from the coupled body.
- It runs at 0.1 to 0.15 times real time. Our limit is one voice under 0.3% of real time ([physical instruments](../design/physical-instruments.md)).

## What we measured

We measured how much the strong partials of a held note move, on four Iowa violin takes (E5 on the A and E strings, G5, C6) and on our own voice. "Fast" is the level movement left after taking out a 500 ms trend. "Uneven" is how far the partials sit from a smooth line across frequency.

| | Fast movement | Unevenness | Pitch spread |
|---|---|---|---|
| Iowa takes | 1.2 to 2.9 dB | 2.8 to 4.4 dB | 3 to 7 cents |
| Our voice before | 0.43 dB | 1.31 dB | (12 cents of vibrato added) |
| Our voice after step 1 | 1.52 dB | 2.99 dB | (same) |
| Our voice after step 2, its own hand at 12 cents | 1.62 dB | 3.04 dB | 6.7 cents |

Our voice is the median of 12 notes from A4 to E6, with 12 cents of vibrato: added by the test before step 2, and from the voice's own hand after it. The movement inside a note comes from pitch moving across a dense, uneven body response (Mathews and Kohut 1973; Gough 2005). Without vibrato, a dense body alone keeps a steady note still.

The CNSM violin dataset (Pauget Ballesteros, Zenodo, CC BY 4.0) has scales and short pieces played on three violins. In 140 held notes of 40 scales, the strong partials move by 0.53 to 1.09 dB (quartiles), stand 3.1 to 4.8 dB from a smooth line, and the pitch spreads by only 1.3 to 4.3 cents: these players kept their vibrato out of the scales. In 116 held notes of the pieces, the vibrato runs at 5.4 to 6.1 Hz (median 5.8) and swings 25 to 36 cents either side (median 28).

The dataset also has the bridge admittance of the three violins. Above about 1 kHz its resonances die in about 55 ms near 1 kHz and 20 ms near 4 kHz. We fitted step 1 to those times.

## Adopted, in order

### 1. A dense body response ("grain")

A small feedback delay network after the body's tone filter: four delay lines of 5 to 9 ms, mixed by a Hadamard matrix, each with a one-pole loss filter so the decay time falls with frequency (Stautner and Puckette 1982; Jot and Chaigne 1991). It gives the many overlapping resonances that a violin body has above about 1 kHz, as a statistical response rather than a list of modes (Cremer 1981; Woodhouse 2004; Weinreich 1997). Only the part above 400 Hz passes through it, so the low body modes keep the shape the tone filter gives them. Its size follows the instrument, and the erhu, whose skin has no such response, has none.

- Cost: 0.24% to 0.28% of real time for one violin voice; 64 voices 13.2% to 15.5%. Memory per voice 17 KB to 28 KB at 48 kHz. A player in a section costs about 17% more (before step 2's savings).
- Loudness: the table that evens the notes uses the network's exact answer at each partial, averaged over a semitone. The softest and loudest violin notes are 4.0 dB apart after step 1 (3.6 dB after step 2), against 1.6 dB before; a real body also makes some notes stronger than others.
- Tried and dropped: reading the delays between samples, so the resonances sit at the same frequencies at every rate. It cost 1.2 points of the 64-voice budget and did not change the 96 kHz check, where the violin's top note sits on the steep side of a dip.
- Result: see the table above.
- Dips: where the plain sound and the network meet out of step, a partial is held down. At the usual Body about 3% of frequencies above 400 Hz are 15 dB down or more, and the viola's D5 fundamental is 24 dB down. Real violins do this too: 2% of the CNSM held notes above 400 Hz have a fundamental 15 dB or more below harmonics 2 to 4, the deepest 21 dB. A smaller share of the network would remove the dips, but at a share of 0.4 the partials stand only 1.8 dB from a smooth line, below the Iowa takes.
- Tried and dropped: 16 narrow peaking sections fitted to the CNSM admittance. They moved the partials by only 0.3 to 0.6 dB, at a similar cost.

### 2. A hand that rocks

A violinist's hand is never still. So the solo voice has a vibrato of its own, with no cable patched: about 5.8 times a second (the median of the CNSM pieces), 12 cents either side by default, which matches the section's players and sits inside the 0.2 to 0.35 semitone swings that Meyer (1992) measured. It waits 80 ms for the finger to land, then grows in over 250 ms: our own numbers. Its pace, width and centre drift slowly by a seeded chance, every 0.45 s, so no two notes rock alike (Gough 2005). A new Vibrato control sets its width from 0 to 50 cents; at 0 the voice is as before. Harmonics have none, as a player keeps the light finger still.

The CNSM players swing wider, 28 cents in their pieces. We keep 12 cents, as the section does, so a held note is not a show of vibrato. Whether to raise it is a listening call.

- Cost: at first 32% more for 64 voices, as the moving delays redid their reading weights and loss filter. Now the loss filter and its delay stay while the hand rocks round the same note, the weights are worked out again only once the delay has moved by 0.008 samples: four times the fastest movement in each sample that still counts as slow, and the hand uses short polynomial curves. 64 voices cost 15.8% with the hand and 14.8% without. A player in a section costs 2 to 5% more than one voice.
- Result: see the table above. A still hand gives the same sound as step 1 within one step of 16-bit audio.

### 3. Friction that heats

Replace the fixed friction curve with one that follows the temperature of a thin rosin layer, which heats while the bow slides and cools while it sticks (Smith and Woodhouse 2000; Woodhouse 2003). It changes the start of a note and the noise in it, which is where the friction model matters most (Mansour, Woodhouse and Scavone 2016). Cost: one state and a few multiplies per sample. Build next.

### 4. Later candidates

- Two polarisations of the string, with a bridge that couples them. About twice the string cost.
- A finger with two contact points, for harmonics and finger noise.
- Bow gestures from measured strokes (Demoucron 2008), and bow speed through strokes and bow changes from the Ghent motion capture set. Not tried yet.
- A bow that presses on two strings at once and shares its force between them, for double stops and string crossings.

## Not adopted

- **A coupled body, sympathetic strings and a wolf note.** These need the body to push back on the string. Our body stays a filter on the output, with nothing fed back. It keeps the voice cheap, stable at every rate, and independent of the patch.
- **Stepping at 96 kHz inside the voice.** Our voice runs at the patch rate and stays the same across rates. Twice the steps would double the cost.

## Sources

- Cremer, L. (1981). *Physik der Geige*. Hirzel. English translation: *The Physics of the Violin*, MIT Press, 1984.
- Demoucron, M. (2008). *On the control of virtual violins*. PhD thesis, IRCAM and KTH.
- Gough, C. (2005). Measurement, modelling and synthesis of violin vibrato sounds. *Acta Acustica united with Acustica* 91.
- Jot, J.-M. and Chaigne, A. (1991). Digital delay networks for designing artificial reverberators. AES 90th Convention.
- Mansour, H., Woodhouse, J. and Scavone, G. (2016). Enhanced wave-based modelling of musical strings. Part 2: bowed strings. *Acta Acustica united with Acustica* 102.
- Mathews, M. V. and Kohut, J. (1973). Electronic simulation of violin resonances. *JASA* 53.
- Meyer, J. (1992). Zur Klangwirkung des Streicher-Vibratos. *Acustica* 76.
- Smith, J. H. and Woodhouse, J. (2000). The tribology of rosin. *Journal of the Mechanics and Physics of Solids* 48.
- Stautner, J. and Puckette, M. (1982). Designing multi-channel reverberators. *Computer Music Journal* 6(1).
- Weinreich, G. (1997). Directional tone color. *JASA* 101.
- Woodhouse, J. (2003). Bowed string simulation using a thermal friction model. *Acta Acustica united with Acustica* 89.
- Woodhouse, J. (2004). On the synthesis of guitar plucks. *Acta Acustica united with Acustica* 90.

## Data

- CNSM violin dataset, doi 10.5281/zenodo.18696785, CC BY 4.0: bridge admittances, scales and short pieces. Used for the decay times, the movement of held notes, and the pace and width of the vibrato.
- Cello bridge measurements (Pàmies-Vilà and Mayer), doi 10.5281/zenodo.20797149, CC BY 4.0. Not used yet.
- University of Iowa Electronic Music Studios violin takes: the movement targets.
- Violinists' motion capture (Campo, Michałko, Van Kerrebroeck and Leman), Zenodo, CC BY 4.0: only the labelled motion, the analysed data and the scores. Not used yet.
