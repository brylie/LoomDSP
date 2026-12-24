use super::*;

const RATE: f64 = 48_000.0;

/// Runs a sweep of `seconds` on its own position for `frames` frames, and
/// returns each frame.
fn run(curve: Curve, repeat: Repeat, start: f64, end: f64, seconds: f64, frames: usize) -> Vec<Tick> {
    let mut sweep = Sweep::new();
    let step = 1.0 / (seconds * RATE);
    (0..frames)
        .map(|_| sweep.tick(start, end, curve, repeat, step, RATE))
        .collect()
}

/// The first frame at which the frequency reaches `hz`.
fn frame_reaching(ticks: &[Tick], hz: f64) -> usize {
    ticks.iter().position(|t| t.hz >= hz).unwrap()
}

/// The largest step a sine at `hz` can take between two frames, with a
/// little room for rounding.
fn largest_step(hz: f64) -> f32 {
    (TAU * hz / RATE) as f32 * 1.001 + 1e-6
}

/// An exponential sweep spends the same number of frames on each octave
/// (Farina 2000), within one frame.
#[test]
fn exponential_spends_equal_time_per_octave() {
    let ticks = run(Curve::Exponential, Repeat::Once, 20.0, 20_480.0, 1.0, 48_010);
    let octaves: Vec<usize> = (0..=10)
        .map(|n| frame_reaching(&ticks, 20.0 * f64::from(1 << n)))
        .collect();
    let lengths: Vec<usize> = octaves.windows(2).map(|w| w[1] - w[0]).collect();
    let expected = 4_800;
    for length in &lengths {
        assert!(length.abs_diff(expected) <= 1, "octave lengths {lengths:?}");
    }
}

/// A linear sweep spends the same number of frames on each equal step in
/// hertz, within one frame.
#[test]
fn linear_spends_equal_time_per_hertz() {
    let ticks = run(Curve::Linear, Repeat::Once, 100.0, 1_100.0, 1.0, 48_010);
    let marks: Vec<usize> = (0..=10)
        .map(|n| frame_reaching(&ticks, 100.0 + 100.0 * f64::from(n)))
        .collect();
    for w in marks.windows(2) {
        assert!((w[1] - w[0]).abs_diff(4_800) <= 1, "marks {marks:?}");
    }
}

/// The sweep reaches its end on the frame its length says, and a down sweep
/// works too.
#[test]
fn frequency_runs_from_start_to_end() {
    assert_eq!(frequency(20.0, 20_000.0, Curve::Exponential, 0.0), 20.0);
    assert!((frequency(20.0, 20_000.0, Curve::Exponential, 1.0) - 20_000.0).abs() < 1e-9);
    assert!((frequency(1_000.0, 10.0, Curve::Exponential, 0.5) - 100.0).abs() < 1e-9);
    assert_eq!(frequency(100.0, 300.0, Curve::Linear, 0.5), 200.0);
    let ticks = run(Curve::Exponential, Repeat::Once, 20.0, 20_000.0, 0.5, 30_000);
    let done: Vec<usize> = ticks
        .iter()
        .enumerate()
        .filter(|(_, t)| t.done)
        .map(|(i, _)| i)
        .collect();
    assert_eq!(
        done,
        vec![23_999],
        "once fires done one time, on the sweep's last frame"
    );
}

/// A loop starts again at the start, fires `done` each time, and the wave
/// never steps: the jump back changes only the frequency.
#[test]
fn a_loop_restarts_without_a_step_in_the_wave() {
    let ticks = run(Curve::Exponential, Repeat::Loop, 50.0, 5_000.0, 0.1, 24_010);
    let done: Vec<usize> = ticks
        .iter()
        .enumerate()
        .filter(|(_, t)| t.done)
        .map(|(i, _)| i)
        .collect();
    assert_eq!(done.len(), 5, "five sweeps of 0.1 s in a little over 0.5 s");
    for &i in &done {
        assert!(ticks[i + 1].hz < 51.0, "the next frame is back at the start");
    }
    for w in ticks.windows(2) {
        let step = (w[1].value - w[0].value).abs();
        assert!(
            step <= largest_step(w[0].hz.max(w[1].hz)),
            "a step of {step} at {} Hz",
            w[0].hz
        );
    }
}

/// Once holds the end until the wave's next zero crossing, then is silent,
/// and a restart starts from phase 0 without a step.
#[test]
fn once_stops_at_a_zero_crossing_and_restarts_from_zero() {
    let mut sweep = Sweep::new();
    let step = 1.0 / (0.05 * RATE);
    let mut ticks = Vec::new();
    for _ in 0..4_000 {
        ticks.push(sweep.tick(200.0, 300.0, Curve::Linear, Repeat::Once, step, RATE));
    }
    let end = ticks.iter().position(|t| t.done).unwrap();
    let silent = ticks.iter().rposition(|t| t.value != 0.0).unwrap() + 1;
    assert!(silent > end, "it plays on after the end");
    assert!(
        silent - end <= (RATE / 300.0 / 2.0) as usize + 2,
        "within half a cycle of the end"
    );
    assert!(
        ticks[silent - 1].value.abs() <= largest_step(300.0),
        "it stops next to a zero crossing"
    );
    assert!(ticks[silent..].iter().all(|t| t.value == 0.0 && t.hz == 300.0));
    sweep.restart();
    let first = sweep.tick(200.0, 300.0, Curve::Linear, Repeat::Once, step, RATE);
    assert_eq!(first.value, 0.0);
    assert_eq!(first.hz, 200.0);
}

