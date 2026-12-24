//! The engine runs stereo (ADR-0020, `docs/design/stereo.md`): per-channel
//! copies, downmixes, `Stereo` ports, and per-channel delay state.

use crate::stereo_modules;

use kudelma_core::{EngineParts, ModuleId, input, output, param};
use stereo_modules::*;

/// The block sizes the module test harness uses.
const BLOCKS: [usize; 3] = [1, 77, 512];

fn add(parts: &mut EngineParts, kind: &'static kudelma_core::ModuleDescriptor) -> ModuleId {
    parts.controller.add_module(kind).unwrap()
}

fn connect(
    parts: &mut EngineParts,
    from: ModuleId,
    output: kudelma_core::OutputKey,
    to: ModuleId,
    input: kudelma_core::InputKey,
) {
    parts.controller.connect_ports(from, output, to, input).unwrap();
}

/// Checks each side of a copied module matches a mono run of that side.
#[test]
fn each_side_of_a_copied_module_matches_a_mono_run_of_that_side() {
    const FRAMES: usize = 2000;
    for block in BLOCKS {
        let mut parts = engine(512);
        let ramp = add(&mut parts, &RAMP);
        let lag = add(&mut parts, &LAG);
        let split = add(&mut parts, &SPLIT);
        let channels = add(&mut parts, &SPLIT);
        connect(&mut parts, ramp, output!(RAMP, "out"), lag, input!(LAG, "in"));
        connect(&mut parts, lag, output!(LAG, "out"), split, input!(SPLIT, "in"));
        connect(&mut parts, lag, output!(LAG, "channel"), channels, input!(SPLIT, "in"));
        let mut capture = Capture::new(
            &mut parts,
            &[
                (split, output!(SPLIT, "left")),
                (split, output!(SPLIT, "right")),
                (channels, output!(SPLIT, "left")),
                (channels, output!(SPLIT, "right")),
            ],
        );
        let report = parts.controller.commit().unwrap();
        assert!(report.runs_per_channel(lag));
        assert!(!report.runs_per_channel(split));
        capture.render(&mut parts, FRAMES, block);

        let (mut left, mut right) = (0.0, 0.0);
        for n in 0..FRAMES {
            left = lag_step(left, ramp_left(n), 0.25);
            right = lag_step(right, ramp_right(n), 0.25);
            assert_eq!(capture.get(0)[n], left, "left, frame {n}, block {block}");
            assert_eq!(capture.get(1)[n], right, "right, frame {n}, block {block}");
        }
        // `ProcessContext::channel` tells each copy its side.
        assert!(capture.get(2).iter().all(|&x| x == 0.0));
        assert!(capture.get(3).iter().all(|&x| x == 1.0));
    }
}

/// Checks downmixes follow the input signal type.
#[test]
fn downmixes_follow_the_input_signal_type() {
    let mut parts = engine(64);
    let level = add(&mut parts, &PAIR);
    let gate = add(&mut parts, &PAIR);
    let phase = add(&mut parts, &PAIR);
    let read = add(&mut parts, &READ);
    let set = |parts: &mut EngineParts, module: ModuleId, left: f32, right: f32| {
        parts.controller.set(module, param!(PAIR, "left"), left).unwrap();
        parts.controller.set(module, param!(PAIR, "right"), right).unwrap();
    };
    set(&mut parts, level, 0.2, 0.4);
    set(&mut parts, gate, 1.0, 0.0);
    set(&mut parts, phase, 0.9, 0.1);
    connect(&mut parts, level, output!(PAIR, "out"), read, input!(READ, "level"));
    connect(&mut parts, gate, output!(PAIR, "out"), read, input!(READ, "gate"));
    connect(&mut parts, phase, output!(PAIR, "out"), read, input!(READ, "phase"));
    let mut capture = Capture::new(
        &mut parts,
        &[
            (read, output!(READ, "level")),
            (read, output!(READ, "gate")),
            (read, output!(READ, "phase")),
        ],
    );
    let report = parts.controller.commit().unwrap();
    assert!(!report.runs_per_channel(read));
    capture.render(&mut parts, 64, 64);

    // Audio, modulation, and pitch: the mean.
    let mean = (0.2_f32 + 0.4) * 0.5;
    assert!(capture.get(0).iter().all(|&x| x == mean), "{:?}", &capture.get(0)[..4]);
    // A gate high on one side only stays high (the mean would be 0.5, low).
    assert!(capture.get(1).iter().all(|&x| x == 1.0));
    // A phase across the wrap: 0.9 and 0.1 meet at 0.0, not 0.5.
    assert!(capture.get(2).iter().all(|&x| x == 0.0), "{:?}", &capture.get(2)[..4]);

    // Exactly half a cycle apart: the fixed tie rule gives 0.0, every run.
    set(&mut parts, phase, 0.25, 0.75);
    capture.render(&mut parts, 64, 64);
    assert!(
        capture.get(2)[64..].iter().all(|&x| x == 0.0),
        "{:?}",
        &capture.get(2)[64..68]
    );
}

