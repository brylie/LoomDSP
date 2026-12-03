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
