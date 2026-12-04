use super::*;

/// Close enough for cents computed through `log2`.
const CENTS_TOLERANCE: f64 = 1e-9;

/// Each equal division gives `k × 1200 / n` cents for class `k`, as the
/// specification lists, and pitch 0.0 is class 0 of octave 0.
#[test]
fn equal_divisions_give_the_listed_cents() {
    for built_in in BuiltIn::ALL {
        let Some(divisions) = built_in.divisions() else {
            continue;
        };
        let tuning = built_in.tuning();
        assert_eq!(tuning.count(), usize::from(divisions));
        assert_eq!(tuning.period_cents(), 1_200.0);
        for (k, &cents) in tuning.classes().iter().enumerate() {
            let expected = 1_200.0 * k as f64 / f64::from(divisions);
            assert!((cents - expected).abs() < CENTS_TOLERANCE, "{built_in:?} class {k}");
        }
        assert_eq!(tuning.pitch_of(0, 0), 0.0);
    }
    // Values worked out apart from this code, with Python, as 1200 × k / n.
    let nineteen = BuiltIn::Equal19.tuning();
    assert!((nineteen.classes()[11] - 694.736_842_105_263_1).abs() < CENTS_TOLERANCE);
    let fifty_three = BuiltIn::Equal53.tuning();
    assert!((fifty_three.classes()[31] - 701.886_792_452_830_2).abs() < CENTS_TOLERANCE);
}

/// The equal divisions are 5, 7, 12, 17, 19, 22, 24, 31, 41, and 53, and the
/// default is 12.
#[test]
fn the_built_in_equal_divisions_are_the_specified_ones() {
    let divisions: Vec<u8> = BuiltIn::ALL.iter().filter_map(|b| b.divisions()).collect();
    assert_eq!(divisions, [5, 7, 12, 17, 19, 22, 24, 31, 41, 53]);
    assert_eq!(BuiltIn::default().tuning(), Tuning::EQUAL_12);
    assert_eq!(Tuning::default(), Tuning::EQUAL_12);
}

/// The just sets hold the ratios the scale and tuning specification lists,
/// written here as the specification writes them.
#[test]
fn the_just_sets_are_the_specified_ratios() {
    let five = [
        (1, 1),
        (16, 15),
        (9, 8),
        (6, 5),
        (5, 4),
        (4, 3),
        (45, 32),
        (3, 2),
        (8, 5),
        (5, 3),
        (9, 5),
        (15, 8),
    ];
    let seven = [
        (1, 1),
        (15, 14),
        (8, 7),
        (7, 6),
        (5, 4),
        (4, 3),
        (7, 5),
        (3, 2),
        (8, 5),
        (5, 3),
        (7, 4),
        (15, 8),
    ];
    assert_eq!(JUST_5_LIMIT, five);
    assert_eq!(JUST_7_LIMIT, seven);
}

/// The just sets give the cents of their ratios. The known values were
/// worked out apart from this code, with Python's `math.log2`, as
/// `1200 × log2(ratio)`.
#[test]
fn just_sets_give_the_cents_of_their_ratios() {
    let five = BuiltIn::Just5Limit.tuning();
    let seven = BuiltIn::Just7Limit.tuning();
    assert_eq!(five.count(), 12);
    assert_eq!(seven.count(), 12);
    let known = [
        (five, 0, 0.0),
        (five, 1, 111.731_285_269_777_7),    // 16/15
        (five, 4, 386.313_713_864_834_8),    // 5/4
        (five, 6, 590.223_715_595_609_6),    // 45/32
        (five, 7, 701.955_000_865_387_4),    // 3/2
        (five, 11, 1_088.268_714_730_222_2), // 15/8
        (seven, 2, 231.174_093_530_875),     // 8/7
        (seven, 3, 266.870_905_603_737_6),   // 7/6
        (seven, 6, 582.512_192_604_29),      // 7/5
        (seven, 10, 968.825_906_469_124_9),  // 7/4
    ];
    for (tuning, class, cents) in known {
        assert!(
            (tuning.classes()[class] - cents).abs() < CENTS_TOLERANCE,
            "class {class}"
        );
    }
    for (built_in, ratios) in [
        (BuiltIn::Just5Limit, &JUST_5_LIMIT),
        (BuiltIn::Just7Limit, &JUST_7_LIMIT),
    ] {
        let tuning = built_in.tuning();
        assert_ne!(tuning, Tuning::EQUAL_12, "{built_in:?} fell back to the default");
        for (k, &(num, den)) in ratios.iter().enumerate() {
            let expected = cents(f64::from(num) / f64::from(den));
            assert!((tuning.classes()[k] - expected).abs() < CENTS_TOLERANCE);
        }
    }
}

