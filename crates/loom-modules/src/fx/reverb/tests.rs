use super::*;
use loom_core::testing::{BundleLayout, run_bundles};
use loom_core::{ProcessContext, Width};
use loom_dsp::random::Rng;
use loom_dsp::reverb::tap_level;

const RATE: f32 = 48_000.0;
/// Room, Hall, and Plate, by number.
const ALL_MODES: [f32; 3] = [0.0, 1.0, 2.0];

/// Every parameter at its default, then `changes` set.
fn params(changes: &[(usize, f32)]) -> Vec<f32> {
    let mut values: Vec<f32> = REVERB.params.iter().map(|p| p.default).collect();
    for &(index, value) in changes {
        values[index] = value;
    }
    values
}

/// A Reverb at `rate` with `changes` set, and reset, as the `Controller`
/// starts one.
fn reverb_at(rate: f32, changes: &[(usize, f32)]) -> Reverb {
    let mut reverb = Reverb::new(&ModuleConfig {
        sample_rate: rate,
        max_block: 512,
    });
    for (index, value) in params(changes).into_iter().enumerate() {
        reverb.set_param(index, value);
    }
    reverb.reset();
    reverb
}

/// Plays `left` and `right` through `reverb` in blocks of `block` frames,
/// calling `each_block` after each, and gives both sides of `out`.
fn play_with(
    reverb: &mut Reverb,
    left: &[f32],
    right: &[f32],
    block: usize,
    mut each_block: impl FnMut(&mut Reverb),
) -> [Vec<f32>; 2] {
    let layout = BundleLayout::new(vec![Width::STEREO]);
    let mut out = [vec![0.0; left.len()], vec![0.0; left.len()]];
    let mut start = 0;
    while start < left.len() {
        let end = (start + block).min(left.len());
        let [out_left, out_right] = &mut out;
        run_bundles(
            reverb,
            &ProcessContext::new(RATE, end - start, &[]),
            &layout,
            &[&left[start..end], &right[start..end]],
            &[true],
            &layout,
            &mut [&mut out_left[start..end], &mut out_right[start..end]],
        );
        each_block(reverb);
        start = end;
    }
    out
}

/// Plays `left` and `right` through `reverb` in blocks of 512 frames.
fn play(reverb: &mut Reverb, left: &[f32], right: &[f32]) -> [Vec<f32>; 2] {
    play_with(reverb, left, right, 512, |_| {})
}

/// Full-scale white noise from `seed`.
fn noise(seed: u32, frames: usize) -> Vec<f32> {
    let mut rng = Rng::new(seed);
    (0..frames).map(|_| rng.draw() * 2.0 - 1.0).collect()
}

/// The largest sample any line holds now.
fn line_peak(reverb: &Reverb) -> f32 {
    (0..LINES)
        .map(|line| reverb.memory.fdn.newest(line).abs())
        .fold(0.0, f32::max)
}

/// Every mode's lines are distinct primes at 44.1, 48, 96, and 192 kHz, at
/// size 0 and 100%, their reads fit their lines with the modulation at its
/// peak, and every pass lies within the span the absorption grid of
/// `loom_dsp::reverb` checks, 1.7 to 191 ms (rules 7 and 11).
#[test]
fn every_modes_lines_are_distinct_primes_that_fit() {
    for rate in [44_100.0, 48_000.0, 96_000.0, 192_000.0] {
        let mut reverb = reverb_at(rate, &[]);
        let sizes: Vec<usize> = reverb.memory.lines.iter().map(DelayLine::max_samples).collect();
        assert!(
            sizes.iter().all(|&n| n as f64 >= 0.33 * f64::from(rate)),
            "pre-delay {sizes:?}"
        );
        for mode in 0..MODES.len() as u32 {
            for size in [0.0, 100.0] {
                reverb.set_targets(mode, size);
                let lines = reverb.state.line_targets.map(|length| length as usize);
                let case = format!("{rate} Hz, {}, size {size}", MODES[mode as usize]);
                for (i, &length) in lines.iter().enumerate() {
                    assert!(reverb.primes.is_prime(length), "{case}: {length}");
                    assert!(!lines[..i].contains(&length), "{case}: {lines:?}");
                    let seconds = length as f64 / f64::from(rate);
                    assert!((0.0017..=0.191).contains(&seconds), "{case}: {seconds} s");
                }
                for targets in reverb.state.diffuser_targets {
                    assert!(targets.iter().all(|&t| reverb.primes.is_prime(t as usize)), "{case}");
                }
                let depth = SHAPES[mode as usize].depth * f64::from(rate);
                for (line, &length) in lines.iter().enumerate() {
                    let room = reverb.memory.fdn.longest(line);
                    assert!(length as f64 + depth + 2.0 <= room as f64, "{case}: line {line}");
                }
            }
        }
    }
}

