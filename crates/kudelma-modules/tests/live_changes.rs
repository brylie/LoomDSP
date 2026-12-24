//! A parameter or transport change during a render lands on the same frame at
//! every block size (module test harness, Changes during a render). A module that
//! follows a change by the block, not by the frame, breaks hard rule 2.

use crate::common;

use common::{busy_each, changed, dsp_modules};
use kudelma_core::{ModuleDescriptor, TimeSignature, TransportSettings, input, output, param};
use kudelma_modules::{clock, level, lfo, mix, transport};
use kudelma_test::{DEFAULT_SAMPLE_RATE, Harness, Signal};
use std::panic::{AssertUnwindSafe, catch_unwind};

/// Frames in each render.
const FRAMES: usize = 9_600;

/// The frame of each change. No block size above 1 lands on it, so a block must
/// end there for the change to land on its frame.
const CHANGE: usize = 5_003;

/// [`CHANGE`] in seconds.
fn change_at() -> f64 {
    CHANGE as f64 / f64::from(DEFAULT_SAMPLE_RATE)
}

/// A playing transport at `tempo` in 4/4.
fn playing(tempo: f64) -> TransportSettings {
    TransportSettings {
        tempo,
        ..TransportSettings::default()
    }
}

/// Moves each parameter of every DSP module in turn, on `inputs`, and panics with
/// all that depend on the block size.
fn check_every_parameter(inputs: impl Fn(Harness, &'static ModuleDescriptor) -> Harness) {
    let mut failed = Vec::new();
    for descriptor in dsp_modules() {
        for key in descriptor.param_keys() {
            let harness = inputs(
                Harness::new(descriptor).frames(FRAMES).transport(playing(130.0)),
                descriptor,
            )
            .param_at(change_at(), key, changed(key.spec()));
            if catch_unwind(AssertUnwindSafe(|| harness.check_block_sizes())).is_err() {
                failed.push((descriptor.id, key.name()));
            }
        }
    }
    assert!(failed.is_empty(), "these depend on the block size: {failed:?}");
}

/// Every parameter of every module, with inputs on their port defaults.
#[test]
fn every_parameter_change_lands_on_its_frame_with_default_inputs() {
    check_every_parameter(|harness, _| harness);
}

/// Every parameter of every module, with a busy signal on every input.
#[test]
fn every_parameter_change_lands_on_its_frame_with_busy_inputs() {
    check_every_parameter(busy_each);
}

/// Runs every DSP module through a tempo change, a stop, and a time signature
/// change, on `inputs`, and panics with all that depend on the block size.
fn check_every_transport_change(inputs: impl Fn(Harness, &'static ModuleDescriptor) -> Harness) {
    let start = playing(130.0);
    let changes = [
        playing(90.0),
        TransportSettings {
            running: false,
            ..start
        },
        TransportSettings {
            time_signature: TimeSignature::new(3, 4),
            ..start
        },
    ];
    let mut failed = Vec::new();
    for descriptor in dsp_modules() {
        for change in changes {
            let harness = inputs(Harness::new(descriptor).frames(FRAMES).transport(start), descriptor)
                .transport_at(change_at(), change);
            if catch_unwind(AssertUnwindSafe(|| harness.check_block_sizes())).is_err() {
                failed.push((descriptor.id, change.tempo, change.running, change.time_signature));
            }
        }
    }
    assert!(failed.is_empty(), "these depend on the block size: {failed:?}");
}

/// Every transport change on every module, with inputs on their port defaults, so
/// a module that follows the bar through a port default sees it.
#[test]
fn every_transport_change_lands_on_its_frame_with_default_inputs() {
    check_every_transport_change(|harness, _| harness);
}

/// Every transport change on every module, with a busy signal on every input.
#[test]
fn every_transport_change_lands_on_its_frame_with_busy_inputs() {
    check_every_transport_change(busy_each);
}

/// A smoothed parameter glides from the frame of the change, not before, and the
/// glide is bit-identical at every block size. Scale smooths both its factor
/// and its offset, so its output shows each glide: with an input of 1, a
/// factor of 2 or an offset of 1 moves the output from 1 to 2.
#[test]
fn a_smoothed_parameter_glides_from_its_frame() {
    let factor = param!(level::SCALE, "factor");
    for param in [factor, param!(level::SCALE, "offset")] {
        let target = if param == factor { 2.0 } else { 1.0 };
        let render = Harness::new(&level::SCALE)
            .frames(FRAMES)
            .input(input!(level::SCALE, "in"), Signal::constant(1.0))
            .param_at(change_at(), param, target)
            .check_block_sizes();
        let out = render.output(output!(level::SCALE, "out"));
        assert_eq!(out[CHANGE - 1], 1.0, "{param}: no change before the frame");
        let early = out[CHANGE + 8];
        assert!(early > 1.0 && early < 2.0, "{param}: it glides, not jumps: {early}");
        assert_eq!(out[FRAMES - 1], 2.0, "{param}: it arrives");
    }
}

/// A pan glides from the frame of the change, over its 5 ms smoothing, and
/// the position is smoothed before the gains are taken, so the power of a
/// mono input stays the same on every frame of the glide. A pan read at
/// once, or smoothed ten times slower, fails here.
#[test]
fn a_pan_glides_from_its_frame_at_constant_power() {
    // A silent stereo pair on `in1` makes the output stereo.
    let render = Harness::new(&mix::STEREO_MIXER)
        .frames(FRAMES)
        .stereo_input(
            input!(mix::STEREO_MIXER, "in1"),
            [Signal::constant(0.0), Signal::constant(0.0)],
        )
        .input(input!(mix::STEREO_MIXER, "in2"), Signal::constant(0.5))
        .param_at(change_at(), param!(mix::STEREO_MIXER, "pan2"), 1.0)
        .check_block_sizes();
    let left = render.voice_output(output!(mix::STEREO_MIXER, "out"), 0, 0);
    let right = render.voice_output(output!(mix::STEREO_MIXER, "out"), 0, 1);
    let (from, to) = (0.5 * std::f32::consts::FRAC_1_SQRT_2, 0.5);
    assert!((right[CHANGE - 1] - from).abs() < 1e-6, "no change before the frame");
    let early = right[CHANGE + 24];
    assert!(early > from && early < to, "it glides, not jumps: {early}");
    // A tenth of the way through a 5 ms glide the position is about 0.4,
    // so the left side is about 0.225; a glide of 1 ms or 10 ms is far off.
    let early_left = left[CHANGE + 24];
    assert!((early_left - 0.2249).abs() < 0.02, "the glide's pace: {early_left}");
    let settled = right[CHANGE + 240];
    assert!((settled - to).abs() < 0.01 * to, "within 1% at 5 ms: {settled}");
    for i in CHANGE - 1..CHANGE + 480 {
        let power = left[i] * left[i] + right[i] * right[i];
        assert!((power - 0.25).abs() < 1e-6, "frame {i}: power {power}");
    }
}

/// Clock follows a tempo change and a stop at every block size.
#[test]
fn clock_follows_transport_changes() {
    let stopped = TransportSettings {
        running: false,
        ..playing(130.0)
    };
    for settings in [playing(90.0), stopped] {
        Harness::new(&clock::CLOCK)
            .frames(FRAMES)
            .transport(playing(130.0))
            .transport_at(change_at(), settings)
            .check_block_sizes();
    }
}

/// An LFO in sync mode follows a tempo change at every block size.
#[test]
fn a_synced_lfo_follows_a_tempo_change() {
    Harness::new(&lfo::LFO)
        .frames(FRAMES)
        .param(param!(lfo::LFO, "sync"), 1.0)
        .transport(playing(130.0))
        .transport_at(change_at(), playing(90.0))
        .check_block_sizes();
}

/// The frames where `harness` fires Transport's `jump` output.
fn jumps(harness: &Harness) -> Vec<usize> {
    let render = harness.check_block_sizes();
    let jump = render.output(output!(transport::TRANSPORT, "jump"));
    (0..jump.len()).filter(|&frame| jump[frame] > 0.5).collect()
}

/// A time signature change is a jump for one call, on its frame (clock spec,
/// rule 10). A tempo or running change is not, and neither is setting the same
/// time signature again.
#[test]
fn only_a_time_signature_change_is_a_jump() {
    let start = || {
        Harness::new(&transport::TRANSPORT)
            .frames(FRAMES)
            .transport(playing(130.0))
    };
    let three_four = TransportSettings {
        time_signature: TimeSignature::new(3, 4),
        ..playing(130.0)
    };
    assert_eq!(jumps(&start().transport_at(change_at(), three_four)), [CHANGE]);
    assert_eq!(
        jumps(&start().transport_at(change_at(), playing(90.0))),
        Vec::<usize>::new()
    );
    assert_eq!(
        jumps(&start().transport_at(change_at(), playing(130.0))),
        Vec::<usize>::new()
    );
    let stopped = TransportSettings {
        running: false,
        ..playing(130.0)
    };
    assert_eq!(jumps(&start().transport_at(change_at(), stopped)), Vec::<usize>::new());
}

/// Two changes on one frame are one change: a time signature change keeps its
/// jump when a tempo change follows it there. A change on frame 0 replaces the
/// starting transport, and is a jump there.
#[test]
fn changes_on_one_frame_keep_the_jump() {
    let start = || {
        Harness::new(&transport::TRANSPORT)
            .frames(FRAMES)
            .transport(playing(130.0))
    };
    let three_four = TransportSettings {
        time_signature: TimeSignature::new(3, 4),
        ..playing(130.0)
    };
    let both = start().transport_at(change_at(), three_four).transport_at(
        change_at(),
        TransportSettings {
            tempo: 90.0,
            ..three_four
        },
    );
    assert_eq!(jumps(&both), [CHANGE]);
    assert_eq!(jumps(&start().transport_at(0.0, three_four)), [0]);
}
