//! Tests of [`SavedValue`].

use super::*;
use crate::descriptor::fixtures::param;

/// A list that does not start at 0, as Audio In's pair does not.
const LIST: ParamSpec = param("shape", 1.0, 3.0, 1.0, "")
    .integer()
    .choices(&["Sine", "Triangle", "Square"]);

/// Each choice comes back from its name.
#[test]
fn a_choice_goes_by_its_name() {
    for value in [1.0, 2.0, 3.0] {
        let saved = LIST.saved(value);
        assert!(matches!(saved, SavedValue::Choice(_)));
        assert_eq!(LIST.read_saved(&saved), Ok(value));
    }
    assert_eq!(LIST.saved(2.0), SavedValue::from("Triangle"));
}

/// A list in another order gives the same choice, at its new place.
#[test]
fn a_list_can_be_reordered() {
    let reordered = param("shape", 0.0, 3.0, 0.0, "")
        .integer()
        .choices(&["Square", "Ramp", "Sine", "Triangle"]);
    let value = reordered.read_saved(&LIST.saved(2.0)).unwrap();
    assert_eq!(reordered.choice_name(value), Some("Triangle"));
}

/// A parameter without choices stays a number, to the bit.
#[test]
fn a_number_stays_a_number() {
    let cutoff = param("cutoff", 20.0, 20_000.0, 800.0, "Hz");
    assert_eq!(cutoff.saved(0.047_912_8), SavedValue::Number(0.047_912_8));
    assert_eq!(cutoff.read_saved(&SavedValue::Number(440.5)), Ok(440.5));
}

/// What cannot be read says which parameter it is, and what it takes.
#[test]
fn a_wrong_value_says_what_fits() {
    let unknown = LIST.read_saved(&SavedValue::from("Saw")).unwrap_err();
    assert_eq!(
        unknown,
        "`shape` has no choice \"Saw\": it is one of \"Sine\", \"Triangle\", \"Square\""
    );
    let number = LIST.read_saved(&SavedValue::Number(2.0)).unwrap_err();
    assert!(
        number.starts_with("`shape` takes the name of a choice, not 2: "),
        "{number}"
    );
    let cutoff = param("cutoff", 20.0, 20_000.0, 800.0, "Hz");
    let name = cutoff.read_saved(&SavedValue::from("High")).unwrap_err();
    assert_eq!(name, "`cutoff` takes a number, not \"High\"");
}
