//! Choice and toggle parameters follow modulation, one value per frame.
//!
//! Every parameter can be a modulation target. A module that only reads the
//! value `set_param` gave it ignores an assignment, and the knob lies.

use loom_core::{Controller, EngineConfig, EngineParts, ModuleId, OutputSafety, create_engine};
use loom_modules::register_all;
use loom_modules::test_modules;
use std::sync::Arc;

/// An engine with the built-in and test modules, and the safety stage off so
/// values are exact.
fn engine() -> EngineParts {
    let mut registry = loom_core::Registry::new();
    register_all(&mut registry).expect("built-ins");
    test_modules::register(&mut registry).expect("test modules");
    let config = EngineConfig {
        output_safety: OutputSafety::Off,
        ..EngineConfig::with_sample_rate(48_000.0)
    };
    let mut parts = create_engine(Arc::new(registry), config);
    // Play past the fade-in, which runs even with the stage off.
    let mut silence = [0.0; 1024];
    parts.engine.process(&mut silence.clone(), &mut silence);
    parts
}

/// Renders `frames` frames and returns the left channel.
fn render(parts: &mut EngineParts, frames: usize) -> Vec<f32> {
    let mut left = vec![0.0; frames];
    let mut right = vec![0.0; frames];
    parts.engine.process(&mut left, &mut right);
    left
}

/// Sends `port` of `module` to the left output.
fn listen(controller: &mut Controller, module: ModuleId, port: &str) {
    let audio = controller.add_module("loom.io.audio-out").unwrap();
    controller.connect_named(module, port, audio, "in").unwrap();
}

/// Adds a module with one parameter set.
fn module(controller: &mut Controller, kind: &str, param: &str, value: f32) -> ModuleId {
    let id = controller.add_module(kind).unwrap();
    controller.set_param_named(id, param, value).unwrap();
    id
}

/// Adds a constant source (`test.linear`) of the given level.
fn source(controller: &mut Controller, level: f32) -> ModuleId {
    module(controller, "test.linear", "level", level)
}

/// A full-depth source of 1 on a choice moves it from its base to its top.
#[test]
fn wrap_follows_a_modulated_mode() {
    let mut parts = engine();
    let input = source(&mut parts.controller, 1.0);
    let amount = source(&mut parts.controller, 1.0);
    let wrap = parts.controller.add_module("loom.phase.wrap").unwrap();
    parts.controller.connect_named(input, "out", wrap, "in").unwrap();
    parts
        .controller
        .add_assignment_named(amount, "out", wrap, "mode", 1.0)
        .unwrap();
    listen(&mut parts.controller, wrap, "out");
    parts.controller.commit().unwrap();
    // Wrap sends 1.0 to 0; Fold keeps it at 1.
    assert_eq!(render(&mut parts, 16)[8], 1.0);
}

/// Crossfade at mix 0.5 gives 0.7071 of A (equal power); modulated to
/// linear it gives 0.5.
#[test]
fn crossfade_follows_a_modulated_law() {
    let mut parts = engine();
    let a = source(&mut parts.controller, 1.0);
    let amount = source(&mut parts.controller, 1.0);
    let fade = parts.controller.add_module("loom.mix.crossfade").unwrap();
    parts.controller.connect_named(a, "out", fade, "a").unwrap();
    parts
        .controller
        .add_assignment_named(amount, "out", fade, "law", 1.0)
        .unwrap();
    listen(&mut parts.controller, fade, "out");
    parts.controller.commit().unwrap();
    assert!((render(&mut parts, 16)[8] - 0.5).abs() < 1e-6);
}

