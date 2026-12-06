//! Tests for the sample reader, against rules 4 to 13 and 21 of
//! `docs/design/buffer-reader.md`.

use std::f64::consts::PI;

use super::*;
use crate::random::Rng;

/// The engine rate of most tests.
const RATE: f32 = 48_000.0;
/// 5 ms at [`RATE`].
const N5: u64 = 240;
/// "Equals the recording": 4 ulps of 0.5, an absolute bound.
const TOLERANCE: f32 = 2.4e-7;
/// The cut fixture's `start`: near the tone's trough.
const CUT_START: f64 = 12_082.0;
/// The cut fixture's `end`: the sample after the last one of the loop, near
/// the tone's peak.
const CUT_END: f64 = 35_919.0;
/// The crossfade of the cut fixture: 10 ms.
const CUT_FADE: f64 = 480.0;
/// The own phase at the recording's own speed.
const OWN: Source = Source::Own { speed: 1.0 };

/// One second of a 440 Hz tone at 0.5 plus seeded uniform noise with a peak
/// of 0.001, at `rate` (rule 21's fixture).
fn tone(rate: f32) -> Vec<f32> {
    let mut rng = Rng::new(7);
    (0..rate as usize)
        .map(|k| {
            let phase = 2.0 * PI * 440.0 * k as f64 / f64::from(rate);
            (0.5 * phase.sin()) as f32 + 0.001 * (2.0 * rng.draw() - 1.0)
        })
        .collect()
}

/// Seeded uniform noise from -1 to 1.
fn noise(frames: usize, seed: u32) -> Vec<f32> {
    let mut rng = Rng::new(seed);
    (0..frames).map(|_| 2.0 * rng.draw() - 1.0).collect()
}

/// The markers `start`, `end`, and `crossfade`.
fn markers(start: f64, end: f64, crossfade: f64) -> Markers {
    Markers { start, end, crossfade }
}

/// `D`, the largest step of `audio`, and `A`, its largest absolute sample.
fn steps_and_peak(audio: &[f32]) -> (f64, f64) {
    let d = audio
        .windows(2)
        .map(|w| f64::from((w[1] - w[0]).abs()))
        .fold(0.0, f64::max);
    let a = audio.iter().map(|x| f64::from(x.abs())).fold(0.0, f64::max);
    (d, a)
}

/// Rule 21's `D` and `A`: the largest step and the largest absolute sample
/// within `fade` samples of `start` and of `end`, each window on its own, so
/// no step is taken between samples that are not neighbours.
fn seam_steps_and_peak(audio: &[f32], m: &Markers, fade: f64) -> (f64, f64) {
    let window = |edge: f64| {
        let low = (edge - fade).floor().max(0.0) as usize;
        let high = ((edge + fade).ceil() as usize + 1).min(audio.len());
        steps_and_peak(&audio[low..high])
    };
    let (before, after) = (window(m.start), window(m.end));
    (before.0.max(after.0), before.1.max(after.1))
}

/// Rule 21's bound for still markers: `√2·D + (π/F)·A + 1e-6`.
fn seam_bound(d: f64, a: f64, fade: f64) -> f64 {
    2f64.sqrt() * d + PI / fade * a + 1e-6
}

/// The per-sample step bound with markers moving `v` samples per sample and a
/// fade of `fade` samples (none below 1):
/// `√2·(1+2v)·D + (π/F)·(1+2v)·A + √2·(π/n₅)·A + 2D + 1e-6`.
fn step_bound(d: f64, a: f64, v: f64, fade: f64) -> f64 {
    let fade_term = if fade < 1.0 {
        0.0
    } else {
        PI / fade * (1.0 + 2.0 * v) * a
    };
    2f64.sqrt() * (1.0 + 2.0 * v) * d + fade_term + 2f64.sqrt() * PI / N5 as f64 * a + 2.0 * d + 1e-6
}

/// The weight of a read fading out, `j` samples into its fade.
fn w(j: u64) -> f64 {
    if j >= N5 {
        0.0
    } else {
        0.5 * (1.0 + (PI * j as f64 / N5 as f64).cos())
    }
}

/// Sample `i` of `audio`, 0 past either end.
fn x(audio: &[f32], i: i64) -> f64 {
    f64::from(at(audio, i))
}

/// The cubic on the real neighbours, worked out in the test.
fn cubic(audio: &[f32], place: f64) -> f64 {
    let k = place.floor();
    let t = (place - k) as f32;
    let k = k as i64;
    f64::from(catmull_rom(
        at(audio, k - 1),
        at(audio, k),
        at(audio, k + 1),
        at(audio, k + 2),
        t,
    ))
}

/// Rule 9's output at `place`, written from the spec: the side's window and
/// its equal-power weights, on the real neighbours.
fn seam(audio: &[f32], place: f64, m: &Markers, side: Side, fade: f64, wrapped: bool) -> f64 {
    let length = m.length();
    let top = m.start + length;
    match side {
        Side::Before if top - place < fade => {
            let t = 1.0 - (top - place) / fade;
            (0.5 * PI * t).cos() * cubic(audio, place) + (0.5 * PI * t).sin() * cubic(audio, place - length)
        }
        Side::After if place - m.start < fade && wrapped => {
            let t = (place - m.start) / fade;
            (0.5 * PI * t).cos() * cubic(audio, place + length) + (0.5 * PI * t).sin() * cubic(audio, place)
        }
        _ => cubic(audio, place),
    }
}

/// What one run gives, sample by sample.
struct Run {
    /// The output.
    out: Vec<f32>,
    /// The markers each sample had.
    markers: Vec<Markers>,
    /// The count of fade starts after each sample.
    fade_starts: Vec<u64>,
    /// The fading reads after each sample.
    fading: Vec<usize>,
    /// The live read's place each sample.
    places: Vec<f64>,
    /// Whether a wrap was held after each sample.
    held: Vec<bool>,
    /// The shortest seam fade of one sample or more among the sounding
    /// reads each sample, or 0 when none has one.
    fades: Vec<f64>,
    /// Whether each sample sent a jump.
    jumps: Vec<bool>,
}

impl Run {
    /// An empty run.
    fn new() -> Self {
        Self {
            out: vec![],
            markers: vec![],
            fade_starts: vec![],
            fading: vec![],
            places: vec![],
            held: vec![],
            fades: vec![],
            jumps: vec![],
        }
    }

    /// Records one sample of `read`.
    fn push(&mut self, read: &SampleRead, y: f32, markers: Markers, events: Events) {
        self.out.push(y);
        self.markers.push(markers);
        self.fade_starts.push(read.fade_starts);
        self.fading.push(read.fading_reads());
        self.places.push(read.place);
        self.held.push(read.held);
        self.fades.push(shortest_fade(read));
        self.jumps.push(events.jump);
    }
}

