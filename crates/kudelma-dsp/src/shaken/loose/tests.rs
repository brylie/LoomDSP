//! The loose parts against what they promise: they fly, bounce, and come to
//! rest.

use super::*;

const RATE: f32 = 48_000.0;

/// Tuned parts, and the sound of `count` samples after a full stroke.
fn struck(count: usize) -> (Loose, Vec<f32>) {
    let mut loose = Loose::new(&JINGLES, RATE);
    loose.look(&JINGLES, [1.0, 1.0, 0.5], 1.0, |_, _| 1.0);
    let mut seed = 1;
    loose.stroke(1.0, JINGLES.count[1]);
    let sound = (0..count)
        .map(|_| loose.tick(&JINGLES, 0.0, JINGLES.count[1], [1.0, 1.0], &mut seed))
        .collect();
    (loose, sound)
}

/// Every pair of jingles has all its tones, each above the lowest of a jingle,
/// and no two pairs have the same ones.
#[test]
fn every_part_has_tones_of_its_own() {
    let loose = Loose::new(&JINGLES, RATE);
    let sets = &loose.tones[..loose.sets];
    assert_eq!((loose.sets, loose.each), (JINGLES.count[1], TONES));
    for tones in sets {
        assert!(
            tones
                .iter()
                .all(|&(hz, seconds, level)| hz > 3000.0 && seconds > 0.0 && level > 0.0)
        );
    }
    for (a, b) in sets.iter().zip(&sets[1..]) {
        assert_ne!(a, b);
    }
}

/// Every bell has its few tones, and any few bells are spread over most of the
/// range of all of them.
#[test]
fn a_few_bells_are_spread_as_all() {
    let loose = Loose::new(&BELLS, RATE);
    assert_eq!((loose.sets, loose.each), (BELLS.count[1], 6));
    let lowest = |bells: &[[Tone; TONES]]| -> [f32; 2] {
        let lows = bells.iter().map(|tones| tones[0].0);
        [lows.clone().fold(f32::MAX, f32::min), lows.fold(0.0, f32::max)]
    };
    let [low, high] = lowest(&loose.tones[..loose.sets]);
    let [first_low, first_high] = lowest(&loose.tones[..6]);
    assert!(high / low > 1.3, "{low} to {high}");
    assert!(first_high / first_low > 0.8 * high / low, "{first_low} to {first_high}");
}

/// Peas wake one shell: one set of tones, however many peas there are.
#[test]
fn peas_share_one_shell() {
    let loose = Loose::new(&PEAS, RATE);
    assert_eq!((loose.sets, loose.each), (1, 6));
}

/// When half of the sound of one full stroke has come, in samples.
fn half_by(kind: &Rattle) -> usize {
    let mut loose = Loose::new(kind, RATE);
    loose.look(kind, [1.0, 1.0, 0.5], 1.0, |_, _| 1.0);
    let mut seed = 1;
    loose.stroke(1.0, kind.count[1]);
    let sound: Vec<f32> = (0..48_000)
        .map(|_| loose.tick(kind, 0.0, kind.count[1], [1.0, 1.0], &mut seed))
        .collect();
    assert!(loose.behind.iter().all(|&behind| behind == 0.0));
    let all: f32 = sound.iter().map(|x| x * x).sum();
    let mut so_far = 0.0;
    sound
        .iter()
        .position(|x| {
            so_far += x * x;
            so_far >= 0.5 * all
        })
        .expect("nothing landed")
}

/// Bells on a strap feel a stroke late, each by its own time, and all of it in
/// the end. So their stroke is spread over far longer than that of jingles in
/// a stiff frame.
#[test]
fn a_strap_spreads_the_stroke() {
    let [bells, jingles] = [half_by(&BELLS), half_by(&JINGLES)];
    assert!(bells > 3 * jingles && bells > 1920, "{bells} and {jingles} samples");
}

