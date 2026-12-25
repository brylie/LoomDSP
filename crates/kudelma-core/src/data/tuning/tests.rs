use super::*;
use crate::data::{Cut, SlotData};
use crate::descriptor::{CurveSpec, DataDefault, DataKind, DataSlotSpec};
use crate::graph::ModuleId;
use kudelma_theory::tuning::BuiltIn;
use std::sync::Arc;

/// A slot that holds a tuning.
const SLOT: DataSlotSpec = DataSlotSpec {
    name: "tuning",
    label: "Tuning file",
    description: "A tuning.",
    kind: DataKind::Tuning,
    saved: true,
    default: DataDefault::Empty,
    shown_when: None,
};

/// The pitches of the 5-limit just set, as a Scala file writes them.
const JUST: [&str; 12] = [
    "16/15",
    "9/8",
    "6/5",
    "5/4",
    "4/3",
    "45/32",
    "3/2",
    "8/5",
    "5/3",
    "9/5",
    "15/8",
    "2/1",
];

/// Pitches as a file writes them make the same tuning as the file, and keep
/// their text.
#[test]
fn pitches_make_the_tuning_and_keep_their_text() {
    let tuning = ImportedTuning::new("Just", &JUST).expect("reads");
    assert_eq!(tuning.tuning(), BuiltIn::Just5Limit.tuning());
    assert_eq!(tuning.pitches(), JUST.map(String::from));
    assert_eq!(tuning.name(), "Just");
    assert_eq!(tuning.period_word(), None);
    let tritave = ImportedTuning::new("BP", &["9/7", "3/1"]).expect("reads");
    assert_eq!(tritave.period_word(), Some("3/1"));
}

/// Each fault is refused, naming the pitch or the rule.
#[test]
fn each_fault_is_refused() {
    let refused = |pitches: &[&str]| ImportedTuning::new("x", pitches).expect_err("refused");
    assert_eq!(refused(&[]), TuningRefused::Build(BuildError::NoNotes));
    assert_eq!(refused(&["5/4", "abc"]), TuningRefused::Pitch(1, PitchError::NotAPitch));
    assert_eq!(refused(&["1/0"]), TuningRefused::Pitch(0, PitchError::ZeroDenominator));
    assert_eq!(
        refused(&["5/4", "9/8", "2/1"]),
        TuningRefused::Build(BuildError::NotRising(1))
    );
    assert_eq!(
        refused(&["5/4", "6/5"]),
        TuningRefused::Build(BuildError::PeriodNotHighest(1))
    );
    assert_eq!(refused(&["0.5"]), TuningRefused::Build(BuildError::PeriodTooSmall(0)));
    assert_eq!(
        refused(&["-5.0", "2/1"]),
        TuningRefused::Build(BuildError::NotRising(0))
    );
    let many: Vec<String> = (1..=ImportedTuning::MAX_PITCHES + 1)
        .map(|k| format!("{k}.0"))
        .collect();
    assert_eq!(
        refused(&many.iter().map(String::as_str).collect::<Vec<_>>()),
        TuningRefused::Build(BuildError::TooManyNotes)
    );
}

/// A name loses its hidden characters and the space around it, and is cut
/// after 80 characters.
#[test]
fn a_name_is_cleaned_and_cut() {
    let tuning = ImportedTuning::new("  Werck\u{202e}meister\u{0}  ", &["2/1"]).expect("reads");
    assert_eq!(tuning.name(), "Werckmeister");
    let long = "é".repeat(200);
    let tuning = ImportedTuning::new(&long, &["2/1"]).expect("reads");
    assert_eq!(tuning.name().chars().count(), ImportedTuning::MAX_NAME);
}

/// A tuning fits a tuning slot as it is, the slot's default is empty, and the
/// engine gets nothing for it: the scale tables carry the tuning there.
#[test]
fn a_tuning_slot_keeps_its_value_and_the_engine_reads_none() {
    let value = SlotData::Tuning(Arc::new(ImportedTuning::new("Just", &JUST).expect("reads")));
    let fitted = value.fitted(&SLOT).expect("fits");
    assert_eq!(fitted.value, value);
    assert_eq!(fitted.cut, Cut::default());
    assert_eq!(SlotData::Empty.fitted(&SLOT).expect("fits").value, SlotData::Empty);
    assert_eq!(SlotData::default_problem(&SLOT), None);
    assert!(value.check(&SLOT, ModuleId(1)).is_ok());
    assert_eq!(value.for_engine(&SLOT, 48_000.0), SlotData::Empty);
    assert!(value.tuning().is_some());
    // Another kind of slot has no place for it.
    let curve = DataSlotSpec {
        kind: DataKind::Curve(CurveSpec {
            wrap: false,
            odd: false,
            pins: None,
            markers: &[],
        }),
        ..SLOT
    };
    assert!(value.fitted(&curve).is_none());
    assert!(value.check(&curve, ModuleId(1)).is_err());
}

/// A refused inline tuning says so in the patch's message.
#[test]
fn a_refused_tuning_is_worded() {
    let cut = Cut {
        tuning_refused: true,
        ..Cut::default()
    };
    assert_eq!(
        cut.to_string(),
        "the imported tuning could not be read, so 12 equal plays"
    );
    assert!(!cut.is_nothing());
}
