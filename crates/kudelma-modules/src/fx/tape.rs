//! Tape (MT-FX-18): the colour of analogue tape. A saturation with the
//! treble pushed into it, what a speed loses and lifts, hiss, dropouts, and
//! the slow drift of the tape's speed. Spec: `docs/design/tape.md`. The
//! parts it shares with the Delay's Tape mode are in [`kudelma_dsp::tape`].
//!
//! Both sides run on one transport: one wobble moves both reads and one
//! dropout lifts both. Each side has its own hiss (rule 2).

use crate::distort::drive::{HELD_SHARE, curve_height, drive_gain, drive_value};
use crate::mix::stereo_port;
use crate::osc::stream_channel;
use crate::rand::{Streams, seed_from, seed_param};
use crate::time::MappedKnob;
use kudelma_core::{
    Channels, FillsRole, Module, ModuleConfig, ModuleDescriptor, ModuleRole, Panel, PanelRead, ParamOptions, ParamSpec,
    PortIo, ProcessContext, Widget, input_index, output_index, param_index, roles,
};
use kudelma_dsp::decibels::db_to_gain;
use kudelma_dsp::delay::DelayLine;
use kudelma_dsp::filter::eq::{Coefficients, Section, Shape};
use kudelma_dsp::noise::next_white;
use kudelma_dsp::shaper::match_table::{self, DRIVE_MODES, DriveMode};
use kudelma_dsp::tape::{
    Dropout, FLUTTER_MOST, HISS_FULL, Lift, LiftCoefficients, Loss, LossCoefficients, SPEEDS, Speed, Stage,
    WOBBLE_MOST, WOW_MOST, Wobble,
};
use kudelma_rt::Smoothed;

use super::delay::{SEEDS, STARTS};
use super::{OUTPUT_TOP, output_level};

/// The speeds' names, in the order of [`SPEEDS`].
const SPEED_NAMES: [&str; SPEEDS.len()] = ["1⅞ ips", "3¾ ips", "7½ ips", "15 ips", "30 ips"];
/// 15 ips, the default speed.
const DEFAULT_SPEED: f32 = 3.0;
/// The speeds in words, as a screen reader may read "ips" as a word.
const SPOKEN_SPEEDS: [&str; SPEEDS.len()] = ["1.875", "3.75", "7.5", "15", "30"];
/// How long the continuous knobs and Match's weight glide, in seconds.
const GLIDE_SECONDS: f32 = 0.01;
/// How long a change of speed takes, in seconds (rule 9).
const SPEED_SECONDS: f32 = 0.1;
/// How long Wow and Flutter take from 0 to 100%, in seconds (rule 11).
const AMOUNT_SECONDS: f64 = 0.6;
/// Hiss just above 0 and at its top, in dBFS RMS at 30 ips (rule 13).
const HISS_FLOOR_DB: f32 = -84.0;
/// -36 dB as a gain.
const HISS_TOP: f32 = 0.015_848_932;

/// Drive's Tape mode, whose curve, shelves, drive range, and match row this
/// module uses (rules 4 and 5).
const TAPE_MODE: usize = 1;
const VOICING: &DriveMode = &DRIVE_MODES[TAPE_MODE];
/// The treble's lift before the curve, and its exact inverse after it.
const EMPHASIS: Shape = VOICING.before[0];
const DE_EMPHASIS: Shape = VOICING.after[0];
const _: () = assert!(matches!(VOICING.name.as_bytes(), b"Tape"));

/// The hiss is on lane 0, a stream a side, and the dropouts on lane 1
/// (rule 16).
pub(crate) const TAPE_STREAMS: Streams = Streams::of(&TAPE, 2);
const HISS_LANE: u32 = 0;
const DROPOUT_LANE: u32 = 1;

