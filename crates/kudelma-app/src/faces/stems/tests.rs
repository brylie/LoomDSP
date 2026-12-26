use super::*;
use crate::faces::tests::one;
use kudelma_modules::osc::MODAL;
use std::time::Duration;

const RATE: f32 = 48_000.0;

/// A Resonant Body's node with its defaults, and then `params` set.
fn node(params: &[(&str, f32)]) -> Node {
    let (controller, id) = one(&MODAL);
    let mut node = controller.graph().node(id).unwrap().clone();
    for &(name, value) in params {
        let index = MODAL.param_index(name).unwrap();
        node.params[index] = value;
    }
    node
}

/// The Resonant Body's face.
fn face() -> &'static FaceSpec {
    MODAL.face().unwrap().1
}

/// The live picture of `node` in `state`.
fn picture(node: &Node, state: &StemsState) -> StemsLive {
    live(&MODAL, face(), node, state, RATE)
}

/// The line says the body, the ring time, the tones, and whether they ring.
#[test]
fn the_line_says_what_would_ring_and_what_does() {
    let node = node(&[("body", 1.0)]);
    let still = value(&MODAL, face(), &node);
    assert_eq!(still.line, "Resonant Body response curve, Bar body. Decay 1.5 s.");
    let rest = StemsState::default();
    // The last 3 of the bar's 16 are above what the sample rate can hold.
    assert_eq!(
        live_words(face(), &node, &rest, RATE),
        "13 tones, the first at 262 Hz. Silent."
    );
    let mut rings = rest;
    rings.levels[0] = 0.5;
    assert!(live_words(face(), &node, &rings, RATE).ends_with("Ringing."));
}

/// One tone, and none, have words of their own.
#[test]
fn a_body_with_few_tones_says_so() {
    let rest = StemsState::default();
    let one = node(&[("modes", 1.0)]);
    assert_eq!(live_words(face(), &one, &rest, RATE), "1 tone, at 262 Hz. Silent.");
    let none = node(&[("octave", 7.0)]);
    assert_eq!(live_words(face(), &none, &rest, RATE), "No tone can ring.");
    assert!(picture(&none, &rest).tones.is_empty());
}

/// The handle stands at the first tone's ring time, lower for a longer one,
/// and a drag follows the pointer though the value rises as it goes down.
#[test]
fn the_handle_goes_down_as_the_tone_rings_longer() {
    let at = |decay| value(&MODAL, face(), &node(&[("decay", decay)]));
    let (short, long) = (at(0.2), at(5.0));
    assert!(long.handles[0].y < short.handles[0].y);
    assert_eq!(short.falls, [true]);
    assert!(at(30.0).handles[0].y.abs() < 1e-6, "the longest is at the plot's foot");
    let first = picture(&node(&[("decay", 0.2)]), &StemsState::default()).tones[0];
    assert!((ring_height(first.ring) - short.handles[0].y).abs() < 1e-4);
}

/// Tune and Octave stand beside the readout with no units.
#[test]
fn the_pitch_settings_stand_beside_the_readout() {
    let value = value(&MODAL, face(), &node(&[("octave", -2.0)]));
    assert_eq!(
        value.picture,
        FacePicture::Stems(StemsPicture {
            beside: "Tune 0  Octave \u{2212}2".to_string()
        })
    );
    assert_eq!(value.readouts.len(), 1);
    let beside = |params: &[(&str, f32)]| match super::value(&MODAL, face(), &node(params)).picture {
        FacePicture::Stems(picture) => picture.beside,
        other => panic!("not a stems face: {other:?}"),
    };
    assert_eq!(beside(&[("tune", 7.0)]), "Tune +7  Octave 0");
    assert_eq!(beside(&[("tune", -10.0)]), "Tune \u{2212}10  Octave 0");
    assert_eq!(beside(&[("tune", 0.25)]), "Tune +0.25  Octave 0");
}

/// The stems move right with the pitch at the input, and each level stays
/// with its own tone when a lower one falls off the axis.
#[test]
fn the_stems_follow_the_pitch() {
    let node = node(&[]);
    let mut state = StemsState::default();
    let middle = picture(&node, &state).tones[0].at;
    state.pitch = 0.1;
    assert!(picture(&node, &state).tones[0].at > middle);
    state.pitch = -0.4;
    state.levels[1] = 1.0;
    let low = picture(&node, &state);
    assert_eq!(low.tones.len(), 15, "16 Hz is under the axis");
    assert_eq!((low.tones[0].now, low.tones[1].now), (1.0, 0.0), "33 Hz rings");
}

/// The level axis runs from 48 dB under a strike's loudest tone up to it.
#[test]
fn the_level_axis_is_48_db() {
    let at = |db: f32| height(10.0_f32.powf(db / 20.0), -48.0);
    assert!((at(-24.0) - 0.5).abs() < 1e-5);
    assert_eq!((at(0.0), at(6.0), at(-60.0)), (1.0, 1.0, 0.0));
    assert_eq!((height(0.0, -48.0), height(f32::NAN, -48.0)), (0.0, 0.0));
}

/// With reduced motion the picture steps every 250 ms, and asks for frames
/// until its last step shows the rest. The words step at every setting.
#[test]
fn the_picture_steps_with_reduced_motion_and_the_words_always() {
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    let state = |pitch| StemsState {
        pitch,
        ..StemsState::default()
    };
    for reduced in [false, true] {
        let mut step = StemsStep::default();
        step.take(state(0.1), reduced, at(0));
        assert!(!step.behind);
        let soon = step.take(state(0.2), reduced, at(100));
        assert_eq!(soon.state.pitch, if reduced { 0.1 } else { 0.2 });
        assert_eq!(soon.said.pitch, 0.1);
        assert!(step.behind);
        let later = step.take(state(0.2), reduced, at(260));
        assert_eq!((later.state.pitch, later.said.pitch), (0.2, 0.2));
        assert!(!step.behind);
    }
}
