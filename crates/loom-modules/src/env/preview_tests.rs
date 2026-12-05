use super::envelope_preview;

/// The preview follows mode and sustain without changing the engine.
#[test]
fn mode_and_sustain_shape() {
    let adsr = [0.1, 0.1, 0.6, 0.1, 0.0, 0.0, 0.0, 0.0, 0.0];
    let ad = [0.1, 0.1, 0.6, 0.1, 1.0, 0.0, 0.0, 0.0, 0.0];
    assert_eq!(envelope_preview(&adsr, 0.0), 0.0);
    assert_eq!(envelope_preview(&adsr, 1.0), 0.0);
    assert!((envelope_preview(&adsr, 0.7) - 0.6).abs() < 0.01);
    assert_eq!(envelope_preview(&ad, 1.0), 0.0);
    assert_ne!(envelope_preview(&adsr, 0.5), envelope_preview(&ad, 0.5));
}

/// AD never releases, so the hidden Release knob leaves its view alone.
#[test]
fn release_does_not_change_the_ad_shape() {
    let short = [0.01, 0.1, 0.6, 0.01, 1.0, 0.0, 0.0, 0.0, 0.0];
    let long = [0.01, 0.1, 0.6, 5.0, 1.0, 0.0, 0.0, 0.0, 0.0];
    for x in [0.02, 0.05, 0.1, 0.5, 0.9] {
        assert_eq!(envelope_preview(&short, x), envelope_preview(&long, x), "at {x}");
    }
}

/// The parameters in descriptor order: attack, decay, sustain, release,
/// mode, curve, delay, hold, loop.
fn params(mode: f32, delay: f32, hold: f32) -> [f32; 9] {
    [0.1, 0.1, 0.6, 0.1, mode, 0.0, delay, hold, 0.0]
}

/// A delay draws a flat start at 0 before the attack, and a hold a flat top
/// at 1 after it.
#[test]
fn delay_and_hold_draw_flat_stages() {
    let plain = params(0.0, 0.0, 0.0);
    let delayed = params(0.0, 0.1, 0.0);
    assert!(envelope_preview(&plain, 0.05) > 0.0);
    assert_eq!(envelope_preview(&delayed, 0.05), 0.0, "still in the delay");
    let held = params(0.0, 0.0, 0.1);
    // Attack, then hold: the second fifth of the drawing sits at 1.
    assert_eq!(envelope_preview(&held, 0.3), 1.0);
    assert!(envelope_preview(&plain, 0.3) < 1.0);
}

/// AR draws its rise, a plateau at 1, and its release, whatever the hidden
/// decay, sustain, and hold say.
#[test]
fn ar_draws_a_plateau_at_1() {
    let ar = params(2.0, 0.0, 0.0);
    let other = [0.1, 3.0, 0.1, 0.1, 2.0, 0.0, 0.0, 2.0, 0.0];
    assert_eq!(envelope_preview(&ar, 0.5), 1.0);
    for x in [0.1, 0.3, 0.5, 0.7, 0.9] {
        assert_eq!(envelope_preview(&ar, x), envelope_preview(&other, x), "at {x}");
    }
    assert!(envelope_preview(&ar, 0.95) < 0.5);
}
