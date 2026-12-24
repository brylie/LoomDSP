//! Multi-lane sequencer acceptance checks (#307). Spec:
//! `docs/design/p2-modules.md`, Multi-lane sequencer. Every harness test
//! runs at block sizes 1, 77, and 512.

use kudelma_core::{Lane, MAX_DISPLAYS, ParamKey, Pattern, SlotData, Step, data, input, output, param};
use kudelma_modules::seq::LANES;
use kudelma_test::{Harness, Render, Signal};
use std::sync::Arc;

/// Frames in one step of the shared count: a 100 Hz phase at 48 kHz with
/// `division` 16.
const PER: usize = 30;

/// The phase that gives a shared step every [`PER`] frames at `division`
/// 16.
fn phase() -> Signal {
    Signal::phase(48_000.0 / (16.0 * PER as f64))
}

/// A clock rising at each frame in `at`, 5 frames long.
fn clock_at(at: &'static [usize]) -> Signal {
    Signal::from_fn(move |frame| {
        if at.iter().any(|&start| (start..start + 5).contains(&frame)) {
            1.0
        } else {
            0.0
        }
    })
}

/// A clock rising every `every` frames from frame 0, 5 frames long.
fn clock_every(every: usize) -> Signal {
    Signal::from_fn(move |frame| if frame % every < 5 { 1.0 } else { 0.0 })
}

/// A step whose gate is on, with `value`.
fn on(value: f32) -> Step {
    Step {
        on: true,
        value,
        ..Step::DEFAULT
    }
}

/// A rest: a step whose gate is off.
const REST: Step = Step::DEFAULT;

/// The `pattern` slot holding these four lanes.
fn pattern(lanes: [Vec<Step>; 4]) -> SlotData {
    let lanes = lanes.into_iter().map(Lane::Steps).collect();
    SlotData::Pattern(Arc::new(Pattern::new(lanes, Vec::new()).0))
}

/// A lane of 16 steps with only its first gate on.
fn first_only() -> Vec<Step> {
    let mut steps = vec![REST; 16];
    steps[0] = on(1.0);
    steps
}

/// A lane of 16 steps with every gate on, each with the value
/// `step / 16`.
fn every() -> Vec<Step> {
    (0..16).map(|step| on(step as f32 / 16.0)).collect()
}

/// The frames where `signal` rises above 0.5, the first frame included.
fn rises(signal: &[f32]) -> Vec<usize> {
    (0..signal.len())
        .filter(|&i| signal[i] > 0.5 && (i == 0 || signal[i - 1] <= 0.5))
        .collect()
}

/// `frames` as counts of `per` frames, each within one frame of its count:
/// a phase cable lands a step on its frame or the one next to it.
fn counts(frames: &[usize], per: f64) -> Vec<usize> {
    frames
        .iter()
        .map(|&frame| {
            let count = (frame as f64 / per).round();
            assert!((frame as f64 - count * per).abs() <= 1.0, "frame {frame} is off {per}");
            count as usize
        })
        .collect()
}

/// The Multi-lane Sequencer playing `lanes`.
fn lanes(lanes: [Vec<Step>; 4]) -> Harness {
    Harness::new(&LANES).data(data!(LANES, "pattern"), pattern(lanes))
}

/// The shared steps where lanes 1 and 2 both rise.
fn together(render: &Render, per: f64) -> Vec<usize> {
    let a = counts(&rises(render.output(output!(LANES, "gate1"))), per);
    let b = counts(&rises(render.output(output!(LANES, "gate2"))), per);
    a.into_iter().filter(|step| b.contains(step)).collect()
}

/// A 5-step lane and a 16-step lane, each with only its first gate on,
/// play their first steps together at step 0, then again after 80 steps,
/// in Phase mode and in Clock mode.
#[test]
fn five_and_sixteen_steps_line_up_after_eighty() {
    let pair = || {
        lanes([first_only(), first_only(), Vec::new(), Vec::new()])
            .frames(170 * PER)
            .param(param!(LANES, "steps1"), 5.0)
    };
    let render = pair().input(input!(LANES, "phase"), phase()).check_block_sizes();
    assert_eq!(together(&render, PER as f64), [0, 80, 160], "Phase mode");
    let render = pair()
        .param(param!(LANES, "read"), 1.0)
        .input(input!(LANES, "clock"), clock_every(PER))
        .check_block_sizes();
    assert_eq!(together(&render, PER as f64), [0, 80, 160], "Clock mode");
}

