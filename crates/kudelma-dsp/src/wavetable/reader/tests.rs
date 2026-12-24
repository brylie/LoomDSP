use super::*;
use crate::fft::{Complex, Fft};
use crate::random::Rng;
use crate::wavetable::levels::LevelBuilder;
use std::f64::consts::TAU;

/// Samples in a render: a power of two, so a phase of `n·k / M` is exact.
const M: usize = 65_536;

/// A frame of 2,048 samples with harmonic `h` at `amplitude(h)`, as sines.
fn frame_of(amplitude: impl Fn(usize) -> f64) -> Vec<f32> {
    let weights: Vec<f64> = (0..1_024).map(|h| if h == 0 { 0.0 } else { amplitude(h) }).collect();
    (0..FRAME)
        .map(|n| {
            let sum: f64 = weights
                .iter()
                .enumerate()
                .filter(|(_, w)| **w != 0.0)
                .map(|(h, w)| w * (TAU * ((h * n) % FRAME) as f64 / FRAME as f64).sin())
                .sum();
            sum as f32
        })
        .collect()
}

/// Harmonics 1 to 1,023 at `1/h`.
fn saw() -> Vec<f32> {
    frame_of(|h| 0.5 / h as f64)
}

/// Harmonics 1 to 1,023 all at one level: the hardest frame to read.
fn flat() -> Vec<f32> {
    frame_of(|_| 0.002)
}

/// The levels of the frames in `frames`, one after another.
fn levels_of(frames: &[f32]) -> Vec<f32> {
    let mut builder = LevelBuilder::new(FRAME);
    let mut levels = vec![0.0; frames.len() / FRAME * UPPER_SAMPLES];
    for (frame, out) in frames.chunks(FRAME).zip(levels.chunks_mut(UPPER_SAMPLES)) {
        builder.build(frame, out);
    }
    levels
}

/// `M` samples of `table` read with a phase that goes round `k` times.
fn render(table: &TableView<'_>, k: usize) -> Vec<f32> {
    let mut reader = Reader::new(48_000.0);
    (0..M)
        .map(|n| reader.tick(table, ((n * k) % M) as f32 / M as f32, 0.0))
        .collect()
}

/// The power in each bin of `samples`, up to half of them.
fn power(samples: &[f32]) -> Vec<f64> {
    let mut points: Vec<Complex> = samples.iter().map(|&x| Complex::new(f64::from(x), 0.0)).collect();
    Fft::new(samples.len()).forward(&mut points);
    points[..samples.len() / 2]
        .iter()
        .map(|p| p.re * p.re + p.im * p.im)
        .collect()
}

/// The loudest bin that is not a harmonic of `k`, from bin 1 to `fraction` of
/// the render, relative to the fundamental, in dB. At 48 kHz, 20 kHz is a
/// fraction of 20/48; at 44.1 kHz, of 20/44.1.
fn alias_db(power: &[f64], k: usize, fraction: f64) -> f64 {
    let top = ((fraction * M as f64) as usize).min(power.len());
    let worst = (1..top).filter(|i| i % k != 0).map(|i| power[i]).fold(0.0, f64::max);
    10.0 * (worst / power[k]).log10()
}

/// The first step of level pair `a`, `a + 1`, as [`Reader::pick`] sets it.
fn start(a: usize) -> f64 {
    let stop0 = 0.5 / LEVELS[0].top as f64;
    if a == 0 {
        stop0 * LEVELS[1].top as f64 / LEVELS[0].top as f64
    } else {
        0.5 / LEVELS[a - 1].top as f64
    }
}

/// The last step of level pair `a`, `a + 1`.
fn end(a: usize) -> f64 {
    0.5 / LEVELS[a].top as f64
}

/// The steps the aliasing criteria are measured at: in each level pair, the
/// five weights 0.01, 0.25, 0.5, 0.75, and 0.99, each moved to the nearest odd
/// number of cycles in `M`, so no alias lands on a harmonic. This is the grid
/// of the research snapshot.
fn grid() -> Vec<usize> {
    let mut steps = Vec::new();
    for a in 0..TOP_LEVEL {
        let (low, high) = (start(a), end(a));
        for weight in [0.01, 0.25, 0.5, 0.75, 0.99] {
            let wanted = low * (high / low).powf(weight);
            let mut k = (wanted * M as f64).round() as usize | 1;
            if k as f64 / M as f64 > high {
                k -= 2;
            } else if k as f64 / M as f64 <= low {
                k += 2;
            }
            steps.push(k);
        }
    }
    steps
}

