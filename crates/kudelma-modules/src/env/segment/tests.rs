//! Tests of the Segment envelope against its rules
//! (`docs/design/modulation-sources.md`, Segment envelope).

use super::*;
use kudelma_core::{ParamKey, SlotData, param};
use std::sync::Arc;

/// 1 kHz, so one frame is 1 ms.
const RATE: f32 = 1_000.0;

/// A length of 100 frames, so `x` moves by 0.01 each frame.
const LENGTH: f32 = 0.1;

/// An envelope at 1 kHz with a length of 100 frames and then `changes` set
/// by name.
fn make(changes: &[(ParamKey, f32)]) -> SegmentEnvelope {
    let mut envelope = SegmentEnvelope::new(&ModuleConfig {
        sample_rate: RATE,
        max_block: 4_096,
    });
    for (index, param) in SEGMENT_ENVELOPE.params.iter().enumerate() {
        envelope.set_param(index, param.default);
    }
    envelope.set_param(SegmentEnvelope::LENGTH, LENGTH);
    for &(key, value) in changes {
        envelope.set_param(key.index(), value);
    }
    envelope.reset();
    envelope
}

/// The slot holding `points` with `markers` on them.
fn shape(points: &[(f32, f32)], markers: &[(&str, usize)]) -> SlotData {
    let points = points.iter().map(|&(x, y)| CurvePoint::new(x, y)).collect();
    let markers = markers.iter().map(|&(name, at)| (name.to_string(), at));
    SlotData::Curve(Arc::new(Curve::new(points, markers).0))
}

/// The default shape, as the engine lends it.
fn default_shape() -> SlotData {
    SlotData::played_default(&SEGMENT_ENVELOPE.data[SegmentEnvelope::SHAPE])
}

/// Plays `gate` in blocks of `block` frames with `data` in the slot, and
/// returns `out` and `end`.
fn play_in_blocks(envelope: &mut SegmentEnvelope, data: &SlotData, gate: &[f32], block: usize) -> [Vec<f32>; 2] {
    let (mut out, mut end) = (Vec::new(), Vec::new());
    let data = std::slice::from_ref(data);
    for chunk in gate.chunks(block) {
        let (mut o, mut e) = (vec![0.0; chunk.len()], vec![0.0; chunk.len()]);
        let ctx = ProcessContext::new(RATE, chunk.len(), &[]).with_data(data);
        kudelma_core::testing::run_with_context(envelope, &ctx, &[chunk], &[true], &mut [&mut o, &mut e]);
        out.extend(o);
        end.extend(e);
    }
    [out, end]
}

/// Plays `gate` in one block.
fn play(envelope: &mut SegmentEnvelope, data: &SlotData, gate: &[f32]) -> [Vec<f32>; 2] {
    play_in_blocks(envelope, data, gate, gate.len())
}

/// A gate high for `high` frames, then low, `frames` long.
fn gate(high: usize, frames: usize) -> Vec<f32> {
    (0..frames).map(|i| if i < high { 1.0 } else { 0.0 }).collect()
}

/// The frames on which `end` fired.
fn ends(end: &[f32]) -> Vec<usize> {
    end.iter()
        .enumerate()
        .filter(|(_, v)| **v > 0.5)
        .map(|(i, _)| i)
        .collect()
}

/// The default shape rises to 1, falls to 0.6 and holds there while the gate
/// is high, then falls to 0 over the rest of the length and fires `end` once
/// (rules 1, 2, 4, 6, 7).
#[test]
fn the_default_shape_rises_holds_and_releases() {
    let mut envelope = make(&[]);
    let [out, end] = play(&mut envelope, &default_shape(), &gate(200, 320));
    assert!((out[9] - 1.0).abs() < 1e-4, "the top at x 0.1: {}", out[9]);
    assert!((out[29] - 0.6).abs() < 1e-4, "the hold point at x 0.3: {}", out[29]);
    assert!(out[30..200].iter().all(|&v| (v - 0.6).abs() < 1e-6), "held at 0.6");
    assert!((out[234] - 0.3).abs() < 1e-3, "half way down the release: {}", out[234]);
    let fired = ends(&end);
    assert_eq!(fired.len(), 1, "end fires once: {fired:?}");
    assert!((268..=270).contains(&fired[0]), "end at the curve's end: {fired:?}");
    assert_eq!(out[319], 0.0, "rests at the last point");
}

/// Before the first gate the module rests at the last point's value, and
/// at the end it holds that value (rule 7).
#[test]
fn it_rests_at_the_last_point() {
    let mut envelope = make(&[]);
    let data = shape(&[(0.0, 0.0), (0.5, 1.0), (1.0, 0.25)], &[]);
    let [out, _] = play(&mut envelope, &data, &[0.0; 10]);
    assert!(out.iter().all(|&v| v == 0.25), "{out:?}");
}

