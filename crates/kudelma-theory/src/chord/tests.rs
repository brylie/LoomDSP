use super::*;
use crate::scale::Scale;
use crate::tuning::Tuning;

/// C major's classes in a 12-note tuning.
const MAJOR_SCALE: [usize; 7] = [0, 2, 4, 5, 7, 9, 11];

/// C major, rooted on C.
fn c_major_scale() -> Scale {
    Scale::from_classes(0, &MAJOR_SCALE)
}

/// A note as a class and an octave.
type Placed = (usize, i32);

/// The name root `semitone` above C.
fn name(semitone: u8) -> Root {
    Root::Name { semitone }
}

/// A voicing with only `inversion` and `spread` set.
fn voiced(inversion: u8, spread: u8) -> Voicing {
    Voicing {
        octave: 0,
        inversion,
        spread,
        ..Voicing::default()
    }
}

/// The pitches of `notes` (class, octave) in `tuning`, from the highest, as
/// [`resolve`] gives them.
fn expected(tuning: &Tuning, notes: &[(usize, i32)]) -> Vec<f32> {
    let mut pitches: Vec<f32> = notes.iter().map(|&(c, o)| tuning.pitch_of(c, o)).collect();
    pitches.sort_by(|a, b| b.total_cmp(a));
    pitches
}

/// The pitches of a chord in 12 equal divisions and C major.
fn in_c(root: Root, shape: Shape, voicing: Voicing) -> Vec<f32> {
    resolve(root, shape, voicing, &Tuning::EQUAL_12, c_major_scale())
        .as_slice()
        .to_vec()
}

/// A C major triad in root position is C4 E4 G4, given from the highest.
#[test]
fn c_major_is_c_e_g_from_the_highest() {
    let pitches = in_c(name(0), Shape::Intervals(intervals::MAJOR), Voicing::default());
    assert_eq!(pitches, expected(&Tuning::EQUAL_12, &[(0, 0), (4, 0), (7, 0)]));
    assert!(pitches.windows(2).all(|pair| pair[0] > pair[1]), "highest first");
}

/// In C major, Bb with a scale triad is Bb, C, E, counted from A; C# with a
/// scale seventh is C#, E, G, B, counted from C. The root keeps its own note.
#[test]
fn a_scale_stack_counts_from_the_scale_note_below() {
    let t = Tuning::EQUAL_12;
    let triad = Shape::ScaleStack { notes: 3 };
    let seventh = Shape::ScaleStack { notes: 4 };
    assert_eq!(
        in_c(name(10), triad, Voicing::default()),
        expected(&t, &[(10, 0), (0, 1), (4, 1)])
    );
    assert_eq!(
        in_c(name(1), seventh, Voicing::default()),
        expected(&t, &[(1, 0), (4, 0), (7, 0), (11, 0)])
    );
    // A degree: G, B, D, F in C major.
    assert_eq!(
        in_c(Root::Degree(5), seventh, Voicing::default()),
        expected(&t, &[(7, 0), (11, 0), (2, 1), (5, 1)])
    );
}

/// Inversion 1 on C major is E4 G4 C5, and an inversion past the notes is
/// limited to one less than them.
#[test]
fn inversion_moves_the_lowest_notes_up() {
    let t = Tuning::EQUAL_12;
    let major = Shape::Intervals(intervals::MAJOR);
    assert_eq!(
        in_c(name(0), major, voiced(1, 0)),
        expected(&t, &[(4, 0), (7, 0), (0, 1)])
    );
    assert_eq!(
        in_c(name(0), major, voiced(2, 0)),
        expected(&t, &[(7, 0), (0, 1), (4, 1)])
    );
    assert_eq!(in_c(name(0), major, voiced(9, 0)), in_c(name(0), major, voiced(2, 0)));
}