/// Criteria "A saw frame" and "A flat frame", on [`grid`]. The saw aliases
/// below -75 dB from a step of 1/1,600 to 1/4, and below -68 dB at every step
/// up to 1/4. The flat frame aliases below -60 dB from 1/720 to 1/4. Each is
/// measured up to 20 kHz at 48 kHz and at 44.1 kHz.
#[test]
fn saw_and_flat_frames_alias_below_their_limits() {
    for (name, frame) in [("saw", saw()), ("flat", flat())] {
        let levels = levels_of(&frame);
        let table = TableView::stored(&frame, &levels, 1).unwrap();
        for k in grid() {
            let step = k as f64 / M as f64;
            let limit = match name {
                "saw" if step >= 1.0 / 1_600.0 => -75.0,
                "saw" => -68.0,
                _ if step >= 1.0 / 720.0 => -60.0,
                _ => continue,
            };
            let power = power(&render(&table, k));
            for fraction in [20.0 / 48.0, 20.0 / 44.1] {
                let db = alias_db(&power, k, fraction);
                assert!(
                    db < limit,
                    "{name} at a step of {k}/{M}: aliasing at {db:.1} dB, over {limit}"
                );
            }
        }
    }
}

/// The gain the Catmull-Rom cubic gives a sine of `f` cycles a sample: the
/// transform of its kernel, `2 ∫ k(x) cos(2πfx) dx` from 0 to 2, by Simpson's
/// rule.
fn cubic_gain(f: f64) -> f64 {
    let kernel = |x: f64| {
        if x < 1.0 {
            1.5 * x * x * x - 2.5 * x * x + 1.0
        } else {
            -0.5 * x * x * x + 2.5 * x * x - 4.0 * x + 2.0
        }
    };
    let n = 2_000;
    let h = 2.0 / n as f64;
    let sum: f64 = (0..=n)
        .map(|i| {
            let x = i as f64 * h;
            let weight = if i == 0 || i == n {
                1.0
            } else if i % 2 == 1 {
                4.0
            } else {
                2.0
            };
            weight * kernel(x) * (TAU * f * x).cos()
        })
        .sum();
    2.0 * sum * h / 3.0
}

/// The gain of harmonic `h` at a phase `step`: each level that holds it, by its
/// weight in the mix, dulled by the cubic at its samples per cycle. `gains`
/// keeps the cubic's gain for each level length and harmonic once worked out.
fn harmonic_gain(step: f32, h: usize, gains: &mut std::collections::BTreeMap<(usize, usize), f64>) -> f64 {
    let (a, weight) = Reader::pick(step);
    let mut of = |level: usize| {
        let spec = LEVELS[level];
        if h > spec.top.min(1_023) {
            return 0.0;
        }
        *gains
            .entry((spec.length, h))
            .or_insert_with(|| cubic_gain(h as f64 / spec.length as f64))
    };
    let low = of(a);
    if weight > 0.0 {
        (1.0 - f64::from(weight)) * low + f64::from(weight) * of(a + 1)
    } else {
        low
    }
}

/// Criterion "The top band": from a step of 1/1,400, every harmonic up to 0.26
/// of the sample rate plays within 1.5 dB of its level in the frame. The step
/// is swept in steps of 1/96 of an octave up to 1/4.
#[test]
fn the_top_band_stays_within_1_5_db() {
    let mut gains = std::collections::BTreeMap::new();
    let mut step = 1.0f64 / 1_400.0;
    while step < 0.25 {
        let s = step as f32;
        let mut h = 1;
        while h as f64 * step <= 0.26 {
            let db = 20.0 * harmonic_gain(s, h, &mut gains).log10();
            assert!(db.abs() <= 1.5, "step 1/{:.0}, harmonic {h}: {db:.2} dB", 1.0 / step);
            h += 1;
        }
        step *= 2f64.powf(1.0 / 96.0);
    }
}

