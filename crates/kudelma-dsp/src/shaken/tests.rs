//! The shaken instruments against their tables and their promises.
//! The lab measures their sound.

use super::*;
use crate::testing::subnormals;

const RATE: f32 = 48_000.0;

const SHAKEN: [Instrument; 4] = [
    Instrument::Maracas,
    Instrument::Shaker,
    Instrument::Tambourine,
    Instrument::SleighBells,
];

/// A gate that is on, with a full stroke on the first sample of `count`.
fn struck(shaken: &mut Shaken, settings: &Settings, count: usize) -> Vec<f32> {
    (0..count)
        .map(|i| {
            let play = Play {
                gate: true,
                strike: (i == 0).then_some(1.0),
                ..Play::default()
            };
            shaken.tick(settings, play)
        })
        .collect()
}

/// `seconds` of a hand that swings `hz` times a second over `far` of its range.
fn swung(shaken: &mut Shaken, settings: &Settings, hz: f32, far: f32, seconds: f32) -> Vec<f32> {
    (0..(seconds * RATE) as usize)
        .map(|i| {
            let turn = i as f32 / RATE * hz;
            let hand = far * (core::f32::consts::TAU * turn).sin();
            shaken.tick(
                settings,
                Play {
                    hand,
                    ..Play::default()
                },
            )
        })
        .collect()
}

/// The size of a sound.
fn size(sound: &[f32]) -> f32 {
    (sound.iter().map(|x| x * x).sum::<f32>() / sound.len() as f32).sqrt()
}

/// The list holds every instrument once, every table fits, and only the
/// tambourine has a skin, whose modes come first.
#[test]
fn every_table_fits() {
    for instrument in Instrument::ALL {
        let kind = instrument.kind();
        assert!(kind.modes.len() <= MODES, "{instrument:?}");
        assert_eq!(kind.thump > 0.0, instrument == Instrument::Tambourine);
        let lowest = kind.modes.iter().take(SKIN).map(|mode| mode.0).fold(f32::MAX, f32::min);
        assert_eq!(lowest < 500.0, kind.thump > 0.0, "{instrument:?}");
    }
}

/// Half of the knob is the usual number of beads, and the ends are the ends.
#[test]
fn half_a_knob_is_the_usual_number() {
    for instrument in SHAKEN {
        let usual = instrument.usual_beads();
        assert_eq!([0.0, 0.5, 1.0].map(|k| instrument.beads_at(k)), [0.0, usual, 1.0]);
    }
}

/// At their usual settings the maracas have 40 peas, the tambourine 8 pairs of
/// jingles, and the sleigh bells 12 bells, as the specification says.
#[test]
fn the_usual_number_of_loose_parts() {
    let parts = |instrument: Instrument| {
        let rattle = instrument.kind().loose.expect("it has loose parts");
        rattle.parts(instrument.beads_at(0.5))
    };
    assert_eq!(
        [Instrument::Maracas, Instrument::Tambourine, Instrument::SleighBells].map(parts),
        [40, 8, 12]
    );
}

/// A softer stroke of the gate, with the stroke back that follows when the
/// gate ends, is never louder than a harder one, for every instrument. The
/// softest is next to silent.
#[test]
fn a_softer_gate_is_never_louder() {
    for instrument in Instrument::ALL {
        let settings = Settings::usual(instrument);
        let peaks = [0.01, 0.03, 0.1, 0.3, 1.0].map(|velocity| {
            let mut shaken = Shaken::new(RATE, 1);
            (0..48_000)
                .map(|i| {
                    let play = Play {
                        gate: i < 4_800,
                        strike: (i == 0).then_some(velocity),
                        ..Play::default()
                    };
                    shaken.tick(&settings, play).abs()
                })
                .fold(0.0, f32::max)
        });
        assert!(
            peaks.windows(2).all(|pair| pair[0] <= pair[1]),
            "{instrument:?}: {peaks:?}"
        );
        assert!(peaks[0] < 0.05 * peaks[4], "{instrument:?}: {peaks:?}");
    }
}