/// In Phase mode, lanes of one length at ×1 and ×2 meet on every step of
/// the ×1 lane, and ×⅓ moves once every 3 steps.
#[test]
fn rates_meet_on_the_shared_count_in_phase_mode() {
    let render = lanes([every(), every(), every(), Vec::new()])
        .frames(48 * PER)
        .input(input!(LANES, "phase"), phase())
        .param(param!(LANES, "rate2"), 4.0)
        .param(param!(LANES, "rate3"), 1.0)
        .check_block_sizes();
    let one = counts(&rises(render.output(output!(LANES, "gate1"))), PER as f64);
    let twice = counts(&rises(render.output(output!(LANES, "gate2"))), PER as f64 / 2.0);
    let third = counts(&rises(render.output(output!(LANES, "gate3"))), PER as f64 * 3.0);
    assert_eq!(one, (0..48).collect::<Vec<_>>());
    assert_eq!(twice, (0..96).collect::<Vec<_>>());
    assert_eq!(third, (0..16).collect::<Vec<_>>());
}

/// In Clock mode a ×2 lane moves at each clock and halfway to the next by
/// the last interval; a clock that comes early lands it on `clocks × 2`,
/// skipping the step between; and a ×½ lane moves every second clock.
#[test]
fn rates_split_the_clock_interval() {
    const CLOCKS: &[usize] = &[0, 60, 120, 180, 200, 260];
    let render = lanes([Vec::new(), every(), every(), Vec::new()])
        .frames(330)
        .param(param!(LANES, "read"), 1.0)
        .param(param!(LANES, "rate2"), 4.0)
        .param(param!(LANES, "rate3"), 2.0)
        // A Value lane, so value2 is the cell's value.
        .param(param!(LANES, "type2"), 2.0)
        .input(input!(LANES, "clock"), clock_at(CLOCKS))
        .check_block_sizes();
    // Before the second clock no interval is known, so the first step is
    // high to the second clock, which starts the next with no fall between.
    // After the early clock at 200, the 20-frame interval puts a step at
    // 210, and the gate then waits low for the late clock at 260.
    let gate = render.output(output!(LANES, "gate2"));
    assert_eq!(rises(gate), [0, 90, 120, 150, 180, 200, 210, 260, 290]);
    assert_eq!(gate[59..62], [1.0; 3]);
    assert_eq!(gate[225..260], [0.0; 35]);
    let value = render.output(output!(LANES, "value2"));
    assert_eq!(value[199], 6.0 / 16.0, "clock 3 lands on step 6");
    assert_eq!(value[200], 8.0 / 16.0, "the early clock 4 lands on step 8, not 7");
    assert_eq!(rises(render.output(output!(LANES, "gate3"))), [0, 120, 200]);
    assert_eq!(render.output(output!(LANES, "value3"))[200], 2.0 / 16.0);
}

/// Every lane gives a gate, a value, and an accent: a gate lane's value is
/// the cell's value, a rest leaves the gate low and holds the value, repeat
/// splits the gate, and a step that chance skips holds the value too.
#[test]
fn every_lane_gives_its_gate_value_and_accent() {
    let gate_lane = vec![
        Step {
            accent: true,
            ..on(0.25)
        },
        REST,
        Step { repeat: 2, ..on(0.75) },
        REST,
    ];
    let value_lane = vec![on(0.5), Step { chance: 0.0, ..on(0.9) }];
    let render = lanes([gate_lane, Vec::new(), value_lane, Vec::new()])
        .frames(4 * PER)
        .input(input!(LANES, "phase"), phase())
        .param(param!(LANES, "steps1"), 4.0)
        .param(param!(LANES, "steps3"), 2.0)
        .check_block_sizes();
    let gate = render.output(output!(LANES, "gate1"));
    let value = render.output(output!(LANES, "value1"));
    let accent = render.output(output!(LANES, "accent1"));
    // Step 0: high for half the step, accented, value 0.25.
    assert_eq!((gate[5], accent[5], value[5]), (1.0, 1.0, 0.25));
    assert_eq!((gate[20], accent[20]), (0.0, 0.0));
    // Step 1, a rest: low, the value held.
    assert_eq!((gate[45], value[45]), (0.0, 0.25));
    // Step 2, repeat 2: two gates of a quarter step each, not accented.
    assert_eq!(rises(&gate[60..90]), [0, 15]);
    assert_eq!((gate[62], gate[70], gate[77], accent[62]), (1.0, 0.0, 1.0, 0.0));
    assert_eq!(value[62], 0.75);
    // A Value lane: step 1's chance is 0, so its gate stays low and the
    // value holds 0.5.
    let gate = render.output(output!(LANES, "gate3"));
    let value = render.output(output!(LANES, "value3"));
    assert_eq!((gate[5], value[5]), (1.0, 0.5));
    assert_eq!((gate[35], value[35]), (0.0, 0.5));
}