/// The shortest seam fade of one sample or more among the live read and the
/// fading reads, or 0 when none has one: the `F` of the step bound.
fn shortest_fade(read: &SampleRead) -> f64 {
    std::iter::once(read.live.fade)
        .chain(read.fading.iter().flatten().map(|f| f.read.fade))
        .filter(|&f| f >= 1.0)
        .fold(0.0, |least: f64, f| if least == 0.0 { f } else { least.min(f) })
}

/// Runs `read` for `frames` samples, asking `each` for the source, events,
/// and markers of each sample.
fn run(
    read: &mut SampleRead,
    audio: &[f32],
    frames: usize,
    mut each: impl FnMut(usize) -> (Source, Events, Markers),
) -> Run {
    let mut result = Run::new();
    for k in 0..frames {
        let (source, events, markers) = each(k);
        let y = read.tick(audio, source, events, &markers);
        result.push(read, y, markers, events);
    }
    result
}

/// Runs `read` at the own phase's own speed, with still markers.
fn play(read: &mut SampleRead, audio: &[f32], frames: usize, m: Markers) -> Vec<f32> {
    run(read, audio, frames, |_| (OWN, Events::default(), m)).out
}

/// Checks every step of `run` against the step bound, with that sample's
/// marker speed and `F`, and names the first that fails. `F` is the
/// shortest seam fade of the two samples; on a jump the markers move but no
/// read sweeps, so `v` is 0 there.
fn assert_steps(run: &Run, d: f64, a: f64) {
    for k in 1..run.out.len() {
        let (m0, m1) = (run.markers[k - 1], run.markers[k]);
        let v = if run.jumps[k] {
            0.0
        } else {
            (m1.start - m0.start).abs().max((m1.end - m0.end).abs())
        };
        let fade = match (run.fades[k - 1], run.fades[k]) {
            (0.0, f) | (f, 0.0) => f,
            (f, g) => f.min(g),
        };
        let step = f64::from((run.out[k] - run.out[k - 1]).abs());
        let bound = step_bound(d, a, v, fade);
        assert!(step <= bound, "sample {k}: step {step} over {bound} (v {v}, F {fade})");
    }
}

/// Checks the fade count: no two fades start less than `n₅` samples apart.
fn assert_fade_count(run: &Run) {
    let starts: Vec<usize> = (1..run.fade_starts.len())
        .filter(|&k| run.fade_starts[k] > run.fade_starts[k - 1])
        .collect();
    for pair in starts.windows(2) {
        assert!(pair[1] - pair[0] >= N5 as usize, "fades at {} and {}", pair[0], pair[1]);
    }
}

// The exact fade, and rule 8's neighbours.

/// At pitch 0 with whole markers, `R = x`, so every sample through the fade
/// before `start` is `cos(πt/2)·x[p] + sin(πt/2)·x[p - L]`.
#[test]
fn the_fade_before_start_is_exact() {
    let audio = tone(RATE);
    let m = markers(CUT_START, CUT_END, CUT_FADE);
    let length = (CUT_END - CUT_START) as i64;
    let out = play(&mut SampleRead::new(RATE), &audio, 2 * length as usize + 10, m);
    for (k, y) in out.iter().enumerate() {
        let p = CUT_START as i64 + k as i64 % length;
        let u = (CUT_END as i64 - p) as f64;
        let expected = if u < CUT_FADE {
            let t = 1.0 - u / CUT_FADE;
            (0.5 * PI * t).cos() * x(&audio, p) + (0.5 * PI * t).sin() * x(&audio, p - length)
        } else {
            x(&audio, p)
        };
        assert!(
            (f64::from(*y) - expected).abs() < 1e-6,
            "sample {k}: {y} against {expected}"
        );
    }
}

/// With audio after `end` only, the first pass plays the recording, and each
/// later pass starts with `cos(πt/2)·x[p + L] + sin(πt/2)·x[p]`.
#[test]
fn the_fade_after_end_is_exact_and_skips_the_first_pass() {
    let audio = &tone(RATE)[CUT_START as usize..];
    let length = (CUT_END - CUT_START) as i64;
    let m = markers(0.0, length as f64, CUT_FADE);
    let out = play(&mut SampleRead::new(RATE), audio, 3 * length as usize, m);
    for (k, y) in out.iter().enumerate() {
        let p = k as i64 % length;
        let u = p as f64;
        let expected = if u < CUT_FADE && k as i64 >= length {
            let t = u / CUT_FADE;
            (0.5 * PI * t).cos() * x(audio, p + length) + (0.5 * PI * t).sin() * x(audio, p)
        } else {
            x(audio, p)
        };
        assert!(
            (f64::from(*y) - expected).abs() < 1e-6,
            "sample {k}: {y} against {expected}"
        );
    }
}

/// Rule 8, at half a sample: a hard wrap reads its neighbours wrapped within
/// the loop, and a fade reads the real ones.
#[test]
fn the_neighbours_wrap_only_without_a_fade() {
    let audio = tone(RATE);
    let length = CUT_END - CUT_START;
    let phase = (length - 0.5) / length;
    let p = CUT_END - 0.5;
    let k = p.floor() as i64;
    let wrap = |i: i64| if i >= CUT_END as i64 { i - length as i64 } else { i };

    let hard = markers(CUT_START, CUT_END, 0.0);
    let y = SampleRead::new(RATE).tick(&audio, Source::Cable(phase), Events::default(), &hard);
    let expected = catmull_rom(
        audio[wrap(k - 1) as usize],
        audio[wrap(k) as usize],
        audio[wrap(k + 1) as usize],
        audio[wrap(k + 2) as usize],
        0.5,
    );
    assert!((y - expected).abs() <= TOLERANCE, "{y} against {expected}");

    let faded = markers(CUT_START, CUT_END, CUT_FADE);
    let y = SampleRead::new(RATE).tick(&audio, Source::Cable(phase), Events::default(), &faded);
    let expected = seam(&audio, p, &faded, Side::Before, CUT_FADE, false);
    assert!((f64::from(y) - expected).abs() < 1e-6, "{y} against {expected}");
}

/// Rule 8: on markers off whole samples, as a glide leaves them, a hard wrap
/// reads only the whole samples inside the loop. Here those are 3, 4, and 5,
/// and only sample 6, past the top, is loud.
#[test]
fn a_hard_wrap_reads_only_the_loop_on_markers_off_whole_samples() {
    let mut audio = vec![0.0; 12];
    audio[6] = 1.0;
    let m = markers(2.25, 5.75, 0.0);
    let out = play(&mut SampleRead::new(RATE), &audio, 20, m);
    assert!(out.iter().all(|&y| y == 0.0), "{out:?}");
}