/// Checks a mono cable into a stereo input reads the same on both sides.
#[test]
fn a_mono_cable_into_a_stereo_input_reads_the_same_on_both_sides() {
    let mut parts = engine(64);
    let mono = add(&mut parts, &MONO_RAMP);
    let split = add(&mut parts, &SPLIT);
    connect(&mut parts, mono, output!(MONO_RAMP, "out"), split, input!(SPLIT, "in"));
    let mut capture = Capture::new(
        &mut parts,
        &[(split, output!(SPLIT, "left")), (split, output!(SPLIT, "right"))],
    );
    let report = parts.controller.commit().unwrap();
    assert!(report.stereo_outputs.is_empty());
    capture.render(&mut parts, 300, 64);
    for n in 0..300 {
        assert_eq!(capture.get(0)[n], ramp_left(n));
        assert_eq!(capture.get(1)[n], ramp_left(n));
    }
}

/// A module can ask whether a `Stereo` input reads a stereo cable: not with
/// no cable or a mono one, and from the first frame when a stereo cable
/// arrives. When a mono cable takes its place, the answer changes at once,
/// while the right side still fades to the left over the cable fade.
#[test]
fn a_module_knows_a_stereo_cable_from_a_mono_one() {
    let fade = (SAMPLE_RATE * kudelma_core::cable_fade::CABLE_FADE_SECONDS).round() as usize;
    let mut parts = engine(64);
    let stereo = add(&mut parts, &RAMP);
    let mono = add(&mut parts, &MONO_RAMP);
    let width = add(&mut parts, &WIDTH);
    let split = add(&mut parts, &SPLIT);
    let after = add(&mut parts, &SPLIT);
    // The stereo output feeds a cable, so it has a stereo pointer at port 0.
    connect(&mut parts, width, output!(WIDTH, "out"), after, input!(SPLIT, "in"));
    let mut capture = Capture::new(
        &mut parts,
        &[
            (width, output!(WIDTH, "stereo")),
            (split, output!(SPLIT, "left")),
            (split, output!(SPLIT, "right")),
        ],
    );
    parts.controller.commit().unwrap();
    capture.render(&mut parts, 64, 64);
    assert!(
        capture.get(0).iter().all(|&x| x == 0.0),
        "no cable, and not the output's"
    );
    connect(&mut parts, mono, output!(MONO_RAMP, "out"), width, input!(WIDTH, "in"));
    parts.controller.commit().unwrap();
    capture.render(&mut parts, 64, 64);
    assert!(capture.get(0)[64..].iter().all(|&x| x == 0.0), "a mono cable");
    connect(&mut parts, stereo, output!(RAMP, "out"), width, input!(WIDTH, "in"));
    connect(&mut parts, stereo, output!(RAMP, "out"), split, input!(SPLIT, "in"));
    parts.controller.commit().unwrap();
    capture.render(&mut parts, 64, 64);
    assert!(
        capture.get(0)[128..].iter().all(|&x| x == 1.0),
        "a stereo cable, from its first frame"
    );
    connect(&mut parts, mono, output!(MONO_RAMP, "out"), width, input!(WIDTH, "in"));
    connect(&mut parts, mono, output!(MONO_RAMP, "out"), split, input!(SPLIT, "in"));
    parts.controller.commit().unwrap();
    capture.render(&mut parts, 1024, 64);
    assert!(capture.get(0)[192..].iter().all(|&x| x == 0.0), "mono at once");
    let (left, right) = (&capture.get(1)[192..], &capture.get(2)[192..]);
    assert_ne!(left[0], right[0], "the right side still fades");
    assert_eq!(left[fade..], right[fade..], "and reads the left after the fade");
}

