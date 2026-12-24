use std::f64::consts::PI;
use std::sync::Arc;

use kudelma_core::{SlotData, testing};

use super::*;
use crate::test_modules::test_buffer;

/// The engine rate of these tests.
const RATE: f32 = 48_000.0;
/// 5 ms at [`RATE`]: the fade clock.
const N5: usize = 240;

/// A fade clock as `SampleRead` keeps one: ready once [`N5`] samples have
/// passed since the last fade started, and ready at first.
#[derive(Default)]
struct Clock {
    last: Option<usize>,
}

impl Clock {
    fn ready(&self, k: usize) -> bool {
        self.last.is_none_or(|last| k - last >= N5)
    }
}

/// Runs `hold` for `samples` samples on `targets(k)`, with a trigger where
/// `trigger(k)`, and returns the samples where it sent a jump. `check(k,
/// hold)` runs after each sample.
fn drive(
    hold: &mut MarkerHold,
    samples: usize,
    targets: impl Fn(usize) -> [f64; 2],
    trigger: impl Fn(usize) -> bool,
    mut check: impl FnMut(usize, &MarkerHold),
) -> Vec<usize> {
    let mut clock = Clock::default();
    let mut jumps = Vec::new();
    for k in 0..samples {
        let triggered = trigger(k);
        if hold.update(targets(k), triggered, clock.ready(k)) {
            jumps.push(k);
            clock.last = Some(k);
        } else if triggered {
            clock.last = Some(k);
        }
        hold.tick();
        check(k, hold);
    }
    jumps
}

/// A hold at 48 kHz with `start` at 0 and `end` at 48,000.
fn hold() -> MarkerHold {
    let mut hold = MarkerHold::new(RATE);
    hold.snap([0.0, 48_000.0]);
    hold
}

/// Two step jumps 1 ms apart, then a still target: the second waits, and
/// the marker reaches it at the first ready sample, with one more jump.
#[test]
fn a_second_jump_waits_for_the_clock() {
    let mut hold = hold();
    let targets = |k: usize| match k {
        0..10 => [0.0, 48_000.0],
        10..58 => [0.0, 10_000.0],
        _ => [0.0, 20_000.0],
    };
    let jumps = drive(&mut hold, 400, targets, |_| false, |_, _| {});
    assert_eq!(jumps, [10, 10 + N5]);
    assert_eq!(hold.markers[1].current(), 20_000.0);
}

/// A small move while a jump waits is held, the previous targets follow
/// every sample, and at release the move is a glide with no jump.
#[test]
fn a_small_move_while_pending_glides_at_release() {
    let mut hold = hold();
    let targets = |k: usize| match k {
        0..10 => [0.0, 48_000.0],
        10..58 => [0.0, 10_000.0],
        58..100 => [0.0, 20_000.0],
        _ => [0.0, 10_200.0],
    };
    let jumps = drive(
        &mut hold,
        3_000,
        targets,
        |_| false,
        |k, hold| {
            if k == 150 {
                assert!(hold.pending);
                assert_eq!(hold.previous, [0.0, 10_200.0]);
                assert_eq!(hold.markers[1].current(), 10_000.0);
            }
            if k == 10 + N5 {
                assert!(!hold.pending);
                assert_eq!(hold.markers[1].target(), 10_200.0);
                assert!(hold.markers[1].gliding().is_some());
            }
        },
    );
    assert_eq!(jumps, [10]);
    assert_eq!(hold.markers[1].current(), 10_200.0);
}

/// A marker that is gliding when a jump must wait keeps gliding to its old
/// target; the jump comes at the first ready sample.
#[test]
fn a_gliding_marker_keeps_gliding_while_a_jump_waits() {
    let mut hold = hold();
    let targets = |k: usize| match k {
        0..10 => [0.0, 48_000.0],
        10..20 => [0.0, 10_000.0],
        20..30 => [0.0, 10_400.0],
        _ => [0.0, 30_000.0],
    };
    let mut last = 10_000.0;
    let jumps = drive(
        &mut hold,
        400,
        targets,
        |_| false,
        |k, hold| {
            if (30..10 + N5).contains(&k) {
                let marker = &hold.markers[1];
                assert_eq!(marker.target(), 10_400.0, "sample {k}");
                assert!(marker.current() > last && marker.current() < 10_400.0, "sample {k}");
                last = marker.current();
            }
        },
    );
    assert_eq!(jumps, [10, 10 + N5]);
}

/// The first jump is sent at once: the hold starts with nothing pending,
/// and `snap` clears a jump that was waiting.
#[test]
fn the_first_jump_is_sent_at_once() {
    let mut hold = hold();
    assert!(hold.update([0.0, 10_000.0], false, true));
    assert!(!hold.update([0.0, 30_000.0], false, false));
    assert!(hold.pending);
    hold.snap([0.0, 30_000.0]);
    assert!(!hold.pending);
    assert!(hold.update([0.0, 5_000.0], false, true));
}