/// Rule 12: a read pushed by a trigger or a jump goes on at the step it had,
/// not at a speed that changes on the same sample.
#[test]
fn a_fading_read_keeps_its_own_step() {
    let audio = tone(RATE);
    let m = markers(CUT_START, CUT_END, CUT_FADE);
    for (trigger, jump) in [(true, false), (false, true)] {
        let mut read = SampleRead::new(RATE);
        play(&mut read, &audio, 1000, m);
        let events = Events {
            trigger,
            jump,
            ..Events::default()
        };
        read.tick(&audio, Source::Own { speed: 0.0 }, events, &m);
        let fading = read.fading.iter().flatten().next().expect("a fading read");
        assert!(
            (fading.read.step - 1.0 / m.length()).abs() < 1e-15,
            "trigger {trigger}: step {}",
            fading.read.step
        );
    }
}

/// At half speed through the seam, every step is within rule 21's bound.
#[test]
fn half_speed_crosses_the_seam_smoothly() {
    let audio = tone(RATE);
    let (d, a) = steps_and_peak(&audio);
    let m = markers(CUT_START, CUT_END, CUT_FADE);
    let length = (CUT_END - CUT_START) as usize;
    let mut read = SampleRead::new(RATE);
    let out = run(&mut read, &audio, 3 * length, |_| {
        (Source::Own { speed: 0.5 }, Events::default(), m)
    })
    .out;
    for k in 1..out.len() {
        let step = f64::from((out[k] - out[k - 1]).abs());
        assert!(step <= seam_bound(d, a, CUT_FADE), "sample {k}: step {step}");
    }
}

// Rule 21.

/// Runs three loops of the cut at pitch 0 and checks rule 21's bound.
fn assert_seam(audio: &[f32], m: Markers, fade: f64) {
    let (d, a) = seam_steps_and_peak(audio, &m, fade);
    let length = m.length() as usize;
    let out = play(&mut SampleRead::new(RATE), audio, 3 * length, m);
    for k in 1..out.len() {
        let step = f64::from((out[k] - out[k - 1]).abs());
        assert!(step <= seam_bound(d, a, fade), "sample {k}: step {step}");
    }
}

/// Rule 21: audio before `start` only.
#[test]
fn the_seam_holds_with_audio_before_start() {
    let audio = &tone(RATE)[..CUT_END as usize];
    assert_seam(audio, markers(CUT_START, CUT_END, CUT_FADE), CUT_FADE);
}

/// Rule 21: audio after `end` only.
#[test]
fn the_seam_holds_with_audio_after_end() {
    let audio = &tone(RATE)[CUT_START as usize..];
    assert_seam(audio, markers(0.0, CUT_END - CUT_START, CUT_FADE), CUT_FADE);
}

/// Rule 21: 96 samples of room before `start`, so `F` is 96.
#[test]
fn the_seam_holds_with_short_room() {
    let audio = &tone(RATE)[CUT_START as usize - 96..CUT_END as usize];
    assert_seam(audio, markers(96.0, 96.0 + CUT_END - CUT_START, CUT_FADE), 96.0);
}

/// Rule 21: room on both sides. A tie goes before `start`; otherwise the
/// longer fade wins.
#[test]
fn the_seam_holds_with_room_on_both_sides_and_picks_the_longer() {
    let audio = tone(RATE);
    assert_seam(&audio, markers(CUT_START, CUT_END, CUT_FADE), CUT_FADE);

    let mut read = SampleRead::new(RATE);
    read.tick(&audio, OWN, Events::default(), &markers(CUT_START, CUT_END, CUT_FADE));
    assert_eq!(read.live.side, Side::Before);

    // 200 samples before `start`, 300 after `end`: the fade is after `end`.
    let audio = &audio[CUT_START as usize - 200..CUT_END as usize + 300];
    let m = markers(200.0, 200.0 + CUT_END - CUT_START, CUT_FADE);
    let mut read = SampleRead::new(RATE);
    read.tick(audio, OWN, Events::default(), &m);
    assert_eq!(read.live.side, Side::After);
    assert_eq!(read.live.fade, 300.0);
    assert_seam(audio, m, 300.0);
}

/// Rule 21's control: with no crossfade, the cut steps far past the bound
/// worked out for a 10 ms fade.
#[test]
fn the_seam_check_can_fail() {
    let audio = &tone(RATE)[..CUT_END as usize];
    let (d, a) = steps_and_peak(audio);
    let m = markers(CUT_START, CUT_END, 0.0);
    let out = play(&mut SampleRead::new(RATE), audio, 2 * (CUT_END - CUT_START) as usize, m);
    let largest = out
        .windows(2)
        .map(|w| f64::from((w[1] - w[0]).abs()))
        .fold(0.0, f64::max);
    assert!(largest > 10.0 * seam_bound(d, a, CUT_FADE), "largest step {largest}");
}

/// With the default markers the loop wraps hard, and the output is the
/// recording read as a cycle, at three rates.
#[test]
fn the_default_markers_play_the_recording_as_a_cycle() {
    for rate in [44_100.0, 48_000.0, 96_000.0] {
        let audio = tone(rate);
        let frames = audio.len();
        let m = markers(0.0, frames as f64, 0.01 * f64::from(rate));
        let out = play(&mut SampleRead::new(rate), &audio, 3 * frames, m);
        for (k, y) in out.iter().enumerate() {
            let expected = audio[k % frames];
            assert!(
                (y - expected).abs() <= TOLERANCE,
                "rate {rate}, sample {k}: {y} against {expected}"
            );
        }
    }
}

/// Crossed markers play the one sample at the lower one (rule 6).
#[test]
fn crossed_markers_play_the_lower_sample() {
    let audio = tone(RATE);
    let frames = audio.len() as f64;
    let (start, end) = ((0.6 * frames).round(), (0.4 * frames).round());
    let m = markers(start.min(end), end, CUT_FADE);
    let out = play(&mut SampleRead::new(RATE), &audio, 1_000, m);
    let expected = audio[end as usize];
    assert!(out.iter().all(|&y| y == expected), "{:?}", &out[..4]);
}

// Equal power and equal gain.

/// A constant recording gives √2 in the middle of a seam fade.
#[test]
fn a_constant_gives_root_two_in_the_middle_of_the_seam() {
    let audio = vec![1.0; 4_000];
    let out = play(
        &mut SampleRead::new(RATE),
        &audio,
        2_000,
        markers(1_000.0, 3_000.0, CUT_FADE),
    );
    // p = 2,760: 240 samples before `end`, half way through the fade.
    assert!((f64::from(out[1_760]) - 2f64.sqrt()).abs() < 1e-6, "{}", out[1_760]);
}

