use super::*;
use kudelma_core::ModuleConfig;
use kudelma_core::testing::run;

/// What the module sent over a render.
struct Outputs {
    trigger: Vec<f32>,
    gate: Vec<f32>,
    grown: Vec<f32>,
}

/// The frames where `samples` is high.
fn high(samples: &[f32]) -> Vec<usize> {
    (0..samples.len()).filter(|&i| samples[i] > 0.5).collect()
}

/// A module with these parameters, as the `Controller` starts one.
fn module(params: &[(usize, f32)]) -> Box<dyn Module> {
    let ModuleRole::Dsp(create) = AUTOMATON.role else {
        unreachable!()
    };
    let mut m = create(&ModuleConfig {
        sample_rate: 48_000.0,
        max_block: 4_096,
    });
    for &(index, value) in params {
        m.set_param(index, value);
    }
    m.reset();
    m
}

/// A module in Clock mode with `steps` steps and `rule`.
fn clocked(steps: f32, rule: f32) -> Box<dyn Module> {
    module(&[
        (Automaton::SOURCE, 1.0),
        (Automaton::STEPS, steps),
        (Automaton::RULE, rule),
    ])
}

/// `module` over the inputs, in one block, with or without a cable in
/// `phase`; `clock` and `reset` have cables. With no cable the transport is
/// stopped, which only Clock mode ignores.
fn process(m: &mut dyn Module, cabled: bool, phase: &[f32], clock: &[f32], reset: &[f32]) -> Outputs {
    let (mut trigger, mut gate, mut grown) = (vec![0.0; phase.len()], vec![0.0; phase.len()], vec![0.0; phase.len()]);
    run(
        m,
        48_000.0,
        &[phase, clock, reset],
        &[cabled, true, true],
        &mut [&mut trigger, &mut gate, &mut grown],
        &[],
    );
    Outputs { trigger, gate, grown }
}

/// `module` over the inputs, in one block, with no cable in `phase` and the
/// transport running: `phase` stands for the bar phase the engine fills in.
fn process_running(m: &mut dyn Module, phase: &[f32]) -> Outputs {
    let silent = vec![0.0; phase.len()];
    let (mut trigger, mut gate, mut grown) = (vec![0.0; phase.len()], vec![0.0; phase.len()], vec![0.0; phase.len()]);
    let transport = kudelma_core::TransportInfo::new(48_000.0, kudelma_core::TransportSettings::default(), 0.0);
    let ctx = ProcessContext::new(48_000.0, phase.len(), &[]).with_transport(transport);
    kudelma_core::testing::run_with_context(
        m,
        &ctx,
        &[phase, &silent, &silent],
        &[false, true, true],
        &mut [&mut trigger, &mut gate, &mut grown],
    );
    Outputs { trigger, gate, grown }
}

/// A clock with `count` rising edges, one every 10 frames from frame 0.
fn clocks(count: usize) -> Vec<f32> {
    (0..count * 10).map(|i| if i % 10 < 5 { 1.0 } else { 0.0 }).collect()
}

/// A rising phase over `frames` frames that goes round `cycles` times.
fn ramp(frames: usize, cycles: f32) -> Vec<f32> {
    (0..frames)
        .map(|i| (i as f32 / frames as f32 * cycles).fract())
        .collect()
}

/// The rows played by `clocks` clocks of `steps` steps each, as text: `x` for
/// a step whose clock fired the trigger.
fn rows_played(m: &mut dyn Module, steps: usize, rows: usize) -> Vec<String> {
    let clock = clocks(steps * rows);
    let out = process(m, false, &vec![0.0; clock.len()], &clock, &vec![0.0; clock.len()]);
    played(&out, steps)
}

/// The rows in `out`, read at each clock of [`clocks`], `steps` to a row.
fn played(out: &Outputs, steps: usize) -> Vec<String> {
    let marks: Vec<char> = (0..out.trigger.len() / 10)
        .map(|k| if out.trigger[k * 10] > 0.5 { 'x' } else { '.' })
        .collect();
    marks.chunks(steps).map(|row| row.iter().collect()).collect()
}

