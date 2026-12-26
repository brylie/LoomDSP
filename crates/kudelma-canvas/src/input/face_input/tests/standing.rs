//! A handle on a distance: no line through it, and no press or focus while it
//! has nowhere to stand (module-faces.md, A handle on a distance).

use super::*;

/// The values of a face with two handles, the second shown or not.
fn two(shown: bool) -> PanelValues {
    let second = HandlePlace {
        x: 0.8,
        shown,
        ..MIDDLE
    };
    values(&[MIDDLE, second])
}

/// A handle whose face says it does not show takes no press and no focus,
/// though its knob twin shows.
#[test]
fn a_handle_with_nowhere_to_stand_is_not_there() {
    let scene = Scene::new(vec![face_module(vec![handle(1, None), handle(2, None)])], Vec::new());
    let selected = BTreeSet::from([1]);
    for shown in [true, false] {
        let values = two(shown);
        let canvas = CanvasModel::new(&scene, &selected).values(&values);
        let (_, layout, value) = canvas.face_parts(1, 0).expect("the face");
        let at = layout.handle_centre(value.handles[1]);
        assert_eq!(canvas.handle_at(1, at).is_some(), shown);
        assert_eq!(canvas.handle_shown(1, 0, 1), shown);
        assert!(canvas.handle_shown(1, 0, 0), "the other stays");
    }
}

/// The dotted line runs through a frequency's handle and not through one the
/// value names as unlined.
#[test]
fn a_handle_on_a_distance_has_no_line() {
    let scene = Scene::new(vec![face_module(vec![handle(1, None), handle(2, None)])], Vec::new());
    let selected = BTreeSet::new();
    let values = two(true);
    let canvas = CanvasModel::new(&scene, &selected).values(&values);
    let (_, layout, value) = canvas.face_parts(1, 0).expect("the face");
    let marks = |unlined: &[usize]| {
        let value = FaceValue {
            unlined: unlined.to_vec(),
            ..value.clone()
        };
        crate::face::handle::tests::lit_marks(&layout, &value, &kudelma_style::DARK).len()
    };
    let (both, one, none) = (marks(&[]), marks(&[1]), marks(&[0, 1]));
    assert!(both > one && one > none, "{both}, {one}, {none}");
}
