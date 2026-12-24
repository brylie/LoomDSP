use super::*;

/// The parameters in descriptor order: attack, decay, sustain, release,
/// mode, curve, delay, hold, loop.
fn params(mode: f32, looping: f32) -> [f32; 9] {
    [0.1, 0.2, 0.6, 0.3, mode, 0.0, 0.05, 0.0, looping]
}

/// The parts each mode draws, in order.
fn parts(params: &[f32]) -> Vec<(ContourPart, bool)> {
    envelope_contour(params)
        .stages()
        .iter()
        .map(|s| (s.part, s.again))
        .collect()
}

/// ADSR draws every stage with a plateau; AD stops after its decay; AR has
/// no hold or decay, and holds 1.
#[test]
fn each_mode_draws_its_stages() {
    use ContourPart::*;
    assert_eq!(
        parts(&params(0.0, 0.0)),
        [
            (Delay, false),
            (Attack, false),
            (Hold, false),
            (Decay, false),
            (Sustain, false),
            (Release, false)
        ]
    );
    assert_eq!(
        parts(&params(1.0, 0.0)),
        [(Delay, false), (Attack, false), (Hold, false), (Decay, false)]
    );
    assert_eq!(
        parts(&params(2.0, 0.0)),
        [(Delay, false), (Attack, false), (Sustain, false), (Release, false)]
    );
    let ar = envelope_contour(&params(2.0, 0.0));
    assert_eq!(ar.stages()[2].from, 1.0);
}

/// A loop in ADSR draws one repeat in the plateau's place, marked as a
/// repeat, so the handles stay on the first cycle.
#[test]
fn an_adsr_loop_draws_one_repeat() {
    use ContourPart::*;
    assert_eq!(
        parts(&params(0.0, 1.0)),
        [
            (Delay, false),
            (Attack, false),
            (Hold, false),
            (Decay, false),
            (Attack, true),
            (Hold, true),
            (Decay, true),
            (Release, false)
        ]
    );
}

/// AD never releases, so the hidden Release box leaves its shape alone.
#[test]
fn release_does_not_change_the_ad_shape() {
    let mut long = params(1.0, 0.0);
    long[Envelope::RELEASE] = 5.0;
    assert_eq!(envelope_contour(&params(1.0, 0.0)), envelope_contour(&long));
}