/// Unknown modules stay silent when a stereo cable reaches their saved ports.
#[test]
fn stereo_cables_through_an_unknown_module_stay_silent() {
    let mut parts = engine(64);
    let source = add(&mut parts, &RAMP);
    let unknown = parts
        .controller
        .add_unknown(kudelma_core::UnknownModule {
            kind: "future.effect@1".into(),
            params: Default::default(),
            ranges: Default::default(),
            data: Default::default(),
            inputs: vec!["in".into()],
            outputs: vec!["out".into()],
            parameters: Vec::new(),
        })
        .unwrap();
    let split = add(&mut parts, &SPLIT);
    #[expect(
        clippy::disallowed_methods,
        reason = "edge: an unknown module has no descriptor, so its ports go by name (ADR-0080)"
    )]
    let (unknown_in, unknown_out) = (
        parts.controller.input_ref(unknown, "in").unwrap(),
        parts.controller.output_ref(unknown, "out").unwrap(),
    );
    let source_out = parts.controller.output(source, output!(RAMP, "out")).unwrap();
    let split_in = parts.controller.input(split, input!(SPLIT, "in")).unwrap();
    parts.controller.connect(source_out, unknown_in).unwrap();
    parts.controller.connect(unknown_out, split_in).unwrap();
    let mut capture = Capture::new(
        &mut parts,
        &[(split, output!(SPLIT, "left")), (split, output!(SPLIT, "right"))],
    );
    let report = parts.controller.commit().unwrap();
    assert!(!report.runs_per_channel(unknown));
    capture.render(&mut parts, 128, 64);
    assert!(capture.get(0).iter().all(|&sample| sample == 0.0));
    assert!(capture.get(1).iter().all(|&sample| sample == 0.0));
}

/// `y[n] = x[n] + y[n - 1] / 2` on each side, through a loop.
fn check_stereo_loop(with_delay_module: bool) {
    const FRAMES: usize = 1500;
    for block in BLOCKS {
        let mut parts = engine(512);
        let ramp = add(&mut parts, &RAMP);
        let sum = add(&mut parts, &ADD);
        let split = add(&mut parts, &SPLIT);
        connect(&mut parts, ramp, output!(RAMP, "out"), sum, input!(ADD, "a"));
        if with_delay_module {
            let delay = add(&mut parts, &DELAY);
            connect(&mut parts, sum, output!(ADD, "out"), delay, input!(DELAY, "in"));
            connect(&mut parts, delay, output!(DELAY, "out"), sum, input!(ADD, "b"));
        } else {
            connect(&mut parts, sum, output!(ADD, "out"), sum, input!(ADD, "b"));
        }
        connect(&mut parts, sum, output!(ADD, "out"), split, input!(SPLIT, "in"));
        let mut capture = Capture::new(
            &mut parts,
            &[(split, output!(SPLIT, "left")), (split, output!(SPLIT, "right"))],
        );
        let report = parts.controller.commit().unwrap();
        assert!(report.runs_per_channel(sum));
        assert_eq!(report.loops.len(), 1);
        assert_eq!(report.inserted_delays().count(), usize::from(!with_delay_module));
        capture.render(&mut parts, FRAMES, block);

        let (mut left, mut right) = (0.0_f32, 0.0_f32);
        for n in 0..FRAMES {
            left = ramp_left(n) + 0.5 * left;
            right = ramp_right(n) + 0.5 * right;
            assert_eq!(capture.get(0)[n], left, "left, frame {n}, block {block}");
            assert_eq!(capture.get(1)[n], right, "right, frame {n}, block {block}");
        }
    }
}

/// Checks a stereo loop through a unit delay keeps each side apart.
#[test]
fn a_stereo_loop_through_a_unit_delay_keeps_each_side_apart() {
    check_stereo_loop(true);
}

/// Checks a stereo loop with an inserted delay keeps each side apart.
#[test]
fn a_stereo_loop_with_an_inserted_delay_keeps_each_side_apart() {
    check_stereo_loop(false);
}

