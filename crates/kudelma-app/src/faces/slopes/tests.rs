//! Tests for the slopes face in the app, on Noise.

use super::*;
use kudelma_core::param;
use kudelma_modules::osc::NOISE;

/// Noise's face with Colour at choice `colour`.
fn at(colour: usize) -> FaceValue {
    let (controller, id) = crate::faces::tests::one(&NOISE);
    let mut node = controller.graph().node(id).unwrap().clone();
    node.params[param!(NOISE, "colour").index()] = colour as f32;
    value(&NOISE, NOISE.face().unwrap().1, &node)
}

/// The heights of the ends of the chosen line, then of the others.
fn ends(value: &FaceValue) -> (f32, Vec<f32>) {
    let FacePicture::Slopes(picture) = &value.picture else {
        panic!("a slopes face");
    };
    (
        value.curves[0].points[1][1],
        picture.others.iter().map(|line| line[1][1]).collect(),
    )
}

/// White is flat, Brown falls to the bottom, and Pink falls half as far;
/// each colour is bright when chosen, with the other two behind it.
#[test]
fn each_colour_has_its_own_slope() {
    assert_eq!(ends(&at(0)), (1.0, vec![0.5, 0.0]));
    assert_eq!(ends(&at(1)), (0.5, vec![1.0, 0.0]));
    assert_eq!(ends(&at(2)), (0.0, vec![1.0, 0.5]));
    for colour in 0..3 {
        assert_eq!(at(colour).curves[0].points[0], [0.0, 1.0], "all start together");
    }
}

/// The hover text says where the colour is chosen, as the lines take no
/// click.
#[test]
fn the_hover_text_points_at_the_list() {
    let face = NOISE.face().unwrap().1;
    assert_eq!(crate::faces::hover_how(&NOISE, face), "Choose the colour in the list.");
}

/// The spoken line names the colour and what it sounds like.
#[test]
fn the_line_says_what_the_colour_sounds_like() {
    let line = |colour| at(colour).line;
    assert_eq!(line(0), "Noise spectrum slope. Colour White, even.");
    assert_eq!(line(1), "Noise spectrum slope. Colour Pink, softer highs.");
    assert_eq!(line(2), "Noise spectrum slope. Colour Brown, deep.");
}

/// While Colour is modulated, the line of the colour that plays is drawn and
/// said, and neither while the list's own colour plays.
#[test]
fn a_modulated_colour_shows_the_one_that_plays() {
    let FaceDraw::Slopes(draw) = NOISE.face().unwrap().1.draws else {
        panic!("a slopes face");
    };
    let (controller, id) = crate::faces::tests::one(&NOISE);
    let mut node = controller.graph().node(id).unwrap().clone();
    let colour = param!(NOISE, "colour").index();
    node.params[colour] = 1.0;
    let mut live = node.params.clone();
    assert!(live_points(&NOISE, draw, &node.params, &live).is_empty());
    live[colour] = 2.0;
    assert_eq!(live_points(&NOISE, draw, &node.params, &live), [[0.0, 1.0], [1.0, 0.0]]);
    let words = |position| live_words(&NOISE, draw, &node, position);
    assert_eq!(words(Some(1.0)).as_deref(), Some("Now Brown."));
    assert_eq!(words(Some(0.5)), None, "the list's own colour");
    assert_eq!(words(None), None, "no modulation");
}
