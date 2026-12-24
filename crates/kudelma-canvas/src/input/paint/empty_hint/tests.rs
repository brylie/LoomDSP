use crate::CanvasModel;
use crate::input::CanvasInput;
use crate::input::tests::module;
use crate::scene::{ModuleView, Scene};
use kudelma_ui_core::{Point, Rect, Size};
use std::collections::BTreeSet;

/// An empty level paints the hint the app gives, centred, in body text in
/// `chrome.quiet`; with none given, nothing. With a module on the level,
/// the hint sits under it, never over it (visual-system.md, The empty
/// patch).
#[test]
fn an_empty_level_paints_its_hint_until_it_has_a_module() {
    use kudelma_ui::paint::testing::{Painted, Recorder};
    let hint = "Press A, or choose Add module, to add one.";
    let style = &kudelma_style::DARK;
    let bounds = Rect::new(Point::ORIGIN, Size::new(800.0, 600.0));
    let painted = |given: Option<&str>| {
        let scene = Scene::new(Vec::new(), Vec::new());
        let selection = BTreeSet::new();
        let model = CanvasModel::new(&scene, &selection).style(style).empty_hint(given);
        let mut recorder = Recorder::default();
        CanvasInput::default().paint(&model, bounds, &mut recorder);
        recorder
            .painted
            .into_iter()
            .filter_map(|piece| match piece {
                Painted::Text { text, run } if text == hint => Some(run),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    let runs = painted(Some(hint));
    assert_eq!(runs.len(), 1, "the hint once");
    assert_eq!(runs[0].colour, style.chrome.quiet);
    assert_eq!(runs[0].style.size, style.type_scale.body);
    assert_eq!(runs[0].anchor, bounds.center());
    assert!(painted(None).is_empty(), "no hint once the app gives none");
    let scene = Scene::new(vec![module(1, 0.0)], Vec::new());
    let selection = BTreeSet::new();
    let model = CanvasModel::new(&scene, &selection).style(style).empty_hint(Some(hint));
    let mut recorder = Recorder::default();
    let state = CanvasInput::default();
    state.paint(&model, bounds, &mut recorder);
    let run = recorder
        .painted
        .iter()
        .find_map(|piece| match piece {
            Painted::Text { text, run } if text == hint => Some(*run),
            _ => None,
        })
        .expect("the hint");
    let tile = scene.bounds().expect("a tile");
    let foot = state.camera.to_screen(Point::new(0.0, tile.y + tile.height)).y;
    assert!(run.anchor.y > foot, "under the tile: {} against {foot}", run.anchor.y);
}

/// The hint never covers a module: with no room for its line under the
/// modules it sits above them, and with no room there either it is not
/// drawn (visual-system.md, The empty patch).
#[test]
fn the_hint_goes_above_the_modules_or_nowhere_when_there_is_no_room_under_them() {
    use kudelma_ui::paint::testing::{Painted, Recorder};
    let hint = "Press A, or choose Add module, to add one.";
    let style = &kudelma_style::DARK;
    let line = style.type_scale.body * style.type_scale.line_height;
    let section = style.chrome.space.section;
    // A tile 200 units down the canvas, so there is room above it.
    let lower = ModuleView {
        position: Point::new(0.0, 200.0),
        ..module(1, 0.0)
    };
    let scene = Scene::new(vec![lower], Vec::new());
    let selection = BTreeSet::new();
    let model = CanvasModel::new(&scene, &selection).style(style).empty_hint(Some(hint));
    let state = CanvasInput::default();
    let tile = scene.bounds().expect("a tile");
    let top = state.camera.to_screen(Point::new(0.0, tile.y)).y;
    let foot = state.camera.to_screen(Point::new(0.0, tile.y + tile.height)).y;
    let painted = |height: f32| {
        let mut recorder = Recorder::default();
        state.paint(
            &model,
            Rect::new(Point::ORIGIN, Size::new(800.0, height)),
            &mut recorder,
        );
        recorder.painted.into_iter().find_map(|piece| match piece {
            Painted::Text { text, run } if text == hint => Some(run),
            _ => None,
        })
    };
    // The tile's foot is near the canvas's: the line goes above the tile,
    // where there is room for it.
    assert!(top >= section + line, "room above the tile: {top}");
    let run = painted(foot + section).expect("the hint above the tile");
    assert!(
        run.anchor.y + line <= top - section + 0.01,
        "above the tile: {} + {line} against {top}",
        run.anchor.y
    );
    // A tile at the canvas's top edge, its foot near the canvas's foot:
    // no room anywhere, so no line, rather than one over the tile.
    let scene = Scene::new(vec![module(1, 0.0)], Vec::new());
    let model = CanvasModel::new(&scene, &selection).style(style).empty_hint(Some(hint));
    let tile = scene.bounds().expect("a tile");
    let foot = state.camera.to_screen(Point::new(0.0, tile.y + tile.height)).y;
    let mut recorder = Recorder::default();
    let bounds = Rect::new(Point::ORIGIN, Size::new(800.0, foot + 1.0));
    state.paint(&model, bounds, &mut recorder);
    let over = recorder
        .painted
        .iter()
        .any(|piece| matches!(piece, Painted::Text { text, .. } if text == hint));
    assert!(!over, "no room under or above: no line");
}

/// By modules near a canvas edge, the hint is one line moved in from the
/// edge, so all of it shows: it is never cut by the canvas
/// (visual-system.md, The empty patch).
#[test]
fn the_hint_by_modules_near_an_edge_stays_whole_inside_the_canvas() {
    use kudelma_ui::paint::TextMeasure;
    use kudelma_ui::paint::testing::{Painted, Recorder};
    let hint = "Press A, or choose Add module, to add one.";
    let style = &kudelma_style::DARK;
    let state = CanvasInput::default();
    let selection = BTreeSet::new();
    let canvas = Rect::new(Point::ORIGIN, Size::new(800.0, 600.0));
    let tile_width = module(1, 0.0).bounds().width;
    for x in [0.0, 800.0 - tile_width] {
        let scene = Scene::new(vec![module(1, x)], Vec::new());
        let model = CanvasModel::new(&scene, &selection).style(style).empty_hint(Some(hint));
        let mut recorder = Recorder::default();
        state.paint(&model, canvas, &mut recorder);
        let run = recorder
            .painted
            .iter()
            .find_map(|piece| match piece {
                Painted::Text { text, run } if text == hint => Some(*run),
                _ => None,
            })
            .expect("the hint");
        assert!(!run.wrap, "one line by the modules");
        let width = Recorder::default().measure(hint, run.style, None).width;
        let (left, right) = (run.anchor.x - width / 2.0, run.anchor.x + width / 2.0);
        assert!(
            left >= -0.01 && right <= 800.01,
            "a tile at {x}: the line runs {left} to {right} in 800"
        );
    }
}
