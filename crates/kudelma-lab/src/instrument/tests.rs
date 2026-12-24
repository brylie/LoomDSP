//! The catalogue's rules, and how controls move.

use super::*;

/// Every name can be written in a scene file and is used once, every default
/// is in range, and every instrument names its source with a year.
#[test]
fn the_catalogue_is_well_formed() {
    let plain = |id: &str| {
        id.chars().all(|c| c.is_ascii_lowercase() || c == '-')
            && !["instrument", "seconds", "level", "lfo", "random", "note"].contains(&id)
    };
    for (i, entry) in catalogue().iter().enumerate() {
        assert!(plain(entry.id), "{}", entry.id);
        assert_eq!(find(entry.id), Some(i), "{} is used twice", entry.id);
        assert!(
            entry.source.contains("19") || entry.source.contains("20"),
            "{} names no year",
            entry.id
        );
        assert!(!entry.controls.is_empty());
        for (k, control) in entry.controls.iter().enumerate() {
            assert!(plain(control.id), "{}", control.id);
            assert!(entry.controls[..k].iter().all(|other| other.id != control.id));
            assert_eq!(control.hold(control.default), control.default, "{}", control.id);
            assert!(control.scale != Scale::Ratio || control.min > 0.0);
        }
    }
    assert_eq!(find("theremin"), None);
}

/// The lab holds at least one real algorithm beside its sketches.
#[test]
fn one_instrument_is_a_real_algorithm() {
    assert!(catalogue().iter().any(|entry| !entry.sketch));
}

/// A linear control moves in steps, a ratio control in ratios, and a choice
/// lands on a whole number. None leaves its range.
#[test]
fn controls_move_by_their_scale() {
    let linear = Control::new("a", "A", "", [-1.0, 1.0], 0.0);
    assert_eq!(linear.at(0.5), 0.0);
    assert_eq!(linear.moved(0.5, 0.5), 1.0);
    let ratio = Control::new("b", "B", "", [1.0, 100.0], 1.0).ratio();
    assert!((ratio.at(0.5) - 10.0).abs() < 1e-4);
    let choice = Control::choice("c", "C", &["x", "y", "z"]);
    assert_eq!((choice.at(0.4), choice.at(1.0)), (1.0, 2.0));
    assert_eq!(linear.hold(f32::NAN), 0.0);
}
