# Shaker Specification

Instruments made of many small hits: maracas, shaker, tambourine, and sleigh bells. A hand that moves plays them. The peas of the maracas, the jingles of the tambourine, and the sleigh bells are loose parts that each fly and bounce.

- **Kind:** living specification.
- **Status:** Implemented. Agreed by Brylie, 2026-12-16.
- **Code:** `crates/kudelma-modules/src/acoustic/shaker.rs`; the algorithm in `crates/kudelma-dsp/src/shaken.rs`, and its loose parts in `crates/kudelma-dsp/src/shaken/loose.rs`.
- **Catalogue entry:** MT-ACOUS-08. **Use case and requirements:** UC13, FR-LIB-32, NFR-PERF-09.
- **Evidence:** [Shaken and scraped instruments](../research/2026-12-15-shaken-and-scraped.md), [thought again from the parts](../research/2026-12-18-shaken-rethought.md), and [the loose parts in the engine](../research/2026-12-19-shaken-loose-parts-in-the-engine.md).
- **Advice taken:** the module designer's, 2026-12-15.
- **Background:** [How struck things ring](../learn/how-struck-things-ring.md).
- **Related:** [physical instruments](physical-instruments.md), [module faces](module-faces.md), [modulation](modulation.md).

## Goal

An LFO is a hand that shakes a maraca. Make it faster, and the maraca is louder. Nothing is recorded.

## Name and ID

Shaker, `core.acoustic.shaker`, in the category Acoustic.

## Behaviour

### Ports

| Port | Kind | What it does | Unpatched |
|---|---|---|---|
| Motion | Input | Where the hand is, from -1 to 1. Turning it sharply throws the beads. | Still |
| Gate | Input | A rising edge is one stroke, and its end is the lighter one back. | Silent |
| Velocity | Input | How hard the stroke of the gate is: louder, brighter, and sharper. On the tambourine, a strong one meets the palm. | 1 |
| Out | Output | The sound, one channel for each voice | |

There is no Pitch, as none of these plays a note.

### Controls

| Control | Range | Default | What it does |
|---|---|---|---|
| Instrument | Maracas, Shaker, Tambourine, Sleigh bells | Maracas | Which one plays |
| Beads | 0 to 100% | 50% | How many peas, jingles, or bells. 50% is the instrument's usual number: 40 peas, 8 pairs of jingles, 12 bells. |
| Settling | 0.3 to 4 | 1 | How long they go on after a stroke. |
| Size | 0.6 to 1.6 | 1 | A bigger one is lower |
| Ring | 0.3 to 3 | 1 | How long each hit rings |
| Hardness | 0 to 100% | 50% | Soft beads give dull hits, and hard ones bright hits. 50% is the instrument's usual one. |
| Seed | 1 to 65535 | 1 | Picks the hits. Each voice draws its own from it. |

### Rules

1. **Motion and Gate add up.** Either plays alone.
2. **A still hand is silent,** wherever it is.
3. **The hits are random and repeat exactly.** The same patch gives the same sound every time.
4. **Each voice has its own hits,** so several sound like several players.
5. **A new Instrument plays at once,** and what rang fades in a few milliseconds. *Why not at the next stroke, as on a drum:* a hand that moves has no stroke to wait for.

6. **An accent differs in tone, not only in loudness.** A part that hits faster wakes more of the high tones, as if it touched for a shorter time. The parts of a strong stroke cross their gaps sooner, so its start is sharper. This is our own assumption, and so is how much, as no measurement was found. *Why:* these instruments play a pulse of light strokes with a strong one among them. If the strong one is only louder, the rhythm is flat.
7. **A light stroke of the tambourine is a shake in the air, and a strong one meets the palm.** The skin and the wooden rim grow with the cube of Velocity, and the jingles only as Velocity does. So there is no switch between the two, and Velocity alone plays a rhythm of shakes and smacks. Motion never wakes the skin.

