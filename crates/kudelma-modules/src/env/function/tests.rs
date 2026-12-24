use super::*;
use kudelma_core::ParamKey;
use kudelma_core::param;
use kudelma_core::testing::{run, run_with_transport};
use kudelma_core::{TransportInfo, TransportSettings};

/// 1 kHz, so one frame is 1 ms.
const RATE: f32 = 1_000.0;

/// A generator at 1 kHz with its defaults and then `changes` set by name.
fn make(changes: &[(ParamKey, f32)]) -> FunctionGenerator {
    let mut generator = FunctionGenerator::new(&ModuleConfig {
        sample_rate: RATE,
        max_block: 4_096,
    });
    for (index, param) in FUNCTION_GENERATOR.params.iter().enumerate() {
        generator.set_param(index, param.default);
    }
    for &(key, value) in changes {
        generator.set_param(key.index(), value);
    }
    generator.reset();
    generator
}

/// Plays `trigger` and `input`, and returns `out`, `rising`, and `end`.
fn play(generator: &mut FunctionGenerator, trigger: &[f32], input: &[f32]) -> [Vec<f32>; 3] {
    let mut out = [
        vec![0.0; trigger.len()],
        vec![0.0; trigger.len()],
        vec![0.0; trigger.len()],
    ];
    let [level, rising, end] = &mut out;
    run(
        generator,
        RATE,
        &[trigger, input],
        &[true, true],
        &mut [level, rising, end],
        &[],
    );
    out
}

/// A trigger of one frame at frame 0, `frames` long.
fn pulse(frames: usize) -> Vec<f32> {
    let mut trigger = vec![0.0; frames];
    trigger[0] = 1.0;
    trigger
}

/// A rise of 10 ms from 0 reaches 1 on its tenth frame, straight at curve
/// 0, then falls over 20 ms to the input and fires `end` (rules 1, 3, 6).
#[test]
fn a_trigger_rises_then_falls_to_the_input() {
    let mut generator = make(&[
        (param!(FUNCTION_GENERATOR, "rise"), 0.01),
        (param!(FUNCTION_GENERATOR, "fall"), 0.02),
    ]);
    let [level, rising, end] = play(&mut generator, &pulse(60), &[0.0; 60]);
    assert!((level[4] - 0.5).abs() < 1e-6, "{}", level[4]);
    assert_eq!(level[9], 1.0, "the rise ends on frame 9");
    assert_eq!(rising[9], 1.0);
    assert!((level[19] - 0.5).abs() < 1e-6, "half way down: {}", level[19]);
    assert_eq!(level[29], 0.0);
    assert_eq!(end[29], 1.0, "end fires as the fall arrives");
    assert_eq!(end.iter().sum::<f32>(), 1.0, "once");
    assert_eq!(rising[29], 0.0);
}

/// While the trigger stays high the level holds 1, and the fall starts when
/// it goes low (rule 2).
#[test]
fn a_held_trigger_holds_the_top() {
    let mut generator = make(&[
        (param!(FUNCTION_GENERATOR, "rise"), 0.01),
        (param!(FUNCTION_GENERATOR, "fall"), 0.01),
    ]);
    let mut trigger = vec![1.0; 30];
    trigger.extend(vec![0.0; 30]);
    let [level, ..] = play(&mut generator, &trigger, &[0.0; 60]);
    assert_eq!(level[29], 1.0);
    assert!(level[30] < 1.0, "falls once the trigger is low");
    assert_eq!(level[39], 0.0);
}

/// In Hold the level stays at 1 after the trigger falls, and a new trigger
/// at the top starts nothing new (rules 3, 4).
#[test]
fn hold_stays_at_the_top() {
    let mut generator = make(&[
        (param!(FUNCTION_GENERATOR, "rise"), 0.01),
        (param!(FUNCTION_GENERATOR, "after"), 1.0),
    ]);
    let mut trigger = pulse(100);
    trigger[50] = 1.0;
    let [level, rising, _] = play(&mut generator, &trigger, &[0.0; 100]);
    assert!(level[10..].iter().all(|&l| l == 1.0));
    assert!(rising[10..].iter().all(|&r| r == 1.0));
}