/// A still hand is silent wherever it is, and a hand that moves plays every
/// instrument, louder when it is faster.
#[test]
fn the_hand_alone_plays() {
    for instrument in Instrument::ALL {
        let settings = Settings::usual(instrument);
        for hand in [-1.0, 0.0, 0.7] {
            let mut still = Shaken::new(RATE, 1);
            let play = Play {
                hand,
                ..Play::default()
            };
            assert!((0..9600).all(|_| still.tick(&settings, play) == 0.0), "{instrument:?}");
        }
        let slow = size(&swung(&mut Shaken::new(RATE, 1), &settings, 1.5, 0.5, 1.5));
        let fast = size(&swung(&mut Shaken::new(RATE, 1), &settings, 5.0, 0.5, 1.5));
        assert!(fast > 1.5 * slow && fast > 0.01, "{instrument:?}: {slow}, then {fast}");
    }
}

/// The energy of the beads falls by 60 dB in the time the table says.
#[test]
fn beads_settle_in_time() {
    for instrument in SHAKEN {
        let kind = instrument.kind();
        let settings = Settings::usual(instrument);
        let mut beads = Shaken::new(RATE, 1);
        let _ = struck(&mut beads, &settings, (8.0 * kind.throw * RATE) as usize);
        // What is left of the throw would go on feeding them.
        beads.beads.thrown = 0.0;
        let start = beads.swing();
        let held = Play {
            gate: true,
            ..Play::default()
        };
        for _ in 0..(0.5 * instrument.settles_for(1.0) * RATE) as usize {
            let _ = beads.tick(&settings, held);
        }
        let fell = 20.0 * (beads.swing() / start).log10();
        assert!(
            (-31.5..-28.5).contains(&fell),
            "{instrument:?} fell {fell} dB in half its time"
        );
    }
}

/// The end of the gate is the stroke back, lighter than the first.
#[test]
fn the_end_of_the_gate_is_the_stroke_back() {
    for instrument in SHAKEN {
        let settings = Settings::usual(instrument);
        let mut shaken = Shaken::new(RATE, 1);
        let first = size(&struck(&mut shaken, &settings, 4800));
        let held = Play {
            gate: true,
            ..Play::default()
        };
        (0..72_000).for_each(|_| {
            let _ = shaken.tick(&settings, held);
        });
        let back: Vec<f32> = (0..4800).map(|_| shaken.tick(&settings, Play::default())).collect();
        let back = size(&back);
        assert!(
            back > 0.2 * first && back < 0.95 * first,
            "{instrument:?}: {back} after {first}"
        );
    }
}

/// One seed gives one sound, and another gives another.
#[test]
fn the_seed_picks_the_hits() {
    for instrument in Instrument::ALL {
        let settings = Settings::usual(instrument);
        let sound = |seed: u32| struck(&mut Shaken::new(RATE, seed), &settings, 4800);
        assert_eq!(sound(7), sound(7), "{instrument:?}");
        assert_ne!(sound(7), sound(8), "{instrument:?}");
        let mut again = Shaken::new(RATE, 1);
        let _ = struck(&mut again, &settings, 500);
        again.reset(7);
        assert_eq!(struck(&mut again, &settings, 4800), sound(7), "{instrument:?}");
    }
}

/// A new instrument plays at once, with no step, and sounds as it does new.
#[test]
fn a_changed_instrument_is_a_new_one() {
    for (from, to) in [
        (Instrument::SleighBells, Instrument::Shaker),
        (Instrument::Shaker, Instrument::Tambourine),
    ] {
        let mut used = Shaken::new(RATE, 1);
        let before = struck(&mut used, &Settings::usual(from), 3000);
        used.reseed(5);
        let after = struck(&mut used, &Settings::usual(to), 9000);
        let new = struck(&mut Shaken::new(RATE, 5), &Settings::usual(to), 9000);
        for (a, b) in after[2000..].iter().zip(&new[2000..]) {
            assert!((a - b).abs() < 1e-6, "{from:?} to {to:?}");
        }
        let step = (after[0] - before[2999]).abs();
        let usual = before.windows(2).map(|x| (x[1] - x[0]).abs()).fold(0.0f32, f32::max);
        assert!(step <= usual, "{step}, not {usual}");
    }
}

