use super::*;

/// C major's classes in a 12-note tuning.
const MAJOR: [usize; 7] = [0, 2, 4, 5, 7, 9, 11];

/// Step `n` of a scale over 12 classes, as a class and an octave.
fn step12(scale: Scale, n: i32) -> (usize, i32) {
    scale.step(n, 12).unwrap()
}

/// In C major, the steps are C D E F G A B, then C an octave up; step −1 is
/// the B below.
#[test]
fn steps_count_up_from_the_root() {
    let c_major = Scale::from_classes(0, &MAJOR);
    let classes: Vec<usize> = (0..7).map(|n| step12(c_major, n).0).collect();
    assert_eq!(classes, MAJOR);
    assert!((0..7).all(|n| step12(c_major, n).1 == 0));
    assert_eq!(step12(c_major, 7), (0, 1));
    assert_eq!(step12(c_major, 13), (11, 1));
    assert_eq!(step12(c_major, -1), (11, -1));
    assert_eq!(step12(c_major, -7), (0, -1));
}

/// A minor holds C major's classes with root A: step 0 is A, step 2 is the C
/// above it, in octave 1, and step −1 is the G below A, in octave 0.
#[test]
fn a_class_below_the_root_is_reached_going_round() {
    let a_minor = Scale::from_classes(9, &MAJOR);
    assert_eq!(step12(a_minor, 0), (9, 0));
    assert_eq!(step12(a_minor, 1), (11, 0));
    assert_eq!(step12(a_minor, 2), (0, 1));
    assert_eq!(step12(a_minor, 6), (7, 1));
    assert_eq!(step12(a_minor, 7), (9, 1));
    assert_eq!(step12(a_minor, -1), (7, 0));
}

/// With the root not in the scale, step 0 is the first class in at or below
/// it, going round; a class above the root reached that way is in octave −1.
#[test]
fn a_root_out_of_the_scale_starts_at_the_class_in_below_it() {
    let scale = Scale::from_classes(1, &MAJOR);
    assert_eq!(step12(scale, 0), (0, 0));
    assert_eq!(step12(scale, 1), (2, 0));
    assert_eq!(step12(scale, 6), (11, 0));
    assert_eq!(step12(scale, -1), (11, -1));

    let high = Scale::from_classes(1, &[5, 7]);
    assert_eq!(step12(high, 0), (7, -1));
    assert_eq!(step12(high, 1), (5, 0));
    assert_eq!(step12(high, 2), (7, 0));
}

/// Chord's examples in its specification (P2 modules, Resolving a chord,
/// item 3): in C major, Bb with `scale3` counts from A, giving C and E above
/// Bb, and C# with `scale7` counts from C, giving E, G, and B. A chord's
/// root is the count's root, and the root keeps its own pitch.
#[test]
fn chord_roots_outside_the_scale_count_from_the_note_below() {
    let from_b_flat = Scale::from_classes(10, &MAJOR);
    let steps: Vec<_> = [0, 2, 4].map(|n| step12(from_b_flat, n)).to_vec();
    assert_eq!(steps, [(9, 0), (0, 1), (4, 1)], "A, then C and E above Bb");

    let from_c_sharp = Scale::from_classes(1, &MAJOR);
    let steps: Vec<_> = [0, 2, 4, 6].map(|n| step12(from_c_sharp, n)).to_vec();
    assert_eq!(steps, [(0, 0), (4, 0), (7, 0), (11, 0)], "C, then E, G, and B");
}

/// A step number from a huge cable value never overflows the octave.
#[test]
fn the_octave_saturates_at_the_ends_of_i32() {
    let one_above_the_root = Scale::from_classes(1, &[7]);
    assert_eq!(one_above_the_root.step(i32::MIN, 12), Some((7, i32::MIN)));
    assert_eq!(one_above_the_root.step(i32::MAX, 12), Some((7, i32::MAX - 1)));
    let c_major = Scale::from_classes(0, &MAJOR);
    assert_eq!(
        c_major.step(i32::MAX, 12).map(|(class, _)| class),
        Some(MAJOR[(i32::MAX % 7) as usize])
    );
    assert!(c_major.step(i32::MIN, 12).is_some());
}

/// The bits from the tuning's count up are ignored, the root is held under
/// the count, and an empty scale has no steps.
#[test]
fn a_scale_fits_its_tuning() {
    let wide = Scale::from_classes(20, &[0, 3, 12, 18, 40]);
    assert_eq!(wide.notes(64), 5);
    assert_eq!(wide.notes(19), 4);
    assert_eq!(wide.notes(12), 2);
    assert_eq!(wide.fit(12).root(), 11);
    assert_eq!(wide.fit(12).bits(), 0b1001);
    // In 12 classes, the root reads as 11, so step 0 is class 3 below it.
    assert_eq!(wide.step(0, 12), Some((3, 0)));

    assert_eq!(Scale::new(0, 0).step(0, 12), None);
    assert_eq!(Scale::from_classes(0, &[13]).step(0, 12), None);
    assert_eq!(Scale::CHROMATIC.step(0, 0), None);
    assert_eq!(Scale::CHROMATIC.notes(0), 0);
    assert_eq!(Scale::CHROMATIC.notes(100), 64);
}

/// The chromatic scale steps through every class of any tuning.
#[test]
fn chromatic_steps_through_every_class() {
    for count in [1, 5, 12, 19, 53, 64] {
        for n in 0..count as i32 {
            assert_eq!(Scale::CHROMATIC.step(n, count), Some((n as usize, 0)));
        }
        assert_eq!(Scale::CHROMATIC.step(count as i32, count), Some((0, 1)));
    }
    assert_eq!(Scale::default(), Scale::CHROMATIC);
}

/// A class past 63 is never in, and a root past 63 is read as 63.
#[test]
fn classes_past_63_are_left_out() {
    let scale = Scale::from_classes(200, &[0, 63, 64, 1_000, 63]);
    assert_eq!(scale.root(), 63);
    assert_eq!(scale.bits(), 1 | (1 << 63));
    assert!(scale.contains(63));
    assert!(!scale.contains(64));
    assert!(!scale.contains(usize::MAX));
}

/// A set holds 1 to 8 scales, and an index past the last gives the last.
#[test]
fn a_set_holds_one_to_eight_scales() {
    let c = Scale::from_classes(0, &MAJOR);
    let a = Scale::from_classes(9, &MAJOR);
    let set = ScaleSet::new(&[c, a]).unwrap();
    assert_eq!(set.count(), 2);
    assert_eq!(set.scales(), [c, a]);
    assert_eq!(set.get(0), c);
    assert_eq!(set.get(1), a);
    assert_eq!(set.get(7), a);
    assert_eq!(set.get(usize::MAX), a);

    assert!(ScaleSet::new(&[]).is_none());
    assert!(ScaleSet::new(&[c; 9]).is_none());
    assert_eq!(ScaleSet::new(&[c; 8]).unwrap().count(), 8);

    let default = ScaleSet::default();
    assert_eq!(default.count(), 1);
    assert_eq!(default.get(3), Scale::CHROMATIC);
}
