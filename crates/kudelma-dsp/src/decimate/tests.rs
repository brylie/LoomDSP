use super::*;
use crate::testing::tone_response;

/// A steady signal passes unchanged, on either grid.
#[test]
fn a_steady_signal_passes() {
    let mut decimator = Decimator::new();
    decimator.prefill(|_| 0.7);
    for _ in 0..50 {
        assert!((decimator.fill_smooth(|_| 0.7) - 0.7).abs() < 1e-6);
        assert!((decimator.fill_fine(|_| 0.7) - 0.7).abs() < 1e-6);
    }
}

/// The band: a tone is [`DELAY`] samples late at every frequency, flat at
/// 1 kHz, and 1 to 2 dB down at 16 kHz. Tones past half the rate
/// fold back 18 dB down at 28 kHz and 36 dB down from 34 kHz.
#[test]
fn the_filter_keeps_the_band_and_takes_out_what_folds() {
    let rate = f64::from(crate::testing::RATE);
    let response = |hz: f64| {
        let (mut decimator, mut n) = (Decimator::new(), 0.0f64);
        // The tone is read from the same clock as the measure's own.
        tone_response(hz, crate::testing::RATE, |_| {
            let now = n;
            n += 1.0;
            decimator.fill_smooth(|before| (std::f64::consts::TAU * hz * (now - before) / rate).sin())
        })
    };
    for hz in [1_000.0, 5_000.0, 10_000.0] {
        let (gain, phase) = response(hz);
        let late = -phase / std::f64::consts::TAU * rate / hz;
        let cycle = rate / hz;
        let off = (late - DELAY as f64) / cycle;
        assert!(
            (off - off.round()).abs() * cycle < 1e-3,
            "{hz} Hz is {late} samples late"
        );
        assert!(gain <= 1.02, "{hz} Hz: {gain}");
    }
    let db = |hz: f64| 20.0 * response(hz).0.log10();
    assert!(db(1_000.0).abs() < 0.05, "{}", db(1_000.0));
    let top = db(16_000.0);
    assert!((-3.0..-1.0).contains(&top), "16 kHz: {top}");
    assert!(db(28_000.0) < -18.0, "28 kHz: {}", db(28_000.0));
    for hz in [34_000.0, 50_000.0, 70_000.0, 90_000.0] {
        assert!(db(hz) < -36.0, "{hz} Hz: {}", db(hz));
    }
}

/// On the fine grid a step keeps its place between the samples to 1/64 of a
/// sample: the sum of the response after it moves by the step's lateness.
#[test]
fn a_step_keeps_its_place() {
    let area = |since: f64| {
        let mut decimator = Decimator::new();
        let first = decimator.fill_fine(|before| if before <= since { 1.0 } else { 0.0 });
        f64::from(first) + (0..8).map(|_| f64::from(decimator.fill_smooth(|_| 1.0))).sum::<f64>()
    };
    let start = area(0.0);
    for i in 1..=20 {
        let since = f64::from(i) / 20.0;
        assert!((area(since) - start - since).abs() <= 1.0 / 64.0 + 1e-4, "{since}");
    }
}

/// A reset returns to the state of `new`.
#[test]
fn reset_is_new() {
    let mut decimator = Decimator::new();
    decimator.fill_fine(|before| before);
    decimator.reset();
    assert_eq!(decimator, Decimator::new());
}
