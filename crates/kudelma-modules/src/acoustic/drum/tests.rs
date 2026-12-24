//! Drum against its specification.

use super::*;
use crate::acoustic::playing::{self, bend, brightness, held, play, play_as, size};
use kudelma_core::signal::pitch;
use kudelma_core::testing::run;

/// The module with these parameters set.
fn make(params: &[(usize, f32)]) -> Box<dyn Module> {
    playing::make(&DRUM, params)
}

/// The pitch signal of a note in hertz.
fn signal(hz: f32) -> f32 {
    (hz / pitch::to_hz(0.0)).log2() / 10.0
}

/// One stroke on a drum tuned to `hz`, heard for `frames` samples.
fn hit(drum: &mut dyn Module, hz: f32, velocity: f32, frames: usize) -> Vec<f32> {
    let (pitch, velocity) = (vec![signal(hz); frames], vec![velocity; frames]);
    play(drum, 512, &[&pitch, &held(frames / 2, frames), &velocity], 1)
}

/// `frames` samples with nothing played.
fn rest(drum: &mut dyn Module, hz: f32, frames: usize) -> Vec<f32> {
    let still = vec![0.0; frames];
    play(drum, 512, &[&vec![signal(hz); frames], &still, &still], 1)
}

/// What the face reads: the swing, the ring time, and the rattle.
fn read(drum: &dyn Module) -> [f32; 3] {
    let mut values = [9.0; 3];
    drum.displays(&mut values);
    values
}

/// The defaults are the algorithm's usual playing, on every drum.
#[test]
fn the_defaults_are_the_usual_playing() {
    let default = |i: usize| DRUM.params[i].default;
    for drum in Instrument::ALL {
        let usual = Settings::usual(drum, 100.0);
        assert_eq!(drum.hardness_at(default(Drum::HARDNESS)), usual.hardness);
        assert_eq!(drum.place_at(default(Drum::POSITION)), usual.place);
        assert_eq!(default(Drum::PITCH_DROP), usual.drop);
        assert_eq!(default(Drum::RING), usual.ring);
        assert_eq!(default(Drum::DAMP), usual.damp);
        assert_eq!(default(Drum::SNARES), usual.snares);
        assert_eq!(default(Drum::SNARE_TENSION), usual.tension);
    }
}

/// The list names every drum, in the algorithm's order, and the controls of the
/// wires show for the drum that has them.
#[test]
fn the_list_names_every_drum() {
    assert_eq!(DRUM.params[Drum::INSTRUMENT].max as usize + 1, Instrument::ALL.len());
    assert_eq!(instrument_of(1.0), Instrument::Tom);
    for (index, drum) in Instrument::ALL.into_iter().enumerate() {
        assert_eq!(drum.has_snares(), index == SNARE as usize);
    }
}

/// With no cable in Pitch, each drum plays its own usual note, and what rings
/// keeps its note when the list moves on.
#[test]
fn an_unpatched_drum_plays_its_own_note() {
    let frames = 4800;
    let alone = |module: &mut dyn Module, gate: &[f32]| {
        let mut out = vec![0.0; frames];
        let (zero, one) = (vec![0.0; frames], vec![1.0; frames]);
        run(
            module,
            playing::RATE,
            &[&zero, gate, &one],
            &[false, true, true],
            &mut [&mut out],
            &[],
        );
        out
    };
    let (gate, none) = (held(2400, frames), vec![0.0; frames]);
    for (index, drum) in Instrument::ALL.into_iter().enumerate() {
        // A player's hand would move the stroke off the bare skin's.
        let with = [(Drum::INSTRUMENT, index as f32), (Drum::VARIATION, 0.0)];
        let mut own = make(&with);
        let mut tuned = Skin::new(playing::RATE, word(1, 0));
        let settings = Settings::usual(drum, drum.usual_hz());
        let wanted: Vec<f32> = (0..frames)
            .map(|i| tuned.tick(&settings, (i == 0).then_some(1.0)))
            .collect();
        let got = alone(&mut *own, &gate);
        let off = got.iter().zip(&wanted).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
        assert!(off < 1e-5, "{drum:?}: {off}");
        own.set_param(Drum::INSTRUMENT, ((index + 1) % Instrument::ALL.len()) as f32);
        let rings = alone(&mut *own, &none);
        let off = rings
            .iter()
            .zip((0..frames).map(|_| tuned.tick(&settings, None)))
            .map(|(a, b)| (a - b).abs())
            .fold(0.0, f32::max);
        assert!(off < 1e-5, "{drum:?} after the change: {off}");
    }
}