/// With no hold and no loop, one rising edge plays the whole curve, and a
/// falling gate changes nothing (rule 6).
#[test]
fn with_no_markers_one_edge_plays_the_whole_curve() {
    let data = shape(&[(0.0, 0.0), (0.5, 1.0), (1.0, 0.0)], &[]);
    let [short, end] = play(&mut make(&[]), &data, &gate(1, 120));
    let [long, _] = play(&mut make(&[]), &data, &gate(120, 120));
    assert_eq!(short, long, "the gate's length changes nothing");
    assert!((short[49] - 1.0).abs() < 1e-4, "the top at x 0.5: {}", short[49]);
    assert_eq!(ends(&end).len(), 1);
}

/// A retrigger starts from the present level: the first segment runs from
/// where the output is to the second point, with no jump (rule 3).
#[test]
fn a_retrigger_starts_from_the_present_level() {
    let data = shape(&[(0.0, 0.0), (0.5, 1.0), (1.0, 0.0)], &[]);
    let mut gate_in = gate(1, 200);
    gate_in[30] = 1.0;
    let [out, _] = play(&mut make(&[]), &data, &gate_in);
    let before = out[29];
    assert!((before - 0.6).abs() < 1e-3, "{before}");
    let largest = out.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
    assert!(
        largest < 0.021,
        "no frame steps more than one segment's slope: {largest}"
    );
    assert!(
        (out[79] - 1.0).abs() < 1e-4,
        "the retriggered curve still reaches its top"
    );
}

/// While the gate is high the reading cycles between loop start and loop
/// end, and `end` does not fire; a release moves on from the loop end and
/// then fires `end` (rules 5 and 6).
#[test]
fn a_loop_cycles_until_the_gate_falls() {
    let data = shape(
        &[(0.0, 0.0), (0.2, 0.2), (0.6, 0.6), (1.0, 0.0)],
        &[(LOOP_START, 1), (LOOP_END, 2)],
    );
    let mut envelope = make(&[]);
    let [out, end] = play(&mut envelope, &data, &gate(300, 500));
    assert!(
        out[20..300].iter().all(|&v| (0.199..=0.601).contains(&v)),
        "inside the loop"
    );
    let wraps = out[20..300].windows(2).filter(|w| w[1] < w[0] - 0.1).count();
    assert!(
        (6..=7).contains(&wraps),
        "a 40-frame loop wraps 7 times in 280 frames: {wraps}"
    );
    let fired = ends(&end);
    assert_eq!(fired.len(), 1, "{fired:?}");
    assert!(fired[0] > 300, "only after the release");
}

/// With a hold and a loop, the loop wins: the reading never stops at the
/// hold point (rule 5).
#[test]
fn a_loop_wins_over_a_hold() {
    let data = shape(
        &[(0.0, 0.0), (0.2, 0.2), (0.4, 0.4), (0.6, 0.6), (1.0, 0.0)],
        &[(HOLD, 2), (LOOP_START, 1), (LOOP_END, 3)],
    );
    let mut envelope = make(&[]);
    let [out, _] = play(&mut envelope, &data, &gate(200, 200));
    let held = out[50..200].windows(2).filter(|w| w[0] == w[1]).count();
    assert_eq!(held, 0, "it never stands still");
}

/// A loop marker alone, or a pair out of order, is not read, and the hold
/// is read in its place (rule 5).
#[test]
fn a_lone_or_backward_loop_is_not_read() {
    let lone = shape(&[(0.0, 0.0), (0.3, 1.0), (1.0, 0.0)], &[(LOOP_START, 1), (HOLD, 1)]);
    let backward = shape(
        &[(0.0, 0.0), (0.3, 1.0), (0.6, 0.5), (1.0, 0.0)],
        &[(LOOP_START, 2), (LOOP_END, 1), (HOLD, 1)],
    );
    for data in [lone, backward] {
        let [out, _] = play(&mut make(&[]), &data, &gate(100, 100));
        assert!(out[40..100].iter().all(|&v| (v - 1.0).abs() < 1e-6), "holds at point 1");
    }
}

/// A gate that falls before the hold point moves the reading to the hold
/// point and releases from the present level, with no jump (rule 6).
#[test]
fn an_early_release_starts_at_the_hold_point_from_the_present_level() {
    let mut envelope = make(&[]);
    let [out, end] = play(&mut envelope, &default_shape(), &gate(5, 120));
    assert!((out[4] - 0.5).abs() < 1e-3, "half way up: {}", out[4]);
    let largest = out.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
    assert!(largest < 0.11, "no jump to the hold point's level: {largest}");
    let fired = ends(&end);
    assert_eq!(fired.len(), 1);
    assert!(
        (73..=76).contains(&fired[0]),
        "70 frames from the hold point: {fired:?}"
    );
}

