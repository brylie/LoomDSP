use super::*;
use crate::faces::tests::one;
use kudelma_core::FaceDraw;
use kudelma_modules::chaos::CHAOTIC_SOURCE;

/// The Chaotic Source's face and what it draws.
fn face() -> (&'static FaceSpec, SplitsDraw) {
    let (_, face) = CHAOTIC_SOURCE.face().expect("a face");
    let FaceDraw::Splits(draw) = face.draws else {
        panic!("a split picture");
    };
    (face, draw)
}

/// The Chaotic Source on `system` at `chaos`.
fn node(system: f32, chaos: f32) -> Node {
    let (controller, id) = one(&CHAOTIC_SOURCE);
    let mut node = controller.graph().node(id).unwrap().clone();
    node.params[CHAOTIC_SOURCE.param_index("system").unwrap()] = system;
    node.params[CHAOTIC_SOURCE.param_index("chaos").unwrap()] = chaos;
    node
}

/// The handle stands at Chaos, at the foot, and the words name the system
/// and the setting.
#[test]
fn the_handle_and_the_words_follow_chaos() {
    let (face, draw) = face();
    let value = value(&CHAOTIC_SOURCE, face, &draw, &node(0.0, 0.62));
    assert_eq!(value.line, "Chaotic Source split picture, Logistic system. Chaos 62%.");
    let [handle] = value.handles[..] else {
        panic!("one handle");
    };
    assert!((handle.x - 0.62).abs() < 1e-6 && handle.y == 0.0 && handle.shown);
}

/// Only a map has a picture: Lorenz's face, which its panel hides, has no
/// dots and shows no handle.
#[test]
fn a_flow_has_no_picture() {
    let (face, draw) = face();
    let value = value(&CHAOTIC_SOURCE, face, &draw, &node(2.0, 0.5));
    let FacePicture::Splits(picture) = value.picture else {
        panic!("a split picture");
    };
    assert!(picture.dots.is_empty());
    assert!(!value.handles[0].shown);
}

/// The dashed line stands at the modulated Chaos, held to the picture, and
/// goes when Chaos is back at its set value.
#[test]
fn the_dashed_line_stands_at_the_modulated_chaos() {
    let (face, _) = face();
    let at = |chaos| node(0.0, chaos).params;
    let line = live_points(&CHAOTIC_SOURCE, face, &at(0.2), &at(0.7));
    assert_eq!(line, [[0.7, 0.0], [0.7, 1.0]]);
    let past = live_points(&CHAOTIC_SOURCE, face, &at(0.2), &at(1.4));
    assert_eq!(past[0], [1.0, 0.0]);
    assert!(live_points(&CHAOTIC_SOURCE, face, &at(0.2), &at(0.2)).is_empty());
}
