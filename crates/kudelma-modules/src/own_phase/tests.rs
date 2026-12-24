use super::shift;
use crate::phase;
use kudelma_dsp::phase::wrap;

/// Phase Shift's sum as it was written before `shift` existed, copied
/// literally, so the shared function is checked against it bit for bit.
fn old_phase_shift(phase: f32, knob: f32, offset_in: f32) -> f32 {
    let moved = if offset_in.is_finite() { wrap(offset_in) } else { 0.0 };
    if phase.is_finite() {
        wrap(wrap(phase) + knob + moved)
    } else {
        0.0
    }
}

/// Values a phase, a knob, or an offset can take, with the edge cases:
/// both zeros, values on either side of a wrap, negatives, huge values,
/// infinity, and NaN.
const EDGES: [f32; 22] = [
    0.0,
    -0.0,
    1.0,
    -1.0,
    0.25,
    -0.25,
    0.5,
    0.999_999_94,
    1.0e-8,
    -1.0e-8,
    -0.999_999_94,
    1.000_000_1,
    2.75,
    -3.5,
    123.456,
    1.0e30,
    -1.0e30,
    f32::MAX,
    f32::MIN_POSITIVE,
    f32::INFINITY,
    f32::NEG_INFINITY,
    f32::NAN,
];

/// The next value of a small fixed generator, from -4 to 4, so the dense
/// sweep is the same on every run.
fn next(state: &mut u32) -> f32 {
    *state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
    (*state >> 8) as f32 / (1u32 << 24) as f32 * 8.0 - 4.0
}

/// `shift` gives the same bits as Phase Shift's old sum, on every edge case
/// and on a dense sweep, so moving Phase Shift onto it changes no output.
#[test]
fn shift_is_phase_shifts_old_sum_bit_for_bit() {
    let knobs = [-1.0, -0.25, 0.0, 0.25, 0.5, 1.0];
    for &phase in &EDGES {
        for &knob in &knobs {
            for &offset in &EDGES {
                let (new, old) = (shift(phase, knob, offset), old_phase_shift(phase, knob, offset));
                assert_eq!(
                    new.to_bits(),
                    old.to_bits(),
                    "phase {phase}, knob {knob}, offset {offset}: {new} against {old}"
                );
            }
        }
    }
    let mut state = 7;
    for _ in 0..200_000 {
        let (phase, knob, offset) = (next(&mut state), next(&mut state) / 4.0, next(&mut state));
        assert_eq!(
            shift(phase, knob, offset).to_bits(),
            old_phase_shift(phase, knob, offset).to_bits(),
            "phase {phase}, knob {knob}, offset {offset}"
        );
    }
}

/// A phase that is not finite reads 0, whatever the offset, and an offset
/// that is not finite adds nothing (oscillators.md, rule 15).
#[test]
fn a_phase_or_offset_that_is_not_finite() {
    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        assert_eq!(shift(bad, 0.0, 0.25).to_bits(), 0.0f32.to_bits());
        assert_eq!(shift(0.375, 0.0, bad), 0.375);
    }
}

/// With no knob and no offset, a phase in its cycle comes back unchanged,
/// bit for bit, so an unplugged `phase_mod` changes nothing (rule 16).
#[test]
fn no_offset_changes_no_bit() {
    let mut state = 11;
    for _ in 0..100_000 {
        let phase = wrap(next(&mut state));
        assert_eq!(shift(phase, 0.0, 0.0).to_bits(), phase.to_bits());
    }
    assert_eq!(shift(-0.0, 0.0, 0.0).to_bits(), 0.0f32.to_bits());
}

/// The sign: an offset of a quarter cycle reads a quarter cycle ahead.
#[test]
fn an_offset_reads_ahead() {
    assert_eq!(shift(0.0, 0.0, 0.25), 0.25);
    assert_eq!(shift(0.0, 0.0, -0.25), 0.75);
    assert_eq!(shift(0.5, 0.0, 0.75), 0.25);
}

/// `OwnPhasePorts::of` finds the ports each oscillator binds, and refuses a
/// descriptor whose `phase_mod` is not input 2 (ADR-0071). The modules call it at
/// compile time; this runs the same checks at run time.
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "edge: checks each oscillator against the own-phase shared names (ADR-0080)"
)]
fn of_finds_pitch_phase_and_pm_in_order() {
    use super::OwnPhasePorts;
    use crate::osc::{PULSE, SAW, SINE, TRIANGLE};
    for descriptor in [&SINE, &SAW, &PULSE, &TRIANGLE] {
        let ports = OwnPhasePorts::of(descriptor);
        assert_eq!(ports.phase_in, 1, "{}", descriptor.id);
        assert_eq!(
            Some(ports.tune),
            descriptor.param_index(kudelma_core::shared_names::own_phase::TUNE),
            "{}",
            descriptor.id
        );
        assert_eq!(
            Some(ports.octave),
            descriptor.param_index(kudelma_core::shared_names::own_phase::OCTAVE),
            "{}",
            descriptor.id
        );
    }
    // Phase has a pitch at input 0 but no phase or phase_mod input, so it fails.
    let refused = std::panic::catch_unwind(|| OwnPhasePorts::of(&phase::PHASE));
    assert!(refused.is_err(), "Phase is no own-phase oscillator");
}