/// Velocity makes a stroke louder and brighter, and no velocity makes none.
#[test]
fn velocity_is_loudness_and_brightness() {
    let with = |velocity| hit(&mut *make(&[]), 110.0, velocity, 9600);
    let (hard, soft) = (with(1.0), with(0.3));
    assert!(size(&hard) > 2.0 * size(&soft) && size(&soft) > 0.0);
    assert!(brightness(&hard) > 1.02 * brightness(&soft));
    assert_eq!(size(&with(0.0)), 0.0);
}

/// A hard stroke starts above its note and settles on it, and Pitch drop at 0
/// leaves that out.
#[test]
fn a_hard_stroke_falls_to_its_note() {
    let early = |velocity, drop| {
        let sound = hit(&mut *make(&[(Drum::PITCH_DROP, drop)]), 110.0, velocity, 48_000);
        let near = |part: &[f32]| {
            let found = kudelma_analysis::tone::partial_near(part, f64::from(playing::RATE), 110.0, 500.0).unwrap();
            kudelma_analysis::tone::cents(found, 110.0)
        };
        [near(&sound[..4800]), near(&sound[24_000..])]
    };
    let [starts, settles] = early(1.0, 1.0);
    assert!(starts > 60.0, "{starts}");
    assert!(settles.abs() < 5.0, "{settles}");
    assert!(early(0.2, 1.0)[0] < 0.25 * starts);
    assert!(early(1.0, 0.0)[0].abs() < 5.0);
}

/// A huge positive gate makes a real stroke. When the pitch overflows
/// in hertz the drum keeps its last note. Compare every sample, including
/// the part of the ring after the recovery check's settling time.
#[test]
fn the_snare_rings_like_an_ordinary_stroke_after_huge_inputs() {
    use kudelma_test::{EXTREME_FLIP, EXTREME_FRAMES, EXTREME_RENDER, EXTREME_SETTLE, EXTREME_START};

    let end = EXTREME_START + EXTREME_FRAMES;
    let input = |rest, first, second| {
        let mut cable = vec![rest; EXTREME_RENDER];
        cable[EXTREME_START..EXTREME_FLIP].fill(first);
        cable[EXTREME_FLIP..end].fill(second);
        cable
    };
    let stroke = |pitch: &[f32], gate: &[f32], velocity: &[f32]| {
        let mut drum = make(&[(Drum::INSTRUMENT, SNARE as f32)]);
        play(&mut *drum, 512, &[pitch, gate, velocity], 1)
    };
    let high = f32::MAX;
    let note = input(0.0, 0.0, 0.0);
    let loud = input(1.0, 1.0, 1.0);
    let ordinary = stroke(&note, &input(0.0, 1.0, 1.0), &loud);
    assert!(size(&ordinary[end + EXTREME_SETTLE..]) > 0.0);
    let all = |a, b| {
        let pair = input(0.0, a, b);
        stroke(&pair, &pair, &input(1.0, a, b))
    };
    assert_eq!(all(high, high), ordinary);
    assert!(all(-high, -high).iter().all(|&x| x == 0.0));
    // Both falling pitches reach the lowest note the drum plays.
    let bent = stroke(&input(0.0, 0.0, -1.0), &input(0.0, 1.0, 0.0), &loud);
    assert_eq!(all(high, -high), bent);
}

