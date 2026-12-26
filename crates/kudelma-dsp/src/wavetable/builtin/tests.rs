use super::*;
use crate::testing::{harmonic_db, harmonics, rms};
use crate::wavetable::levels::{FRAME, LevelBuilder, UPPER_SAMPLES, offset};

/// Frame `j` of `table`, levels 0 to 18.
fn frame(table: Builtin, j: usize) -> Vec<f32> {
    let mut out = vec![0.0; ALL_SAMPLES];
    BuiltinBuilder::new().build(table, j, &mut out);
    out
}

/// Every frame of `table`, each with its index.
fn frames(table: Builtin) -> impl Iterator<Item = (usize, Vec<f32>)> {
    let mut builder = BuiltinBuilder::default();
    (0..table.frames()).map(move |j| {
        let mut out = vec![0.0; ALL_SAMPLES];
        builder.build(table, j, &mut out);
        (j, out)
    })
}

/// The ideal shape of frame `j` of `table` at phase `p`, and the phases of its
/// jumps and corners.
fn shape(table: Builtin, j: usize, p: f64) -> (f64, Vec<f64>) {
    match (table, j) {
        (Builtin::Basic, 0) => ((TAU * p).sin(), vec![]),
        (Builtin::Basic, 1) => {
            let q = (p + 0.25).fract();
            (if q < 0.5 { 4.0 * q - 1.0 } else { 3.0 - 4.0 * q }, vec![0.25, 0.75])
        }
        (Builtin::Basic, 2) => (if p < 0.5 { 2.0 * p } else { 2.0 * p - 2.0 }, vec![0.5]),
        (Builtin::Basic, _) => (if p < 0.5 { 1.0 } else { -1.0 }, vec![0.0, 0.5]),
        (_, _) => {
            let w = pulse_width(j);
            ((if p < w { 1.0 } else { -1.0 }) - (2.0 * w - 1.0), vec![0.0, w])
        }
    }
}

/// Level 0's samples of frame `j` of `table` more than 64 samples from its
/// jumps and corners, each with its ideal shape there, and the gain that fits
/// the shape to them best.
fn far_from_edges(table: Builtin, j: usize, levels: &[f32]) -> (Vec<(f64, f64)>, f64) {
    let far: Vec<(f64, f64)> = levels[..FRAME]
        .iter()
        .enumerate()
        .filter_map(|(n, &x)| {
            let p = n as f64 / FRAME as f64;
            let (ideal, edges) = shape(table, j, p);
            let near = edges.iter().any(|&edge| {
                let distance = (p - edge).rem_euclid(1.0);
                distance.min(1.0 - distance) * FRAME as f64 <= 64.0
            });
            (!near).then_some((f64::from(x), ideal))
        })
        .collect();
    let gain =
        far.iter().map(|(x, ideal)| x * ideal).sum::<f64>() / far.iter().map(|(_, ideal)| ideal * ideal).sum::<f64>();
    (far, gain)
}

/// Criterion "The built-in tables", for every frame of all three tables:
/// nothing at harmonic 1,024, level 0's samples peak at 1 within 1e-6, and the
/// frame rises through its middle at phase 0. The middle of a sine sum is 0
/// there. A pulse jumps there, and a band-limited jump passes through its
/// middle: half-way between the pulse's high and low, `1 - 2w` with its mean
/// removed, times the frame's scale, within the 4e-3 of the shapes.
#[test]
fn every_frame_is_band_limited_peaks_at_1_and_rises_at_0() {
    for table in Builtin::ALL {
        for (j, levels) in frames(table) {
            let zero = &levels[..FRAME];
            let db = harmonic_db(harmonics(zero)[1_024], rms(zero));
            assert!(db < -140.0, "{table:?} {j}: harmonic 1,024 at {db:.1} dB");
            let (low, high) = zero
                .iter()
                .fold((f32::MAX, f32::MIN), |(low, high), &x| (low.min(x), high.max(x)));
            let peak = low.abs().max(high);
            assert!((peak - 1.0).abs() < 1e-6, "{table:?} {j}: peaks at {peak}");
            let (middle, within) = if table == Builtin::PulseWidth {
                let (_, gain) = far_from_edges(table, j, &levels);
                (gain * (1.0 - 2.0 * pulse_width(j)), 4e-3)
            } else {
                (0.0, 1e-6)
            };
            let off = (f64::from(zero[0]) - middle).abs();
            assert!(off < within, "{table:?} {j}: {} at phase 0, not {middle}", zero[0]);
            assert!(zero[1] > zero[FRAME - 1], "{table:?} {j}: falls at phase 0");
        }
    }
}

/// Criterion "The built-in tables": more than 64 samples from its jumps and
/// corners, each frame of Basic and of Pulse width is within 4e-3 of its shape,
/// scaled by the gain that fits it best.
#[test]
fn frames_follow_their_shapes_away_from_the_edges() {
    for table in [Builtin::Basic, Builtin::PulseWidth] {
        for (j, levels) in frames(table) {
            let (far, gain) = far_from_edges(table, j, &levels);
            let worst = far
                .iter()
                .map(|(x, ideal)| (x - gain * ideal).abs())
                .fold(0.0, f64::max);
            assert!(worst < 4e-3, "{table:?} {j}: off its shape by {worst:e}");
        }
    }
}

