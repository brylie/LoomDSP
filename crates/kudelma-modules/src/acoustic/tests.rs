use super::*;

/// Knobs that rest give their exact values, and go on their way again when one is set,
/// each sample as a knob of its own does.
#[test]
fn resting_knobs_wake_when_one_is_set() {
    let params = DRUM.params;
    let index = params
        .iter()
        .position(|spec| spec.options.smooth_seconds > 0.0)
        .unwrap();
    let spec = &params[index];
    let mut knobs = Knobs::new(params, [index], 48_000.0);
    let mut own = MappedKnob::new(spec, 48_000.0);
    for value in [spec.min, spec.max, spec.default] {
        knobs.set(index, value);
        own.set_target(value);
        for _ in 0..24_000 {
            assert_eq!(knobs.tick(), [own.tick()]);
        }
        assert!(!knobs.moves, "at rest after half a second");
        assert_eq!(knobs.gliding(index), None);
        assert_eq!(knobs.tick(), [value]);
    }
    knobs.set(index, spec.min);
    knobs.settle();
    assert_eq!(knobs.tick(), [spec.min]);
}

mod octave;