/// The model of the top band holds in a render: a frame with one harmonic,
/// read at a step in a level pair, plays it at the gain the model gives,
/// within 0.05 dB. Steps 41 and 75 lie inside pairs 1-2 and 3-4. Harmonic 600
/// lies between the tops of levels 1 and 2, and 300 between those of levels 3
/// and 4, so only the lower level plays them, by `1 - weight`. Levels 3 and 4
/// have unequal lengths, so harmonic 200 there pins which length each weight
/// goes with.
#[test]
fn a_render_plays_the_gain_the_model_gives() {
    let mut gains = std::collections::BTreeMap::new();
    for (k, h) in [(41, 300), (41, 600), (75, 300), (75, 200), (401, 40), (4_001, 3)] {
        let frame = frame_of(|harmonic| if harmonic == h { 0.5 } else { 0.0 });
        let levels = levels_of(&frame);
        let table = TableView::stored(&frame, &levels, 1).unwrap();
        let power = power(&render(&table, k));
        let measured = power[k * h].sqrt() * 2.0 / M as f64 / 0.5;
        let model = harmonic_gain(k as f32 / M as f32, h, &mut gains);
        let db = 20.0 * (measured / model).log10();
        assert!(db.abs() < 0.05, "harmonic {h} at {k}/{M}: off the model by {db:.3} dB");
    }
}

/// Criterion "A pitch sweep": at every change of level pair, the weight
/// reaches 1 on the last level of one pair exactly where the next pair starts
/// at 0, so both sides play level `a + 1` alone.
#[test]
fn a_pitch_sweep_has_no_jump() {
    for (a, &edge) in STOPS.iter().enumerate().take(TOP_LEVEL - 1) {
        assert_eq!(Reader::pick(edge), (a, 1.0), "the end of pair {a}");
        let (next, weight) = Reader::pick(edge.next_up());
        assert_eq!(next, a + 1, "past the end of pair {a}");
        assert!(weight < 1e-5, "pair {next} starts at {weight}");
    }
    assert_eq!(Reader::pick(STOPS[TOP_LEVEL - 1].next_down()).0, TOP_LEVEL - 1);
    assert_eq!(Reader::pick(STOPS[TOP_LEVEL - 1]), (TOP_LEVEL, 0.0));
}

/// The constants of [`Reader::pick`] are what they stand for: each stop is
/// `0.5 / h`, and each pair's start and span come from its tops, to within the
/// rounding of one `f32`.
#[test]
fn the_pick_constants_match_the_tops() {
    for (level, spec) in LEVELS.iter().enumerate() {
        assert_eq!(
            f64::from(STOPS[level]),
            f64::from(0.5 / spec.top as f32),
            "stop {level}"
        );
    }
    for a in 0..TOP_LEVEL {
        let inverse_start = 1.0 / start(a);
        let inverse_span = 1.0 / (end(a) / start(a)).ln();
        for (name, got, wanted) in [
            ("start", INVERSE_STARTS[a], inverse_start),
            ("span", INVERSE_SPANS[a], inverse_span),
        ] {
            let error = (f64::from(got) - wanted).abs() / wanted;
            assert!(error < 1e-6, "pair {a}: 1/{name} is {got}, not {wanted}");
        }
    }
}

/// The const functions behind the reader's tables give at run time what the
/// tables hold, so a change to one of them is checked by a test as well as by
/// the build. Each offset is where [`offset`] puts its level.
#[test]
fn the_reader_tables_match_their_functions() {
    assert_eq!(stops(), STOPS);
    assert_eq!(inverse_starts(), INVERSE_STARTS);
    assert_eq!(offsets(true), WITH_LEVEL_0);
    assert_eq!(offsets(false), WITHOUT_LEVEL_0);
    let pairs = WITH_LEVEL_0.iter().zip(&WITHOUT_LEVEL_0).enumerate().skip(1);
    for (level, (&with, &without)) in pairs {
        assert_eq!(
            (with, without),
            (offset(level, true), offset(level, false)),
            "level {level}"
        );
    }
}