/// Criterion "The built-in tables": the last frame of Harmonics rises as
/// Basic's ramp does.
#[test]
fn the_last_harmonics_frame_is_a_rising_ramp() {
    let ramp = frame(Builtin::Basic, 2);
    let last = frame(Builtin::Harmonics, 63);
    let (a, b) = (&ramp[..FRAME], &last[..FRAME]);
    let dot = |x: &[f32], y: &[f32]| x.iter().zip(y).map(|(&p, &q)| f64::from(p) * f64::from(q)).sum::<f64>();
    let correlation = dot(a, b) / (dot(a, a) * dot(b, b)).sqrt();
    assert!(correlation > 0.99, "correlation {correlation}");
}

/// Criterion "The built-in tables": the mean of every Pulse width frame is
/// below 1e-8. Its sum has no mean, so what is left is the rounding of 2,048
/// samples to `f32`: up to 7.8e-10 on the target this was written on.
#[test]
fn pulse_width_frames_have_no_mean() {
    for (j, levels) in frames(Builtin::PulseWidth) {
        let mean = levels[..FRAME].iter().map(|&x| f64::from(x)).sum::<f64>() / FRAME as f64;
        assert!(mean.abs() < 1e-8, "frame {j}: mean {mean:e}");
    }
}

/// Rule 19: one factor scales every level of a frame. The sine's top level is
/// the sine again, and the square's is a sine of `4/π` over the square's peak,
/// 1.08.
#[test]
fn every_level_of_a_frame_shares_one_scale() {
    let top_peak = |levels: &[f32]| {
        levels[offset(18, true)..]
            .iter()
            .fold(0.0f32, |peak, &x| peak.max(x.abs()))
    };
    assert!((top_peak(&frame(Builtin::Basic, 0)) - 1.0).abs() < 1e-6);
    let square = top_peak(&frame(Builtin::Basic, 3));
    assert!(
        (square - 1.08).abs() < 0.005,
        "the square's top level peaks at {square}"
    );
}

/// The levels above 0 of a built-in frame are the levels `LevelBuilder` makes
/// from its level 0, within 1e-6: Basic's ramp, and frame 20 of Pulse width.
/// Each is its sum cut at the level's top, made two ways.
#[test]
fn built_in_levels_match_the_level_builder() {
    for (table, j) in [(Builtin::Basic, 2), (Builtin::PulseWidth, 20)] {
        let levels = frame(table, j);
        let mut built = vec![0.0; UPPER_SAMPLES];
        LevelBuilder::new(FRAME).build(&levels[..FRAME], &mut built);
        let worst = built
            .iter()
            .zip(&levels[FRAME..])
            .map(|(a, b)| (a - b).abs())
            .fold(0.0f32, f32::max);
        assert!(worst < 1e-6, "{table:?} {j}: the levels differ by {worst:e}");
    }
}

/// Frame `j` of Harmonics holds harmonics 1 to `j + 1` with the ramp's weights,
/// `(-1)^(h+1) / h` of the first, and nothing above them.
#[test]
fn harmonics_frames_hold_their_harmonics_only() {
    for j in [0, 1, 6, 31, 63] {
        let levels = frame(Builtin::Harmonics, j);
        let zero = &levels[..FRAME];
        let got = harmonics(zero);
        let first = got[1].im;
        for (h, c) in got.iter().enumerate().take(j + 2).skip(1) {
            let wanted = if h % 2 == 1 { 1.0 } else { -1.0 } / h as f64;
            assert!(
                (c.im / first - wanted).abs() < 1e-6,
                "frame {j}, harmonic {h}: {}",
                c.im / first
            );
            assert!(c.re.abs() < 1e-6, "frame {j}, harmonic {h} has a cosine part");
        }
        let loudness = rms(zero);
        for (h, c) in got.iter().enumerate().skip(j + 2) {
            let db = harmonic_db(*c, loudness);
            assert!(db < -140.0, "frame {j}: harmonic {h} at {db:.1} dB");
        }
    }
}

/// The frame counts, and the widths of Pulse width.
#[test]
fn tables_have_their_frames() {
    assert_eq!(Builtin::ALL.map(Builtin::frames), [4, 64, 64]);
    assert!((pulse_width(0) - 0.5).abs() < 1e-15);
    assert!((pulse_width(63) - 1.0 / 32.0).abs() < 1e-15);
}

/// The same frame gives the same bits twice.
#[test]
fn two_builds_give_the_same_bits() {
    let bits = |levels: Vec<f32>| -> Vec<u32> { levels.iter().map(|x| x.to_bits()).collect() };
    assert_eq!(
        bits(frame(Builtin::PulseWidth, 40)),
        bits(frame(Builtin::PulseWidth, 40))
    );
}

/// Each table's ID leads back to it, and no other name does.
#[test]
fn each_id_names_its_table() {
    for table in Builtin::ALL {
        assert_eq!(Builtin::from_id(table.id()), Some(table));
    }
    assert_eq!(Builtin::PulseWidth.id(), "pulse_width");
    for unknown in ["", "Basic", "pulse width", "saw"] {
        assert_eq!(Builtin::from_id(unknown), None, "{unknown:?}");
    }
}

/// A frame's shape alone is the level 0 that a whole build puts first, bit
/// for bit.
#[test]
fn a_shape_is_the_first_level() {
    let mut builder = BuiltinBuilder::new();
    let (mut all, mut shape) = (vec![0.0; ALL_SAMPLES], vec![0.0; FRAME]);
    for table in Builtin::ALL {
        for j in [0, 1, table.frames() - 1] {
            builder.build(table, j, &mut all);
            builder.build_shape(table, j, &mut shape);
            assert_eq!(shape, all[..FRAME], "{table:?} {j}");
        }
    }
}