/// The memory at 192 kHz stays under 2,000,000 bytes (rule 22).
#[test]
fn the_memory_at_192_khz_is_under_2_mb() {
    let reverb = reverb_at(192_000.0, &[]);
    let memory = &reverb.memory;
    let bytes = memory.lines.iter().map(DelayLine::heap_bytes).sum::<usize>()
        + memory.diffusers.iter().map(Diffuser::heap_bytes).sum::<usize>()
        + memory.fdn.heap_bytes()
        + reverb.primes.heap_bytes();
    assert!(bytes < 2_000_000, "{bytes} bytes");
    println!("Reverb memory at 192 kHz: {bytes} bytes");
}

/// Full-scale stereo noise at size 70% and decay 2.8 s: no line holds a
/// sample above 0.5, half the knee, after any frame, in any mode (rule 15).
#[test]
fn the_lines_keep_their_headroom_at_the_defaults() {
    let frames = (6.0 * RATE) as usize;
    let (left, right) = (noise(1, frames), noise(2, frames));
    for mode in ALL_MODES {
        let mut reverb = reverb_at(RATE, &[(Reverb::MODE, mode)]);
        let mut peak = 0.0f32;
        play_with(&mut reverb, &left, &right, 1, |reverb| {
            peak = peak.max(line_peak(reverb))
        });
        assert!(peak <= 0.5, "mode {mode}: a line held {peak}");
    }
}

/// Full-scale stereo noise for 60 s at decay 60 s, with Size swept from 0 to
/// 100% and back by a 0.5 Hz sine: no line holds more than 2 (rule 15).
#[test]
fn no_line_passes_the_ceiling_at_the_longest_decay() {
    let frames = (60.0 * RATE) as usize;
    let (left, right) = (noise(3, frames), noise(4, frames));
    for mode in ALL_MODES {
        let mut reverb = reverb_at(RATE, &[(Reverb::MODE, mode), (Reverb::DECAY, 60.0)]);
        let mut peak = 0.0f32;
        let mut frame = 0;
        play_with(&mut reverb, &left, &right, 8, |reverb| {
            peak = peak.max(line_peak(reverb));
            frame += 8;
            let phase = frame as f32 / RATE * 0.5 * core::f32::consts::TAU;
            // The next block plays at the swept size.
            reverb.set_param(Reverb::SIZE, 50.0 - 50.0 * phase.cos());
        });
        assert!(peak <= 2.0, "mode {mode}: a line held {peak}");
    }
}

/// A DC offset held at Hall's input at decay 60 s does not build up in the
/// network: the late part's DC stays below 0.001. The early taps pass the
/// offset as copies of the input, a fixed level that never builds (rule 5).
#[test]
fn the_network_holds_no_dc() {
    let offset = 0.5;
    let frames = (20.0 * RATE) as usize;
    let input = vec![offset; frames];
    let mut reverb = reverb_at(RATE, &[(Reverb::DECAY, 60.0), (Reverb::MIX, 1.0)]);
    let out = play(&mut reverb, &input, &input);
    let scale = reverb.state.scale_now;
    for (side, out) in out.iter().enumerate() {
        let taps = reverb.state.reflections[1][side].taps();
        let early: f32 = (0..taps.count())
            .map(|i| taps.sign(i) * tap_level(taps.seconds(i) * scale))
            .sum::<f32>()
            * EARLY_LEVEL
            * offset;
        let last = &out[frames - RATE as usize..];
        let dc = last.iter().map(|&x| f64::from(x)).sum::<f64>() / last.len() as f64;
        let late = dc - f64::from(early);
        assert!(late.abs() < 0.001, "side {side}: the late part's DC is {late}");
    }
}

/// A size change glides each line with a 200 ms time constant: after 200 ms
/// a line has 1/e of the way left, within 1%, and once settled it sits
/// exactly on its prime (rule 13).
#[test]
fn size_glides_with_a_200_ms_time_constant() {
    let mut reverb = reverb_at(RATE, &[(Reverb::SIZE, 0.0)]);
    let silence = vec![0.0; 64];
    play(&mut reverb, &silence, &silence);
    let from = reverb.state.lines_now;
    reverb.set_param(Reverb::SIZE, 100.0);
    let glide = vec![0.0; (0.2 * RATE) as usize];
    play(&mut reverb, &glide, &glide);
    let to = reverb.state.line_targets;
    for line in 0..LINES {
        let left = (to[line] - reverb.state.lines_now[line]) / (to[line] - from[line]);
        assert!(
            (left - (-1.0f64).exp()).abs() < 0.01,
            "line {line}: {left} of the way left"
        );
    }
    let settle = vec![0.0; (10.0 * RATE) as usize];
    play(&mut reverb, &settle, &settle);
    assert_eq!(reverb.state.lines_now, reverb.state.line_targets);
}