/// Uncorrelated noise keeps its level through a seam fade, within 0.25 dB in
/// each tenth.
#[test]
fn noise_keeps_its_level_through_the_seam() {
    let fade = 4_800usize;
    let (start, end) = (fade, 4 * fade);
    let mut tenths = [0.0f64; 10];
    let mut power = 0.0;
    for seed in 1..=64 {
        let audio = noise(5 * fade, seed);
        power += audio.iter().map(|x| f64::from(*x).powi(2)).sum::<f64>() / audio.len() as f64;
        let m = markers(start as f64, end as f64, fade as f64);
        let out = play(&mut SampleRead::new(RATE), &audio, end - start, m);
        let window = &out[end - start - fade..];
        for (k, y) in window.iter().enumerate() {
            tenths[k * 10 / fade] += f64::from(*y).powi(2);
        }
    }
    let power = power / 64.0;
    for (i, tenth) in tenths.iter().enumerate() {
        let level = 10.0 * (tenth / (64.0 * fade as f64 / 10.0) / power).log10();
        assert!(level.abs() < 0.25, "tenth {i}: {level} dB");
    }
}

/// A constant recording stays 1 through one jump, and through two jumps less
/// than 5 ms apart: the weights add to 1.
#[test]
fn jump_weights_add_to_one() {
    let audio = vec![1.0; 100_000];
    let first = markers(20_000.0, 60_000.0, 0.0);
    let second = markers(30_000.0, 70_000.0, 0.0);
    let third = markers(25_000.0, 65_000.0, 0.0);
    for jumps in [vec![(100, second)], vec![(100, second), (200, third)]] {
        let mut read = SampleRead::new(RATE);
        let mut m = first;
        let result = run(&mut read, &audio, 1_000, |k| {
            let jump = jumps.iter().find(|(at, _)| *at == k);
            if let Some((_, to)) = jump {
                m = *to;
            }
            (
                OWN,
                Events {
                    jump: jump.is_some(),
                    ..Events::default()
                },
                m,
            )
        });
        for (k, y) in result.out.iter().enumerate() {
            assert!((y - 1.0).abs() < 1e-6, "sample {k}: {y}");
        }
        assert_eq!(result.fading[200], jumps.len());
    }
}

// Moving markers.

/// The side is latched while a fade plays. With 200 samples of room before
/// `start`, `end` moves down 2 samples a sample, so the room after it grows
/// from 100 samples past 200: the side changes only outside both windows,
/// and the output never steps past the bound at `v = 2`.
#[test]
fn the_side_holds_through_a_fade() {
    let audio = &tone(RATE)[CUT_START as usize - 200..];
    let (d, a) = steps_and_peak(audio);
    let frames = audio.len() as f64;
    let mut read = SampleRead::new(RATE);
    let (mut changes, mut latched) = (0, 0);
    let mut side = None;
    let result = run(&mut read, audio, 10_000, |k| {
        let end = frames - 100.0 - 2.0 * k as f64;
        (OWN, Events::default(), markers(200.0, end, CUT_FADE))
    });
    let mut check = SampleRead::new(RATE);
    for (k, m) in result.markers.iter().enumerate() {
        check.tick(audio, OWN, Events::default(), m);
        let (before, after) = m.fades(frames);
        let p = check.place;
        let top = m.start + m.length();
        let in_window = top - p < before || p - m.start < after;
        if side.is_some_and(|s| s != check.live.side) {
            changes += 1;
            assert!(!in_window, "sample {k}: the side changed inside a window");
        }
        let longer = if after > before { Side::After } else { Side::Before };
        if in_window && longer != check.live.side {
            latched += 1;
        }
        side = Some(check.live.side);
    }
    assert!(changes >= 1, "the side never changed");
    assert!(latched >= 1, "the side was never held against the longer one");
    assert_steps(&result, d, a);
}

/// On the first pass, a marker move that rebases the read into the window
/// after `end` does not fade it in: it has not wrapped.
#[test]
fn the_first_pass_is_not_faded_in_after_a_rebase() {
    let audio = tone(RATE);
    let before = markers(100.0, 1_100.0, 1_200.0);
    let mut read = SampleRead::new(RATE);
    play(&mut read, &audio, 950, before);
    assert_eq!(read.live.side, Side::After);
    // φ 0.95 → 0.03: the place stays at 1,050.
    let after = markers(100.0, 100.0 + 950.0 / 0.03, 1_200.0);
    let y = read.tick(&audio, OWN, Events::default(), &after);
    assert!((y - audio[1_050]).abs() <= 1e-6, "{y} against {}", audio[1_050]);
    assert!(!read.live.wrapped);
    assert_eq!(read.fading_reads(), 0);
}

/// A falling cable's first wrap, on the side after `end`, fades: the old read
/// goes on below `start`. Then the loop plays backward within the bound.
#[test]
fn a_falling_cable_fades_its_first_wrap() {
    let audio = &tone(RATE)[CUT_START as usize - 200..];
    let (d, a) = steps_and_peak(audio);
    let length = CUT_END - CUT_START;
    let m = markers(200.0, 200.0 + length, CUT_FADE);
    let mut read = SampleRead::new(RATE);
    let result = run(&mut read, audio, 3 * length as usize, |k| {
        (Source::Cable(0.5 - k as f64 / length), Events::default(), m)
    });
    let wrap = (length / 2.0) as usize + 1;
    assert_eq!(result.fading[wrap], 1, "the first wrap down fades");
    assert_eq!(result.fade_starts.last(), Some(&1));
    assert_steps(&result, d, a);
}

// Precision.

/// The read place is `f64`: 9,000,000.25 samples in, the output is the cubic
/// a quarter of the way along, to 2 output ulps.
#[test]
fn the_place_keeps_its_fraction_far_into_the_recording() {
    let audio = noise(11_520_000, 3);
    let frames = audio.len() as f64;
    let far = 9_000_000.25;
    let mut read = SampleRead::new(192_000.0);
    read.tick(
        &audio,
        Source::Own { speed: 0.0 },
        Events::default(),
        &markers(far, frames, 0.0),
    );
    // The rebase keeps the place: φ goes to about 0.78.
    let y = read.tick(
        &audio,
        Source::Own { speed: 0.0 },
        Events::default(),
        &markers(0.25, frames, 0.0),
    );
    let k = 9_000_000;
    let expected = catmull_rom(audio[k - 1], audio[k], audio[k + 1], audio[k + 2], 0.25);
    let close = |y: f32| (y - expected).abs() <= 2.0 * f32::EPSILON * expected.abs().max(f32::MIN_POSITIVE);
    assert!((read.live.phase - 0.78).abs() < 0.01);
    assert!(read.live.fade < 1.0, "the hard-wrap read");
    assert!(close(y), "{y} against {expected}");

    // With room for a fade before `start` (`F` = 1.25), the read takes the
    // real neighbours; the place is the same.
    let mut read = SampleRead::new(192_000.0);
    let still = Source::Own { speed: 0.0 };
    read.tick(&audio, still, Events::default(), &markers(far, frames, 1_000.0));
    let y = read.tick(&audio, still, Events::default(), &markers(1.25, frames, 1_000.0));
    assert_eq!(read.live.fade, 1.25, "the faded read");
    assert!(close(y), "{y} against {expected}");
}