/// A very soft stroke leaves the wires still, and a hard one throws them.
/// Wires at rest still damp the skin a little, so the test hears only what
/// they add in the highs: the second difference takes away the skin's low
/// tones.
#[test]
fn a_soft_stroke_does_not_rattle() {
    let rattle = |velocity| {
        let set = |snares| [(Drum::INSTRUMENT, SNARE as f32), (Drum::SNARES, snares)];
        let mut with = make(&set(1.0));
        let sound = hit(&mut *with, 185.0, velocity, 4800);
        let without = hit(&mut *make(&set(0.0)), 185.0, velocity, 4800);
        let wires: Vec<f32> = sound.iter().zip(without).map(|(a, b)| a - b).collect();
        let highs: Vec<f32> = wires.windows(3).map(|w| w[0] - 2.0 * w[1] + w[2]).collect();
        size(&highs)
    };
    assert!(rattle(0.03) < 1e-5, "{}", rattle(0.03));
    assert!(rattle(1.0) > 1e-3, "{}", rattle(1.0));
}

/// The controls that wait for a stroke change nothing on a skin that rings
/// (drum.md, rule 2).
#[test]
fn some_controls_wait_for_the_stroke() {
    for (index, value) in [(Drum::INSTRUMENT, 4.0), (Drum::HARDNESS, 1.0), (Drum::POSITION, 0.0)] {
        let (mut same, mut other) = (make(&[]), make(&[]));
        let _ = hit(&mut *same, 110.0, 1.0, 4800);
        let _ = hit(&mut *other, 110.0, 1.0, 4800);
        other.set_param(index, value);
        assert_eq!(rest(&mut *same, 110.0, 4800), rest(&mut *other, 110.0, 4800), "{index}");
        assert_ne!(
            hit(&mut *same, 110.0, 1.0, 4800),
            hit(&mut *other, 110.0, 1.0, 4800),
            "{index}"
        );
    }
}

/// The controls that act at once make no click when they jump while the skin
/// rings.
#[test]
fn a_jump_makes_no_click() {
    for instrument in 0..6 {
        for index in [Drum::PITCH_DROP, Drum::RING, Drum::DAMP] {
            let spec = &DRUM.params[index];
            for (from, to) in [(spec.min, spec.max), (spec.max, spec.min)] {
                let jumps = |moves: bool| {
                    // The wires are noise, and would hide a click.
                    let mut drum = make(&[
                        (Drum::INSTRUMENT, instrument as f32),
                        (Drum::SNARES, 0.0),
                        (index, from),
                    ]);
                    let _ = hit(&mut *drum, 110.0, 1.0, 4800);
                    if moves {
                        drum.set_param(index, to);
                    }
                    bend(&rest(&mut *drum, 110.0, 4800))
                };
                let (still, moved) = (jumps(false), jumps(true));
                assert!(
                    moved < 1.5 * still + 1e-3,
                    "{instrument} {} {from}: {moved}, not {still}",
                    spec.name
                );
            }
        }
    }
}

/// The wires make no click either. They are noise, so a jump is compared with the
/// noise before it and the noise it settles on.
#[test]
fn a_jump_of_the_wires_makes_no_click() {
    for index in [Drum::SNARES, Drum::SNARE_TENSION] {
        let spec = &DRUM.params[index];
        for (from, to) in [(spec.min, spec.max), (spec.max, spec.min)] {
            let jumps = |from: f32, to: f32| {
                let mut drum = make(&[(Drum::INSTRUMENT, SNARE as f32), (index, from)]);
                let _ = hit(&mut *drum, 185.0, 1.0, 1200);
                drum.set_param(index, to);
                bend(&rest(&mut *drum, 185.0, 4800))
            };
            let still = jumps(from, from).max(jumps(to, to));
            let moved = jumps(from, to);
            assert!(moved < 1.5 * still + 1e-3, "{} {from}: {moved}, not {still}", spec.name);
        }
    }
}