/// A mute modulated on silences the input, with the usual fade.
#[test]
fn mixer_follows_a_modulated_mute() {
    let mut parts = engine();
    let input = source(&mut parts.controller, 1.0);
    let amount = source(&mut parts.controller, 1.0);
    let mixer = parts.controller.add_module("loom.mix.mixer").unwrap();
    parts.controller.connect_named(input, "out", mixer, "in1").unwrap();
    parts
        .controller
        .add_assignment_named(amount, "out", mixer, "mute1", 1.0)
        .unwrap();
    listen(&mut parts.controller, mixer, "out");
    parts.controller.commit().unwrap();
    let left = render(&mut parts, 960);
    assert!(left[0] > 0.9, "the fade starts near full level: {}", left[0]);
    assert!(left[959] < 0.01, "and ends silent: {}", left[959]);
}

/// Number's Show as follows an assignment: Value on the knob, moved to its
/// top choice, Percent, by a full-depth source of 1. The module reports the
/// choice it played, and the value display it picks for it.
#[test]
fn number_follows_a_modulated_show_as() {
    let mut parts = engine();
    let input = source(&mut parts.controller, 0.25);
    let amount = source(&mut parts.controller, 1.0);
    let number = module(&mut parts.controller, "loom.display.number", "show", 0.0);
    parts.controller.connect_named(input, "out", number, "in").unwrap();
    parts
        .controller
        .add_assignment_named(amount, "out", number, "show", 1.0)
        .unwrap();
    listen(&mut parts.controller, number, "out");
    parts.controller.commit().unwrap();
    render(&mut parts, 64);
    let percent = 4.0;
    assert_eq!(parts.controller.display(number, 2), Some(percent));
    assert_eq!(parts.controller.display(number, 0), Some(0.25));
}

/// The value Number reports follows the choice it plays, not the knob's: a
/// constant of -0.25, Show as moved from Value to Peak dB, reports the peak,
/// 0.25, not the latest sample, -0.25. A depth is a share of the range 0 to
/// 4, so 0.75 is three choices up.
#[test]
fn number_reports_the_peak_for_a_modulated_peak_db() {
    let mut parts = engine();
    let input = module(&mut parts.controller, "loom.math.constant", "value", -0.25);
    let amount = source(&mut parts.controller, 1.0);
    let number = module(&mut parts.controller, "loom.display.number", "show", 0.0);
    parts.controller.connect_named(input, "out", number, "in").unwrap();
    parts
        .controller
        .add_assignment_named(amount, "out", number, "show", 0.75)
        .unwrap();
    listen(&mut parts.controller, number, "out");
    parts.controller.commit().unwrap();
    render(&mut parts, 64);
    let peak_db = 3.0;
    assert_eq!(parts.controller.display(number, 2), Some(peak_db));
    assert_eq!(
        parts.controller.display(number, 0),
        Some(0.25),
        "the peak, not the latest"
    );
}

/// A Compare in Above (its base) with A from one source and B from another,
/// its `mode` moved by an assignment of `depth` from a source of 1. A depth
/// is a share of the whole range, 0 to 5, so a depth of 0.2 is one choice.
/// Returns the engine, the A source, and the module.
fn modulated_compare(a: f32, b: f32, depth: f32) -> (EngineParts, ModuleId) {
    let mut parts = engine();
    let a = source(&mut parts.controller, a);
    let b = source(&mut parts.controller, b);
    let amount = source(&mut parts.controller, 1.0);
    let compare = module(&mut parts.controller, "loom.logic.compare", "width", 0.1);
    parts.controller.connect_named(a, "out", compare, "a").unwrap();
    parts.controller.connect_named(b, "out", compare, "b").unwrap();
    parts
        .controller
        .add_assignment_named(amount, "out", compare, "mode", depth)
        .unwrap();
    listen(&mut parts.controller, compare, "gate");
    parts.controller.commit().unwrap();
    (parts, a)
}

/// Compare at A = 0.2 against B = 0.5 is low in Above; modulated one choice
/// up (0 + 0.2 of 5 = 1), Below, it is high.
#[test]
fn compare_follows_a_modulated_mode() {
    let (mut parts, _) = modulated_compare(0.2, 0.5, 0.2);
    assert_eq!(render(&mut parts, 16)[8], 1.0);
}