/// A cable carrying the own phase's values, rounded to `f32`, plays the own
/// phase's output within the limit of rule 7.
#[test]
fn a_cable_with_the_own_phase_plays_alike() {
    let audio = tone(RATE);
    let (d, a) = steps_and_peak(&audio);
    let m = markers(CUT_START, CUT_END, CUT_FADE);
    let length = m.length();
    let own = play(&mut SampleRead::new(RATE), &audio, 2 * length as usize, m);
    let mut phasor = Phasor::new();
    let mut read = SampleRead::new(RATE);
    let bound = 1.5 * d * 2f64.powi(-25) * length * 2f64.sqrt() + PI / CUT_FADE * a * 2f64.powi(-25) * length + 1e-6;
    for (k, y) in own.iter().enumerate() {
        let phase = f64::from(phasor.phase() as f32);
        phasor.advance(1.0 / length);
        let cable = read.tick(&audio, Source::Cable(phase), Events::default(), &m);
        assert!(f64::from((cable - y).abs()) <= bound, "sample {k}: {cable} against {y}");
    }
}

/// An `f32` phase that rounds to exactly 1.0 at the first wrap, after `end`,
/// reads the place of 0 and counts as a wrap (rule 13).
#[test]
fn a_cable_at_one_wraps() {
    let audio = &tone(RATE)[CUT_START as usize..];
    let length = CUT_END - CUT_START;
    let m = markers(0.0, length, CUT_FADE);
    let mut read = SampleRead::new(RATE);
    read.tick(audio, Source::Cable(0.99), Events::default(), &m);
    let y = read.tick(audio, Source::Cable(1.0), Events::default(), &m);
    assert!(read.live.wrapped);
    // At φ = 0 after a wrap, the fade has only just begun: `R(p + L)`.
    assert!((f64::from(y) - cubic(audio, length)).abs() < 1e-6, "{y}");
}

// The cable.

/// A cable's phase is wrapped, a value that is not finite reads 0, a change
/// of source starts no fade, and a trigger with a cable is dropped first.
#[test]
fn a_cable_is_wrapped_and_guarded() {
    let audio = tone(RATE);
    let m = markers(CUT_START, CUT_END, CUT_FADE);
    let at = |phase: f64| SampleRead::new(RATE).tick(&audio, Source::Cable(phase), Events::default(), &m);
    assert_eq!(at(1.25), at(0.25));
    assert_eq!(at(-0.75), at(0.25));
    assert_eq!(at(f64::NAN), at(0.0));
    assert_eq!(at(f64::INFINITY), at(0.0));

    // From the own phase to a cable: the next 5 ms are a fresh read's.
    let mut switched = SampleRead::new(RATE);
    play(&mut switched, &audio, 1_000, m);
    let mut fresh = SampleRead::new(RATE);
    for k in 0..N5 as usize {
        let phase = 0.3 + k as f64 / m.length();
        let a = switched.tick(&audio, Source::Cable(phase), Events::default(), &m);
        let b = fresh.tick(&audio, Source::Cable(phase), Events::default(), &m);
        assert_eq!(a, b, "sample {k}");
    }

    // A trigger and a jump on one sample, with a cable: one fade.
    let mut read = SampleRead::new(RATE);
    read.tick(&audio, Source::Cable(0.3), Events::default(), &m);
    let both = Events {
        trigger: true,
        jump: true,
        ..Events::default()
    };
    read.tick(
        &audio,
        Source::Cable(0.3),
        both,
        &markers(CUT_START + 1_000.0, CUT_END, CUT_FADE),
    );
    assert_eq!(read.fading_reads(), 1);
    // The jump ran: the new read fades in, at the cable's phase.
    assert!(read.fade_in.is_some());
    assert_eq!(read.live.phase, 0.3);

    // A trigger alone with a cable changes nothing.
    let mut plain = SampleRead::new(RATE);
    let mut triggered = SampleRead::new(RATE);
    for k in 0..600 {
        let phase = Source::Cable(0.1 + k as f64 / m.length());
        let trigger = Events {
            trigger: k == 300,
            ..Events::default()
        };
        let a = plain.tick(&audio, phase, Events::default(), &m);
        let b = triggered.tick(&audio, phase, trigger, &m);
        assert_eq!(a.to_bits(), b.to_bits(), "sample {k}");
        assert_eq!(triggered.fading_reads(), 0);
    }
}

/// Runs two reads 600 samples, with a marker change at sample 300 that sends
/// `with` to one and `alone` to the other, and asserts the outputs are the
/// same bit for bit.
fn assert_twins(with: Events, alone: Events) {
    let audio = tone(RATE);
    let (m, moved) = (
        markers(CUT_START, CUT_END, CUT_FADE),
        markers(20_000.0, 44_000.0, CUT_FADE),
    );
    let (mut a, mut b) = (SampleRead::new(RATE), SampleRead::new(RATE));
    for k in 0..600 {
        let now = if k >= 300 { moved } else { m };
        let (ea, eb) = if k == 300 {
            (with, alone)
        } else {
            (Events::default(), Events::default())
        };
        let (ya, yb) = (a.tick(&audio, OWN, ea, &now), b.tick(&audio, OWN, eb, &now));
        assert_eq!(ya.to_bits(), yb.to_bits(), "sample {k}");
    }
}

/// The precedence: a trigger wins over a jump, and new audio over a jump.
#[test]
fn a_trigger_and_new_audio_win_over_a_jump() {
    let jump = Events {
        jump: true,
        ..Events::default()
    };
    let trigger = Events {
        trigger: true,
        ..Events::default()
    };
    let new = Events {
        new_audio: true,
        ..Events::default()
    };
    assert_twins(Events { trigger: true, ..jump }, trigger);
    assert_twins(
        Events {
            new_audio: true,
            ..jump
        },
        new,
    );
}

// Collapse and scan.

/// `end` smoothed down past the read and past `start` = 0, at 4, 50, and 400
/// samples a sample: every step within the bound, and no two fades within
/// 5 ms.
#[test]
fn a_collapsing_loop_steps_within_the_bound() {
    let audio = tone(RATE);
    let (d, a) = steps_and_peak(&audio);
    let frames = audio.len() as f64;
    for speed in [4.0, 50.0, 400.0] {
        let mut read = SampleRead::new(RATE);
        let result = run(&mut read, &audio, (frames / speed) as usize + 2_000, |k| {
            let end = (frames - speed * k as f64).max(0.0);
            (OWN, Events::default(), markers(0.0, end, CUT_FADE))
        });
        assert_steps(&result, d, a);
        assert_fade_count(&result);
    }
}

