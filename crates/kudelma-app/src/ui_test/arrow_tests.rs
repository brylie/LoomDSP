//! Arrow-key undo groups, through real key and pointer events (#429).
//!
//! An arrow key on a focused control edits at once, but its undo step stays
//! open for 500 ms after the release, so a quick tap, tap is one step
//! (`docs/design/undo.md`). These tests drive the whole app view, so a change
//! in who owns the group, or in the order of its events, shows up here. They
//! pass a redraw time instead of sleeping, so the deadline is exact.

use super::*;
use crate::question::{self, Answer};
use kudelma_core::param;
use kudelma_modules::filter;
use std::time::Duration;

/// The patch the tests play with, and its filter: module 4, whose Cutoff
/// knob takes the arrows.
const PATCH: &str = "subtractive.ron";
const FILTER: u32 = 4;

/// Past the 500 ms an arrow group stays open after a release.
const PAST_GROUP: Duration = Duration::from_millis(600);

fn right() -> Key {
    Key::Right
}

/// Opens the patch and gives the filter's Cutoff knob the keys, as a click does.
fn open_on_cutoff() -> Ui {
    let mut ui = Ui::open(PATCH);
    let at = ui.control(FILTER, "cutoff");
    ui.move_to(at);
    ui.press();
    ui.release();
    ui
}

/// The filter's cutoff, in Hz.
fn cutoff(ui: &Ui) -> f32 {
    let node = ui.app().session.controller.graph().node(ModuleId(FILTER)).unwrap();
    node.params[param!(filter::SVF, "cutoff").index()]
}

/// The index of the cutoff parameter, for inspector messages.
fn cutoff_index(ui: &Ui) -> usize {
    let cutoff = param!(filter::SVF, "cutoff");
    let node = ui.app().session.controller.graph().node(ModuleId(FILTER)).unwrap();
    assert!(cutoff.is_of(node.descriptor), "module {FILTER} is the Multimode Filter");
    cutoff.index()
}

/// Turns the inspector's Cutoff slider, as a drag on it does, without
/// letting go.
fn slide_cutoff(ui: &mut Ui, value: f32) {
    let index = cutoff_index(ui);
    ui.send(Message::Inspector(crate::inspector::Message::ParamValue {
        module: FILTER,
        index,
        value,
    }));
    ui.redraw();
}

/// How many steps the history keeps.
fn steps(ui: &Ui) -> usize {
    ui.app().session.edits.history.len()
}

/// Toolbar Undo right after an arrow release acts on the arrow step, before
/// the 500 ms deadline, and Redo brings it back.
#[test]
fn undo_before_the_deadline_takes_the_arrow_step() {
    let mut ui = open_on_cutoff();
    let original = cutoff(&ui);
    ui.tap(right(), Modifiers::NONE);
    let arrowed = cutoff(&ui);
    assert_ne!(arrowed, original, "the arrow moved the knob");

    ui.click_at(&crate::toolbar::toolbar_id().with("undo"));
    assert_eq!(cutoff(&ui), original, "Undo did not wait for the deadline");
    assert!(!ui.app().session.edits.gesture_open());
    ui.click_at(&crate::toolbar::toolbar_id().with("redo"));
    assert_eq!(cutoff(&ui), arrowed, "Redo did not wait either");
}

/// An inspector edit right after an arrow release is a step of its own:
/// Undo takes the inspector edit first, then the arrow edit.
#[test]
fn an_inspector_edit_after_a_release_is_its_own_step() {
    let mut ui = open_on_cutoff();
    let original = cutoff(&ui);
    ui.tap(right(), Modifiers::NONE);
    let arrowed = cutoff(&ui);

    slide_cutoff(&mut ui, 3_000.0);
    ui.send(Message::SliderReleased);
    ui.redraw_at(ui.now() + PAST_GROUP);
    assert_eq!(cutoff(&ui), 3_000.0);

    ui.click_at(&crate::toolbar::toolbar_id().with("undo"));
    assert_eq!(cutoff(&ui), arrowed, "the inspector edit came off alone");
    ui.click_at(&crate::toolbar::toolbar_id().with("undo"));
    assert_eq!(cutoff(&ui), original, "then the arrow edit");
}

