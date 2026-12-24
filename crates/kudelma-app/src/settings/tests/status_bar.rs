//! The status bar with everything on: what fits, and the room the kept
//! error keeps (visual-system.md, Status bar).

use super::*;
use crate::ui_test::Ui;

/// A text measure's name, and the harness that lays out in it.
type Measure = (&'static str, fn(App) -> Ui);

/// The two text measures each fit is checked in: the bundled Inter, as the
/// window sets it (ADR-0098), and the gallery's fixed measure, half the
/// text size a letter, which is wider than Inter for most text.
const MEASURES: [Measure; 2] = [("Inter", Ui::with_app), ("fixed", Ui::with_fixed_text)];

/// With everything on at once, every fixed item, its triangle included,
/// fits at the window's minimum width, 1200 px, and at 1280 and 1366, the
/// input's counts as "↓12 ↑34". The kept error keeps its floor of
/// [`crate::style::STATS_KEPT_FLOOR`] at every width, with at least
/// [`MESSAGE_SHOWN`] of its words, and the latest message gives way first
/// (visual-system.md, rule 7, Status bar, Room for the kept error; the
/// triangles with #944).
///
/// It checks each of [`MEASURES`]: the window's own Inter, the same on
/// every OS, and the gallery's fixed measure.
#[test]
fn the_status_bar_fits_with_everything_on() {
    for (measure, ui) in MEASURES {
        status_bar_fits_with_everything_on(measure, ui);
    }
}

/// [`the_status_bar_fits_with_everything_on`] in one text measure.
fn status_bar_fits_with_everything_on(measure: &str, make: fn(App) -> Ui) {
    let dir = folder(&format!("status-everything-{measure}"));
    let fake = Rc::new(Fake::new(
        &[fake::device("Fake A")],
        &[
            "Long Keyboard Name MIDI 1",
            "Long Keyboard Name DAW",
            "Pad Controller Port",
            "Pedal Board",
        ],
    ));
    let mut app = start(args(&dir), &fake);
    let _ = app.send(crate::Message::Learn(crate::learn::Message::Toggle));
    app.alerts.set_input_drift(Some((12, 34)));
    app.alerts.set_output_warnings(true, true);
    let long = "a message long enough to fill the whole window ".repeat(8);
    app.alerts.error(crate::alerts::Cause::Other, format!("kept {long}"));
    app.alerts.say(format!("latest {long}"));
    let mut ui = make(app);
    let min = kudelma_ui::App::window(ui.app()).min_size.expect("a minimum size");
    let fixed = [
        "1 module, 0 cables",
        "Fake A at 48000 Hz",
        "↓12 ↑34",
        "Bad samples silenced",
        "Output clipped",
        "MIDI: 4 inputs",
        "Learning",
    ];
    for width in [min.width, 1280.0, 1366.0] {
        ui.resize(width, min.height.max(600.0));
        ui.redraw();
        let mut fixed_end = 0.0_f32;
        for item in fixed {
            let bounds = ui
                .text(item)
                .unwrap_or_else(|| panic!("{item} at {width} in {measure}"));
            fixed_end = fixed_end.max(bounds.x + bounds.width);
            assert!(fixed_end <= width, "{item} ends at {fixed_end} in {width}, {measure}");
        }
        let icons = ui
            .painted(kudelma_ui::Layer::Panels)
            .into_iter()
            .filter_map(|piece| match piece {
                kudelma_ui::paint::testing::Painted::Icon(run) => Some(run),
                _ => None,
            })
            .collect::<Vec<_>>();
        assert!(
            icons.len() >= 3,
            "the warnings' triangles in {measure}: {}",
            icons.len()
        );
        for icon in icons {
            assert!(icon.rect.x + icon.rect.width <= width, "{icon:?} in {width}, {measure}");
        }
        // The kept error's field keeps its floor, and ends in the window.
        let left = width - fixed_end;
        let kept = ui.box_of(&crate::stats_bar::stats_id().with("kept"));
        assert!(
            kept.width >= crate::style::STATS_KEPT_FLOOR && kept.x + kept.width <= width,
            "the kept error at {width} in {measure}: {} px from {}, needs {}; the fixed items end at {fixed_end}, leaving {left} px for both messages",
            kept.width,
            kept.x,
            crate::style::STATS_KEPT_FLOOR
        );
        let shown = ui
            .text(&format!("Error: kept {long}"))
            .map_or(0.0, |bounds| bounds.width);
        assert!(
            shown >= MESSAGE_SHOWN,
            "the kept error's words at {width} in {measure}: {shown} px, needs {MESSAGE_SHOWN}"
        );
    }
}

/// The least width of a status bar message that shows a real part of it:
/// `Error:` and a letter more in the fixed text measure, and a little
/// more in Inter.
const MESSAGE_SHOWN: f32 = 40.0;

/// A short kept error shows in full at the window's minimum width beside a
/// long latest message: the latest message has only the room the kept
/// error leaves, so it gives way first (visual-system.md, Room for the kept
/// error). It checks each of [`MEASURES`].
#[test]
fn a_short_kept_error_shows_in_full_beside_a_long_latest_message() {
    for (measure, ui) in MEASURES {
        short_kept_error_shows_in_full(measure, ui);
    }
}

/// [`a_short_kept_error_shows_in_full_beside_a_long_latest_message`] in one
/// text measure.
fn short_kept_error_shows_in_full(measure: &str, make: fn(App) -> Ui) {
    let dir = folder(&format!("status-short-kept-{measure}"));
    let fake = Rc::new(Fake::new(&[fake::device("Fake A")], &["Keys"]));
    let mut app = start(args(&dir), &fake);
    app.alerts
        .error(crate::alerts::Cause::Other, "audio device lost".to_string());
    let mut ui = make(app);
    let min = kudelma_ui::App::window(ui.app()).min_size.expect("a minimum size");
    ui.resize(min.width, min.height.max(600.0));
    ui.redraw();
    let kept = "Error: audio device lost";
    let whole = ui.text(kept).expect("the kept error alone").width;
    let long = "a message long enough to fill the whole window ".repeat(8);
    ui.app_mut().alerts.say(format!("latest {long}"));
    ui.redraw();
    let shown = ui.text(kept).map_or(0.0, |bounds| bounds.width);
    // Boxes are laid out on whole pixels, edge by edge, so one width can
    // round to one pixel less where its box starts at another fraction.
    assert!(
        shown >= whole - 1.0,
        "the kept error at {} in {measure}: {shown:?} px of {whole:?}",
        min.width
    );
    let latest = ui.text(&format!("latest {long}")).map_or(0.0, |bounds| bounds.width);
    assert!(
        latest > 0.0,
        "the latest message has the rest in {measure}: {latest} px"
    );
}