/// A trigger while a jump waits moves the markers to the latest targets at
/// once, under the trigger's own fade, with no jump.
#[test]
fn a_trigger_releases_a_waiting_jump() {
    let mut hold = hold();
    let targets = |k: usize| match k {
        0..10 => [0.0, 48_000.0],
        10..58 => [0.0, 10_000.0],
        _ => [500.0, 20_000.0],
    };
    let jumps = drive(
        &mut hold,
        400,
        targets,
        |k| k == 100,
        |k, hold| {
            if k == 99 {
                assert!(hold.pending);
            }
            if k == 100 {
                assert!(!hold.pending);
                assert_eq!(hold.markers.map(|m| m.current()), [500.0, 20_000.0]);
            }
        },
    );
    assert_eq!(jumps, [10]);
}

/// A jump on the same sample as a trigger is not sent, whether or not the
/// fade clock is ready: the trigger's own fade covers the move, and `jump`
/// is sent only when the clock is ready (`Events::jump`).
#[test]
fn a_trigger_takes_the_place_of_a_jump() {
    for ready in [false, true] {
        let mut hold = hold();
        assert!(!hold.update([0.0, 10_000.0], true, ready), "ready = {ready}");
        assert!(!hold.pending);
        assert_eq!(hold.markers[1].current(), 10_000.0);
    }
}

/// A share that is not a number counts as its parameter's default, so the
/// smoothers never hold a NaN.
#[test]
fn a_share_that_is_not_a_number_is_the_default() {
    assert_eq!(Reader::targets([f32::NAN, f32::NAN], 1_000), [0.0, 1_000.0]);
    assert_eq!(Reader::targets([0.25, 2.0], 1_000), [250.0, 1_000.0]);
}

/// `start` on a 5 Hz LFO from `C/N + 0.01` to 0.9 of a 60 s recording, with
/// `end` at 1: most samples move it past 10 ms, and the hold sends at most
/// one jump in each 5 ms.
#[test]
fn a_fast_lfo_sends_at_most_one_jump_in_each_5_ms() {
    let frames = 60.0 * f64::from(RATE);
    let low = 480.0 / frames + 0.01;
    let share = |k: usize| low + (0.9 - low) * (0.5 + 0.5 * (2.0 * PI * 5.0 * k as f64 / f64::from(RATE)).sin());
    let mut hold = MarkerHold::new(RATE);
    hold.snap([(share(0) * frames).round(), frames]);
    let targets = |k: usize| [(share(k) * frames).round(), frames];
    let jumps = drive(&mut hold, RATE as usize, targets, |_| false, |_, _| {});
    assert!(jumps.len() > 100, "{} jumps", jumps.len());
    for pair in jumps.windows(2) {
        assert!(pair[1] - pair[0] >= N5, "{pair:?}");
    }
}

/// A pitch that is not a number runs at the largest step; one that is runs
/// at `2^(10v)`.
#[test]
fn the_speed_follows_the_pitch() {
    assert_eq!(Reader::speed(f32::NAN, 0.0, 0.0), f64::INFINITY);
    assert_eq!(Reader::speed(0.0, 0.0, 0.0), 1.0);
    // 0.1 as `f32` is a little above 0.1.
    assert!((Reader::speed(0.1, 0.0, 0.0) - 2.0).abs() < 1e-7);
    assert_eq!(Reader::speed(0.0, 12.0, -1.0), 1.0);
}

/// The reader's inputs for one call: `pitch`, `phase`, and `trigger`, each
/// `None` while unplugged.
struct Inputs<'a> {
    pitch: Option<&'a [f32]>,
    phase: Option<&'a [f32]>,
    trigger: Option<&'a [f32]>,
}

/// Runs `reader` once over `frames` frames of `data`, and returns `out`.
fn run(reader: &mut Reader, data: &[SlotData], frames: usize, inputs: &Inputs<'_>) -> Vec<f32> {
    let zeros = vec![0.0; frames];
    let ports = [inputs.pitch, inputs.phase, inputs.trigger];
    let slices: Vec<&[f32]> = ports.iter().map(|port| port.unwrap_or(&zeros)).collect();
    let connected: Vec<bool> = ports.iter().map(Option::is_some).collect();
    let mut out = vec![0.0; frames];
    let ctx = kudelma_core::ProcessContext::new(RATE, frames, &[]).with_data(data);
    testing::run_with_context(reader, &ctx, &slices, &connected, &mut [&mut out]);
    out
}

/// Nothing patched.
const UNPLUGGED: Inputs<'static> = Inputs {
    pitch: None,
    phase: None,
    trigger: None,
};

/// The shared test audio, mono, as slot data.
fn audio() -> (Vec<f32>, Vec<SlotData>) {
    let buffer = test_buffer(RATE, 1);
    (buffer.channel(0).to_vec(), vec![SlotData::Buffer(Arc::new(buffer))])
}

