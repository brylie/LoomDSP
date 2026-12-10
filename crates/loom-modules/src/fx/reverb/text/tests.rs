use super::*;
use crate::fx::reverb::REVERB;

/// Every parameter at its default, then `changes` set.
fn params(changes: &[(usize, f32)]) -> Vec<f32> {
    let mut params: Vec<f32> = REVERB.params.iter().map(|spec| spec.default).collect();
    for &(index, value) in changes {
        params[index] = value;
    }
    params
}

/// The line a panel with these parameters speaks.
fn line(params: &[f32]) -> String {
    spoken_line(&PanelRead {
        displays: &[],
        params,
        tempo: 120.0,
        quarters_per_bar: 4.0,
        inputs_cabled: 0,
    })
}

/// The defaults say the spec's line, and each mode, time, and size reads as
/// the readout would say it.
#[test]
fn the_spoken_line_names_the_mode_and_the_times() {
    assert_eq!(
        line(&params(&[])),
        "Reverb, Hall. Decay 2.8 s, pre-delay 20.0 ms, size 70%."
    );
    assert_eq!(
        line(&params(&[
            (Reverb::MODE, 0.0),
            (Reverb::DECAY, 0.5),
            (Reverb::PREDELAY, 0.0),
            (Reverb::SIZE, 0.354)
        ])),
        "Reverb, Room. Decay 500 ms, pre-delay 0 ms, size 35%."
    );
    assert_eq!(
        line(&params(&[
            (Reverb::MODE, 2.0),
            (Reverb::DECAY, 20.0),
            (Reverb::PREDELAY, 0.25)
        ])),
        "Reverb, Plate. Decay 20.0 s, pre-delay 250 ms, size 70%."
    );
}

/// Shimmer says its interval after its name, then its amount, as the
/// Delay's line does: "Reverb, Shimmer, octave up. Shimmer 30%." The other
/// modes say neither.
#[test]
fn shimmer_says_its_interval_and_amount() {
    assert_eq!(
        line(&params(&[(Reverb::MODE, 5.0)])),
        "Reverb, Shimmer, octave up. Shimmer 30%. Decay 2.8 s, pre-delay 20.0 ms, size 70%."
    );
    assert_eq!(
        line(&params(&[
            (Reverb::MODE, 5.0),
            (Reverb::INTERVAL, 2.0),
            (Reverb::SHIMMER, 0.996)
        ])),
        "Reverb, Shimmer, octave down. Shimmer 100%. Decay 2.8 s, pre-delay 20.0 ms, size 70%."
    );
    assert_eq!(
        line(&params(&[(Reverb::INTERVAL, 1.0)])),
        "Reverb, Hall. Decay 2.8 s, pre-delay 20.0 ms, size 70%."
    );
}

/// The preview is flat through the pre-delay, starts at the top, and falls in
/// a straight line to the bottom at the decay.
#[test]
fn the_preview_falls_to_the_bottom_at_the_decay() {
    let params = params(&[(Reverb::DECAY, 1.0), (Reverb::PREDELAY, 0.2)]);
    let span = (0.2 + 1.0) * 1.2;
    let at = |seconds: f32| tail_preview(&params, seconds / span, 48_000.0);
    assert_eq!(at(0.1), 0.0);
    assert!((at(0.2) - 0.9).abs() < 1e-6);
    assert!((at(0.7) - 0.45).abs() < 1e-5);
    assert!(at(1.2).abs() < 1e-5);
    assert_eq!(at(1.4), 0.0);
}
