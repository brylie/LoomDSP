//! Tests for the playing step's readings: counted from 1, 0 for none.

use super::*;
use kudelma_modules::test_modules;

/// 0 says nothing plays, 1 is the first step, and a reading that is no
/// whole step rounds.
#[test]
fn a_playing_display_counts_from_one() {
    assert_eq!(step_of(0.0), None);
    assert_eq!(step_of(1.0), Some(0));
    assert_eq!(step_of(16.0), Some(15));
    assert_eq!(step_of(2.9), Some(2));
    assert_eq!(step_of(f32::NAN), None);
    assert_eq!(step_of(-1.0), None);
}

/// A window's app with one `test.sequence` on screen, its ID, and the
/// widget index of its pattern grid.
fn sequence() -> (crate::App, u32, usize) {
    let mut app = crate::tests::app();
    let id = app.session.controller.add_module(&test_modules::SEQUENCE).unwrap().0;
    app.commit();
    app.set_visible_displays(crate::canvas::View::Canvas, vec![id]);
    let widgets = test_modules::SEQUENCE.panel.widgets;
    let grid = widgets.iter().position(|w| w.data_slot() == Some("pattern")).unwrap();
    (app, id, grid)
}

/// The light thread watches the grid's one playing lane, by its index, as
/// a playing step; before the engine runs nothing plays, and once it runs
/// the lane marks its step and the other lanes none.
#[test]
fn the_grid_marks_the_step_its_display_plays() {
    let (mut app, id, grid) = sequence();
    let on = app.watched_lights().expect("lights on screen");
    let entry = on
        .lights
        .iter()
        .find(|entry| entry.light == (id, grid, 0))
        .expect("the first lane's playing step is watched");
    assert!(entry.playing);
    assert!(
        !on.lights.iter().any(|entry| entry.light == (id, grid, 1)),
        "a lane with no playing display reads none"
    );
    app.apply(crate::Message::Lights(on.read()));
    let none = GridPlaying {
        steps: vec![None; 4],
        column: false,
    };
    assert_eq!(
        app.session.values.grid_playing(id, grid),
        Some(&none),
        "0: nothing plays yet"
    );
    app.process(512);
    let on = app.watched_lights().unwrap();
    app.apply(crate::Message::Lights(on.read()));
    let first = GridPlaying {
        steps: vec![Some(0), None, None, None],
        column: false,
    };
    assert_eq!(
        app.session.values.grid_playing(id, grid),
        Some(&first),
        "1: the first step"
    );
    let scale = test_modules::SEQUENCE
        .panel
        .widgets
        .iter()
        .position(|w| w.data_slot() == Some("scale"))
        .unwrap();
    assert_eq!(
        app.session.values.grid_playing(id, scale),
        None,
        "a grid with no playing display"
    );
}

/// While motion is reduced, a playing step moves at most once a quarter
/// second; with full motion, at every read.
#[test]
fn reduced_motion_steps_the_playing_step() {
    use crate::lights::{INTERVAL, Tracker};
    let (app, id, grid) = sequence();
    let entry = *app
        .watched_lights()
        .unwrap()
        .lights
        .iter()
        .find(|entry| entry.light == (id, grid, 0))
        .unwrap();
    let reduced = crate::lights::Entry { reduced: true, ..entry };
    let start = std::time::Instant::now();
    for (list, moves) in [(entry, 10), (reduced, 2)] {
        let mut tracker = Tracker::default();
        let mut sent = 0;
        // Ten steps, one every read, over 297 ms: one boundary past the
        // first quarter second.
        for read in 0..10u32 {
            if let Some(change) = tracker.read(&[list], &[(read + 1) as f32], start + INTERVAL * read) {
                tracker.sent(&change);
                sent += 1;
            }
        }
        assert_eq!(sent, moves, "reduced: {}", list.reduced);
    }
}

