use super::*;
use crate::fx::reverb::REVERB;

/// The tempo the Reverb's picture ignores.
const TEMPO: Tempo = Tempo {
    bpm: 120.0,
    quarters_per_bar: 4.0,
};

/// Every parameter at its default, then `changes` set.
fn params(changes: &[(usize, f32)]) -> Vec<f32> {
    let mut params: Vec<f32> = REVERB.params.iter().map(|spec| spec.default).collect();
    for &(index, value) in changes {
        params[index] = value;
    }
    params
}

/// Hall draws its twelve early reflections after the gap, each smaller
/// than the one before, and the tail from the gap's end to -60 dB a decay
/// later, where Decay's handle sits; Pre-delay's sits at the gap's end, at
/// the top.
#[test]
fn hall_draws_its_reflections_and_its_tail() {
    let p = params(&[(Reverb::DECAY, 2.8), (Reverb::PREDELAY, 0.02)]);
    let picture = reverb_stems(&p, TEMPO, 48_000.0);
    assert_eq!(picture.stems.len(), 12);
    assert!(picture.stems.iter().all(|stem| stem.time > 0.02 && !stem.faded));
    assert!(
        picture
            .stems
            .windows(2)
            .all(|w| w[0].time < w[1].time && w[0].level > w[1].level)
    );
    assert!(
        picture.stems.iter().all(|stem| stem.level > 0.0 && stem.level <= 0.9),
        "in dB, -6 dB at most"
    );
    let tail = picture.tail.expect("a reverb has a tail");
    assert_eq!(tail.from, 0.02);
    assert!((tail.to - 2.82).abs() < 1e-6);
    assert_eq!(picture.handles, vec![[tail.to, 0.0], [0.02, 1.0]]);
    assert_eq!(picture.time, 2.8f32 as f64);
    assert!(!picture.held);
}

/// Damping fades the tail: with none it is bright to its end, and at 70%
/// only its first 30% is bright (reverb.md, The Taps face).
#[test]
fn damping_dims_the_tail() {
    let bright = |damping: f32| {
        let p = params(&[(Reverb::DAMPING, damping)]);
        reverb_stems(&p, TEMPO, 48_000.0).tail.expect("a tail").bright
    };
    assert_eq!(bright(0.0), 1.0);
    assert!((bright(0.7) - 0.3).abs() < 1e-6);
}

/// Plate, Cloud, and Spring have no early reflections: only the tail.
#[test]
fn plate_cloud_and_spring_draw_the_tail_alone() {
    for mode in [2.0, 3.0, 4.0] {
        let picture = reverb_stems(&params(&[(Reverb::MODE, mode)]), TEMPO, 48_000.0);
        assert!(picture.stems.is_empty(), "mode {mode}");
        assert!(picture.tail.is_some());
    }
}

/// Size scales the reflections as the module scales its taps: the first
/// reflection at size 0 is a quarter as far past the gap as at size 100%.
#[test]
fn size_scales_the_reflections() {
    let after = |size: f32| {
        let p = params(&[(Reverb::SIZE, size), (Reverb::PREDELAY, 0.0)]);
        reverb_stems(&p, TEMPO, 48_000.0).stems[0].time
    };
    assert!((after(0.0) / after(1.0) - 0.25).abs() < 1e-5);
}

/// The face's words end with the side it shows.
#[test]
fn the_words_say_the_left_side_is_shown() {
    let p = params(&[]);
    let line = face_line(&PanelRead {
        data: &[],
        displays: &[],
        params: &p,
        tempo: 120.0,
        quarters_per_bar: 4.0,
        inputs_cabled: 0,
        link: None,
    });
    assert_eq!(
        line,
        "Reverb, Hall. Decay 2.8 s, pre-delay 20.0 ms, size 70%. Damping 40%: high sounds fade sooner. Left side shown."
    );
}

/// No sound, no edge. Sound starts a run, which takes the decay; it runs
/// again while sound keeps coming, and after the sound stops it finishes
/// its pass and rests.
#[test]
fn the_edge_runs_at_the_decays_pace_while_sound_comes_in() {
    // An eighth of the decay a frame: exact in binary, so a pass is eight.
    let step = 0.125;
    let mut edge = Edge::default();
    edge.tick(0.0, step);
    assert_eq!(edge.place(), 0.0);
    edge.tick(0.5, step);
    assert_eq!(edge.place(), 0.125);
    // Seven more frames of sound reach the end and start again.
    for _ in 0..7 {
        edge.tick(0.5, step);
    }
    assert_eq!(edge.place(), 0.125);
    // Silence: it finishes this pass, then rests.
    for _ in 0..6 {
        edge.tick(0.0, step);
        assert!(edge.place() > 0.0);
    }
    edge.tick(0.0, step);
    assert_eq!(edge.place(), 0.0);
    edge.tick(0.0, step);
    assert_eq!(edge.place(), 0.0);
}

/// A level at -60 dB is not sound coming in; just above it is.
#[test]
fn the_edge_hears_above_minus_60_db() {
    let mut edge = Edge::default();
    edge.tick(0.001, 0.1);
    assert_eq!(edge.place(), 0.0);
    edge.tick(0.0011, 0.1);
    assert!(edge.place() > 0.0);
}