/// A 1,000-sample window, both markers on one slow wave: every step within
/// the bound, and no two fades within 5 ms.
#[test]
fn a_scanning_window_steps_within_the_bound() {
    let audio = tone(RATE);
    let (d, a) = steps_and_peak(&audio);
    let mut read = SampleRead::new(RATE);
    let result = run(&mut read, &audio, 48_000, |k| {
        let start = (24_000.0 + 20_000.0 * (2.0 * PI * 2.0 * k as f64 / 48_000.0).sin()).round();
        (OWN, Events::default(), markers(start, start + 1_000.0, CUT_FADE))
    });
    assert_steps(&result, d, a);
    assert_fade_count(&result);
}

/// A loop shorter than two crossfades fades over half of itself, and an
/// empty recording plays silence.
#[test]
fn short_loops_and_empty_audio() {
    let audio = tone(RATE);
    let (d, a) = steps_and_peak(&audio);
    let m = markers(CUT_START, CUT_START + 400.0, CUT_FADE);
    let mut read = SampleRead::new(RATE);
    read.tick(&audio, OWN, Events::default(), &m);
    assert_eq!(read.live.fade, 200.0);
    let out = play(&mut read, &audio, 2_000, m);
    for k in 1..out.len() {
        assert!(
            f64::from((out[k] - out[k - 1]).abs()) <= seam_bound(d, a, 200.0),
            "sample {k}"
        );
    }

    let out = play(&mut SampleRead::new(RATE), &[], 100, markers(0.0, 0.0, CUT_FADE));
    assert!(out.iter().all(|&y| y == 0.0));
    assert_eq!(SampleRead::new(RATE).playhead(0), -1.0);
}

// Fading reads.

/// The rule 9 output, with the gains of rule 12, for one read in the test.
#[derive(Clone, Copy)]
struct Model {
    /// The place in samples.
    place: f64,
    /// The markers.
    markers: Markers,
    /// Whether it has wrapped.
    wrapped: bool,
}

impl Model {
    /// The seam output now, before `end` only.
    fn out(&self, audio: &[f32]) -> f64 {
        seam(audio, self.place, &self.markers, Side::Before, CUT_FADE, self.wrapped)
    }

    /// One sample on, wrapping in its loop.
    fn step(&mut self) {
        self.place += 1.0;
        let top = self.markers.start + self.markers.length();
        if self.place >= top {
            self.place -= self.markers.length();
            self.wrapped = true;
        }
    }
}

/// A trigger, and then a jump, 100 samples before `end` with `end` at the
/// recording's end: the old read wraps in its own loop, and the output is
/// the exact sum of the two reads by their gains.
#[test]
fn fading_reads_wrap_in_their_own_loop() {
    let audio = tone(RATE);
    let (d, a) = steps_and_peak(&audio);
    let frames = audio.len() as f64;
    let m = markers(CUT_START, frames, CUT_FADE);
    let moved = markers(5_000.0, frames, CUT_FADE);
    let near = (frames - CUT_START) as usize - 100;
    for trigger in [true, false] {
        let mut read = SampleRead::new(RATE);
        play(&mut read, &audio, near, m);
        let mut old = Model {
            place: frames - 100.0,
            markers: m,
            wrapped: false,
        };
        let mut new = if trigger {
            Model {
                place: CUT_START,
                markers: m,
                wrapped: false,
            }
        } else {
            Model {
                place: frames - 100.0,
                markers: moved,
                wrapped: false,
            }
        };
        let events = Events {
            trigger,
            jump: !trigger,
            ..Events::default()
        };
        let mut result = Run::new();
        for j in 0..2 * N5 {
            let (e, now) = if j == 0 {
                (events, if trigger { m } else { moved })
            } else {
                (Events::default(), if trigger { m } else { moved })
            };
            let y = read.tick(&audio, OWN, e, &now);
            let gain = if trigger { 1.0 } else { 1.0 - w(j) };
            let expected = gain * new.out(&audio) + w(j) * old.out(&audio);
            assert!(
                (f64::from(y) - expected).abs() < 1e-6,
                "trigger {trigger}, sample {j}: {y} against {expected}"
            );
            result.push(&read, y, now, e);
            old.step();
            new.step();
        }
        assert!(old.wrapped, "the old read wrapped in its own loop");
        assert_steps(&result, d, a);
    }
}

/// A jump inside the window after `end`, after a wrap: the step on the push
/// sample is within the bound.
#[test]
fn a_jump_in_the_window_after_end_is_smooth() {
    let audio = &tone(RATE)[CUT_START as usize..];
    let (d, a) = steps_and_peak(audio);
    let length = CUT_END - CUT_START;
    let m = markers(0.0, length, CUT_FADE);
    let moved = markers(0.0, length - 2_000.0, CUT_FADE);
    let jump_at = length as usize + 100;
    let mut read = SampleRead::new(RATE);
    let result = run(&mut read, audio, jump_at + 2 * N5 as usize, |k| {
        let now = if k >= jump_at { moved } else { m };
        (
            OWN,
            Events {
                jump: k == jump_at,
                ..Events::default()
            },
            now,
        )
    });
    assert_eq!(result.fading[jump_at], 1);
    assert_steps(&result, d, a);
}

// Held wraps.

/// A held wrap on the cut fixture, cut so the fade is after `end` (200
/// samples of room before `start`), with the read at `speed`. `edge_before`:
/// `end` glides down past the read near the top; otherwise `start` glides up
/// past a wrapped read near the bottom, the edge with the fade. The glide
/// starts at sample 100. `ready`: no fade before; otherwise a jump in place
/// at sample 4, about 100 samples before the crossing, so the wrap must wait
/// while the live read is partly faded in. `stop_after` ends the glide, so
/// the held place can come back inside the loop.
fn held_wrap(edge_before: bool, ready: bool, speed: f64, stop_after: usize) -> (Run, usize) {
    let audio = &tone(RATE)[CUT_START as usize - 200..];
    let (d, a) = steps_and_peak(audio);
    let length = CUT_END - CUT_START;
    let m = markers(200.0, 200.0 + length, CUT_FADE);
    let (glide_start, jump_sample) = (100, 4);
    let mut read = SampleRead::new(RATE);
    // At the glide's start: 52 samples before the top, or 50 after the
    // bottom on the second pass. The gap closes by about 5 or 3 samples a
    // sample, so the marker passes the read, never landing on it.
    let at = if edge_before { length - 52.0 } else { length + 50.0 };
    play(&mut read, audio, (at - speed * glide_start as f64).round() as usize, m);
    assert_eq!(read.live.side, Side::After);
    let result = run(&mut read, audio, glide_start + 3 * N5 as usize, |k| {
        let moved = 4.0 * k.saturating_sub(glide_start).min(stop_after) as f64;
        let now = if edge_before {
            markers(200.0, 200.0 + length - moved, CUT_FADE)
        } else {
            markers(200.0 + moved, 200.0 + length, CUT_FADE)
        };
        let jump = !ready && k == jump_sample;
        (
            Source::Own { speed },
            Events {
                jump,
                ..Events::default()
            },
            now,
        )
    });
    assert_steps(&result, d, a);
    assert_fade_count(&result);
    (result, jump_sample)
}