8. **Maracas, Tambourine, and Sleigh bells are loose parts, each followed on its own.** A part keeps its speed while the hand's speed changes. So it crosses its gap, meets a wall, and bounces with a share of its speed, until it rests. Its weight pulls it to one wall. Each bounce wakes tones, as hard as the part was fast.
   - **Maracas:** 40 peas in a gourd with a gap of 45 mm. They have no tones of their own. Each wakes the short tones of the one shell, at a place of its own.
   - **Tambourine:** 8 pairs of jingles, loose on pins with a gap of 6 mm. Each pair has 16 tones of its own, in the ratios of a thin round plate, and no two pairs are in tune.
   - **Sleigh bells:** 12 bells on a strap, each with six tones of its own and a pellet inside. The strap bends, so each bell follows the hand late by its own time, from 4 to 34 ms, and one stroke is many bounces spread over a moment.
   - **Shaker** is fine grains in a metal tube. A few grains land at once. The rest arrive over the stroke. A stronger throw is quicker. The stroke back spreads further. Motion still follows the turning hand.
9. **A stroke lands on the beat.** Loose parts need a moment to cross their gaps, and a player starts early by that much. So a stroke of the gate is a hand that stopped a moment ago: every part is where it would then be, and the first that sounds lands at once. A part that the stroke is too soft to lift stays on its wall, and a part that only hops and falls back too slowly to sound is not the first. So a softer stroke is softer and never louder, down to silence, and it is as much on the beat. *Why:* a part needs 17 to 67 ms to cross its gap at a full stroke, and longer at a soft one, so a stroke that starts at the gate sounds late by that much. This is our own rule.
10. **No hand is faster than a hard stroke and a half,** and none changes its speed sooner than a stroke that stops in 2 ms. Parts that the hand holds on the far wall are thrown back from it, and a part that bounces again while it rings gives its tones no more than its hardest bounce would. *Why:* a Motion that jumps would land every part in one sample, and the sum would reach the limit of a sample.

### Face

The shell, from side to side with the hand, over a line that is its way. Its beads are dots: they lie at the foot, fly as high as their energy, and settle after. A few stand for many, and there are more when Beads is higher.

The shell is larger with Size, not to scale: its width and height run evenly from 55% of the largest at 0.6 to the whole at 1.6, so Size 1 is 73%. It grows about its middle. *Why not to scale:* at 0.6 a shell in proportion leaves too little room for 40 beads. The beads keep one size at every Size, so a large shell looks roomy.

The handle is Size's. Its dot stands where the shell's right edge is with the hand in the middle, and the shell moves past it. It has no dashed line: the shell's edge marks the place, and a line would cross the corner words. Dragged left or right, it keeps under the pointer, and the shell holds in the middle while it is dragged. *Why the dot stays:* the hand moves the shell far to each side, and a dot that rode on it could not be caught. The readout is Size's, "Size 1.00". The dot is drawn over the shell, whole, at rest and while it plays. A modulated Size grows and shrinks the shell as it plays, while the dot and the readout stay at the knob's value.

The words at the top right are how long the beads take to settle, "Settles 140 ms".

## Recipe

Loose parts that fly and bounce, and random hits that share one energy.

On Shaker, measure time *x* from the start of the main rush of grains,
in units of the throw time. The share still in flight is
exp(−*x*) (1 + *x* + *x*²/2). Each sample transfers part of what is left
to the wall. The rate per unit time is *x*² / (2 + 2*x* + *x*²).
This is our own choice of a smooth arrival curve. The first few grains
reach the wall before this rush. Two high-pass filters in series give
the low push of the whole mass less weight than the short high tones.

The times, levels, mode frequencies, filter settings and changes with force
are our own fit to the large shaker in VCSL 1.2.2-RC (2026). We use
`LShaker_Shake1D_rr2_Mid.wav` for the throw and
`LShaker_Shake1U_rr1_Mid.wav` for the stroke back.

The loose parts are a ball that bounces on a moving table, with a second wall: P. J. Holmes, "The dynamics of repeated impacts with a sinusoidally vibrating table", *Journal of Sound and Vibration* 84(2), 1982, known from summaries and not opened. Grains in a shaken box cross and land in the same way: A. Sack and others, "Energy dissipation in driven granular matter in the absence of gravity", *Physical Review Letters* 111, 2013, read. Each bounce wakes modes: K. van den Doel and D. K. Pai, "The sounds of physical shapes", *Presence* 7(4), 1998. The tones of a jingle are those of a thin round plate with a free edge: A. W. Leissa, *Vibration of Plates*, 1969. Where the tones lie and how long they ring follows our own measurements of recordings that are free to use, which the research notes name. No recording is in the project.

