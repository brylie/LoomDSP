use super::*;

fn edges(detector: &mut EdgeDetector, input: &[f32]) -> Vec<bool> {
    input.iter().map(|&value| detector.rising(value)).collect()
}

/// Each rise fires once. 0.5, a 5 V gate, is high; a value between the two
/// thresholds keeps the state before it (ADR-0068).
#[test]
fn rising_edges_fire_once() {
    let input = [0.0, 1.0, 1.0, 0.0, 0.7, 0.15, 0.05, 0.5, 0.15, 0.25];
    let found = edges(&mut EdgeDetector::new(), &input);
    assert_eq!(
        found,
        [false, true, false, false, true, false, false, true, false, false]
    );
}

/// Reads every value of `input` with one reader.
fn levels(input: &[f32]) -> Vec<bool> {
    let mut reader = GateReader::new();
    input.iter().map(|&value| reader.read(value)).collect()
}

/// The two thresholds and their exact edges: high above 0.2, low below 0.1.
/// 0.2 exactly leaves a low input low; 0.1 exactly leaves a high one high.
#[test]
fn a_gate_rises_above_0_2_and_falls_below_0_1() {
    assert_eq!(levels(&[0.2, 0.2001]), [false, true]);
    assert_eq!(levels(&[1.0, 0.1, 0.0999]), [true, true, false]);
    assert_eq!(
        levels(&[0.15, 0.19]),
        [false, false],
        "between the two, a low input stays low"
    );
    assert_eq!(
        levels(&[1.0, 0.15, 0.11]),
        [true, true, true],
        "and a high one stays high"
    );
    assert_eq!(levels(&[0.5]), [true], "a 5 V gate");
    assert_eq!(levels(&[1.0, 0.0, 1.0]), [true, false, true], "0 and 1 as before");
}

/// A slow ramp from 0 up to 0.3 and back gives one rise and one fall, at
/// the two thresholds.
#[test]
fn a_slow_ramp_switches_once_each_way() {
    let up = (0..=300).map(|i| i as f32 / 1000.0);
    let ramp: Vec<f32> = up.clone().chain(up.rev()).collect();
    let found = levels(&ramp);
    let switches: Vec<usize> = (1..found.len()).filter(|&i| found[i] != found[i - 1]).collect();
    assert_eq!(switches.len(), 2, "{switches:?}");
    assert!(ramp[switches[0]] > GATE_HIGH && ramp[switches[0] - 1] <= GATE_HIGH);
    assert!(ramp[switches[1]] < GATE_LOW && ramp[switches[1] - 1] >= GATE_LOW);
}

/// Once high, noise between 0.12 and 0.25 does not chatter: the gate stays
/// high, and a detector finds one edge.
#[test]
fn noise_between_the_thresholds_does_not_chatter() {
    let noise: Vec<f32> = (0..200).map(|i| if i % 3 == 0 { 0.12 } else { 0.25 }).collect();
    assert!(levels(&noise).iter().skip(1).all(|&high| high));
    let edges_found = edges(&mut EdgeDetector::new(), &noise);
    assert_eq!(edges_found.iter().filter(|&&e| e).count(), 1);
}

/// NaN reads low, whether it arrives while the gate is low or while it is
/// high.
#[test]
fn nan_reads_low_in_either_state() {
    assert_eq!(levels(&[f32::NAN]), [false]);
    assert_eq!(levels(&[1.0, f32::NAN, 1.0]), [true, false, true]);
}

/// Reset sets a reader low, and a detector reads its level.
#[test]
fn reset_and_level() {
    let mut reader = GateReader::new();
    assert!(reader.read(1.0));
    reader.reset();
    assert!(!reader.is_high());
    assert!(!reader.read(0.15), "low again, so a middle value stays low");
    let mut detector = EdgeDetector::new();
    assert!(detector.rising(0.5));
    assert!(detector.is_high());
    assert!(!detector.rising(0.15));
    assert!(detector.is_high());
}

#[test]
fn high_on_the_first_frame_fires() {
    assert_eq!(edges(&mut EdgeDetector::new(), &[1.0, 1.0]), [true, false]);
}