/// A mono feedback delay keeps its held sample when the loop becomes stereo.
#[test]
fn feedback_delays_keep_the_mono_state_when_the_loop_becomes_stereo() {
    for (explicit_delay, block) in [false, true]
        .into_iter()
        .flat_map(|explicit| BLOCKS.map(|block| (explicit, block)))
    {
        let mut parts = engine(512);
        let mono = add(&mut parts, &MONO_RAMP);
        let pair = add(&mut parts, &PAIR);
        let sum = add(&mut parts, &ADD);
        let split = add(&mut parts, &SPLIT);
        parts.controller.set(pair, param!(PAIR, "left"), 0.25).unwrap();
        parts.controller.set(pair, param!(PAIR, "right"), 0.25).unwrap();
        connect(&mut parts, mono, output!(MONO_RAMP, "out"), sum, input!(ADD, "a"));
        if explicit_delay {
            let delay = add(&mut parts, &DELAY);
            connect(&mut parts, sum, output!(ADD, "out"), delay, input!(DELAY, "in"));
            connect(&mut parts, delay, output!(DELAY, "out"), sum, input!(ADD, "b"));
        } else {
            connect(&mut parts, sum, output!(ADD, "out"), sum, input!(ADD, "b"));
        }
        connect(&mut parts, sum, output!(ADD, "out"), split, input!(SPLIT, "in"));
        let mut capture = Capture::new(
            &mut parts,
            &[(split, output!(SPLIT, "left")), (split, output!(SPLIT, "right"))],
        );
        parts.controller.commit().unwrap();
        capture.render(&mut parts, 128, block);
        assert_ne!(capture.get(0)[127], 0.0);
        connect(&mut parts, pair, output!(PAIR, "out"), sum, input!(ADD, "a"));
        parts.controller.commit().unwrap();
        capture.render(&mut parts, 64, block);
        assert_eq!(
            &capture.get(0)[128..],
            &capture.get(1)[128..],
            "explicit delay: {explicit_delay}, block: {block}"
        );
    }
}

/// Stereo entering only a downmix input leaves the feedback loop mono.
#[test]
fn downmixed_stereo_input_in_a_mono_feedback_loop() {
    for block in BLOCKS {
        let mut parts = engine(512);
        let pair = add(&mut parts, &PAIR);
        let read = add(&mut parts, &READ);
        let add = add(&mut parts, &ADD);
        parts.controller.set(pair, param!(PAIR, "left"), 0.2).unwrap();
        parts.controller.set(pair, param!(PAIR, "right"), 0.4).unwrap();
        connect(&mut parts, pair, output!(PAIR, "out"), read, input!(READ, "level"));
        connect(&mut parts, read, output!(READ, "level"), add, input!(ADD, "a"));
        connect(&mut parts, add, output!(ADD, "out"), read, input!(READ, "gate"));
        let mut capture = Capture::new(
            &mut parts,
            &[(read, output!(READ, "level")), (add, output!(ADD, "out"))],
        );
        let report = parts.controller.commit().unwrap();
        assert_eq!(report.loops.len(), 1);
        assert!(!report.runs_per_channel(read));
        assert!(!report.runs_per_channel(add));
        capture.render(&mut parts, 512, block);
        let mean = (0.2_f32 + 0.4) * 0.5;
        assert!(capture.get(0).iter().all(|&sample| sample == mean));
        assert!(capture.get(1)[1..].iter().all(|&sample| sample == mean));
    }
}

/// Checks a stereo source modulating a module that runs as one gives the mean.
#[test]
fn a_stereo_source_modulating_a_module_that_runs_as_one_gives_the_mean() {
    let mut parts = engine(64);
    let pair = add(&mut parts, &PAIR);
    let read = add(&mut parts, &READ);
    parts.controller.set(pair, param!(PAIR, "left"), 0.2).unwrap();
    parts.controller.set(pair, param!(PAIR, "right"), 0.4).unwrap();
    parts
        .controller
        .assign(pair, output!(PAIR, "out"), read, param!(READ, "p"), 1.0)
        .unwrap();
    let mut capture = Capture::new(&mut parts, &[(read, output!(READ, "p"))]);
    let report = parts.controller.commit().unwrap();
    // An assignment never makes a module run per channel (rule 17).
    assert!(!report.runs_per_channel(read));
    capture.render(&mut parts, 64, 64);
    assert!(
        capture.get(0).iter().all(|&x| (x - 0.3).abs() < 1e-6),
        "{:?}",
        &capture.get(0)[..4]
    );
}

