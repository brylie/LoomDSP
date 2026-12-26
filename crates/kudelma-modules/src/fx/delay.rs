//! Delay (MT-DELAY-04): echoes in time with the music or in seconds, in six
//! characters, with up to four taps, that bounce between the sides.
//!
//! Spec: `docs/design/delay-effect.md`. Explainer:
//! `docs/learn/echoes-and-reverberation.md`. The loop's parts are plain
//! algorithms in [`kudelma_dsp::echo`], [`kudelma_dsp::delay`], and
//! [`kudelma_dsp::tape`].
//!
//! Each side's loop reads its buffer before it writes. What it reads is the
//! wet signal and, crossed by Ping-pong, the repeat that feeds back. Most modes
//! read with the main heads; Reverse reads with two heads that run backward,
//! and Shimmer passes the main head's read through a pitch shifter. The write is
//! the loop's input plus the feedback, through the mode's colour stage, then
//! Tone, then the soft limit, so every buffer sample is at most 2 in size.

use crate::clock::NOTE_LENGTHS;
use crate::mix::stereo_port;
use crate::time::MappedKnob;
use kudelma_core::safety::DC_CUTOFF_HZ;
use kudelma_core::{
    Channels, DisplayKind, DisplayRange, DisplaySpec, Module, ModuleConfig, ModuleDescriptor, ModuleRole, Panel,
    ParamOptions, ParamSpec, PortIo, ProcessContext, Widget, input_index, output_index, param_index,
};
use kudelma_core::{FillsRole, roles};
use kudelma_dsp::delay::{Allpass, DelayLine};
use kudelma_dsp::echo::{self, Heads, Move, Reverser, Target};
use kudelma_dsp::filter::dc_blocker::DcBlocker;
use kudelma_dsp::filter::tone::{self, Tone};
use kudelma_dsp::filter::{one_pole, svf};
use kudelma_dsp::pitch_shift::Intervals;
use kudelma_dsp::tape::{Stage, Wobble};
use kudelma_rt::Smoothed;

use super::blend::Blend;
use super::{OUTPUT_TOP, output_level};
use colour::Colour;
use text::readout_text;

/// The note lengths a time in Notes can take: the one shared list
/// (delay-effect.md, rule 5).
const NOTE_NAMES: &[&str] = NOTE_LENGTHS;
/// "1/8 dotted", the default note.
const DOTTED_EIGHTH: f32 = 16.0;

/// The feedback as the face and the spoken line read it: the saved share
/// in `f64`, rounded to the six decimals an `f32` holds, so a saved 0.1 is
/// exactly 0.1, and the stems the face draws are the echoes the words
/// count (module-faces.md, The taps face). The percent said comes from
/// [`kudelma_core::percent_points`], as the knob's does.
fn feedback_read(params: &[f32]) -> f64 {
    (f64::from(params[Delay::FEEDBACK].clamp(0.0, 1.0)) * 1e6).round() / 1e6
}

/// The modes. A patch names its mode, and the numbers below are the places here
/// (delay-effect.md, Modes).
const MODES: &[&str] = &["Clean", "Tape", "Diffuse", "Analog", "Reverse", "Shimmer"];
/// The mode numbers.
const CLEAN: u32 = 0;
/// Tape.
const TAPE: u32 = 1;
/// Diffuse.
const DIFFUSE: u32 = 2;
/// Analog.
const ANALOG: u32 = 3;
/// Reverse.
const REVERSE: u32 = 4;
/// Shimmer.
const SHIMMER: u32 = 5;
/// The modes that show Interval.
const SHIMMERS: &[u32] = &[SHIMMER];
/// Shimmer's intervals, in the order of their ratios (rule 23).
const INTERVALS: &[&str] = &["Octave up", "Fifth up", "Octave down"];
/// The modes that show Wobble, and whose read it moves.
const WOBBLES: &[u32] = &[TAPE, ANALOG];
/// The modes that show Diffusion.
const DIFFUSES: &[u32] = &[DIFFUSE];
/// The modes that offer a choice of how a new time is reached.
const CHANGES: &[u32] = &[CLEAN, DIFFUSE];
/// The modes that play several taps (rule 26).
const TAPPED: &[u32] = &[CLEAN, TAPE, DIFFUSE, ANALOG];
/// Time mode Seconds.
const SECONDS: &[u32] = &[0];
/// Time mode Notes.
const NOTES: &[u32] = &[1];

