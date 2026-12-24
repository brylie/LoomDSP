# Cymbal Specification

Thin metal plates that are struck, calculated as they are played. The first is the hi-hat: two plates on a stand that a pedal closes.

- **Kind:** living specification.
- **Status:** Implemented. Behaviour agreed with the navigator, 2026-12-21: the module, the pedal (a cable replaces the knob, closed by default) and Variation at 50%.
- **Catalogue entry:** MT-ACOUS-13. **Use case and requirements:** UC13, FR-LIB-32, NFR-PERF-09.
- **Evidence:** [Kit drums](../research/2026-12-21-kit-drums.md).
- **Background:** [How struck things ring](../learn/how-struck-things-ring.md).
- **Related:** [drum](drum.md), [physical instruments](physical-instruments.md), [module faces](module-faces.md).
- **Code:** `crates/kudelma-modules/src/acoustic/cymbal.rs`; the algorithm in `crates/kudelma-dsp/src/cymbals.rs`.

## Goal

A gate plays a closed hi-hat. A pedal opens it into a long wash, and closing the pedal again chokes it with a short "chick". Half-way, the plates sizzle against each other. Nothing is recorded.

## Name and ID

Cymbal, `core.acoustic.cymbal`, in the category Acoustic.

## Behaviour

### Ports

| Port | Kind | What it does | Unpatched |
|---|---|---|---|
| Gate | Input | A rising edge is the stick. The end of the gate does nothing. | Silent |
| Velocity | Input | How hard the stick lands: louder and brighter | 1 |
| Pedal | Input | The foot, from 0 (up: the plates apart) to 1 (down: closed). Followed at once. A cable replaces the Pedal control, so a gate patched here is a foot that is fully down while the gate is high and fully up after. | The Pedal control (ADR-0043) |
| Out | Output | The sound, one channel for each voice | |

There is no Pitch, as a cymbal plays no note. Size makes it higher or lower.

### Controls

| Control | Range | Default | What it does |
|---|---|---|---|
| Instrument | Hi-hat | Hi-hat | Which cymbal plays |
| Position | 0 to 100% | 30% | Where the stick lands: 0% on the flat top with the tip, 100% on the edge with the side of the stick. The edge is louder in the low tones and duller. |
| Pedal | 0 to 100% | 100% | The foot when nothing is patched into Pedal. 0% is open, 100% is closed. |
| Ring | 0.3 to 3 | 1 | How long the open plates ring, as a multiple of their usual time |
| Size | 0.6 to 1.6 | 1 | A smaller cymbal is higher |
| Variation | 0 to 100% | 50% | How much one stroke differs from the next, as a player's do |
| Seed | 1 to 65535 | 1 | Picks the hiss of the plates and the variation. The same seed repeats it. |

### Rules

1. **The pedal is a foot, not a switch.** It sets the gap between the plates, and every value means something: apart, touching now and then, pressed together.
2. **Closing claps the plates.** When the pedal reaches the closed range quickly, the plates clap together, as hard as the foot came down. A slow foot hardly claps. *Why:* the chick of a real hi-hat comes from the foot, so a gate in Pedal plays it and an LFO does not.
3. **Closing stops what rings.** Pressed plates lose their energy in a fraction of a second. This is the choke of an open hat.
4. **Half-way, the plates sizzle.** When the pedal leaves a gap smaller than the swing of the plates, they hit each other and hiss. The harder the stroke, the more they sizzle.
5. **A hard stroke grows brighter after it lands.** Energy moves from the low tones of the plates to the high ones while they swing far.
6. **Position, Size and Instrument act at the next stroke.** Pedal and Ring act at once, with no click.
7. **Variation is a player's hand.** Each stroke lands a little harder or softer and a little nearer or farther than the last, drawn from the seed. At 0% every stroke is the same. *Why:* a real player never strikes twice alike, and a machine-like repeat sounds wrong to most listeners.
8. **The same seed repeats the same performance.**

### Face

Drawn with the module designer ([module faces](module-faces.md)). Open question.