/// Modulated two choices up (0.4 of 5 = 2), Equal: A equal to B is high.
#[test]
fn compare_follows_a_modulated_mode_to_equal() {
    let (mut parts, _) = modulated_compare(0.5, 0.5, 0.4);
    assert_eq!(render(&mut parts, 16)[8], 1.0);
}

/// Modulated three choices up (0.6 of 5 = 3), Window: A 0.05 from B, in a
/// window of half-width 0.1, is high. Above would be low.
#[test]
fn compare_follows_a_modulated_mode_to_window() {
    let (mut parts, _) = modulated_compare(0.45, 0.5, 0.6);
    assert_eq!(render(&mut parts, 16)[8], 1.0);
}

/// Modulated to Rises (0.8 of 5 = 4) and Falls (1.0 of 5 = 5): A moves
/// across B once, and the mode's crossing gives one pulse, the other none.
#[test]
fn compare_follows_a_modulated_mode_to_rises_and_falls() {
    for (depth, from, to) in [(0.8, 0.2, 0.8), (1.0, 0.8, 0.2)] {
        let (mut parts, a) = modulated_compare(from, 0.5, depth);
        assert!(
            render(&mut parts, 64).iter().all(|&v| v == 0.0),
            "depth {depth}: no crossing yet"
        );
        parts.controller.set_param_named(a, "level", to).unwrap();
        parts.controller.commit().unwrap();
        let out = render(&mut parts, 64);
        assert_eq!(out.iter().filter(|&&v| v == 1.0).count(), 1, "depth {depth}: one pulse");
        // Back across B: the other direction gives nothing in this mode.
        parts.controller.set_param_named(a, "level", from).unwrap();
        parts.controller.commit().unwrap();
        assert!(
            render(&mut parts, 64).iter().all(|&v| v == 0.0),
            "depth {depth}: no pulse back"
        );
    }
}

/// One high input into And is high. Modulating `invert` on makes it low.
#[test]
fn logic_follows_a_modulated_invert() {
    let mut parts = engine();
    let high = source(&mut parts.controller, 1.0);
    let amount = source(&mut parts.controller, 1.0);
    let logic = parts.controller.add_module("loom.logic.logic").unwrap();
    parts.controller.connect_named(high, "out", logic, "in1").unwrap();
    parts
        .controller
        .add_assignment_named(amount, "out", logic, "invert", 1.0)
        .unwrap();
    listen(&mut parts.controller, logic, "out");
    parts.controller.commit().unwrap();
    assert_eq!(render(&mut parts, 16)[8], 0.0);
}

/// Logic's `op` modulated up to Xor: two high inputs are low (even count).
#[test]
fn logic_follows_a_modulated_op() {
    let mut parts = engine();
    let one = source(&mut parts.controller, 1.0);
    let two = source(&mut parts.controller, 1.0);
    let amount = source(&mut parts.controller, 1.0);
    let logic = parts.controller.add_module("loom.logic.logic").unwrap();
    parts.controller.connect_named(one, "out", logic, "in1").unwrap();
    parts.controller.connect_named(two, "out", logic, "in2").unwrap();
    parts
        .controller
        .add_assignment_named(amount, "out", logic, "mode", 1.0)
        .unwrap();
    listen(&mut parts.controller, logic, "out");
    parts.controller.commit().unwrap();
    assert_eq!(render(&mut parts, 16)[8], 0.0);
}

/// Memory in Data mode takes the level of A on a clock edge. Set/Reset
/// mode (the base) would ignore A. Modulated to Data (mode 2), a high A and
/// a rising clock give a high output.
#[test]
fn memory_follows_a_modulated_mode() {
    let mut parts = engine();
    let data = source(&mut parts.controller, 1.0);
    let clock = source(&mut parts.controller, 1.0);
    let amount = source(&mut parts.controller, 1.0);
    let memory = parts.controller.add_module("loom.logic.memory").unwrap();
    parts.controller.connect_named(data, "out", memory, "a").unwrap();
    parts.controller.connect_named(clock, "out", memory, "b").unwrap();
    parts
        .controller
        .add_assignment_named(amount, "out", memory, "mode", 1.0)
        .unwrap();
    listen(&mut parts.controller, memory, "out");
    parts.controller.commit().unwrap();
    // Both inputs rise on frame 0 (sources are 1.0 from the start). In Set
    // and reset, reset wins and the output stays low. In Data it goes high.
    assert_eq!(render(&mut parts, 16)[8], 1.0);
}