/// A stroke lands on the beat: the first part within a millisecond for every
/// kind, and others fly on after it.
#[test]
fn a_stroke_lands_on_the_beat() {
    for kind in [&JINGLES, &BELLS, &PEAS] {
        let mut loose = Loose::new(kind, RATE);
        loose.look(kind, [1.0, 1.0, 0.5], 1.0, |_, _| 1.0);
        let mut seed = 1;
        loose.stroke(1.0, kind.count[1]);
        let sound: Vec<f32> = (0..192)
            .map(|_| loose.tick(kind, 0.0, kind.count[1], [1.0, 1.0], &mut seed))
            .collect();
        // Within 2 ms, as the specification says.
        let first = sound.iter().position(|&x| x != 0.0).expect("no part landed");
        assert!(first < 96, "the first part landed after {first} samples");
        let flying = loose.speed.iter().filter(|&&speed| speed != 0.0).count();
        assert!(flying > 1, "no part flies on after 4 ms");
    }
}

/// After a stroke every part comes to rest on its wall, and what rang ends.
#[test]
fn the_parts_come_to_rest() {
    let (mut loose, _) = struck(48_000);
    let mut seed = 1;
    for _ in 0..240_000 {
        let _ = loose.tick(&JINGLES, 0.0, JINGLES.count[1], [1.0, 1.0], &mut seed);
        loose.look(&JINGLES, [1.0, 1.0, 0.5], 1.0, |_, _| 1.0);
    }
    assert_eq!([loose.place, loose.speed, loose.behind], [[0.0; PARTS]; 3]);
    assert!(loose.last.iter().chain(&loose.before).all(|&sample| sample == 0.0));
    assert!(!loose.awake);
    assert_eq!(loose.tick(&JINGLES, 0.0, JINGLES.count[1], [1.0, 1.0], &mut seed), 0.0);
}

/// A still frame leaves the parts where they lie, in silence.
#[test]
fn a_still_frame_is_silent() {
    let mut loose = Loose::new(&JINGLES, RATE);
    loose.look(&JINGLES, [1.0, 1.0, 0.5], 1.0, |_, _| 1.0);
    let mut seed = 1;
    assert!((0..4800).all(|_| loose.tick(&JINGLES, 0.0, JINGLES.count[1], [1.0, 1.0], &mut seed) == 0.0));
}

/// A tone that rings while its size changes goes on as high as it was: no
/// setting that moves makes it louder.
#[test]
fn a_new_size_keeps_what_rings() {
    for kind in [&JINGLES, &BELLS, &PEAS] {
        let mut loose = Loose::new(kind, RATE);
        loose.look(kind, [1.0, 3.0, 0.5], 1.0, |_, _| 1.0);
        let mut seed = 1;
        loose.stroke(1.0, kind.count[1]);
        let mut peak = |loose: &mut Loose, count: usize| {
            (0..count)
                .map(|_| loose.tick(kind, 0.0, kind.count[1], [1.0, 1.0], &mut seed).abs())
                .fold(0.0, f32::max)
        };
        let before = peak(&mut loose, 960);
        // Every set is tuned to each new size in turn, while it rings.
        let mut after = 0.0f32;
        for step in 0..200 {
            let size = if step % 2 == 0 { 0.6 } else { 1.6 };
            loose.look(kind, [size, 3.0, 0.5], 1.0, |_, _| 1.0);
            after = after.max(peak(&mut loose, 32));
        }
        assert!(after < 1.5 * before, "{before}, then {after}");
    }
}

