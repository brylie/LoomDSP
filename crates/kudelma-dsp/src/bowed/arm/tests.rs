//! What the arm must do.

use super::*;

const RATE: f32 = 48_000.0;

/// What each of `samples` samples does to an arm that draws at 0.5 m/s.
fn drawn(arm: &mut Arm, samples: usize, turns: bool) -> Vec<(f32, f32)> {
    (0..samples)
        .map(|_| {
            let speed = arm.tick(0.5, 0.0, true, turns, 5.0, true);
            (speed, arm.used)
        })
        .collect()
}

/// A bow that turns uses its whole length, and comes back, over and over. At
/// 0.5 m/s the 0.65 m take 1.3 s.
#[test]
fn the_bow_turns_at_its_end() {
    let mut arm = Arm::new(0.65, RATE);
    let all = drawn(&mut arm, 480_000, true);
    assert!(all.iter().all(|(_, used)| (0.0..=1.0).contains(used)));
    let turns = all.windows(2).filter(|x| x[0].0.signum() != x[1].0.signum()).count();
    assert!((6..=8).contains(&turns), "{turns} turns in 10 s");
    let most = all.iter().map(|x| x.1).fold(0.0, f32::max);
    let least = all[96_000..].iter().map(|x| x.1).fold(1.0, f32::min);
    assert!(most > 0.97 && least < 0.03, "{least} to {most}");
}

/// An endless bow never turns, and its phase starts again at each length.
#[test]
fn an_endless_bow_never_turns() {
    let mut arm = Arm::new(0.65, RATE);
    let all = drawn(&mut arm, 480_000, false);
    assert!(
        all.iter()
            .all(|(speed, used)| *speed > 0.0 && (0.0..1.0).contains(used))
    );
    let lengths = all.windows(2).filter(|x| x[1].1 < x[0].1).count();
    assert_eq!(lengths, 7);
}

/// A faster bow is used up sooner.
#[test]
fn a_fast_bow_ends_sooner() {
    let first_turn = |speed: f32| {
        let mut arm = Arm::new(0.65, RATE);
        (0..960_000)
            .position(|_| {
                arm.tick(speed, 0.0, true, true, 5.0, true);
                arm.way < 0.0
            })
            .unwrap()
    };
    let ratio = first_turn(0.1) as f32 / first_turn(0.4) as f32;
    assert!((3.5..4.5).contains(&ratio), "{ratio}");
}

/// A bow too slow to gather speed for the stroke it is asked for still draws a
/// stroke: it turns at its ends, and not on the way.
#[test]
fn a_heavy_stroke_fits_the_bow() {
    let mut arm = Arm::new(0.55, RATE);
    let mut turns = 0;
    let mut top = 0.0f32;
    let mut way = arm.way;
    for _ in 0..10 * RATE as usize {
        let speed = arm.tick(0.96, 0.0, true, true, 0.5, true);
        top = top.max(speed.abs());
        turns += usize::from(arm.way != way);
        way = arm.way;
    }
    assert!((1..10).contains(&turns), "{turns} turns in 10 seconds");
    assert!(top > 0.4, "{top} m/s");
}
