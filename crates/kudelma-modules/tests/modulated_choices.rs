//! Choice and toggle parameters follow modulation, one value per frame.
//!
//! Every parameter can be a modulation target. A module that only reads the
//! value `set_param` gave it ignores an assignment, and the knob lies.

use kudelma_core::{
    Controller, EngineConfig, EngineParts, ModuleId, OutputSafety, create_engine, input, output, param,
};
use kudelma_modules::test_modules;
use kudelma_modules::{display, distort, env, io, level, logic, math, mix, osc, phase, rand, register_all, voice};
use std::sync::Arc;

/// An engine with the built-in and test modules, and the safety stage off so
/// values are exact.
fn engine() -> EngineParts {
    let mut registry = kudelma_core::Registry::new();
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
fn listen(controller: &mut Controller, module: ModuleId, port: kudelma_core::OutputKey) {
    let audio = controller.add_module(&io::AUDIO_OUT).unwrap();
    controller
        .connect_ports(module, port, audio, input!(io::AUDIO_OUT, "in"))
        .unwrap();
}

/// Adds a module with one parameter set.
fn module(
    controller: &mut Controller,
    kind: &'static kudelma_core::ModuleDescriptor,
    param: kudelma_core::ParamKey,
    value: f32,
) -> ModuleId {
    let id = controller.add_module(kind).unwrap();
    controller.set(id, param, value).unwrap();
    id
}

/// Adds a constant source (`test.linear`) of the given level.
fn source(controller: &mut Controller, level: f32) -> ModuleId {
    module(
        controller,
        &test_modules::LINEAR,
        param!(test_modules::LINEAR, "level"),
        level,
    )
}

/// A full-depth source of 1 on a choice moves it from its base to its top.
#[test]
fn wrap_follows_a_modulated_mode() {
    let mut parts = engine();
    let input = source(&mut parts.controller, 1.0);
    let amount = source(&mut parts.controller, 1.0);
    let wrap = parts.controller.add_module(&phase::WRAP).unwrap();
    parts
        .controller
        .connect_ports(
            input,
            output!(test_modules::LINEAR, "out"),
            wrap,
            input!(phase::WRAP, "in"),
        )
        .unwrap();
    parts
        .controller
        .assign(
            amount,
            output!(test_modules::LINEAR, "out"),
            wrap,
            param!(phase::WRAP, "mode"),
            1.0,
        )
        .unwrap();
    listen(&mut parts.controller, wrap, output!(phase::WRAP, "out"));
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
    let fade = parts.controller.add_module(&mix::CROSSFADE).unwrap();
    parts
        .controller
        .connect_ports(
            a,
            output!(test_modules::LINEAR, "out"),
            fade,
            input!(mix::CROSSFADE, "a"),
        )
        .unwrap();
    parts
        .controller
        .assign(
            amount,
            output!(test_modules::LINEAR, "out"),
            fade,
            param!(mix::CROSSFADE, "curve"),
            1.0,
        )
        .unwrap();
    listen(&mut parts.controller, fade, output!(mix::CROSSFADE, "out"));
    parts.controller.commit().unwrap();
    assert!((render(&mut parts, 16)[8] - 0.5).abs() < 1e-6);
}

/// A mute modulated on silences the input, with the usual fade.
#[test]
fn mixer_follows_a_modulated_mute() {
    let mut parts = engine();
    let input = source(&mut parts.controller, 1.0);
    let amount = source(&mut parts.controller, 1.0);
    let mixer = parts.controller.add_module(&mix::MIXER).unwrap();
    parts
        .controller
        .connect_ports(
            input,
            output!(test_modules::LINEAR, "out"),
            mixer,
            input!(mix::MIXER, "in1"),
        )
        .unwrap();
    parts
        .controller
        .assign(
            amount,
            output!(test_modules::LINEAR, "out"),
            mixer,
            param!(mix::MIXER, "mute1"),
            1.0,
        )
        .unwrap();
    listen(&mut parts.controller, mixer, output!(mix::MIXER, "out"));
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
    let number = module(
        &mut parts.controller,
        &display::NUMBER,
        param!(display::NUMBER, "show"),
        0.0,
    );
    parts
        .controller
        .connect_ports(
            input,
            output!(test_modules::LINEAR, "out"),
            number,
            input!(display::NUMBER, "in"),
        )
        .unwrap();
    parts
        .controller
        .assign(
            amount,
            output!(test_modules::LINEAR, "out"),
            number,
            param!(display::NUMBER, "show"),
            1.0,
        )
        .unwrap();
    listen(&mut parts.controller, number, output!(display::NUMBER, "out"));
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
    let input = module(
        &mut parts.controller,
        &math::CONSTANT,
        param!(math::CONSTANT, "value"),
        -0.25,
    );
    let amount = source(&mut parts.controller, 1.0);
    let number = module(
        &mut parts.controller,
        &display::NUMBER,
        param!(display::NUMBER, "show"),
        0.0,
    );
    parts
        .controller
        .connect_ports(
            input,
            output!(math::CONSTANT, "out"),
            number,
            input!(display::NUMBER, "in"),
        )
        .unwrap();
    parts
        .controller
        .assign(
            amount,
            output!(test_modules::LINEAR, "out"),
            number,
            param!(display::NUMBER, "show"),
            0.75,
        )
        .unwrap();
    listen(&mut parts.controller, number, output!(display::NUMBER, "out"));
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
    let compare = module(
        &mut parts.controller,
        &logic::COMPARE,
        param!(logic::COMPARE, "width"),
        0.1,
    );
    parts
        .controller
        .connect_ports(
            a,
            output!(test_modules::LINEAR, "out"),
            compare,
            input!(logic::COMPARE, "a"),
        )
        .unwrap();
    parts
        .controller
        .connect_ports(
            b,
            output!(test_modules::LINEAR, "out"),
            compare,
            input!(logic::COMPARE, "b"),
        )
        .unwrap();
    parts
        .controller
        .assign(
            amount,
            output!(test_modules::LINEAR, "out"),
            compare,
            param!(logic::COMPARE, "mode"),
            depth,
        )
        .unwrap();
    listen(&mut parts.controller, compare, output!(logic::COMPARE, "gate"));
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
        parts
            .controller
            .set(a, param!(test_modules::LINEAR, "level"), to)
            .unwrap();
        parts.controller.commit().unwrap();
        let out = render(&mut parts, 64);
        assert_eq!(out.iter().filter(|&&v| v == 1.0).count(), 1, "depth {depth}: one pulse");
        // Back across B: the other direction gives nothing in this mode.
        parts
            .controller
            .set(a, param!(test_modules::LINEAR, "level"), from)
            .unwrap();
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
    let logic = parts.controller.add_module(&logic::LOGIC).unwrap();
    parts
        .controller
        .connect_ports(
            high,
            output!(test_modules::LINEAR, "out"),
            logic,
            input!(logic::LOGIC, "in1"),
        )
        .unwrap();
    parts
        .controller
        .assign(
            amount,
            output!(test_modules::LINEAR, "out"),
            logic,
            param!(logic::LOGIC, "invert"),
            1.0,
        )
        .unwrap();
    listen(&mut parts.controller, logic, output!(logic::LOGIC, "out"));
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
    let logic = parts.controller.add_module(&logic::LOGIC).unwrap();
    parts
        .controller
        .connect_ports(
            one,
            output!(test_modules::LINEAR, "out"),
            logic,
            input!(logic::LOGIC, "in1"),
        )
        .unwrap();
    parts
        .controller
        .connect_ports(
            two,
            output!(test_modules::LINEAR, "out"),
            logic,
            input!(logic::LOGIC, "in2"),
        )
        .unwrap();
    parts
        .controller
        .assign(
            amount,
            output!(test_modules::LINEAR, "out"),
            logic,
            param!(logic::LOGIC, "mode"),
            1.0,
        )
        .unwrap();
    listen(&mut parts.controller, logic, output!(logic::LOGIC, "out"));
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
    let memory = parts.controller.add_module(&logic::MEMORY).unwrap();
    parts
        .controller
        .connect_ports(
            data,
            output!(test_modules::LINEAR, "out"),
            memory,
            input!(logic::MEMORY, "a"),
        )
        .unwrap();
    parts
        .controller
        .connect_ports(
            clock,
            output!(test_modules::LINEAR, "out"),
            memory,
            input!(logic::MEMORY, "b"),
        )
        .unwrap();
    parts
        .controller
        .assign(
            amount,
            output!(test_modules::LINEAR, "out"),
            memory,
            param!(logic::MEMORY, "mode"),
            1.0,
        )
        .unwrap();
    listen(&mut parts.controller, memory, output!(logic::MEMORY, "out"));
    parts.controller.commit().unwrap();
    // Both inputs rise on frame 0 (sources are 1.0 from the start). In Set
    // and reset, reset wins and the output stays low. In Data it goes high.
    assert_eq!(render(&mut parts, 16)[8], 1.0);
}

/// Chance in Follow, with chance 1 and a full-depth assignment of 1 on Mode,
/// latches: after a one-frame trigger, A stays high (Latch) instead of
/// falling with the input (Follow).
#[test]
fn chance_follows_a_modulated_mode() {
    let mut parts = engine();
    let amount = source(&mut parts.controller, 1.0);
    let chance = module(
        &mut parts.controller,
        &rand::CHANCE,
        param!(rand::CHANCE, "chance"),
        1.0,
    );
    let ramp = parts.controller.add_module(&phase::PHASE).unwrap();
    parts
        .controller
        .connect_ports(
            ramp,
            output!(phase::PHASE, "trigger"),
            chance,
            input!(rand::CHANCE, "trigger"),
        )
        .unwrap();
    parts
        .controller
        .assign(
            amount,
            output!(test_modules::LINEAR, "out"),
            chance,
            param!(rand::CHANCE, "mode"),
            1.0,
        )
        .unwrap();
    listen(&mut parts.controller, chance, output!(rand::CHANCE, "a"));
    parts.controller.commit().unwrap();
    let out = render(&mut parts, 48_000);
    let first = out.iter().position(|&v| v > 0.5).expect("a trigger");
    assert!(
        out[first..first + 100].iter().all(|&v| v == 1.0),
        "A holds after the trigger"
    );
}

/// Sample and Hold takes the ramp's first value and holds it (about 0) in
/// Sample mode. Modulated to Track, it follows the ramp while the trigger is
/// high, so after 100 frames of a 261 Hz phase it is above 0.3.
#[test]
fn sample_hold_follows_a_modulated_mode() {
    let mut parts = engine();
    let ramp = parts.controller.add_module(&phase::PHASE).unwrap();
    let trigger = source(&mut parts.controller, 1.0);
    let amount = source(&mut parts.controller, 1.0);
    let hold = parts.controller.add_module(&rand::SAMPLE_HOLD).unwrap();
    parts
        .controller
        .connect_ports(
            ramp,
            output!(phase::PHASE, "phase"),
            hold,
            input!(rand::SAMPLE_HOLD, "in"),
        )
        .unwrap();
    parts
        .controller
        .connect_ports(
            trigger,
            output!(test_modules::LINEAR, "out"),
            hold,
            input!(rand::SAMPLE_HOLD, "trigger"),
        )
        .unwrap();
    parts
        .controller
        .assign(
            amount,
            output!(test_modules::LINEAR, "out"),
            hold,
            param!(rand::SAMPLE_HOLD, "mode"),
            1.0,
        )
        .unwrap();
    listen(&mut parts.controller, hold, output!(rand::SAMPLE_HOLD, "out"));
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
    let ramp = parts.controller.add_module(&phase::PHASE).unwrap();
    let amount = source(&mut parts.controller, 1.0);
    let random = parts.controller.add_module(&rand::RANDOM).unwrap();
    parts
        .controller
        .connect_ports(
            ramp,
            output!(phase::PHASE, "trigger"),
            random,
            input!(rand::RANDOM, "trigger"),
        )
        .unwrap();
    parts.controller.set(random, param!(rand::RANDOM, "mode"), 1.0).unwrap();
    parts
        .controller
        .set(random, param!(rand::RANDOM, "walk_size"), 0.5)
        .unwrap();
    parts
        .controller
        .assign(
            amount,
            output!(test_modules::LINEAR, "out"),
            random,
            param!(rand::RANDOM, "low"),
            0.25,
        )
        .unwrap();
    listen(&mut parts.controller, random, output!(rand::RANDOM, "out"));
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
fn seeded_on_a_clock(
    trigger: kudelma_core::InputKey,
    seed: kudelma_core::ParamKey,
    output: kudelma_core::OutputKey,
    modulate_seed: bool,
) -> Vec<f32> {
    let kind = trigger.descriptor();
    let mut parts = engine();
    let ramp = parts.controller.add_module(&phase::PHASE).unwrap();
    let module = parts.controller.add_module(kind).unwrap();
    parts
        .controller
        .connect_ports(ramp, output!(phase::PHASE, "trigger"), module, trigger)
        .unwrap();
    if modulate_seed {
        let amount = source(&mut parts.controller, 1.0);
        parts
            .controller
            .assign(amount, output!(test_modules::LINEAR, "out"), module, seed, 0.5)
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
    use kudelma_core::{input, output, param};
    use kudelma_modules::rand::{CHANCE, RANDOM};
    for (trigger, seed, output) in [
        (
            input!(RANDOM, "trigger"),
            param!(RANDOM, "seed"),
            output!(RANDOM, "out"),
        ),
        (input!(CHANCE, "trigger"), param!(CHANCE, "seed"), output!(CHANCE, "a")),
    ] {
        let kind = trigger.descriptor();
        let base = seeded_on_a_clock(trigger, seed, output, false);
        let modulated = seeded_on_a_clock(trigger, seed, output, true);
        assert_ne!(base, modulated, "{kind}");
        assert_eq!(modulated, seeded_on_a_clock(trigger, seed, output, true), "{kind}");
    }
}

/// A modulated octave moves in whole octaves, as the knob does
/// (`docs/design/oscillators.md`, rule 4): a fifth of an octave of
/// modulation on top of octave 1 still plays octave 1.
#[test]
fn a_modulated_octave_rounds_to_whole_octaves() {
    let play = |depth: Option<f32>| {
        let mut parts = engine();
        let saw = module(
            &mut parts.controller,
            &osc::OSCILLATOR,
            param!(osc::OSCILLATOR, "octave"),
            1.0,
        );
        if let Some(depth) = depth {
            let amount = source(&mut parts.controller, 1.0);
            parts
                .controller
                .assign(
                    amount,
                    output!(test_modules::LINEAR, "out"),
                    saw,
                    param!(osc::OSCILLATOR, "octave"),
                    depth,
                )
                .unwrap();
        }
        listen(&mut parts.controller, saw, output!(osc::OSCILLATOR, "out"));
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
fn spread_under_a_gate(mode: f32, param: kudelma_core::ParamKey, depth: f32) -> (Vec<f32>, Vec<f32>, f32) {
    let mut parts = engine();
    let c = &mut parts.controller;
    let voices = module(c, &test_modules::VOICES, param!(test_modules::VOICES, "voices"), 8.0);
    let spread = module(c, &voice::SPREAD, param!(voice::SPREAD, "mode"), mode);
    // 0.1 is past the range a new Spread starts on, so widen it first.
    crate::common::set_wide(c, spread, param!(voice::SPREAD, "amount"), 0.1);
    // Drift 0, so the offset this test expects holds still.
    c.set(spread, param!(voice::SPREAD, "drift"), 0.0).unwrap();
    let split = module(c, &voice::SPLIT, param!(voice::SPLIT, "first"), 2.0);
    let sine = c.add_module(&osc::OSCILLATOR).unwrap();
    let compare = c.add_module(&logic::COMPARE).unwrap();
    let join = c.add_module(&mix::JOIN).unwrap();
    c.connect_ports(
        voices,
        output!(test_modules::VOICES, "out"),
        spread,
        input!(voice::SPREAD, "in"),
    )
    .unwrap();
    c.connect_ports(spread, output!(voice::SPREAD, "out"), split, input!(voice::SPLIT, "in"))
        .unwrap();
    c.connect_ports(
        sine,
        output!(osc::OSCILLATOR, "out"),
        compare,
        input!(logic::COMPARE, "a"),
    )
    .unwrap();
    c.assign(compare, output!(logic::COMPARE, "gate"), spread, param, depth)
        .unwrap();
    c.connect_ports(split, output!(voice::SPLIT, "out1"), join, input!(mix::JOIN, "left"))
        .unwrap();
    c.connect_ports(
        compare,
        output!(logic::COMPARE, "gate"),
        join,
        input!(mix::JOIN, "right"),
    )
    .unwrap();
    listen(c, join, output!(mix::JOIN, "out"));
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
    let (out, gate, input) = spread_under_a_gate(0.0, param!(voice::SPREAD, "mode"), 0.5);
    assert!(edges(&gate) >= 4, "the gate changes inside the block: {}", edges(&gate));
    let even = 0.1 * kudelma_dsp::blend::spread_offset(1, 8);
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
    let (out, gate, input) = spread_under_a_gate(2.0, param!(voice::SPREAD, "seed"), 1.0 / 65_534.0);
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
fn modulated_envelope(param: kudelma_core::ParamKey, depth: f32, mode: f32) -> EngineParts {
    let mut parts = engine();
    let gate = source(&mut parts.controller, 1.0);
    let amount = source(&mut parts.controller, 1.0);
    let envelope = parts.controller.add_module(&env::ENVELOPE).unwrap();
    for (key, value) in [
        (param!(env::ENVELOPE, "attack"), 0.001),
        (param!(env::ENVELOPE, "decay"), 0.001),
        (param!(env::ENVELOPE, "sustain"), 0.2),
        (param!(env::ENVELOPE, "mode"), mode),
    ] {
        parts.controller.set(envelope, key, value).unwrap();
    }
    parts
        .controller
        .connect_ports(
            gate,
            output!(test_modules::LINEAR, "out"),
            envelope,
            input!(env::ENVELOPE, "gate"),
        )
        .unwrap();
    parts
        .controller
        .assign(amount, output!(test_modules::LINEAR, "out"), envelope, param, depth)
        .unwrap();
    listen(&mut parts.controller, envelope, output!(env::ENVELOPE, "out"));
    parts.controller.commit().unwrap();
    parts
}

/// From ADSR, which settles at its sustain of 0.2: a depth of 1 of the range
/// 0 to 2 reaches AR, which holds 1, and a depth of 0.5 reaches AD, which
/// has fallen to 0.
#[test]
fn envelope_follows_a_modulated_mode() {
    let mut adsr = modulated_envelope(param!(env::ENVELOPE, "mode"), 0.0, 0.0);
    assert!((render(&mut adsr, 960)[959] - 0.2).abs() < 1e-6);
    let mut ar = modulated_envelope(param!(env::ENVELOPE, "mode"), 1.0, 0.0);
    assert_eq!(render(&mut ar, 960)[959], 1.0);
    let mut ad = modulated_envelope(param!(env::ENVELOPE, "mode"), 0.5, 0.0);
    assert_eq!(render(&mut ad, 960)[959], 0.0);
}

/// AD with its gate held: the loop modulated on keeps it cycling, so it
/// reaches 1 again and again.
#[test]
fn envelope_follows_a_modulated_loop() {
    let mut parts = modulated_envelope(param!(env::ENVELOPE, "loop"), 1.0, 1.0);
    let out = render(&mut parts, 960);
    let peaks = out.windows(2).filter(|w| w[0] < 1.0 && w[1] == 1.0).count();
    assert!(peaks >= 5, "{peaks} peaks");
}

/// The Drive's mode.
const DRIVE_MODE: kudelma_core::ParamKey = param!(distort::drive::DRIVE, "mode");

/// The Drive's level match.
const DRIVE_MATCH: kudelma_core::ParamKey = param!(distort::drive::DRIVE, "match");

/// Drive on a sine at drive 1, with `set` parameters set and, when given,
/// one parameter moved by an assignment of a depth from a source of 1.
/// Returns 0.3 s of its output.
fn drive_on_a_sine(
    set: &[(kudelma_core::ParamKey, f32)],
    modulated: Option<(kudelma_core::ParamKey, f32)>,
) -> Vec<f32> {
    let mut parts = engine();
    let sine = parts.controller.add_module(&osc::OSCILLATOR).unwrap();
    let drive = module(
        &mut parts.controller,
        &distort::drive::DRIVE,
        param!(distort::drive::DRIVE, "drive"),
        1.0,
    );
    for &(key, value) in set {
        parts.controller.set(drive, key, value).unwrap();
    }
    parts
        .controller
        .connect_ports(
            sine,
            output!(osc::OSCILLATOR, "out"),
            drive,
            input!(distort::drive::DRIVE, "in"),
        )
        .unwrap();
    if let Some((key, depth)) = modulated {
        let amount = source(&mut parts.controller, 1.0);
        parts
            .controller
            .assign(amount, output!(test_modules::LINEAR, "out"), drive, key, depth)
            .unwrap();
    }
    listen(&mut parts.controller, drive, output!(distort::drive::DRIVE, "out"));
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
    let moved = drive_on_a_sine(&[(DRIVE_MODE, 3.0)], Some((DRIVE_MODE, 0.4)));
    let fuzz = drive_on_a_sine(&[(DRIVE_MODE, 5.0)], None);
    let overdrive = drive_on_a_sine(&[(DRIVE_MODE, 3.0)], None);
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
    let moved = drive_on_a_sine(&[(DRIVE_MODE, 5.0), (DRIVE_MATCH, 1.0)], Some((DRIVE_MATCH, -1.0)));
    let off = drive_on_a_sine(&[(DRIVE_MODE, 5.0), (DRIVE_MATCH, 0.0)], None);
    let on = drive_on_a_sine(&[(DRIVE_MODE, 5.0), (DRIVE_MATCH, 1.0)], None);
    assert!(after_the_fade(&moved, &off) < 1e-5, "{}", after_the_fade(&moved, &off));
    assert!(after_the_fade(&moved, &on) > 0.01);
}

/// Half a second of an Oscillator at 110 Hz, in host buffers of `block`
/// frames. With `rate`, the octaves and semitones a sine stands from middle
/// C, that sine moves Shape over all four shapes; without, the Oscillator
/// plays `shape`. The level is a half, so a saw's ripple past 1 is not cut
/// off at the output.
fn oscillator_shape(shape: f32, rate: Option<(f32, f32)>, block: usize) -> Vec<f32> {
    let mut parts = engine();
    let c = &mut parts.controller;
    let wave = module(c, &osc::OSCILLATOR, param!(osc::OSCILLATOR, "shape"), shape);
    c.set(wave, param!(osc::OSCILLATOR, "tune"), -15.0).unwrap();
    c.set(wave, param!(osc::OSCILLATOR, "width"), 0.3).unwrap();
    if let Some((octave, tune)) = rate {
        let mover = module(c, &osc::OSCILLATOR, param!(osc::OSCILLATOR, "octave"), octave);
        c.set(mover, param!(osc::OSCILLATOR, "tune"), tune).unwrap();
        // Shape 1, and up to two shapes each way, held to the list.
        c.assign(
            mover,
            output!(osc::OSCILLATOR, "out"),
            wave,
            param!(osc::OSCILLATOR, "shape"),
            2.0 / 3.0,
        )
        .unwrap();
    }
    let half = module(c, &level::AMP, param!(level::AMP, "gain"), 0.5);
    c.connect_ports(wave, output!(osc::OSCILLATOR, "out"), half, input!(level::AMP, "in"))
        .unwrap();
    listen(c, half, output!(level::AMP, "out"));
    c.commit().unwrap();
    let mut out = Vec::new();
    while out.len() < 24_000 {
        out.extend(render(&mut parts, block.min(24_000 - out.len())));
    }
    out
}

/// Shape follows modulation at 0.5, 50, and 1,000 Hz with no click: no step
/// is larger than the four shapes' own steps there and the slope of a 5 ms
/// fade allow. Every block size gives the same output
/// (oscillators.md, rules 43 and 44).
#[test]
fn an_oscillators_shape_follows_modulation_without_a_click() {
    let alone: Vec<Vec<f32>> = (0..4).map(|shape| oscillator_shape(shape as f32, None, 512)).collect();
    let spread = |n: usize| {
        let at = alone.iter().map(|wave| wave[n]);
        at.clone().fold(f32::MIN, f32::max) - at.fold(f32::MAX, f32::min)
    };
    for rate in [(-9.0, 0.0), (0.0, -28.65), (0.0, 23.2)] {
        let out = oscillator_shape(1.0, Some(rate), 512);
        assert_ne!(out, alone[1], "{rate:?}: the shape moves");
        for n in 1..out.len() {
            let own = alone
                .iter()
                .map(|wave| (wave[n] - wave[n - 1]).abs())
                .fold(0.0, f32::max);
            let limit = own + spread(n).max(spread(n - 1)) / 240.0 + 1e-4;
            let step = (out[n] - out[n - 1]).abs();
            assert!(step <= limit, "{rate:?}: frame {n} steps {step}, past {limit}");
        }
        for block in [1, 77] {
            assert_eq!(
                oscillator_shape(1.0, Some(rate), block),
                out,
                "{rate:?} in blocks of {block}"
            );
        }
    }
}