/// Rule 90 on 16 steps plays the rows of the theory, the first one being
/// the start row (`docs/learn/cellular-automata.md`).
#[test]
fn clocked_rows_follow_the_rule() {
    let mut m = clocked(16.0, 90.0);
    assert_eq!(
        rows_played(m.as_mut(), 16, 4),
        [
            "x...............",
            ".x.............x",
            "..x...........x.",
            ".x.x.........x.x"
        ]
    );
}

/// The clock that goes from the last step to the first grows a row, and the
/// first clock after the start does not.
#[test]
fn a_clock_round_the_row_grows_it() {
    let mut m = clocked(4.0, 30.0);
    let clock = clocks(12);
    let out = process(
        m.as_mut(),
        false,
        &vec![0.0; clock.len()],
        &clock,
        &vec![0.0; clock.len()],
    );
    assert_eq!(high(&out.grown), [40, 80]);
    assert_eq!(played(&out, 4), ["x...", "xx.x", "...x"]);
}

/// With a phase cable, the wrap grows the row, and step 1 of the new row
/// plays on the frame of the wrap.
#[test]
fn a_wrap_grows_first_and_then_plays() {
    let mut m = module(&[(Automaton::STEPS, 4.0), (Automaton::RULE, 30.0)]);
    let phase = ramp(400, 2.0);
    let out = process(m.as_mut(), true, &phase, &vec![0.0; 400], &vec![0.0; 400]);
    assert_eq!(high(&out.grown), [200]);
    // Row one is x..., row two xx.x: step 1 of row two fires on the wrap.
    assert_eq!(high(&out.trigger), [0, 200, 250, 350]);
}

/// A phase running backward grows a row on each wrap too.
#[test]
fn a_falling_phase_grows_on_each_wrap() {
    let mut m = module(&[(Automaton::STEPS, 4.0), (Automaton::RULE, 30.0)]);
    let phase: Vec<f32> = ramp(400, 2.0).iter().map(|p| (1.0 - p).fract()).collect();
    let out = process(m.as_mut(), true, &phase, &vec![0.0; 400], &vec![0.0; 400]);
    assert_eq!(high(&out.grown).len(), 2);
}

/// With nothing patched, one row plays per bar: the first bar plays the
/// start row, and the next bar's first frame grows the next.
#[test]
fn one_row_per_bar_with_nothing_patched() {
    let mut m = module(&[(Automaton::STEPS, 4.0), (Automaton::RULE, 30.0)]);
    let bar = ramp(400, 2.0);
    let out = process_running(m.as_mut(), &bar);
    assert_eq!(high(&out.grown), [200]);
    assert_eq!(high(&out.trigger), [0, 200, 250, 350]);
}

/// A rule that empties the row starts again from the start row: rule 0
/// plays the start row at each of three growths.
#[test]
fn a_row_that_dies_out_starts_again() {
    let mut m = clocked(4.0, 0.0);
    let clock = clocks(16);
    let out = process(
        m.as_mut(),
        false,
        &vec![0.0; clock.len()],
        &clock,
        &vec![0.0; clock.len()],
    );
    assert_eq!(high(&out.grown).len(), 3);
    assert_eq!(played(&out, 4), ["x...", "x...", "x...", "x..."]);
}

/// A change of rule waits for the next row: the row playing keeps going.
#[test]
fn a_change_of_rule_waits_for_the_next_row() {
    let mut m = clocked(4.0, 30.0);
    let clock = clocks(2);
    process(
        m.as_mut(),
        false,
        &vec![0.0; clock.len()],
        &clock,
        &vec![0.0; clock.len()],
    );
    m.set_param(Automaton::RULE, 90.0);
    let clock = clocks(6);
    let out = process(
        m.as_mut(),
        false,
        &vec![0.0; clock.len()],
        &clock,
        &vec![0.0; clock.len()],
    );
    // Steps 3 and 4 of the start row, then rule 90's next row, .x.x.
    assert_eq!(played(&out, 6), ["...x.x"]);
}

/// A longer row adds dead steps at the end before the rule runs, and the
/// steps past the row playing are dead until then.
#[test]
fn more_steps_add_dead_steps_first() {
    let mut m = clocked(4.0, 30.0);
    let clock = clocks(4);
    process(
        m.as_mut(),
        false,
        &vec![0.0; clock.len()],
        &clock,
        &vec![0.0; clock.len()],
    );
    m.set_param(Automaton::STEPS, 8.0);
    let clock = clocks(12);
    let out = process(
        m.as_mut(),
        false,
        &vec![0.0; clock.len()],
        &clock,
        &vec![0.0; clock.len()],
    );
    // Steps 5 to 8 are past the row playing, so dead, until the wrap grows
    // x... into xx.....x.
    assert_eq!(played(&out, 12), ["....xx.....x"]);
}

