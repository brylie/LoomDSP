//! The Markov learner example (generators.md, Melody Chain): Melody Chain plays its
//! style and learns from the built-in Changing melody on top, and an edit
//! elsewhere in the patch keeps what it learned (state handover on a new
//! schedule).

use crate::common;

use common::{load_raw, render, render_with};
use kudelma_modules::osc;

/// Four seconds: two bars at 120 BPM in 4/4.
const FRAMES: usize = 192_000;

/// The frame of the edit: one bar in, once it has learned.
const EDIT: usize = 96_000;

/// The example plays from the start, in both halves of the render.
#[test]
fn the_learner_plays_what_it_learns() {
    let (left, _) = render(&mut load_raw("markov-learner.ron"), FRAMES, 512, &[]);
    let loud = |part: &[f32]| part.iter().any(|s| s.abs() > 0.01);
    assert!(loud(&left[..EDIT]), "it plays in the first bar");
    assert!(loud(&left[EDIT..]), "it plays in the second bar");
}

/// A module added elsewhere while the patch plays keeps Melody Chain's table and
/// its stream: the render equals one with no edit. A Melody Chain made fresh by
/// the edit would start its line again and forget its learned moves.
#[test]
fn an_edit_elsewhere_keeps_what_it_learned() {
    let (left, right) = render(&mut load_raw("markov-learner.ron"), FRAMES, 64, &[]);
    let mut parts = load_raw("markov-learner.ron");
    let mut added = false;
    let (e_left, e_right) = render_with(&mut parts, FRAMES, 64, &[], |position, parts| {
        if position >= EDIT && !added {
            parts.controller.add_module(&osc::OSCILLATOR).unwrap();
            parts.controller.commit().unwrap();
            added = true;
        }
    });
    assert!(added);
    assert!(
        left == e_left && right == e_right,
        "the edit changed what Melody Chain plays"
    );
}