/// A retrigger during a fall rises from the present level, with no jump
/// (rule 4).
#[test]
fn a_retrigger_rises_from_the_present_level() {
    let mut generator = make(&[
        (param!(FUNCTION_GENERATOR, "rise"), 0.01),
        (param!(FUNCTION_GENERATOR, "fall"), 0.02),
    ]);
    let mut trigger = pulse(60);
    trigger[20] = 1.0;
    let [level, ..] = play(&mut generator, &trigger, &[0.0; 60]);
    let largest_step = level.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0f32, f32::max);
    assert!(largest_step <= 0.1 + 1e-6, "no jump: {largest_step}");
    assert!(level[20] > level[19], "rising again at once");
}

/// With Loop on and the input at 0, the level cycles with no trigger, and
/// one cycle lasts the rise plus the fall within two frames (rule 6).
#[test]
fn loop_cycles_with_a_period_of_rise_plus_fall() {
    let mut generator = make(&[
        (param!(FUNCTION_GENERATOR, "rise"), 0.01),
        (param!(FUNCTION_GENERATOR, "fall"), 0.03),
        (param!(FUNCTION_GENERATOR, "loop"), 1.0),
    ]);
    let [_, _, end] = play(&mut generator, &[0.0; 400], &[0.0; 400]);
    let ends: Vec<usize> = end
        .iter()
        .enumerate()
        .filter(|&(_, &e)| e > 0.5)
        .map(|(i, _)| i)
        .collect();
    assert!(ends.len() >= 9, "{ends:?}");
    for pair in ends.windows(2) {
        assert!((pair[1] - pair[0]).abs_diff(40) <= 2, "{ends:?}");
    }
}

/// While nothing runs the output slews to the input: up by 1 per rise time
/// and down by 1 per fall time, in a straight line (rule 7).
#[test]
fn the_input_is_slewed_while_nothing_runs() {
    let mut generator = make(&[
        (param!(FUNCTION_GENERATOR, "rise"), 0.1),
        (param!(FUNCTION_GENERATOR, "fall"), 0.05),
        (param!(FUNCTION_GENERATOR, "curve"), 1.0),
    ]);
    let mut input = vec![1.0; 200];
    input.extend(vec![0.0; 100]);
    let [level, ..] = play(&mut generator, &[0.0; 300], &input);
    assert!((level[49] - 0.5).abs() < 1e-4, "half way up after 50 ms: {}", level[49]);
    assert!((level[99] - 1.0).abs() < 1e-4);
    assert!(
        (level[224] - 0.5).abs() < 1e-4,
        "half way down after 25 ms: {}",
        level[224]
    );
}

/// In Notes, a 1/4 at 120 beats a minute is 500 ms, and at 60 it is 1 s:
/// the rise follows the tempo (rule 9).
#[test]
fn notes_follow_the_tempo() {
    for (bpm, frames) in [(120.0, 500), (60.0, 1_000)] {
        let mut generator = make(&[
            (param!(FUNCTION_GENERATOR, "time_mode"), 1.0),
            (param!(FUNCTION_GENERATOR, "rise_note"), QUARTER),
            (param!(FUNCTION_GENERATOR, "after"), 1.0),
        ]);
        let trigger = pulse(1_200);
        let mut out = [vec![0.0; 1_200], vec![0.0; 1_200], vec![0.0; 1_200]];
        let [level, rising, end] = &mut out;
        let transport = TransportInfo::new(
            RATE,
            TransportSettings {
                tempo: bpm,
                ..TransportSettings::default()
            },
            0.0,
        );
        run_with_transport(
            &mut generator,
            RATE,
            transport,
            &[&trigger, &[0.0; 1_200]],
            &[true, true],
            &mut [level, rising, end],
            &[],
        );
        assert!(level[frames - 2] < 1.0, "{bpm}: still rising");
        assert_eq!(level[frames - 1], 1.0, "{bpm}: at the top");
    }
}