/// At rest, nothing is left to work on: every number that fades has come to 0.
#[test]
fn everything_comes_to_rest() {
    for instrument in Instrument::ALL {
        let settings = Settings::usual(instrument);
        let mut shaken = Shaken::new(RATE, 1);
        let _ = swung(&mut shaken, &settings, 3.0, 1.0, 1.0);
        (0..288_000).for_each(|_| {
            let _ = shaken.tick(&settings, Play::default());
        });
        assert_eq!(shaken.hand.speed, 0.0, "{instrument:?}");
        assert_eq!([shaken.beads.thrown, shaken.beads.energy], [0.0; 2], "{instrument:?}");
        assert_eq!(shaken.swing(), 0.0, "{instrument:?}");
        assert!((0..MODES).all(|k| shaken.ring.height(k) == 0.0), "{instrument:?}");
    }
}

/// After the hardest throw, a hand that jumps from end to end with a full
/// stroke, every instrument is silent in the end: no part bounces for ever.
#[test]
fn a_hard_throw_ends_in_silence() {
    for instrument in Instrument::ALL {
        let settings = Settings::usual(instrument);
        let mut shaken = Shaken::new(RATE, 1);
        for i in 0..2_400 {
            let play = Play {
                hand: if i < 1_200 { -1.0 } else { 1.0 },
                gate: true,
                strike: (i == 0).then_some(1.0),
            };
            let _ = shaken.tick(&settings, play);
        }
        // The peas are down in half a second, and the bells have rung out.
        (0..288_000).for_each(|_| {
            let _ = shaken.tick(&settings, Play::default());
        });
        let after = (0..4_800)
            .map(|_| shaken.tick(&settings, Play::default()).abs())
            .fold(0.0, f32::max);
        assert_eq!(after, 0.0, "{instrument:?}");
    }
}

/// When an instrument has come to rest, nothing is left that a processor is slow
/// with.
#[test]
fn silence_is_exact() {
    for instrument in Instrument::ALL {
        let settings = Settings::usual(instrument);
        let mut shaken = Shaken::new(RATE, 1);
        let _ = struck(&mut shaken, &settings, 4_800);
        for second in 0..40 {
            for _ in 0..48_000 {
                let _ = shaken.tick(&settings, Play::default());
            }
            let slow = subnormals(&shaken);
            assert!(slow.is_empty(), "{instrument:?} after {second} s: {slow:?}");
        }
    }
}

/// No setting brings a sound to the limit, with as many beads as there are, in a hand
/// that shakes as hard as it can, and with strokes of the gate.
#[test]
fn extremes_stay_in_range() {
    for (instrument, seed) in Instrument::ALL
        .into_iter()
        .flat_map(|one| [(one, 1), (one, 7), (one, 99)])
    {
        for hardness in [0.0, 0.5, 1.0] {
            for size in [0.6, 1.0, 1.6] {
                for ring in [0.3, 1.0, 3.0] {
                    let settings = Settings {
                        size,
                        ring,
                        hardness,
                        beads: 1.0,
                        settling: 4.0,
                        instrument,
                    };
                    let mut shaken = Shaken::new(RATE, seed);
                    let mut sound = swung(&mut shaken, &settings, 10.0, 1.0, 0.6);
                    sound.extend(struck(&mut shaken, &settings, 9600));
                    let peak = sound.iter().fold(0.0f32, |peak, x| peak.max(x.abs()));
                    assert!(peak < 1.0, "{instrument:?} {seed} {hardness} {size} {ring}: {peak}");
                }
            }
        }
    }
}

