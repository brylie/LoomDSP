//! Clock to Phase, Counter, Step Select, Gate Shaper, and the modules they are
//! played with, in the engine (clock.md, arrangement.md, p2-modules.md). Each
//! patch takes its input from Audio In, so a test says on which frame each
//! trigger comes.

use loom_core::audio_input::input_ring;
use loom_core::signal::{EdgeDetector, trigger};
use loom_core::testing::output_high;
use loom_core::{Controller, EngineConfig, ModuleId, ProbeKind, create_engine};

/// The block sizes every test here runs at.
const BLOCKS: [usize; 3] = [1, 77, 512];

/// An input of `frames` frames with a trigger on each frame in `at`.
fn triggers(frames: usize, at: &[usize]) -> Vec<f32> {
    (0..frames).map(|i| trigger(at.contains(&i))).collect()
}

/// The frames where a gate rises.
fn rises(gate: &[f32]) -> Vec<usize> {
    let mut edge = EdgeDetector::new();
    (0..gate.len()).filter(|&i| edge.rising(gate[i])).collect()
}

/// Plays a patch in blocks of `block`. `build` adds it after the Audio In it is
/// given, and names the outputs to read. Returns the samples of each.
fn play(
    block: usize,
    input: &[f32],
    build: impl Fn(&mut Controller, ModuleId) -> Vec<(ModuleId, &'static str)>,
) -> Vec<Vec<f32>> {
    play_with(block, input, build, &[], |_, _| {})
}

/// [`play`], with `change` called before the frames in `at`. A block ends
/// at each of them, so a change lands on the same frame at every block size.
fn play_with(
    block: usize,
    input: &[f32],
    build: impl Fn(&mut Controller, ModuleId) -> Vec<(ModuleId, &'static str)>,
    at: &[usize],
    mut change: impl FnMut(usize, &mut Controller),
) -> Vec<Vec<f32>> {
    let mut parts = create_engine(
        loom_modules::registry(),
        EngineConfig {
            max_block: 512,
            ..EngineConfig::with_sample_rate(48_000.0)
        },
    );
    let (mut writer, reader) = input_ring(input.len(), 1);
    for &x in input {
        assert!(writer.push([x; 8]));
    }
    let c = &mut parts.controller;
    c.set_audio_input(Some(reader)).unwrap();
    let source = c.add_module("loom.io.audio-in").unwrap();
    let outputs = build(c, source);
    let probes: Vec<_> = outputs
        .iter()
        .map(|&(module, name)| {
            let port = c.output_ref(module, name).unwrap();
            c.add_probe(port, ProbeKind::Scope).unwrap()
        })
        .collect();
    c.commit().unwrap();
    let mut samples = vec![Vec::new(); probes.len()];
    let (mut left, mut right) = (vec![0.0; block], vec![0.0; block]);
    let mut done = 0;
    while done < input.len() {
        if at.contains(&done) {
            change(done, &mut parts.controller);
        }
        let next = at.iter().copied().filter(|&f| f > done).min().unwrap_or(input.len());
        let n = block.min(input.len() - done).min(next - done);
        parts.engine.process(&mut left[..n], &mut right[..n]);
        done += n;
        for chunk in parts.telemetry.scope() {
            let index = probes.iter().position(|&id| id == chunk.probe).unwrap();
            samples[index].extend_from_slice(chunk.samples());
        }
    }
    for samples in &samples {
        assert_eq!(samples.len(), input.len());
    }
    samples
}

/// Clock to Phase, then Phase Scale ×4 and Phase Trigger, fires four times per
/// clock trigger, on the clock's own frames and at the quarters between (spec,
/// clock.md acceptance).
#[test]
fn a_clock_is_multiplied_by_four() {
    let ticks: Vec<usize> = (0..10).map(|n| 100 + 1_000 * n).collect();
    let input = triggers(9_500, &ticks);
    for block in BLOCKS {
        let out = play(block, &input, |c, source| {
            let phase = c.add_module("loom.phase.from-clock").unwrap();
            let scale = c.add_module("loom.phase.ratio").unwrap();
            let fire = c.add_module("loom.phase.trigger").unwrap();
            c.set_param_named(scale, "multiply", 4.0).unwrap();
            c.connect_named(source, "out", phase, "clock").unwrap();
            c.connect_named(phase, "phase", scale, "phase").unwrap();
            c.connect_named(scale, "phase", fire, "phase").unwrap();
            vec![(fire, "trigger"), (phase, "running")]
        });
        // The first frame fires because the phase is exactly 0 there, and the
        // second trigger finds it still at 0. From then on, every 250 samples.
        let expected: Vec<usize> = [0].into_iter().chain((1_350..9_500).step_by(250)).collect();
        assert_eq!(rises(&out[0]), expected, "block {block}");
        assert_eq!(rises(&out[1]), [1_100], "block {block}");
    }
}

/// Adds a module with these parameters.
fn add(c: &mut Controller, id: &str, params: &[(&str, f32)]) -> ModuleId {
    let module = c.add_module(id).unwrap();
    for &(name, value) in params {
        c.set_param_named(module, name, value).unwrap();
    }
    module
}

/// The frames where a gate is high, as spans from the first frame to the one
/// after the last.
fn spans(gate: &[f32]) -> Vec<(usize, usize)> {
    let mut falls = rises(&gate.iter().map(|&x| 1.0 - x).collect::<Vec<_>>());
    falls.retain(|&i| i > 0);
    falls.push(gate.len());
    rises(gate).into_iter().zip(falls).collect()
}

/// Three steps that follow each other in a loop: each step's gate starts a Gate
/// Shaper, whose end moves the Counter that Step Select follows. The feedback
/// takes one sample, so a step lasts its gate and one sample more (#175, #49,
/// #521). The Transport's start is the Counter's first clock, which plays
/// step 1.
#[test]
fn steps_follow_each_other_in_a_loop() {
    const FRAMES: usize = 2_500;
    const LENGTHS: [usize; 3] = [100, 250, 400];
    for block in BLOCKS {
        let out = play(block, &vec![0.0; FRAMES], |c, _| {
            let counter = add(c, "loom.clock.counter", &[("steps", 3.0)]);
            let select = add(c, "loom.gate.step-select", &[("steps", 3.0)]);
            let any = add(c, "loom.logic.logic", &[("mode", 1.0)]);
            let delay = add(c, "loom.route.one-sample-delay", &[]);
            c.connect_named(counter, "phase", select, "phase").unwrap();
            c.connect_named(any, "out", delay, "in").unwrap();
            c.connect_named(delay, "out", counter, "clock").unwrap();
            // The first clock is the start, so step 1 plays first, and its
            // end moves to step 2 (after a reset, the first clock plays the
            // first step).
            let transport = add(c, "loom.clock.transport", &[]);
            let start = add(c, "loom.gate.shaper", &[]);
            c.connect_named(transport, "playing", start, "gate").unwrap();
            c.connect_named(start, "start", any, "in4").unwrap();
            for (step, length) in LENGTHS.into_iter().enumerate() {
                let shaper = add(c, "loom.gate.shaper", &[("length", length as f32 / 48_000.0)]);
                c.connect_named(select, ["gate1", "gate2", "gate3"][step], shaper, "gate")
                    .unwrap();
                c.connect_named(shaper, "end", any, ["in1", "in2", "in3"][step])
                    .unwrap();
            }
            vec![(select, "gate1"), (select, "gate2"), (select, "gate3")]
        });
        let mut expected = [const { Vec::new() }; 3];
        let mut start = 0;
        for step in 0.. {
            if start >= FRAMES {
                break;
            }
            let end = (start + LENGTHS[step % 3] + 1).min(FRAMES);
            expected[step % 3].push((start, end));
            start = end;
        }
        for step in 0..3 {
            assert_eq!(spans(&out[step]), expected[step], "step {step}, block {block}");
        }
    }
}

/// One part of a song: two loops, each played twice, and two rounds of that.
/// A bar trigger while a loop's gate
/// is high stands in for the loop's end. The Transport's Reset trigger,
/// `transport`'s `reset`, sends the part back to its first loop on the
/// reset's frame.
fn part(c: &mut Controller, bar: ModuleId, transport: ModuleId) -> Part {
    let select = add(c, "loom.gate.step-select", &[("steps", 2.0)]);
    let ends = add(c, "loom.logic.logic", &[("mode", 1.0)]);
    for (gate, input) in [("gate1", "in1"), ("gate2", "in2")] {
        let end = add(c, "loom.logic.logic", &[]);
        c.connect_named(bar, "out", end, "in1").unwrap();
        c.connect_named(select, gate, end, "in2").unwrap();
        c.connect_named(end, "out", ends, input).unwrap();
    }
    let delay = add(c, "loom.route.one-sample-delay", &[]);
    // Division 2 and Offset 1: each Divide fires after two triggers, on the second.
    let each = add(c, "loom.clock.divide", &[("division", 2.0), ("offset", 1.0)]);
    let counter = add(c, "loom.clock.counter", &[("steps", 2.0)]);
    let rounds = add(c, "loom.clock.divide", &[("division", 2.0), ("offset", 1.0)]);
    let step = add(c, "loom.logic.logic", &[("mode", 1.0)]);
    c.connect_named(ends, "out", delay, "in").unwrap();
    c.connect_named(delay, "out", each, "clock").unwrap();
    c.connect_named(each, "trigger", step, "in1").unwrap();
    c.connect_named(step, "out", counter, "clock").unwrap();
    c.connect_named(counter, "phase", select, "phase").unwrap();
    c.connect_named(counter, "wrap", rounds, "clock").unwrap();
    // The part starts from its first loop each time (arrangement.md, rule 6).
    // The restart is also the Counter's first clock: the reset comes first on
    // that frame, so the clock plays loop 1. The restart is a gate, so a Gate
    // Shaper's Start makes the clock a trigger, and the Divide's triggers
    // still reach the Counter while the part plays.
    let restart = add(c, "loom.route.one-sample-delay", &[]);
    let start = add(c, "loom.gate.shaper", &[]);
    c.connect_named(restart, "out", start, "gate").unwrap();
    c.connect_named(start, "start", step, "in2").unwrap();
    // The Transport's Reset also resets the part, on its own frame, so the
    // part's select never shows its old loop while the restart is on its way.
    let resets = add(c, "loom.logic.logic", &[("mode", 1.0)]);
    c.connect_named(start, "start", resets, "in1").unwrap();
    c.connect_named(transport, "reset", resets, "in2").unwrap();
    for module in [each, counter, rounds] {
        c.connect_named(resets, "out", module, "reset").unwrap();
    }
    Part {
        select,
        rounds,
        restart,
    }
}

/// The ends of a [`part`] that the song connects.
struct Part {
    select: ModuleId,
    rounds: ModuleId,
    restart: ModuleId,
}

/// The song of [`two_parts_take_turns`]: two [`part`]s, which a Counter and
/// a Step Select take turns between, clocked by each part's rounds. Gives
/// the gates of A1, A2, B1, and B2.
fn song(c: &mut Controller, source: ModuleId) -> Vec<(ModuleId, &'static str)> {
    let song = add(c, "loom.clock.counter", &[("steps", 2.0)]);
    let parts = add(c, "loom.gate.step-select", &[("steps", 2.0)]);
    let done = add(c, "loom.logic.logic", &[("mode", 1.0)]);
    c.connect_named(done, "out", song, "clock").unwrap();
    // The song's first clock is its start: the Transport's Playing,
    // made a trigger by a Gate Shaper's Start, plays part A.
    let transport = add(c, "loom.clock.transport", &[]);
    let start = add(c, "loom.gate.shaper", &[]);
    c.connect_named(transport, "playing", start, "gate").unwrap();
    c.connect_named(start, "start", done, "in3").unwrap();
    // The Transport's Reset sends the song to the top (arrangement.md, the
    // worked example). It resets the song Counter, and while the transport
    // runs it is also the Counter's first clock; while stopped, Run's start
    // is. Its inverse drops every part's gate for one frame, so the part
    // that stays enabled restarts too.
    c.connect_named(transport, "reset", song, "reset").unwrap();
    let running_reset = add(c, "loom.logic.logic", &[]);
    c.connect_named(transport, "reset", running_reset, "in1").unwrap();
    c.connect_named(transport, "playing", running_reset, "in2").unwrap();
    c.connect_named(running_reset, "out", done, "in4").unwrap();
    let dip = add(c, "loom.logic.logic", &[("mode", 1.0), ("invert", 1.0)]);
    c.connect_named(transport, "reset", dip, "in1").unwrap();
    c.connect_named(dip, "out", parts, "enable").unwrap();
    c.connect_named(song, "phase", parts, "phase").unwrap();
    let mut outputs = Vec::new();
    for (gate, input) in [("gate1", "in1"), ("gate2", "in2")] {
        let part = part(c, source, transport);
        c.connect_named(parts, gate, part.select, "enable").unwrap();
        c.connect_named(parts, gate, part.restart, "in").unwrap();
        c.connect_named(part.rounds, "trigger", done, input).unwrap();
        outputs.extend([(part.select, "gate1"), (part.select, "gate2")]);
    }
    outputs
}

/// A change to a Transport parameter: the frame, the parameter, the value.
type Change = (usize, &'static str, f32);

/// The Transport's Reset sends the song to the top (arrangement.md, the
/// worked example): A1 starts one frame after the reset, from its first
/// play, and the song goes on as from the start: A1 A2 A1 A2, B1 B2 B1 B2,
/// two bars each. Four cases: a reset while running on B, a reset while
/// stopped on B and then Run, a reset during A2 (no frame of A2 after it),
/// and a reset during B, after which B comes back with no frame of B2
/// first. Exactly one gate is high on every frame after the reset but the
/// reset's own, the same at every block size.
#[test]
fn a_reset_sends_the_song_to_the_top() {
    const BAR: usize = 500;
    const FRAMES: usize = 24 * BAR;
    let bars: Vec<usize> = (1..24).map(|n| n * BAR).collect();
    let input = triggers(FRAMES, &bars);
    let cases: [(&str, usize, Vec<Change>); 3] = [
        // Bar 10 is B2's first bar, so B comes back after this reset too.
        ("running on B", 10 * BAR + 200, vec![(10 * BAR + 300, "reset", 0.0)]),
        ("running on A2", 3 * BAR + 200, vec![(3 * BAR + 300, "reset", 0.0)]),
        (
            "stopped on B",
            10 * BAR + 200,
            vec![
                (10 * BAR + 100, "run", 0.0),
                (10 * BAR + 300, "reset", 0.0),
                (10 * BAR + 400, "run", 1.0),
            ],
        ),
    ];
    for (name, reset, mut changes) in cases {
        changes.push((reset, "reset", 1.0));
        changes.sort_by_key(|change| change.0);
        // From the reset: A1 to the end of the next bar but one, then two
        // bars for each loop in turn.
        let mut expected = [const { Vec::new() }; 4];
        let mut from = reset + 1;
        let mut to = (reset / BAR + 2) * BAR + 1;
        for loop_ in [0, 1, 0, 1, 2, 3, 2, 3, 0, 1].into_iter().cycle() {
            if from >= FRAMES {
                break;
            }
            expected[loop_].push((from, to.min(FRAMES)));
            (from, to) = (to, to + 2 * BAR);
        }
        let at: Vec<usize> = changes.iter().map(|change| change.0).collect();
        for block in BLOCKS {
            let out = play_with(block, &input, song, &at, |frame, c| {
                let transport = c.transport_module().unwrap();
                for &(_, param, value) in changes.iter().filter(|change| change.0 == frame) {
                    c.set_param_named(transport, param, value).unwrap();
                }
            });
            for (loop_, expected) in expected.iter().enumerate() {
                let after: Vec<_> = spans(&out[loop_])
                    .into_iter()
                    .filter(|&(start, _)| start > reset)
                    .collect();
                assert_eq!(&after, expected, "{name}, loop {loop_}, block {block}");
            }
            for frame in reset..FRAMES {
                let high = out.iter().filter(|gate| output_high(gate[frame])).count();
                let one = usize::from(frame != reset);
                assert_eq!(high, one, "{name}, frame {frame}, block {block}");
            }
        }
    }
}

/// The example of FR-LIB-22: part A plays its two loops, each twice, for two
/// rounds, then part B does the same, and then A again. Each change comes one
/// sample after its bar, for the feedback, and no other gate is ever high.
#[test]
fn two_parts_take_turns() {
    const BAR: usize = 500;
    let bars: Vec<usize> = (1..20).map(|n| n * BAR).collect();
    let input = triggers(20 * BAR, &bars);
    for block in BLOCKS {
        let out = play(block, &input, song);
        // Two bars for each loop, in the order A1 A2 A1 A2, B1 B2 B1 B2, A1 A2.
        let at = |bar: usize| match bar {
            0 => 0,
            20 => 20 * BAR,
            _ => bar * BAR + 1,
        };
        let turns =
            |from: &[usize]| -> Vec<(usize, usize)> { from.iter().map(|&bar| (at(bar), at(bar + 2))).collect() };
        let expected = [
            turns(&[0, 4, 16]),
            turns(&[2, 6, 18]),
            turns(&[8, 12]),
            turns(&[10, 14]),
        ];
        for (loop_, expected) in expected.iter().enumerate() {
            assert_eq!(&spans(&out[loop_]), expected, "loop {loop_}, block {block}");
        }
        for (frame, _) in input.iter().enumerate() {
            let high = out.iter().filter(|gate| output_high(gate[frame])).count();
            assert_eq!(high, 1, "frame {frame}, block {block}");
        }
    }
}

/// Run after Stop moves the song on to its next part (arrangement.md, the
/// worked example): the Transport's Playing rises again, and its start is the
/// song Counter's next clock. Part A is playing its second loop when the
/// transport stops; on Run, part B starts from its first loop, and one gate
/// stays high on every frame.
#[test]
fn a_stop_and_a_start_move_the_song_to_its_next_part() {
    const BAR: usize = 500;
    let bars: Vec<usize> = (1..8).map(|n| n * BAR).collect();
    let input = triggers(8 * BAR, &bars);
    let (stop, run) = (3 * BAR + 200, 3 * BAR + 300);
    let mut first_b1 = None;
    for block in BLOCKS {
        let out = play_with(block, &input, song, &[stop, run], |frame, c| {
            let transport = c.transport_module().unwrap();
            let running = if frame == stop { 0.0 } else { 1.0 };
            c.set_param_named(transport, "run", running).unwrap();
        });
        assert!(output_high(out[1][stop - 1]), "A2 plays before the stop, block {block}");
        let b1 = rises(&out[2]);
        assert!(
            b1.first().is_some_and(|&f| f >= run && f <= run + 4),
            "B1 starts on Run: {b1:?}, block {block}"
        );
        assert_eq!(*first_b1.get_or_insert(b1[0]), b1[0], "the same frame at block {block}");
        for frame in b1[0]..input.len() {
            assert!(
                !output_high(out[0][frame]) && !output_high(out[1][frame]),
                "part A is off, frame {frame}"
            );
            let high = out.iter().filter(|gate| output_high(gate[frame])).count();
            assert_eq!(high, 1, "frame {frame}, block {block}");
        }
    }
}
