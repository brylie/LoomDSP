//! The icons of an Oscillator's shapes in the inspector (ADR-0110).

use crate::Message;
use crate::ui_test::Ui;
use kudelma_canvas::CanvasEvent;
use kudelma_core::{param, param_index};
use kudelma_modules::osc;
use kudelma_style::{Icon, choice_icon};
use kudelma_ui::Layer;
use kudelma_ui::paint::testing::Painted;

/// The inspector with an Oscillator on Saw selected.
fn saw() -> Ui {
    let mut ui = Ui::open("fm-feedback.ron");
    let controller = &mut ui.app_mut().session.controller;
    let id = controller.add_module(&osc::OSCILLATOR).unwrap();
    controller.set(id, param!(osc::OSCILLATOR, "shape"), 2.0).unwrap();
    ui.app_mut().commit();
    ui.send(Message::Canvas(CanvasEvent::Select(vec![id.0])));
    ui.lay_out_panels();
    ui.redraw();
    ui
}

/// The shapes, in the list's order, with each one's drawing.
fn shapes() -> Vec<Icon> {
    let shape = &osc::OSCILLATOR.params[param_index!(osc::OSCILLATOR, "shape")];
    let icon = |choice: &&str| choice_icon(osc::OSCILLATOR.id, choice).expect("its drawing");
    shape.options.choices.iter().map(icon).collect()
}

/// The shapes' drawings that `layer` shows, from the top: which one, and how
/// wide it is.
fn drawn(ui: &mut Ui, layer: Layer) -> Vec<(usize, f32)> {
    let mut drawn: Vec<_> = ui
        .painted(layer)
        .into_iter()
        .filter_map(|piece| match piece {
            Painted::Icon(run) => {
                let shape = shapes()
                    .iter()
                    .position(|&(stroke, fill)| (stroke, fill) == (run.icon.stroke, run.icon.fill))?;
                Some((run.rect.y, shape, run.rect.width))
            }
            _ => None,
        })
        .collect();
    drawn.sort_by(|a, b| a.0.total_cmp(&b.0));
    drawn.into_iter().map(|(_, shape, width)| (shape, width)).collect()
}

/// The inspector's title has the icon of the set shape, as the tile's header
/// has, and the Shape row has it before its word.
#[test]
fn the_title_shows_the_set_shape() {
    let mut ui = saw();
    let both = [(2, crate::style::ICON_HEADER), (2, crate::style::ICON_ROW)];
    assert_eq!(drawn(&mut ui, Layer::Panels), both);
}

/// The open list in the inspector has each shape's icon, in the shapes'
/// order.
#[test]
fn the_open_list_shows_each_shapes_icon() {
    let mut ui = saw();
    let (_, word) = ui
        .painted_texts(Layer::Panels)
        .into_iter()
        .rfind(|(text, _)| text == "Saw")
        .expect("the list's word, under the row's value");
    ui.move_to(word.center());
    ui.press();
    ui.release();
    ui.redraw();
    let each: Vec<_> = (0..shapes().len()).map(|at| (at, crate::style::ICON_ROW)).collect();
    assert_eq!(drawn(&mut ui, Layer::Overlays), each);
}