/// `core.fx.tape`.
pub static TAPE: ModuleDescriptor = ModuleDescriptor {
    id: "core.fx.tape",
    version: 1,
    name: "Tape",
    category: "Effect",
    family: kudelma_core::Family::FiltersAndEffects,
    description: "The colour of analogue tape: soft saturation, the wow and flutter of an unsteady motor, hiss, and dropouts.",
    inputs: &[stereo_port("in", "Input", "The sound to record.", Channels::Stereo)],
    outputs: &[stereo_port(
        "out",
        "Output",
        "The sound played back from the tape.",
        Channels::Stereo,
    )],
    params: &[
        ParamSpec {
            name: "speed",
            label: "Speed",
            description: "The tape's speed, in inches a second. A slower tape is duller and hisses more. It never changes the pitch.",
            min: 0.0,
            max: (SPEEDS.len() - 1) as f32,
            default: DEFAULT_SPEED,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&SPEED_NAMES),
        ParamSpec {
            name: "drive",
            label: "Drive",
            description: "How hard the sound is recorded. The tape rounds off loud peaks, the treble first.",
            min: 0.0,
            max: 1.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .reads_in_db(VOICING.most_db)
        .smooth(GLIDE_SECONDS),
        ParamSpec {
            name: "match",
            label: "Match",
            description: "Keeps the level steady as you turn Drive, so you hear the sound change and not the loudness.",
            min: 0.0,
            max: 1.0,
            default: 1.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["Off", "On"]),
        ParamSpec {
            name: "wow",
            label: "Wow",
            description: "How far the pitch drifts, slowly. It delays the sound by about 3 ms, and by up to 6 ms at its latest.",
            min: 0.0,
            max: 1.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .percent(),
        ParamSpec {
            name: "flutter",
            label: "Flutter",
            description: "How far the pitch trembles, six times a second.",
            min: 0.0,
            max: 1.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .percent(),
        ParamSpec {
            name: "bump",
            label: "Head bump",
            description: "How much the lows lift around the frequency the speed sets.",
            min: 0.0,
            max: 1.0,
            default: 0.5,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .percent()
        .smooth(GLIDE_SECONDS),
        ParamSpec {
            name: "hiss",
            label: "Hiss",
            description: "The level of the tape's own noise at 30 ips. A slower speed hisses more.",
            min: 0.0,
            max: HISS_TOP,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .decibels_from(HISS_FLOOR_DB)
        .reads_zero_as("Off")
        .smooth(GLIDE_SECONDS),
        ParamSpec {
            name: "dropouts",
            label: "Dropouts",
            description: "How often the tape lifts off the head for a moment, and the sound dips and dulls.",
            min: 0.0,
            max: 1.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .percent(),
        ParamSpec {
            name: "mix",
            label: "Mix",
            description: "0% is the input alone, and 100% is the tape alone. Wow and Flutter delay both.",
            min: 0.0,
            max: 1.0,
            default: 1.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .percent()
        .smooth(GLIDE_SECONDS),
        seed_param("Which hiss, dropouts, and drift the tape has: the same seed gives the same ones."),
        output_level("The level after everything else.", OUTPUT_TOP, GLIDE_SECONDS),
    ],
    role: ModuleRole::Dsp(|config| Box::new(Tape::new(config))),
    panel: Panel::new(12, 15, &[
            Widget::shape(0, 0, 12, "out", "Curve", |params, x, _| {
                curve_height(VOICING, params[Tape::DRIVE], x)
            })
            .decoration(),
            Widget::select(0, 6, "speed").wide(7),
            Widget::toggle(9, 6, "match"),
            Widget::knob(0, 9, "drive"),
            Widget::knob(3, 9, "wow"),
            Widget::knob(6, 9, "flutter"),
            Widget::knob(9, 9, "bump").captioned("Bump"),
            Widget::knob(0, 12, "hiss"),
            Widget::knob(3, 12, "dropouts"),
            Widget::knob(6, 12, "mix"),
            Widget::knob(9, 12, "output"),
        ])
    .spoken(spoken_line),
    displays: &[],
    data: &[],
    roles: &[FillsRole::of(&roles::EFFECT)],
};

/// The tile's spoken line: "Tape, 15 inches per second. Drive +6 dB, wow 20%,
/// flutter 10%, hiss off." Wow, flutter, and dropouts are left out at 0, and Match off
/// ends it with ", match off" (Panel).
fn spoken_line(read: &PanelRead<'_>) -> String {
    let params = read.params;
    let text = |index: usize| TAPE.params[index].value_text(params[index]);
    let speed = SPOKEN_SPEEDS[speed_index(params[Tape::SPEED])];
    let mut line = format!("Tape, {speed} inches per second. Drive {}", text(Tape::DRIVE));
    let part = |name: &str, index: usize| match params[index] {
        0.0 => String::new(),
        _ => format!(", {name} {}", text(index)),
    };
    line.push_str(&part("wow", Tape::WOW));
    line.push_str(&part("flutter", Tape::FLUTTER));
    line.push_str(&format!(", hiss {}", text(Tape::HISS).replace("Off", "off")));
    line.push_str(&part("dropouts", Tape::DROPOUTS));
    if params[Tape::MATCH] < 0.5 {
        line.push_str(", match off");
    }
    line.push('.');
    line
}

/// The place in [`SPEEDS`] of a `speed` value, held to the list. One that is
/// not finite gives the default.
#[inline]
fn speed_index(value: f32) -> usize {
    held(value.round(), DEFAULT_SPEED, 0.0, (SPEEDS.len() - 1) as f32) as usize
}

/// `value` held to `low..=high`, and one that is not finite as `fallback`
/// (rule 20).
#[inline]
fn held(value: f32, fallback: f32, low: f32, high: f32) -> f32 {
    if value.is_finite() {
        value.clamp(low, high)
    } else {
        fallback
    }
}

/// The wow's seed: the Delay's left side's at `seed` 1 (rule 16).
#[inline]
fn wobble_seed(seed: u32) -> u32 {
    SEEDS[0] ^ (seed - 1)
}

/// Where the wow's and the flutter's sines start at `seed`, in cycles: the
/// Delay's left side's start at seed 1, and a golden-ratio step on for each
/// seed after it, so the first few seeds start well apart (rule 16).
#[inline]
fn wobble_start(seed: u32) -> f64 {
    (STARTS[0] + f64::from(seed - 1) * 0.618_033_988_749_894_9).fract()
}

/// White noise's gain for an RMS level of 1 at 48 kHz, and the same level in
/// the audible band at every other rate: noise spreads evenly up to half the
/// rate, so a higher rate leaves less of it to hear (rule 13).
fn hiss_full(sample_rate: f32) -> f32 {
    HISS_FULL * (sample_rate / 48_000.0).sqrt()
}

/// The speed the tape runs at, and its way to a new one (rule 9).
#[derive(Debug, Clone, Copy, PartialEq)]
struct SpeedGlide {
    /// The speed it moves to, in [`SPEEDS`].
    index: usize,
    /// The values it left from, and the ones now.
    from: Speed,
    now: Speed,
    /// Frames since it left, up to `frames` at rest.
    frame: u32,
    frames: u32,
}

impl SpeedGlide {
    /// At rest at speed `index`.
    fn new(index: usize, sample_rate: f32) -> Self {
        let frames = ((SPEED_SECONDS * sample_rate).round() as u32).max(1);
        Self {
            index,
            from: SPEEDS[index],
            now: SPEEDS[index],
            frame: frames,
            frames,
        }
    }

    /// One frame toward speed `index`. True when the values moved. A new
    /// speed on the way starts a new line from the values now.
    #[inline]
    fn tick(&mut self, index: usize) -> bool {
        if index != self.index {
            self.index = index;
            self.from = self.now;
            self.frame = 0;
        }
        if self.frame == self.frames {
            return false;
        }
        self.frame += 1;
        self.now = self.from.toward(SPEEDS[index], self.frame as f32 / self.frames as f32);
        true
    }
}

/// An amount of Wow or Flutter, which moves to its knob on a straight line,
/// so the pitch bend it makes is steady and bounded (rule 11).
#[derive(Debug, Clone, Copy, PartialEq)]
struct Amount {
    now: f64,
    /// The knob.
    knob: f32,
    /// The most it moves in a frame.
    step: f64,
}

impl Amount {
    fn new(knob: f32, sample_rate: f32) -> Self {
        Self {
            now: f64::from(knob),
            knob,
            step: 1.0 / (AMOUNT_SECONDS * f64::from(sample_rate)),
        }
    }

    /// One frame toward `target`, and the amount there.
    #[inline]
    fn tick(&mut self, target: f32) -> f64 {
        let target = f64::from(target);
        let left = target - self.now;
        self.now = if left.abs() <= self.step {
            target
        } else {
            self.now + self.step.copysign(left)
        };
        self.now
    }

    /// The amount while it is on its way to the knob.
    fn gliding(&self) -> Option<f32> {
        (self.now != f64::from(self.knob)).then_some(self.now as f32)
    }
}

/// The running state of one side.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Side {
    emphasis: Section,
    stage: Stage,
    /// The hiss's stream, never 0, and its own loss.
    noise: u32,
    hiss_loss: Loss,
    de_emphasis: Section,
    bump: Section,
    lift: Lift,
}

impl Side {
    /// A side at rest. Its noise waits for a seed.
    fn new() -> Self {
        Self {
            emphasis: Section::new(),
            stage: Stage::new(),
            noise: 1,
            hiss_loss: Loss::new(),
            de_emphasis: Section::new(),
            bump: Section::new(),
            lift: Lift::new(),
        }
    }
}

/// What the settings give, worked out only when they move.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Worked {
    /// The Drive the push and the match are for; NaN before the first frame.
    drive: f32,
    push: f32,
    matched: f32,
    /// The Head bump the bell is for; NaN before the first frame.
    bump: f32,
    bell: Coefficients,
    loss: LossCoefficients,
    /// The hiss's own loss, brighter than the signal's (rule 13).
    hiss_loss: LossCoefficients,
    /// The speed's part of the hiss's level, as a gain.
    hiss: f32,
    /// The lift the read's loss is for.
    lifted: f32,
    lift: LiftCoefficients,
}

impl Worked {
    /// For `speed`, with the knobs still to come.
    fn new(speed: Speed, sample_rate: f32) -> Self {
        Self {
            drive: f32::NAN,
            push: 1.0,
            matched: 1.0,
            bump: f32::NAN,
            bell: Coefficients::new(speed.bump(0.0), sample_rate),
            loss: speed.loss(sample_rate),
            hiss_loss: speed.hiss_loss(sample_rate),
            hiss: db_to_gain(speed.hiss_db),
            lifted: 0.0,
            lift: LiftCoefficients::new(0.0, speed.low_pass_hz, sample_rate),
        }
    }
}

/// Everything that runs but the buffers, so a copy is one assignment.
#[derive(Clone, Copy)]
struct Running {
    sides: [Side; 2],
    wobble: Wobble,
    dropout: Dropout,
    speed: SpeedGlide,
    worked: Worked,
    drive: Smoothed,
    /// Match's weight, from 0 off to 1 on.
    match_weight: Smoothed,
    wow: Amount,
    flutter: Amount,
    bump: Smoothed,
    hiss: MappedKnob,
    mix: Smoothed,
    output: MappedKnob,
    /// The knobs that do not glide.
    speed_knob: f32,
    match_on: bool,
    dropouts: f32,
    seed: f32,
    /// The seed in use, and the voice whose streams run.
    active_seed: u32,
    channel: usize,
}

impl Running {
    /// Starts the hiss and the dropouts again from the seed in use, for this
    /// voice. A dropout that runs goes on to its end, and the hiss's level
    /// does not change (rule 16).
    fn restart_streams(&mut self) {
        let seed = self.active_seed;
        for (side, state) in self.sides.iter_mut().enumerate() {
            state.noise = TAPE_STREAMS.word(seed, self.channel + side, HISS_LANE).max(1);
        }
        self.dropout.reseed(TAPE_STREAMS.word(seed, self.channel, DROPOUT_LANE));
    }

    /// The seed the knob asks for.
    fn knob_seed(&self) -> u32 {
        seed_from(self.seed)
    }
}

/// State for `core.fx.tape`: both sides at once.
struct Tape {
    sample_rate: f32,
    /// [`hiss_full`] at this rate.
    hiss_full: f32,
    /// The shelves around the curve, which no setting moves.
    emphasis: Coefficients,
    de_emphasis: Coefficients,
    /// The tape and the dry sound, a line a side, read at the same base
    /// delay (rules 12 and 17).
    wet: [DelayLine; 2],
    dry: [DelayLine; 2],
    running: Running,
}

impl Tape {
    const IN: usize = input_index!(TAPE, "in");
    const OUT: usize = output_index!(TAPE, "out");
    const SPEED: usize = param_index!(TAPE, "speed");
    const DRIVE: usize = param_index!(TAPE, "drive");
    const MATCH: usize = param_index!(TAPE, "match");
    const WOW: usize = param_index!(TAPE, "wow");
    const FLUTTER: usize = param_index!(TAPE, "flutter");
    const BUMP: usize = param_index!(TAPE, "bump");
    const HISS: usize = param_index!(TAPE, "hiss");
    const DROPOUTS: usize = param_index!(TAPE, "dropouts");
    const MIX: usize = param_index!(TAPE, "mix");
    const SEED: usize = param_index!(TAPE, "seed");
    const OUTPUT: usize = param_index!(TAPE, "output");

    /// A module at rest. The lines are allocated here, never in `process`.
    fn new(config: &ModuleConfig) -> Self {
        let params = TAPE.params;
        let rate = config.sample_rate;
        let smoothed = |index: usize| Smoothed::new(params[index].default, rate, params[index].options.smooth_seconds);
        let shelf = |shape: Shape| Coefficients::new(shape.at_most(HELD_SHARE * rate), rate);
        // Twice the most the wobble reaches: the base delay and the wobble.
        let line = || DelayLine::new((2.0 * WOBBLE_MOST) as f32, rate);
        let speed = SpeedGlide::new(speed_index(params[Self::SPEED].default), rate);
        let match_on = params[Self::MATCH].default >= 0.5;
        let seed = seed_from(params[Self::SEED].default);
        let mut running = Running {
            sides: [Side::new(); 2],
            wobble: Wobble::new(wobble_seed(seed), wobble_start(seed), rate),
            dropout: Dropout::new(seed, rate),
            speed,
            worked: Worked::new(speed.now, rate),
            drive: smoothed(Self::DRIVE),
            match_weight: Smoothed::new(f32::from(u8::from(match_on)), rate, GLIDE_SECONDS),
            wow: Amount::new(params[Self::WOW].default, rate),
            flutter: Amount::new(params[Self::FLUTTER].default, rate),
            bump: smoothed(Self::BUMP),
            hiss: MappedKnob::new(&params[Self::HISS], rate),
            mix: smoothed(Self::MIX),
            output: MappedKnob::new(&params[Self::OUTPUT], rate),
            speed_knob: params[Self::SPEED].default,
            match_on,
            dropouts: params[Self::DROPOUTS].default,
            seed: params[Self::SEED].default,
            active_seed: seed,
            channel: 0,
        };
        running.restart_streams();
        Self {
            sample_rate: rate,
            hiss_full: hiss_full(rate),
            emphasis: shelf(EMPHASIS),
            de_emphasis: shelf(DE_EMPHASIS),
            wet: [line(), line()],
            dry: [line(), line()],
            running,
        }
    }
}

/// The base delay and the tape's own read, in samples behind the write, for
/// the amounts of Wow and Flutter and the wobble's two parts in seconds. The
/// base is the most the wobble can reach at these amounts, so the read is
/// never ahead of the write, and at 0 there is no delay at all (rule 12).
#[inline]
fn reads(a_wow: f64, a_flutter: f64, wow: f64, flutter: f64, sample_rate: f32) -> (f64, f64) {
    let rate = f64::from(sample_rate);
    let base = (a_wow * WOW_MOST + a_flutter * FLUTTER_MOST) * rate;
    (base, base + (a_wow * wow + a_flutter * flutter) * rate)
}

/// A modulated `value` of parameter `index`, held to its range before
/// anything smooths it, and its default when it is not finite (rule 20).
#[inline]
fn in_range(index: usize, value: f32) -> f32 {
    let spec = &TAPE.params[index];
    held(value, spec.default, spec.min, spec.max)
}

impl Module for Tape {
    /// Takes the running state of another instance (ADR-0022). The wow, the
    /// buffers, and the filters go on where they were. The hiss and the dropouts start again from the seed, as
    /// each voice has its own (rule 16). The lines are copied in place, so
    /// nothing is allocated.
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        let Some(other) = other.as_any().downcast_ref::<Self>() else {
            return false;
        };
        if self.sample_rate != other.sample_rate {
            return false;
        }
        let mine = self.wet.iter_mut().chain(&mut self.dry);
        for (mine, theirs) in mine.zip(other.wet.iter().chain(&other.dry)) {
            if !mine.copy_from(theirs) {
                return false;
            }
        }
        self.running = other.running;
        self.running.restart_streams();
        true
    }

    fn process(&mut self, ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let (speed_p, drive_p, match_p, wow_p) = (
            io.param(Self::SPEED),
            io.param(Self::DRIVE),
            io.param(Self::MATCH),
            io.param(Self::WOW),
        );
        let (flutter_p, bump_p, hiss_p, dropouts_p) = (
            io.param(Self::FLUTTER),
            io.param(Self::BUMP),
            io.param(Self::HISS),
            io.param(Self::DROPOUTS),
        );
        let (mix_p, seed_p, output_p) = (io.param(Self::MIX), io.param(Self::SEED), io.param(Self::OUTPUT));
        let [left_in, right_in] = io.stereo_input(Self::IN);
        let [left_out, right_out] = io.stereo_output(Self::OUT);
        let rate = self.sample_rate;
        let run = &mut self.running;
        // Both sides run here, so the streams are the voice's pair.
        let channel = stream_channel(ctx) & !1;
        if channel != run.channel {
            run.channel = channel;
            run.restart_streams();
        }
        for i in 0..left_out.len() {
            let input = [kudelma_dsp::guard(left_in[i]), kudelma_dsp::guard(right_in[i])];

            let seed = seed_from(in_range(Self::SEED, seed_p.at_or(i, run.seed)));
            if seed != run.active_seed {
                run.active_seed = seed;
                run.wobble.reseed(wobble_seed(seed));
                run.wobble.move_start(wobble_start(seed));
                run.restart_streams();
            }

            let moved = run.speed.tick(speed_index(speed_p.at_or(i, run.speed_knob)));
            let drive = drive_value(in_range(Self::DRIVE, drive_p.at_or(i, run.drive.tick())));
            let bump = in_range(Self::BUMP, bump_p.at_or(i, run.bump.tick()));
            let work = &mut run.worked;
            if moved {
                work.loss = run.speed.now.loss(rate);
                work.hiss_loss = run.speed.now.hiss_loss(rate);
                work.hiss = db_to_gain(run.speed.now.hiss_db);
            }
            if moved || bump != work.bump {
                work.bump = bump;
                work.bell = Coefficients::new(run.speed.now.bump(bump), rate);
            }
            if drive != work.drive {
                work.drive = drive;
                work.push = drive_gain(VOICING, drive);
                work.matched = match_table::gain(match_table::drive_row(TAPE_MODE), drive);
            }

            let match_on = match_p.map_or(i, run.match_on, |v| in_range(Self::MATCH, v) >= 0.5);
            run.match_weight.set_target(f32::from(u8::from(match_on)));
            let level = 1.0 + run.match_weight.tick() * (work.matched - 1.0);

            let hiss = in_range(Self::HISS, hiss_p.at_or(i, run.hiss.tick())) * work.hiss * self.hiss_full;
            let lifted = run
                .dropout
                .tick(in_range(Self::DROPOUTS, dropouts_p.at_or(i, run.dropouts)));
            // At rest the lift's low-pass is the same at every speed.
            if lifted != work.lifted || (moved && lifted > 0.0) {
                work.lifted = lifted;
                work.lift = LiftCoefficients::new(lifted, run.speed.now.low_pass_hz, rate);
            }

            let a_wow = run.wow.tick(in_range(Self::WOW, wow_p.at_or(i, run.wow.knob)));
            let a_flutter = run
                .flutter
                .tick(in_range(Self::FLUTTER, flutter_p.at_or(i, run.flutter.knob)));
            let (wow, flutter) = run.wobble.tick_parts();
            let (base, read) = reads(a_wow, a_flutter, wow, flutter, rate);

            let mix = in_range(Self::MIX, mix_p.at_or(i, run.mix.tick()));
            let output = in_range(Self::OUTPUT, output_p.at_or(i, run.output.tick()));

            let mut out = [0.0; 2];
            for (s, side) in run.sides.iter_mut().enumerate() {
                let recorded = side.emphasis.tick(input[s], self.emphasis);
                let mut tape = level * side.stage.tick(work.push * recorded, work.loss);
                // With the hiss off, its loss rings out rather than stops.
                let white = if hiss > 0.0 { next_white(&mut side.noise) } else { 0.0 };
                tape += side.hiss_loss.tick(hiss * white, work.hiss_loss);
                let played = side.bump.tick(side.de_emphasis.tick(tape, self.de_emphasis), work.bell);
                let wet = side.lift.tick(self.wet[s].tick_from_zero(played, read), work.lift);
                let dry = self.dry[s].tick_from_zero(input[s], base);
                out[s] = output * ((1.0 - mix) * dry + mix * wet);
            }
            left_out[i] = out[0];
            right_out[i] = out[1];
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        let run = &mut self.running;
        match index {
            Self::SPEED => run.speed_knob = value,
            Self::DRIVE => run.drive.set_target(value),
            Self::MATCH => run.match_on = value >= 0.5,
            Self::WOW => run.wow.knob = value,
            Self::FLUTTER => run.flutter.knob = value,
            Self::BUMP => run.bump.set_target(value),
            Self::HISS => run.hiss.set_target(value),
            Self::DROPOUTS => run.dropouts = value,
            Self::MIX => run.mix.set_target(value),
            Self::SEED => run.seed = value,
            Self::OUTPUT => run.output.set_target(value),
            _ => {}
        }
    }

    fn param_glide(&self, index: usize) -> Option<f32> {
        let run = &self.running;
        match index {
            Self::DRIVE => run.drive.gliding(),
            Self::WOW => run.wow.gliding(),
            Self::FLUTTER => run.flutter.gliding(),
            Self::BUMP => run.bump.gliding(),
            Self::HISS => run.hiss.gliding(),
            Self::MIX => run.mix.gliding(),
            Self::OUTPUT => run.output.gliding(),
            _ => None,
        }
    }

    /// Clears the lines, the filters, and the dropout, starts every stream
    /// again from the seed, and puts every glide at its knob (rule 19).
    fn reset(&mut self) {
        for line in self.wet.iter_mut().chain(&mut self.dry) {
            line.reset();
        }
        let rate = self.sample_rate;
        let run = &mut self.running;
        run.active_seed = run.knob_seed();
        run.sides = [Side::new(); 2];
        run.wobble = Wobble::new(wobble_seed(run.active_seed), wobble_start(run.active_seed), rate);
        run.dropout.reset();
        run.restart_streams();
        run.speed = SpeedGlide::new(speed_index(run.speed_knob), rate);
        run.worked = Worked::new(run.speed.now, rate);
        run.wow = Amount::new(run.wow.knob, rate);
        run.flutter = Amount::new(run.flutter.knob, rate);
        for smoothed in [&mut run.drive, &mut run.bump, &mut run.mix] {
            smoothed.reset(smoothed.target());
        }
        run.hiss.settle();
        run.output.settle();
        run.match_weight.reset(f32::from(u8::from(run.match_on)));
    }
}

#[cfg(test)]
mod tests;