/// The first fade start in `run` after sample `after`.
fn first_fade_after(run: &Run, after: usize) -> Option<usize> {
    (after + 1..run.fade_starts.len()).find(|&k| run.fade_starts[k] > run.fade_starts[k - 1])
}

/// A wrap with the clock ready fades at once; one that must wait is held,
/// and released with one fade at the first ready sample, at both edges, with
/// the held place coming back inside the loop or not.
#[test]
fn held_wraps_release_with_one_fade() {
    for edge_before in [true, false] {
        // Ready: the wrap fades with no wait, and nothing is ever held. Stop
        // 17 freezes the marker on the crossing sample. At the bottom edge the
        // read wraps at sample 119 and lands at the top, and a glide still
        // moving would pass it a second time within 5 ms.
        let (result, _) = held_wrap(edge_before, true, 1.0, 17);
        assert!(first_fade_after(&result, 0).is_some_and(|k| (100..160).contains(&k)));
        assert!(!result.held.iter().any(|&held| held));

        // Not ready: held, then one fade at the first ready sample. With a slow
        // read the held place stays outside; with a short glide it comes back.
        for (speed, stop, inside) in [(0.001, usize::MAX, false), (1.0, 20, true)] {
            let (result, jump) = held_wrap(edge_before, false, speed, stop);
            let k = jump + N5 as usize;
            assert!(
                result.held[..k].iter().any(|&held| held),
                "edge_before {edge_before}, speed {speed}"
            );
            assert_eq!(
                first_fade_after(&result, jump),
                Some(k),
                "edge_before {edge_before}, speed {speed}"
            );
            assert_eq!(result.fading[k], result.fading[k - 1] + 1);
            assert!(result.held[k - 1] && !result.held[k]);
            let (p, m) = (result.places[k - 1], result.markers[k - 1]);
            let held_inside = p >= m.start && p < m.start + m.length();
            assert_eq!(
                held_inside, inside,
                "edge_before {edge_before}, speed {speed}: place {p}, {m:?}"
            );
        }
    }
}

/// A trigger, a jump, and new audio during a hold each end it, as the
/// precedence says.
#[test]
fn events_end_a_hold() {
    let audio = tone(RATE);
    let length = CUT_END - CUT_START;
    let m = markers(CUT_START, CUT_END, CUT_FADE);
    for event in 0..3 {
        let mut read = SampleRead::new(RATE);
        play(&mut read, &audio, length as usize - 52, m);
        read.tick(
            &audio,
            OWN,
            Events {
                jump: true,
                ..Events::default()
            },
            &m,
        );
        let mut k = 0;
        while !read.held {
            k += 1;
            assert!(k < 100, "the wrap was not held");
            read.tick(
                &audio,
                OWN,
                Events::default(),
                &markers(CUT_START, CUT_END - 4.0 * k as f64, CUT_FADE),
            );
        }
        let now = markers(CUT_START, CUT_END - 4.0 * k as f64, CUT_FADE);
        let events = match event {
            0 => Events {
                trigger: true,
                ..Events::default()
            },
            1 => Events {
                jump: true,
                ..Events::default()
            },
            _ => Events {
                new_audio: true,
                ..Events::default()
            },
        };
        let starts = read.fade_starts;
        let fading = read.fading_reads();
        read.tick(&audio, OWN, events, &now);
        assert!(!read.held, "event {event}");
        assert_eq!(read.fade_starts, starts + 1);
        assert!(read.live.place() < now.start + now.length());
        match event {
            // A trigger: from `start` at full level, the held read fading.
            0 => {
                assert_eq!(read.place, now.start);
                assert!(read.fade_in.is_none());
                assert_eq!(read.fading_reads(), (fading + 1).min(2));
            }
            // A jump: the held read fades out as the moved read fades in.
            1 => {
                assert!(read.fade_in.is_some());
                assert_eq!(read.fading_reads(), (fading + 1).min(2));
            }
            // New audio: nothing fades out, and the read fades in.
            _ => {
                assert!(read.fade_in.is_some());
                assert_eq!(read.fading_reads(), 0);
            }
        }
    }
}

// Events.

/// A trigger restarts at full level while the old read fades out; a jump
/// whose rebase also wraps starts one fade; three triggers within 5 ms keep
/// two fading reads.
#[test]
fn triggers_and_jumps() {
    let audio = vec![1.0; 100_000];
    let m = markers(20_000.0, 60_000.0, 0.0);
    let mut read = SampleRead::new(RATE);
    play(&mut read, &audio, 1_000, m);
    let trigger = Events {
        trigger: true,
        ..Events::default()
    };
    let out = run(&mut read, &audio, 10, |k| {
        (OWN, if k == 0 { trigger } else { Events::default() }, m)
    })
    .out;
    for (j, y) in out.iter().enumerate() {
        assert!((f64::from(*y) - (1.0 + w(j as u64))).abs() < 1e-6, "sample {j}: {y}");
    }
    assert!((read.live.phase - 10.0 / 40_000.0).abs() < 1e-15);

    // A jump that moves the loop past the read: one fade.
    let mut read = SampleRead::new(RATE);
    play(&mut read, &audio, 1_000, m);
    let starts = read.fade_starts;
    read.tick(
        &audio,
        OWN,
        Events {
            jump: true,
            ..Events::default()
        },
        &markers(50_000.0, 90_000.0, 0.0),
    );
    assert_eq!((read.fading_reads(), read.fade_starts), (1, starts + 1));

    // Three triggers within 5 ms: two fading reads at most.
    let mut read = SampleRead::new(RATE);
    play(&mut read, &audio, 1_000, m);
    let mut pushes = vec![];
    for _ in 0..3 {
        pushes.push(read.now);
        read.tick(&audio, OWN, trigger, &m);
        play(&mut read, &audio, 50, m);
    }
    assert_eq!(read.fading_reads(), 2);
    // The read pushed by the first trigger was dropped.
    let mut left: Vec<u64> = read.fading.iter().flatten().filter_map(|f| f.outs[0]).collect();
    left.sort_unstable();
    assert_eq!(left, pushes[1..]);
}

