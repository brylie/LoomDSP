//! Unit tests of the chord lists: what each list offers for a cell, and
//! what a pick writes (p2-modules.md, The chord picker).

use super::*;

/// A chord of `root` and `shape` with `inversion`, spread by the module.
fn chord(root: &str, shape: ChordShape, inversion: Option<u8>) -> ChordEntry {
    ChordEntry::Chord(Chord {
        root: ChordRoot::Name(NoteName::parse(root).unwrap()),
        shape,
        inversion,
        octave_spread: None,
    })
}

/// An empty pattern with `entries` in lane 0, by step.
fn lane(entries: &[(usize, Option<ChordEntry>)]) -> Pattern {
    entries.iter().fold(Pattern::empty(), |pattern, &(step, entry)| {
        pattern.with_chord(0, step, entry).unwrap()
    })
}

/// An empty cell with no chord before it shows "No chord" in the Root
/// list, on its Continue choice, and Shape and Inversion ask for a root
/// first; one after a chord shows Continue, and they say Continue uses the
/// chord before it. The Shape and Inversion lists are inert either way:
/// their box says "Not used", and the reason is apart from it.
#[test]
fn an_empty_cell_continues_and_its_other_lists_are_inert() {
    let pattern = Pattern::empty();
    let root = list_state(ChordField::Root, &pattern, 0, 0, 8, 12);
    assert_eq!((root.current, root.text.as_str(), root.inert), (0, NO_CHORD, None));
    for field in [ChordField::Shape, ChordField::Inversion] {
        let list = list_state(field, &pattern, 0, 0, 8, 12);
        assert_eq!(list.inert, Some(WHY_NO_CHORD));
        assert_eq!(list.text, NOT_USED);
    }
    let after = lane(&[(0, Some(chord("A", ChordShape::Minor, None)))]);
    let root = list_state(ChordField::Root, &after, 0, 3, 8, 12);
    assert_eq!((root.current, root.text.as_str()), (0, "Continue"));
    for field in [ChordField::Shape, ChordField::Inversion] {
        let list = list_state(field, &after, 0, 3, 8, 12);
        assert_eq!((list.inert, list.text.as_str()), (Some(WHY_CONTINUE), NOT_USED));
    }
    // The lane wraps, so a cell before the first chord continues the last.
    let root = list_state(ChordField::Root, &lane(&[(2, Some(ChordEntry::Rest))]), 0, 0, 8, 12);
    assert_eq!(root.text, "Continue");
}

/// A Rest shows Rest in the Root list, and the others say they are not
/// used for Rest.
#[test]
fn a_rest_makes_shape_and_inversion_inert() {
    let pattern = lane(&[(0, Some(ChordEntry::Rest))]);
    let root = list_state(ChordField::Root, &pattern, 0, 0, 8, 12);
    assert_eq!((root.current, root.text.as_str()), (1, "Rest"));
    let shape = list_state(ChordField::Shape, &pattern, 0, 0, 8, 12);
    assert_eq!((shape.inert, shape.text.as_str()), (Some(WHY_REST), NOT_USED));
}

/// The Root list offers Continue, Rest, the twelve names, then one scale
/// step for each note of the scale, and each choice writes its own root.
#[test]
fn the_root_list_counts_the_scale_steps() {
    let list = list_state(ChordField::Root, &Pattern::empty(), 0, 0, 8, 7);
    assert_eq!(list.choices.len(), 2 + 12 + 7);
    assert_eq!(list.choices[..3], ["Continue", "Rest", "C"]);
    assert_eq!(list.choices.last().unwrap(), "Scale step 7");
    assert_eq!(list.writes.len(), list.choices.len());
    assert_eq!(list.writes[2 + 12], Write::Root(ChordRoot::Degree(1)));
}

/// A spelling the list does not offer, A#, shows as written, and the open
/// list highlights the choice of its pitch, Bb.
#[test]
fn a_sharp_shows_as_written_on_its_flat() {
    let pattern = lane(&[(0, Some(chord("A#", ChordShape::Major, None)))]);
    let list = list_state(ChordField::Root, &pattern, 0, 0, 8, 12);
    assert_eq!(list.text, "A#");
    assert_eq!(list.choices[list.current], "Bb");
}

/// A scale step above the scale's count gets a choice of its own at the
/// end, which is the current one.
#[test]
fn a_scale_step_past_the_count_gets_its_own_choice() {
    let entry = ChordEntry::Chord(Chord {
        root: ChordRoot::Degree(9),
        shape: ChordShape::Scale3,
        inversion: None,
        octave_spread: None,
    });
    let list = list_state(ChordField::Root, &lane(&[(0, Some(entry))]), 0, 0, 8, 7);
    assert_eq!(list.current, list.choices.len() - 1);
    assert_eq!(list.text, "Scale step 9");
    assert_eq!(list.writes[list.current], Write::Root(ChordRoot::Degree(9)));
}

/// The Inversion list of a triad offers Module setting and its three
/// positions, and shows the cell's inversion.
#[test]
fn the_inversion_list_follows_the_shape() {
    let pattern = lane(&[(0, Some(chord("A", ChordShape::Minor, Some(1))))]);
    let list = list_state(ChordField::Inversion, &pattern, 0, 0, 8, 12);
    assert_eq!(list.choices.len(), 4);
    assert_eq!(list.writes[list.current], Write::Inversion(Some(1)));
    assert_eq!(list.inert, None);
}