/// Checks each copy reads its own side of a stereo modulation source.
#[test]
fn each_copy_reads_its_own_side_of_a_stereo_modulation_source() {
    let mut parts = engine(64);
    let ramp = add(&mut parts, &RAMP);
    let lag = add(&mut parts, &LAG);
    let pair = add(&mut parts, &PAIR);
    let split = add(&mut parts, &SPLIT);
    parts.controller.set(pair, param!(PAIR, "left"), 0.1).unwrap();
    parts.controller.set(pair, param!(PAIR, "right"), 0.5).unwrap();
    connect(&mut parts, ramp, output!(RAMP, "out"), lag, input!(LAG, "in"));
    connect(&mut parts, lag, output!(LAG, "coef"), split, input!(SPLIT, "in"));
    parts
        .controller
        .assign(pair, output!(PAIR, "out"), lag, param!(LAG, "coef"), 1.0)
        .unwrap();
    let mut capture = Capture::new(
        &mut parts,
        &[(split, output!(SPLIT, "left")), (split, output!(SPLIT, "right"))],
    );
    parts.controller.commit().unwrap();
    capture.render(&mut parts, 64, 64);
    // Base 0.25 plus each side of the source.
    assert!(
        capture.get(0).iter().all(|&x| (x - 0.35).abs() < 1e-6),
        "{:?}",
        &capture.get(0)[..4]
    );
    assert!(
        capture.get(1).iter().all(|&x| (x - 0.75).abs() < 1e-6),
        "{:?}",
        &capture.get(1)[..4]
    );
}

/// Checks a parameter change reaches both copies.
#[test]
fn a_parameter_change_reaches_both_copies() {
    let mut parts = engine(64);
    let ramp = add(&mut parts, &RAMP);
    let lag = add(&mut parts, &LAG);
    let split = add(&mut parts, &SPLIT);
    connect(&mut parts, ramp, output!(RAMP, "out"), lag, input!(LAG, "in"));
    connect(&mut parts, lag, output!(LAG, "coef"), split, input!(SPLIT, "in"));
    let mut capture = Capture::new(
        &mut parts,
        &[(split, output!(SPLIT, "left")), (split, output!(SPLIT, "right"))],
    );
    parts.controller.commit().unwrap();
    capture.render(&mut parts, 64, 64);
    parts.controller.set(lag, param!(LAG, "coef"), 0.6).unwrap();
    capture.render(&mut parts, 64, 64);
    for side in 0..2 {
        assert!(capture.get(side)[..64].iter().all(|&x| x == 0.25));
        assert!(capture.get(side)[64..].iter().all(|&x| x == 0.6));
    }
}

/// Checks a new copy starts with the current parameters.
#[test]
fn a_new_copy_starts_with_the_current_parameters() {
    let mut parts = engine(64);
    let ramp = add(&mut parts, &RAMP);
    let lag = add(&mut parts, &LAG);
    let split = add(&mut parts, &SPLIT);
    parts.controller.set(lag, param!(LAG, "coef"), 0.7).unwrap();
    connect(&mut parts, lag, output!(LAG, "coef"), split, input!(SPLIT, "in"));
    parts.controller.commit().unwrap();
    // The lag turns stereo after its parameter was set.
    connect(&mut parts, ramp, output!(RAMP, "out"), lag, input!(LAG, "in"));
    let mut capture = Capture::new(
        &mut parts,
        &[(split, output!(SPLIT, "left")), (split, output!(SPLIT, "right"))],
    );
    parts.controller.commit().unwrap();
    capture.render(&mut parts, 64, 64);
    assert!(capture.get(0).iter().all(|&x| x == 0.7));
    assert!(capture.get(1).iter().all(|&x| x == 0.7));
}