/// Sample and Hold takes the ramp's first value and holds it (about 0) in
/// Sample mode. Modulated to Track, it follows the ramp while the trigger is
/// high, so after 100 frames of a 261 Hz phase it is above 0.3.
#[test]
fn sample_hold_follows_a_modulated_mode() {
    let mut parts = engine();
    let ramp = parts.controller.add_module("loom.phase.generator").unwrap();
    let trigger = source(&mut parts.controller, 1.0);
    let amount = source(&mut parts.controller, 1.0);
    let hold = parts.controller.add_module("loom.mod.sample-hold").unwrap();
    parts.controller.connect_named(ramp, "phase", hold, "in").unwrap();
    parts.controller.connect_named(trigger, "out", hold, "trigger").unwrap();
    parts
        .controller
        .add_assignment_named(amount, "out", hold, "mode", 1.0)
        .unwrap();
    listen(&mut parts.controller, hold, "out");
    parts.controller.commit().unwrap();
    let left = render(&mut parts, 128);
    assert!(left[100] > 0.3, "{}", left[100]);
}

/// A walk stays inside its range while an assignment moves the range. With
/// `low` pulled up by a modulation source, the output stays above the new
/// `low` and below `high`, and still moves (M2 modules, Random).
#[test]
fn a_random_walk_stays_in_a_modulated_range() {
    let mut parts = engine();
    let ramp = parts.controller.add_module("loom.phase.generator").unwrap();
    let clock = parts.controller.add_module("loom.phase.trigger").unwrap();
    parts.controller.connect_named(ramp, "phase", clock, "phase").unwrap();
    let amount = source(&mut parts.controller, 1.0);
    let random = parts.controller.add_module("loom.mod.random").unwrap();
    parts
        .controller
        .connect_named(clock, "trigger", random, "trigger")
        .unwrap();
    let param = |name: &str| loom_modules::rand::RANDOM.param_index(name).unwrap();
    parts.controller.set_param(random, param("mode"), 1.0).unwrap();
    parts.controller.set_param(random, param("walk_size"), 0.5).unwrap();
    parts
        .controller
        .add_assignment_named(amount, "out", random, "low", 0.25)
        .unwrap();
    listen(&mut parts.controller, random, "out");
    parts.controller.commit().unwrap();
    let left = render(&mut parts, 48_000);
    // The assignment moves `low` by a quarter of its -1 to 1 control: to 0.5.
    let settled = &left[4_800..];
    let (min, max) = settled
        .iter()
        .fold((f32::MAX, f32::MIN), |(low, high), &v| (low.min(v), high.max(v)));
    assert!(min >= 0.5 - 1e-3 && max <= 1.0, "{min} to {max}");
    assert!(max - min > 0.25, "the walk still moves: {min} to {max}");
}

/// What `output` of a seeded module plays on a fast clock, with or without an
/// assignment on its seed.
fn seeded_on_a_clock(kind: &str, trigger: &str, output: &str, modulate_seed: bool) -> Vec<f32> {
    let mut parts = engine();
    let ramp = parts.controller.add_module("loom.phase.generator").unwrap();
    let clock = parts.controller.add_module("loom.phase.trigger").unwrap();
    parts.controller.connect_named(ramp, "phase", clock, "phase").unwrap();
    let module = parts.controller.add_module(kind).unwrap();
    parts
        .controller
        .connect_named(clock, "trigger", module, trigger)
        .unwrap();
    if modulate_seed {
        let amount = source(&mut parts.controller, 1.0);
        parts
            .controller
            .add_assignment_named(amount, "out", module, "seed", 0.5)
            .unwrap();
    }
    listen(&mut parts.controller, module, output);
    parts.controller.commit().unwrap();
    render(&mut parts, 48_000)
}