/// At rest nothing glides, and the absorption is not worked out again: the
/// decay and damping it was set for stay those of the knobs.
#[test]
fn a_settled_network_recomputes_nothing() {
    let mut reverb = reverb_at(RATE, &[]);
    let silence = vec![0.0; RATE as usize * 2];
    play(&mut reverb, &silence, &silence);
    assert!(!reverb.glide(), "nothing moves once settled");
    assert_eq!(reverb.state.last_decay, 2.8);
    assert_eq!(reverb.state.last_damping, 0.4);
}

/// The part of `signal` above 8 kHz: a fourth-order Butterworth high-pass,
/// two state-variable sections.
fn above_8_khz(signal: &[f32]) -> Vec<f32> {
    use loom_dsp::filter::svf::{Coefficients, Svf};
    let sections = [1.847_759, 0.765_367].map(|damping| (Svf::new(), Coefficients::new(8_000.0, damping, RATE)));
    let mut sections = sections;
    signal
        .iter()
        .map(|&x| sections.iter_mut().fold(x, |x, (svf, c)| svf.tick(x, *c).high))
        .collect()
}

/// A mode change glides the lengths to the new mode's and crossfades the
/// early taps over 50 ms, so it adds no click (rule 14). A click is broad,
/// so it shows above 8 kHz, where the 220 Hz sine and its reverb have almost
/// nothing, even while the glide bends their pitch and level. There the
/// change stays below -60 dBFS, where a step of 0.01 in the held output
/// would pass it several times over. What does reach the band is the bend
/// in the output's slope where the one-pole glide starts at its fastest,
/// about -70 dBFS from Hall, the mode with the longest lines.
#[test]
fn a_mode_change_does_not_click() {
    let frames = (3.0 * RATE) as usize;
    let half = frames / 2;
    let input: Vec<f32> = (0..frames)
        .map(|n| 0.5 * (n as f32 * 220.0 / RATE * core::f32::consts::TAU).sin())
        .collect();
    let peak = |signal: &[f32]| signal.iter().fold(0.0f32, |p, x| p.max(x.abs()));
    let window = half - 4800..half + (0.5 * RATE) as usize;
    let ceiling = 1e-3;

    let mut stepped = play(&mut reverb_at(RATE, &[(Reverb::MIX, 1.0)]), &input, &input)[0].clone();
    stepped[half..].iter_mut().for_each(|x| *x += 0.01);
    let step = peak(&above_8_khz(&stepped)[window.clone()]);
    assert!(step > 3.0 * ceiling, "a step of 0.01 shows only {step} above 8 kHz");

    for (from, to) in [(1.0, 0.0), (0.0, 2.0), (2.0, 1.0), (1.0, 2.0), (2.0, 0.0), (0.0, 1.0)] {
        let mut changing = reverb_at(RATE, &[(Reverb::MODE, from), (Reverb::MIX, 1.0)]);
        let mut out = play(&mut changing, &input[..half], &input[..half]);
        changing.set_param(Reverb::MODE, to);
        let second = play(&mut changing, &input[half..], &input[half..]);
        for (side, signal) in out.iter_mut().enumerate() {
            signal.extend_from_slice(&second[side]);
            let change = peak(&above_8_khz(signal)[window.clone()]);
            assert!(change < ceiling, "{from} to {to}, side {side}: {change} above 8 kHz");
        }
    }
}

/// A copy taken in the middle of a size glide and an early-tap blend plays on
/// bit for bit as the original (rule 20).
#[test]
fn a_copy_mid_glide_plays_on_exactly() {
    let frames = RATE as usize;
    let (left, right) = (noise(5, frames), noise(6, frames));
    let mut a = reverb_at(RATE, &[(Reverb::MODE, 0.0)]);
    play(&mut a, &left, &right);
    a.set_param(Reverb::MODE, 1.0);
    a.set_param(Reverb::SIZE, 20.0);
    play(&mut a, &left[..1000], &right[..1000]);
    assert!(a.state.early.leaving().is_some(), "the early taps are mid-blend");
    let mut b = reverb_at(RATE, &[]);
    assert!(b.copy_state_from(&a));
    let (x, y) = (play(&mut a, &left, &right), play(&mut b, &left, &right));
    for side in 0..2 {
        assert!(
            x[side].iter().zip(&y[side]).all(|(p, q)| p.to_bits() == q.to_bits()),
            "side {side}"
        );
    }
    assert!(!b.copy_state_from(&reverb_at(44_100.0, &[])), "another rate refuses");
}

/// A reset is a new Reverb: the same input gives the same output.
#[test]
fn a_reset_is_a_new_reverb() {
    let frames = RATE as usize / 2;
    let (left, right) = (noise(7, frames), noise(8, frames));
    let mut used = reverb_at(RATE, &[(Reverb::MODE, 0.0)]);
    play(&mut used, &left, &right);
    used.reset();
    let mut fresh = reverb_at(RATE, &[(Reverb::MODE, 0.0)]);
    let (x, y) = (play(&mut used, &left, &right), play(&mut fresh, &left, &right));
    assert_eq!(x, y);
}
