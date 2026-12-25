//! The effects' benchmarks: the Delay, Tape, and the Reverb on stereo noise,
//! each group beside the same graph with no effect. The groups are described
//! at the top of `engine.rs`, which runs them.

use super::*;

/// A Delay (`core.fx.delay`) in mode number `mode`, at its other defaults, on
/// stereo noise: two Noises with their own seeds, joined, so the sides differ.
/// With no mode, the join goes straight to the audio out: the same graph with
/// no Delay.
fn delay_on_noise(mode: Option<f32>) -> EngineParts {
    effect_on_noise(DELAY, mode, EngineConfig::default()).0
}

/// The ports and the mode of an effect [`effect_on_noise`] plays.
#[derive(Clone, Copy)]
struct Effect {
    /// The effect's mode parameter.
    mode: kudelma_core::ParamKey,
    /// Its audio input.
    input: kudelma_core::InputKey,
    /// Its audio output.
    output: kudelma_core::OutputKey,
}

/// The Delay as [`effect_on_noise`] plays it.
const DELAY: Effect = Effect {
    mode: param!(fx::delay::DELAY, "mode"),
    input: input!(fx::delay::DELAY, "in"),
    output: output!(fx::delay::DELAY, "out"),
};

/// Tape as [`effect_on_noise`] plays it, with its Speed as the mode.
const TAPE: Effect = Effect {
    mode: param!(fx::tape::TAPE, "speed"),
    input: input!(fx::tape::TAPE, "in"),
    output: output!(fx::tape::TAPE, "out"),
};

/// The Reverb as [`effect_on_noise`] plays it.
const REVERB: Effect = Effect {
    mode: param!(fx::reverb::REVERB, "mode"),
    input: input!(fx::reverb::REVERB, "in"),
    output: output!(fx::reverb::REVERB, "out"),
};

/// An `effect` in mode number `mode`, at its other defaults, on stereo
/// noise, with the engine's `config`, and the effect's ID. With no mode,
/// the noise goes straight to the audio out: the same graph with no effect,
/// and the ID is the join's.
fn effect_on_noise(effect: Effect, mode: Option<f32>, config: EngineConfig) -> (EngineParts, ModuleId) {
    let mut parts = create_engine(kudelma_modules::registry(), config);
    let c = &mut parts.controller;
    let join = c.add_module(&mix::JOIN).unwrap();
    for (seed, side) in [(1.0, input!(mix::JOIN, "left")), (2.0, input!(mix::JOIN, "right"))] {
        let noise = c.add_module(&osc::NOISE).unwrap();
        c.set(noise, param!(osc::NOISE, "seed"), seed).unwrap();
        c.connect_ports(noise, output!(osc::NOISE, "out"), join, side).unwrap();
    }
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    let mut id = join;
    if let Some(mode) = mode {
        let module = c.add_module(effect.mode.descriptor()).unwrap();
        c.set(module, effect.mode, mode).unwrap();
        c.connect_ports(join, output!(mix::JOIN, "out"), module, effect.input)
            .unwrap();
        c.connect_ports(module, effect.output, out, input!(io::AUDIO_OUT, "in"))
            .unwrap();
        id = module;
    } else {
        c.connect_ports(join, output!(mix::JOIN, "out"), out, input!(io::AUDIO_OUT, "in"))
            .unwrap();
    }
    c.commit().unwrap();
    (parts, id)
}

/// How many blocks a flipping case plays between mode changes at 48 kHz:
/// about 107 ms, long enough for each 50 ms crossfade to end, so a fade's end
/// is timed too. [`flip_blocks`] scales it to other rates.
const FLIP_BLOCKS: u32 = 40;

/// [`FLIP_BLOCKS`] at `rate`, so the time between mode changes stays the
/// same and each 50 ms crossfade ends before the next change.
fn flip_blocks(rate: f32) -> u32 {
    (FLIP_BLOCKS as f32 * rate / 48_000.0).ceil() as u32
}