/// A Pitch lane plays scale degrees over two octaves of the own scale, and
/// a change of key in the middle of a step moves the note at the next step
/// the lane enters, not before.
#[test]
fn a_pitch_lane_follows_the_key_from_its_next_step() {
    let chromatic = SlotData::Pattern(Arc::new(
        Pattern::new(vec![Lane::Steps(vec![on(1.0); 12])], Vec::new()).0,
    ));
    let render = lanes([Vec::new(), vec![on(0.0), on(1.0 / 24.0)], Vec::new(), Vec::new()])
        .frames(3 * PER)
        .input(input!(LANES, "phase"), phase())
        .param(param!(LANES, "steps2"), 2.0)
        .param(param!(LANES, "scale"), 1.0)
        .data(data!(LANES, "scale"), chromatic)
        // Two semitones up, a third of the way into step 0.
        .param_at(10.0 / 48_000.0, param!(LANES, "root"), 2.0)
        .check_block_sizes();
    let pitch = render.output(output!(LANES, "value2"));
    let semitone = 1.0 / 120.0;
    assert_eq!(pitch[0], pitch[25], "the key waits for the next step");
    assert!(
        (pitch[45] - pitch[0] - 3.0 * semitone).abs() < 1e-6,
        "step 1 is one degree above the new root: {} {}",
        pitch[0],
        pitch[45]
    );
}

/// A cable in `phase` drives the lanes by the Phase rule in Clock and
/// Select modes too (ADR-0066).
#[test]
fn a_phase_cable_wins_in_every_mode() {
    let render = |read: f32| {
        lanes([every(), every(), every(), every()])
            .frames(20 * PER)
            .param(param!(LANES, "read"), read)
            .param(param!(LANES, "rate2"), 5.0)
            .input(input!(LANES, "phase"), phase())
            .input(input!(LANES, "clock"), clock_every(7))
            .input(input!(LANES, "select"), Signal::constant(0.7))
            .check_block_sizes()
    };
    let phase_mode = render(0.0);
    assert_eq!(render(1.0).outputs(), phase_mode.outputs(), "Clock mode");
    assert_eq!(render(2.0).outputs(), phase_mode.outputs(), "Select mode");
}

/// The displays of a new module with these parameters after it plays
/// `clock` in blocks of `block` frames, the clock input cabled.
fn displays_after(params: &[(ParamKey, f32)], clock: &[f32], block: usize) -> [f32; MAX_DISPLAYS] {
    use kudelma_core::testing::run;
    let config = kudelma_core::ModuleConfig {
        sample_rate: 48_000.0,
        max_block: 512,
    };
    let mut module = LANES.role.factory().unwrap()(&config);
    for (key, value) in params {
        module.set_param(key.index(), *value);
    }
    let zeros = vec![0.0; clock.len()];
    for start in (0..clock.len()).step_by(block) {
        let end = (start + block).min(clock.len());
        let mut outputs = vec![vec![0.0f32; end - start]; LANES.outputs.len()];
        let mut outputs: Vec<&mut [f32]> = outputs.iter_mut().map(|o| &mut o[..]).collect();
        let zero = &zeros[start..end];
        run(
            module.as_mut(),
            48_000.0,
            &[zero, &clock[start..end], zero, zero],
            &[false, true, false, false],
            &mut outputs,
            &[],
        );
    }
    let mut shown = [0.0; MAX_DISPLAYS];
    module.displays(&mut shown);
    shown
}

/// The displays of a new module with these parameters after one frame.
fn displays(params: &[(ParamKey, f32)]) -> [f32; MAX_DISPLAYS] {
    displays_after(params, &[0.0], 1)
}