/// Two quick arrow taps are one step.
#[test]
fn two_quick_arrows_are_one_step() {
    let mut ui = open_on_cutoff();
    let original = cutoff(&ui);
    let before = steps(&ui);
    ui.tap(right(), Modifiers::NONE);
    ui.tap(right(), Modifiers::NONE);
    ui.redraw_at(ui.now() + PAST_GROUP);
    assert_eq!(steps(&ui), before + 1, "one step for both taps");
    assert!(!ui.app().session.edits.gesture_open(), "the deadline closed it");

    ui.click_at(&crate::toolbar::toolbar_id().with("undo"));
    assert_eq!(cutoff(&ui), original, "one Undo takes both taps");
}

/// Once the deadline has passed, the next arrow starts a new step.
#[test]
fn an_arrow_after_the_deadline_is_a_new_step() {
    let mut ui = open_on_cutoff();
    let before = steps(&ui);
    ui.tap(right(), Modifiers::NONE);
    ui.redraw_at(ui.now() + PAST_GROUP);
    let first = cutoff(&ui);
    ui.tap(right(), Modifiers::NONE);
    ui.redraw_at(ui.now() + PAST_GROUP);
    assert_eq!(steps(&ui), before + 2, "a step for each tap");

    ui.click_at(&crate::toolbar::toolbar_id().with("undo"));
    assert_eq!(cutoff(&ui), first, "Undo takes only the second tap");
}

/// After toolbar Undo closes a released group, a quick arrow is a new step,
/// not a part of the step that was undone. The click on Undo took the keys
/// from the knob, so that arrow moves the selected tile.
#[test]
fn an_arrow_right_after_undo_is_a_new_step() {
    let mut ui = open_on_cutoff();
    let original = cutoff(&ui);
    let place = ui.app().session.positions[&FILTER];
    ui.tap(right(), Modifiers::NONE);
    ui.click_at(&crate::toolbar::toolbar_id().with("undo"));
    assert_eq!(cutoff(&ui), original);

    ui.tap(right(), Modifiers::NONE);
    let moved = ui.app().session.positions[&FILTER];
    assert_ne!(moved, place, "the arrow moved the tile");
    assert_eq!(
        ui.app().redo_hint(),
        Err(crate::editing::HistoryBlock::Nothing),
        "the released move is a new edit, so the undone knob step cannot come back"
    );
    ui.redraw_at(ui.now() + PAST_GROUP);
    assert!(!ui.app().session.edits.gesture_open());
    ui.click_at(&crate::toolbar::toolbar_id().with("undo"));
    assert_eq!(ui.app().session.positions[&FILTER], place, "Undo takes the move back");
    assert_eq!(cutoff(&ui), original, "and leaves the knob as it was");
    ui.click_at(&crate::toolbar::toolbar_id().with("redo"));
    assert_eq!(ui.app().session.positions[&FILTER], moved, "Redo brings back the move");
    assert_eq!(cutoff(&ui), original, "not the undone knob step");
}

/// Holding an arrow down, so that it repeats, is one step.
#[test]
fn a_held_arrow_is_one_step() {
    let mut ui = open_on_cutoff();
    let original = cutoff(&ui);
    let before = steps(&ui);
    ui.key_down(right(), false);
    for _ in 0..3 {
        ui.key_down(right(), true);
    }
    ui.key_up(right());
    ui.redraw_at(ui.now() + PAST_GROUP);
    assert!(cutoff(&ui) > original, "every repeat moved the knob");
    assert_eq!(steps(&ui), before + 1, "one step for the whole hold");
    ui.click_at(&crate::toolbar::toolbar_id().with("undo"));
    assert_eq!(cutoff(&ui), original);
}

/// While an arrow key is held, the group stays open and Undo would do
/// nothing, so the button is disabled and says why. Once the key is let
/// go, Undo works at once.
#[test]
fn undo_is_disabled_while_an_arrow_is_held() {
    use crate::editing::HistoryBlock;
    let mut ui = open_on_cutoff();
    let original = cutoff(&ui);
    ui.key_down(right(), false);
    let held = cutoff(&ui);
    assert_ne!(held, original, "the arrow moved the knob");
    assert_eq!(ui.app().undo_hint(), Err(HistoryBlock::EditOpen));
    assert_eq!(ui.app().redo_hint(), Err(HistoryBlock::EditOpen));
    assert!(ui.app().session.edits.gesture_open());

    ui.key_up(right());
    assert!(ui.app().undo_hint().is_ok(), "a released group can be undone");
    ui.click_at(&crate::toolbar::toolbar_id().with("undo"));
    assert_eq!(cutoff(&ui), original);
}

