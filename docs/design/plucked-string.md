# Plucked String Specification

A string that is plucked, with the body it is tied to, calculated as it is played: guitars, harp, lute, koto, and kora.

- **Kind:** living specification.
- **Status:** Implemented. Agreed by Brylie, 2026-12-16.
- **Catalogue entry:** MT-ACOUS-02. **Use case and requirements:** UC13, FR-LIB-32, NFR-PERF-09.
- **Evidence:** [Plucked strings](../research/2026-12-15-plucked-strings.md).
- **Advice taken:** the module designer's, 2026-12-15.
- **Background:** [Plucked strings](../learn/plucked-strings.md).
- **Related:** [physical instruments](physical-instruments.md), [module faces](module-faces.md), [modulation](modulation.md).

## Goal

A keyboard plays a nylon guitar. A slow LFO moves the hand from the bridge to the middle of the string, and the tone goes from thin to round. Nothing is recorded.

## Name and ID

Plucked String, `core.acoustic.plucked-string`, in the category Acoustic.

## Behaviour

### Ports

| Port | Kind | What it does | Unpatched |
|---|---|---|---|
| Pitch | Input | The note. It is followed while the string rings, so a bend or a pressed koto string works. | Middle C |
| Gate | Input | A rising edge plucks. With Let ring off, its end stops the string. | Silent |
| Velocity | Input | How far the string is pulled | 1 |
| Out | Output | The sound, one channel for each voice | |

### Controls

| Control | Range | Default | What it does |
|---|---|---|---|
| Instrument | Nylon guitar, Steel guitar, Harp, Lute, Koto, Kora | Nylon guitar | Which strings and body play |
| Technique | Normal, Harmonic, Snap | Normal | Harmonic sounds an octave up. Snap lets the string go at its fastest. |
| Hardness | 0 to 100% | 50% | From the flesh of a finger to a hard pick. 50% is the instrument's usual one. |
| Position | 0 to 100% | 50% | Where it is plucked: 0% at the bridge, 100% in the middle. 50% is the instrument's usual place. |
| Ring | 0.1 to 3 | 1 | How long it rings, as a multiple of the real one's time |
| Damp | 0 to 100% | 0% | The hand on the strings |
| Body | 0 to 100% | 75% | From the string alone to the body alone |
| Let ring | Off, On | On | Off: the string stops when the gate ends |
| Octave | −4 to 4 | 0 | Shifts the pitch in octaves. In the inspector only. |

### Rules

1. **Controls are relative to the instrument,** so a new Instrument moves no knob. The middle of Hardness and of Position is what is usual for each.
2. **Instrument, Hardness, Position, Technique, and Body act at the next pluck.** The others act at once, with no click.
3. **A finger lands on the string before it plucks,** for 2 ms, and stops what rang. A string that is stopped takes the body's sound with it.
4. **One voice is one string.** Two notes on one voice cut each other off. Strings that ring together need more voices.
5. **Every note is equally loud at the defaults** over the instrument's range. Notes outside it play too, from B0 (31 Hz) to D8 (4,699 Hz), where the pitch stops. Octave adds whole octaves to the note, on the pitch as it is read, so a slide still follows. It acts at once, as Pitch does, and a note it pushes past B0 or D8 stops there.
6. **Names and tunings of the koto and the kora come from their own traditions.** The kora's body and strings are our own numbers, and its help page says so plainly.

### Face

The string from bridge to nut, with a dot where it is plucked, which is Position, and a ring round the dot for Hardness: wide and faint for a soft pluck, small and bright for a hard one. The words at the top right are how long it rings, with Ring and Damp counted in. The string bends at the dot, as deep as it sounds, and is straight at rest. The body behind it glows with the share that Body gives it. The readout is Position alone. The drawing is the [body form](module-faces.md#the-body-form).

## Recipe

A digital waveguide string, losses fitted to J. Woodhouse's equation, and the body's answer in the pluck, before the string, which is commuted synthesis. These were read: J. Woodhouse, "On the synthesis of guitar plucks" and "Plucked guitar transients: Comparison of measurements and synthesis", *Acta Acustica* 90, 2004, pages 928 and 945, for the losses; and D. Chadefaux and others, "Experimentally based description of harp plucking", *JASA* 131(1), 2012, for how a finger lets go.

The first texts on the string (K. Karplus and A. Strong, and D. A. Jaffe and J. O. Smith, 1983) and on commuted synthesis (J. O. Smith, 1993) were not opened. Smith's online book describes both, and our tests check the string's pitch, stretch, and decay against the theory.

### The first wave and what carries on

For a normal pluck on the nylon guitar and harp the first wave also
sets the soundboard moving. The shortest motion of the body takes a few
milliseconds to build. A second part fades more slowly. The low tone and
the overtones lose different amounts as the board takes energy from the
string. A small part of the sound is the finger rubbing across the
string. Two bands of seeded noise fade at different rates as contact
ends. The finger that lands on the string stops this sound too.
On the nylon guitar the rub is softer in proportion to the string at
lower velocities. Both bands gain the same fraction of their strength
as the player pulls harder. The harp keeps a constant proportion.

The body and the finger act with the force, place and hardness of the
pluck. Their settings are taken at release. The resonances that belong
to the string follow bends. A resonance of the wooden box stays fixed.
Body at zero keeps the bare string. Harmonic and Snap keep their own
excitation. One voice still plays one string. A second ringing string
needs another voice.

The times, frequencies, levels and variation with register and force are
our own fits in 2026. For the guitar we use Brian Penkrot's recordings
of a Raimundo 118 in the University of Iowa collection. They include
the G string from G3 to B3 at three strengths, the open B string and
the two E strings at medium strength. The collection gives the model of
the guitar. It does not specify which strings were fitted. For harp we
use the VCSL 1.2.2-RC concert harp from B1 to B6 at two strengths.

## Acceptance criteria

- [x] On nylon guitar and harp the board loses its first motion sooner than the rest (`the_bridge_loses_the_first_motion_sooner`). A pitch bend leaves the gain unchanged on return (`the_board_keeps_its_gain_on_a_pitch_bend`).
- [x] The finger sound repeats and stops as the hand lands (`the_touch_is_short_and_repeatable`). The extra response is silent on a bare string, a harmonic, a snap and every other instrument (`only_a_normal_pluck_uses_the_extra_response`).
- [x] A soft pluck has less finger sound in proportion to the pull on the nylon guitar. A harp keeps the same share (`a_soft_guitar_pluck_has_less_finger_rub`).
- [x] Each instrument meets the [limits](physical-instruments.md#limits). Measured by `kudelma-lab report`, which plays the same code; the numbers are in the [evidence](../research/2026-12-15-plucked-strings.md).
- [x] A keyboard alone plays it, and velocity changes loudness and brightness (`velocity_is_loudness_and_brightness`).
- [x] An LFO on any control that acts at once makes no click. A jump, which is faster, makes none (`a_jump_makes_no_click`).
- [x] Harmonic sounds an octave above the note (`a_harmonic_sounds_an_octave_up`).
- [x] A note has no steady part: its mean is under a hundredth of its level (`a_note_has_no_steady_part`).
- [x] Output is the same for every block size and every run (`any_block_size_plays_the_same`).
- [ ] Octave 0 plays as before, bit for bit; Octave −1 on middle C plays the C below, within 1 cent where the instrument is in tune; and a note pushed past the range plays as the range rule says.

## Out of scope

Strumming, strings that make each other ring, buzzing frets and bridges, electric pickups, and pianos.