/// A modulated seed picks another sequence, and it is still repeatable, as a
/// knob's seed is (M2 modules, rule 1).
#[test]
fn a_modulated_seed_picks_another_repeatable_sequence() {
    for (kind, trigger, output) in [
        ("loom.mod.random", "trigger", "out"),
        ("loom.gate.chance", "trigger1", "a1"),
    ] {
        let base = seeded_on_a_clock(kind, trigger, output, false);
        let modulated = seeded_on_a_clock(kind, trigger, output, true);
        assert_ne!(base, modulated, "{kind}");
        assert_eq!(modulated, seeded_on_a_clock(kind, trigger, output, true), "{kind}");
    }
}

/// A modulated octave moves in whole octaves, as the knob does
/// (`docs/design/oscillators.md`, rule 4): a fifth of an octave of
/// modulation on top of octave 1 still plays octave 1.
#[test]
fn a_modulated_octave_rounds_to_whole_octaves() {
    let play = |depth: Option<f32>| {
        let mut parts = engine();
        let saw = module(&mut parts.controller, "loom.osc.saw", "octave", 1.0);
        if let Some(depth) = depth {
            let amount = source(&mut parts.controller, 1.0);
            parts
                .controller
                .add_assignment_named(amount, "out", saw, "octave", depth)
                .unwrap();
        }
        listen(&mut parts.controller, saw, "out");
        parts.controller.commit().unwrap();
        render(&mut parts, 2_000)
    };
    let steady = play(None);
    // The octave knob spans 20 octaves, so a depth of 0.01 adds 0.2.
    assert_eq!(play(Some(0.01)), steady);
    assert_ne!(play(Some(0.05)), steady, "a whole octave more does change it");
}

/// Voice 2 of an 8-voice bundle through Voice spread, with a gate assigned
/// to Spread's `param` at `depth`. The gate comes from Compare, high while a
/// sine is above 0, so it changes several times in one block. Voice split's
/// `out1`, with `first` 2, goes to the left side, and the gate to the right.
/// Returns one block of each side, and the input of voice 2.
fn spread_under_a_gate(mode: f32, param: &str, depth: f32) -> (Vec<f32>, Vec<f32>, f32) {
    let mut parts = engine();
    let c = &mut parts.controller;
    let voices = module(c, "test.voices", "voices", 8.0);
    let spread = module(c, "loom.voice.spread", "mode", mode);
    c.set_param_named(spread, "amount", 0.1).unwrap();
    let split = module(c, "loom.voice.split", "first", 2.0);
    let sine = c.add_module("loom.osc.sine").unwrap();
    let compare = c.add_module("loom.logic.compare").unwrap();
    let join = c.add_module("loom.mix.join").unwrap();
    c.connect_named(voices, "out", spread, "in").unwrap();
    c.connect_named(spread, "out", split, "in").unwrap();
    c.connect_named(sine, "out", compare, "a").unwrap();
    c.add_assignment_named(compare, "gate", spread, param, depth).unwrap();
    c.connect_named(split, "out1", join, "left").unwrap();
    c.connect_named(compare, "gate", join, "right").unwrap();
    listen(c, join, "out");
    c.commit().unwrap();
    let (mut left, mut right) = (vec![0.0; 512], vec![0.0; 512]);
    for _ in 0..2 {
        parts.engine.process(&mut left, &mut right);
    }
    // `test.voices` gives 0.01, plus 0.01 for each voice after the first.
    (left, right, 0.01 + 0.01)
}

/// How many times `gate` changes from one frame to the next.
fn edges(gate: &[f32]) -> usize {
    gate.windows(2).filter(|pair| pair[0] != pair[1]).count()
}