/// The modes a flipping Reverb steps through: Hall, Spring, Hall, Cloud,
/// Plate, Hall, Room, Spring, Cloud, Shimmer, Spring, Shimmer, so the network
/// and Spring take over from each other both ways, with a reset each time,
/// Cloud's all-passes in the lines and Shimmer's path fade in and out, and
/// every change is from or to long lines.
pub(super) const FLIP_MODES: [f32; 12] = [1.0, 4.0, 1.0, 3.0, 2.0, 1.0, 0.0, 4.0, 3.0, 5.0, 4.0, 5.0];

/// The Reverb (`core.fx.reverb`) cases: `fx-reverb/none`, the graph with no
/// Reverb; one for each mode, named from its descriptor; `moving`, Hall with
/// its Size knob turned on every block, so its lengths glide all the time
/// (the timed block includes the control thread's `set_param`); `assigned`,
/// Hall with a 2 Hz LFO assigned to Size, so the lengths follow a modulated
/// size with no knob turned; and `changing`, Hall changing mode every
/// [`FLIP_BLOCKS`] blocks, so the early taps crossfade, the lengths glide, and
/// the network and Spring take over from each other; and `spring-96k`,
/// Spring at 96 kHz. The Reverb's caps are 4% of real time, its share of the
/// budget of NFR-PERF-01: 0.83 µs a sample at 48 kHz for every case, and
/// 0.42 µs for `spring-96k`. They come from its build plan; no spec rule
/// states them.
pub(super) fn reverb_cases() -> Vec<Case> {
    let spec = &fx::reverb::REVERB.params[param!(fx::reverb::REVERB, "mode").index()];
    let modes = (0..=spec.max as u32).map(|mode| {
        let name = spec.choice_name(mode as f32).expect("a named mode").to_lowercase();
        Case::new(&format!("fx-reverb/{name}"), move || {
            effect_on_noise(REVERB, Some(mode as f32), EngineConfig::default()).0
        })
    });
    let none = Case::new("fx-reverb/none", || {
        effect_on_noise(REVERB, None, EngineConfig::default()).0
    });
    let moving = Case {
        name: "fx-reverb/moving".to_string(),
        make: Box::new(|| {
            let (parts, reverb) = effect_on_noise(REVERB, Some(1.0), EngineConfig::default());
            Player::new(parts, Some((reverb, param!(fx::reverb::REVERB, "size").index())))
        }),
    };
    let assigned = Case {
        name: "fx-reverb/assigned".to_string(),
        make: Box::new(|| {
            let (mut parts, reverb) = effect_on_noise(REVERB, Some(1.0), EngineConfig::default());
            let c = &mut parts.controller;
            let phase = c.add_module(&phase::PHASE).unwrap();
            c.set(phase, param!(phase::PHASE, "octave"), -7.0).unwrap();
            let lfo = c.add_module(&osc::OSCILLATOR).unwrap();
            c.connect_ports(
                phase,
                output!(phase::PHASE, "phase"),
                lfo,
                input!(osc::OSCILLATOR, "phase"),
            )
            .unwrap();
            c.assign(
                lfo,
                output!(osc::OSCILLATOR, "out"),
                reverb,
                param!(fx::reverb::REVERB, "size"),
                0.1,
            )
            .unwrap();
            c.commit().unwrap();
            Player::new(parts, None)
        }),
    };
    let changing = Case {
        name: "fx-reverb/changing".to_string(),
        make: Box::new(|| {
            let (parts, reverb) = effect_on_noise(REVERB, Some(1.0), EngineConfig::default());
            Player::new(parts, None).flipping(reverb, param!(fx::reverb::REVERB, "mode").index(), FLIP_BLOCKS)
        }),
    };
    let spring_96k = Case::new("fx-reverb/spring-96k", || {
        effect_on_noise(REVERB, Some(4.0), EngineConfig::with_sample_rate(96_000.0)).0
    });
    core::iter::once(none)
        .chain(modes)
        .chain([moving, assigned, changing, spring_96k])
        .collect()
}