/// Spread 0 to 3 on C major and C dominant 7 gives the specification's table.
#[test]
fn spread_gives_the_table() {
    let t = Tuning::EQUAL_12;
    let major = Shape::Intervals(intervals::MAJOR);
    let seventh = Shape::Intervals(intervals::SEVENTH);
    let table: [(Shape, u8, &[Placed]); 8] = [
        (major, 0, &[(0, 0), (4, 0), (7, 0)]),
        (major, 1, &[(0, 0), (7, 0), (4, 1)]),
        (major, 2, &[(0, 0), (4, 1), (7, 1)]),
        (major, 3, &[(0, 0), (4, 2), (7, 2)]),
        (seventh, 0, &[(0, 0), (4, 0), (7, 0), (10, 0)]),
        (seventh, 1, &[(0, 0), (7, 0), (4, 1), (10, 1)]),
        (seventh, 2, &[(0, 0), (7, 0), (4, 1), (10, 2)]),
        (seventh, 3, &[(0, 0), (4, 1), (7, 1), (10, 3)]),
    ];
    for (shape, spread, notes) in table {
        assert_eq!(
            in_c(name(0), shape, voiced(0, spread)),
            expected(&t, notes),
            "{shape:?} spread {spread}"
        );
    }
}

/// In 19 equal divisions, each note of C major is the class nearest its
/// 12-note pitch: classes 0, 6, and 11.
#[test]
fn other_tunings_take_the_nearest_class() {
    let t = Tuning::equal(19, 1_200.0).unwrap();
    let pitches = resolve(
        name(0),
        Shape::Intervals(intervals::MAJOR),
        Voicing::default(),
        &t,
        Scale::CHROMATIC,
    );
    assert_eq!(pitches.as_slice(), expected(&t, &[(0, 0), (6, 0), (11, 0)]));
}

/// A name root in 19 equal divisions moves to its nearest class first, and a
/// scale stack counts from there: D is class 3.
#[test]
fn a_name_root_snaps_before_a_scale_stack_counts() {
    let t = Tuning::equal(19, 1_200.0).unwrap();
    let scale = Scale::from_classes(0, &[0, 3, 6, 8, 11, 14, 17]);
    let pitches = resolve(name(2), Shape::ScaleStack { notes: 3 }, Voicing::default(), &t, scale);
    assert_eq!(pitches.as_slice(), expected(&t, &[(3, 0), (8, 0), (14, 0)]));
}

/// A degree counts with [`Scale::step`]: when the scale's root is not in, step
/// 1 is the class in at or below it, here G below C. Its interval shape adds
/// to that class's cents.
#[test]
fn a_degree_counts_with_the_shared_rule() {
    let t = Tuning::EQUAL_12;
    let scale = Scale::from_classes(0, &[2, 4, 7]);
    let pitches = resolve(
        Root::Degree(1),
        Shape::Intervals(intervals::MAJOR),
        Voicing::default(),
        &t,
        scale,
    );
    assert_eq!(pitches.as_slice(), expected(&t, &[(7, -1), (11, -1), (2, 0)]));
    // Past the scale's last note, the count goes on in the next octave.
    assert_eq!(
        in_c(Root::Degree(8), Shape::Intervals(intervals::MAJOR), Voicing::default()),
        expected(&t, &[(0, 1), (4, 1), (7, 1)])
    );
    // A scale with no class in counts as chromatic: degree 3 is D.
    let empty = resolve(
        Root::Degree(3),
        Shape::Intervals(intervals::MAJOR),
        Voicing::default(),
        &t,
        Scale::new(0, 0),
    );
    assert_eq!(empty.as_slice(), expected(&t, &[(2, 0), (6, 0), (9, 0)]));
}

