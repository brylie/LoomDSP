use super::*;

/// Each attribute's place in the list finds it again, and Value comes first
/// as the normal view.
#[test]
fn an_attribute_is_found_by_its_place() {
    for attribute in GridAttribute::ALL {
        assert_eq!(GridAttribute::from_index(attribute.index()), Some(attribute));
    }
    assert_eq!(GridAttribute::default(), GridAttribute::Value);
    assert_eq!(GridAttribute::ALL[0], GridAttribute::Value);
    assert_eq!(GridAttribute::from_index(4), None);
    let names: Vec<_> = GridAttribute::ALL.iter().map(|a| a.name()).collect();
    assert_eq!(names, ["Value", "Chance", "Repeat", "Accent"]);
}

/// An attribute view takes a lane as a value lane for Chance and Repeat
/// and as a gate lane for Accent; a chord lane, and every lane in the Value
/// view, stays as it is.
#[test]
fn a_view_takes_each_lane_as_its_attribute_needs() {
    use GridAttribute::*;
    for form in [LaneForm::Gates, LaneForm::Values, LaneForm::Both] {
        assert_eq!(Value.form(form), form);
        assert_eq!(Chance.form(form), LaneForm::Values);
        assert_eq!(Repeat.form(form), LaneForm::Values);
        assert_eq!(Accent.form(form), LaneForm::Gates);
    }
    for attribute in GridAttribute::ALL {
        assert_eq!(attribute.form(LaneForm::Chords), LaneForm::Chords);
    }
}

/// A cell's attribute is what the view's gestures and keys read: the
/// chance or the repeat as the value, the accent as the gate.
#[test]
fn a_view_reads_its_attribute_from_the_cell() {
    let cell = GridCell {
        chance: 0.25,
        repeat: 3,
        accent: true,
        ..GridCell::new(false, 0.5)
    };
    assert_eq!(GridAttribute::Value.cell(LaneForm::Both, cell), cell);
    assert_eq!(GridAttribute::Chance.cell(LaneForm::Gates, cell).value, 0.25);
    assert_eq!(GridAttribute::Repeat.cell(LaneForm::Gates, cell).value, 2.0 / 3.0);
    assert!(GridAttribute::Accent.cell(LaneForm::Values, cell).on);
    assert_eq!(GridAttribute::Chance.cell(LaneForm::Chords, cell), cell, "a chord");
}

/// A repeat's stops are a third apart, and a value between them goes to
/// the nearest; an arrow moves one stop and a Page key the whole range.
#[test]
fn a_repeat_moves_by_whole_stops() {
    for repeat in 1..=MOST_REPEAT {
        assert_eq!(repeat_of(repeat_value(repeat)), repeat);
    }
    assert_eq!(repeat_of(0.0), 1);
    assert_eq!(repeat_of(0.16), 1);
    assert_eq!(repeat_of(0.17), 2);
    assert_eq!(repeat_of(1.0), 4);
    assert_eq!(repeat_of(2.0), 4, "past the top");
    assert_eq!(GridAttribute::Repeat.arrow_step(0.001), REPEAT_STOP);
    assert_eq!(GridAttribute::Chance.arrow_step(0.001), 0.001);
    assert_eq!(GridAttribute::Repeat.page_step(0.1), 1.0);
    assert_eq!(GridAttribute::Value.page_step(0.1), 0.1);
}

/// A cell says its attribute in words, and an off gate says so after it;
/// the Value view and a chord say nothing here.
#[test]
fn a_cell_says_its_attribute() {
    let cell = GridCell {
        chance: 0.5,
        repeat: 2,
        accent: true,
        ..GridCell::new(true, 0.25)
    };
    let off = GridCell { on: false, ..cell };
    use GridAttribute::*;
    assert_eq!(Chance.words(LaneForm::Gates, cell).as_deref(), Some("chance 50%"));
    assert_eq!(
        Chance.words(LaneForm::Both, off).as_deref(),
        Some("chance 50%, gate off")
    );
    assert_eq!(Repeat.words(LaneForm::Gates, cell).as_deref(), Some("repeat 2 times"));
    let once = GridCell { repeat: 1, ..cell };
    assert_eq!(Repeat.words(LaneForm::Gates, once).as_deref(), Some("repeat 1 time"));
    assert_eq!(Accent.words(LaneForm::Gates, cell).as_deref(), Some("accent on"));
    assert_eq!(
        Accent.words(LaneForm::Values, off).as_deref(),
        Some("accent on"),
        "a value lane has no gate"
    );
    assert_eq!(Value.words(LaneForm::Gates, cell), None);
    assert_eq!(Chance.words(LaneForm::Chords, cell), None);
}
