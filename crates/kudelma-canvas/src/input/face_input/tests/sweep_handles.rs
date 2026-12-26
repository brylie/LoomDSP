//! A sweep's copies and the face's handles (module-faces.md, A sweep on the
//! taps face).

use super::*;

/// A sweep's copies pass over the Depth handle, so the overlay draws the
/// handles again after them. A face with no sweep has no such marks
/// (module-faces.md, A sweep on the taps face).
#[test]
fn the_handles_are_drawn_over_a_sweeps_copies() {
    let mut module = face_module(vec![handle(1, None), handle(2, None)]);
    let WidgetViewKind::Face(face) = &mut module.panel.widgets[0].kind else {
        unreachable!("widget 0 is the face")
    };
    face.archetype = crate::face::Archetype::Taps { signed: false, band: 0 };
    let layout = crate::face::FaceLayout::new(module.widget_bounds(0).unwrap(), {
        let WidgetViewKind::Face(face) = &module.panel.widgets[0].kind else {
            unreachable!("widget 0 is the face")
        };
        face
    });
    let scene = Scene::new(vec![module], Vec::new());
    let selected = BTreeSet::new();
    let drawn = |sweep: Option<crate::EchoSweep>| {
        let mut values = values(&[MIDDLE, HandlePlace { x: 0.7, ..MIDDLE }]);
        let mut face = values.get(1, 0).cloned().unwrap();
        if let Some(value) = face.face.as_mut() {
            value.picture = crate::face::FacePicture::Taps(crate::EchoPicture {
                sweep,
                ..crate::EchoPicture::default()
            });
        }
        let marks = crate::face::handle_discs(&layout, face.face.as_ref().unwrap(), &kudelma_style::DARK);
        values.set(1, 0, face);
        let mut live = crate::TapsLive::default();
        live.copies[0] = 0.7;
        values.set_taps_live(1, 0, live);
        let canvas = CanvasModel::new(&scene, &selected).values(&values);
        let overlay = canvas.overlay(&CanvasInput::default(), &LinesCache::default());
        (overlay.shapes, marks)
    };
    let (shapes, marks) = drawn(Some(crate::EchoSweep {
        band: [0.3, 0.7],
        level: 1.0,
    }));
    assert!(!marks.is_empty());
    let copy = 2;
    assert_eq!(
        shapes.len(),
        copy + marks.len(),
        "the copy's line and dot, then the handles"
    );
    let look = |shapes: &[Shape]| -> Vec<_> { shapes.iter().map(|s| (s.rect(), s.fill())).collect() };
    assert_eq!(look(&shapes[copy..]), look(&marks), "the handles come last");
    assert!(drawn(None).0.is_empty(), "no sweep, no copies, and no second handles");
}
