//! Tests for the age a snapshot shows and says under reduced motion: the
//! displays, the measured faces, and the time traces (module-faces.md,
//! Reduced motion, The age label says why).

use super::*;

/// With reduced motion on, the scope, the level history, the XY Scope, the
/// Spectrum widget, and Spectrum's face each show "1 s ago"; a display's
/// description holds the age and why after its values, and a face's before
/// its closing sentence; Off takes them away at once (module-faces.md,
/// Reduced motion, The age label says why).
#[test]
fn with_reduced_motion_each_snapshot_says_its_age_and_why() {
    use crate::preferences::ReducedMotion;
    use kudelma_canvas::{CanvasEvent, Trace};
    let mut ui = Ui::open("subtractive.ron");
    let mut add =
        |kind: &'static kudelma_core::ModuleDescriptor| ui.app_mut().session.controller.add_module(kind).unwrap();
    let scope = add(&display::SCOPE);
    let meter = add(&display::METER);
    let xy = add(&display::XY);
    let spectrum = add(&display::SPECTRUM);
    // The level history shows in the meter's second view.
    ui.app_mut()
        .session
        .controller
        .set(meter, param!(display::METER, "history"), 1.0)
        .unwrap();
    ui.app_mut().commit();
    let shown = vec![scope.0, meter.0, xy.0, spectrum.0];
    ui.send(crate::Message::Canvas(CanvasEvent::VisibleDisplays(shown.clone())));
    let ages = |ui: &Ui| -> Vec<(u32, String)> {
        ui.app()
            .ui_snapshot()
            .tiles
            .iter()
            .filter(|tile| shown.contains(&tile.id))
            .flat_map(|tile| {
                tile.widgets
                    .iter()
                    .filter_map(|w| w.age.clone().map(|age| (tile.id, age)))
            })
            .collect()
    };
    assert!(ages(&ui).is_empty(), "full motion: no label");
    let choose = |ui: &mut Ui, choice| {
        ui.send(crate::Message::Preferences(crate::settings::Message::ReducedMotion(
            choice,
        )));
    };
    choose(&mut ui, ReducedMotion::On);
    let labelled: std::collections::BTreeSet<u32> = ages(&ui).into_iter().map(|(id, _)| id).collect();
    assert_eq!(
        labelled,
        shown.iter().copied().collect(),
        "each of the four, and the face"
    );
    assert!(ages(&ui).iter().all(|(_, age)| age == Trace::SNAPSHOT_AGE));

    let face = ui.app().session.values.face_text(spectrum.0, 0).unwrap().to_string();
    let why = format!("{}. {}", Trace::SNAPSHOT_AGE, Trace::REDUCED_MOTION);
    assert!(face.ends_with(&format!("{why} {PRESS_S}")), "{face}");
    let tree = ui.a11y_tree();
    for display in [scope, meter, xy] {
        let mut nodes = Vec::new();
        all(tree.node_by_id(&tile_id(display.0)), &mut nodes);
        assert!(
            nodes
                .iter()
                .any(|node| node.description().is_some_and(|words| words.ends_with(&why))),
            "module {} says its age and why after its values",
            display.0
        );
    }
    let face_words = tree
        .node_by_id(&tile_id(spectrum.0).with("face"))
        .description()
        .unwrap_or_default();
    assert!(face_words.ends_with(&format!("{why} {PRESS_S}")), "{face_words}");

    choose(&mut ui, ReducedMotion::Off);
    assert!(ages(&ui).is_empty(), "Off applies at once");
    let face = ui.app().session.values.face_text(spectrum.0, 0).unwrap().to_string();
    assert!(!face.contains(Trace::REDUCED_MOTION), "{face}");
}

/// With reduced motion on, a time trace shows "1 s ago" in its age row, and
/// its description names what its plot shows, then the age and why, before
/// its closing sentence; Off takes the age away at once (module-faces.md,
/// The time trace, Reduced motion).
#[test]
fn with_reduced_motion_a_time_trace_says_its_age_and_why() {
    use crate::preferences::ReducedMotion;
    use kudelma_canvas::{CanvasEvent, Trace};
    let mut ui = Ui::open("subtractive.ron");
    let slew = ui
        .app_mut()
        .session
        .controller
        .add_module(&kudelma_modules::level::SLEW)
        .unwrap();
    ui.app_mut().commit();
    ui.send(crate::Message::Canvas(CanvasEvent::VisibleDisplays(vec![slew.0])));
    let age = |ui: &Ui| -> Option<String> {
        ui.app()
            .ui_snapshot()
            .tiles
            .iter()
            .filter(|tile| tile.id == slew.0)
            .flat_map(|tile| tile.widgets.iter().filter_map(|w| w.age.clone()))
            .next()
    };
    assert_eq!(age(&ui), None, "full motion: no label");
    let choose = |ui: &mut Ui, choice| {
        ui.send(crate::Message::Preferences(crate::settings::Message::ReducedMotion(
            choice,
        )));
    };
    choose(&mut ui, ReducedMotion::On);
    assert_eq!(age(&ui).as_deref(), Some(Trace::SNAPSHOT_AGE));
    let face = ui.app().session.values.face_text(slew.0, 0).unwrap().to_string();
    let why = format!("{}. {}", Trace::SNAPSHOT_AGE, Trace::REDUCED_MOTION);
    assert!(face.contains("In and Out over the last 2 seconds."), "{face}");
    assert!(face.ends_with(&format!("{why} {PRESS_S}")), "{face}");
    choose(&mut ui, ReducedMotion::Off);
    assert_eq!(age(&ui), None, "Off applies at once");
}