## Recipe

**The plates** ring as 192 modes of a thin plate, from 380 Hz to 21 kHz. A thin plate's modes grow closer as they rise, so their number in each octave doubles (N. H. Fletcher and T. D. Rossing, *The Physics of Musical Instruments*, 1998). Above about 8 kHz, though, the ear hears neighbouring partials as one band of sound (its critical bands, E. Zwicker, 1961). So the modes lie where the recordings show partials that the ear hears one by one: 3 below 500 Hz, then 10, 20, 38, 58 and 56 in the octaves up to 16 kHz, and 7 above. In each octave they stand an even step apart. Each is moved by up to 0.4 of a step, by a fixed number of its own, so the plates have no single pitch and are the same plates at every stroke. Their levels follow the recordings' spectrum, made up for how many modes share each third of an octave, and each mode is up to 3 dB louder or softer than its neighbours. The spacing is our own fit. Their ring times run from 2.6 s at the bottom to 2.2 s at the top when open, and near 0.3 s when closed, each moved by up to a fifth.

**Where the stick lands** decides how much each mode takes, through the mode's shape across the plate: a wave with more rings the higher the mode. A small move of the stick changes the high modes a lot and the low ones little, so no two strokes sound quite alike.

**The wash.** Between their partials, the recordings have a floor of hiss 11 to 18 dB below them, which a plate's modes make as they pass energy among themselves. Five bands of noise follow how loud the plates ring, a little behind, and fill it. Two quiet bands, near 520 Hz and 2.5 kHz, stand for the many weak modes below the partials. Three louder bands, near 6, 11 and 16.5 kHz, carry the top, where the ear hears a band and not each partial. The stick's contact is a tick of hiss near 16 kHz that falls by 60 dB in 0.12 s. It makes the first few hundredths of a second bright, as recorded.

**The build-up.** In a plate that swings far, the low modes pass energy to high ones. Here the lowest 48 modes lose a share of their energy in each sample, in proportion to the square of how far they swing, and it shakes the 144 modes above them as a random push. The idea of a passive transfer of energy upward in gongs and cymbals is from S. A. Van Duyne and J. R. Pierce, a meeting abstract of the Acoustical Society of America, 1995. Our method is our own.

**The pedal** sets how hard the plates press together. The time each mode takes to fall by 60 dB moves from its open time to its closed time, by adding the two losses. The plates first touch at 35% of the pedal and are pressed from 90%. Plates pressed together are stiffer, and a stroke bends them less, so it wakes the modes below 5 kHz less: by up to 7 dB an octave and a half below it, as the cube of how pressed. Plates that only touch are struck as open ones. In the recordings, the octaves from 250 Hz to 4 kHz stand 5 to 10 dB lower against the top when closed than when open. The numbers are our own fit.

**The sizzle** is the threshold of the snare wires turned round: the plates hit each other when their swing is larger than the gap the pedal leaves. Each hit is a random push on the high modes, so the sizzle rings with the plates' own partials. It rises in 2 ms and falls in 20 ms.

**The chick** is a short push on every mode, as the whole rim meets at once, with the closed times. It is wider than a stick's, so it wakes the lower modes more, and it is aimed as a stroke on pressed plates, so the modes below 5 kHz take less, as for a closed stroke. Its tick of hiss is a fifth as loud as the stick's. How hard it is depends on how far the pedal is ahead of the foot followed 15 ms behind, at the moment it reaches pressed, against the whole way from the plates' first touch to pressed. A whole close in 15 ms or less claps as hard as it can. A close that takes ten times as long, a nudge across the pressed point, or one small step of a controller hardly claps. A quick drummer's close takes about 10 to 20 ms; the number is our own.

### Cost

