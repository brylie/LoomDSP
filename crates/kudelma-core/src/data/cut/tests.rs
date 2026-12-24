use super::*;

/// The words name each thing once, in the singular or the plural.
#[test]
fn a_cut_says_what_it_left_out() {
    let cut = Cut {
        steps: 3,
        limited: 1,
        ..Cut::default()
    };
    assert_eq!(cut.to_string(), "3 steps were left out, 1 value was limited");
    let lanes = Cut {
        lanes: 1,
        ..Cut::default()
    };
    assert_eq!((cut + lanes).lanes, 1);
    let others = Cut {
        short: true,
        changed: 2,
        ..Cut::default()
    };
    assert_eq!(
        others.to_string(),
        "the curve had fewer than 2 points, so the default is used, 2 steps were changed"
    );
    assert_eq!((others + others).changed, 4);
    assert!((others + lanes).short && (lanes + others).short);
    assert_eq!(lanes.to_string(), "1 lane was left out");
    assert!(Cut::default().is_nothing());
    assert!(!lanes.is_nothing());
}

/// Numbers that are not finite end inside the range, and count.
#[test]
fn no_number_leaves_its_range() {
    let mut cut = Cut::default();
    assert_eq!(cut.limit(0.5, 0.0, 1.0), 0.5);
    assert!(cut.is_nothing());
    assert_eq!(cut.limit(f32::NAN, 0.0, 1.0), 0.0);
    assert_eq!(cut.limit(f32::INFINITY, 0.0, 1.0), 1.0);
    assert_eq!(cut.limit(f32::NEG_INFINITY, -1.0, 1.0), -1.0);
    assert_eq!(cut.limit(f32::NAN, 1.0, 4.0), 1.0);
    assert_eq!(cut.limited, 4);
}