/// A tempo change part way through a rise in Notes changes the rest of it:
/// a 1/4 half done at 120 beats a minute (250 ms) takes another 500 ms at
/// 60, so the top is at 750 ms (rule 9).
#[test]
fn a_tempo_change_mid_rise_changes_the_rest() {
    let mut generator = make(&[
        (param!(FUNCTION_GENERATOR, "time_mode"), 1.0),
        (param!(FUNCTION_GENERATOR, "rise_note"), QUARTER),
        (param!(FUNCTION_GENERATOR, "after"), 1.0),
    ]);
    let trigger = pulse(1_200);
    let mut level = vec![0.0; 1_200];
    let mut rising = vec![0.0; 1_200];
    let mut end = vec![0.0; 1_200];
    for (bpm, range) in [(120.0, 0..250), (60.0, 250..1_200)] {
        let transport = TransportInfo::new(
            RATE,
            TransportSettings {
                tempo: bpm,
                ..TransportSettings::default()
            },
            0.0,
        );
        let silent = vec![0.0; range.len()];
        run_with_transport(
            &mut generator,
            RATE,
            transport,
            &[&trigger[range.clone()], &silent],
            &[true, true],
            &mut [&mut level[range.clone()], &mut rising[range.clone()], &mut end[range]],
            &[],
        );
    }
    assert!(level[748] < 1.0, "still rising: {}", level[748]);
    assert_eq!(level[749], 1.0, "at the top");
}

/// A rise from above 1 moves down to 1 over the rise time, never in a jump
/// (rule 1): with the input at 2, no step is larger than 1 per rise frame.
#[test]
fn a_rise_from_above_one_does_not_jump() {
    let mut generator = make(&[
        (param!(FUNCTION_GENERATOR, "rise"), 0.01),
        (param!(FUNCTION_GENERATOR, "fall"), 0.01),
    ]);
    let mut trigger = vec![0.0; 100];
    trigger[50] = 1.0;
    let [level, _, _] = play(&mut generator, &trigger, &[2.0; 100]);
    assert_eq!(level[49], 2.0, "the input is reached before the trigger");
    let step = level[49..]
        .windows(2)
        .map(|w| (w[1] - w[0]).abs())
        .fold(0.0f32, f32::max);
    assert!(step <= 0.1 + 1e-6, "largest step {step}");
}

/// The preview starts at 0, reaches 1, and in Fall comes back to 0.
#[test]
fn the_preview_draws_the_shape() {
    let mut params: Vec<f32> = FUNCTION_GENERATOR.params.iter().map(|p| p.default).collect();
    assert_eq!(preview(&params, 0.0), 0.0);
    assert!(preview(&params, 0.5) > 0.0);
    assert!(preview(&params, 1.0).abs() < 1e-6);
    params[FunctionGenerator::AFTER] = 1.0;
    assert_eq!(preview(&params, 1.0), 1.0);
    // Outside 0 to 1, or with the wrong number of parameters, it draws 0.
    assert_eq!(preview(&params, 1.5), 0.0);
    assert_eq!(preview(&params[..2], 0.5), 0.0);
}

/// The spoken line names the times, what follows the top, and the stage
/// from the `stage` display.
#[test]
fn the_spoken_line_says_what_it_is_doing() {
    let mut params: Vec<f32> = FUNCTION_GENERATOR.params.iter().map(|p| p.default).collect();
    let read = |params: &[f32], stage: f32| {
        spoken_line(&PanelRead {
            data: &[],
            inputs_cabled: 0,
            displays: &[stage],
            params,
            tempo: 120.0,
            quarters_per_bar: 4.0,
            link: None,
        })
    };
    let line = read(&params, 1.0);
    assert!(line.starts_with("Function generator. Rise "), "{line}");
    assert!(line.ends_with(", falls after the rise. Rising."), "{line}");
    params[FunctionGenerator::TIME_MODE] = 1.0;
    params[FunctionGenerator::AFTER] = 1.0;
    params[FunctionGenerator::LOOP] = 1.0;
    assert_eq!(
        read(&params, 0.0),
        "Function generator. Rise 1/16, fall 1/4, holds at the top, loops. At rest."
    );
    let line = read(&params, f32::NAN);
    assert!(
        line.ends_with(". At rest."),
        "a stage that is not finite reads at rest: {line}"
    );
}

/// A parameter index past the module's own is ignored.
#[test]
fn an_unknown_parameter_changes_nothing() {
    let mut generator = make(&[]);
    generator.set_param(FUNCTION_GENERATOR.params.len(), 1.0);
    let [level, _, _] = play(&mut generator, &pulse(20), &[0.0; 20]);
    let [fresh_level, _, _] = play(&mut make(&[]), &pulse(20), &[0.0; 20]);
    assert_eq!(level, fresh_level);
}