/// Voice spread follows a modulated mode and seed on the sample. A gate on
/// `mode` at a depth of half its 0 to 2 span moves Even to Series while it is
/// high, so voice 2 of 8 is offset by its Series share then and by its Even
/// share otherwise. A gate on `seed` in Random gives voice 2 another offset
/// while it is high, inside the same block.
#[test]
fn voice_spread_follows_a_modulated_mode_and_seed() {
    let (out, gate, input) = spread_under_a_gate(0.0, "mode", 0.5);
    assert!(edges(&gate) >= 4, "the gate changes inside the block: {}", edges(&gate));
    let even = 0.1 * loom_dsp::blend::spread_offset(1, 8);
    let series = 0.1 * (1.0 / 7.0);
    for frame in 0..512 {
        let expected = if gate[frame] > 0.5 { series } else { even };
        let offset = out[frame] - input;
        assert!(
            (offset - expected).abs() < 1e-6,
            "frame {frame}, gate {}: offset {offset}, expected {expected}",
            gate[frame]
        );
    }

    // The seed spans 1 to 65535, so this depth adds 1 to it.
    let (out, gate, input) = spread_under_a_gate(2.0, "seed", 1.0 / 65_534.0);
    let offset_where = |high: bool| {
        (0..512)
            .find(|&frame| (gate[frame] > 0.5) == high)
            .map(|frame| out[frame] - input)
            .expect("the gate is both high and low in the block")
    };
    let (low, high) = (offset_where(false), offset_where(true));
    assert_ne!(low, high, "a modulated seed changes the offset");
    for frame in 0..512 {
        let expected = if gate[frame] > 0.5 { high } else { low };
        assert_eq!(out[frame] - input, expected, "frame {frame}");
    }
}

/// An Envelope with its gate held high from a source of 1, short stages, a
/// sustain of 0.2, and `param` moved by an assignment of `depth` from a
/// source of 1.
fn modulated_envelope(param: &str, depth: f32, mode: f32) -> EngineParts {
    let mut parts = engine();
    let gate = source(&mut parts.controller, 1.0);
    let amount = source(&mut parts.controller, 1.0);
    let envelope = parts.controller.add_module("loom.mod.envelope").unwrap();
    for (name, value) in [("attack", 0.001), ("decay", 0.001), ("sustain", 0.2), ("mode", mode)] {
        parts.controller.set_param_named(envelope, name, value).unwrap();
    }
    parts.controller.connect_named(gate, "out", envelope, "gate").unwrap();
    parts
        .controller
        .add_assignment_named(amount, "out", envelope, param, depth)
        .unwrap();
    listen(&mut parts.controller, envelope, "out");
    parts.controller.commit().unwrap();
    parts
}

/// From ADSR, which settles at its sustain of 0.2: a depth of 1 of the range
/// 0 to 2 reaches AR, which holds 1, and a depth of 0.5 reaches AD, which
/// has fallen to 0.
#[test]
fn envelope_follows_a_modulated_mode() {
    let mut adsr = modulated_envelope("mode", 0.0, 0.0);
    assert!((render(&mut adsr, 960)[959] - 0.2).abs() < 1e-6);
    let mut ar = modulated_envelope("mode", 1.0, 0.0);
    assert_eq!(render(&mut ar, 960)[959], 1.0);
    let mut ad = modulated_envelope("mode", 0.5, 0.0);
    assert_eq!(render(&mut ad, 960)[959], 0.0);
}

/// AD with its gate held: the loop modulated on keeps it cycling, so it
/// reaches 1 again and again.
#[test]
fn envelope_follows_a_modulated_loop() {
    let mut parts = modulated_envelope("loop", 1.0, 1.0);
    let out = render(&mut parts, 960);
    let peaks = out.windows(2).filter(|w| w[0] < 1.0 && w[1] == 1.0).count();
    assert!(peaks >= 5, "{peaks} peaks");
}