/// The same strokes give the same samples in any block size and on any run.
#[test]
fn any_block_size_plays_the_same() {
    let frames = 9600;
    let gate: Vec<f32> = (0..frames).map(|i| f32::from(u8::from(i % 1500 < 700))).collect();
    let pitch: Vec<f32> = (0..frames).map(|i| (i / 400) as f32 * 0.01 - 0.1).collect();
    let velocity = vec![0.8; frames];
    for instrument in 0..6 {
        let with = |block| {
            let mut drum = make(&[(Drum::INSTRUMENT, instrument as f32)]);
            play(&mut *drum, block, &[&pitch, &gate, &velocity], 1)
        };
        let whole = with(512);
        assert_eq!(whole, with(1));
        assert_eq!(whole, with(77));
    }
}

/// Another copy that takes over the state goes on with the same samples, the
/// wires' noise too.
#[test]
fn a_copy_goes_on_with_the_stroke() {
    let mut first = make(&[(Drum::INSTRUMENT, SNARE as f32), (Drum::SEED, 9.0)]);
    let _ = hit(&mut *first, 185.0, 1.0, 1200);
    let mut second = make(&[]);
    assert!(second.copy_state_from(&*first));
    assert_eq!(rest(&mut *first, 185.0, 4800), rest(&mut *second, 185.0, 4800));
}

/// The seed picks the noise of the wires, and a reset plays it again.
#[test]
fn the_seed_picks_the_noise() {
    let with = |seed| make(&[(Drum::INSTRUMENT, SNARE as f32), (Drum::SEED, seed)]);
    let mut drum = with(1.0);
    let first = hit(&mut *drum, 185.0, 1.0, 4800);
    assert_ne!(first, hit(&mut *with(2.0), 185.0, 1.0, 4800));
    drum.reset();
    assert_eq!(first, hit(&mut *drum, 185.0, 1.0, 4800));
}

/// Inputs that are no numbers leave the sound finite, and the next good stroke
/// plays.
#[test]
fn bad_inputs_do_not_stay() {
    let mut drum = make(&[]);
    let bad = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, f32::NAN];
    let sound = play(&mut *drum, 4, &[&bad, &[0.0, 1.0, 0.0, 1.0], &bad], 1);
    assert!(sound.iter().all(|x| x.is_finite()));
    let _ = rest(&mut *drum, 110.0, 512);
    let after = hit(&mut *drum, 110.0, 1.0, 4800);
    assert!(after.iter().all(|x| x.is_finite()) && size(&after) > 1e-3);
}

/// The lights: at rest the chosen drum's ring time alone, then a swing and a
/// rattle that fall.
#[test]
fn the_displays_tell_the_stroke() {
    let mut drum = make(&[(Drum::RING, 2.0), (Drum::INSTRUMENT, SNARE as f32)]);
    let _ = rest(&mut *drum, 185.0, 512);
    let [swing, rings, rattle] = read(&*drum);
    assert_eq!([swing, rattle], [0.0; 2]);
    let real = Instrument::SnareDrum.rings_for(185.0);
    assert!((rings - 2.0 * real).abs() < 1e-3, "{rings}");
    let _ = hit(&mut *drum, 185.0, 1.0, 1200);
    let [swing, _, rattle] = read(&*drum);
    assert!((0.05..=1.0).contains(&swing) && (0.05..=1.0).contains(&rattle));
    let _ = rest(&mut *drum, 185.0, 48_000);
    let later = read(&*drum);
    assert!(later[0] < 0.2 * swing && later[2] < 0.2 * rattle, "{later:?}");
}

/// A second voice has noise in the wires of its own, from the same Seed.
#[test]
fn each_voice_has_its_own_noise() {
    let frames = 4800;
    let (low, up) = (vec![0.0; frames], vec![1.0; frames]);
    let inputs: [&[f32]; 3] = [&low, &up, &up];
    let voice = |voice| play_as(voice, &mut *make(&[(Drum::INSTRUMENT, SNARE as f32)]), &inputs, 1);
    assert_eq!(voice(1), voice(1));
    assert_ne!(voice(1), voice(2));
}

