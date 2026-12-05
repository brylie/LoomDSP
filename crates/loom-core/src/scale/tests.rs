use super::*;

/// Tables with `count` chromatic scales, each rooted on its own index.
fn tables(count: usize) -> ScaleTables {
    let scales: Vec<Scale> = (0..count).map(|root| Scale::new(root as u8, u64::MAX)).collect();
    ScaleTables {
        tuning: Tuning::EQUAL_12,
        scales: ScaleSet::new(&scales).unwrap(),
    }
}

/// The index takes the whole part and holds it to the stored scales; NaN,
/// infinities, and values below 0 give a scale that exists.
#[test]
fn the_index_is_held_to_the_stored_scales() {
    let t = tables(3);
    assert_eq!(t.index(0.0), 0);
    assert_eq!(t.index(0.99), 0);
    assert_eq!(t.index(1.0), 1);
    assert_eq!(t.index(2.5), 2);
    assert_eq!(t.index(7.0), 2);
    assert_eq!(t.index(f32::NAN), 0);
    assert_eq!(t.index(-1.0), 0);
    assert_eq!(t.index(f32::INFINITY), 2);
    assert_eq!(t.index(f32::NEG_INFINITY), 0);
}

/// A view past the last scale shows the last.
#[test]
fn a_view_past_the_last_scale_shows_the_last() {
    let t = tables(2);
    assert_eq!(t.view(1).scale.root(), 1);
    assert_eq!(t.view(5).scale.root(), 1);
}

/// With no Scale and tuning module, a patch plays 12 equal divisions, every
/// class in, root 0 (rule 4).
#[test]
fn the_default_is_twelve_equal_divisions_chromatic() {
    let view = ScaleTables::DEFAULT.view(0);
    assert_eq!(view.tuning.count(), 12);
    assert_eq!(view.scale.root(), 0);
    assert_eq!(view.scale.notes(12), 12);
}

/// ADR-0067: loom-core's pitch scale and loom-theory's pitch of a class
/// agree, at 0.1 per octave of 1200 cents (FR-SIG-05).
#[test]
fn pitch_conversions_agree_with_loom_theory() {
    use crate::signal::pitch;
    assert_eq!(loom_theory::tuning::pitch_of_cents(1200.0), pitch::PER_OCTAVE);
    for semitones in -24..=36 {
        let theory = loom_theory::tuning::pitch_of_cents(f64::from(semitones) * 100.0);
        let core = pitch::from_midi_note(pitch::REFERENCE_NOTE + semitones as f32);
        assert!(
            (core - theory).abs() < 1e-6,
            "{semitones} semitones: {core} against {theory}"
        );
    }
    let tuning = Tuning::EQUAL_12;
    for octave in -2..=2 {
        for class in 0..12 {
            let note = pitch::to_midi_note(tuning.pitch_of(class, octave));
            let expected = pitch::REFERENCE_NOTE + (octave * 12) as f32 + class as f32;
            assert!(
                (note - expected).abs() < 1e-3,
                "class {class}, octave {octave}: note {note}"
            );
        }
    }
}