/// A degree's interval shape adds to its class's own cents, not to a 12-note
/// pitch near it. In 19 equal divisions, class 4 is 252.6 cents; a major
/// triad on it is 252.6, 652.6, and 952.6 cents, the classes 4, 10, and 15.
/// From the nearest semitone, 300 cents, it would be classes 5, 11, and 16.
#[test]
fn a_degree_adds_its_intervals_to_its_class() {
    let t = Tuning::equal(19, 1_200.0).unwrap();
    let scale = Scale::from_classes(0, &[0, 4, 10]);
    let pitches = resolve(
        Root::Degree(2),
        Shape::Intervals(intervals::MAJOR),
        Voicing::default(),
        &t,
        scale,
    );
    assert_eq!(pitches.as_slice(), expected(&t, &[(4, 0), (10, 0), (15, 0)]));
}

/// `octave` moves every note by whole periods of the tuning, which need not
/// be 1,200 cents.
#[test]
fn octave_moves_by_the_period() {
    let t = Tuning::equal(13, 1_901.955).unwrap();
    let voicing = Voicing {
        octave: 1,
        ..Voicing::default()
    };
    let up = resolve(
        name(0),
        Shape::Intervals(intervals::MAJOR),
        voicing,
        &t,
        Scale::CHROMATIC,
    );
    let home = resolve(
        name(0),
        Shape::Intervals(intervals::MAJOR),
        Voicing::default(),
        &t,
        Scale::CHROMATIC,
    );
    let period = (1_901.955 / 12_000.0) as f32;
    for (up, home) in up.as_slice().iter().zip(home.as_slice()) {
        assert!((up - home - period).abs() < 1e-6, "{up} {home}");
    }
    assert_eq!(*home.as_slice().last().unwrap(), t.pitch_of(0, 0));
}

/// A note above pitch 0.5 moves down by whole periods, and one below −0.5 up,
/// so every note stays a note of the chord.
#[test]
fn notes_fold_into_the_pitch_range() {
    let t = Tuning::EQUAL_12;
    let high = Voicing {
        octave: 4,
        inversion: 0,
        spread: 3,
        ..Voicing::default()
    };
    let pitches = in_c(name(0), Shape::Intervals(intervals::MAJOR), high);
    assert_eq!(pitches, expected(&t, &[(0, 4), (4, 4), (7, 4)]));
    assert!(pitches.iter().all(|p| (-0.5..=0.5).contains(p)));
    let low = Voicing {
        octave: -6,
        ..Voicing::default()
    };
    let pitches = in_c(name(0), Shape::Intervals(intervals::MAJOR), low);
    assert_eq!(pitches, expected(&t, &[(0, -5), (4, -5), (7, -5)]));
}

/// A huge finite root, up or down, still folds every note into the pitch
/// range, as a root one period from 0 at the same place does: no octave count
/// saturates and leaves a note far outside it.
#[test]
fn a_huge_root_folds_into_the_pitch_range() {
    let t = Tuning::EQUAL_12;
    let major = Shape::Intervals(intervals::MAJOR);
    for root in [1.0e9_f32, -1.0e9, f32::MAX, -f32::MAX] {
        let pitches = resolve_from_pitch(root, major, Voicing::default(), &t);
        assert_eq!(pitches.as_slice().len(), 3, "{root}: {pitches:?}");
        assert!(
            pitches
                .as_slice()
                .iter()
                .all(|p| p.is_finite() && (-0.5..=0.5).contains(p)),
            "{root}: {pitches:?}"
        );
    }
    // 1e9 is a whole number of periods from 0 (1e9 × 10 octaves), so its
    // chord is C major folded, as on pitch 0.
    let far = resolve_from_pitch(1.0e9, major, Voicing::default(), &t);
    let home = resolve_from_pitch(0.0, major, Voicing::default(), &t);
    assert_eq!(far, home);
}