/// The frame stride and the level offsets: at a step where level 7 plays
/// alone, a stored and a resized view of two different frames read exactly the
/// samples of level 7 of each frame, at positions 0 and 1.
#[test]
fn each_frame_reads_its_own_level() {
    let frames: Vec<f32> = [noise_frame(4), noise_frame(5)].concat();
    let stored_levels = levels_of(&frames);
    let short: Vec<f32> = [noise_frame(6), noise_frame(7)]
        .iter()
        .flat_map(|frame| frame[..1_024].to_vec())
        .collect();
    let mut builder = LevelBuilder::new(1_024);
    let mut resized_levels = vec![0.0; 2 * ALL_SAMPLES];
    for (frame, out) in short.chunks(1_024).zip(resized_levels.chunks_mut(ALL_SAMPLES)) {
        builder.build(frame, out);
    }
    let level = 7;
    let step = STOPS[level - 1];
    assert_eq!(Reader::pick(step), (level - 1, 1.0), "level 7 alone");
    let length = LEVELS[level].length;
    let views = [
        (
            TableView::stored(&frames, &stored_levels, 1).unwrap(),
            &stored_levels,
            UPPER_SAMPLES,
            offset(level, false),
        ),
        (
            TableView::resized(&resized_levels, 2).unwrap(),
            &resized_levels,
            ALL_SAMPLES,
            offset(level, true),
        ),
    ];
    for (table, levels, stride, at) in views {
        for (position, frame) in [(0.0, 0), (1.0, 1)] {
            for n in 0..length {
                let mut reader = Reader::new(48_000.0);
                let phase = n as f32 / length as f32;
                reader.tick(&table, (phase - step).rem_euclid(1.0), position);
                let wanted = levels[frame * stride + at + n];
                assert_eq!(
                    reader.tick(&table, phase, position),
                    wanted,
                    "frame {frame}, sample {n}"
                );
            }
        }
    }
}

/// A frame of random samples from -1 to 1.
fn noise_frame(seed: u32) -> Vec<f32> {
    let mut rng = Rng::new(seed);
    (0..FRAME).map(|_| 2.0 * rng.draw() - 1.0).collect()
}

/// Criterion "Read back bit for bit": a frame of 2,048, at position 0 and at
/// position 1, gives exactly the stored samples, with a held phase on each
/// sample `n/2048`, and with a step of 1/4,096 on every second output.
#[test]
fn a_frame_of_2048_reads_back_bit_for_bit() {
    let frames: Vec<f32> = [noise_frame(1), noise_frame(2), noise_frame(3)].concat();
    let levels = levels_of(&frames);
    let table = TableView::stored(&frames, &levels, 1).unwrap();
    for (position, frame) in [(0.0, &frames[..FRAME]), (1.0, &frames[2 * FRAME..])] {
        for (n, &sample) in frame.iter().enumerate() {
            let mut reader = Reader::new(48_000.0);
            let phase = n as f32 / FRAME as f32;
            reader.tick(&table, phase, position);
            assert_eq!(reader.tick(&table, phase, position), sample, "held at sample {n}");
        }
        let mut reader = Reader::new(48_000.0);
        for i in 0..2 * FRAME {
            let out = reader.tick(&table, i as f32 / 4_096.0, position);
            if i % 2 == 0 {
                assert_eq!(out, frame[i / 2], "stepping, at sample {}", i / 2);
            }
        }
    }
}

/// A table of one frame that is a sine at level 0 and holds levels made from a
/// ramp, so a read says which level played.
fn telltale() -> (Vec<f32>, Vec<f32>) {
    let sine: Vec<f32> = (0..FRAME)
        .map(|n| (TAU * n as f64 / FRAME as f64).sin() as f32)
        .collect();
    (sine, levels_of(&saw()))
}