/// The longest time, in seconds, which a note can reach: 4 bars at 60 BPM
/// (delay-effect.md, rule 6).
const MOST_SECONDS: f64 = 16.0;
/// The Time knob's longest time, in seconds, and the end of the face's axis
/// (rule 6).
const KNOB_MOST_SECONDS: f64 = 8.0;
/// Reverse's longest window: a head reads back across up to two of them, and
/// the buffer holds 16 s (rule 22).
const REVERSE_MOST_SECONDS: f64 = 8.0;
/// Reverse's shortest window: below it the splices come so fast that the
/// echo is a buzz (rule 8).
const REVERSE_LEAST_SECONDS: f64 = 0.020;
/// Room past the longest time for Tape's wobble, in seconds (rule 7).
const HEADROOM_SECONDS: f64 = 0.004;
/// The glide's time constant in Clean and Diffuse, in seconds (rule 11).
const GLIDE_SECONDS: f64 = 0.1;
/// Tape's glide: its inertia (rule 10).
const TAPE_GLIDE_SECONDS: f64 = 0.25;
/// Analog's read moves by this share of Tape's wow, with no flutter (rule 21).
const ANALOG_WOW: f64 = 0.5;
/// Wobble's depth reaches full at this time, so it never reaches the floor
/// at short times (rule 20).
const WOBBLE_FULL_SECONDS: f64 = 0.030;

/// Diffuse's all-pass lengths on the left, in seconds, before rounding to
/// primes (rule 19).
const DIFFUSER_SECONDS: [f64; 4] = [0.0019, 0.0029, 0.0043, 0.0061];
/// The right side's lengths are this much longer, so the sides decorrelate.
const RIGHT_LONGER: f64 = 1.07;
/// The all-pass gain at 100% diffusion.
const MOST_DIFFUSION: f32 = 0.7;

/// The seeds of the two sides' wobbles; the right's differs from the left's
/// (rule 29).
pub(super) const SEEDS: [u32; 2] = [0x0DE1_A7ED, 0x0DE1_A7EE];
/// The right side's sines start a quarter period later.
pub(super) const STARTS: [f64; 2] = [0.0, 0.25];

/// A share from 0 to 1, shown as a percent, smoothed over `smooth` seconds
/// (port-and-parameter-text.md, Levels and saved values, rule 1).
const fn percent(
    name: &'static str,
    label: &'static str,
    description: &'static str,
    default: f32,
    smooth: f32,
) -> ParamSpec {
    ParamSpec {
        name,
        label,
        description,
        min: 0.0,
        max: 1.0,
        default,
        unit: "",
        options: ParamOptions::DEFAULT,
    }
    .percent()
    .smooth(smooth)
}

/// A choice parameter with these names, from 0.
const fn choice(
    name: &'static str,
    label: &'static str,
    description: &'static str,
    names: &'static [&'static str],
    default: f32,
) -> ParamSpec {
    ParamSpec {
        name,
        label,
        description,
        min: 0.0,
        max: (names.len() - 1) as f32,
        default,
        unit: "",
        options: ParamOptions::DEFAULT,
    }
    .integer()
    .choices(names)
}