/// A shorter row is cut from the end before the rule runs: xx.....x cut to
/// four steps is xx.., which rule 30 grows into x.xx.
#[test]
fn fewer_steps_cut_from_the_end_first() {
    let mut m = clocked(8.0, 30.0);
    let clock = clocks(16);
    process(
        m.as_mut(),
        false,
        &vec![0.0; clock.len()],
        &clock,
        &vec![0.0; clock.len()],
    );
    m.set_param(Automaton::STEPS, 4.0);
    let clock = clocks(4);
    let out = process(
        m.as_mut(),
        false,
        &vec![0.0; clock.len()],
        &clock,
        &vec![0.0; clock.len()],
    );
    assert_eq!(played(&out, 4), ["x.xx"]);
}

/// A reset goes back to the start row and the wait: the next clock plays
/// step 1 of the start row, and grows nothing.
#[test]
fn a_reset_goes_back_to_the_start_row() {
    let mut m = clocked(4.0, 30.0);
    let clock = clocks(6);
    process(
        m.as_mut(),
        false,
        &vec![0.0; clock.len()],
        &clock,
        &vec![0.0; clock.len()],
    );
    let mut reset = vec![0.0; 40];
    reset[3] = 1.0;
    let mut clock = clocks(4);
    clock[..5].fill(0.0);
    let out = process(m.as_mut(), false, &[0.0; 40], &clock, &reset);
    // The clocks at 10, 20, and 30 play steps 1 to 3 of x...
    assert_eq!(high(&out.trigger), [10]);
    assert!(high(&out.grown).is_empty());
}

/// A reset and a clock on one frame play step 1 of the start row.
#[test]
fn a_reset_and_a_clock_together_play_the_start_row() {
    let mut m = clocked(4.0, 30.0);
    let clock = clocks(6);
    process(
        m.as_mut(),
        false,
        &vec![0.0; clock.len()],
        &clock,
        &vec![0.0; clock.len()],
    );
    let clock = clocks(4);
    let mut reset = vec![0.0; 40];
    reset[0] = 1.0;
    let out = process(m.as_mut(), false, &[0.0; 40], &clock, &reset);
    assert_eq!(played(&out, 4), ["x..."]);
    assert!(high(&out.grown).is_empty());
}

/// A reset on the frame of a wrap keeps the start row, which then plays the
/// whole way round.
#[test]
fn a_reset_on_the_wrap_keeps_the_start_row() {
    let mut m = module(&[(Automaton::STEPS, 4.0), (Automaton::RULE, 30.0)]);
    let phase = ramp(400, 2.0);
    let mut reset = vec![0.0; 400];
    reset[200] = 1.0;
    let out = process(m.as_mut(), true, &phase, &vec![0.0; 400], &reset);
    assert!(high(&out.grown).is_empty());
    assert_eq!(high(&out.trigger), [0, 200]);
}

/// A random start row comes from the seed: the same seed plays the same
/// rows, and another seed other rows.
#[test]
fn a_random_start_follows_the_seed() {
    let render = |seed: f32| {
        let mut m = module(&[
            (Automaton::SOURCE, 1.0),
            (Automaton::STEPS, 32.0),
            (Automaton::START, 1.0),
            (Automaton::SEED, seed),
        ]);
        rows_played(m.as_mut(), 32, 3)
    };
    assert_eq!(render(1.0), render(1.0));
    assert_ne!(render(1.0), render(2.0));
    assert!(render(1.0)[0].contains('x'));
}