/// Checks stereo reaches both sides of the audio output.
#[test]
fn stereo_reaches_both_sides_of_the_audio_output() {
    let mut parts = engine(64);
    let pair = add(&mut parts, &PAIR);
    let out = add(&mut parts, &OUT);
    parts.controller.set(pair, param!(PAIR, "left"), 0.2).unwrap();
    parts.controller.set(pair, param!(PAIR, "right"), 0.4).unwrap();
    connect(&mut parts, pair, output!(PAIR, "out"), out, input!(OUT, "in"));
    let mut capture = Capture::new(&mut parts, &[]);
    parts.controller.commit().unwrap();
    // Audio fades in over 10 ms (480 frames) even with safety off, so
    // check after it.
    let (left, right) = capture.render(&mut parts, 1024, 64);
    assert!(left[512..].iter().all(|&x| x == 0.2));
    assert!(right[512..].iter().all(|&x| x == 0.4));
}

/// Checks copies are created and retired with the width.
#[test]
fn copies_are_created_and_retired_with_the_width() {
    let mut parts = engine(64);
    let ramp = add(&mut parts, &RAMP);
    let first = add(&mut parts, &LAG);
    let second = add(&mut parts, &LAG);
    connect(&mut parts, first, output!(LAG, "out"), second, input!(LAG, "in"));
    parts.controller.commit().unwrap();
    let free = parts.controller.free_module_slots();

    connect(&mut parts, ramp, output!(RAMP, "out"), first, input!(LAG, "in"));
    let report = parts.controller.commit().unwrap();
    assert!(report.runs_per_channel(first) && report.runs_per_channel(second));
    assert_eq!(parts.controller.free_module_slots(), free - 2);
    let mut left = [0.0; 64];
    let mut right = [0.0; 64];
    parts.engine.process(&mut left, &mut right);

    let input = parts.controller.input(first, input!(LAG, "in")).unwrap();
    parts.controller.disconnect(input).unwrap();
    let report = parts.controller.commit().unwrap();
    assert!(report.per_channel.is_empty());
    assert_eq!(parts.controller.free_module_slots(), free);
    parts.engine.process(&mut left, &mut right);

    // Removing a module that runs per channel frees both of its slots.
    connect(&mut parts, ramp, output!(RAMP, "out"), first, input!(LAG, "in"));
    parts.controller.commit().unwrap();
    parts.engine.process(&mut left, &mut right);
    parts.controller.remove_module(first).unwrap();
    parts.controller.remove_module(second).unwrap();
    parts.controller.commit().unwrap();
    assert_eq!(parts.controller.free_module_slots(), free + 2);
}

/// `slots_needed` counts the copy slots the next commit takes, by the
/// commit's own plan, and `slots_of` counts a module's slots after it: a
/// stereo cable into two lags needs one right side each (sub-patches.md,
/// The module limit).
#[test]
fn slots_needed_counts_the_copies_the_next_commit_starts() {
    let mut parts = engine(64);
    let ramp = add(&mut parts, &RAMP);
    let first = add(&mut parts, &LAG);
    let second = add(&mut parts, &LAG);
    connect(&mut parts, first, output!(LAG, "out"), second, input!(LAG, "in"));
    parts.controller.commit().unwrap();
    assert_eq!(parts.controller.slots_needed(), 0);
    assert_eq!(parts.controller.slots_of(first), 1);
    connect(&mut parts, ramp, output!(RAMP, "out"), first, input!(LAG, "in"));
    assert_eq!(parts.controller.slots_needed(), 2, "a right side for each lag");
    parts.controller.commit().unwrap();
    assert_eq!(parts.controller.slots_needed(), 0);
    assert_eq!(parts.controller.slots_of(first), 2);
    assert_eq!(parts.controller.slots_of(ModuleId(999)), 0, "no such module");
}

/// Returning a running chain to mono preserves its left copy's state. Its
/// pulled input fades from the left side's last value to 0 (rule 9).
#[test]
fn returning_to_mono_keeps_the_left_state() {
    for block in BLOCKS {
        let mut parts = engine(512);
        let pair = add(&mut parts, &PAIR);
        let lag = add(&mut parts, &LAG);
        let split = add(&mut parts, &SPLIT);
        parts.controller.set(pair, param!(PAIR, "left"), 0.6).unwrap();
        parts.controller.set(pair, param!(PAIR, "right"), -0.8).unwrap();
        connect(&mut parts, pair, output!(PAIR, "out"), lag, input!(LAG, "in"));
        connect(&mut parts, lag, output!(LAG, "out"), split, input!(SPLIT, "in"));
        let mut capture = Capture::new(
            &mut parts,
            &[(split, output!(SPLIT, "left")), (split, output!(SPLIT, "right"))],
        );
        assert!(parts.controller.commit().unwrap().runs_per_channel(lag));
        capture.render(&mut parts, 512, block);
        let old_left = capture.get(0)[511];
        let old_right = capture.get(1)[511];
        assert_ne!(old_left, old_right);

        let input = parts.controller.input(lag, input!(LAG, "in")).unwrap();
        parts.controller.disconnect(input).unwrap();
        assert!(!parts.controller.commit().unwrap().runs_per_channel(lag));
        capture.render(&mut parts, 128, block);
        let mut expected = old_left;
        for frame in 512..640 {
            expected = lag_step(expected, cable_fade(0.6, 0.0, frame - 512), 0.25);
            assert_eq!(capture.get(0)[frame], expected, "left, frame {frame}, block {block}");
            assert_eq!(capture.get(1)[frame], expected, "right, frame {frame}, block {block}");
        }
    }
}

