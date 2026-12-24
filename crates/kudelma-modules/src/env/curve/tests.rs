//! Curve (`docs/design/modulation-sources.md`, Curve): the curve read by a
//! phase.

use super::*;
use kudelma_core::{Curve, SlotData, TransportSettings, data, input, output};
use kudelma_test::{Harness, Signal};
use std::sync::Arc;

/// Frames in each render: 0.1 s at the harness's 48 kHz.
const FRAMES: usize = 4_800;

/// A curve through `points`, each `(x, y)`, straight between them.
fn drawn(points: &[(f32, f32)]) -> SlotData {
    let points = points.iter().map(|&(x, y)| CurvePoint::new(x, y)).collect();
    SlotData::Curve(Arc::new(Curve::of_points(points, Vec::new())))
}

/// A rise to 1 at a quarter, a jump down to 0.25 at the middle, and a fall
/// to 0 at the end.
fn rise_jump_fall() -> SlotData {
    drawn(&[(0.0, 0.0), (0.25, 1.0), (0.5, 1.0), (0.5, 0.25), (1.0, 0.0)])
}

/// `out` for a phase cable that plays `phase` frame by frame, at every
/// block size the harness checks.
fn read(curve: SlotData, phase: impl Fn(usize) -> f32 + Send + Sync + 'static) -> Vec<f32> {
    let harness = Harness::new(&CURVE)
        .frames(FRAMES)
        .data(data!(CURVE, "curve"), curve)
        .input(input!(CURVE, "phase"), Signal::from_fn(phase));
    harness.check_block_sizes().output(output!(CURVE, "out")).to_vec()
}

/// `out` is the curve's level at the phase: along a segment, at a point,
/// and at a jump, where it takes the right point's value (rule 1).
#[test]
fn a_curve_reads_its_points_by_phase() {
    let out = read(rise_jump_fall(), |frame| frame as f32 / FRAMES as f32);
    let at = |x: f32| out[(x * FRAMES as f32) as usize];
    assert_eq!(at(0.0), 0.0);
    assert!((at(0.125) - 0.5).abs() < 1e-3, "half way up the rise: {}", at(0.125));
    assert_eq!(at(0.25), 1.0);
    assert_eq!(at(0.375), 1.0);
    assert_eq!(at(0.5), 0.25, "a jump takes the right point's value");
    assert!((at(0.75) - 0.125).abs() < 1e-3, "half way down the fall: {}", at(0.75));
}

/// A phase past 1 or below 0 wraps, so the curve repeats once a cycle
/// (rule 1).
#[test]
fn a_phase_outside_one_cycle_wraps() {
    let out = read(rise_jump_fall(), |frame| [0.125, 1.125, -0.875, 3.25][frame % 4]);
    assert!((out[0] - 0.5).abs() < 1e-3);
    assert_eq!(out[1], out[0], "a cycle on");
    assert_eq!(out[2], out[0], "a cycle back");
    assert_eq!(out[3], 1.0, "three cycles and a quarter");
}

/// A non-finite phase reads as 0, and the next good phase reads as if it
/// had never come (rule 5).
#[test]
fn a_non_finite_phase_reads_as_zero() {
    let out = read(rise_jump_fall(), |frame| match frame % 3 {
        0 => f32::NAN,
        1 => f32::INFINITY,
        _ => 0.25,
    });
    assert_eq!(&out[..3], &[0.0, 0.0, 1.0]);
}

/// Unpatched, the curve follows the bar: at 120 BPM in 4/4 a bar is 2 s,
/// so the straight default rise reads the bar's phase, 0.05 after 0.1 s
/// (rule 1).
#[test]
fn an_unpatched_curve_follows_the_bar() {
    let render = Harness::new(&CURVE)
        .frames(FRAMES)
        .transport(TransportSettings::default())
        .render();
    let out = render.output(output!(CURVE, "out"));
    assert_eq!(out[0], 0.0);
    let last = out[FRAMES - 1];
    assert!((last - 0.05).abs() < 1e-3, "{last}");
    assert!(out.windows(2).all(|pair| pair[1] >= pair[0]), "it only rises");
}

/// The display `position` is where the last frame read the curve.
#[test]
fn the_display_is_where_it_reads() {
    let reader = CurveReader {
        position: 0.4,
        ..CurveReader::default()
    };
    let mut values = [0.0];
    reader.displays(&mut values);
    assert_eq!(values, [0.4]);
}