/// The sound of one stroke at each of `velocities`, from many seeds one after another,
/// as the hits are random.
fn strokes<const N: usize>(instrument: Instrument, velocities: [f32; N]) -> [Vec<f32>; N] {
    let settings = Settings::usual(instrument);
    velocities.map(|velocity| {
        (1..41)
            .flat_map(|seed| {
                let mut shaken = Shaken::new(RATE, 7919 * seed);
                (0..4800).map(move |i| {
                    let play = Play {
                        gate: true,
                        strike: (i == 0).then_some(velocity),
                        ..Play::default()
                    };
                    shaken.tick(&settings, play)
                })
            })
            .collect()
    })
}

/// The mean frequency of a sound, in hertz: how fast it changes for its size.
fn brightness(sound: &[f32]) -> f32 {
    let steps: Vec<f32> = sound.windows(2).map(|x| x[1] - x[0]).collect();
    size(&steps) / size(sound) * RATE / core::f32::consts::TAU
}

/// A harder stroke is brighter, and not only louder. The tambourine has its own test,
/// as its palm adds low tones.
#[test]
fn an_accent_is_brighter() {
    for instrument in [Instrument::Maracas, Instrument::Shaker, Instrument::SleighBells] {
        let [light, hard] = strokes(instrument, [0.3, 1.0]);
        let ratio = brightness(&hard) / brightness(&light);
        assert!(ratio > 1.04, "{instrument:?}: {ratio}");
        assert!(size(&hard) > 3.0 * size(&light), "{instrument:?}");
    }
}

/// A full throw lands at once, so its start stands out more than a light one's.
#[test]
fn an_accent_is_sharper() {
    for instrument in SHAKEN {
        let [light, hard] = strokes(instrument, [0.3, 1.0]).map(|sound| {
            let part = |from: usize, to: usize| -> Vec<f32> {
                sound.chunks(4800).flat_map(|one| one[from..to].to_vec()).collect()
            };
            size(&part(0, 480)) / size(&part(960, 2400))
        });
        assert!(hard > 1.15 * light, "{instrument:?}: {light}, {hard}");
    }
}

/// A light stroke of the tambourine is a shake, with hardly any skin. A full one meets
/// the palm, and the skin and the rim are a good part of the sound.
#[test]
fn a_strong_stroke_meets_the_palm() {
    let [light, hard] = strokes(Instrument::Tambourine, [0.3, 1.0]).map(|sound| {
        let mut low = 0.0;
        let under: Vec<f32> = sound
            .iter()
            .map(|x| {
                low += 0.13 * (x - low);
                low
            })
            .collect();
        (size(&under) / size(&sound)).powi(2)
    });
    assert!(light < 0.08, "{light}");
    assert!(hard > 0.2, "{hard}");
}

/// Give one stroke a known amount of motion. At three flight times
/// after the first group starts to arrive, the fraction still aloft is
/// exp(−3) × (1 + 3 + 9/2). Landing all the grains spends the original
/// amount once, including the few that met the wall straight away.
#[test]
fn the_throw_spends_one_stroke() {
    for rate in [8_000.0, 44_100.0, 48_000.0, 96_000.0] {
        for (back, duration, lead) in [(false, 0.019, 0.65), (true, 0.0365, 0.58)] {
            let mut beads = Beads::new(&SHAKER, rate);
            let mut flight = Flight::new(rate);
            flight.start(rate, 1.0, back, &mut beads);
            let left = beads.thrown;
            let mut total = f64::from(beads.energy);
            let check = ((3.0 + lead) * duration * rate).round() as usize;
            for i in 0..2 * rate as usize {
                if i == check {
                    let actual = beads.thrown / left;
                    assert!(
                        (actual - 8.5 * (-3.0_f32).exp()).abs() < 0.003,
                        "{rate} Hz, {back}, {actual}"
                    );
                }
                let landing = flight.land(0.0, &mut beads);
                assert!(landing >= 0.0);
                total += f64::from(landing);
            }
            assert_eq!(beads.thrown, 0.0);
            assert!((total - 1.0).abs() < 1e-4, "{rate} Hz, {back}, {total}");
        }
    }
}
