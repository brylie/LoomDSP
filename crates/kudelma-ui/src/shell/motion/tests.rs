//! The motion read's one rule, driven with a fake bus (ui-layer.md,
//! section 2, rule 12): an answer within 500 ms, one after it, a failure,
//! and a read that never returns, at start and on focus.

use super::*;

/// The first read reports `Reading`, and its answer within 500 ms is
/// applied.
#[test]
fn an_answer_within_500_ms_is_applied() {
    let start = Instant::now();
    let mut state = MotionState::default();
    assert_eq!(state.begin(start, true), (true, Some(Motion::Reading)));
    assert_eq!(state.deadline(), Some(start + FIRST_READ));
    assert_eq!(state.tick(start + Duration::from_millis(200)), None);
    assert_eq!(state.answered(Some(Motion::Reduce)), Some(Motion::Reduce));
    assert_eq!(state.deadline(), None);
    assert_eq!(state.tick(start + FIRST_READ), None, "the answer ended the wait");
}

/// With no answer by 500 ms the first read reports `Unknown`, and an
/// answer that comes later is applied when it comes.
#[test]
fn a_late_answer_replaces_unknown() {
    let start = Instant::now();
    let mut state = MotionState::default();
    state.begin(start, true);
    assert_eq!(state.tick(start + FIRST_READ), Some(Motion::Unknown));
    assert_eq!(state.answered(Some(Motion::Allow)), Some(Motion::Allow));
}

/// A first read that fails is `Unknown`; a later read that fails keeps the
/// last value.
#[test]
fn a_failure_is_unknown_first_and_keeps_the_value_later() {
    let start = Instant::now();
    let mut state = MotionState::default();
    state.begin(start, true);
    assert_eq!(state.answered(None), Some(Motion::Unknown));
    assert_eq!(state.begin(start, false), (true, None));
    assert_eq!(state.answered(Some(Motion::Reduce)), Some(Motion::Reduce));
    assert_eq!(state.begin(start, false), (true, None), "a later read keeps the value");
    assert_eq!(state.value(), Motion::Reduce);
    assert_eq!(state.answered(None), None);
    assert_eq!(state.value(), Motion::Reduce);
}

/// A read that never returns holds the one slot: a focus gained while it
/// waits starts no read, at start and on focus.
#[test]
fn a_read_that_never_returns_starts_no_other() {
    let start = Instant::now();
    let mut state = MotionState::default();
    state.begin(start, true);
    assert_eq!(state.tick(start + FIRST_READ), Some(Motion::Unknown));
    assert_eq!(
        state.begin(start + FIRST_READ * 4, false),
        (false, None),
        "the slot is taken"
    );
    assert_eq!(state.value(), Motion::Unknown);
}

/// A read that answers at once: its answer, `Unknown` if the first fails,
/// and the last value if a later one fails, as on Windows.
#[test]
fn a_read_that_answers_at_once_follows_the_same_rule() {
    let mut state = MotionState::default();
    assert_eq!(state.read_now(None, true), None, "already Unknown");
    assert_eq!(state.read_now(Some(Motion::Reduce), false), Some(Motion::Reduce));
    assert_eq!(state.read_now(None, false), None);
    assert_eq!(state.value(), Motion::Reduce);
    assert_eq!(state.deadline(), None, "nothing waits");
}