/// A restart mid-sweep goes back to the start without a step in the wave.
#[test]
fn a_restart_mid_sweep_keeps_the_wave_continuous() {
    let mut sweep = Sweep::new();
    let step = 1.0 / RATE;
    let mut last = 0.0;
    for frame in 0..20_000 {
        if frame == 10_007 {
            sweep.restart();
        }
        let tick = sweep.tick(30.0, 3_000.0, Curve::Exponential, Repeat::Loop, step, RATE);
        assert!((tick.value - last).abs() <= largest_step(3_000.0));
        last = tick.value;
    }
    assert!(sweep.position() < 0.25);
}

/// A cable sets the position, `done` fires at its wrap, and the own position
/// holds while the cable is there.
#[test]
fn a_cable_sets_the_position_and_its_wrap_fires_done() {
    let mut sweep = Sweep::new();
    let mut dones = 0;
    for frame in 0..10_000 {
        let p = (frame as f64 / 2_500.0).fract();
        let tick = sweep.tick_at(100.0, 1_600.0, Curve::Exponential, p, RATE);
        assert!((tick.hz - frequency(100.0, 1_600.0, Curve::Exponential, p)).abs() < 1e-9);
        dones += usize::from(tick.done);
    }
    assert_eq!(dones, 4, "four cycles: the start on 0, then three wraps");
    assert_eq!(sweep.position(), 0.0);
}

/// A frequency past half the sample rate is held below it, and a frequency
/// that is not a number stops the wave instead of filling it with NaN.
#[test]
fn wild_frequencies_keep_the_wave_finite() {
    let mut sweep = Sweep::new();
    for _ in 0..100 {
        let tick = sweep.tick(1e9, f64::NAN, Curve::Linear, Repeat::Loop, 0.001, RATE);
        assert!(tick.value.is_finite());
    }
}

/// A cable running backward wraps from near 0 up to near 1, and `done`
/// fires there, as `WrapDetector` counts it: once per wrap, in either
/// direction, and on the first frame only at position 0.
#[test]
fn a_backward_cable_wrap_fires_done() {
    let mut sweep = Sweep::new();
    let fires = |sweep: &mut Sweep, positions: &[f64]| -> Vec<bool> {
        positions
            .iter()
            .map(|&p| sweep.tick_at(20.0, 2_000.0, Curve::Exponential, p, 48_000.0).done)
            .collect()
    };
    assert_eq!(
        fires(&mut sweep, &[0.3, 0.2, 0.1, 0.95, 0.85]),
        vec![false, false, false, true, false]
    );
    let mut fresh = Sweep::new();
    assert_eq!(
        fires(&mut fresh, &[0.0, 0.4]),
        vec![true, false],
        "a cable that starts on 0 fires"
    );
}

/// `Tick.hz` is the frequency the wave plays: past its limit, the held one,
/// in every stage, and below it the frequency itself.
#[test]
fn the_tick_reports_the_frequency_it_plays() {
    let held = RATE * MAX_STEP;
    let mut sweep = Sweep::new();
    let tick = sweep.tick(30_000.0, 30_000.0, Curve::Linear, Repeat::Once, 0.5, RATE);
    assert_eq!(tick.hz, held, "running");
    let tick = sweep.tick(30_000.0, 30_000.0, Curve::Linear, Repeat::Once, 0.5, RATE);
    assert_eq!(tick.hz, held, "the last running frame");
    let tick = sweep.tick(30_000.0, 30_000.0, Curve::Linear, Repeat::Once, 0.5, RATE);
    assert_eq!(tick.hz, held, "finishing");
    for _ in 0..4 {
        sweep.tick(30_000.0, 30_000.0, Curve::Linear, Repeat::Once, 0.5, RATE);
    }
    let tick = sweep.tick(30_000.0, 30_000.0, Curve::Linear, Repeat::Once, 0.5, RATE);
    assert_eq!(tick.value, 0.0, "silent by now");
    assert_eq!(tick.hz, held, "silent");
    assert_eq!(
        Sweep::new().tick_at(30_000.0, 30_000.0, Curve::Linear, 0.3, RATE).hz,
        held,
        "on a cable"
    );
    let tick = Sweep::new().tick(440.0, 440.0, Curve::Linear, Repeat::Loop, 0.001, RATE);
    assert_eq!(tick.hz, 440.0, "below the limit");
}