/// A root picked on an empty cell takes the shape and the inversion of the
/// chord before it, so Continue, Rest, then a root keeps the chord's
/// shape.
#[test]
fn a_new_root_takes_the_shape_before_it() {
    let pattern = lane(&[(0, Some(chord("A", ChordShape::Minor, Some(1))))]);
    let root = Write::Root(ChordRoot::Name(NoteName::parse("C").unwrap()));
    assert_eq!(
        picked(root, &pattern, 0, 2, 8),
        Some(Some(chord("C", ChordShape::Minor, Some(1))))
    );
    // With no chord before it, the shape is major and the inversion the
    // module's.
    assert_eq!(
        picked(root, &Pattern::empty(), 0, 2, 8),
        Some(Some(chord("C", ChordShape::Major, None)))
    );
}

/// A root picked on a chord keeps the rest of the chord, its spread too.
#[test]
fn a_new_root_keeps_the_chord() {
    let mut entry = chord("A", ChordShape::Seventh, Some(2));
    if let ChordEntry::Chord(chord) = &mut entry {
        chord.octave_spread = Some(1);
    }
    let pattern = lane(&[(0, Some(entry))]);
    let Some(Some(ChordEntry::Chord(after))) = picked(
        Write::Root(ChordRoot::Name(NoteName::parse("D").unwrap())),
        &pattern,
        0,
        0,
        8,
    ) else {
        panic!("a chord");
    };
    assert_eq!(
        (after.shape, after.inversion, after.octave_spread),
        (ChordShape::Seventh, Some(2), Some(1))
    );
}

/// A smaller shape lowers the inversion to the shape's top.
#[test]
fn a_smaller_shape_lowers_the_inversion() {
    let pattern = lane(&[(0, Some(chord("C", ChordShape::Maj7, Some(3))))]);
    assert_eq!(
        picked(Write::Shape(ChordShape::Major), &pattern, 0, 0, 8),
        Some(Some(chord("C", ChordShape::Major, Some(2))))
    );
}

/// Continue clears the cell; a pick of what the cell holds, and Keep,
/// change nothing; Shape and Inversion change nothing on an empty cell.
#[test]
fn picks_that_change_nothing_are_none() {
    let pattern = lane(&[(0, Some(chord("A", ChordShape::Minor, None)))]);
    assert_eq!(picked(Write::Continue, &pattern, 0, 0, 8), Some(None));
    assert_eq!(picked(Write::Shape(ChordShape::Minor), &pattern, 0, 0, 8), None);
    assert_eq!(picked(Write::Keep, &pattern, 0, 0, 8), None);
    assert_eq!(picked(Write::Shape(ChordShape::Minor), &pattern, 0, 3, 8), None);
    assert_eq!(picked(Write::Continue, &pattern, 0, 3, 8), None);
}

/// A list's screen reader name says its field and the step it edits,
/// counted from 1.
#[test]
fn a_list_names_its_step() {
    assert_eq!(list_name(ChordField::Root, 3), "Root, step 4");
    assert_eq!(list_name(ChordField::Inversion, 0), "Inversion, step 1");
}

/// Every list's choices and writes line up, for each kind of cell.
#[test]
fn choices_and_writes_line_up() {
    let pattern = lane(&[
        (0, Some(chord("A", ChordShape::Minor, Some(1)))),
        (1, Some(ChordEntry::Rest)),
    ]);
    for step in 0..3 {
        for field in ChordField::ALL {
            let list = list_state(field, &pattern, 0, step, 8, 7);
            assert_eq!(list.choices.len(), list.writes.len(), "{field:?} step {step}");
            assert!(list.current < list.choices.len());
        }
    }
}

/// A pick of another field keeps a spelling the list does not offer (A#)
/// and a shape this build does not know.
#[test]
fn a_pick_keeps_what_it_does_not_replace() {
    let sharp = lane(&[(0, Some(chord("A#", ChordShape::Major, None)))]);
    let Some(Some(ChordEntry::Chord(after))) = picked(Write::Shape(ChordShape::Minor), &sharp, 0, 0, 8) else {
        panic!("a chord");
    };
    assert_eq!(after.root, ChordRoot::Name(NoteName::parse("A#").unwrap()));
    let unknown = ChordEntry::Chord(Chord {
        root: ChordRoot::Name(NoteName::parse("C").unwrap()),
        shape: ChordShape::Unknown(0),
        inversion: None,
        octave_spread: None,
    });
    let lanes = vec![kudelma_core::Lane::Chords(vec![Some(unknown)])];
    let (pattern, _) = Pattern::new(lanes, vec!["13sus".to_owned()]);
    let root = Write::Root(ChordRoot::Name(NoteName::parse("D").unwrap()));
    let Some(Some(ChordEntry::Chord(after))) = picked(root, &pattern, 0, 0, 8) else {
        panic!("a chord");
    };
    assert_eq!(after.shape, ChordShape::Unknown(0));
    assert!(pattern.with_chord(0, 0, Some(ChordEntry::Chord(after))).is_some());
}
