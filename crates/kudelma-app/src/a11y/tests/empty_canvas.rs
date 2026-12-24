//! What a new patch's canvas says and shows before the player adds a
//! module: the hint in the canvas's description, and its line clear of
//! every tile (visual-system.md, The empty patch).

use super::{node, tree};
use crate::Message;
use crate::a11y::tree::canvas_id;

/// A new patch's canvas, which holds only its Transport, says what to
/// do first, in its node's description, as it shows it centred on the
/// canvas. The words go with the first module the player adds
/// (visual-system.md, The empty patch).
#[test]
fn an_empty_canvas_says_how_to_add_a_module() {
    let mut ui = crate::ui_test::Ui::with_app(crate::tests::app());
    let update = tree(&mut ui);
    let canvas = ui.node_of(&canvas_id());
    assert_eq!(
        node(&update, canvas).description(),
        Some(crate::canvas::access::EMPTY_HINT)
    );
    ui.app_mut()
        .session
        .controller
        .add_module(&kudelma_modules::filter::SVF)
        .unwrap();
    ui.app_mut().commit();
    let update = tree(&mut ui);
    let canvas = ui.node_of(&canvas_id());
    assert_eq!(
        node(&update, canvas).description(),
        None,
        "the hint goes with the first module"
    );
}

/// After File > New, the hint shows and covers none of the new patch's
/// given modules, its Transport among them: its line is clear of every
/// tile (visual-system.md, The empty patch).
#[test]
fn the_hint_of_a_new_patch_covers_none_of_its_modules() {
    let mut ui = crate::ui_test::Ui::with_app(crate::tests::app());
    ui.send(Message::File(crate::FileAction::New));
    ui.redraw();
    assert!(ui.app().level_is_new(), "a new patch");
    // The canvas paints on the GPU, so its picture is recorded here from
    // its own model, as the window would paint it.
    use kudelma_ui::paint::testing::{Painted, Recorder};
    use kudelma_ui::paint::{TextMeasure, Vertical};
    let canvas = ui.canvas();
    let mut recorder = Recorder::default();
    {
        let (input, _) = ui.canvas_parts();
        input.paint(&ui.app().canvas_model(), canvas.bounds, &mut recorder);
    }
    let run = recorder
        .painted
        .iter()
        .find_map(|piece| match piece {
            Painted::Text { text, run } if text == crate::canvas::access::EMPTY_HINT => Some(*run),
            _ => None,
        })
        .expect("the hint shows");
    let size = Recorder::default().measure(
        crate::canvas::access::EMPTY_HINT,
        run.style,
        run.wrap.then_some(run.bounds.width),
    );
    let top = match run.vertical {
        Vertical::Top => run.anchor.y,
        _ => run.anchor.y - size.height / 2.0,
    };
    let hint = kudelma_ui_core::Rect::new(kudelma_ui_core::Point::new(run.anchor.x - size.width / 2.0, top), size);
    let modules = ui.app().session.scene.modules().to_vec();
    assert!(!modules.is_empty(), "a new patch holds its Transport");
    for module in modules {
        let tile = module.bounds();
        let corner = canvas.to_window(kudelma_ui_core::Point::new(tile.x, tile.y));
        let far = canvas.to_window(kudelma_ui_core::Point::new(tile.x + tile.width, tile.y + tile.height));
        let on_screen =
            kudelma_ui_core::Rect::new(corner, kudelma_ui_core::Size::new(far.x - corner.x, far.y - corner.y));
        assert!(
            !hint.intersects(on_screen),
            "the hint {hint:?} covers module {} at {on_screen:?}",
            module.id
        );
    }
}