/// Criterion "The guards". A step of 0, and a phase that is not a number,
/// play level 0; a phase of 1.25 reads as 0.25; a step of 0.3 plays the top
/// level alone; the first sample after `reset` reads level 0; a position of 1
/// reads the last frame alone.
#[test]
fn the_guards_hold() {
    assert_eq!(Reader::pick(0.0), (0, 0.0));
    assert_eq!(Reader::pick(f32::NAN), (0, 0.0));
    assert_eq!(Reader::pick(-0.1), (0, 0.0));
    assert_eq!(Reader::pick(0.3), (TOP_LEVEL, 0.0));
    assert_eq!(Reader::pick(1.0 / 4_096.0), (0, 0.0));

    let (sine, levels) = telltale();
    let table = TableView::stored(&sine, &levels, 1).unwrap();
    let mut reader = Reader::new(48_000.0);
    reader.tick(&table, 0.5, 0.0);
    // A jump to a phase that is not a number reads level 0 at phase 0.
    assert_eq!(reader.tick(&table, f32::NAN, 0.0), sine[0]);
    assert_eq!(reader.tick(&table, f32::INFINITY, 0.0), sine[0]);
    let mut reader = Reader::new(48_000.0);
    reader.tick(&table, 0.25, 0.0);
    assert_eq!(
        reader.tick(&table, 1.25, 0.0),
        sine[512],
        "1.25 reads as 0.25, a step of 0"
    );

    // After a large step, the first sample after reset reads level 0 again.
    reader.tick(&table, 0.55, 0.0);
    assert_ne!(reader.tick(&table, 0.85, 0.0), sine[(0.85 * FRAME as f32) as usize]);
    reader.reset();
    assert_eq!(reader.tick(&table, 0.75, 0.0), sine[1_536], "fresh after reset");

    // Position 1 reads the last frame alone, and position 0.5 of two frames mixes them.
    let two: Vec<f32> = [vec![1.0; FRAME], vec![-1.0; FRAME]].concat();
    let two_levels = levels_of(&two);
    let table = TableView::stored(&two, &two_levels, 2).unwrap();
    assert_eq!(table.frames(), 2);
    assert_eq!(table.id(), 2);
    for (position, wanted) in [
        (1.0, -1.0),
        (2.0, -1.0),
        (0.0, 1.0),
        (-1.0, 1.0),
        (f32::NAN, 1.0),
        (0.5, 0.0),
    ] {
        let mut reader = Reader::new(48_000.0);
        assert_eq!(reader.tick(&table, 0.3, position), wanted, "position {position}");
    }
}

/// A view needs a whole number of frames, at least one.
#[test]
fn a_view_needs_whole_frames() {
    assert!(TableView::stored(&[0.0; FRAME], &[0.0; UPPER_SAMPLES - 1], 1).is_none());
    assert!(TableView::stored(&[], &[], 1).is_none());
    assert!(TableView::resized(&[0.0; ALL_SAMPLES + 1], 1).is_none());
    let resized = vec![0.25; 2 * ALL_SAMPLES];
    let table = TableView::resized(&resized, 3).unwrap();
    assert_eq!(table.frames(), 2);
    assert_eq!(Reader::new(48_000.0).tick(&table, 0.4, 0.7), 0.25);
}

/// Two one-frame tables of constant `1` and `-1`, at every level.
fn constants() -> (Vec<f32>, Vec<f32>, Vec<f32>, Vec<f32>) {
    let (up, down) = (vec![1.0; FRAME], vec![-1.0; FRAME]);
    let (up_levels, down_levels) = (levels_of(&up), levels_of(&down));
    (up, up_levels, down, down_levels)
}

/// Criterion "A swap", the reader's part. A swap from a table of 1 to one of
/// -1 moves in a straight line, in steps of 2 over the samples in 5 ms, from
/// the held last output, and reaches -1 after 5 ms. As in a cable change, the
/// first sample of the ramp is the held value.
#[test]
fn a_swap_ramps_in_a_straight_line() {
    let (up, up_levels, down, down_levels) = constants();
    let one = TableView::stored(&up, &up_levels, 1).unwrap();
    let minus_one = TableView::stored(&down, &down_levels, 2).unwrap();
    let mut reader = Reader::new(48_000.0);
    assert_eq!(reader.tick(&one, 0.0, 0.0), 1.0);
    let ramp = 240;
    for k in 0..ramp {
        assert!(reader.is_ramping() || k == 0);
        let out = reader.tick(&minus_one, 0.0, 0.0);
        let wanted = 1.0 - 2.0 * k as f32 / ramp as f32;
        assert!(
            (out - wanted).abs() < 1e-6,
            "sample {k} of the ramp: {out}, not {wanted}"
        );
    }
    assert!(!reader.is_ramping());
    assert_eq!(reader.tick(&minus_one, 0.0, 0.0), -1.0);
}

/// The first table after `reset`, or after `new`, plays at once. `reset`
/// clears a ramp.
#[test]
fn the_first_table_after_reset_plays_at_once() {
    let (up, up_levels, down, down_levels) = constants();
    let one = TableView::stored(&up, &up_levels, 1).unwrap();
    let minus_one = TableView::stored(&down, &down_levels, 2).unwrap();
    let mut reader = Reader::new(48_000.0);
    assert_eq!(reader.tick(&minus_one, 0.0, 0.0), -1.0, "new");
    reader.tick(&one, 0.0, 0.0);
    assert!(reader.is_ramping());
    reader.reset();
    assert!(!reader.is_ramping());
    assert_eq!(reader.tick(&one, 0.0, 0.0), 1.0, "after reset");
}

