//! The contrast read's rule, driven by hand (ui-layer.md, section 2,
//! rule 12).

use super::*;

/// An answer is applied, a failure keeps the last value, and one read at a
/// time is out.
#[test]
fn an_answer_is_applied_and_a_failure_keeps_the_value() {
    let mut state = ContrastState::default();
    assert_eq!(state.value(), Contrast::Unknown, "the usual look until an answer");
    assert!(state.begin());
    assert!(!state.begin(), "one read at a time");
    assert_eq!(state.answered(Some(Contrast::More)), Some(Contrast::More));
    assert!(state.begin(), "the slot is free again");
    assert_eq!(state.answered(None), None, "a failure keeps More");
    assert_eq!(state.value(), Contrast::More);
    assert_eq!(state.answered(Some(Contrast::More)), None, "no change");
    assert_eq!(state.answered(Some(Contrast::Standard)), Some(Contrast::Standard));
}