One voice costs 0.38% of real time and 64 voices 32%, over the [limits](physical-instruments.md#limits) of 0.3% and 16%. The hi-hat keeps 192 modes at this cost, as fewer modes lose the partials that make it sound like metal. A moving pedal costs the same as a still one. *Why:*
- The modes are added in sixteen running sums.
- A mode skips the multiply for a touch when nothing touches the plates.
- A move of the pedal or of Ring only mixes each mode's open and closed loss again, which needs no new tuning.
- The modes lie where the ear hears partials, so 192 do what 256 did before.
- Each 16 modes cost about 0.02% of real time. So 0.3% needs about 64 fewer modes, 128 in all. With 176, the octave from 8 to 16 kHz already showed half as many partials as recorded, so the count stays at 192.
- Size acts at the next stroke, so a moving Size knob tunes nothing between strokes.

A hi-hat is one instrument: each voice is one pair of plates, and a new stroke or a close of the pedal acts on what already rings there, so a stroke never needs a voice of its own. A kit needs one voice, and a patch with several hats a few. So the cost of one voice is the figure that matters, and the 64-voice figure only matters for a patch that plays 64 hats at once.

### Fit to recordings

The levels and times are our own fit to [VCSL](https://versilian-studios.com/vcsl/) 1.2.2-RC, Hi-Hat Cymbal (CC0), measured in 2026. The recordings were made in a room. Above 1 kHz the room itself dies by 30 dB in about 0.2 s, so the closed times are a little shorter than the recording shows.

| Take | What it sets |
|---|---|
| HitC v3 and v4, rr1 and rr2 | The level in each third of an octave: most from 4 to 16 kHz, 13 to 21 dB less from 500 Hz to 2 kHz. The spread between two strokes: about 2 to 4 dB in each third of an octave |
| HitO rr1 and rr2 | The level in each third of an octave from 150 to 600 ms. The partials: 3, 8, 15, 25, 26 and 18 in the octaves from 250 Hz to 16 kHz, each 11 to 17 dB above its neighbours. The open times: about 25 dB a second in every octave. The centre of the spectrum: 10.8 kHz in the first 10 ms, then 7 to 8 kHz |
| HitLoose rr1 | The sizzle: 20 dB down in 0.28 s |
| Close rr1 | The chick: bright, 20 dB down in 0.08 s |
| HitOC rr5 | The choke: 30 dB down within 0.12 s after the pedal closes |

The model, measured the same way:
- **Open:** every third of an octave from 315 Hz to 20 kHz is within 4 dB of the recording from 150 to 600 ms. There are 4, 6, 17, 22, 20 and 20 partials in the octaves from 250 Hz to 16 kHz, 15 to 21 dB above their neighbours above 500 Hz. The centre of the spectrum is 10.6 kHz in the first 10 ms, then 6.9 to 7.6 kHz. Two strokes differ by 1.8 dB.
- **Closed:** the octaves from 250 Hz to 16 kHz are within about 3 dB of the recording's, and two strokes differ by 2.8 dB. Above 4 kHz the closed hat still has more clear partials than the recording, which is noisier there.
- **The chick:** the centre of its spectrum is 11.3 kHz in the first 20 ms, then 5.6 kHz. The recording's is 10.3 kHz, then 3.9 kHz. The analysis is in the [research snapshot](../research/2026-12-21-kit-drums.md).

## Acceptance criteria

- [x] A closed stroke dies at least 20 dB more in its first half second than an open one.
- [x] Closing the pedal on an open hat brings it down by 30 dB within a quarter of a second.
- [x] Half-way, a stroke sizzles.
- [x] A fast close of the pedal with no stroke makes a chick; a slow one hardly does.
- [x] At Variation 0, two strokes with the same velocity are identical. Above 0, they differ, and the same seed repeats the difference.
- [x] Every sample is finite and below full scale for every control.
- [x] Output is the same for every block size and every run.
- [x] Above 500 Hz its partials stand about 10 to 20 dB above their neighbours, as in the recordings, and not as noise. Measured open: 15 to 21 dB.
- [ ] It meets the [limits](physical-instruments.md#limits) where they apply to an instrument with no pitch.

## Out of scope

Ride, crash, splash and china cymbals, gongs, bowed and scraped cymbals, and the swell of a roll on a suspended cymbal. The pedal's own sound of the stand and the spring.