/// A fresh reader adopts its first audio with no fade: its first sample is
/// `level × x[s]`.
#[test]
fn a_fresh_reader_starts_at_full_level() {
    let (x, data) = audio();
    let mut reader = Reader::new(RATE);
    reader.set_param(Reader::START, 0.25);
    reader.set_param(Reader::LEVEL, 0.5);
    reader.reset();
    let out = run(&mut reader, &data, 4, &UNPLUGGED);
    assert_eq!(out[0], 0.5 * x[12_000]);
    assert_eq!(out[1], 0.5 * x[12_001]);
}

/// With a phase cable a trigger does nothing, and pulling the cable while
/// the gate is high does not fire. The first half is a guard: `SampleRead`
/// also drops a trigger while a cable drives it. The second half is the real
/// test, of the module's edge detector, which follows the gate every sample.
#[test]
fn a_trigger_needs_the_own_phase() {
    let (_, data) = audio();
    let frames = 64;
    let high = vec![1.0; frames];
    let phase: Vec<f32> = (0..frames).map(|k| k as f32 / 48_000.0).collect();
    let mut reader = Reader::new(RATE);
    reader.reset();
    run(&mut reader, &data, frames, &UNPLUGGED);
    let cable = Inputs {
        phase: Some(&phase),
        trigger: Some(&high),
        ..UNPLUGGED
    };
    run(&mut reader, &data, frames, &cable);
    assert_eq!(reader.read.fading_reads(), 0);
    let pulled = Inputs {
        trigger: Some(&high),
        ..UNPLUGGED
    };
    run(&mut reader, &data, frames, &pulled);
    assert_eq!(reader.read.fading_reads(), 0);
    assert!(reader.read.fade_ready());
}

/// New audio, after the first, starts a fade-in from silence; the first
/// audio was adopted with none.
#[test]
fn new_audio_fades_in() {
    let (_, data) = audio();
    let other = vec![SlotData::Buffer(Arc::new(test_buffer(RATE, 2)))];
    let mut reader = Reader::new(RATE);
    reader.reset();
    run(&mut reader, &data, 100, &UNPLUGGED);
    assert!(reader.read.fade_ready());
    let out = run(&mut reader, &other, 4, &UNPLUGGED);
    assert_eq!(out[0], 0.0);
    assert!(!reader.read.fade_ready());
    let out = run(&mut reader, &[SlotData::Empty], 4, &UNPLUGGED);
    assert!(out.iter().all(|y| y.is_finite()));
}

/// The largest output step a rule 21 seam with markers moving `v` samples
/// per sample can take, with the fades of jumps on top (B1's step bound).
fn step_bound(d: f64, a: f64, v: f64, fade: f64) -> f64 {
    let fade_term = if fade < 1.0 {
        0.0
    } else {
        PI / fade * (1.0 + 2.0 * v) * a
    };
    2f64.sqrt() * (1.0 + 2.0 * v) * d + fade_term + 2f64.sqrt() * PI / N5 as f64 * a + 2.0 * d + 1e-6
}

/// Fast marker modulation: `start` on a 5 Hz LFO from `C/N + 0.01` to 0.9 of
/// a 60 s recording, with `end` at 1, so the fade stays `C` before `start`.
/// Every output step is within the step bound at that sample's marker speed,
/// and the fade clock falls at most once in each 5 ms.
#[test]
fn fast_marker_modulation_stays_smooth() {
    let one = test_buffer(RATE, 1);
    let x: Vec<f32> = (0..60).flat_map(|_| one.channel(0).iter().copied()).collect();
    let d = x.windows(2).map(|w| f64::from((w[1] - w[0]).abs())).fold(0.0, f64::max);
    let a = x.iter().map(|v| f64::from(v.abs())).fold(0.0, f64::max);
    let frames = x.len() as f64;
    let data = vec![SlotData::Buffer(Arc::new(kudelma_core::Buffer::new(vec![x], RATE)))];
    let low = 480.0 / frames + 0.01;
    let share = |k: usize| low + (0.9 - low) * (0.5 + 0.5 * (2.0 * PI * 5.0 * k as f64 / f64::from(RATE)).sin());

    let mut reader = Reader::new(RATE);
    reader.set_param(Reader::START, share(0) as f32);
    reader.reset();
    let mut last_fall = None;
    let mut before = (0.0_f32, [0.0, frames]);
    for k in 0..RATE as usize / 2 {
        reader.set_param(Reader::START, share(k) as f32);
        let ready = reader.read.fade_ready();
        let y = run(&mut reader, &data, 1, &UNPLUGGED)[0];
        let markers = reader.hold.markers.map(|m| m.current());
        let fell = ready && !reader.read.fade_ready();
        if fell {
            if let Some(last) = last_fall {
                assert!(k - last >= N5, "fades at {last} and {k}");
            }
            last_fall = Some(k);
        }
        if k > 0 {
            let v = if fell {
                0.0
            } else {
                (markers[0] - before.1[0]).abs().max((markers[1] - before.1[1]).abs())
            };
            let step = f64::from((y - before.0).abs());
            assert!(step <= step_bound(d, a, v, 480.0), "sample {k}: step {step}, v {v}");
        }
        before = (y, markers);
    }
    assert!(last_fall.is_some());
}
