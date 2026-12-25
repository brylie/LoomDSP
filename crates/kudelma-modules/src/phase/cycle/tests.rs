use crate::phase::test_support::{Player, RATE, backward, fires, outputs, ramp, sources, wraps};
use crate::phase::{FROM_CLOCK, MIRROR, SCALE, SHIFT, SPLIT, WARP, WRAP};
use kudelma_core::{
    ModuleDescriptor, TimeSignature, TransportInfo, TransportSettings, input_index, output_index, param_index,
};

/// Every module here has its phase, or what it reads in place of one, first.
const IN: usize = 0;
const _: () = {
    assert!(input_index!(SCALE, "phase") == IN && input_index!(SHIFT, "phase") == IN);
    assert!(input_index!(WARP, "phase") == IN && input_index!(MIRROR, "phase") == IN);
    assert!(input_index!(SPLIT, "phase") == IN && input_index!(WRAP, "in") == IN);
};

/// The trigger output of a module here: the last one, always.
fn triggers(outputs: &[Vec<f32>]) -> Vec<usize> {
    fires(outputs.last().unwrap())
}

const MULTIPLY: usize = param_index!(SCALE, "multiply");
const DIVIDE: usize = param_index!(SCALE, "divide");
const OFFSET: usize = param_index!(SHIFT, "offset");
const SHAPE: usize = param_index!(WARP, "shape");
const AMOUNT: usize = param_index!(WARP, "amount");
const TURN: usize = param_index!(MIRROR, "turn");
const PARTS: usize = param_index!(SPLIT, "parts");

