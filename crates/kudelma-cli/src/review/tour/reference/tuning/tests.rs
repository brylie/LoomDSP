//! Bend calculations on known pitches, without a render.

use super::*;
use kudelma_analysis::review::references::recordings;

/// A stable pitch found in every part of a note.
fn known(hz: f64) -> Reading {
    Reading {
        windows: 5,
        agreed: 5,
        spacing_hz: Some(hz),
        period_hz: Some(hz),
        spread_cents: Some(0.5),
    }
}

/// The correction is the difference of the two measured pitches.
/// A sharp model needs less wheel travel to reach a sharp recording.
#[test]
fn the_wheel_accounts_for_the_models_own_tuning() {
    let item = recordings().remove(0);
    let at = |cents: f64| 440.0 * 2.0_f64.powf(cents / 1200.0);
    let target = Target {
        item: &item,
        key_hz: 440.0,
        heard: Some(at(50.0)),
        held: 500,
        ms: 2100,
    };
    assert_eq!(target.wheel(known(440.0)), Some(2048));
    assert_eq!(target.wheel(known(at(25.0))), Some(1024));
    assert_eq!(target.wheel(known(at(75.0))), Some(-1024));
    assert_eq!(target.wheel(known(at(50.5))), Some(0));
    assert!(target.close(known(at(54.9))));
    assert!(!target.close(known(at(55.1))));
    assert!(!target.close(Reading::default()));
}

/// A wrong key, a wrong octave or uncertain evidence anywhere gives no bend.
#[test]
fn missing_and_unexpected_pitches_need_inspection() {
    let item = recordings().remove(0);
    let mut target = Target {
        item: &item,
        key_hz: 440.0,
        heard: Some(440.0),
        held: 500,
        ms: 2100,
    };
    assert!(target.wheel(known(220.0)).is_none());
    assert!(target.wheel(Reading::default()).is_none());
    for hz in [Some(390.0), Some(880.0), None] {
        target.heard = hz;
        assert!(target.wheel(known(440.0)).is_none());
    }
}