/// Every drum shows Seed, as it picks how the strokes vary. Only a snare has
/// wire controls.
#[test]
fn each_drum_shows_its_own_controls() {
    let mut values: Vec<_> = DRUM.params.iter().map(|param| param.default).collect();
    for (index, drum) in Instrument::ALL.into_iter().enumerate() {
        values[Drum::INSTRUMENT] = index as f32;
        let wires = drum.has_snares();
        assert!(DRUM.is_shown(Drum::SEED, &values));
        assert_eq!(DRUM.is_shown(Drum::SNARES, &values), wires);
        assert_eq!(DRUM.is_shown(Drum::SNARE_TENSION, &values), wires);
    }
}

/// Seed picks a different upper ring on the bass drum. Reset repeats it.
#[test]
fn the_bass_drum_repeats_its_seed() {
    let with = |seed| make(&[(Drum::INSTRUMENT, BASS as f32), (Drum::SEED, seed)]);
    let mut drum = with(1.0);
    let first = hit(&mut *drum, 40.0, 1.0, 4800);
    assert_ne!(first, hit(&mut *with(2.0), 40.0, 1.0, 4800));
    drum.reset();
    assert_eq!(first, hit(&mut *drum, 40.0, 1.0, 4800));
}

/// A bass drum roll keeps the noise and the modes together across an edit.
/// A hand can stop that same stroke after the swap.
#[test]
fn the_bass_drum_keeps_its_tail_across_an_edit() {
    let params = [(Drum::INSTRUMENT, BASS as f32), (Drum::RING, 3.0)];
    let mut first = make(&params);
    for strength in [1.0, 0.4, 0.8] {
        let _ = hit(&mut *first, 40.0, strength, 3600);
    }
    let mut second = make(&params);
    assert!(second.copy_state_from(&*first));
    assert_eq!(rest(&mut *first, 40.0, 4800), rest(&mut *second, 40.0, 4800));
    second.set_param(Drum::DAMP, 1.0);
    let open = rest(&mut *first, 40.0, 12_000);
    let stopped = rest(&mut *second, 40.0, 12_000);
    assert!(size(&stopped[9600..]) < 0.01 * size(&open[9600..]));
    assert!(read(&*second)[1] < 0.05);
}

/// The ring time that the face tells counts the hand on the skin.
#[test]
fn the_ring_time_counts_damp() {
    let told = |damp| {
        let mut drum = make(&[(Drum::DAMP, damp)]);
        let _ = rest(&mut *drum, 110.0, 4800);
        read(&*drum)[1]
    };
    assert!(told(1.0) < 0.05 && told(0.0) > 0.2, "{} {}", told(1.0), told(0.0));
}

/// After a reset the module plays as a new one does, on the note it starts with.
#[test]
fn a_reset_forgets_the_note() {
    let mut drum = make(&[]);
    let _ = hit(&mut *drum, 300.0, 1.0, 4800);
    drum.reset();
    let mut new = make(&[]);
    assert_eq!(read(&*drum), read(&*new));
    assert_eq!(hit(&mut *drum, 90.0, 1.0, 4800), hit(&mut *new, 90.0, 1.0, 4800));
}

/// At Variation 0 two strokes with the same velocity are the same. Above 0
/// they differ, and the same seed repeats the difference (drum.md, rule 11).
#[test]
fn variation_is_a_repeatable_hand() {
    let two = |variation: f32| {
        let mut drum = make(&[
            (Drum::INSTRUMENT, SNARE as f32),
            (Drum::VARIATION, variation),
            (Drum::SNARES, 0.0),
        ]);
        let first = hit(&mut *drum, 185.0, 0.8, 9600);
        let _ = rest(&mut *drum, 185.0, 48_000);
        (first, hit(&mut *drum, 185.0, 0.8, 9600))
    };
    let (a, b) = two(0.0);
    let close = a.iter().zip(&b).all(|(a, b)| (a - b).abs() < 1e-4);
    assert!(close, "at 0 the second stroke differs");
    let (a, b) = two(1.0);
    assert_ne!(a, b);
    assert_eq!((a, b), two(1.0));
}