/// A class past the last carries into the next octave, a negative octave
/// goes down, and pitch is `(octave × period + cents) / 12000`.
#[test]
fn pitch_counts_octaves_from_class_0_of_octave_0() {
    let twelve = Tuning::EQUAL_12;
    assert_eq!(twelve.pitch_of(0, 1), 0.1);
    assert_eq!(twelve.pitch_of(0, -1), -0.1);
    assert_eq!(twelve.pitch_of(12, 0), twelve.pitch_of(0, 1));
    assert_eq!(twelve.pitch_of(25, -1), twelve.pitch_of(1, 1));
    assert!((twelve.pitch_of(7, 0) - 700.0 / 12_000.0).abs() < 1e-7);
    assert!((twelve.pitch_of(9, -1) - (-300.0 / 12_000.0)).abs() < 1e-7);

    // A tuning whose period is not an octave: the classes repeat at 1,902
    // cents, about a just twelfth (3/1).
    let tritave = Tuning::equal(13, 1_902.0).unwrap();
    assert!((tritave.cents_of(0, 1) - 1_902.0).abs() < CENTS_TOLERANCE);
    assert!((tritave.cents_of(13, 0) - 1_902.0).abs() < CENTS_TOLERANCE);
}

/// `cents` and `pitch_of_cents` agree with their definitions.
#[test]
fn cents_and_pitch_convert() {
    assert!((cents(2.0) - 1_200.0).abs() < CENTS_TOLERANCE);
    assert!((cents(4.0) - 2_400.0).abs() < CENTS_TOLERANCE);
    assert!((cents(0.5) + 1_200.0).abs() < CENTS_TOLERANCE);
    assert_eq!(pitch_of_cents(1_200.0), 0.1);
    assert_eq!(pitch_of_cents(0.0), 0.0);
}

/// Equal divisions outside 1 to 64, or with a period that is not finite and
/// above 0, are refused; 1 and 64 are accepted.
#[test]
fn equal_refuses_what_it_cannot_hold() {
    assert!(Tuning::equal(0, 1_200.0).is_none());
    assert!(Tuning::equal(65, 1_200.0).is_none());
    assert!(Tuning::equal(12, 0.0).is_none());
    assert!(Tuning::equal(12, -1_200.0).is_none());
    assert!(Tuning::equal(12, f64::NAN).is_none());
    assert!(Tuning::equal(12, f64::INFINITY).is_none());
    assert!(Tuning::equal(12, 1e308).is_none(), "the top class would be infinite");
    assert!(Tuning::equal(12, f64::MAX).is_none());
    assert_eq!(Tuning::equal(1, f64::MAX).unwrap().classes(), [0.0]);
    assert_eq!(Tuning::equal(1, 1_200.0).unwrap().count(), 1);
    assert_eq!(Tuning::equal(64, 1_200.0).unwrap().count(), 64);
}

/// A table of cents must start at 0, rise, stay finite, end under the period,
/// and hold 1 to 64 classes.
#[test]
fn from_cents_refuses_a_table_that_does_not_rise_from_0() {
    assert!(Tuning::from_cents(&[0.0, 200.0, 700.0], 1_200.0).is_some());
    assert!(Tuning::from_cents(&[], 1_200.0).is_none());
    assert!(Tuning::from_cents(&[10.0, 200.0], 1_200.0).is_none());
    assert!(Tuning::from_cents(&[0.0, 200.0, 200.0], 1_200.0).is_none());
    assert!(Tuning::from_cents(&[0.0, 700.0, 200.0], 1_200.0).is_none());
    assert!(Tuning::from_cents(&[0.0, f64::NAN], 1_200.0).is_none());
    assert!(Tuning::from_cents(&[0.0, f64::INFINITY], 1_200.0).is_none());
    assert!(Tuning::from_cents(&[0.0, 1_200.0], 1_200.0).is_none());
    assert!(Tuning::from_cents(&[0.0], f64::NAN).is_none());
    let too_many: Vec<f64> = (0..65).map(f64::from).collect();
    assert!(Tuning::from_cents(&too_many, 1_200.0).is_none());
    assert_eq!(Tuning::from_cents(&too_many[..64], 1_200.0).unwrap().count(), 64);
}

/// A just set must start at 1/1, rise, stay under 2/1, and have no zero part.
#[test]
fn just_refuses_ratios_it_cannot_use() {
    assert!(Tuning::just(&[(1, 1), (3, 2)]).is_some());
    assert!(Tuning::just(&[]).is_none());
    assert!(Tuning::just(&[(9, 8), (3, 2)]).is_none());
    assert!(Tuning::just(&[(1, 1), (3, 2), (5, 4)]).is_none());
    assert!(Tuning::just(&[(1, 1), (2, 1)]).is_none());
    assert!(Tuning::just(&[(1, 1), (0, 2)]).is_none());
    assert!(Tuning::just(&[(1, 1), (3, 0)]).is_none());
}