#[test]
fn one_sample_triggers_need_a_low_frame_between_them() {
    let separate = [trigger(true), trigger(false), trigger(true)];
    assert_eq!(edges(&mut EdgeDetector::new(), &separate), [true, false, true]);
    let merged = [trigger(true), trigger(true)];
    assert_eq!(edges(&mut EdgeDetector::new(), &merged), [true, false]);
}

#[test]
fn edges_do_not_depend_on_how_frames_are_split() {
    let input: Vec<f32> = (0..100).map(|i| if i % 7 < 3 { 1.0 } else { 0.0 }).collect();
    let whole = edges(&mut EdgeDetector::new(), &input);
    for block in [1, 2, 5, 64] {
        let mut detector = EdgeDetector::new();
        let split: Vec<bool> = input
            .chunks(block)
            .flat_map(|chunk| edges(&mut detector, chunk))
            .collect();
        assert_eq!(split, whole, "block size {block}");
    }
}

#[test]
fn reset_counts_as_low_again() {
    let mut detector = EdgeDetector::new();
    assert!(detector.rising(1.0));
    detector.reset();
    assert!(detector.rising(1.0));
}

#[test]
fn nan_is_never_high() {
    let mut detector = EdgeDetector::new();
    assert!(!detector.rising(f32::NAN));
    assert!(detector.rising(1.0));
}

#[test]
fn trigger_values() {
    assert_eq!(trigger(true), 1.0);
    assert_eq!(trigger(false), 0.0);
    assert!(GateReader::new().read(trigger(true)));
    assert!(!GateReader::new().read(trigger(false)));
}

fn wraps(detector: &mut WrapDetector, input: &[f32]) -> Vec<bool> {
    input.iter().map(|&phase| detector.wrapped(phase)).collect()
}

#[test]
fn forward_wraps_fire_on_the_first_frame_of_the_new_cycle() {
    let input = [0.25, 0.5, 0.75, 0.0, 0.25, 0.5, 0.75, 0.0];
    let found = wraps(&mut WrapDetector::new(), &input);
    assert_eq!(found, [false, false, false, true, false, false, false, true]);
}

#[test]
fn backward_wraps_fire_too() {
    let input = [0.5, 0.25, 0.0, 0.75, 0.5];
    let found = wraps(&mut WrapDetector::new(), &input);
    assert_eq!(found, [false, false, false, true, false]);
}

#[test]
fn first_frame_fires_only_on_exactly_zero() {
    assert_eq!(wraps(&mut WrapDetector::new(), &[0.0, 0.1]), [true, false]);
    assert_eq!(wraps(&mut WrapDetector::new(), &[0.37, 0.4]), [false, false]);
    assert_eq!(wraps(&mut WrapDetector::new(), &[0.999, 0.0]), [false, true]);
}

#[test]
fn small_steps_and_wobble_do_not_fire() {
    let input = [0.4, 0.6, 0.55, 0.9, 0.45];
    let found = wraps(&mut WrapDetector::new(), &input);
    assert_eq!(found, [false; 5]);
}

#[test]
fn wraps_do_not_depend_on_how_frames_are_split() {
    let input: Vec<f32> = (0..200).map(|i| (i as f32 * 0.07).fract()).collect();
    let whole = wraps(&mut WrapDetector::new(), &input);
    for block in [1, 2, 5, 64] {
        let mut detector = WrapDetector::new();
        let split: Vec<bool> = input
            .chunks(block)
            .flat_map(|chunk| wraps(&mut detector, chunk))
            .collect();
        assert_eq!(split, whole, "block size {block}");
    }
}

#[test]
fn wrap_reset_forgets_the_previous_frame() {
    let mut detector = WrapDetector::new();
    assert!(detector.wrapped(0.0));
    assert!(!detector.wrapped(0.0));
    detector.reset();
    assert!(detector.wrapped(0.0));
}

#[test]
fn nan_never_wraps() {
    let mut detector = WrapDetector::new();
    assert!(!detector.wrapped(0.9));
    assert!(!detector.wrapped(f32::NAN));
    assert!(!detector.wrapped(0.1));
    assert!(detector.wrapped(0.95));
}
