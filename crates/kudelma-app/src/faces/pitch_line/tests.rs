use super::*;
use kudelma_core::{FaceDraw, LineForm};
use kudelma_modules::pitch::{MATH, QUANTISE};

/// The pitch line of `d` and a node of it at its defaults.
fn line_of(d: &'static ModuleDescriptor) -> (PitchLineDraw, Node) {
    let FaceDraw::NumberLine {
        form: LineForm::Pitch(draw),
    } = d.face().expect("it has a face").1.draws
    else {
        panic!("{} draws no pitch line", d.id);
    };
    let (controller, id) = crate::faces::tests::one(d);
    (draw, controller.graph().node(id).unwrap().clone())
}

/// What a line shows with `input` and `output`, on a patch with no scale
/// module.
fn at(d: &'static ModuleDescriptor, input: f32, output: f32, kept: Option<i32>) -> (LinePicture, LineLive) {
    let (draw, node) = line_of(d);
    let now = LineInputs {
        inputs: vec![Some(input)],
        output: Some(output),
        counts: None,
    };
    shown(&draw, &node, &node.params, &plain_scale(), &now, kept)
}

/// The labels of a picture's ruler, left to right.
fn labels(picture: &LinePicture) -> Vec<&str> {
    picture.rulers[0]
        .ticks
        .iter()
        .map(|tick| tick.label.as_str())
        .filter(|label| !label.is_empty())
        .collect()
}

/// The axis is two octaves round the C nearest to the input. It stays while
/// the input is inside it, and moves by an octave when the input passes an
/// end.
#[test]
fn the_axis_moves_only_when_the_input_leaves_it() {
    let octaves = |input: f32, kept| at(&QUANTISE, input, input, kept).0.octave;
    assert_eq!(octaves(0.02, None), Some(0));
    assert_eq!(octaves(0.08, None), Some(1));
    assert_eq!(octaves(0.08, Some(0)), Some(0), "inside, so it stays");
    assert_eq!(octaves(0.1, Some(0)), Some(0), "the end is inside");
    assert_eq!(octaves(0.101, Some(0)), Some(1));
    assert_eq!(octaves(f32::NAN, Some(2)), Some(2));
    assert_eq!(labels(&at(&QUANTISE, 0.0, 0.0, None).0), ["C3", "C4", "C5"]);
    assert_eq!(labels(&at(&QUANTISE, 0.1, 0.1, Some(1)).0), ["C4", "C5", "C6"]);
}

/// The quantiser's input stands over the line and drops to its output, and
/// Pitch Math's walks along it.
#[test]
fn each_module_joins_its_two_pitches_its_own_way() {
    let kinds = |d| -> Vec<MarkKind> { at(d, 0.0, 0.05, None).1.marks.iter().map(|mark| mark.kind).collect() };
    let snapped = kinds(&QUANTISE);
    assert!(snapped.contains(&MarkKind::Raised) && snapped.contains(&MarkKind::Drop { from: 0.5 }));
    let walked = kinds(&MATH);
    assert!(walked.contains(&MarkKind::Arrow { from: 0.5 }) && !walked.contains(&MarkKind::Raised));
}

/// A Pitch Math that changes nothing draws no arrow, not even the stub of a
/// short one.
#[test]
fn a_pitch_that_does_not_move_has_no_arrow() {
    let marks = at(&MATH, 0.05, 0.05, None).1.marks;
    assert!(!marks.iter().any(|mark| matches!(mark.kind, MarkKind::Arrow { .. })));
}

/// An output past the axis is held at its end with an arrow.
#[test]
fn a_pitch_past_the_axis_sits_at_its_end() {
    let marks = at(&MATH, 0.0, 0.3, None).1.marks;
    let main = marks.iter().find(|mark| mark.main).expect("the output");
    assert_eq!((main.at, main.past), (1.0, Some(kudelma_canvas::End::High)));
}
