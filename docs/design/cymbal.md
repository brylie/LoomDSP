# Cymbal Specification

Thin metal plates that are struck, calculated as they are played. The first is the hi-hat: two plates on a stand that a pedal closes.

- **Kind:** living specification.
- **Status:** Implemented. Behaviour agreed with the navigator, 2026-12-21: the module, the pedal (a cable replaces the knob, closed by default) and Variation at 50%.
- **Catalogue entry:** MT-ACOUS-13. **Use case and requirements:** UC13, FR-LIB-32, NFR-PERF-09.
- **Evidence:** [Kit drums](../research/2026-12-21-kit-drums.md), and two recorded hi-hats (see [Fit to recordings](#fit-to-recordings)).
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

The body form's two plates ([module faces](module-faces.md#the-body-form)), seen from the side on the rod that holds them. The bottom plate stays. The top one hangs over it by the gap the foot leaves, which is the Pedal in use: from the cable when one is in Pedal, else from the knob. Fully open, the gap is a third of the plot's height. Closed, the rims touch. While the plates sound, a band shows how far they swing, thin at the rod and widest at the rims. The swing it shows is the square root of the plates' swing over that of the hardest stroke: the hardest reaches the band's widest, a stroke at the defaults half of it, and the largest Size about a quarter. *Why:* a bigger plate swings far less, and with the swing itself the band at the largest Size, or a ring that fades, would be too thin to see. The root keeps louder always wider and lets a fading band shrink smoothly to nothing. The sizzle is not drawn: it is heard.

The top plate's right rim is Pedal's handle, a short bar, as a handle that moves only up and down is. Its whole travel is the gap. Up is open, so a drag up lowers Pedal, and the plate stays under the pointer over its whole travel. The arrow keys follow the knob twin instead, as on every handle: Up raises Pedal, so the plate comes down. A key has no pointer to follow, and the same key must move a value the same way on the handle and on its knob, so the keys never turn over. A cable in Pedal replaces the knob, so then the handle hides, and the top plate follows the cable.

The readout is Pedal's, "Pedal 70%", with its ends named: "Pedal 100%  Closed" and "Pedal 0%  Open". With a cable in Pedal the row stays, empty, so the plates do not move when a cable goes in. There are no words at the top right: the module has no ring time to show. Position has no handle.

The tile is 15 by 12 units, with the face on top. A patch that was made by hand before the face may now have a Cymbal over the module under it.

## Recipe

**The plates** ring as 192 modes of a thin plate, from 380 Hz to 21 kHz. A thin plate has as many modes in each hertz at any pitch, so their number in each octave doubles (N. H. Fletcher and T. D. Rossing, *The Physics of Musical Instruments*, 1998). That density is sqrt(3) S / (c h) a hertz, for a plate of area S, thickness h and speed of sound c (L. Cremer, M. Heckl and B. A. T. Petersson, *Structure-Borne Sound*, 2005; R. H. Lyon and R. G. DeJong, *Theory and Application of Statistical Energy Analysis*, 1995). For the ring of a 14-inch plate outside its bell, S = 0.088 m², in bronze, c = 3700 m/s, and h = 1.4 mm, it is 0.03 modes a hertz. *The thickness is an assumption, not a sourced figure.* From 1.0 to 1.6 mm the density is 0.041 to 0.026. Up to 4 kHz the modes lie at that density. Above about 8 kHz, though, the ear hears neighbouring partials as one band of sound (its critical bands, E. Zwicker, 1961). So the rest of the modes lie mostly from 4 to 8 kHz: 4 below 500 Hz, then 15, 30, 60, 48 and 30 in the octaves up to 16 kHz, and 5 above. Above 8 kHz the wash carries most of the sound.

Within each octave the modes stand at irregular gaps, not an even step. A cymbal is a nearly round plate, so most of its modes come in split pairs a few hertz apart (R. Perrin, G. M. Swallowe, S. A. Zietlow and T. R. Moore, *The normal modes of cymbals*, Proceedings of the Institute of Acoustics 30(2), 2008), and its families of modes interleave with no order. So the gaps are drawn from fixed numbers of the plate's own, spread more widely than random places would be: many modes nearly meet and beat slowly, and others stand far apart. In both recordings the gaps between neighbouring partials spread by 1.1 to 1.6 times their mean; the model's spread by about 1.1. The plates are the same plates at every stroke.

Their levels follow the recordings' spectrum, made up for how many modes share each third of an octave, and rise by 3 dB an octave about 4 kHz, held flat below 1 kHz. *Why:* in fits of 192 modes to the second hat's open strokes, the middle mode's level rises about 3 dB an octave from 1 to 8 kHz. Below 1 kHz it was never measured. Each mode is louder or softer than its neighbours by a number of its own, spread like a bell curve 4 dB wide below 4 kHz and 2 dB wide from 8 kHz up. *Why:* where the stick lands on each mode's shape is close to chance, so a few partials carry each band. In both recordings, from 2 to 4 kHz the strongest partial stands 7 to 12 dB above the tenth. A wider spread hides more partials under their neighbours, and a narrower one leaves the band too even. The spacing and the spread are our own fit.

**How long the modes ring.** Open, each mode above 1 kHz rings as many cycles as any other: the time to fall by 60 dB is 13,820 s·Hz over its pitch, so a mode at 1 kHz takes about 14 s and one at 8 kHz about 1.7 s. *Why:* a plate's loss factor changes little with pitch. Ours is 2,000 as a 1/e time times hertz (13,820 for 60 dB), chosen by ear in a blind listen. Fits of 192 modes to the second hat's open strokes measure 2,500 to 3,000 above 1 kHz. Below 1 kHz the time falls with the pitch, as in those fits. Each mode's time is moved by a number of its own, evenly in its logarithm across a factor of 4, as the fits spread by 2 to 5 times within an octave. Closed, the times are near 0.3 s, each moved by up to a fifth.

**Where the stick lands** decides how much each mode takes, through the mode's shape across the plate: a wave with more rings the higher the mode. A small move of the stick changes the high modes a lot and the low ones little, so no two strokes sound quite alike. A softer stick stays on the plate longer, as the fifth root of its speed (Hertz's law of contact, in K. L. Johnson, *Contact Mechanics*, 1985), so it wakes the top modes less, and the whole stroke is darker.

**The wash.** Between their partials, the recordings have a floor of hiss 11 to 18 dB below them, which a plate's modes make as they pass energy among themselves. Five bands of noise follow how loud the plates ring, a little behind, and fill it. Two quiet bands, near 520 Hz and 2.5 kHz, stand for the many weak modes below the partials. Three louder bands, near 6, 11 and 16.5 kHz, carry the top, where the ear hears a band and not each partial. Open, the ring's part of the wash fades as the high modes fall from the most they rang, a peak held and let fall with a time constant of 2.08 s, so it dies with the partials it fills between and no bare hiss rings on after them. Pressed plates keep their whole wash.

**The stick's contact** is a click and a short hiss. Under the stick the plate moves with the force, and the air it pushes moves with how fast the force changes, so the click is the change of the stick's push from one sample to the next. The push is a share of the stroke in each sample, so the change is brought to 48 kHz twice: the click is the same sound at any rate. Against 96 kHz, from 44.1 to 88.2 kHz, its energy in each second differs by 0.3 dB or less in every third of an octave up to 8 kHz, 0.6 dB at 10 kHz, 0.9 dB at 12.5 kHz and 1.2 dB at 16 kHz, where a first difference falls short of a true change of force near the top of the band. The hiss is a band of noise centred on 0.8 over the touch's length, so a soft stroke's is lower, and it falls by 60 dB in 15 ms. Together they make the first milliseconds bright, as recorded: a hard stroke's peak stands about 20 dB above its ring from 15 to 300 ms, against 19.9 to 21.7 dB in the recordings. The chick has no click, as the rims meet over milliseconds. The contact belongs to the stick, so Size does not move it.

**The build-up.** In a plate that swings far, the low modes pass energy to high ones. Here the lowest 48 modes, up to about 1.8 kHz, lose a share of their energy in each sample, in proportion to the square of how far they swing, and it shakes the 144 modes above them as a random push. The idea of a passive transfer of energy upward in gongs and cymbals is from S. A. Van Duyne and J. R. Pierce, a meeting abstract of the Acoustical Society of America, 1995. Our method is our own.

**Pressed plates hiss.** Closed plates rub at their rims, and a stroke shakes them into many more modes than the 192 computed. Both recordings show this: closed, from 4 to 16 kHz they have only 1 to 18 clear partials in each octave, against 30 to 70 open. So on pressed plates the wash grows louder: by up to 1.5 times its usual level at a full stroke, as the cube of how pressed, so plates that only touch keep their partials. It grows most near 6 kHz and less at the top and bottom. It leans with the stroke: a soft stroke hisses lower and a hard one higher, so the closed ring is brighter for a harder stroke, as both recordings show. *The wash here is a stand-in for the modes we do not compute, chosen for cost.* The numbers are our own fit.

**Every noise number is drawn at every sample.** The hiss of the contact and the wash, and the random push on the high modes, each draw their number whether they sound or not. *Why:* a band that only drew while it was loud enough would shift the noise of everything after it whenever a level rounded across that edge, so two machines would play two waveforms from one patch.

**The pedal** sets how hard the plates press together. The time each mode takes to fall by 60 dB moves from its open time to its closed time, by adding the two losses. The plates first touch at 35% of the pedal and are pressed from 90%. Plates pressed together are stiffer, and a stroke bends them less, so it wakes the modes below 5 kHz less: by up to 7 dB an octave and a half below it, as the cube of how pressed. Plates that only touch are struck as open ones. In the recordings, the octaves from 250 Hz to 4 kHz stand 5 to 10 dB lower against the top when closed than when open. The numbers are our own fit.

**The sizzle** is the threshold of the snare wires turned round: the plates hit each other when their swing is larger than the gap the pedal leaves. The swing is the low modes' sum, divided by 0.4: with their levels rising with pitch, a stroke swings them 0.38 to 0.42 as far as when the gap was set, so the plates still meet at the same pedal and stroke. Each hit is a random push on the high modes, so the sizzle rings with the plates' own partials. It rises in 2 ms and falls in 20 ms.

**The chick** is a knock of the whole rim at once, with a tick of contact hiss. The knock is a push on every mode twice as wide as a stick's, so the low modes take more of it, with the closed times, aimed as a stroke on pressed plates. The tick is a fifth of a stick's contact hiss, and it has no click. *Why:* in both recordings the chick takes 6 to 30 ms to reach its loudest, as the rims meet over a few milliseconds, but in blind listens a chick that swells so sounds less real than one that knocks at once. The numbers are our own. How hard the chick is depends on how far the pedal is ahead of the foot followed 15 ms behind, at the moment it reaches pressed, against the whole way from the plates' first touch to pressed. A whole close in 15 ms or less claps as hard as it can. A close that takes ten times as long, a nudge across the pressed point, or one small step of a controller hardly claps. A quick drummer's close takes about 10 to 20 ms; the number is our own.

### Cost

One voice costs about 0.38% of real time, measured on a busy machine, and 64 voices about 32%, scaled from one voice, over the [limits](physical-instruments.md#limits) of 0.3% and 16%. The pressed hiss adds about 5% to the plain plates. The click, the contact's tuning at each stroke and the wash's fade add a few multiplies a sample. The hi-hat keeps 192 modes at this cost, as fewer modes lose the partials that make it sound like metal. A moving pedal costs the same as a still one. *Why:*
- The modes are added in sixteen running sums.
- A mode skips the multiply for a touch when nothing touches the plates, and the term for a push when nothing pushes them.
- A block of 16 modes that has died away to exactly 0 is skipped until the next push. Neither skip changes a bit of the sound.
- A move of the pedal or of Ring only mixes each mode's open and closed loss again, which needs no new tuning.
- The modes lie where the ear hears partials, so 192 do what 256 did before.
- Each 16 modes cost about 0.02% of real time. So 0.3% needs about 64 fewer modes, 128 in all. With 176, the octave from 8 to 16 kHz already showed half as many partials as recorded, so the count stays at 192.
- Size acts at the next stroke, so a moving Size knob tunes nothing between strokes.
- The pressed hiss uses the wash's five bands, which already run while the plates ring, so it adds only a few multiplies a sample. The irregular gaps and levels are set at a stroke, not per sample.

A hi-hat is one instrument: each voice is one pair of plates, and a new stroke or a close of the pedal acts on what already rings there, so a stroke never needs a voice of its own. A kit needs one voice, and a patch with several hats a few. So the cost of one voice is the figure that matters, and the 64-voice figure only matters for a patch that plays 64 hats at once.

### Fit to recordings

The levels and times are our own fit to [VCSL](https://versilian-studios.com/vcsl/) 1.2.2-RC, Hi-Hat Cymbal (CC0), measured in 2026. The recordings were made in a room. Above 1 kHz the room itself dies by 30 dB in about 0.2 s, so the closed times are a little shorter than the recording shows.

The spacing, the spread of levels, the pressed hiss and the chick are checked against a second hat too: the 14-inch hi-hat of Karoryfer Samples, *Big Rusty Drums* (CC0), overhead microphones, measured in 2026. The model is fitted to neither hat alone: each number below sits between the two hats, or inside the range they share.

| Take | What it sets |
|---|---|
| VCSL HitC v3 and v4, rr1 and rr2 | The level in each third of an octave: most from 4 to 16 kHz, 13 to 21 dB less from 500 Hz to 2 kHz. The spread between two strokes: about 2 to 4 dB in each third of an octave |
| VCSL HitO rr1 and rr2 | The level in each third of an octave from 150 to 600 ms. The open times no longer come from it (see how long the modes ring). The centre of the spectrum: 10.8 kHz in the first 10 ms, then 7 to 8 kHz |
| VCSL HitLoose rr1 | The sizzle: 20 dB down in 0.28 s |
| VCSL HitOC rr5 | The choke: 30 dB down within 0.12 s after the pedal closes |
| Both hats, open | The gaps between partials, spread by 1.1 to 1.6 times their mean. From 2 to 4 kHz, the strongest partial 8 to 11 dB above the tenth |
| Both hats, closed, soft to hard | 1 to 18 clear partials an octave from 4 to 16 kHz, and a flatness of 0.22 to 0.52 (1 is noise, 0 pure tones). The centre of the ring's spectrum, 20 to 150 ms: 4.6 to 5.9 kHz for a soft stroke, 6.8 to 10.5 kHz for a hard one |
| Both hats, foot chick | 6 to 30 ms to its loudest, a flatness of 0.33 to 0.53, and the centre of its ring's spectrum 4.8 to 7.4 kHz |

The model, measured the same way, at strengths 0.3, 0.6 and 1:
- **Open:** partials that stand at least 12 dB over the spectrum within 25 Hz, from 50 ms to 1.05 s, in each third of an octave: 3 at 400 and 500 Hz, 3 to 4 at 630 Hz, 9 to 10 at 800 Hz, 6 to 8 from 1 to 1.6 kHz, 20 at 2 kHz, 13 to 14 at 4 kHz, 9 to 10 at 8 kHz and 5 to 8 at 12.5 kHz. The valleys between partials from 1 to 8 kHz are 27 to 28 dB deep and deepen by 5 to 8 dB as it rings.
- **Closed:** 5 to 16 clear partials from 4 to 8 kHz and 9 to 12 from 8 to 16 kHz, with a flatness of 0.32 to 0.52. The centre of the ring's spectrum is 7.6 kHz at 0.3, 8.5 kHz at 0.6 and 9.4 kHz at 1. A soft stroke is about 2 kHz brighter than in the recordings, and a hard one inside their range.
- **Half open** (Pedal 60%): still tonal, 7 to 28 partials an octave, as both hats' loose and quarter-open takes are.
- **The choke:** 30 dB down 0.18 s after the pedal closes on a hard open stroke, counting the chick's own hiss.
- **The chick:** loudest within 1 ms, a flatness of 0.11 to 0.50, and the centre of its ring's spectrum 5.9 kHz. It rings more clear partials than the recordings' chicks.

Ten other plates, drawn with other numbers for the gaps, all keep their strongest partial within 1.7 to 5.4 dB of the fifth strongest, as the recordings' 1.3 to 8.7 dB, so no plate whistles. Three of the ten are more even than the recordings from 2 to 4 kHz (4 to 5 dB from the strongest to the tenth); the plate here, at 8 to 9 dB, is not.

The analysis of the first fit is in the [research snapshot](../research/2026-12-21-kit-drums.md).

## Acceptance criteria

- [x] A closed stroke dies at least 20 dB more in its first half second than an open one.
- [x] Closing the pedal on an open hat brings it down by 30 dB within a quarter of a second.
- [x] Half-way, a stroke sizzles.
- [x] A fast close of the pedal with no stroke makes a chick; a slow one hardly does.
- [x] At Variation 0, two strokes with the same velocity are identical. Above 0, they differ, and the same seed repeats the difference.
- [x] Every sample is finite and below full scale for every control.
- [x] Output is the same for every block size and every run.
- [x] Open, above 500 Hz its partials stand about 10 to 25 dB above their neighbours, as in the two recorded hats (11 to 28 dB), and not as noise. Measured: 14 to 25 dB.
- [x] Closed, it is a hiss with few clear partials above 4 kHz, as both recorded hats are.
- [x] On closed plates, a harder stroke rings brighter after it lands.
- [x] The chick is a knock, loudest at once, with no click.
- [x] Open, the wash dies with the partials: no bare hiss rings on after them.
- [x] The stick's click is the same sound at every sample rate, and the chick has none.
- [ ] It meets the [limits](physical-instruments.md#limits) where they apply to an instrument with no pitch.

## Out of scope

Ride, crash, splash and china cymbals, gongs, bowed and scraped cymbals, and the swell of a roll on a suspended cymbal. The pedal's own sound of the stand and the spring.