/// The Reverb's `changing` case at 48 and 192 kHz, each block timed: prints
/// the mean time a sample and the worst block, against the block's real
/// time. At 48 kHz the mean has the cap of [`reverb_cases`], 0.83 µs; at
/// 192 kHz there is no cap, and the line only reports. A mode change does its
/// work in the frames after it, so the worst block is where it shows. The
/// timed block includes the control thread's `set_param`.
pub(super) fn reverb_changing_worst() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if !runs("fx-reverb-worst", &args) {
        return;
    }
    for rate in [48_000.0f32, 192_000.0] {
        let (parts, reverb) = effect_on_noise(REVERB, Some(1.0), EngineConfig::with_sample_rate(rate));
        let every = flip_blocks(rate);
        let mut player = Player::new(parts, None).flipping(reverb, param!(fx::reverb::REVERB, "mode").index(), every);
        for _ in 0..WARM_UP_BLOCKS {
            player.play();
        }
        let blocks = 20 * every as usize;
        let mut times = Vec::with_capacity(blocks);
        for _ in 0..blocks {
            let started = Instant::now();
            player.play();
            times.push(started.elapsed().as_secs_f64() * 1e6);
        }
        let mean = times.iter().sum::<f64>() / blocks as f64;
        let worst = times.iter().copied().fold(0.0, f64::max);
        let budget = BLOCK as f64 * 1e6 / f64::from(rate);
        let cap = if rate == 48_000.0 {
            format!(" (cap {:.2})", 0.04 * 1e6 / f64::from(rate))
        } else {
            String::new()
        };
        println!(
            "fx-reverb-worst: changing at {rate} Hz, {BLOCK} frames: mean {:.3} µs a sample{cap}, worst block {worst:.1} µs of {budget:.1} µs",
            mean / BLOCK as f64,
        );
    }
}

/// One `fx-delay/<mode>` case for each of the Delay's modes, named from its
/// descriptor, so a new mode is timed too, after `fx-delay/none`, the graph
/// with no Delay. They show what each mode costs, and what work that runs in
/// every mode adds to Clean.
pub(super) fn delay_cases() -> Vec<Case> {
    let spec = DELAY.mode.spec();
    let modes = (0..=spec.max as u32).map(|mode| {
        let name = spec.choice_name(mode as f32).expect("a named mode").to_lowercase();
        Case::new(&format!("fx-delay/{name}"), move || delay_on_noise(Some(mode as f32)))
    });
    core::iter::once(Case::new("fx-delay/none", || delay_on_noise(None)))
        .chain(modes)
        .collect()
}

/// The Tape (`core.fx.tape`) cases: `fx-tape/none`, the graph with no Tape;
/// `rest`, its defaults; `worn`, with Drive, Wow, Flutter, Hiss, and Dropouts
/// all up, its dearest setting at rest; and `worn-gliding`, the same with a
/// new Speed every [`FLIP_BLOCKS`] blocks, so its filters are worked out
/// again on nearly every frame, as with a modulated Speed.
pub(super) fn tape_cases() -> Vec<Case> {
    let worn = || {
        let (mut parts, tape) = effect_on_noise(TAPE, Some(0.0), EngineConfig::default());
        for (key, value) in [
            (param!(fx::tape::TAPE, "drive"), 0.5),
            (param!(fx::tape::TAPE, "wow"), 1.0),
            (param!(fx::tape::TAPE, "flutter"), 1.0),
            (param!(fx::tape::TAPE, "hiss"), 0.01),
            (param!(fx::tape::TAPE, "dropouts"), 1.0),
        ] {
            parts.controller.set(tape, key, value).unwrap();
        }
        (parts, tape)
    };
    vec![
        Case::new("fx-tape/none", || {
            effect_on_noise(TAPE, None, EngineConfig::default()).0
        }),
        Case::new("fx-tape/rest", || {
            effect_on_noise(TAPE, Some(3.0), EngineConfig::default()).0
        }),
        Case::new("fx-tape/worn", move || worn().0),
        Case {
            name: "fx-tape/worn-gliding".to_string(),
            make: Box::new(move || {
                let (parts, tape) = worn();
                Player::new(parts, None).flipping(tape, param!(fx::tape::TAPE, "speed").index(), FLIP_BLOCKS)
            }),
        },
    ]
}