/// A grid drawn on a slot's tile marks its part's playing step: the light
/// is watched under its owner, the part, and the marks go under the tile
/// that draws them, the slot's.
#[test]
fn a_slot_s_grid_marks_its_part_s_playing_step() {
    let mut app = crate::tests::app_with_text(
        r#"Patch(version: 1, modules: [
        (id: 2, kind: "test.sequence@1"),
        (id: 9, kind: "core.struct.slot@1", slot: Some(Slot(role: "core.role.source@1", part: Some(2)))),
    ])"#,
    );
    app.set_visible_displays(crate::canvas::View::Canvas, vec![9]);
    let widgets = test_modules::SEQUENCE.panel.widgets;
    let grid = widgets.iter().position(|w| w.data_slot() == Some("pattern")).unwrap();
    let on = app.watched_lights().expect("lights on screen");
    assert!(
        on.lights
            .iter()
            .any(|entry| entry.light == (2, grid, 0) && entry.playing),
        "the slot's tile is on screen, and its part's playing step is watched"
    );
    app.process(512);
    let on = app.watched_lights().unwrap();
    app.apply(crate::Message::Lights(on.read()));
    assert_eq!(
        app.session.values.grid_playing(9, grid).map(|p| p.steps[0]),
        Some(Some(0)),
        "marked under the slot's tile"
    );
}

/// An attribute picker reads no display, though its slot's name is also
/// one of the module's displays: the light thread watches nothing at its
/// index.
#[test]
fn a_picker_watches_no_light() {
    let (app, id, _) = sequence();
    let picker = test_modules::SEQUENCE
        .panel
        .widgets
        .iter()
        .position(|w| w.shows_grid().is_some())
        .unwrap();
    let on = app.watched_lights().expect("lights on screen");
    assert!(
        !on.lights
            .iter()
            .any(|entry| entry.light.0 == id && entry.light.1 == picker),
        "nothing at the picker's index"
    );
}

/// The light thread watches a curve's live position as a plain reading,
/// not a playing step, and the overlay gets it from 0 to 1; a curve with
/// no position display gets none (panel-widgets.md, Curve, Live position).
#[test]
fn a_curve_shows_where_its_module_reads_it() {
    let (mut app, id, _) = sequence();
    let widgets = test_modules::SEQUENCE.panel.widgets;
    let slot = |name| widgets.iter().position(|w| w.data_slot() == Some(name)).unwrap();
    let (curve, shape) = (slot("curve"), slot("shape"));
    let on = app.watched_lights().expect("lights on screen");
    let entry = on
        .lights
        .iter()
        .find(|entry| entry.light == (id, curve, 0))
        .expect("the curve's position is watched");
    assert!(!entry.playing, "a position is no step");
    assert!(!on.lights.iter().any(|entry| entry.light == (id, shape, 0)));
    app.process(512);
    let on = app.watched_lights().unwrap();
    app.apply(crate::Message::Lights(on.read()));
    let position = |app: &crate::App, widget| {
        app.session
            .values
            .curve_positions()
            .find(|&(key, _)| key == (id, widget))
            .map(|(_, x)| x)
    };
    assert_eq!(position(&app, curve), Some(0.0), "read at the start");
    assert_eq!(position(&app, shape), None);
}

/// While motion is reduced, a curve's live position moves at most once a
/// quarter second, as a playing step does; with full motion, at every read
/// that moves it by a step that shows.
#[test]
fn reduced_motion_steps_a_curve_s_position() {
    use crate::lights::{INTERVAL, Tracker};
    let (app, id, _) = sequence();
    let curve = test_modules::SEQUENCE
        .panel
        .widgets
        .iter()
        .position(|w| w.data_slot() == Some("curve"))
        .unwrap();
    let entry = *app
        .watched_lights()
        .unwrap()
        .lights
        .iter()
        .find(|entry| entry.light == (id, curve, 0))
        .unwrap();
    let reduced = crate::lights::Entry { reduced: true, ..entry };
    let start = std::time::Instant::now();
    for (list, moves) in [(entry, 10), (reduced, 2)] {
        let mut tracker = Tracker::default();
        let mut sent = 0;
        // Ten places across the curve, one every read, over 297 ms.
        for read in 0..10u32 {
            if let Some(change) = tracker.read(&[list], &[read as f32 / 10.0], start + INTERVAL * read) {
                tracker.sent(&change);
                sent += 1;
            }
        }
        assert_eq!(sent, moves, "reduced: {}", list.reduced);
    }
}