For the shaker, this was read: P. R. Cook and S. Lakatos, "Using DSP-based parametric physical synthesis models to study human sound perception", *Proc. WASPAA*, 2003, for the hits. The paper that first gave the hits, P. R. Cook, *Computer Music Journal* 21(3), 1997, was not opened.

## Acceptance criteria

- [x] Each instrument meets the [limits](physical-instruments.md#limits), the pitch limit aside, as the lab measures them: after one stroke a voice of loose parts costs 0.12 to 0.19% of real time, and 64 voices 5.5 to 14.4%. While every voice is shaken at 6 Hz and struck four times a second, a voice costs 0.33 to 0.47%, and 64 voices 25 to 32%. That is over the limit, and it is accepted for this busiest case. No setting brings it to the limit of a sample (`extremes_stay_in_range`).
- [x] An LFO on Motion plays it with no gate, louder when it is faster, and a still one is silent (`the_hand_alone_plays`). A loose part sounds only when the hand turns sharply enough to lift it from its wall. So a slow and shallow LFO, such as 1 Hz at half depth, plays no maracas, tambourine, or sleigh bells, and at 4 Hz the jingles of the tambourine, which have 6 mm to gather speed in, are soft against a stroke of the gate.
- [x] A keyboard alone plays it.
- [x] A hard stroke is brighter and sharper than a light one (`an_accent_is_brighter`, `an_accent_is_sharper`), and wakes the skin and the rim of the tambourine (`a_strong_stroke_meets_the_palm`).
- [x] Every loose part has tones of its own, and peas share one shell (`every_part_has_tones_of_its_own`, `peas_share_one_shell`). A strap spreads the stroke (`a_strap_spreads_the_stroke`).
- [x] The first part of a stroke lands within 2 ms of the gate (`a_stroke_lands_on_the_beat`), and a soft stroke that sounds does so within 2.5 ms (`a_soft_stroke_lands_on_the_beat`).
- [x] A softer stroke is never louder, and the softest is silent, for the loose parts alone and for each instrument with its stroke back (`a_softer_stroke_is_never_louder`, `a_softer_gate_is_never_louder`, `a_weak_stroke_on_flying_parts_is_no_bang`).
- [x] At the usual settings there are 40 peas, 8 pairs of jingles, and 12 bells (`the_usual_number_of_loose_parts`).
- [x] A jingle's tones are in the printed ratios of a free round plate, and a part falls back after `2 v / g` with the share of its speed that it keeps (`a_plate_has_the_printed_ratios`, `a_part_falls_back_and_keeps_its_share`).
- [x] The parts come to rest, and a still frame is silent (`the_parts_come_to_rest`, `a_still_frame_is_silent`). After the hardest throw every instrument is silent in the end (`a_hard_throw_ends_in_silence`).
- [x] A stroke on parts that the hand holds on a wall, and a size that changes while the tones ring, make no bang (`a_stroke_on_held_parts_is_no_single_bang`, `a_new_size_keeps_what_rings`). A bell that is held on the far wall is thrown back from it by the whole of the stroke, the part that its strap gives it late too (`the_rest_of_a_stroke_goes_the_way_it_began`). A tone that a new size puts too high for the sample rate fades in 2 ms, and is not cut, at a bounce of its part too (`a_tone_too_high_to_carry_fades_out`, `a_bounce_leaves_a_fading_tone_to_fade`).
- [x] Output is the same for every block size and every run.

## Out of scope

Rattles with a ritual use, such as the sistrum. Rainsticks may come later. Scraped instruments, such as the güiro and the washboard, are a type of their own ([MT-ACOUS-16](../product/module-catalogue/acoustic-instruments.md)). *Why:* a stick over notches shares no part of its sound with loose parts in a shell.