/// Clock's `ratio2` from its base "Same", index 15 of the range 0 to 30,
/// moved by an assignment of depth 2/30 from a source of 1: 15 + 2 = 17,
/// "3 times". So Gate 2 rises three times in each quarter note, 8000 frames
/// apart at the default 120 BPM and 48 kHz, on the grid that
/// `ratios_meet_on_bar_one` checks with the knob.
#[test]
fn clock_follows_a_modulated_ratio2() {
    let mut parts = engine();
    let amount = source(&mut parts.controller, 1.0);
    let clock = parts.controller.add_module("loom.clock.clock").unwrap();
    parts
        .controller
        .add_assignment_named(amount, "out", clock, "ratio2", 2.0 / 30.0)
        .unwrap();
    listen(&mut parts.controller, clock, "gate2");
    parts.controller.commit().unwrap();
    let gate2 = render(&mut parts, 3 * 24_000);
    let rises: Vec<usize> = (1..gate2.len())
        .filter(|&i| gate2[i] > 0.5 && gate2[i - 1] <= 0.5)
        .collect();
    assert!(rises.len() >= 8, "{rises:?}");
    for pair in rises.windows(2) {
        assert!(
            pair[1] - pair[0] == 8_000 || pair[1] - pair[0] == 7_999 || pair[1] - pair[0] == 8_001,
            "{rises:?}"
        );
    }
}

/// Drive on a sine at drive 1, with `set` parameters set and, when given,
/// one parameter moved by an assignment of a depth from a source of 1.
/// Returns 0.3 s of its output.
fn drive_on_a_sine(set: &[(&str, f32)], modulated: Option<(&str, f32)>) -> Vec<f32> {
    let mut parts = engine();
    let sine = parts.controller.add_module("loom.osc.sine").unwrap();
    let drive = module(&mut parts.controller, "loom.distort.drive", "drive", 1.0);
    for &(name, value) in set {
        parts.controller.set_param_named(drive, name, value).unwrap();
    }
    parts.controller.connect_named(sine, "out", drive, "in").unwrap();
    if let Some((name, depth)) = modulated {
        let amount = source(&mut parts.controller, 1.0);
        parts
            .controller
            .add_assignment_named(amount, "out", drive, name, depth)
            .unwrap();
    }
    listen(&mut parts.controller, drive, "out");
    parts.controller.commit().unwrap();
    render(&mut parts, 14_400)
}

/// The largest difference between two renders after the first 200 ms: past
/// the 10 ms fade of a change of mode, Match's glide, and the DC blocker's
/// settling after each, about 32 ms.
fn after_the_fade(a: &[f32], b: &[f32]) -> f32 {
    a.iter()
        .zip(b)
        .skip(9_600)
        .map(|(a, b)| (a - b).abs())
        .fold(0.0, f32::max)
}

/// Drive's Mode, from Overdrive (3) moved two choices up (0.4 of 5 = 2),
/// plays Fuzz: after the mode fade it gives what Fuzz set on the knob
/// gives, and not what Overdrive gives (shapers.md, rule 41).
#[test]
fn drive_follows_a_modulated_mode() {
    let moved = drive_on_a_sine(&[("mode", 3.0)], Some(("mode", 0.4)));
    let fuzz = drive_on_a_sine(&[("mode", 5.0)], None);
    let overdrive = drive_on_a_sine(&[("mode", 3.0)], None);
    assert!(
        after_the_fade(&moved, &fuzz) < 1e-5,
        "{}",
        after_the_fade(&moved, &fuzz)
    );
    assert!(after_the_fade(&moved, &overdrive) > 0.01);
}

/// Drive's Match, On moved down by a full depth, plays Off: in Fuzz at
/// drive 1 that leaves out the row's gain, so the output is louder.
#[test]
fn drive_follows_a_modulated_match() {
    let moved = drive_on_a_sine(&[("mode", 5.0), ("match", 1.0)], Some(("match", -1.0)));
    let off = drive_on_a_sine(&[("mode", 5.0), ("match", 0.0)], None);
    let on = drive_on_a_sine(&[("mode", 5.0), ("match", 1.0)], None);
    assert!(after_the_fade(&moved, &off) < 1e-5, "{}", after_the_fade(&moved, &off));
    assert!(after_the_fade(&moved, &on) > 0.01);
}