/// An open inspector slider gesture is an edit Undo and Redo close first,
/// as a released arrow group is: Undo takes it, even on a new patch with
/// no steps yet, and Redo is disabled, since closing it drops the redo
/// steps.
#[test]
fn undo_and_redo_see_an_open_slider_gesture() {
    let mut ui = Ui::open(PATCH);
    let original = cutoff(&ui);
    assert!(ui.app().undo_hint().is_err(), "a new patch has nothing to undo");
    ui.send(Message::Inspector(crate::inspector::Message::SelectModule(FILTER)));
    slide_cutoff(&mut ui, 2_500.0);
    assert!(ui.app().session.edits.slider_gesture_open());
    assert_eq!(ui.app().undo_hint().as_deref(), Ok("Undo: the slider edit"));
    assert_eq!(ui.app().redo_hint(), Err(crate::editing::HistoryBlock::Nothing));

    ui.click_at(&crate::toolbar::toolbar_id().with("undo"));
    assert_eq!(cutoff(&ui), original, "Undo closed the slider edit and took it");
    assert!(ui.app().redo_hint().is_ok(), "and the slider edit can come back");
}

/// The gestures that can affect whether history is available.
#[derive(Clone, Copy, Debug)]
enum HistoryGesture {
    None,
    ArrowHeld,
    ArrowReleased,
    InspectorSlider,
    CanvasDrag,
}

impl HistoryGesture {
    /// Starts the gesture after the recorded steps have been set up.
    fn start(self, ui: &mut Ui) {
        match self {
            Self::None => {}
            Self::ArrowHeld | Self::ArrowReleased => {
                let at = ui.control(FILTER, "cutoff");
                ui.move_to(at);
                ui.press();
                ui.release();
                ui.key_down(right(), false);
                if matches!(self, Self::ArrowReleased) {
                    ui.key_up(right());
                }
            }
            Self::InspectorSlider => slide_cutoff(ui, 2_500.0),
            Self::CanvasDrag => {
                let at = ui.control(FILTER, "cutoff");
                ui.move_to(at);
                ui.press();
                ui.move_to(Point::new(at.x, at.y - 12.0));
            }
        }
    }
}

/// The toolbar hints match live history actions before, during, and just
/// after an edit. Redo can close and record a pending edit even if there
/// is no old step to replay (undo.md, Gestures).
#[test]
fn history_hints_match_the_actions_during_gestures() {
    for gesture in [
        HistoryGesture::None,
        HistoryGesture::ArrowHeld,
        HistoryGesture::ArrowReleased,
        HistoryGesture::InspectorSlider,
        HistoryGesture::CanvasDrag,
    ] {
        for (undo, redo) in [(0, 0), (2, 0), (0, 2), (1, 1)] {
            for forward in [false, true] {
                let mut ui = Ui::open(PATCH);
                for value in [800.0, 1_500.0].into_iter().take(undo + redo) {
                    slide_cutoff(&mut ui, value);
                    ui.send(Message::SliderReleased);
                }
                for _ in 0..redo {
                    ui.app_mut().undo();
                }

                let original = cutoff(&ui);
                gesture.start(&mut ui);
                let pending = !matches!(gesture, HistoryGesture::None);
                let closes = matches!(gesture, HistoryGesture::ArrowReleased | HistoryGesture::InspectorSlider);
                assert_eq!(ui.app().session.edits.gesture_open(), pending, "{gesture:?}");
                assert_eq!(cutoff(&ui) != original, pending, "{gesture:?}");

                let before = ui.app().current_patch();
                let app = ui.app_mut();
                let enabled = if forward {
                    let enabled = app.redo_hint().is_ok();
                    app.redo();
                    enabled
                } else {
                    let enabled = app.undo_hint().is_ok();
                    app.undo();
                    enabled
                };
                let history = &app.session.edits.history;
                // Closing a new edit records it and drops prior redo steps.
                // Check that side effect separately from traversing history.
                let expected_len = if closes { undo + 1 } else { undo + redo };
                let changed = app.current_patch() != before;
                assert_eq!(
                    enabled, changed,
                    "{gesture:?}, undo {undo}, redo {redo}, forward {forward}"
                );
                assert_eq!(history.len(), expected_len, "{gesture:?}, forward {forward}");
                assert_eq!(app.session.edits.gesture_open(), pending && !closes, "{gesture:?}");
            }
        }
    }
}