/// `core.fx.delay`: the finished delay.
pub static DELAY: ModuleDescriptor = ModuleDescriptor {
    id: "core.fx.delay",
    version: 2,
    name: "Delay",
    category: "Effect",
    family: kudelma_core::Family::FiltersAndEffects,
    description: "Echoes a sound in time with the music or in seconds, clean, like a tape, smeared into a wash, dark and rough like a chain of storage cells, backward, or moved in pitch, and ping-pongs the repeats.",
    inputs: &[stereo_port("in", "In", "The sound to echo.", Channels::Stereo)],
    outputs: &[stereo_port(
        "out",
        "Out",
        "The sound and its echoes, mixed.",
        Channels::Stereo,
    )],
    params: &[
        choice("mode", "Mode", "What each repeat does to the sound.", MODES, 0.0),
        choice(
            "time_mode",
            "Time mode",
            "Whether the time is set in seconds or as a note at the tempo.",
            &["Seconds", "Notes"],
            // Notes, so a new delay echoes in time with the transport.
            1.0,
        ),
        ParamSpec {
            name: "time",
            label: "Time",
            description: "How long until the first echo.",
            min: 0.001,
            max: KNOB_MOST_SECONDS as f32,
            default: 0.375,
            unit: "s",
            options: ParamOptions::DEFAULT,
        }
        .logarithmic()
        .shown_when("time_mode", SECONDS),
        choice(
            "note",
            "Note length",
            "How long until the first echo, as a note at the tempo.",
            NOTE_NAMES,
            DOTTED_EIGHTH,
        )
        .shown_when("time_mode", NOTES),
        percent(
            "feedback",
            "Feedback",
            "How much of each repeat comes back as the next.",
            0.4,
            0.005,
        ),
        ParamSpec {
            name: "tone",
            label: "Tone",
            description: "Darkens the repeats below the middle and thins them above it, more on each pass.",
            min: -1.0,
            max: 1.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .centred(&super::TONE_WORDS)
        .smooth(0.01),
        percent(
            "wobble",
            "Wobble",
            "How much the speed drifts, bending the repeats' pitch.",
            0.3,
            0.01,
        )
        .shown_when("mode", WOBBLES),
        percent(
            "diffusion",
            "Diffusion",
            "How much each pass smears the repeats.",
            0.6,
            0.01,
        )
        .shown_when("mode", DIFFUSES),
        choice(
            "change",
            "Change",
            "How the echoes move to a new time: a crossfade, or a glide that bends the pitch.",
            &["Fade", "Glide"],
            0.0,
        )
        .shown_when("mode", CHANGES),
        choice(
            "interval",
            "Interval",
            "How far each repeat moves in pitch: an octave up, a fifth up, or an octave down.",
            INTERVALS,
            0.0,
        )
        .shown_when("mode", SHIMMERS),
        ParamSpec {
            name: "taps",
            label: "Taps",
            description: "How many echoes each repeat holds, spaced evenly across the time and each quieter than the last.",
            min: 1.0,
            max: 4.0,
            default: 1.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .shown_when("mode", TAPPED),
        percent(
            "spread",
            "Ping-pong",
            "Sends the repeats from side to side. Full is ping-pong: each repeat on the other side. \
             Off keeps each side echoing into itself. In between, the repeats gather toward the middle.",
            // Full, so a new delay's repeats bounce from side to side (rule 27).
            1.0,
            0.01,
        )
        // The ends are the two settings players use, so they read as words
        // (delay-effect.md, rule 27).
        .reads_zero_as("Off")
        .reads_one_as("Full"),
        ParamSpec {
            name: "mix",
            label: "Mix",
            description: "0 is the sound alone, and 1 is the echoes alone, at equal power.",
            min: 0.0,
            max: 1.0,
            default: 0.3,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .smooth(0.01),
        output_level("The level after the mix.", OUTPUT_TOP, 0.01),
    ],
    role: ModuleRole::Dsp(|config| Box::new(Delay::new(config))),
    panel: Panel::new(26, 11, &[
            Widget::face(0, 0, 26, 5, &face::DELAY_FACE),
            Widget::select(0, 5, "mode"),
            Widget::two_way(6, 5, "time_mode"),
            Widget::select(12, 5, "note").wide(7),
            Widget::two_way(19, 5, "change").wide(7),

            // Change's place: the two never show together (panels.md, A
            // shared place).
            Widget::select(19, 5, "interval").wide(7),
            Widget::knob(0, 8, "time"),

            // A count of things is a Number (module audit, A-30), five
            // units wide, so the knobs after it keep a 2-unit gap. One row
            // down, its box stands level with the knobs' dials and its
            // caption clear of the first row's.
            Widget::number(3, 8, "taps").wide(3),
            Widget::knob(6, 8, "feedback"),
            Widget::knob(9, 8, "tone"),
            Widget::knob(12, 8, "wobble"),
            Widget::knob(12, 8, "diffusion"),
            Widget::knob(15, 8, "spread"),
            Widget::knob(20, 8, "mix"),
            Widget::knob(23, 8, "output"),
        ]),
    displays: &[
        DisplaySpec {
            name: "time_now",
            label: "Echo time",
            description: "The time the echoes are moving to now, after notes, the tempo, and the limits.",
            kind: DisplayKind::Level,
            range: DisplayRange {
                format: kudelma_core::DisplayFormat::Number { decimals: 3 },
                min: 0.0,
                max: MOST_SECONDS as f32,
                unit: "s",
            },
            // Its words go where the value goes, so a sub-patch surface
            // that exposes it reads "held at 16.0 s" too.
            text: Some(readout_text),
        },
        DisplaySpec {
            name: "held",
            label: "Held",
            description: "1 while the time is held at its longest or shortest.",
            kind: DisplayKind::Level,
            range: DisplayRange::UNIT,
            text: None,
        },
    ],
    data: &[],
    roles: &[FillsRole::of(&roles::EFFECT)],
};

/// The parts of one side that hold memory: its buffer, Diffuse's
/// all-passes, and Shimmer's shifters. Copied with `copy_from`, which never
/// allocates.
struct Memory {
    line: DelayLine,
    diffusers: [Allpass; 4],
    /// Shimmer's low-passes and three shifters, Octave up, Fifth up, and
    /// Octave down, each kept warm on its own source in every mode (rules 23
    /// to 25).
    intervals: Intervals,
}

/// The small running state of one side's loop.
#[derive(Clone, Copy)]
struct Side {
    heads: Heads,
    wobble: Wobble,
    tone: Tone,
    /// Tape's colour stage: its saturation and its loss (rules 19 and 20).
    tape: Stage,
    /// Takes the offset out of the loop's input (rule 14).
    dc: DcBlocker,
    /// Analog's two low-pass sections and its 20 Hz high-pass (rule 21).
    chain_filters: [svf::Svf; 2],
    chain_rumble: one_pole::OnePole,
    /// Reverse's 20 Hz high-pass (rule 22).
    reverse_rumble: one_pole::OnePole,
    /// Shimmer's 20 Hz high-pass, its colour stage (rule 24).
    shimmer_rumble: one_pole::OnePole,
    /// Diffuse's all-pass lengths, prime numbers of samples.
    lengths: [usize; 4],
    /// Their sum: how much sooner Diffuse reads.
    chain: f64,
}

/// A frame's settings that both sides share.
#[derive(Clone, Copy)]
struct Frame {
    tone: tone::Coefficients,
    diffusion_gain: f32,
}

/// State for `core.fx.delay`.
struct Delay {
    rate: f64,
    sample_rate: f32,
    memory: [Memory; 2],
    sides: [Side; 2],
    colour: Colour,
    /// Reverse's two heads, the same on both sides (rule 22). They run while
    /// Reverse is heard.
    reverser: Reverser,
    /// The mode playing now, and the one it fades from while a mode change
    /// runs (rule 28).
    modes: Blend,
    /// Shimmer's interval now, and the one it fades from while an interval
    /// change runs (rule 23).
    intervals: Blend,
    /// How much sooner Shimmer's main head reads: the shifters' mean delay,
    /// rounded to a whole sample (rule 23).
    shimmer_shift: f64,
    /// True after a reset: the heads go straight to the first time.
    settle: bool,
    mode_value: f32,
    time_mode: f32,
    time: f32,
    time_note: f32,
    change: f32,
    interval: f32,
    taps: f32,
    feedback: Smoothed,
    tone: Smoothed,
    wobble: Smoothed,
    diffusion: Smoothed,
    spread: Smoothed,
    mix: Smoothed,
    output: MappedKnob,
    /// How much wobble reaches the read, gliding as the tape does.
    wobble_amount: Smoothed,
    last_tone: f32,
    /// Analog's loop cutoff now, in Hz: its filters' settings change only
    /// when the clock moves it by more than 0.1% (rule 21).
    chain_hz: f32,
    tone_coefficients: tone::Coefficients,
    /// The time the echoes are moving to, in seconds, and whether it is held.
    shown_time: f32,
    held: bool,
}

impl Delay {
    const IN: usize = input_index!(DELAY, "in");
    const OUT: usize = output_index!(DELAY, "out");
    const MODE: usize = param_index!(DELAY, "mode");
    const TIME_MODE: usize = param_index!(DELAY, "time_mode");
    const TIME: usize = param_index!(DELAY, "time");
    const TIME_NOTE: usize = param_index!(DELAY, "note");
    const FEEDBACK: usize = param_index!(DELAY, "feedback");
    const TONE: usize = param_index!(DELAY, "tone");
    const WOBBLE: usize = param_index!(DELAY, "wobble");
    const DIFFUSION: usize = param_index!(DELAY, "diffusion");
    const CHANGE: usize = param_index!(DELAY, "change");
    const INTERVAL: usize = param_index!(DELAY, "interval");
    const TAPS: usize = param_index!(DELAY, "taps");
    const SPREAD: usize = param_index!(DELAY, "spread");
    const MIX: usize = param_index!(DELAY, "mix");
    const OUTPUT: usize = param_index!(DELAY, "output");

    /// Allocates both sides' buffers and every mode's state, so nothing is
    /// allocated later (rule 7).
    fn new(config: &ModuleConfig) -> Self {
        let sample_rate = config.sample_rate;
        let rate = f64::from(sample_rate);
        let params = DELAY.params;
        let smoothed =
            |index: usize| Smoothed::new(params[index].default, sample_rate, params[index].options.smooth_seconds);
        let default_delay = (f64::from(params[Self::TIME].default) * rate).round();
        let side = |index: usize| {
            let lengths = time::diffuser_lengths(index, rate);
            Side {
                heads: Heads::new(default_delay, sample_rate),
                wobble: Wobble::new(SEEDS[index], STARTS[index], sample_rate),
                tone: Tone::new(),
                tape: Stage::new(),
                dc: DcBlocker::new(DC_CUTOFF_HZ, sample_rate),
                chain_filters: [svf::Svf::new(); 2],
                chain_rumble: one_pole::OnePole::new(),
                reverse_rumble: one_pole::OnePole::new(),
                shimmer_rumble: one_pole::OnePole::new(),
                lengths,
                chain: lengths.iter().sum::<usize>() as f64,
            }
        };
        let memory = || Memory {
            line: DelayLine::new((MOST_SECONDS + HEADROOM_SECONDS) as f32, sample_rate),
            diffusers: core::array::from_fn(|_| Allpass::new(0.01, sample_rate)),
            intervals: Intervals::new(sample_rate),
        };
        let memory = [memory(), memory()];
        let shimmer_shift = time::shimmer_shift(rate);
        Self {
            rate,
            sample_rate,
            memory,
            sides: [side(0), side(1)],
            colour: Colour::new(sample_rate),
            reverser: Reverser::new(default_delay),
            modes: Blend::new(CLEAN),
            intervals: Blend::new(0),
            shimmer_shift,
            settle: true,
            mode_value: params[Self::MODE].default,
            time_mode: params[Self::TIME_MODE].default,
            time: params[Self::TIME].default,
            time_note: params[Self::TIME_NOTE].default,
            change: params[Self::CHANGE].default,
            interval: params[Self::INTERVAL].default,
            taps: params[Self::TAPS].default,
            feedback: smoothed(Self::FEEDBACK),
            tone: smoothed(Self::TONE),
            wobble: smoothed(Self::WOBBLE),
            diffusion: smoothed(Self::DIFFUSION),
            spread: smoothed(Self::SPREAD),
            mix: smoothed(Self::MIX),
            output: MappedKnob::new(&params[Self::OUTPUT], sample_rate),
            wobble_amount: Smoothed::new(0.0, sample_rate, TAPE_GLIDE_SECONDS as f32),
            last_tone: f32::NAN,
            chain_hz: f32::NAN,
            tone_coefficients: tone::Coefficients::new(0.0, sample_rate),
            shown_time: params[Self::TIME].default,
            held: false,
        }
    }

    /// The mode for a parameter value.
    fn mode_of(value: f32) -> u32 {
        (value.round().max(0.0) as u32).min(MODES.len() as u32 - 1)
    }

    /// The interval for a parameter value: a modulated one rounds to the
    /// nearest choice and is held to the list.
    fn interval_of(value: f32) -> u32 {
        (value.round().max(0.0) as u32).min(INTERVALS.len() as u32 - 1)
    }

    /// True while Reverse is heard: it is the mode, or a blend fades it out.
    /// Its heads run only then, so a change back within 30 ms finds them
    /// where they were (rule 28).
    fn reverse_heard(&self) -> bool {
        self.modes.now() == REVERSE || self.modes.leaving() == Some(REVERSE)
    }

    /// The time the echoes move to, in whole samples, and whether a limit
    /// holds it, from the floors this module keeps ([`time::limit`]).
    fn target(&self, seconds: f64, mode: u32, taps: usize) -> (f64, bool) {
        let floors = time::Floors {
            rate: self.rate,
            chain: self.sides[1].chain,
            shimmer: self.shimmer_shift,
        };
        time::limit(seconds, mode, taps, &floors)
    }

    /// Moves to a new mode: the incoming colour stage is cleared and fades in
    /// over 30 ms (rule 28). A change during a blend goes on from the blend's
    /// level, so it does not step. Leaving Tape or Analog keeps every tap
    /// where its wobble put it, each set of taps by its own offset, and lets
    /// a running fade go on, so the read does not jump. Says whether it did:
    /// the wobble then starts again from 0, on this frame too.
    fn change_mode(&mut self, to: u32, parts: [(f64, f64); 2], amount: f32) -> bool {
        let from = self.modes.now();
        let length = self.sides[0].heads.fade_length();
        // Back to the mode that was fading out, its stage keeps its state, so
        // nothing steps. Any other mode comes in with a cleared stage.
        if self.modes.change(to, length) {
            self.clear_colour(to);
        }
        if !WOBBLES.contains(&from) {
            return false;
        }
        let rate = self.rate;
        for (side, part) in self.sides.iter_mut().zip(parts) {
            side.heads.move_by(|taps| set_offset(from, part, amount, taps, rate));
        }
        self.wobble_amount.reset(0.0);
        true
    }
}

/// How deep the wobble goes for taps whose last is `last` samples away, of
/// `count`: full when the first tap is 30 ms away or more, and less below
/// that, so no tap reads closer than the floor (rules 20 and 26).
fn wobble_depth(last: f64, count: usize, rate: f64) -> f32 {
    ((last / count as f64 / rate) / WOBBLE_FULL_SECONDS).min(1.0) as f32
}

/// How far `mode`'s wobble moves the read, in samples, for this frame's
/// `(wow, flutter)` in seconds and the wobble `amount`: Tape by the wow and
/// the flutter, Analog by half the wow and no flutter (rules 20 and 21).
/// Other modes do not move it.
fn wobble_offset(mode: u32, (wow, flutter): (f64, f64), amount: f64, rate: f64) -> f64 {
    match mode {
        TAPE => (wow + flutter) * amount * rate,
        ANALOG => ANALOG_WOW * wow * amount * rate,
        _ => 0.0,
    }
}

/// The wobble offset of one set of taps: the amount is held at that set's
/// own depth, so while taps fade each set moves by its own first tap's
/// depth, and the change of depth falls inside the fade (rule 26).
fn set_offset(mode: u32, part: (f64, f64), amount: f32, taps: &echo::Taps, rate: f64) -> f64 {
    let depth = wobble_depth(taps.last(), taps.count(), rate);
    wobble_offset(mode, part, f64::from(amount.min(depth)), rate)
}

/// How a mode reads the buffer.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Path {
    /// The main heads, with their taps.
    Heads,
    /// Reverse's two heads (rule 22).
    Reverse,
    /// The main head through Shimmer's shifter (rule 23).
    Shimmer,
}

/// How `mode` reads the buffer. A change between two modes that read the
/// same way needs no blend of reads.
fn path_of(mode: u32) -> Path {
    match mode {
        REVERSE => Path::Reverse,
        SHIMMER => Path::Shimmer,
        _ => Path::Heads,
    }
}

/// A feedback product below this is 0, so a fading tail never ends in
/// denormals (rule 16).
const FLUSH: f32 = 1e-20;

impl Module for Delay {
    /// Takes over another Delay's buffers and every running state (rule 30).
    /// The buffers are copied into this one's, so nothing is allocated.
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        let Some(other) = other.as_any().downcast_ref::<Self>() else {
            return false;
        };
        if self.rate != other.rate {
            return false;
        }
        for (mine, theirs) in self.memory.iter_mut().zip(&other.memory) {
            if !mine.line.copy_from(&theirs.line) {
                return false;
            }
            for (a, b) in mine.diffusers.iter_mut().zip(&theirs.diffusers) {
                if !a.copy_from(b) {
                    return false;
                }
            }
            if !mine.intervals.copy_from(&theirs.intervals) {
                return false;
            }
        }
        self.sides = other.sides;
        self.modes = other.modes;
        self.intervals = other.intervals;
        self.settle = other.settle;
        self.feedback = other.feedback;
        self.tone = other.tone;
        self.wobble = other.wobble;
        self.diffusion = other.diffusion;
        self.spread = other.spread;
        self.mix = other.mix;
        self.output = other.output;
        self.wobble_amount = other.wobble_amount;
        self.shown_time = other.shown_time;
        self.held = other.held;
        self.colour = other.colour;
        self.reverser = other.reverser;
        self.chain_hz = other.chain_hz;
        true
    }

    fn process(&mut self, ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let (mode_p, time_mode_p, time_p, note_p, change_p) = (
            io.param(Self::MODE),
            io.param(Self::TIME_MODE),
            io.param(Self::TIME),
            io.param(Self::TIME_NOTE),
            io.param(Self::CHANGE),
        );
        let (feedback_p, tone_p, wobble_p, diffusion_p) = (
            io.param(Self::FEEDBACK),
            io.param(Self::TONE),
            io.param(Self::WOBBLE),
            io.param(Self::DIFFUSION),
        );
        let (spread_p, mix_p, output_p) = (io.param(Self::SPREAD), io.param(Self::MIX), io.param(Self::OUTPUT));
        let (taps_p, interval_p) = (io.param(Self::TAPS), io.param(Self::INTERVAL));
        let transport = ctx.transport();
        let tempo = kudelma_core::Tempo {
            bpm: transport.tempo(),
            quarters_per_bar: transport.quarters_per_bar(),
        };
        let [left_in, right_in] = io.stereo_input(Self::IN);
        let frames = left_in.len();
        let [left_out, right_out] = io.stereo_output(Self::OUT);
        let most_read = (MOST_SECONDS + HEADROOM_SECONDS) * self.rate;
        for i in 0..frames {
            // Settings for this frame.
            let mode = Self::mode_of(mode_p.at_or(i, self.mode_value));
            // The time comes from the face's own function (module-faces.md,
            // The taps face).
            let settings = time::Settings {
                mode,
                in_notes: time_mode_p.at_or(i, self.time_mode) >= 0.5,
                time: time_p.at_or(i, self.time),
                note: note_p.at_or(i, self.time_note),
                taps: taps_p.at_or(i, self.taps),
            };
            let seconds = settings.seconds(tempo);
            // Only the modes that show Change take it, so a Glide left set
            // never reaches Reverse (rule 11).
            let glide = CHANGES.contains(&mode) && change_p.at_or(i, self.change) >= 0.5;
            let taps = settings.taps();
            let feedback = feedback_p.at_or(i, self.feedback.tick()).clamp(0.0, 1.0);
            let tone = tone_p.at_or(i, self.tone.tick()).clamp(-1.0, 1.0);
            let wobble = wobble_p.at_or(i, self.wobble.tick()).clamp(0.0, 1.0);
            let diffusion = diffusion_p.at_or(i, self.diffusion.tick()).clamp(0.0, 1.0);
            let spread = spread_p.at_or(i, self.spread.tick()).clamp(0.0, 1.0);
            let mix = mix_p.at_or(i, self.mix.tick()).clamp(0.0, 1.0);
            let gain = output_p.at_or(i, self.output.tick());

            // The time the heads move to.
            let (total, held) = self.target(seconds, mode, taps);

            // The wobble reaches full depth when the first tap is 30 ms away
            // (rules 20 and 26). Its amount glides over 250 ms toward the
            // depth of the taps the heads move to, and on the frame the heads
            // settle it starts there. Each set of taps then holds it at its
            // own depth.
            let depth = if self.settle {
                wobble_depth(total, taps, self.rate)
            } else {
                let to = self.sides[0].heads.moving_to();
                wobble_depth(to.last(), to.count(), self.rate)
            };
            let wanted = if WOBBLES.contains(&mode) { wobble * depth } else { 0.0 };
            if self.settle {
                self.wobble_amount.reset(wanted);
            } else {
                self.wobble_amount.set_target(wanted);
            }
            // Each side's wobble moves on every frame, so it is the same at
            // any block size.
            let parts = [self.sides[0].wobble.tick_parts(), self.sides[1].wobble.tick_parts()];
            let mut amount = self.wobble_amount.tick();
            let reversing = self.reverse_heard();
            if mode != self.modes.now() && self.change_mode(mode, parts, amount) {
                // The taps now sit where the old mode's wobble put them.
                amount = 0.0;
            }
            // Reverse's heads start only from silence: on entry from no
            // share, or on the frame the heads settle after a load or a
            // reset (rule 22).
            if mode == REVERSE && (self.settle || !reversing) {
                self.reverser.start(self.target(seconds, REVERSE, 1).0);
            }
            self.follow_the_clock(total);
            let colour = self.colour;
            if tone != self.last_tone {
                self.last_tone = tone;
                self.tone_coefficients = tone::Coefficients::new(tone, self.sample_rate);
            }
            let frame = Frame {
                tone: self.tone_coefficients,
                diffusion_gain: MOST_DIFFUSION * diffusion,
            };

            // How the heads move to the time.
            self.shown_time = (total / self.rate) as f32;
            self.held = held;
            // A change of where the heads read, such as Diffuse's shorter
            // read, is a fade whatever this says (rule 28).
            let how = if mode == TAPE {
                Move::Glide(TAPE_GLIDE_SECONDS)
            } else if mode == ANALOG || glide {
                Move::Glide(GLIDE_SECONDS)
            } else {
                Move::Fade
            };

            // The blend between the mode and the one it leaves, with the
            // incoming mode's share.
            let length = self.sides[0].heads.fade_length();
            let fading = self.modes.level(length);
            // An interval change crossfades the warm shifters' outputs, by
            // the mode blend's rules (rule 23).
            self.intervals
                .change(Self::interval_of(interval_p.at_or(i, self.interval)), length);
            let (interval, shifting) = (self.intervals.now() as usize, self.intervals.level(length));
            let shimmer_shift = self.shimmer_shift;
            // Reverse's heads, one frame on, while Reverse is heard.
            let reversed = self
                .reverse_heard()
                .then(|| self.reverser.tick(self.target(seconds, REVERSE, 1).0));

            // Read both sides before either writes. The wet signal is every
            // tap at its level; the loop takes the last tap at full level
            // (rule 26).
            let mut wet = [0.0f32; 2];
            let mut last = [0.0f32; 2];
            for s in 0..2 {
                let side = &mut self.sides[s];
                let target = Target {
                    time: total,
                    taps,
                    shift: match mode {
                        DIFFUSE => side.chain,
                        SHIMMER => shimmer_shift,
                        _ => 0.0,
                    },
                };
                if self.settle {
                    side.heads.settle(target);
                }
                let now = side.heads.tick(target, how);
                let memory = &mut self.memory[s];
                let line = &memory.line;
                let (part, rate) = (parts[s], self.rate);
                let play = |taps: &echo::Taps| {
                    let offset = set_offset(mode, part, amount, taps, rate);
                    let read = |delay: f64| line.read((delay + offset).clamp(2.0, most_read));
                    let count = taps.count();
                    // -0.0 adds nothing, even to -0.0, so one tap is its read.
                    let mut sum = -0.0;
                    let mut fed = 0.0;
                    for (k, &delay) in taps.used().iter().enumerate() {
                        fed = read(delay);
                        sum += (count - k) as f32 / count as f32 * fed;
                    }
                    (sum, fed)
                };
                let heads_read = if now.level == 0.0 {
                    play(&now.old)
                } else {
                    let ((old, old_last), (new, new_last)) = (play(&now.old), play(&now.new));
                    (
                        old + now.level * (new - old),
                        old_last + now.level * (new_last - old_last),
                    )
                };
                // Reverse's read: both heads at their levels, one tap, so the
                // wet signal is also the repeat.
                let reverse_read = reversed.map(|now| {
                    let x = now.levels[0] * line.read(now.delays[0]) + now.levels[1] * line.read(now.delays[1]);
                    (x, x)
                });
                // Shimmer's shifters, warm in every mode, on the last tap the
                // main heads read (rules 23 and 24).
                let shifted = memory.intervals.tick(heads_read.1);
                // Shimmer's read: the shifter for the interval, one tap, so
                // the wet signal is also the repeat.
                let shimmer_read = {
                    let new = shifted[interval];
                    let x = match shifting {
                        Some((from, level)) => {
                            let old = shifted[from as usize];
                            old + level * (new - old)
                        }
                        None => new,
                    };
                    (x, x)
                };
                let read = |path: Path| match (path, reverse_read) {
                    (Path::Reverse, Some(read)) => read,
                    (Path::Shimmer, _) => shimmer_read,
                    _ => heads_read,
                };
                // A change between modes that read another way crossfades the
                // two reads with shares that sum to 1, the colour blend's law
                // (rule 28).
                (wet[s], last[s]) = match fading {
                    Some((from, level)) if path_of(from) != path_of(mode) => {
                        let ((new, new_last), (old, old_last)) = (read(path_of(mode)), read(path_of(from)));
                        (old + level * (new - old), old_last + level * (new_last - old_last))
                    }
                    _ => read(path_of(mode)),
                };
            }
            self.settle = false;
            // The loop's input and the crossed repeats (rule 27).
            let x = [kudelma_dsp::guard(left_in[i]), kudelma_dsp::guard(right_in[i])];
            // The loop takes the input with its offset removed (rule 14).
            let ac = [self.sides[0].dc.tick(x[0]), self.sides[1].dc.tick(x[1])];
            let input = [
                (1.0 - spread) * ac[0] + spread * (ac[0] + ac[1]) * 0.5,
                (1.0 - spread) * ac[1],
            ];
            let crossed = [
                (1.0 - spread) * last[0] + spread * last[1],
                (1.0 - spread) * last[1] + spread * last[0],
            ];
            for s in 0..2 {
                let mut back = feedback * crossed[s];
                if back.abs() < FLUSH {
                    back = 0.0;
                }
                let pre = input[s] + back;
                let (side, memory) = (&mut self.sides[s], &mut self.memory[s]);
                // During a blend each stage takes the square root of its share
                // on its input and again on its output (rule 28). A cleared
                // stage so starts from silence, never at full level; a stage
                // going out is silent on its last frame, ringing or not; and a
                // blend that turns or goes on has no step. A linear stage
                // passes its share in all, so Clean stays exact.
                let coloured = match fading {
                    Some((from, level)) => {
                        let (into, out_of) = (level.sqrt(), (1.0 - level).sqrt());
                        into * Self::colour(colour, side, memory, mode, into * pre, &frame)
                            + out_of * Self::colour(colour, side, memory, from, out_of * pre, &frame)
                    }
                    None => Self::colour(colour, side, memory, mode, pre, &frame),
                };
                // Tone: exactly the input at 0, blended in over the first 5%.
                let toned = side.tone.tick(coloured, frame.tone);
                let written = echo::soft_limit(toned);
                memory.line.write(if written.is_finite() { written } else { 0.0 });
            }
            self.modes.advance(length);
            self.intervals.advance(length);

            // Equal power, exact at both ends (rule 2).
            let dry_gain = ((1.0 - mix) * core::f32::consts::FRAC_PI_2).sin();
            let wet_gain = (mix * core::f32::consts::FRAC_PI_2).sin();
            left_out[i] = gain * (dry_gain * x[0] + wet_gain * wet[0]);
            right_out[i] = gain * (dry_gain * x[1] + wet_gain * wet[1]);
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        match index {
            Self::MODE => self.mode_value = value,
            Self::TIME_MODE => self.time_mode = value,
            Self::TIME => self.time = value,
            Self::TIME_NOTE => self.time_note = value,
            Self::CHANGE => self.change = value,
            Self::INTERVAL => self.interval = value,
            Self::TAPS => self.taps = value,
            Self::FEEDBACK => self.feedback.set_target(value),
            Self::TONE => self.tone.set_target(value),
            Self::WOBBLE => self.wobble.set_target(value),
            Self::DIFFUSION => self.diffusion.set_target(value),
            Self::SPREAD => self.spread.set_target(value),
            Self::MIX => self.mix.set_target(value),
            Self::OUTPUT => self.output.set_target(value),
            _ => {}
        }
    }

    fn param_glide(&self, index: usize) -> Option<f32> {
        match index {
            Self::FEEDBACK => self.feedback.gliding(),
            Self::TONE => self.tone.gliding(),
            Self::WOBBLE => self.wobble.gliding(),
            Self::DIFFUSION => self.diffusion.gliding(),
            Self::SPREAD => self.spread.gliding(),
            Self::MIX => self.mix.gliding(),
            Self::OUTPUT => self.output.gliding(),
            _ => None,
        }
    }

    /// Clears the buffers, the filters, and the heads, and snaps every
    /// smoother (rule 30). The heads go to the first time on the next frame.
    fn reset(&mut self) {
        for memory in &mut self.memory {
            memory.line.reset();
            memory.diffusers.iter_mut().for_each(Allpass::reset);
            memory.intervals.reset();
        }
        for side in &mut self.sides {
            side.wobble.reset();
            side.tone.reset();
            side.tape.reset();
            side.dc.reset();
            side.chain_filters.iter_mut().for_each(svf::Svf::reset);
            side.chain_rumble.reset();
            side.reverse_rumble.reset();
            side.shimmer_rumble.reset();
        }
        self.modes = Blend::new(Self::mode_of(self.mode_value));
        self.intervals = Blend::new(Self::interval_of(self.interval));
        self.chain_hz = f32::NAN;
        self.settle = true;
        for smoothed in [
            &mut self.feedback,
            &mut self.tone,
            &mut self.wobble,
            &mut self.diffusion,
            &mut self.spread,
            &mut self.mix,
        ] {
            smoothed.reset(smoothed.target());
        }
        self.output.settle();
        // The first frame sets the wobble's amount for the time it settles on.
        self.wobble_amount.reset(0.0);
    }

    fn displays(&self, values: &mut [f32]) {
        values[0] = self.shown_time;
        values[1] = if self.held { 1.0 } else { 0.0 };
    }
}

mod colour;
mod face;
mod text;
mod time;

#[cfg(test)]
mod tests;