// New audio.

/// New audio fades in from silence on the new markers with the kept phase,
/// chooses its side at once, and drops the fading reads; with a trigger it
/// starts at full level. Empty audio after it never panics.
#[test]
fn new_audio() {
    let long = tone(RATE);
    let short = &long[..1_000];
    let m = markers(10_000.0, 30_000.0, CUT_FADE);
    // 20 samples of room before `start`, 100 after `end`: the side after.
    let moved = markers(20.0, 900.0, 50.0);
    let new = Events {
        new_audio: true,
        ..Events::default()
    };

    let mut read = SampleRead::new(RATE);
    play(&mut read, &long, 100, m);
    let trigger = Events {
        trigger: true,
        ..Events::default()
    };
    read.tick(&long, OWN, trigger, &m);
    play(&mut read, &long, 10, m);
    assert_eq!((read.live.side, read.fading_reads()), (Side::Before, 1));
    let kept = read.live.phase;
    for j in 0..N5 {
        let y = read.tick(short, OWN, if j == 0 { new } else { Events::default() }, &moved);
        if j == 0 {
            // Chosen at once, though the read is inside the window after `end`.
            assert_eq!((read.live.side, read.fading_reads()), (Side::After, 0));
        }
        let place = 20.0 + (kept + j as f64 / moved.length()) * moved.length();
        let expected = (1.0 - w(j)) * cubic(short, place);
        assert!(
            (f64::from(y) - expected).abs() < 1e-6,
            "sample {j}: {y} against {expected}"
        );
    }
    let out = play(&mut read, &[], 300, markers(0.0, 0.0, 0.0));
    assert!(out.iter().all(|y| y.is_finite()));

    // With a trigger: the new sound from its first sample at full level.
    let mut read = SampleRead::new(RATE);
    play(&mut read, &long, 100, m);
    let both = Events {
        new_audio: true,
        trigger: true,
        ..Events::default()
    };
    let y = read.tick(short, OWN, both, &markers(100.0, 900.0, 10.0));
    assert_eq!(y, short[100]);
}

/// `reset` returns to the state of `new`, and a clone plays on alike.
#[test]
fn reset_and_clone() {
    let audio = tone(RATE);
    let m = markers(CUT_START, CUT_END, CUT_FADE);
    let mut read = SampleRead::new(RATE);
    play(&mut read, &audio, 5_000, m);
    read.tick(
        &audio,
        OWN,
        Events {
            jump: true,
            ..Events::default()
        },
        &m,
    );
    let mut copy = read.clone();
    assert_eq!(play(&mut read, &audio, 1_000, m), play(&mut copy, &audio, 1_000, m));

    read.reset();
    assert_eq!(format!("{read:?}"), format!("{:?}", SampleRead::new(RATE)));
    assert!(read.fade_ready());
    assert_eq!(read.playhead(audio.len()), 0.0);
}

/// A wild pitch runs at the largest step (rule 3), and NaN stops the read.
#[test]
fn a_wild_speed_runs_at_the_largest_step() {
    let audio = tone(RATE);
    let m = markers(CUT_START, CUT_END, CUT_FADE);
    let mut read = SampleRead::new(RATE);
    read.tick(&audio, Source::Own { speed: f64::INFINITY }, Events::default(), &m);
    assert_eq!(read.live.phase, MAX_STEP);
    read.tick(&audio, Source::Own { speed: f64::NAN }, Events::default(), &m);
    assert_eq!(read.live.phase, MAX_STEP);

    // Huge markers are held far past any recording, and read silence.
    let huge = markers(1e300, 1e300, 1e300);
    let mut read = SampleRead::new(RATE);
    for _ in 0..3 {
        assert_eq!(read.tick(&audio, OWN, Events::default(), &huge), 0.0);
    }
}

/// After `new` and `reset` nothing has played, so a trigger or a jump on the
/// first sample pushes no read, and the jump is a plain move with no fade.
#[test]
fn nothing_fades_out_on_the_first_sample() {
    let audio = tone(RATE);
    let m = markers(CUT_START, CUT_END, CUT_FADE);
    for events in [
        Events {
            trigger: true,
            ..Events::default()
        },
        Events {
            jump: true,
            ..Events::default()
        },
    ] {
        // Both play `start` at full level: the jump is a plain move.
        let mut read = SampleRead::new(RATE);
        let y = read.tick(&audio, OWN, events, &m);
        assert_eq!(read.fading_reads(), 0);
        assert_eq!(y, audio[CUT_START as usize]);
        assert_eq!(read.fade_ready(), events.jump);
    }
}

/// From a cable to the own phase: no fade, and a read that has not wrapped.
#[test]
fn a_change_to_the_own_phase_starts_no_fade() {
    let audio = tone(RATE);
    let m = markers(CUT_START, CUT_END, CUT_FADE);
    let mut read = SampleRead::new(RATE);
    for k in 0..1_000 {
        read.tick(
            &audio,
            Source::Cable(0.2 + k as f64 / m.length()),
            Events::default(),
            &m,
        );
    }
    read.live.wrapped = true;
    let starts = read.fade_starts;
    read.tick(&audio, OWN, Events::default(), &m);
    assert_eq!((read.fade_starts, read.fading_reads()), (starts, 0));
    assert!(!read.live.wrapped);
    // The own phase held while the cable was in: it plays on from 0.
    assert_eq!(read.place, CUT_START);
}

/// A jump picks the side at once for the read that fades in (rule 9.2).
/// Old markers: 200 samples of room before `start` and 300 after `end`, so
/// the side is after `end`, held while the read sits in the window before
/// `end`. A jump to `start` 5,000 with `end` at the recording's end leaves
/// no room after `end`: kept, that side has no fade, and the read would wrap
/// hard 400 samples later.
#[test]
fn a_jump_picks_the_new_reads_side_at_once() {
    let audio = tone(RATE);
    let (d, a) = steps_and_peak(&audio);
    let frames = audio.len() as f64;
    let old = markers(200.0, frames - 300.0, CUT_FADE);
    let new = markers(5_000.0, frames, CUT_FADE);
    let jump_at = audio.len() - 600;
    let mut read = SampleRead::new(RATE);
    let result = run(&mut read, &audio, jump_at + 600, |k| {
        let now = if k >= jump_at { new } else { old };
        (
            OWN,
            Events {
                jump: k == jump_at,
                ..Events::default()
            },
            now,
        )
    });
    assert!((result.places[jump_at - 1] - (frames - 401.0)).abs() < 1e-6);
    assert_steps(&result, d, a);
}