/// The index of display `name`.
fn shown(name: &str) -> usize {
    LANES.displays.iter().position(|d| d.name == name).unwrap()
}

/// Each row publishes the step it plays, from 1, and `cycle` the place in
/// the line-up cycle: with rows of 5 and 16 steps in Clock mode, 41 clocks
/// put the count at 40, halfway through the 80-clock cycle, and 81 clocks
/// wrap it to 0, at block sizes 1, 77, and 512.
#[test]
fn the_rows_publish_their_steps_and_the_cycle() {
    let params = [(param!(LANES, "read"), 1.0), (param!(LANES, "steps1"), 5.0)];
    let clocks = |count: usize| -> Vec<f32> {
        (0..count * 10 + 5)
            .map(|frame| {
                if frame % 10 == 0 && frame < count * 10 {
                    1.0
                } else {
                    0.0
                }
            })
            .collect()
    };
    for block in [1, 77, 512] {
        let before = displays(&params);
        assert_eq!(before[shown("step1")], 0.0, "before the first clock");
        let half = displays_after(&params, &clocks(41), block);
        assert_eq!(
            [half[shown("step1")], half[shown("step2")], half[shown("cycle")]],
            [1.0, 9.0, 0.5],
            "count 40, block {block}"
        );
        let wrapped = displays_after(&params, &clocks(81), block);
        assert_eq!(
            [
                wrapped[shown("step1")],
                wrapped[shown("step2")],
                wrapped[shown("cycle")]
            ],
            [1.0, 1.0, 0.0],
            "count 80, block {block}"
        );
    }
}

/// The line-up length: 5 and 16 steps at ×1 give 80 steps, 5 bars at
/// division 16; 7 at ×2 and 12 at ×½ give 336 steps, 21 bars; Clock mode
/// counts clocks; above 999 bars the length reads 0.
#[test]
fn the_line_up_length_is_the_lcm_of_the_lanes() {
    let cycle_length = shown("cycle_length");
    let five = [(param!(LANES, "steps1"), 5.0)];
    assert_eq!(displays(&five)[cycle_length], 5.0);
    let clock = [(param!(LANES, "steps1"), 5.0), (param!(LANES, "read"), 1.0)];
    assert_eq!(displays(&clock)[cycle_length], 80.0);
    let rates = [
        (param!(LANES, "steps1"), 7.0),
        (param!(LANES, "rate1"), 4.0),
        (param!(LANES, "steps2"), 12.0),
        (param!(LANES, "rate2"), 2.0),
    ];
    assert_eq!(displays(&rates)[cycle_length], 21.0);
    let long = [
        (param!(LANES, "steps1"), 64.0),
        (param!(LANES, "steps2"), 63.0),
        (param!(LANES, "steps3"), 61.0),
        (param!(LANES, "steps4"), 59.0),
    ];
    assert_eq!(displays(&long)[cycle_length], 0.0);
    let select = [(param!(LANES, "read"), 2.0)];
    assert_eq!(displays(&select)[cycle_length], 0.0, "Select mode has no line-up");
}

/// The shared steps, as counts of [`PER`] frames, where `gate` rises.
fn played(render: &Render, gate: &str) -> Vec<usize> {
    let index = LANES.outputs.iter().position(|port| port.name == gate).expect(gate);
    counts(&rises(&render.outputs()[index]), PER as f64)
}

/// A step with chance 0 never plays and one with chance 1 always does, and
/// changing one step's chance leaves every other step's choice as it was:
/// each step draws whether or not it needs the draw (p2-modules.md,
/// Multi-lane sequencer, Chance).
#[test]
fn chance_0_never_plays_1_always_does_and_one_change_moves_no_other_step() {
    let lane = |fifth: f32| {
        let mut steps: Vec<Step> = (0..8).map(|_| Step { chance: 0.5, ..on(0.5) }).collect();
        steps[0].chance = 0.0;
        steps[1].chance = 1.0;
        steps[5].chance = fifth;
        steps
    };
    let render = |fifth: f32| {
        lanes([lane(fifth), Vec::new(), Vec::new(), Vec::new()])
            .frames(8 * 16 * PER)
            .input(input!(LANES, "phase"), phase())
            .param(param!(LANES, "steps1"), 8.0)
            .check_block_sizes()
    };
    let before = played(&render(0.5), "gate1");
    assert!(before.iter().all(|step| step % 8 != 0), "chance 0 never plays");
    assert_eq!(
        before.iter().filter(|step| *step % 8 == 1).count(),
        16,
        "chance 1 always plays"
    );
    let after = played(&render(1.0), "gate1");
    assert_eq!(after.iter().filter(|step| *step % 8 == 5).count(), 16);
    let others = |steps: &[usize]| steps.iter().copied().filter(|step| step % 8 != 5).collect::<Vec<_>>();
    assert_eq!(others(&before), others(&after), "the other steps choose as before");
}

