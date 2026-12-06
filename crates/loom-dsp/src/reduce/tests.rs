use super::*;

/// The lengths of the holds `hold` makes over `frames` frames at the nominal
/// `step` and `jitter`: the frames from each taken frame to the next. The
/// first entry is the first hold, which starts at frame 0.
fn hold_lengths(hold: &mut Hold, step: f64, jitter: f32, frames: usize) -> Vec<usize> {
    let mut takes = Vec::new();
    for frame in 0..frames {
        if hold.tick(step, jitter) {
            takes.push(frame);
        }
    }
    takes.windows(2).map(|pair| pair[1] - pair[0]).collect()
}

/// At a 1 kHz rate and 48 kHz, every hold is 48 frames, and the first frame
/// is taken, so the first hold is 48 frames too (rule 18). At 8 kHz every
/// hold is 6 frames: a sum of steps of 1/6 lands a hair below 1 in `f64`,
/// and the tolerance still takes it (ruling 11).
#[test]
fn holds_have_the_same_length_from_the_first() {
    for (rate, frames) in [(1_000.0, 48), (8_000.0, 6)] {
        let mut hold = Hold::new(7);
        assert!(hold.tick(Hold::step(rate, 48_000.0), 0.0), "the first frame is taken");
        let mut hold = Hold::new(7);
        let lengths = hold_lengths(&mut hold, Hold::step(rate, 48_000.0), 0.0, 48_000);
        assert!(lengths.len() > 100, "{rate} Hz");
        assert!(lengths.iter().all(|&n| n == frames), "{rate} Hz: {lengths:?}");
    }
}

/// Without the tolerance, a hold of 1/6 steps would come one frame late
/// somewhere in a second: the test above would not hold by luck.
#[test]
fn a_step_of_a_sixth_falls_short_of_1_in_f64() {
    let step = Hold::step(8_000.0, 48_000.0);
    let mut phase = 0.0;
    let mut short = false;
    for _ in 0..8_000 {
        let mut sum = phase;
        for _ in 0..6 {
            sum += step;
        }
        short |= sum < 1.0;
        phase = sum - 1.0;
    }
    assert!(short, "no sum fell below 1, so the tolerance is untested");
}

/// With jitter at 100%, a hold lasts from half to one and a half times its
/// nominal length, and the mean rate holds within 2% over 10 s (rule 20).
#[test]
fn jitter_moves_each_hold_and_keeps_the_mean_rate() {
    let mut hold = Hold::new(3);
    let lengths = hold_lengths(&mut hold, Hold::step(1_000.0, 48_000.0), 1.0, 480_000);
    assert!(lengths.iter().all(|&n| (23..=72).contains(&n)), "{lengths:?}");
    let (short, long) = (lengths.iter().min().unwrap(), lengths.iter().max().unwrap());
    assert!(
        *short <= 26 && *long >= 69,
        "the spread reaches both ends: {short} to {long}"
    );
    let rate = lengths.len() as f64 / (lengths.iter().sum::<usize>() as f64 / 48_000.0);
    assert!((rate / 1_000.0 - 1.0).abs() < 0.02, "mean rate {rate} Hz");
}

/// At or above the sample rate, every frame is taken (rule 18): the step is
/// held at 1, so the phase never climbs.
#[test]
fn a_rate_at_or_above_the_sample_rate_takes_every_frame() {
    for rate in [48_000.0, 96_000.0] {
        let mut hold = Hold::new(1);
        assert!(
            (0..1_000).all(|_| hold.tick(Hold::step(rate, 48_000.0), 0.0)),
            "{rate} Hz"
        );
    }
}

/// A rate change acts on the next frame: halfway through a 20 Hz hold, a
/// change to 48 kHz takes the very next frame.
#[test]
fn a_rate_change_acts_on_the_next_frame() {
    let mut hold = Hold::new(1);
    let slow = Hold::step(20.0, 48_000.0);
    assert!(hold.tick(slow, 0.0));
    for _ in 0..1_000 {
        assert!(!hold.tick(slow, 0.0));
    }
    assert!(
        !hold.tick(Hold::step(48_000.0, 48_000.0), 0.0),
        "this frame only grows the phase"
    );
    assert!(hold.tick(Hold::step(48_000.0, 48_000.0), 0.0), "the next one is taken");
}

