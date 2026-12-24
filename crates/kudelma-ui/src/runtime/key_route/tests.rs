//! Tests for the input route's table.

use super::*;

/// The steps of ui-layer.md, section 6, rule 6, come in the spec's order:
/// 1 before 2b before 3 before 2 before 5. The question (step 2) is asked
/// after the steps that act on the focused element, because inside the
/// question's panel those are the question's own answers; nothing under it
/// is reached, as the layers keep the focus inside it.
#[test]
fn the_spec_steps_come_in_order() {
    let numbered: Vec<&str> = KEY_ROUTE.iter().filter_map(|step| step.spec_step()).collect();
    assert_eq!(numbered, ["1", "3", "2b", "3", "3", "3", "3", "3", "2", "5"]);
}

/// Every step is in the route once.
#[test]
fn every_step_is_in_the_route_once() {
    for (at, step) in KEY_ROUTE.iter().enumerate() {
        assert!(!KEY_ROUTE[at + 1..].contains(step), "{step:?} twice");
    }
}

/// While an input method composes, only Panic, the end of a drag, the
/// field, and the steps after it run: Tab, activation, and the widgets'
/// keys are the input method's then (step 3; section 8, rule 4).
#[test]
fn composing_skips_everything_before_the_field_but_panic_and_a_drag() {
    let runs: Vec<KeyStep> = KEY_ROUTE.into_iter().filter(|step| step.while_composing()).collect();
    assert_eq!(
        runs,
        [
            KeyStep::Always,
            KeyStep::EscapeDrag,
            KeyStep::Field,
            KeyStep::ScrollAround,
            KeyStep::Question,
            KeyStep::Elsewhere,
        ]
    );
}

/// Orders the spec names outside rule 6 hold: a select's keys before
/// hover text's Escape and before Tab, so Escape on an open list closes
/// the list and Tab chooses before it moves the focus (section 6, rule
/// 12), hover text's Escape before the keys an element
/// around the focus takes first (section 5, rule 11), a focused custom
/// element before Tab (section 9, rule 2), and the field after the keys
/// an element around it takes first (step 2b). Steps whose order no
/// behaviour test can see are pinned here: 2b never takes Tab, and a
/// focused element is a field or a scroll container, never both.
#[test]
fn the_runtimes_own_steps_sit_where_the_spec_puts_them() {
    let at = |step| KEY_ROUTE.iter().position(|s| *s == step).unwrap();
    assert!(at(KeyStep::WidgetFirst) < at(KeyStep::EscapeHint));
    assert!(at(KeyStep::WidgetFirst) < at(KeyStep::Tab));
    assert!(at(KeyStep::EscapeHint) < at(KeyStep::FocusedCustom));
    assert!(at(KeyStep::EscapeHint) < at(KeyStep::TakenFirst));
    assert!(at(KeyStep::FocusedCustom) < at(KeyStep::Tab));
    assert!(at(KeyStep::TakenFirst) < at(KeyStep::Field));
    assert!(at(KeyStep::Field) < at(KeyStep::ScrollAround));
    assert_eq!(KEY_ROUTE.last(), Some(&KeyStep::Elsewhere));
}
