use super::*;

/// A note with nothing out of range.
const NOTE: Note = Note {
    pitch: 0.1,
    start: 1.0,
    length: 0.5,
    velocity: 0.8,
    chance: 1.0,
};

/// A clip keeps its notes in the order they are given, and what fits is as it
/// was.
#[test]
fn a_clip_keeps_its_order() {
    let notes = vec![Note { start: 3.0, ..NOTE }, NOTE, NOTE, Note { pitch: -0.5, ..NOTE }];
    let (clip, cut) = Notes::new(notes.clone());
    assert!(cut.is_nothing());
    assert_eq!(clip.notes(), notes);
    assert_eq!(Notes::new(Vec::new()).0, Notes::empty());
}

/// The first 1,024 notes are kept, and the rest are counted.
#[test]
fn a_clip_holds_so_many_notes() {
    let notes: Vec<Note> = (0..Notes::MAX_NOTES + 3)
        .map(|index| Note {
            start: index as f32,
            ..NOTE
        })
        .collect();
    let (clip, cut) = Notes::new(notes.clone());
    assert_eq!(clip.notes(), &notes[..Notes::MAX_NOTES]);
    assert_eq!(cut.to_string(), "3 notes were left out");
}

/// Every number is moved into its range, and what is not a number becomes 0.
#[test]
fn numbers_are_limited() {
    let wild = Note {
        pitch: f32::INFINITY,
        start: -1.0,
        length: -0.5,
        velocity: 1.5,
        chance: -0.1,
    };
    let (clip, cut) = Notes::new(vec![wild]);
    let limited = Note {
        pitch: 1000.0,
        start: 0.0,
        length: 0.0,
        velocity: 1.0,
        chance: 0.0,
    };
    assert_eq!(clip.notes(), [limited]);
    assert_eq!(cut.to_string(), "5 values were limited");
    let nan = f32::NAN;
    let (clip, _) = Notes::new(vec![Note {
        pitch: nan,
        start: nan,
        length: f32::INFINITY,
        velocity: nan,
        chance: nan,
    }]);
    let Note { length, .. } = clip.notes()[0];
    assert!(length.is_finite());
    let zero = Note {
        pitch: 0.0,
        start: 0.0,
        length,
        velocity: 0.0,
        chance: 0.0,
    };
    assert_eq!(clip.notes(), [zero]);
}
