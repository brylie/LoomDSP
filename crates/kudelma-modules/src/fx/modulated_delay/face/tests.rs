//! Tests of the Modulated Delay's face.

use super::*;

/// The parameters at their defaults, then `set`.
fn params(set: &[(usize, f32)]) -> Vec<f32> {
    let mut params: Vec<f32> = MODULATED_DELAY.params.iter().map(|p| p.default).collect();
    for &(index, value) in set {
        params[index] = value;
    }
    params
}

/// The picture at `set`.
fn picture(set: &[(usize, f32)]) -> TapsPicture {
    let tempo = Tempo {
        bpm: 120.0,
        quarters_per_bar: 4.0,
    };
    stems(&params(set), tempo, 48_000.0)
}

/// The band is the reach of rule 1's delay, from none to twice Delay at
/// full depth, and its far end holds the Depth handle.
#[test]
fn the_band_is_the_reach_of_a_copy() {
    let full = [(ModulatedDelay::DELAY, 0.02), (ModulatedDelay::DEPTH, 1.0)];
    assert_eq!(band(&params(&full)), [0.0, 0.04]);
    let half = [(ModulatedDelay::DELAY, 0.02), (ModulatedDelay::DEPTH, 0.5)];
    assert_eq!(band(&params(&half)), [0.01, 0.03]);
    assert_eq!(picture(&half).handles[1][0], 0.03);
    assert!(
        AXIS[1]
            >= band(&params(&[
                (ModulatedDelay::DELAY, LONGEST),
                (ModulatedDelay::DEPTH, 1.0)
            ]))[1]
    );
}

/// The dry sound is at 0, at Delay in Through-zero, and nowhere in Vibrato.
#[test]
fn each_mode_puts_the_dry_sound_where_it_plays() {
    let dry = |mode: f32| {
        let stems = picture(&[(ModulatedDelay::MODE, mode)]).stems;
        stems
            .iter()
            .find(|stem| stem.kind == StemKind::Dry)
            .map(|stem| stem.time)
    };
    for mode in [0.0, 1.0, 2.0, 5.0] {
        assert_eq!(dry(mode), Some(0.0), "mode {mode}");
    }
    assert_eq!(dry(3.0), Some(0.012), "Through-zero");
    assert_eq!(dry(4.0), None, "Vibrato");
}

/// A copy's place is even along the log axis, and 0 only for no copy.
#[test]
fn each_place_of_a_copy_is_on_the_axis() {
    assert_eq!(place(0.0), 0.0);
    assert_eq!(place(1e-6), 0.001, "a copy before the axis stands at its start");
    assert!((place((AXIS[0] * AXIS[1]).sqrt()) - 0.5).abs() < 1e-6);
    assert_eq!(place(AXIS[1]), 1.0);
}

/// The words say the settings, and what moves the sweep.
#[test]
fn the_words_say_what_moves_the_sweep() {
    let read = |params: &[f32], cabled: u64, words: fn(&PanelRead<'_>) -> String| {
        words(&PanelRead {
            data: &[],
            displays: &[],
            params,
            tempo: 120.0,
            quarters_per_bar: 4.0,
            inputs_cabled: cabled,
            link: None,
        })
    };
    let plain = params(&[]);
    assert_eq!(
        read(&plain, 0, line),
        "Modulated Delay, Chorus. Delay 12.0 ms, depth 30%. Mix 50%."
    );
    let vibrato = params(&[(ModulatedDelay::MODE, 4.0)]);
    assert_eq!(
        read(&vibrato, 0, line),
        "Modulated Delay, Vibrato. Delay 12.0 ms, depth 30%."
    );
    assert_eq!(read(&plain, 0, sweep_words), "Rate 0.80 Hz.");
    let notes = params(&[(ModulatedDelay::RATE_MODE, 1.0)]);
    assert_eq!(read(&notes, 0, sweep_words), "One sweep per 1 bar.");
    assert_eq!(
        read(&notes, 1 << ModulatedDelay::PHASE_IN, sweep_words),
        "Swept by a cable."
    );
}