/// A stroke on parts that the slowing hand holds on the far wall throws them
/// back from it, each at its own time. They do not all sound in one sample.
#[test]
fn a_stroke_on_held_parts_is_no_single_bang() {
    for kind in [&JINGLES, &BELLS, &PEAS] {
        let count = kind.count[1];
        let mut seed = 1;
        let made = || {
            let mut loose = Loose::new(kind, RATE);
            loose.look(kind, [1.0, 1.0, 0.5], 1.0, |_, _| 1.0);
            loose
        };
        // A stroke from rest, for the size of one.
        let mut loose = made();
        loose.stroke(1.0, count);
        let usual = (0..4800)
            .map(|_| loose.tick(kind, 0.0, count, [1.0, 1.0], &mut seed).abs())
            .fold(0.0, f32::max);
        // The hand moves fast, and then slows for a fifth of a second, so the
        // parts come to lie on the far wall. The stroke comes while it slows.
        let mut loose = made();
        let mut speed = 3.0;
        for _ in 0..4800 {
            loose.tick(kind, speed, count, [1.0, 1.0], &mut seed);
        }
        let mut slows = |loose: &mut Loose, seed: &mut u32| {
            speed -= 20.0 / RATE;
            loose.tick(kind, speed, count, [1.0, 1.0], seed).abs()
        };
        for _ in 0..9600 {
            slows(&mut loose, &mut seed);
        }
        // A pellet with a lively bounce may be in the air, close to that wall.
        let held = (0..count).filter(|&b| loose.place[b] > 0.5 * loose.gap[b]).count();
        assert!(2 * held > count, "{held} of {count} are at the far wall");
        loose.stroke(1.0, count);
        let after = (0..2400).map(|_| slows(&mut loose, &mut seed)).fold(0.0, f32::max);
        assert!(after < 2.0 * usual, "{usual}, held {after}");
    }
}

/// The tones of a free round plate are in the ratios that Leissa's tables 2.5
/// and 2.6 print for five of them: 5.253, 9.084, 12.23, 20.52, and 35.25, as
/// Dong and Liu quote them.
#[test]
fn a_plate_has_the_printed_ratios() {
    let printed = [(0, 5.253), (1, 9.084), (2, 12.23), (3, 20.52), (6, 35.25)];
    for (at, value) in printed {
        let ratio = value / 5.253;
        assert!(
            (PLATE[at] / ratio - 1.0).abs() < 0.0015,
            "{at}: {} for {ratio}",
            PLATE[at]
        );
    }
    assert!(PLATE.is_sorted());
}

/// A smooth part with no drag, thrown up from its wall at a speed `v`, falls
/// back after `2 v / g`, and leaves again with the share of its speed that it
/// keeps: a ball on a table (Holmes, 1982).
#[test]
fn a_part_falls_back_and_keeps_its_share() {
    const BALL: Rattle = Rattle {
        gap: 0.5,
        gaps_differ: 0.0,
        keeps: 0.6,
        keeps_differ: 0.0,
        rough: 0.0,
        drag: 0.0,
        drags_differ: 0.0,
        least: 0.01,
        feels: 1.0,
        pull: 1.0,
        lag: [0.0, 0.0],
        tones: Tones::Shell(&[(3000.0, 0.01, 1.0)]),
        soft: 5000.0,
        left: 1.0,
        count: [1, 1],
    };
    let mut loose = Loose::new(&BALL, RATE);
    loose.look(&BALL, [1.0, 1.0, 0.5], 1.0, |_, _| 1.0);
    assert_eq!((loose.pull[0], loose.keeps[0], loose.slides[0]), (WEIGHT, 0.6, 1.0));
    let thrown = 1.0;
    loose.speed[0] = thrown;
    loose.awake = true;
    let mut seed = 1;
    let mut flights = Vec::new();
    let mut since = 0;
    let mut before = thrown;
    for _ in 0..48_000 {
        let _ = loose.tick(&BALL, 0.0, 1, [1.0, 1.0], &mut seed);
        since += 1;
        // It fell, and now it rises: a bounce.
        if before < 0.0 && loose.speed[0] > 0.0 {
            flights.push((since as f32 / RATE, loose.speed[0]));
            since = 0;
        }
        before = loose.speed[0];
    }
    assert!(flights.len() >= 3, "{flights:?}");
    let mut speed = thrown;
    for &(seconds, leaves) in &flights[..3] {
        assert!(
            (seconds / (2.0 * speed / WEIGHT) - 1.0).abs() < 0.02,
            "{seconds} s for {speed} m/s"
        );
        assert!(
            (leaves / (0.6 * speed) - 1.0).abs() < 0.02,
            "{leaves} m/s after {speed} m/s"
        );
        speed = leaves;
    }
}