/// A state copy keeps the row and the step: the copy plays on as the
/// original does.
#[test]
fn a_state_copy_keeps_the_row_and_the_step() {
    let mut original = clocked(4.0, 30.0);
    let clock = clocks(6);
    process(
        original.as_mut(),
        false,
        &vec![0.0; clock.len()],
        &clock,
        &vec![0.0; clock.len()],
    );
    let mut copy = clocked(4.0, 30.0);
    assert!(copy.copy_state_from(original.as_ref()));
    let clock = clocks(10);
    let zeros = vec![0.0; clock.len()];
    let a = process(original.as_mut(), false, &zeros, &clock, &zeros);
    let b = process(copy.as_mut(), false, &zeros, &clock, &zeros);
    assert_eq!(a.trigger, b.trigger);
    assert_eq!(a.grown, b.grown);
}

/// Below 100%, the gate falls after the length, measured by the phase.
#[test]
fn the_length_shortens_the_gate() {
    let mut m = module(&[
        (Automaton::STEPS, 4.0),
        (Automaton::RULE, 30.0),
        (Automaton::LENGTH, 0.5),
    ]);
    let phase = ramp(400, 1.0);
    let out = process(m.as_mut(), true, &phase, &vec![0.0; 400], &vec![0.0; 400]);
    assert_eq!(high(&out.gate), (0..50).collect::<Vec<_>>());
}

/// The row readout shows the steps in groups of four, step 1 first.
#[test]
fn the_readout_shows_the_row() {
    let params: Vec<f32> = AUTOMATON.params.iter().map(|p| p.default).collect();
    let displays = [0b0000_0000_1000_0011 as f32, 0.0];
    let read = kudelma_core::PanelRead {
        data: &[],
        inputs_cabled: 0,
        params: &params,
        displays: &displays,
        tempo: 120.0,
        quarters_per_bar: 4.0,
        link: None,
    };
    assert_eq!(row_text(&read), "1100 0001 0000 0000");
}

/// Each side and each voice draws its own random start row, so copies of
/// one module do not play in unison.
#[test]
fn sides_and_voices_draw_their_own_rows() {
    let render = |side: usize, voice: usize| {
        let mut m = module(&[
            (Automaton::SOURCE, 1.0),
            (Automaton::STEPS, 32.0),
            (Automaton::START, 1.0),
        ]);
        let clock = clocks(32);
        let zeros = vec![0.0; clock.len()];
        let (mut trigger, mut gate, mut grown) = (zeros.clone(), zeros.clone(), zeros.clone());
        let ctx = ProcessContext::new(48_000.0, clock.len(), &[])
            .with_channel(side)
            .with_voice(voice, 2);
        kudelma_core::testing::run_with_context(
            m.as_mut(),
            &ctx,
            &[&zeros, &clock, &zeros],
            &[false, true, true],
            &mut [&mut trigger, &mut gate, &mut grown],
        );
        played(&Outputs { trigger, gate, grown }, 32)
    };
    assert_ne!(render(0, 1), render(1, 1));
    assert_ne!(render(0, 1), render(0, 2));
    assert_eq!(render(1, 2), render(1, 2));
}

/// The rows the module's face would draw now.
fn shown(module: &dyn Module) -> kudelma_core::RowsState {
    let kudelma_core::FaceDraw::Rows(draw) = rows::FACE.draws else {
        unreachable!()
    };
    let mut words = vec![0; draw.words];
    module.readout(&mut words);
    (draw.rows)(&words)
}

/// The face's newest row is the row that plays, and the ones over it are the
/// rows before it, grown by the rule: rule 90 from one cell, on 8 steps
/// (module-faces.md, The rows form).
#[test]
fn the_face_keeps_the_rows_as_they_grow() {
    let mut m = clocked(8.0, 90.0);
    assert_eq!((shown(m.as_ref()).count, shown(m.as_ref()).rows[0]), (1, 1));
    // The first clock enters step 1. Eight more go round once.
    let clocks = |count: usize| -> Vec<f32> { (0..count * 2).map(|i| (i % 2 == 0) as u8 as f32).collect() };
    let mut play = |count: usize| {
        let clock = clocks(count);
        let silent = vec![0.0; clock.len()];
        process(m.as_mut(), false, &silent, &clock, &silent);
        shown(m.as_ref())
    };
    assert_eq!(play(8).count, 1);
    let state = play(9);
    assert_eq!((state.steps, state.count), (8, 3));
    // One cell on a ring grows its two neighbours, and those two grow the
    // cells two away.
    assert_eq!(&state.rows[..3], &[0b0100_0100, 0b1000_0010, 0b0000_0001]);
}