/// The output is the same bit for bit at block sizes 1, 7, and 512.
#[test]
fn block_size_changes_nothing() {
    let data = shape(
        &[(0.0, 0.0), (0.2, 0.2), (0.6, 0.6), (1.0, 0.0)],
        &[(LOOP_START, 1), (LOOP_END, 2)],
    );
    let mut gate_in = gate(150, 400);
    gate_in[200] = 1.0;
    let whole = play_in_blocks(&mut make(&[]), &data, &gate_in, 512);
    for block in [1, 7] {
        assert_eq!(
            play_in_blocks(&mut make(&[]), &data, &gate_in, block),
            whole,
            "block {block}"
        );
    }
}

/// In Notes, 1 bar at 120 beats a minute in 4/4 lasts 2 s, so `end` fires
/// 2,000 frames after the gate (rule 1).
#[test]
fn notes_set_the_length_at_the_tempo() {
    let data = shape(&[(0.0, 0.0), (0.5, 1.0), (1.0, 0.0)], &[]);
    let mut envelope = make(&[
        (param!(SEGMENT_ENVELOPE, "time_mode"), 1.0),
        (param!(SEGMENT_ENVELOPE, "length_note"), ONE_BAR),
    ]);
    let [_, end] = play(&mut envelope, &data, &gate(1, 2_100));
    let fired = ends(&end);
    assert_eq!(fired.len(), 1);
    assert!((1_998..=2_000).contains(&fired[0]), "{fired:?}");
}

/// The panel reads its position and stage, and the spoken line names the
/// length and the stage.
#[test]
fn the_displays_and_the_spoken_line() {
    let mut envelope = make(&[]);
    play(&mut envelope, &default_shape(), &gate(100, 100));
    let mut values = [0.0; 2];
    envelope.displays(&mut values);
    assert!((values[0] - 0.3).abs() < 1e-6, "at the hold point: {}", values[0]);
    assert_eq!(values[1], Stage::Holding as u8 as f32);
    let params: Vec<f32> = SEGMENT_ENVELOPE.params.iter().map(|p| p.default).collect();
    let line = spoken_line(&PanelRead {
        data: &[],
        displays: &values,
        params: &params,
        tempo: 120.0,
        quarters_per_bar: 4.0,
        inputs_cabled: 0,
        link: None,
    });
    assert_eq!(line, "Segment envelope. Length 1.0 s. Holding.");
}

/// A hold on the first point holds that point's value, not the level the
/// gate found (rule 4).
#[test]
fn a_hold_on_the_first_point_holds_its_value() {
    let data = shape(&[(0.0, 0.4), (0.5, 1.0), (1.0, 0.0)], &[(HOLD, 0)]);
    let mut envelope = make(&[]);
    let mut gate_in = gate(1, 60);
    gate_in.extend(gate(40, 40));
    let [out, _] = play(&mut envelope, &data, &gate_in);
    assert!(out[60..100].iter().all(|&v| v == 0.4), "{:?}", &out[60..100]);
}

/// A loop that ends on the last point leaves nothing after it: the release
/// plays the present pass on to the end, with no jump (rule 6).
#[test]
fn a_loop_ending_on_the_last_point_releases_without_a_jump() {
    let data = shape(&[(0.0, 0.0), (0.2, 1.0), (1.0, 0.2)], &[(LOOP_START, 1), (LOOP_END, 2)]);
    let [out, end] = play(&mut make(&[]), &data, &gate(150, 300));
    let largest = out[140..].windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
    assert!(largest < 0.011, "no jump after the release: {largest}");
    assert_eq!(ends(&end).len(), 1);
}

/// A length that turns non-finite mid-curve keeps the last good one, so the
/// curve does not jump to its end in one frame (rule 1).
#[test]
fn a_non_finite_length_keeps_the_last_good_one() {
    let data = shape(&[(0.0, 0.0), (1.0, 1.0)], &[]);
    let mut envelope = make(&[]);
    let [first, _] = play(&mut envelope, &data, &gate(1, 50));
    for bad in [f32::NAN, f32::INFINITY, 0.0, -1.0] {
        envelope.set_param(SegmentEnvelope::LENGTH, bad);
        let [_, end] = play(&mut envelope, &data, &gate(0, 10));
        assert!(ends(&end).is_empty(), "{bad} ends the curve at once");
    }
    let [rest, end] = play(&mut envelope, &data, &gate(0, 60));
    assert!(first.iter().chain(&rest).all(|v| v.is_finite()));
    assert_eq!(ends(&end), vec![10], "the curve ends on frame 100, at full speed");
}

/// The panel's curve takes the colour of the output it shapes, as Curve's
/// does, so its line and points read as a control and not as plain text
/// (`docs/design/modulation-sources.md`, Segment envelope, Panel).
#[test]
fn the_curve_has_its_output_s_colour() {
    let out = &SEGMENT_ENVELOPE.outputs[0];
    assert_eq!(out.name, "out");
    assert_eq!(SHAPE_CURVE.signal_of, Some(out.name));
}
