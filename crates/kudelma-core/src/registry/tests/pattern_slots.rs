//! Tests for the limits of a pattern slot and of its default pattern.

use super::{refused, slot_of};
use crate::{DataDefault, DataKind, LaneKind, PatternSpec};

/// A pattern slot has 1 to 8 lanes of 1 to 64 steps, and its default has room
/// in them.
#[test]
fn pattern_slots_need_sensible_limits() {
    const fn pattern(lanes: &'static [LaneKind], steps: usize) -> DataKind {
        DataKind::Pattern(PatternSpec {
            lanes,
            steps,
            attributes: false,
        })
    }
    static OK: &[crate::DataSlotSpec] = &[slot_of(
        pattern(&[LaneKind::Gates, LaneKind::Both], 4),
        DataDefault::Gates(&[&[0, 3], &[1]]),
    )];
    assert_eq!(refused(OK), None);
    static NO_LANE: &[crate::DataSlotSpec] = &[slot_of(pattern(&[], 4), DataDefault::Empty)];
    static LANES: &[crate::DataSlotSpec] = &[slot_of(pattern(&[LaneKind::Gates; 9], 4), DataDefault::Empty)];
    static NO_STEP: &[crate::DataSlotSpec] = &[slot_of(pattern(&[LaneKind::Gates], 0), DataDefault::Empty)];
    static STEPS: &[crate::DataSlotSpec] = &[slot_of(pattern(&[LaneKind::Gates], 65), DataDefault::Empty)];
    for (bad, reason) in [
        (NO_LANE, "a pattern slot has 1 to 8 lanes"),
        (LANES, "a pattern slot has 1 to 8 lanes"),
        (NO_STEP, "a pattern slot has 1 to 64 steps"),
        (STEPS, "a pattern slot has 1 to 64 steps"),
    ] {
        assert_eq!(refused(bad).as_deref(), Some(reason));
    }
    static PAST: &[crate::DataSlotSpec] = &[slot_of(pattern(&[LaneKind::Gates], 4), DataDefault::Gates(&[&[4]]))];
    static HUGE: &[crate::DataSlotSpec] = &[slot_of(
        pattern(&[LaneKind::Gates], 4),
        DataDefault::Gates(&[&[usize::MAX]]),
    )];
    static LANE: &[crate::DataSlotSpec] = &[slot_of(
        pattern(&[LaneKind::Gates], 4),
        DataDefault::Gates(&[&[], &[0]]),
    )];
    static VALUES: &[crate::DataSlotSpec] = &[slot_of(pattern(&[LaneKind::Values], 4), DataDefault::Gates(&[&[0]]))];
    static CHORDS: &[crate::DataSlotSpec] = &[slot_of(pattern(&[LaneKind::Chords], 4), DataDefault::Gates(&[&[0]]))];
    for bad in [PAST, HUGE, LANE, VALUES, CHORDS] {
        assert_eq!(
            refused(bad).as_deref(),
            Some("a data slot's default must fit the slot"),
            "{bad:?}"
        );
    }
}

/// A default of values fits one lane that holds values, with a step for each
/// and every value from 0 to 1.
#[test]
fn a_default_of_values_fits_its_slot() {
    const fn values(kind: LaneKind, lanes: &'static [&'static [f32]]) -> crate::DataSlotSpec {
        slot_of(
            DataKind::Pattern(PatternSpec {
                lanes: match kind {
                    LaneKind::Gates => &[LaneKind::Gates],
                    LaneKind::Values => &[LaneKind::Values],
                    LaneKind::Both => &[LaneKind::Both],
                    LaneKind::Chords => &[LaneKind::Chords],
                },
                steps: 4,
                attributes: false,
            }),
            DataDefault::Values(lanes),
        )
    }
    static FULL: &[crate::DataSlotSpec] = &[values(LaneKind::Values, &[&[1.0; 4]])];
    static FULL_BOTH: &[crate::DataSlotSpec] = &[values(LaneKind::Both, &[&[1.0; 4]])];
    for good in [FULL, FULL_BOTH] {
        assert_eq!(refused(good), None);
    }
    static FIVE: &[crate::DataSlotSpec] = &[values(LaneKind::Values, &[&[1.0; 5]])];
    static MANY: &[crate::DataSlotSpec] = &[values(LaneKind::Values, &[&[1.0; 65]])];
    static TWO_LANES: &[crate::DataSlotSpec] = &[values(LaneKind::Values, &[&[1.0], &[1.0]])];
    static LOUD: &[crate::DataSlotSpec] = &[values(LaneKind::Values, &[&[1.5]])];
    static BELOW: &[crate::DataSlotSpec] = &[values(LaneKind::Values, &[&[-0.5]])];
    static NOT_A_NUMBER: &[crate::DataSlotSpec] = &[values(LaneKind::Values, &[&[f32::NAN]])];
    static ON_GATES: &[crate::DataSlotSpec] = &[values(LaneKind::Gates, &[&[1.0]])];
    static ON_CHORDS: &[crate::DataSlotSpec] = &[values(LaneKind::Chords, &[&[1.0]])];
    for bad in [FIVE, MANY, TWO_LANES, LOUD, BELOW, NOT_A_NUMBER, ON_GATES, ON_CHORDS] {
        assert_eq!(
            refused(bad).as_deref(),
            Some("a data slot's default must fit the slot"),
            "{bad:?}"
        );
    }
}
