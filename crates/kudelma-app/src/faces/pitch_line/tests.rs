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

/// The marks of a Pitch Math with `spread` that sends `output` for C4.
fn spread(spread: f32, output: f32) -> Vec<LineMark> {
    let (draw, node) = line_of(&MATH);
    let mut params = node.params.clone();
    params[MATH.param_index("spread").unwrap()] = spread;
    let now = LineInputs {
        inputs: vec![Some(0.0)],
        output: Some(output),
        counts: None,
    };
    shown(&draw, &node, &params, &plain_scale(), &now, None).1.marks
}

/// Low and High come before the result, so its dot is drawn over them.
#[test]
fn the_pair_is_under_the_result() {
    let marks = spread(1000.0, 0.0);
    let main = marks.iter().position(|mark| mark.main).expect("the output");
    let small = |mark: &LineMark| mark.kind == MarkKind::Small;
    assert_eq!(marks.iter().filter(|mark| small(mark)).count(), 2);
    assert!(marks[..main].iter().any(small) && !marks[main..].iter().any(small));
}

/// Low or High past the end of the line is left out, so nothing stands on
/// the result there.
#[test]
fn a_pair_past_the_end_is_left_out() {
    let small = |output: f32| -> Vec<f32> {
        spread(1000.0, output)
            .iter()
            .filter(|mark| mark.kind == MarkKind::Small)
            .map(|mark| mark.at)
            .collect()
    };
    assert!(small(0.3).is_empty(), "both are past the end");
    let at_end = small(0.1);
    assert_eq!(at_end.len(), 1, "only Low is on the line");
    assert!(at_end[0] < 0.9, "{at_end:?}");
}
