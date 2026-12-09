use super::*;

/// Runs a dropped ball with `step` until it rests, and returns the times of
/// its landings in fall units and the time it settled.
fn landings(step: f64, keep: f64, shortest: f64) -> (Vec<f64>, f64) {
    let mut ball = Bounce::new();
    ball.release();
    let (mut times, mut frame) = (Vec::new(), 0u64);
    loop {
        frame += 1;
        let tick = ball.tick(step, keep, shortest);
        assert!((0.0..=1.0).contains(&tick.height));
        if tick.landed {
            times.push(frame as f64 * step);
        }
        if tick.settled {
            return (times, frame as f64 * step);
        }
        assert!(frame < 10_000_000, "never settled");
    }
}

/// The first landing is after one fall time, and each arc after it lasts
/// `sqrt(keep)` times the one before (the geometric series).
#[test]
fn arcs_shrink_by_the_square_root_of_keep() {
    let (keep, step) = (0.64, 1e-5);
    let (times, _) = landings(step, keep, 1e-3);
    assert!((times[0] - 1.0).abs() < 2.0 * step, "{}", times[0]);
    let gaps: Vec<f64> = times.windows(2).map(|w| w[1] - w[0]).collect();
    assert!((gaps[0] - 2.0 * keep.sqrt()).abs() < 2.0 * step, "{}", gaps[0]);
    // Gaps long against the step, so the step does not blur the ratio.
    for pair in gaps.windows(2).filter(|pair| pair[1] > 0.05) {
        let ratio = pair[1] / pair[0];
        assert!((ratio - 0.8).abs() < 2e-3, "ratio {ratio}");
    }
}

/// The whole bounce lasts as long as the series says, up to the arcs left
/// out when they get shorter than `shortest`.
#[test]
fn it_settles_when_the_series_says() {
    let (keep, step, shortest) = (0.5f64, 1e-5, 1e-6);
    let (_, settled) = landings(step, keep, shortest);
    let s = keep.sqrt();
    let total = 1.0 + 2.0 * s / (1.0 - s);
    assert!((settled - total).abs() < 1e-3, "{settled} vs {total}");
}

/// The peak of each arc is the share `keep` of the one before.
#[test]
fn each_peak_keeps_its_share() {
    let (keep, step) = (0.6, 1e-5);
    let mut ball = Bounce::new();
    ball.release();
    let (mut peaks, mut highest, mut in_arc) = (Vec::new(), 0.0f64, false);
    for _ in 0..1_000_000 {
        let tick = ball.tick(step, keep, 1e-3);
        if tick.landed {
            if in_arc {
                peaks.push(highest);
            }
            in_arc = true;
            highest = 0.0;
        }
        highest = highest.max(tick.height);
        if tick.settled {
            break;
        }
    }
    assert!((peaks[0] - 0.6).abs() < 1e-6, "{}", peaks[0]);
    for pair in peaks.windows(2) {
        assert!((pair[1] / pair[0] - keep).abs() < 1e-3);
    }
}

/// Keep 0 lands once and rests: there is no bounce.
#[test]
fn keep_zero_rests_on_the_first_landing() {
    let (times, settled) = landings(0.01, 0.0, 0.0);
    assert_eq!(times.len(), 1);
    assert!((settled - 1.0).abs() < 0.011);
}

/// A drop in the middle of a bounce starts again from the top.
#[test]
fn a_drop_starts_again_from_the_top() {
    let mut ball = Bounce::new();
    ball.release();
    for _ in 0..150 {
        ball.tick(0.01, 0.7, 0.0);
    }
    ball.release();
    assert_eq!(ball.height(), 1.0);
    assert!(!ball.resting());
}

/// A ball at rest stays at 0 and fires nothing; a reset rests it.
#[test]
fn a_resting_ball_stays_still() {
    let mut ball = Bounce::new();
    let tick = ball.tick(0.1, 0.5, 0.0);
    assert_eq!(
        tick,
        Tick {
            height: 0.0,
            landed: false,
            settled: false
        }
    );
    ball.release();
    ball.reset();
    assert_eq!(ball, Bounce::new());
}

/// Splitting the time into a different number of ticks moves the landings by
/// less than one tick: leftover time carries into the next arc.
#[test]
fn landings_do_not_depend_on_the_step() {
    let (fine, _) = landings(1e-5, 0.7, 1e-2);
    let (coarse, _) = landings(3e-4, 0.7, 1e-2);
    assert_eq!(fine.len(), coarse.len());
    for (a, b) in fine.iter().zip(&coarse) {
        assert!((a - b).abs() < 4e-4, "{a} vs {b}");
    }
}

/// A step that is not a number, or a keep that is not, moves nothing and
/// keeps the height finite.
#[test]
fn bad_numbers_move_nothing() {
    let mut ball = Bounce::new();
    ball.release();
    ball.tick(0.3, 0.5, 0.0);
    let before = ball;
    let tick = ball.tick(f64::NAN, 0.5, 0.0);
    assert_eq!(ball, before);
    assert!(tick.height.is_finite());
}
