//! What a patch file calls something, in the hover text of the canvas and
//! of the inspector (panels.md, Labels and hover text).

use crate::Message;
use crate::inspector::Inspector;
use crate::ui_test::{A11yNode, Ui};
use kudelma_modules::filter::hilbert::HILBERT;
use kudelma_ui::paint::testing::Painted;
use kudelma_ui_core::Point;

/// A window with the module of the longest ID, selected and in view, and
/// the pointer resting on its header long enough for the hover text.
fn on_the_header() -> (Ui, u32) {
    let mut ui = Ui::open("sine.ron");
    let id = ui.app_mut().session.controller.add_module(&HILBERT).unwrap().0;
    ui.app_mut().commit();
    ui.send(Message::Canvas(kudelma_canvas::CanvasEvent::Select(vec![id])));
    let _ = ui.redraw();
    ui.centre_on(id);
    let tile = ui.app().session.scene.module(id).unwrap().bounds();
    let header = Point::new(tile.center_x(), tile.y + kudelma_canvas::HEADER / 2.0);
    let at = ui.canvas().to_window(header);
    ui.move_to(at);
    let _ = ui.wake_after(kudelma_canvas::HOVER_DELAY + std::time::Duration::from_millis(10));
    let _ = ui.redraw();
    (ui, id)
}

/// A header's hover text ends with what a patch file calls the module. A
/// long ID wraps inside the text's width and does not widen it.
#[test]
fn a_header_says_what_a_patch_file_calls_it() {
    let (mut ui, _) = on_the_header();
    let line = format!("In the patch file: {}", HILBERT.id);
    let painted = ui.view_text(crate::canvas::View::Canvas, &[]).expect("the canvas");
    let run = painted
        .iter()
        .find_map(|piece| match piece {
            Painted::Text { text, run } if *text == line => Some(run),
            _ => None,
        })
        .expect("the line");
    let style = &kudelma_style::DARK;
    assert!(run.wrap, "a long ID wraps");
    assert!(run.bounds.width <= style.canvas.hover.max_width, "{}", run.bounds.width);
    assert_eq!(run.colour, style.surfaces.text_dim, "dimmed");
}

/// A row's label in the inspector has the same words for a parameter whose
/// saved name is not its label, and no such line for the others.
#[test]
fn an_inspector_row_says_what_a_patch_file_calls_it() {
    for saved in [true, false] {
        let mut ui = Ui::open("sine.ron");
        let delay = &kudelma_modules::fx::delay::DELAY;
        let id = ui.app_mut().session.controller.add_module(delay).unwrap().0;
        ui.app_mut().commit();
        ui.send(Message::Canvas(kudelma_canvas::CanvasEvent::Select(vec![id])));
        let _ = ui.redraw();
        let Inspector::Module(rows) = ui.app().inspector_model() else {
            panic!("a module's rows");
        };
        let row = rows.params.iter().find(|row| row.name.is_some() == saved).unwrap();
        let label = crate::inspector::ids::part(&row.ui, crate::inspector::ids::LABEL);
        let at = ui.field(&label);
        ui.move_to(at);
        ui.lay_out_panels();
        let (shown, rect) = ui.runtime().hover_text().expect("hover text");
        assert_eq!(shown, &label);
        let said: String = (ui.shown_texts(kudelma_ui::Layer::Overlays).into_iter())
            .filter(|(_, at)| rect.contains(at.center()))
            .map(|(text, _)| text + "\n")
            .collect();
        match &row.name {
            Some(name) => assert!(said.contains(&format!("In the patch file: {name}")), "{said}"),
            None => assert!(!said.contains("In the patch file"), "{said}"),
        }
    }
}

/// A screen reader does not hear the line: it is for a player who edits a
/// patch file, and would be read out on every header and control.
#[test]
fn the_saved_name_is_not_spoken() {
    /// The words of `node` and of all in it that have the line.
    fn said(node: &A11yNode<'_>, found: &mut Vec<String>) {
        let words = [node.name(), node.description()];
        found.extend(
            words
                .into_iter()
                .flatten()
                .filter(|w| w.contains("In the patch file"))
                .map(String::from),
        );
        node.children().iter().for_each(|child| said(child, found));
    }
    let (mut ui, _) = on_the_header();
    let tree = ui.a11y_tree();
    let mut found = Vec::new();
    said(&tree.root(), &mut found);
    assert!(found.is_empty(), "{found:?}");
}
