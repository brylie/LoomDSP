//! What stays on top while a face is chosen and its curve is drawn thicker.

use super::*;

/// While a response is drawn thicker, the handle is drawn again over it, so
/// the handle is on top of every curve (module-faces.md, H3).
#[test]
fn the_handle_stays_over_a_thicker_curve() {
    let scene = Scene::new(vec![face_module(vec![handle(1, Some(2))])], Vec::new());
    let mut values = values(&[MIDDLE]);
    values.set(
        1,
        0,
        WidgetValue {
            face: Some(FaceValue {
                curves: vec![crate::face::FaceCurve {
                    name: String::new(),
                    output: 0,
                    points: crate::face::FaceCurve::even(&[0.5; 9]),
                    columns: Vec::new(),
                }],
                handles: vec![MIDDLE],
                ..FaceValue::default()
            }),
            ..WidgetValue::default()
        },
    );
    let selected = BTreeSet::from([1]);
    let canvas = CanvasModel::new(&scene, &selected).values(&values);
    let mut state = CanvasInput::default();
    let overlay = |state: &CanvasInput| canvas.overlay(state, &LinesCache::default()).shapes;
    let value = kudelma_ui::paint::packed(DARK.roles.value);
    assert!(overlay(&state).iter().all(|s| s.fill() != value), "nothing at rest");
    state.focus = FocusState::at(1, 0, true, FocusMode::Browse);
    let shapes = overlay(&state);
    let audio = kudelma_ui::paint::packed(DARK.signal(kudelma_style::SignalRole::Audio));
    let curve = shapes
        .iter()
        .rposition(|s| s.fill() == audio)
        .expect("the thicker curve");
    let handle = shapes.iter().rposition(|s| s.fill() == value).expect("the handle");
    assert!(curve < handle, "the handle over the curve");
}

/// While a waveform is drawn thicker, its white dot is drawn over the line
/// and the handles, as at rest, so the place now never hides
/// (module-faces.md, The Waveform face).
#[test]
fn the_dot_stays_over_a_thicker_curve() {
    let scene = Scene::new(vec![face_module(vec![handle(1, Some(2))])], Vec::new());
    let mut values = values(&[MIDDLE]);
    values.set(
        1,
        0,
        WidgetValue {
            face: Some(FaceValue {
                picture: crate::face::FacePicture::Wave(crate::face::wave::WavePicture::default()),
                curves: vec![crate::face::FaceCurve {
                    name: String::new(),
                    output: 0,
                    points: crate::face::FaceCurve::even(&[0.5; 9]),
                    columns: Vec::new(),
                }],
                handles: vec![MIDDLE],
                ..FaceValue::default()
            }),
            ..WidgetValue::default()
        },
    );
    let mut live = crate::ContourLive::default();
    live.dots[0] = Some([0.25, 0.5]);
    values.set_contour_live(1, 0, live);
    let selected = BTreeSet::from([1]);
    let canvas = CanvasModel::new(&scene, &selected).values(&values);
    let state = CanvasInput {
        focus: FocusState::at(1, 0, true, FocusMode::Browse),
        ..CanvasInput::default()
    };
    let shapes = canvas.overlay(&state, &LinesCache::default()).shapes;
    let last = |colour| {
        let fill = kudelma_ui::paint::packed(colour);
        shapes.iter().rposition(|s| s.fill() == fill)
    };
    let signal = crate::face::wave::WavePicture::default().signal;
    let dot = last(DARK.faces.now).expect("the dot");
    assert!(last(DARK.signal(signal)).expect("the thicker curve") < dot);
    assert!(
        shapes
            .iter()
            .any(|s| s.fill() == kudelma_ui::paint::packed(DARK.roles.value))
    );
}
