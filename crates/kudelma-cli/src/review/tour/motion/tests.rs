//! Tests of the control tests.

use super::super::BARS;
use super::*;
use kudelma_analysis::review::notebook::Report;
use kudelma_test::TempDir;

/// The names of the stepped controls of one instrument.
fn names(family: &str, name: &str) -> Vec<&'static str> {
    continuous(family, name).unwrap().iter().map(|spec| spec.name).collect()
}

/// A control that is a choice or a whole number is left out, and so is one
/// that the module hides for the instrument: a tom has no snares.
#[test]
fn only_the_shown_continuous_controls_are_stepped() {
    let bars = names(BARS, "Marimba");
    assert!(bars.contains(&"hardness") && bars.contains(&"position"));
    assert!(!bars.contains(&"instrument") && !bars.contains(&"let_ring"));
    assert!(names(BOW, "Violin").contains(&"weight"));
    assert!(names("drum", "Snare drum").contains(&"snares") && !names("drum", "Tom").contains(&"snares"));
    assert!(continuous("no-such-module", "Tom").is_err() && continuous(BARS, "Tom").is_err());
}

/// The five settings cross the control's whole range in order.
#[test]
fn the_settings_cross_the_range() {
    for spec in continuous(BARS, "Marimba").unwrap() {
        let values = settings_of(spec);
        assert_eq!(values.len(), 5);
        assert!((values[0] - f64::from(spec.min)).abs() < 1e-6);
        assert!((values[4] - f64::from(spec.max)).abs() < 1e-6);
        assert!(values.windows(2).all(|pair| pair[1] > pair[0]), "{}", spec.name);
    }
}

/// An even climb has no large step, and a climb made in one step is all
/// that step. Values that do not move have no change and no share.
#[test]
fn the_largest_step_is_a_share_of_the_path() {
    let (total, share) = change(&[0.0, 1.0, 2.0, 3.0, 4.0]);
    assert!((total - 4.0).abs() < 1e-12 && (share - 0.25).abs() < 1e-12);
    let (total, share) = change(&[0.0, 0.0, 6.0, 6.0, 6.0]);
    assert!((total - 6.0).abs() < 1e-12 && (share - 1.0).abs() < 1e-12);
    assert_eq!(change(&[2.0; 5]), (0.0, 0.0));
    // Up and back down: the path is counted, so no one step holds it all.
    let (total, share) = change(&[0.0, 4.0, 0.0]);
    assert!(total.abs() < 1e-12 && (share - 0.5).abs() < 1e-12);
}

/// Two sounds that are the same are far apart in decibels below the sound,
/// and a sound against its half is 6 dB below it.
#[test]
fn apart_is_measured_against_the_sound() {
    let x: Vec<f64> = (0..4800).map(|i| (f64::from(i) * 0.05).sin()).collect();
    let half: Vec<f64> = x.iter().map(|v| v * 0.5).collect();
    assert!(apart(&x, &x) < SAME);
    assert!((apart(&x, &half) + 6.0206).abs() < 0.01);
    // A control whose two ends sound the same is still heard in between.
    let ends = [x.as_slice(), half.as_slice(), x.as_slice()];
    assert!((furthest(ends.into_iter()) + 6.0206).abs() < 0.01);
    assert!(furthest([x.as_slice(), x.as_slice()].into_iter()) < SAME);
    assert_eq!(furthest(std::iter::empty()), f64::NEG_INFINITY);
}

/// Sounds that do not differ are `no change` whatever else is said. A
/// change is a `jump` only when it is large enough and one step holds most
/// of it, in level or in brightness.
#[test]
fn a_control_is_flagged_for_no_change_or_a_jump() {
    assert_eq!(verdict(-90.0, (12.0, 1.0), None), "no change");
    assert_eq!(verdict(-10.0, (12.0, 0.9), None), "jump");
    assert_eq!(verdict(-10.0, (12.0, 0.3), None), "");
    assert_eq!(verdict(-10.0, (1.0, 1.0), None), "");
    assert_eq!(verdict(-10.0, (1.0, 1.0), Some((-0.6, 0.8))), "jump");
    assert_eq!(verdict(-10.0, (1.0, 1.0), Some((0.1, 1.0))), "");
}

/// On the engine: a harder mallet changes a marimba note, and the moved
/// test of a violin's bow weight gives its five numbers with no flag,
/// since the weight is read while the note is held.
#[test]
fn a_control_changes_one_note_and_a_held_one() {
    let temp = TempDir::new("cli-review-motion");
    let folder = temp.path().join("run");
    std::fs::create_dir(&folder).unwrap();
    let mut report = Report::new(folder, "tour", json!({ "commit": "test" }));
    let mut tour = Tour::new(&mut report, None).unwrap();
    let (soft, _) = tour.set(BARS, "Marimba", 60, "hardness", 0.0).unwrap();
    let (hard, meta) = tour.set(BARS, "Marimba", 60, "hardness", 1.0).unwrap();
    assert_eq!(meta["safety"], "off");
    assert!(apart(&soft, &hard) > SAME);
    let weight = continuous(BOW, "Violin")
        .unwrap()
        .into_iter()
        .find(|spec| spec.name == "weight")
        .unwrap();
    let moved = tour.moved(BOW, "Violin", 76, weight, true).unwrap();
    assert_eq!(moved.len(), 5);
    assert!(moved[0].as_f64().unwrap() > SAME && moved[4] == "");
    // The violin's moved controls are kept on the page, flagged or not.
    assert_eq!(tour.report.cases[0]["group"], "Controls · moved");
    tour.moved(BOW, "Viola", 60, weight, true).unwrap();
    assert_eq!(tour.report.cases.len(), 1);
}

/// A held note that follows the wheel has no flag. One that does not is
/// read only at the start of a note when a new note does differ, and
/// changes nothing when it does not.
#[test]
fn a_held_note_that_does_not_follow_is_flagged() {
    assert_eq!(held_flag(-20.0, true), "");
    assert_eq!(held_flag(-20.0, false), "");
    assert_eq!(held_flag(-90.0, true), "only at the start of a note");
    assert_eq!(held_flag(-90.0, false), "no change");
}

/// Every listed recording names a module, an instrument of it, and a MIDI
/// key, so the tour can play its voice.
#[test]
fn every_listed_recording_names_a_real_instrument() {
    for item in kudelma_analysis::review::references::recordings() {
        assert!(continuous(&item.module, &item.voice).is_ok(), "{}", item.id);
        assert!(item.key <= 127 && !item.dynamic.is_empty(), "{}", item.id);
    }
}