/// A swap during a ramp starts a new ramp from the output at that sample.
#[test]
fn a_swap_during_a_ramp_starts_from_the_output() {
    let (up, up_levels, down, down_levels) = constants();
    let one = TableView::stored(&up, &up_levels, 1).unwrap();
    let minus_one = TableView::stored(&down, &down_levels, 2).unwrap();
    let one_again = TableView::stored(&up, &up_levels, 3).unwrap();
    let mut reader = Reader::new(48_000.0);
    reader.tick(&one, 0.0, 0.0);
    let mut out = 0.0;
    for _ in 0..60 {
        out = reader.tick(&minus_one, 0.0, 0.0);
    }
    assert_eq!(reader.tick(&one_again, 0.0, 0.0), out, "the held output");
    let second = reader.tick(&one_again, 0.0, 0.0);
    let wanted = out + (1.0 - out) / 240.0;
    assert!((second - wanted).abs() < 1e-6, "{second}, not {wanted}");
}

/// A table that replaces an output that is not a number plays at once, as a
/// cable change does: a ramp from it would only spread the broken value.
#[test]
fn a_swap_from_a_broken_value_switches_at_once() {
    let (_, _, down, down_levels) = constants();
    let broken = vec![f32::NAN; FRAME];
    let broken_levels = vec![f32::NAN; UPPER_SAMPLES];
    let nan = TableView::stored(&broken, &broken_levels, 1).unwrap();
    let minus_one = TableView::stored(&down, &down_levels, 2).unwrap();
    let mut reader = Reader::new(48_000.0);
    assert!(reader.tick(&nan, 0.0, 0.0).is_nan());
    assert_eq!(reader.tick(&minus_one, 0.0, 0.0), -1.0);
    assert!(!reader.is_ramping());
}

/// A table that replaces a broken output during a ramp plays at once: the
/// ramp ends with the broken value.
#[test]
fn a_ramp_ends_when_the_output_breaks() {
    let (up, up_levels, down, down_levels) = constants();
    let broken = vec![f32::NAN; FRAME];
    let broken_levels = vec![f32::NAN; UPPER_SAMPLES];
    let one = TableView::stored(&up, &up_levels, 1).unwrap();
    let nan = TableView::stored(&broken, &broken_levels, 2).unwrap();
    let minus_one = TableView::stored(&down, &down_levels, 3).unwrap();
    let mut reader = Reader::new(48_000.0);
    reader.tick(&one, 0.0, 0.0);
    reader.tick(&nan, 0.0, 0.0);
    assert!(reader.tick(&nan, 0.0, 0.0).is_nan());
    assert_eq!(reader.tick(&minus_one, 0.0, 0.0), -1.0);
    assert!(!reader.is_ramping());
}

/// A sample near the largest float reads back as it is: on a sample, the
/// cubic is not evaluated.
#[test]
fn a_huge_sample_reads_back() {
    let huge = vec![f32::MAX; FRAME];
    let huge_levels = vec![f32::MAX; UPPER_SAMPLES];
    let table = TableView::stored(&huge, &huge_levels, 1).unwrap();
    assert_eq!(Reader::new(48_000.0).tick(&table, 0.0, 0.0), f32::MAX);
}

/// A copy taken in a ramp goes on with it, sample for sample.
#[test]
fn a_copy_takes_over_the_ramp() {
    let (up, up_levels, down, down_levels) = constants();
    let one = TableView::stored(&up, &up_levels, 1).unwrap();
    let minus_one = TableView::stored(&down, &down_levels, 2).unwrap();
    let mut reader = Reader::new(48_000.0);
    reader.tick(&one, 0.0, 0.0);
    for _ in 0..30 {
        reader.tick(&minus_one, 0.0, 0.0);
    }
    let mut copy = Reader::new(48_000.0);
    copy.clone_from(&reader);
    for _ in 0..300 {
        assert_eq!(copy.tick(&minus_one, 0.1, 0.0), reader.tick(&minus_one, 0.1, 0.0));
    }
}

/// The ramp is 5 ms at each rate.
#[test]
fn the_ramp_is_5_ms() {
    for (rate, samples) in [(44_100.0, 221), (48_000.0, 240), (96_000.0, 480), (1.0, 1)] {
        assert_eq!(Reader::new(rate).ramp, samples, "at {rate} Hz");
    }
}