/// Repeat 3 splits a step into three gates, and the accent output follows
/// each of them on an accented step only (p2-modules.md, Multi-lane
/// sequencer, Repeat and Accent).
#[test]
fn repeat_3_gives_three_gates_and_the_accent_follows_them() {
    let lane = vec![
        Step {
            repeat: 3,
            accent: true,
            ..on(0.5)
        },
        Step { repeat: 3, ..on(0.5) },
    ];
    let render = lanes([lane, Vec::new(), Vec::new(), Vec::new()])
        .frames(2 * PER)
        .input(input!(LANES, "phase"), phase())
        .param(param!(LANES, "steps1"), 2.0)
        .check_block_sizes();
    let third = PER as f64 / 3.0;
    let gates = counts(&rises(render.output(output!(LANES, "gate1"))), third);
    assert_eq!(gates, [0, 1, 2, 3, 4, 5], "three gates in each step");
    let accents = counts(&rises(render.output(output!(LANES, "accent1"))), third);
    assert_eq!(accents, [0, 1, 2], "on the accented step only");
}

/// An edit to the pattern while a step plays applies at the next step the
/// lane enters, never in the middle of the step: the engine plays the
/// lanes from the transport's bar, 600 frames a step, and the edit lands
/// in the middle of step 2 (p2-modules.md, Multi-lane sequencer).
#[test]
fn an_edit_applies_at_the_next_step() {
    use kudelma_core::{EngineConfig, OutputSafety, TimeSignature, create_engine, data_index};
    use kudelma_modules::io;
    let config = EngineConfig {
        max_block: 512,
        output_safety: OutputSafety::Off,
        ..EngineConfig::with_sample_rate(48_000.0)
    };
    let mut parts = create_engine(kudelma_modules::registry(), config);
    let c = &mut parts.controller;
    // A bar of one quarter at 300 BPM is 9600 frames: 600 a step at
    // division 16.
    c.set_time_signature(TimeSignature::new(1, 4)).unwrap();
    c.set_tempo(300.0).unwrap();
    c.set_running(true).unwrap();
    let player = c.add_module(&LANES).unwrap();
    c.set(player, param!(LANES, "division"), 16.0).unwrap();
    let slot = data_index!(LANES, "pattern");
    c.set_data(player, slot, pattern([every(), Vec::new(), Vec::new(), Vec::new()]))
        .unwrap();
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    c.connect_ports(player, output!(LANES, "value1"), out, input!(io::AUDIO_OUT, "in"))
        .unwrap();
    c.commit().unwrap();
    let mut render = |frames: usize| {
        let mut out = Vec::with_capacity(frames);
        let (mut left, mut right) = ([0.0; 128], [0.0; 128]);
        while out.len() < frames {
            let n = 128.min(frames - out.len());
            parts.engine.process(&mut left[..n], &mut right[..n]);
            out.extend_from_slice(&left[..n]);
        }
        out
    };
    // Frames 0 to 1500: step 2 runs from 1200 to 1800, value 2/16.
    let first = render(1500);
    assert_eq!(first[1450], 2.0 / 16.0);
    let louder = (0..16).map(|_| on(0.9)).collect();
    parts
        .controller
        .set_data(player, slot, pattern([louder, Vec::new(), Vec::new(), Vec::new()]))
        .unwrap();
    // Frames 1500 to 2100: step 2 keeps its value, and step 3 plays the edit.
    let rest = render(600);
    assert!(rest[..250].iter().all(|&v| v == 2.0 / 16.0), "the step keeps its value");
    assert!(rest[350..].iter().all(|&v| v == 0.9), "the next step plays the edit");
}