/// An arrow press and the window losing focus in one frame: no key release
/// will come, so the group ends there, and Undo works at once.
#[test]
fn losing_focus_with_an_arrow_down_ends_the_group() {
    let mut ui = open_on_cutoff();
    let original = cutoff(&ui);
    ui.step(&[
        crate::ui_test::Input::from(key_pressed(right(), false)),
        crate::ui_test::Input::unfocused(),
    ]);
    assert_ne!(cutoff(&ui), original, "the arrow moved the knob");
    assert!(!ui.app().session.edits.gesture_open(), "losing focus ended the group");

    ui.click_at(&crate::toolbar::toolbar_id().with("undo"));
    assert_eq!(cutoff(&ui), original);
}

/// What a test sees after replacing the patch while an old arrow group was
/// still released on the canvas: an inspector slider gesture on the new
/// patch, and the history's length. `replace` replaces the patch.
fn slide_after_replacing(mut ui: Ui, replace: impl FnOnce(&mut Ui)) {
    // Earlier than the old group's deadline, so this redraw cannot end it.
    let early = ui.now();
    replace(&mut ui);
    ui.redraw_at(early);
    assert!(
        ui.app().session.controller.graph().node(ModuleId(FILTER)).is_some(),
        "the new patch has the filter"
    );
    ui.send(Message::Inspector(crate::inspector::Message::SelectModule(FILTER)));
    slide_cutoff(&mut ui, 2_500.0);
    assert!(ui.app().session.edits.slider_gesture_open());
    let before = steps(&ui);

    ui.redraw_at(ui.now() + PAST_GROUP);
    assert!(
        ui.app().session.edits.slider_gesture_open(),
        "an old arrow group's end must not close the new patch's slider"
    );
    assert_eq!(steps(&ui), before, "and must make no step");
}

/// The path to the patch the tests open, to open it again.
fn patch_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../patch-library/patches")
        .join(PATCH)
}

/// Replacing the patch while an arrow group is released cannot deliver the
/// old group's end into the new patch. Undo first makes the patch saved, so
/// no question opens and the canvas stays live across the replacement.
#[test]
fn a_new_patch_ignores_an_old_arrow_group() {
    let mut ui = open_on_cutoff();
    ui.tap(right(), Modifiers::NONE);
    ui.click_at(&crate::toolbar::toolbar_id().with("undo"));
    assert!(!ui.app().unsaved(), "Undo made the patch saved, so no question opens");
    slide_after_replacing(ui, |ui| {
        ui.app_mut().open_path(&patch_path());
        assert!(ui.app().overlays.question.is_none());
    });
}

/// The same through the question that asks before losing the arrow edit.
#[test]
fn a_new_patch_after_the_question_ignores_an_old_arrow_group() {
    let mut ui = open_on_cutoff();
    ui.tap(right(), Modifiers::NONE);
    slide_after_replacing(ui, |ui| {
        ui.app_mut().open_path(&patch_path());
        assert!(ui.app().overlays.question.is_some(), "the arrow edit is unsaved");
        // The question has the canvas's input for a frame, as in the app.
        ui.redraw();
        ui.send(Message::Question(question::Message::Answer(Answer::DontSave)));
        assert!(ui.app().overlays.question.is_none());
    });
}

/// An arrow press and its release in one frame, before the view shows the
/// group: the release still reaches the app, and the deadline closes the
/// group as one step.
#[test]
fn a_press_and_release_in_one_frame_still_close_the_group() {
    let mut ui = open_on_cutoff();
    let original = cutoff(&ui);
    let before = steps(&ui);
    ui.step(&[key_pressed(right(), false), key_released(right(), Modifiers::NONE)]);
    assert_ne!(cutoff(&ui), original);
    ui.redraw_at(ui.now() + PAST_GROUP);
    assert!(!ui.app().session.edits.gesture_open(), "the deadline closed the group");
    assert_eq!(steps(&ui), before + 1);
}
