use super::*;
use crate::testing::tone_response;

/// Whole-hertz frequencies spaced in thirds of an octave from 20 Hz to
/// `0.45 f_s`, with both ends.
fn band(rate: f32) -> Vec<f64> {
    let top = (BAND_HIGH * f64::from(rate)).floor();
    let mut hz: Vec<f64> = (0..)
        .map(|i| (20.0 * 2f64.powf(f64::from(i) / 3.0)).round())
        .take_while(|&hz| hz < top)
        .collect();
    hz.push(top);
    hz
}

/// The gain and phase of the Real and the Imaginary output at `hz`.
fn responses(hz: f64, rate: f32) -> [(f64, f64); 2] {
    let mut real = Hilbert::new();
    let mut imaginary = Hilbert::new();
    [
        tone_response(hz, rate, |x| real.tick(x).real),
        tone_response(hz, rate, |x| imaginary.tick(x).imaginary),
    ]
}

/// Rule 42 and its criterion: from 20 Hz to `0.45 f_s` at 44.1, 48, 96,
/// and 192 kHz, Imaginary is 90 degrees behind Real within the fit's error,
/// and both outputs are flat within 0.01 dB.
#[test]
fn the_outputs_are_ninety_degrees_apart_and_flat() {
    for rate in [44_100.0, 48_000.0, 96_000.0, 192_000.0] {
        for hz in band(rate) {
            let [(real_gain, real_phase), (imaginary_gain, imaginary_phase)] = responses(hz, rate);
            let difference = (real_phase - imaginary_phase).to_degrees().rem_euclid(360.0);
            assert!(
                (difference - 90.0).abs() <= PHASE_ERROR_DEGREES,
                "{hz} Hz at {rate}: {difference} degrees"
            );
            for gain in [real_gain, imaginary_gain] {
                let db = 20.0 * gain.log10();
                assert!(db.abs() < 0.01, "{hz} Hz at {rate}: {db} dB");
            }
        }
    }
}

/// The figure rule 42 records is the fit's: the error reaches it, within a
/// hundredth of a degree, somewhere in the band.
#[test]
fn the_recorded_error_is_the_fits() {
    let rate = 48_000.0;
    let worst = band(rate)
        .into_iter()
        .chain((1..40).map(|i| f64::from(i) * 500.0))
        .map(|hz| {
            let [(_, real), (_, imaginary)] = responses(hz, rate);
            ((real - imaginary).to_degrees().rem_euclid(360.0) - 90.0).abs()
        })
        .fold(0.0, f64::max);
    assert!(worst > PHASE_ERROR_DEGREES - 0.1, "{worst}");
    // Rule 42 states the figure as 0.501 degree.
    assert!(PHASE_ERROR_DEGREES <= 0.501 && worst <= 0.501, "{worst}");
}

/// The envelope of a 1 kHz sine of amplitude 0.5 is 0.5 within 1% after
/// settling.
#[test]
fn the_envelope_follows_a_sine() {
    let mut pair = Hilbert::new();
    let step = std::f64::consts::TAU * 1_000.0 / 48_000.0;
    for n in 0..48_000 {
        let envelope = pair.tick((0.5 * (step * f64::from(n)).sin()) as f32).envelope();
        if n >= 24_000 {
            assert!((envelope - 0.5).abs() < 0.005, "frame {n}: {envelope}");
        }
    }
}

/// Rule 6: an impulse rings down to exact zeros.
#[test]
fn an_impulse_rings_down_to_exact_zeros() {
    let mut pair = Hilbert::new();
    pair.tick(1.0);
    let settled = (0..192_000).any(|_| {
        pair.tick(0.0)
            == Outputs {
                real: 0.0,
                imaginary: 0.0,
            }
            && pair == Hilbert::new()
    });
    assert!(settled, "{pair:?}");
}

/// Every coefficient puts its pole inside the unit circle.
#[test]
fn every_section_is_stable() {
    assert!(REAL.iter().chain(&IMAGINARY).all(|a| a.abs() < 1.0));
}