/// A module at some settings.
type Setting = (&'static ModuleDescriptor, Vec<(usize, f32)>);

/// Every module whose trigger fires on its first output's wraps, at a few
/// settings each.
fn settings() -> Vec<Setting> {
    let mut all: Vec<Setting> = Vec::new();
    for (multiply, divide) in [(1.0, 1.0), (4.0, 1.0), (1.0, 3.0), (3.0, 2.0), (16.0, 5.0)] {
        all.push((&SCALE, vec![(MULTIPLY, multiply), (DIVIDE, divide)]));
    }
    for shape in [0.0, 1.0, 2.0] {
        for amount in [-1.0, 0.0, 0.6] {
            all.push((&WARP, vec![(SHAPE, shape), (AMOUNT, amount)]));
        }
    }
    for parts in [2.0, 5.0, 8.0] {
        all.push((&SPLIT, vec![(PARTS, parts)]));
    }
    for offset in [0.0, -0.3, 0.5, 1.0] {
        all.push((&SHIFT, vec![(OFFSET, offset)]));
    }
    all
}

/// On one voice, with a cable and nothing moved, the trigger fires where a
/// wrap detector on the output does, on every source and at every block size.
#[test]
fn the_trigger_fires_where_the_output_wraps() {
    for (name, phase) in sources() {
        for (module, params) in settings() {
            let whole = outputs(module, &params, &[(IN, &phase)]);
            assert_eq!(triggers(&whole), wraps(&whole[0]), "{} {params:?}, {name}", module.id);
            for block in [1, 77] {
                let mut player = Player::new(module, &params, block);
                player.play(&[(IN, &phase)]);
                assert_eq!(player.outputs, whole, "{} {params:?}, {name}, block {block}", module.id);
            }
        }
    }
}

/// A new instance after a graph swap in the middle of a cycle neither fires
/// nor misses anything.
#[test]
fn a_swap_goes_on() {
    let phase = ramp(97, 4);
    for (module, params) in settings().into_iter().chain([(&MIRROR, vec![]), (&WRAP, vec![])]) {
        let whole = outputs(module, &params, &[(IN, &phase)]);
        let mut player = Player::new(module, &params, 64);
        player.play(&[(IN, &phase[..150])]);
        player.swap(&params);
        player.play(&[(IN, &phase[150..])]);
        assert_eq!(player.outputs, whole, "{} {params:?}", module.id);
    }
}

/// While the phase stands still, no turned knob fires, wherever it moves the
/// output.
#[test]
fn a_moved_setting_never_fires() {
    let turns: [(&'static ModuleDescriptor, usize, Vec<f32>); 7] = [
        (&SCALE, MULTIPLY, (1..=16).map(|v| v as f32).collect()),
        (&SCALE, DIVIDE, (1..=16).map(|v| v as f32).collect()),
        (&WARP, AMOUNT, vec![1.0, -1.0, 1.0]),
        (&WARP, SHAPE, vec![1.0, 2.0, 0.0]),
        (&SPLIT, PARTS, (2..=8).map(|v| v as f32).collect()),
        (&SHIFT, OFFSET, vec![1.0, -1.0, 0.4]),
        (&MIRROR, TURN, vec![0.0, 1.0, 0.3]),
    ];
    for (module, param, values) in turns {
        for place in [0.03, 0.62, 0.97] {
            let still = [place; 600];
            let mut player = Player::new(module, &[], 512);
            for &value in &values {
                player.play(&[(IN, &still)]);
                player.set(param, value);
            }
            player.play(&[(IN, &still)]);
            assert_eq!(
                triggers(&player.outputs),
                Vec::<usize>::new(),
                "{} at {place}",
                module.id
            );
        }
    }
}

/// While the phase moves, a turned setting adds nothing: the ratio's trigger
/// fires once for each start of its own cycle, and a sweeping Offset input
/// fires nothing by itself.
#[test]
fn a_sweeping_offset_fires_nothing_by_itself() {
    let sweep: Vec<f32> = (0..2_000).map(|i| i as f32 / 300.0).collect();
    let still = [0.4; 2_000];
    let out = outputs(&SHIFT, &[], &[(IN, &still), (input_index!(SHIFT, "offset"), &sweep)]);
    assert_eq!(triggers(&out), Vec::<usize>::new());
}

/// A reset on a wrap of the input still starts a cycle, also where the phase
/// is already a little past 0. A reset in the middle of a cycle does not.
#[test]
fn a_ratio_reset_on_a_wrap_fires() {
    let reset_in = input_index!(SCALE, "reset");
    let phase: Vec<f32> = (0..300).map(|i| ((i as f32 + 0.5) / 100.0).fract()).collect();
    let params = [(DIVIDE, 4.0)];
    for (at, want) in [(200, vec![200]), (150, vec![])] {
        let reset: Vec<f32> = (0..300).map(|i| if i == at { 1.0 } else { 0.0 }).collect();
        let out = outputs(&SCALE, &params, &[(IN, &phase), (reset_in, &reset)]);
        assert_eq!(triggers(&out), want, "reset at {at}");
    }
}

/// Mirror fires once per cycle of its input, forward and backward, wherever
/// it turns.
#[test]
fn a_mirror_fires_once_per_input_cycle() {
    for turn in [0.0, 0.01, 0.5, 0.99, 1.0] {
        for phase in [ramp(1_000, 4), backward(&ramp(1_000, 4))] {
            let out = outputs(&MIRROR, &[(TURN, turn)], &[(IN, &phase)]);
            assert_eq!(triggers(&out), wraps(&phase), "turn {turn}");
        }
    }
}

/// Wrap and Fold fires where its input passes a whole number, up or down, the
/// same in both modes, and never on the first frame.
#[test]
fn wrap_and_fold_fires_on_whole_numbers() {
    let input = [0.0, 0.6, 1.2, 1.9, 2.0, 1.9, 0.3, -0.1, f32::NAN, -0.2, 0.4];
    for mode in [0.0, 1.0] {
        let out = outputs(&WRAP, &[(param_index!(WRAP, "mode"), mode)], &[(IN, &input)]);
        assert_eq!(triggers(&out), [2, 4, 5, 6, 7, 10], "mode {mode}");
    }
}

/// Clock to Phase fires on every clock from the second on, also when the
/// clock doubles its speed, where the phase jumps by just half a cycle.
#[test]
fn a_clock_fires_from_the_second_on() {
    let ticks = [100, 1_100, 2_100, 2_600, 3_100, 9_000, 10_000];
    let clock: Vec<f32> = (0..11_000)
        .map(|i| if ticks.contains(&i) { 1.0 } else { 0.0 })
        .collect();
    let out = outputs(&FROM_CLOCK, &[], &[(IN, &clock)]);
    // It stopped before 9 000, so that clock is a first one again.
    assert_eq!(triggers(&out), [1_100, 2_100, 2_600, 3_100, 10_000]);
}

/// The light flashes once for a trigger, on every module.
#[test]
fn the_light_shows_the_trigger() {
    for module in [&SCALE, &SHIFT, &WARP, &MIRROR, &SPLIT, &WRAP, &FROM_CLOCK] {
        assert_eq!(
            module.displays.last().map(|display| display.name),
            Some("fired"),
            "{}",
            module.id
        );
        assert_eq!(
            module.outputs.last().map(|port| port.name),
            Some("trigger"),
            "{}",
            module.id
        );
    }
    assert_eq!(output_index!(FROM_CLOCK, "trigger"), 2);
}

/// With no cable, the trigger is the bar's: low while the transport is
/// stopped, afresh after a stop or a jump, and high on the frame a bar starts.
#[test]
fn with_no_cable_it_fires_on_the_bar() {
    let settings = |running| TransportSettings {
        running,
        time_signature: TimeSignature::FOUR_FOUR,
        ..TransportSettings::default()
    };
    let modules: [Setting; 4] = [
        (&SCALE, vec![]),
        (&WARP, vec![(AMOUNT, 0.5)]),
        (&SHIFT, vec![]),
        (&MIRROR, vec![(TURN, 0.2)]),
    ];
    for (module, params) in modules {
        let mut player = Player::new(module, &params, 512);
        // Stopped at bar 1: silent. Then bar 1, from its first frame.
        player.play_on(100, &[], Some(TransportInfo::new(RATE, settings(false), 0.0)));
        player.play_on(100, &[], Some(TransportInfo::new(RATE, settings(true), 0.0)));
        // A jump, then across the start of bar 2, 50 frames in: 24 000 frames a beat.
        player.play_on(
            100,
            &[],
            Some(TransportInfo::new(RATE, settings(true), 4.0 - 50.0 / 24_000.0).with_jump(true)),
        );
        // Stopped in the middle, then on from there.
        player.play_on(100, &[], Some(TransportInfo::new(RATE, settings(false), 6.0)));
        player.play_on(100, &[], Some(TransportInfo::new(RATE, settings(true), 6.0)));
        assert_eq!(triggers(&player.outputs), [100, 250], "{}", module.id);
    }
}
