use super::*;

/// A name keeps its spelling, and names that sound alike share a class.
#[test]
fn a_name_keeps_its_spelling() {
    for (text, class) in [
        ("C", 0),
        ("C#", 1),
        ("Db", 1),
        ("E#", 5),
        ("Fb", 4),
        ("B", 11),
        ("Cb", 11),
        ("B#", 0),
        ("Bb", 10),
        ("A", 9),
    ] {
        let name = NoteName::parse(text).unwrap();
        assert_eq!(name.to_string(), text);
        assert_eq!(name.class(), class, "{text}");
    }
    for text in ["", "H", "c", "C##", "Bbb", "C ", "é", "#"] {
        assert_eq!(NoteName::parse(text), None, "{text}");
    }
}

/// Every shape has the name and the notes that the specification lists.
#[test]
fn shapes_have_their_names_and_notes() {
    let listed: [(&str, &[u8]); 12] = [
        ("major", &[0, 4, 7]),
        ("minor", &[0, 3, 7]),
        ("dim", &[0, 3, 6]),
        ("aug", &[0, 4, 8]),
        ("sus2", &[0, 2, 7]),
        ("sus4", &[0, 5, 7]),
        ("7", &[0, 4, 7, 10]),
        ("maj7", &[0, 4, 7, 11]),
        ("min7", &[0, 3, 7, 10]),
        ("dim7", &[0, 3, 6, 9]),
        ("min7b5", &[0, 3, 6, 10]),
        ("6", &[0, 4, 7, 9]),
    ];
    for (name, semitones) in listed {
        let shape = ChordShape::parse(name).unwrap();
        assert_eq!(shape.name(), Some(name));
        assert_eq!(shape.semitones(), semitones);
        assert_eq!(shape.notes(), Some(semitones.len()));
    }
    for (name, notes) in [("scale3", 3), ("scale7", 4)] {
        let shape = ChordShape::parse(name).unwrap();
        assert_eq!((shape.name(), shape.notes()), (Some(name), Some(notes)));
        assert!(shape.semitones().is_empty());
    }
    assert_eq!(ChordShape::parse("Major"), None);
    assert_eq!(ChordShape::Unknown(0).name(), None);
    assert_eq!(ChordShape::Unknown(0).notes(), None);
}

/// Degrees, inversions, and spreads end in their range. What a shape this
/// build does not know allows is not guessed.
#[test]
fn numbers_are_limited() {
    let chord = Chord {
        root: ChordRoot::Degree(0),
        shape: ChordShape::Major,
        inversion: Some(3),
        octave_spread: Some(9),
    };
    let mut cut = Cut::default();
    let limited = chord.limited(&mut cut);
    assert_eq!(limited.root, ChordRoot::Degree(1));
    assert_eq!((limited.inversion, limited.octave_spread), (Some(2), Some(3)));
    assert_eq!(cut.limited, 3);
    let unknown = Chord {
        root: ChordRoot::Degree(200),
        shape: ChordShape::Unknown(0),
        inversion: Some(9),
        octave_spread: None,
    };
    let limited = unknown.limited(&mut cut);
    assert_eq!(limited.root, ChordRoot::Degree(64));
    assert_eq!((limited.inversion, limited.octave_spread), (Some(9), None));
}

/// Every shape this build knows maps to music theory's shape with the same
/// notes, so the interval tables exist once; an unknown name maps to none.
#[test]
fn every_known_shape_maps_to_theory() {
    for &(shape, name, _) in &ChordShape::KNOWN {
        let theory = shape.theory().unwrap_or_else(|| panic!("{name}"));
        match theory {
            Shape::Intervals(semitones) => assert_eq!(semitones, shape.semitones(), "{name}"),
            Shape::ScaleStack { notes } => assert_eq!(Some(usize::from(notes)), shape.notes(), "{name}"),
        }
    }
    assert_eq!(ChordShape::Unknown(0).theory(), None);
    let bb = ChordRoot::Name(NoteName::parse("Bb").unwrap());
    assert_eq!(bb.theory(), Some(Root::Name { semitone: 10 }));
    assert_eq!(ChordRoot::Degree(5).theory(), Some(Root::Degree(5)));
    assert_eq!(ChordRoot::Unknown(0).theory(), None);
}

/// A new shape lowers the inversion to its highest when it has fewer notes,
/// keeps it otherwise, and never raises it; Module setting and a shape this
/// build does not know keep theirs.
#[test]
fn a_new_shape_lowers_the_inversion_to_fit() {
    let g7 = Chord {
        root: ChordRoot::Name(NoteName::parse("G").unwrap()),
        shape: ChordShape::Seventh,
        inversion: Some(3),
        octave_spread: Some(1),
    };
    let triad = g7.with_shape(ChordShape::Major);
    assert_eq!((triad.shape, triad.inversion), (ChordShape::Major, Some(2)));
    assert_eq!(
        (triad.root, triad.octave_spread),
        (g7.root, Some(1)),
        "the rest is kept"
    );
    assert_eq!(triad.with_shape(ChordShape::Maj7).inversion, Some(2), "never raised");
    assert_eq!(g7.with_shape(ChordShape::Scale7).inversion, Some(3), "4 notes hold it");
    let setting = Chord { inversion: None, ..g7 };
    assert_eq!(setting.with_shape(ChordShape::Major).inversion, None);
    assert_eq!(g7.with_shape(ChordShape::Unknown(0)).inversion, Some(3));
}