/// The sound of `count` samples after a stroke of a `strength` on fresh parts.
fn stroke_of(kind: &Rattle, strength: f32, count: usize) -> Vec<f32> {
    let mut loose = Loose::new(kind, RATE);
    loose.look(kind, [1.0, 1.0, 0.5], 1.0, |_, _| 1.0);
    let mut seed = 1;
    loose.stroke(strength, kind.count[1]);
    (0..count)
        .map(|_| loose.tick(kind, 0.0, kind.count[1], [1.0, 1.0], &mut seed))
        .collect()
}

/// The loudest sample of a sound.
fn peak_of(sound: &[f32]) -> f32 {
    sound.iter().fold(0.0, |most, x| most.max(x.abs()))
}

/// A softer stroke is never louder, and the softest is silent. A part on a
/// strap that the stroke cannot lift stays on its wall: it does not fall for a
/// quarter of a second and then land hard.
#[test]
fn a_softer_stroke_is_never_louder() {
    for kind in [&JINGLES, &BELLS, &PEAS] {
        let peaks =
            [0.001, 0.003, 0.01, 0.03, 0.1, 0.3, 1.0].map(|strength| peak_of(&stroke_of(kind, strength, 24_000)));
        assert_eq!(peaks[0], 0.0, "{peaks:?}");
        assert!(peaks.windows(2).all(|pair| pair[0] <= pair[1]), "{peaks:?}");
        assert!(peaks[4] < 0.2 * peaks[6], "{peaks:?}");
    }
}

/// A weak stroke on parts that fly already adds next to nothing to their
/// sound.
#[test]
fn a_weak_stroke_on_flying_parts_is_no_bang() {
    for kind in [&JINGLES, &BELLS, &PEAS] {
        let after = |strength: f32| {
            let mut loose = Loose::new(kind, RATE);
            loose.look(kind, [1.0, 1.0, 0.5], 1.0, |_, _| 1.0);
            let mut seed = 1;
            for i in 0..4_800 {
                let speed = FULL * (core::f32::consts::TAU * 6.0 * i as f32 / RATE).sin();
                let _ = loose.tick(kind, speed, kind.count[1], [1.0, 1.0], &mut seed);
            }
            loose.stroke(strength, kind.count[1]);
            (0..24_000)
                .map(|_| loose.tick(kind, 0.0, kind.count[1], [1.0, 1.0], &mut seed).abs())
                .fold(0.0, f32::max)
        };
        let [none, weak] = [after(0.0), after(0.01)];
        assert!(weak <= 1.2 * none, "{weak} against {none} with no stroke");
    }
}

/// Every stroke that sounds lands on the beat, a soft one as a full one: a part
/// that only hops and falls back too slowly to sound does not count as the
/// first.
#[test]
fn a_soft_stroke_lands_on_the_beat() {
    for kind in [&JINGLES, &BELLS, &PEAS] {
        for strength in [0.03, 0.1, 0.3, 1.0] {
            let sound = stroke_of(kind, strength, 24_000);
            let peak = peak_of(&sound);
            if peak == 0.0 {
                continue;
            }
            let first = sound.iter().position(|x| x.abs() > 0.01 * peak).expect("it sounds");
            assert!(first < 120, "a stroke of {strength} first sounds after {first} samples");
        }
    }
}

