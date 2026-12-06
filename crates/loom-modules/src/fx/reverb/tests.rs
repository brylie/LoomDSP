use super::*;
use loom_core::testing::{BundleLayout, run_bundles};
use loom_core::{ProcessContext, Width};
use loom_dsp::random::Rng;
use loom_dsp::reverb::tap_level;

const RATE: f32 = 48_000.0;
/// Room, Hall, Plate, and Cloud, by number.
const ALL_MODES: [f32; 4] = [0.0, 1.0, 2.0, 3.0];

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
/// `loom_dsp::reverb` checks, 1.7 to 195 ms. Cloud's all-passes in the lines
/// are primes too, distinct from every other length, and fit their memory
/// (rules 7, 10, and 11).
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
                    assert!((0.0017..=0.195).contains(&seconds), "{case}: {seconds} s");
                }
                for targets in reverb.state.diffuser_targets {
                    assert!(targets.iter().all(|&t| reverb.primes.is_prime(t as usize)), "{case}");
                }
                let depth = SHAPES[mode as usize].depth * f64::from(rate);
                for (line, &length) in lines.iter().enumerate() {
                    let room = reverb.memory.fdn.longest(line);
                    assert!(length as f64 + depth + 2.0 <= room as f64, "{case}: line {line}");
                }
                if mode == CLOUD {
                    let inline = reverb.state.inline_targets.map(|length| length as usize);
                    let diffusers: Vec<usize> = reverb
                        .state
                        .diffuser_targets
                        .iter()
                        .flatten()
                        .map(|&t| t as usize)
                        .collect();
                    for (line, &length) in inline.iter().enumerate() {
                        assert!(reverb.primes.is_prime(length), "{case}: in-line {length}");
                        assert!(!inline[..line].contains(&length), "{case}: {inline:?}");
                        assert!(!lines.contains(&length), "{case}: {length} is a line's");
                        assert!(!diffusers.contains(&length), "{case}: {length} is a diffuser's");
                        let pass = (lines[line] + length) as f64 / f64::from(rate);
                        assert!(pass <= 0.195, "{case}: a pass of {pass} s");
                        assert!(
                            length <= reverb.memory.fdn.longest_inline(line),
                            "{case}: in-line {line}"
                        );
                    }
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

/// A size change glides each line through two one-poles in series, each
/// of 140 ms (rule 13):
/// - it starts from rest: on the first frame of Size 0 to 100% in Hall, no
///   read moves by more than 0.001 samples, so the pitch never steps;
/// - its fastest read speed is the critically damped peak, the distance
///   over e × τ, within 1%: about 0.24 samples a sample for the longest
///   line;
/// - after 140 ms, (1 + 1) / e of the way is left, within 1%;
/// - once settled, each line sits exactly on its prime.
#[test]
fn size_glides_critically_damped() {
    let mut reverb = reverb_at(RATE, &[(Reverb::SIZE, 0.0)]);
    let silence = vec![0.0; 64];
    play(&mut reverb, &silence, &silence);
    let from = reverb.state.lines_now;
    reverb.set_param(Reverb::SIZE, 100.0);
    let tau = (GLIDE_SECONDS * f64::from(RATE)) as usize;
    let mut speeds = vec![[0.0f64; LINES]];
    let mut last = from;
    let glide = vec![0.0; tau];
    play_with(&mut reverb, &glide, &glide, 1, |reverb| {
        let now = reverb.state.lines_now;
        speeds.push(core::array::from_fn(|line| (now[line] - last[line]).abs()));
        last = now;
    });
    let to = reverb.state.line_targets;
    for line in 0..LINES {
        let first = speeds[1][line];
        assert!(first < 0.001, "line {line}: {first} samples on the first frame");
        let fastest = speeds.iter().map(|speed| speed[line]).fold(0.0, f64::max);
        let peak = (to[line] - from[line]).abs() / (core::f64::consts::E * tau as f64);
        assert!(
            (fastest / peak - 1.0).abs() < 0.01,
            "line {line}: fastest {fastest}, peak {peak}"
        );
        let left = (to[line] - reverb.state.lines_now[line]) / (to[line] - from[line]);
        assert!(
            (left - 2.0 * (-1.0f64).exp()).abs() < 0.01,
            "line {line}: {left} of the way left"
        );
    }
    let settle = vec![0.0; (10.0 * RATE) as usize];
    play(&mut reverb, &settle, &settle);
    assert_eq!(reverb.state.lines_now, reverb.state.line_targets);
    assert_eq!(reverb.state.lines_mid, reverb.state.line_targets);
}

/// At rest nothing glides, and the absorption is not worked out again: the
/// decay and damping it was set for stay those of the knobs.
#[test]
fn a_settled_network_recomputes_nothing() {
    for mode in [1.0, 3.0] {
        let mut reverb = reverb_at(RATE, &[(Reverb::MODE, mode)]);
        let silence = vec![0.0; RATE as usize * 2];
        play(&mut reverb, &silence, &silence);
        assert!(!reverb.glide(), "mode {mode}: nothing moves once settled");
        assert_eq!(reverb.state.last_decay, 2.8, "mode {mode}");
        assert_eq!(reverb.state.last_damping, 0.4, "mode {mode}");
        let share = if mode == 3.0 { 1.0 } else { 0.0 };
        assert_eq!(reverb.state.last_inline_share, share, "mode {mode}");
    }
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

/// The 220 Hz sine at 0.5 the mode-change tests play, on both sides.
fn sine_220(frames: usize) -> Vec<f32> {
    (0..frames)
        .map(|n| 0.5 * (n as f32 * 220.0 / RATE * core::f32::consts::TAU).sin())
        .collect()
}

/// `input` on both sides through a Reverb at mix 1 that starts in `mode`
/// and changes to each `(frame, mode)` in turn.
fn play_changes(mode: f32, input: &[f32], changes: &[(usize, f32)]) -> [Vec<f32>; 2] {
    let mut reverb = reverb_at(RATE, &[(Reverb::MODE, mode), (Reverb::MIX, 1.0)]);
    let mut out = [Vec::new(), Vec::new()];
    let mut start = 0;
    for &(frame, next) in changes.iter().chain(&[(input.len(), mode)]) {
        let part = play(&mut reverb, &input[start..frame], &input[start..frame]);
        for (side, played) in out.iter_mut().zip(part) {
            side.extend(played);
        }
        reverb.set_param(Reverb::MODE, next);
        start = frame;
    }
    out
}

/// The largest absolute value in `signal`.
fn peak(signal: &[f32]) -> f32 {
    signal.iter().fold(0.0f32, |p, x| p.max(x.abs()))
}

/// The ceiling above 8 kHz that a mode change stays below: -60 dBFS.
const CLICK_CEILING: f32 = 1e-3;

/// A mode change glides the lengths to the new mode's and crossfades the
/// early taps and Cloud's all-passes in the lines over 50 ms, so it adds no
/// click (rule 14). A click is broad,
/// so it shows above 8 kHz, where the 220 Hz sine and its reverb have almost
/// nothing, even while the glide bends their pitch and level. There the
/// change stays below -60 dBFS, where a step of 0.01 in the held output
/// would pass it several times over. The glide starts from rest, so the
/// output's slope never bends at once either.
#[test]
fn a_mode_change_does_not_click() {
    let input = sine_220((3.0 * RATE) as usize);
    let half = input.len() / 2;
    let window = half - 4800..half + (0.5 * RATE) as usize;

    let mut stepped = play_changes(1.0, &input, &[])[0].clone();
    stepped[half..].iter_mut().for_each(|x| *x += 0.01);
    let step = peak(&above_8_khz(&stepped)[window.clone()]);
    assert!(
        step > 3.0 * CLICK_CEILING,
        "a step of 0.01 shows only {step} above 8 kHz"
    );

    let pairs = [
        (1.0, 0.0),
        (0.0, 2.0),
        (2.0, 1.0),
        (1.0, 2.0),
        (2.0, 0.0),
        (0.0, 1.0),
        (1.0, 3.0),
        (3.0, 1.0),
        (2.0, 3.0),
        (3.0, 0.0),
    ];
    for (from, to) in pairs {
        for (side, signal) in play_changes(from, &input, &[(half, to)]).iter().enumerate() {
            let change = peak(&above_8_khz(signal)[window.clone()]);
            assert!(
                change < CLICK_CEILING,
                "{from} to {to}, side {side}: {change} above 8 kHz"
            );
        }
    }
}

/// A change back while the stages' blend runs turns the blend round from
/// where it is, with no reset, and the lengths turn round from where they
/// are, so Hall to Room and back, Hall to Cloud and back, and Cloud to Hall
/// and back, each 20 ms later, stay below the click ceiling (rule 14).
#[test]
fn a_change_back_mid_blend_does_not_click() {
    let input = sine_220((3.0 * RATE) as usize);
    let half = input.len() / 2;
    let back = half + (0.02 * RATE) as usize;
    let window = half - 4800..half + (0.5 * RATE) as usize;
    for (from, to) in [(1.0, 0.0), (1.0, 3.0), (3.0, 1.0)] {
        for (side, signal) in play_changes(from, &input, &[(half, to), (back, from)])
            .iter()
            .enumerate()
        {
            let change = peak(&above_8_khz(signal)[window.clone()]);
            assert!(
                change < CLICK_CEILING,
                "{from} to {to} and back, side {side}: {change} above 8 kHz"
            );
        }
    }
}

/// A change to a third mode while the blend runs keeps the stage with the
/// larger share and drops the other at once (rule 14). Room to Hall, then
/// Plate 10 ms later, drops Hall's taps at their share then,
/// `(1 - cos(π × 480 / 2400)) / 2`, about 0.095. Hall to Cloud, then Room,
/// and Hall to Room, then Cloud, each 10 ms later, keep Hall, whose taps
/// jump from the rest of the blend to all of it, by that same share, and
/// drop the stage coming in, Cloud's all-passes in the lines or Room's
/// taps. Either way the output can step by at most that share of Hall's
/// early part: 0.5 times the sum of Hall's tap levels at size 70%, times
/// 1.25, the most a read rises above its points (rule 16), times the sine's
/// 0.5. The bound adds the sine's own largest step in the mode it starts
/// in, raised a third for the pitch the lengths bend while they glide.
#[test]
fn a_third_mode_mid_blend_steps_by_at_most_the_dropped_share() {
    let input = sine_220((3.0 * RATE) as usize);
    let half = input.len() / 2;
    let third = half + (0.01 * RATE) as usize;
    let step = |signal: &[f32]| signal.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0f32, f32::max);
    let into_blend = third - half;
    let dropped =
        0.5 - 0.5 * (core::f64::consts::PI * into_blend as f64 / (STAGE_FADE_SECONDS * f64::from(RATE))).cos();
    let scale = 0.25 + 0.75 * 0.7;
    let early_most = |side: usize| {
        let taps = *reverb_at(RATE, &[]).state.reflections[1][side].taps();
        let levels: f32 = (0..taps.count()).map(|i| tap_level(taps.seconds(i) * scale)).sum();
        EARLY_LEVEL * levels * 1.25 * 0.5
    };
    for (from, to, then) in [(0.0, 1.0, 2.0), (1.0, 3.0, 0.0), (1.0, 0.0, 3.0)] {
        let held = play_changes(from, &input, &[]);
        let changed = play_changes(from, &input, &[(half, to), (third, then)]);
        for side in 0..2 {
            let own = step(&held[side][half - 4800..half]);
            let bound = own * 4.0 / 3.0 + dropped as f32 * early_most(side);
            let worst = step(&changed[side][third - 4800..third + 4800]);
            assert!(
                worst <= bound,
                "{from} to {to}, then {then}, side {side}: a step of {worst} against {bound}"
            );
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
    assert!(a.state.blend.leaving().is_some(), "the early taps are mid-blend");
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

/// A reset is a new Reverb, in Room and in Cloud: the same input gives the
/// same output.
#[test]
fn a_reset_is_a_new_reverb() {
    let frames = RATE as usize / 2;
    let (left, right) = (noise(7, frames), noise(8, frames));
    for mode in [0.0, 3.0] {
        let mut used = reverb_at(RATE, &[(Reverb::MODE, mode)]);
        play(&mut used, &left, &right);
        used.reset();
        let mut fresh = reverb_at(RATE, &[(Reverb::MODE, mode)]);
        let (x, y) = (play(&mut used, &left, &right), play(&mut fresh, &left, &right));
        assert_eq!(x, y, "mode {mode}");
    }
}

/// True when `x` and `y` are the same, bit for bit, on both sides.
fn same_bits(x: &[Vec<f32>; 2], y: &[Vec<f32>; 2]) -> bool {
    (0..2).all(|side| x[side].iter().zip(&y[side]).all(|(p, q)| p.to_bits() == q.to_bits()))
}

/// A copy of Cloud plays on bit for bit as the original: once settled, and
/// 1000 frames into a fade from Hall, with its all-passes in the lines part
/// way in (rule 20).
#[test]
fn a_copy_of_cloud_plays_on_exactly() {
    let frames = RATE as usize;
    let (left, right) = (noise(9, frames), noise(10, frames));
    let mut settled = reverb_at(RATE, &[(Reverb::MODE, 3.0)]);
    play(&mut settled, &left, &right);
    let mut fading = reverb_at(RATE, &[(Reverb::MODE, 1.0)]);
    play(&mut fading, &left, &right);
    fading.set_param(Reverb::MODE, 3.0);
    play(&mut fading, &left[..1000], &right[..1000]);
    assert!(fading.state.blend.leaving().is_some(), "Cloud is fading in");
    for (name, mut a) in [("settled", settled), ("fading in", fading)] {
        let mut b = reverb_at(RATE, &[]);
        assert!(b.copy_state_from(&a));
        let (x, y) = (play(&mut a, &left, &right), play(&mut b, &left, &right));
        assert!(same_bits(&x, &y), "{name}");
    }
}

/// On Cloud's first frame its all-passes in the lines start empty and on
/// their lengths' targets, even when they held an old tail and Size moved
/// with the change, and their gain is 0.5 times Diffusion (rules 10 and 14).
#[test]
fn cloud_comes_in_empty_on_its_targets() {
    let frames = RATE as usize;
    let (left, right) = (noise(11, frames), noise(12, frames));
    // Cloud fills its all-passes, then Hall leaves them holding that tail.
    let mut a = reverb_at(RATE, &[(Reverb::MODE, 3.0), (Reverb::DIFFUSION, 40.0)]);
    play(&mut a, &left, &right);
    assert_eq!(a.state.settings.inline_gain, 0.5 * 0.4);
    a.set_param(Reverb::MODE, 1.0);
    play(&mut a, &left, &right);
    // A copy whose all-passes are cleared by hand is what coming in must give.
    let mut b = reverb_at(RATE, &[]);
    assert!(b.copy_state_from(&a));
    b.memory.fdn.reset_inline();
    for reverb in [&mut a, &mut b] {
        reverb.set_param(Reverb::MODE, 3.0);
        reverb.set_param(Reverb::SIZE, 20.0);
    }
    play(&mut a, &left[..1], &right[..1]);
    assert_eq!(a.state.inline_now, a.state.inline_targets);
    assert_eq!(a.state.inline_mid, a.state.inline_targets);
    play(&mut b, &left[..1], &right[..1]);
    let (x, y) = (play(&mut a, &left, &right), play(&mut b, &left, &right));
    assert!(same_bits(&x, &y), "Cloud came in with the old tail in its all-passes");
}

/// Cloud's all-passes in the lines are distinct primes, apart from the lines
/// and diffusers, fit their memory, and keep every pass within 195 ms at
/// every size from 0 to 100% in steps of 1, at 44.1, 48, 96, and 192 kHz
/// (rules 10 and 22).
#[test]
fn cloud_fits_at_every_size() {
    for rate in [44_100.0, 48_000.0, 96_000.0, 192_000.0] {
        let mut reverb = reverb_at(rate, &[]);
        for size in 0..=100 {
            reverb.set_targets(CLOUD, size as f32);
            let lines = reverb.state.line_targets.map(|length| length as usize);
            let inline = reverb.state.inline_targets.map(|length| length as usize);
            let case = format!("{rate} Hz, size {size}");
            for (line, &length) in inline.iter().enumerate() {
                assert!(reverb.primes.is_prime(length), "{case}: in-line {length}");
                assert!(!inline[..line].contains(&length), "{case}: {inline:?}");
                assert!(!lines.contains(&length), "{case}: {length} is a line's");
                assert!(
                    reverb
                        .state
                        .diffuser_targets
                        .iter()
                        .flatten()
                        .all(|&t| t as usize != length),
                    "{case}: {length} is a diffuser's"
                );
                let pass = (lines[line] + length) as f64 / f64::from(rate);
                assert!(pass <= 0.195, "{case}: a pass of {pass} s");
                assert!(
                    length <= reverb.memory.fdn.longest_inline(line),
                    "{case}: in-line {line}"
                );
            }
        }
    }
}
