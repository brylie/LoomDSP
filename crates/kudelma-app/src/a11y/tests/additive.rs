//! What a player sees on the Additive oscillator as its bars move, through
//! the whole app (sound-sources.md, Additive oscillator, rules 15 and 16).

use crate::ui_test::Ui;
use kudelma_canvas::{GridAttribute, GridEdit, GridPlace, WidgetViewKind};
use kudelma_ui_core::Point;

/// A window with an Additive at 100% zoom, with these parameters.
fn additive(params: &str) -> Ui {
    let text = format!(
        r#"Patch(version: 1, modules: [PatchModule(id: 1, kind: "{}", params: {{{params}}})])"#,
        kudelma_modules::osc::ADDITIVE.kind()
    );
    window(&text)
}

/// A window with the patch `text`, on its module 1 at 100% zoom.
fn window(text: &str) -> Ui {
    let mut ui = Ui::with_app(crate::tests::app_with_text(text));
    ui.resize(1440.0, 900.0);
    ui.centre_on(1);
    ui.zoom_canvas(1.0);
    let _ = ui.redraw();
    ui
}

/// The index of the wave on the panel; the bars are the next widget.
fn wave(ui: &Ui) -> usize {
    let tile = ui.app().session.scene.module(1).expect("the tile");
    let widgets = &tile.panel.widgets;
    widgets.iter().position(|w| w.face().is_some()).expect("the wave")
}

/// The wave the tile draws now, and its spoken line.
fn drawn(ui: &Ui) -> (Vec<[f32; 2]>, String) {
    let value = ui.app().session.values.get(1, wave(ui)).expect("a value");
    let face = value.face.as_ref().expect("a face");
    (face.curves[0].points.clone(), face.line.clone())
}

/// The point in the window over bar `step` at `height`, from 0 to 1.
fn over(ui: &mut Ui, step: usize, height: f32) -> Point {
    let index = wave(ui) + 1;
    let own = {
        let tile = ui.app().session.scene.module(1).expect("the tile");
        let WidgetViewKind::Grid(view) = &tile.panel.widgets[index].kind else {
            panic!("the bars");
        };
        let corner = tile.widget_bounds(index).expect("shown").position();
        view.cell_rect(GridPlace::new(corner, 0), 0, step)
    };
    let place = ui.canvas().rect_to_window(own);
    let pad = kudelma_style::DARK.faces.levels.pad;
    let room = place.height - 2.0 * pad;
    Point::new(place.center_x(), place.y + pad + room * (1.0 - height))
}

/// The wave moves with the bars while the pointer still draws, and goes back
/// with them on Escape.
#[test]
fn the_wave_moves_during_a_stroke() {
    let mut ui = additive("");
    let before = drawn(&ui).0;
    let (from, to) = (over(&mut ui, 0, 0.0), over(&mut ui, 6, 0.0));
    let _ = ui.move_to(from);
    let _ = ui.press();
    let _ = ui.move_to(to);
    let _ = ui.redraw();
    assert_ne!(drawn(&ui).0, before, "the pointer is still down");
    let _ = ui.tap(kudelma_ui_core::Key::Escape, kudelma_ui_core::Modifiers::default());
    let _ = ui.release();
    let _ = ui.redraw();
    assert_eq!(drawn(&ui).0, before, "taken back");
}

/// While Slope is modulated, the dashed wave follows a stroke too: the
/// refresh on every frame draws it from the bars the pointer draws now, not
/// from the ones the engine still has.
#[test]
fn the_dashed_wave_follows_a_stroke() {
    let text = format!(
        r#"Patch(version: 1, modules: [
            PatchModule(id: 1, kind: "{}"),
            PatchModule(id: 2, kind: "core.math.constant@1", params: {{"value": 1.0}}),
        ], modulation: [PatchModulation(source: (2, "out"), target: (1, "slope"), depth: 0.25)])"#,
        kudelma_modules::osc::ADDITIVE.kind()
    );
    let mut ui = window(&text);
    let dashed = |ui: &Ui| {
        let value = ui.app().session.values.get(1, wave(ui)).expect("a value");
        match &value.face.as_ref().expect("a face").picture {
            kudelma_canvas::FacePicture::Wave(picture) => picture.live.clone(),
            _ => panic!("a wave"),
        }
    };
    let refresh = |ui: &mut Ui| ui.app_mut().update_every_live_dot(std::time::Instant::now());
    // The engine gives the modulated Slope once it has run.
    for _ in 0..4 {
        ui.run_engine_block();
    }
    refresh(&mut ui);
    let before = dashed(&ui);
    assert!(!before.is_empty(), "Slope is modulated");
    let from = over(&mut ui, 0, 0.0);
    let _ = ui.move_to(from);
    let _ = ui.press();
    // A move, before the frame after which its bars are sent.
    let bars = wave(&ui) + 1;
    let edit = GridEdit::Draw {
        lane: 0,
        from: (0, 0.0),
        to: (6, 0.0),
    };
    ui.app_mut().grid_edit(1, bars, &edit, true, GridAttribute::default());
    assert!(ui.app().session.grid.newest_any().is_some(), "not sent yet");
    let stroke = dashed(&ui);
    assert_ne!(stroke, before, "the stroke shows at once");
    refresh(&mut ui);
    assert_eq!(dashed(&ui), stroke, "a frame keeps it");
}

/// A flat drawing is louder than the wave's axis, so the wave is drawn
/// smaller, whole, and the spoken line says so. The default drawing fits,
/// and says nothing.
#[test]
fn a_loud_drawing_is_drawn_to_fit() {
    let mut ui = additive("");
    let (points, line) = drawn(&ui);
    assert!(points.iter().all(|[_, y]| (0.0..=1.0).contains(y)));
    assert!(!line.contains("to fit"), "{line}");
    let (from, to) = (over(&mut ui, 0, 1.0), over(&mut ui, 63, 1.0));
    let _ = ui.drag(from, to, 1);
    let _ = ui.redraw();
    let (points, line) = drawn(&ui);
    assert!(points.iter().all(|[_, y]| (0.0..=1.0).contains(y)));
    assert!(line.contains("Drawn smaller to fit."), "{line}");
}

/// "Partials in line" is said while Drift is up, as it is on a new Additive,
/// and not with Drift at 0.
#[test]
fn the_words_show_while_drift_is_up() {
    let (_, line) = drawn(&additive(""));
    assert!(line.contains("Partials in line"), "{line}");
    let (_, line) = drawn(&additive(r#""drift": 0.0"#));
    assert!(!line.contains("Partials in line"), "{line}");
}