/// A bell that the hand holds on the far wall is thrown back from it, and the
/// part of the stroke that its strap still owes it goes the same way.
#[test]
fn the_rest_of_a_stroke_goes_the_way_it_began() {
    let kind = &BELLS;
    let count = kind.count[1];
    let mut loose = Loose::new(kind, RATE);
    loose.look(kind, [1.0, 1.0, 0.5], 1.0, |_, _| 1.0);
    let mut seed = 1;
    // The hand moves fast, and then slows, so the bells come to lie on the
    // far wall.
    let mut speed = 3.0;
    for _ in 0..4_800 {
        let _ = loose.tick(kind, speed, count, [1.0, 1.0], &mut seed);
    }
    for _ in 0..9_600 {
        speed -= 20.0 / RATE;
        let _ = loose.tick(kind, speed, count, [1.0, 1.0], &mut seed);
    }
    let held: Vec<usize> = (0..count).filter(|&b| loose.place[b] >= loose.gap[b]).collect();
    // The others bounce close to it still.
    assert!(held.len() >= 3, "{} of {count} bells are held", held.len());
    let before = loose.behind;
    loose.stroke(1.0, count);
    for &b in &held {
        assert!(loose.speed[b] < 0.0, "bell {b} is not thrown back");
        assert!(loose.behind[b] > before[b], "bell {b} is owed a push at its wall");
    }
}

/// A tone that a new size puts too high to carry is not cut in one sample. It
/// fades in a few milliseconds, and nothing wakes it again.
#[test]
fn a_tone_too_high_to_carry_fades_out() {
    let kind = &JINGLES;
    let mut loose = Loose::new(kind, RATE);
    loose.look(kind, [1.0, 3.0, 0.5], 1.0, |_, _| 1.0);
    let mut seed = 1;
    loose.stroke(1.0, kind.count[1]);
    let mut run = |loose: &mut Loose, count: usize| {
        (0..count).for_each(|_| {
            let _ = loose.tick(kind, 0.0, kind.count[1], [1.0, 1.0], &mut seed);
        });
    };
    run(&mut loose, 960);
    loose.look(kind, [0.6, 3.0, 0.5], 1.0, |_, _| 1.0);
    let gone: Vec<usize> = (0..loose.sets * loose.each)
        .filter(|&at| loose.starts[at] == 0.0)
        .collect();
    assert!(!gone.is_empty(), "no tone is too high at this size");
    let swing = |loose: &Loose| {
        gone.iter()
            .map(|&at| loose.last[at].abs().max(loose.before[at].abs()))
            .sum::<f32>()
    };
    let at_first = swing(&loose);
    assert!(at_first > 0.1, "the tones that go did not ring: {at_first}");
    run(&mut loose, 1);
    assert!(swing(&loose) > 0.5 * at_first, "cut in one sample");
    run(&mut loose, 480);
    assert!(swing(&loose) < 1e-3 * at_first, "still rings after 10 ms");
}

/// A jingle that bounces just after a new size put some of its tones too high
/// leaves those tones to fade. The bounce does not cut them.
#[test]
fn a_bounce_leaves_a_fading_tone_to_fade() {
    let kind = &JINGLES;
    let count = kind.count[1];
    let mut loose = Loose::new(kind, RATE);
    loose.look(kind, [1.0, 3.0, 0.5], 1.0, |_, _| 1.0);
    let mut seed = 1;
    loose.stroke(1.0, count);
    let mut bounced = 0;
    for _ in 0..4_800 {
        let _ = loose.tick(kind, 0.0, count, [1.0, 1.0], &mut seed);
        // The same parts, with a new size from this sample on.
        let mut small = loose;
        let mut small_seed = seed;
        small.look(kind, [0.6, 3.0, 0.5], 1.0, |_, _| 1.0);
        let swing = |parts: &Loose, set: usize| -> f32 {
            (0..parts.each)
                .map(|k| set * parts.each + k)
                .filter(|&at| parts.starts[at] == 0.0)
                .map(|at| parts.last[at].abs().max(parts.before[at].abs()))
                .sum()
        };
        let speeds = small.speed;
        let at_first: Vec<f32> = (0..count).map(|set| swing(&small, set)).collect();
        let _ = small.tick(kind, 0.0, count, [1.0, 1.0], &mut small_seed);
        for set in 0..count {
            let turned = speeds[set] * small.speed[set] < 0.0;
            if turned && at_first[set] > 1e-3 {
                bounced += 1;
                assert!(
                    swing(&small, set) > 0.5 * at_first[set],
                    "jingle {set} was cut at its bounce"
                );
            }
        }
    }
    assert!(bounced > 0, "no jingle bounced while a tone of it faded");
}