/// `reset` returns to the state of `new`, and `restart` changes only the
/// stream: the same seed then gives the same holds.
#[test]
fn reset_and_restart() {
    let step = Hold::step(1_000.0, 48_000.0);
    let mut hold = Hold::new(5);
    let first = hold_lengths(&mut hold, step, 1.0, 9_600);
    hold.reset();
    assert_eq!(hold, Hold::new(5));
    assert_eq!(hold_lengths(&mut hold, step, 1.0, 9_600), first);

    let mut other = Hold::new(6);
    other.restart(5);
    assert_eq!(other, Hold::new(5), "a hold at rest restarted from 5 is a new one");
    assert_ne!(hold_lengths(&mut Hold::new(6), step, 1.0, 9_600), first);
}

/// The step is exactly `2^(1 - bits)` at every whole bit, so 8 bits give
/// multiples of `2^-7` on every platform, and it moves smoothly between.
#[test]
fn the_step_is_exact_at_whole_bits() {
    for bits in 1..=24 {
        assert_eq!(step_size(bits as f32), 2.0_f32.powi(1 - bits), "{bits} bits");
    }
    let (a, b, c) = (step_size(7.9), step_size(8.0), step_size(8.1));
    assert!(a > b && b > c, "{a} {b} {c}");
    assert!((step_size(7.5) - 2.0_f32.powf(-6.5)).abs() < 1e-9);
}

/// Rounding: to the nearest step, half away from 0. At 1 bit, 0.4 is 0 and
/// 0.6 is 1. Silence stays silence, and values past ±1 are rounded, not
/// clipped (rule 19).
#[test]
fn rounding_to_the_nearest_step() {
    let q = step_size(1.0);
    assert_eq!(q, 1.0);
    for (x, y) in [
        (0.4, 0.0),
        (0.6, 1.0),
        (-0.6, -1.0),
        (0.0, 0.0),
        (1.7, 2.0),
        (-2.6, -3.0),
    ] {
        assert_eq!(round_to(x, q), y, "{x}");
    }
    let q = step_size(8.0);
    for i in -1_000..=1_000 {
        let x = i as f32 * 0.00173;
        let y = round_to(x, q);
        assert_eq!(y * 128.0, (y * 128.0).round(), "{x} gives {y}");
        assert!((y - x).abs() <= q / 2.0, "{x} gives {y}");
    }
}

/// Dither lies from `-q` up to `q`, has a mean near 0, and is triangular:
/// about a quarter of its values lie past `q/2` in size, where a uniform
/// noise as wide would put half.
#[test]
fn dither_is_triangular_and_within_a_step() {
    let q = step_size(8.0);
    let mut dither = Dither::new(9);
    let values: Vec<f32> = (0..100_000).map(|_| dither.draw(q)).collect();
    assert!(values.iter().all(|v| (-q..q).contains(v)));
    let mean = values.iter().map(|&v| f64::from(v)).sum::<f64>() / values.len() as f64;
    assert!(mean.abs() < 0.01 * f64::from(q), "mean {mean}");
    let outer = values.iter().filter(|v| v.abs() > q / 2.0).count() as f64 / values.len() as f64;
    assert!((outer - 0.25).abs() < 0.01, "share past q/2: {outer}");
}

/// `reset` and `restart` start the dither again from a seed.
#[test]
fn dither_restarts_from_its_seed() {
    let q = step_size(4.0);
    let mut dither = Dither::new(2);
    let first: Vec<f32> = (0..64).map(|_| dither.draw(q)).collect();
    dither.reset();
    assert_eq!(dither, Dither::new(2));
    let mut other = Dither::new(3);
    other.restart(2);
    assert_eq!((0..64).map(|_| other.draw(q)).collect::<Vec<_>>(), first);
}