/// Checks turning stereo copies the running state. The plugged input fades
/// in from 0 on both sides together (rule 9).
#[test]
fn turning_stereo_copies_the_running_state() {
    let mut parts = engine(64);
    let mono = add(&mut parts, &MONO_RAMP);
    let ramp = add(&mut parts, &RAMP);
    let sum = add(&mut parts, &ADD);
    let lag = add(&mut parts, &LAG);
    let split = add(&mut parts, &SPLIT);
    connect(&mut parts, mono, output!(MONO_RAMP, "out"), sum, input!(ADD, "a"));
    connect(&mut parts, sum, output!(ADD, "out"), lag, input!(LAG, "in"));
    connect(&mut parts, lag, output!(LAG, "out"), split, input!(SPLIT, "in"));
    let mut capture = Capture::new(
        &mut parts,
        &[(split, output!(SPLIT, "left")), (split, output!(SPLIT, "right"))],
    );
    parts.controller.commit().unwrap();
    capture.render(&mut parts, 64, 64);

    // The unconnected stereo source was skipped and starts at frame zero.
    connect(&mut parts, ramp, output!(RAMP, "out"), sum, input!(ADD, "b"));
    let report = parts.controller.commit().unwrap();
    assert!(report.runs_per_channel(lag));
    capture.render(&mut parts, 64, 64);

    let mut left = 0.0;
    for n in 0..64 {
        left = lag_step(left, ramp_left(n), 0.25);
    }
    let mut right = left;
    for n in 64..128 {
        left = lag_step(
            left,
            ramp_left(n) + 0.5 * cable_fade(0.0, ramp_left(n - 64), n - 64),
            0.25,
        );
        right = lag_step(
            right,
            ramp_left(n) + 0.5 * cable_fade(0.0, ramp_right(n - 64), n - 64),
            0.25,
        );
        assert_eq!(capture.get(0)[n], left, "left keeps its state, frame {n}");
        assert_eq!(capture.get(1)[n], right, "right takes the running state, frame {n}");
    }
}

/// Stereo meters report each side and a scope sees the mean, including
/// cancellation of opposite signals.
#[test]
fn stereo_probe_measures_each_side_and_scopes_the_mean() {
    let mut parts = engine(128);
    let pair = add(&mut parts, &PAIR);
    parts.controller.set(pair, param!(PAIR, "left"), 0.5).unwrap();
    parts.controller.set(pair, param!(PAIR, "right"), -0.5).unwrap();
    let output = parts.controller.output(pair, output!(PAIR, "out")).unwrap();
    let probe = parts
        .controller
        .add_probe(output, kudelma_core::ProbeKind::MeterAndScope)
        .unwrap();
    parts.controller.commit().unwrap();
    parts.engine.process(&mut [0.0; 128], &mut [0.0; 128]);
    let reading = parts.telemetry.pop_meter().unwrap();
    assert_eq!(reading.probe, probe);
    assert_eq!((reading.peak, reading.rms), (0.5, 0.5));
    assert_eq!(reading.right, Some((0.5, 0.5)));
    assert_eq!(reading.last, 0.5, "the last sample is the left side's");
    let samples: Vec<_> = parts
        .telemetry
        .scope()
        .flat_map(|chunk| chunk.samples().to_vec())
        .collect();
    assert_eq!(samples.len(), 128);
    assert!(samples.iter().all(|&sample| sample == 0.0));
}