/// Two notes on one pitch sound once: `scale7` over a scale of only C and G
/// at `octave` 4 gives C8 C9 C9 C9, which merges to C8 C9; and a sus2 in
/// three equal divisions puts its second on its root.
#[test]
fn equal_pitches_merge() {
    let t = Tuning::EQUAL_12;
    let c_and_g = Scale::from_classes(0, &[0, 7]);
    let voicing = Voicing {
        octave: 4,
        ..Voicing::default()
    };
    let pitches = resolve(name(0), Shape::ScaleStack { notes: 4 }, voicing, &t, c_and_g);
    assert_eq!(pitches.as_slice(), expected(&t, &[(0, 4), (0, 5)]));
    let three = Tuning::equal(3, 1_200.0).unwrap();
    let sus2 = resolve(
        name(0),
        Shape::Intervals(intervals::SUS2),
        Voicing::default(),
        &three,
        Scale::CHROMATIC,
    );
    assert_eq!(sus2.as_slice(), expected(&three, &[(0, 0), (2, 0)]));
}

/// No input panics: empty and long interval lists, stacks of 0 and 9 notes, a
/// degree of 0, the extremes of the octave and the spread.
#[test]
fn every_input_gives_an_answer() {
    let t = Tuning::EQUAL_12;
    let none = in_c(name(0), Shape::Intervals(&[]), Voicing::default());
    assert!(none.is_empty());
    assert_eq!(
        in_c(name(0), Shape::Intervals(&[0]), voiced(3, 3)),
        expected(&t, &[(0, 0)])
    );
    let long = in_c(name(0), Shape::Intervals(&[0, 2, 4, 5, 7, 9]), Voicing::default());
    assert_eq!(long, expected(&t, &[(0, 0), (2, 0), (4, 0), (5, 0)]));
    assert!(in_c(name(0), Shape::ScaleStack { notes: 0 }, Voicing::default()).is_empty());
    assert_eq!(
        in_c(name(0), Shape::ScaleStack { notes: 9 }, Voicing::default()).len(),
        MAX_NOTES
    );
    assert_eq!(
        in_c(Root::Degree(0), Shape::Intervals(intervals::MAJOR), Voicing::default()).len(),
        3
    );
    for octave in [i8::MIN, i8::MAX] {
        let voicing = Voicing {
            octave,
            inversion: u8::MAX,
            spread: u8::MAX,
            ..Voicing::default()
        };
        let pitches = in_c(name(11), Shape::Intervals(intervals::MAJ7), voicing);
        assert!(pitches.iter().all(|p| (-0.5..=0.5).contains(p)), "{pitches:?}");
    }
}

/// Every interval shape has at most four notes, from its root upward.
#[test]
fn every_interval_shape_fits() {
    for shape in intervals::ALL {
        assert!(shape.len() <= MAX_NOTES && shape.first() == Some(&0));
        assert!(shape.windows(2).all(|pair| pair[0] < pair[1]), "{shape:?}");
    }
}

/// With a period wider than the pitch span (30,000 cents here), a note that
/// no whole-period move can put inside −0.5 to 0.5 takes the place nearest
/// it: 40,000 cents goes to 10,000, not −20,000; −20,000 goes to 10,000; and
/// 20,000 goes to −10,000. Places 4,000 cents out on each side are a tie, so
/// the note moves the fewer periods.
#[test]
fn a_wide_period_folds_to_the_nearest_place() {
    let t = Tuning::equal(3, 30_000.0).unwrap();
    let folded = |class, octave| {
        let mut note = Note { class, octave };
        fold_by(&mut note, 0.0, &t);
        note.cents(&t)
    };
    assert_eq!(folded(1, 1), 10_000.0);
    assert_eq!(folded(1, -1), 10_000.0);
    assert_eq!(folded(2, 0), -10_000.0);
    assert_eq!(folded(1, 0), 10_000.0);
    let tie = Tuning::equal(2, 20_000.0).unwrap();
    let mut note = Note { class: 1, octave: 0 };
    fold_by(&mut note, 0.0, &tie);
    assert_eq!(note.octave, 0, "a tie keeps the note where it is");
}
