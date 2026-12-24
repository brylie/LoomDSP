//! Reverb (MT-FX-01): places a sound in a space, a small room, a large hall,
//! a bright, dense plate, a slowly drifting cloud, a bouncing spring, or a
//! hall whose tail climbs in pitch.
//!
//! Spec: `docs/design/reverb.md`. Explainer:
//! `docs/learn/echoes-and-reverberation.md`. The network's parts are plain
//! algorithms in [`kudelma_dsp::reverb`].
//!
//! Each side's input is guarded and written into its pre-delay line. The
//! early reflections are taps on that line after the pre-delay, and the
//! pre-delayed input, scaled by 1/32 and AC-coupled, passes four all-passes
//! into the network. In Cloud, each of the network's lines also has an
//! all-pass in its loop. The wet signal is the early part plus the network's
//! late part, mixed with the dry signal at equal power. Spring is no network:
//! the pre-delayed input feeds the spring's two loops per side instead
//! ([`kudelma_dsp::reverb::spring`], rule 17). The two structures blend over
//! 50 ms when the mode changes between them (rule 14). Shimmer is Hall with
//! a path that takes each side's late part, shifts it by an interval, and
//! feeds it back into that side's network input ([`Intervals`], rule 18).

use crate::fx::blend::Blend;
use crate::fx::{OUTPUT_TOP, output_level};
use crate::mix::stereo_port;
use crate::time::MappedKnob;
use face::{EDGE, Edge, REVERB_FACE};
use interval_fade::IntervalFade;
use kudelma_core::safety::DC_CUTOFF_HZ;
use kudelma_core::signal::hold_finite;
use kudelma_core::{
    Channels, DisplayFormat, DisplayKind, DisplayRange, DisplaySpec, FillsRole, Module, ModuleConfig, ModuleDescriptor,
    ModuleRole, Panel, ParamOptions, ParamSpec, PortIo, ProcessContext, Widget, input_index, output_index, param_index,
    roles,
};
use kudelma_dsp::delay::DelayLine;
use kudelma_dsp::filter::dc_blocker::DcBlocker;
use kudelma_dsp::filter::one_pole;
use kudelma_dsp::filter::svf::Coefficients;
use kudelma_dsp::pitch_shift::{Intervals, WINDOW_SECONDS};
use kudelma_dsp::reverb::spring::{Spring, SpringSettings};
use kudelma_dsp::reverb::{
    Absorber, BUTTERWORTH, Diffuser, EarlyReflections, Fdn, INPUT_GAIN, LINES, PrimeTable, STAGES, Settings, Taps,
    geometric,
};
use kudelma_dsp::slew::Slew;
use kudelma_rt::Smoothed;

/// The modes. A patch names its mode, and the numbers below are the places here
/// (rule 9).
const MODES: &[&str] = &["Room", "Hall", "Plate", "Cloud", "Spring", "Shimmer"];
/// Hall, the default.
const HALL: f32 = 1.0;
/// Hall's place in [`SHAPES`], whose numbers Shimmer shares (rule 9).
const HALL_SHAPE: usize = 1;
/// Cloud, the one mode with all-passes in its lines (rule 10).
const CLOUD: u32 = 3;
/// Spring, the one mode with no network (rule 17).
const SPRING: u32 = 4;
/// Shimmer: Hall plus a shifted path fed back (rule 18).
const SHIMMER: u32 = 5;
/// The modes that run on the network, and show Diffusion.
const NETWORK_MODES: &[u32] = &[0, 1, 2, 3, 5];
/// The modes that show Interval and Shimmer.
const SHIMMER_MODES: &[u32] = &[5];
/// Shimmer's intervals, in the order of their ratios: the Delay's list
/// (rule 18).
const INTERVALS: &[&str] = &["Octave up", "Fifth up", "Octave down"];
/// Shimmer's path high-pass, in Hz (rule 18).
const SHIMMER_HIGH_PASS_HZ: f32 = 150.0;
/// The path gain's top (rule 18).
const MOST_PATH_GAIN: f32 = 0.5;
/// How long an interval change crossfades the shifters' outputs, in
/// seconds: the Delay's (rule 18).
const INTERVAL_FADE_SECONDS: f64 = 0.03;
/// Below this, a value in Shimmer's path is flushed to 0, as the network
/// flushes what it writes, so the path never holds a subnormal (rule 16).
const PATH_FLUSH: f32 = 1e-20;
/// How long a side's path input must be exactly 0 before its shifters are
/// cleared: twice their window, so all they still hold is what the
/// low-passes made from silence, far below [`PATH_FLUSH`] (rule 16).
const QUIET_SECONDS: f32 = 2.0 * WINDOW_SECONDS;

/// `x`, or 0 when it is below [`PATH_FLUSH`].
fn flushed(x: f32) -> f32 {
    if x.abs() < PATH_FLUSH { 0.0 } else { x }
}
/// The structure blend's two choices: the network, or the spring (rule 14).
const NETWORK: u32 = 0;
const SPRING_STRUCTURE: u32 = 1;
/// The spring's low loop round trip at full size, in seconds: 20 to 80 ms
/// over size, by the taps' scale `0.25 + 0.75 × size` (rule 17).
const SPRING_ROUND_TRIP: f64 = 0.080;
/// The high loop's round trip, as a share of the low loop's (rule 17).
const SPRING_HIGH_SHARE: f64 = 0.71;
/// The spring's modulation peak at 100%, in seconds (rule 17).
const SPRING_DEPTH: f64 = 0.0005;
/// The spring's damping low-pass at damping 0, in Hz, and the factor it
/// falls by at damping 100% (rule 17).
const SPRING_DAMPING_HZ: f32 = 8000.0;
const SPRING_DAMPING_FALL: f32 = 0.25;
/// The left side's seeds for the low and the high loop's drift. The right
/// side's are the left's plus [`RIGHT_SEED`] (rules 17 and 19).
const SPRING_SEEDS: [u32; 2] = [0x5350_5249, 0x4E47_4844];

/// One mode's numbers (rule 9). Times are in seconds at full size.
struct Shape {
    /// The shortest and the longest line.
    lines: (f64, f64),
    /// The input all-passes' lengths, the left side's. The right side's are
    /// 7% longer (rule 6).
    diffusers: [f64; STAGES],
    /// How many early taps, and the span they cover.
    taps: (usize, f64, f64),
    /// The lowest and the highest modulation rate, in Hz.
    rates: (f64, f64),
    /// The modulation's peak at 100%.
    depth: f64,
    /// The shortest and the longest all-pass in the lines, or none (rule 10).
    inline: Option<(f64, f64)>,
}

/// Room, Hall, Plate, and Cloud, the network's modes, by mode number
/// (rule 9).
const SHAPES: [Shape; 4] = [
    Shape {
        lines: (0.009, 0.031),
        diffusers: [0.0013, 0.0021, 0.0033, 0.0053],
        taps: (8, 0.002, 0.035),
        rates: (0.3, 1.3),
        depth: 0.0005,
        inline: None,
    },
    Shape {
        lines: (0.040, 0.120),
        diffusers: [0.0013, 0.0021, 0.0033, 0.0053],
        taps: (12, 0.008, 0.080),
        rates: (0.3, 1.3),
        depth: 0.0005,
        inline: None,
    },
    Shape {
        lines: (0.007, 0.048),
        diffusers: [0.0017, 0.0029, 0.0047, 0.0071],
        taps: (0, 0.0, 0.0),
        rates: (0.3, 1.3),
        depth: 0.0005,
        inline: None,
    },
    Shape {
        lines: (0.060, 0.180),
        diffusers: [0.005, 0.008, 0.013, 0.021],
        taps: (0, 0.0, 0.0),
        rates: (0.1, 0.5),
        depth: 0.001,
        inline: Some((0.003, 0.011)),
    },
];

/// The left side's tap seeds, one per mode. The right side's is the left's
/// plus [`RIGHT_SEED`] (rule 19).
const TAP_SEEDS: [u32; 4] = [0x524F_4F4D, 0x4841_4C4C, 0x504C_4154, 0x434C_4F55];
/// What the right side adds to a seed (rule 19).
const RIGHT_SEED: u32 = 0x9E37_79B9;
/// How much longer the right side's input all-passes are (rule 6).
const RIGHT_LONGER: f64 = 1.07;
/// The longest pre-delay, in seconds.
const MOST_PREDELAY: f32 = 0.25;
/// How fast the pre-delay's read point may move, in seconds of delay per
/// second: 0.5 ms per ms. The time mapping goes from 0 straight to 1 ms, and
/// an assignment can cross that step, so the read point moves at this rate
/// instead of jumping, and a change never clicks. Below 1 ms per ms, the read
/// point never stands still while the time rises: it moves at least half a
/// sample per frame, so the tail never takes one held sample as its input
/// (reverb.md, Parameters).
const PREDELAY_RATE: f32 = 0.5;
/// The time constant of each of the two one-poles in series that glide the
/// lengths on a size or mode change, in seconds (rules 13 and 14). Two in
/// series start from rest, so the pitch never steps, and settle to within 1%
/// in about 0.93 s, as one pole of 200 ms does.
const GLIDE_SECONDS: f64 = 0.14;
/// A gliding length closer than this to its target, in samples, snaps to it
/// (rule 13).
const SNAP: f64 = 1e-6;
/// The crossfade of the stages that come and go on a mode change, the early
/// reflections and Cloud's all-passes in the lines, in seconds (rule 14).
const STAGE_FADE_SECONDS: f64 = 0.05;
/// The all-passes in Cloud's lines take this times diffusion as their gain
/// (rule 10).
const INLINE_GAIN: f32 = 0.5;
/// The early part's level in the wet signal (rule 8).
const EARLY_LEVEL: f32 = 0.5;
/// The input all-passes' gain at full diffusion (rule 6).
const MOST_DIFFUSER_GAIN: f32 = 0.7;
/// Room for a line's read past its longest prime target, in samples.
const LINE_MARGIN: usize = 16;

/// A share from 0 to 1, shown as a percent, smoothed over `smooth` seconds.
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

/// `core.fx.reverb`: the reverb.
pub static REVERB: ModuleDescriptor = ModuleDescriptor {
    id: "core.fx.reverb",
    version: 2,
    name: "Reverb",
    category: "Effect",
    family: kudelma_core::Family::FiltersAndEffects,
    description: "Places a sound in a space: a small room, a large hall, a bright, dense plate, a slowly drifting cloud, a bouncing spring, or a hall whose tail climbs in pitch.",
    inputs: &[stereo_port(
        "in",
        "In",
        "The sound to place in the space.",
        Channels::Stereo,
    )],
    outputs: &[stereo_port(
        "out",
        "Out",
        "The sound and its reverb, mixed.",
        Channels::Stereo,
    )],
    params: &[
        ParamSpec {
            name: "mode",
            label: "Mode",
            description: "The character of the reverb.",
            min: 0.0,
            max: (MODES.len() - 1) as f32,
            default: HALL,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(MODES),
        ParamSpec {
            name: "size",
            label: "Size",
            description: "How large the space is; while you move it, the tail bends a little in pitch.",
            min: 0.0,
            max: 1.0,
            default: 0.7,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .percent(),
        ParamSpec {
            name: "decay",
            label: "Decay",
            description: "How long the tail lasts: the time for low sounds to fall by 60 dB.",
            min: 0.1,
            max: 60.0,
            default: 2.8,
            unit: "s",
            options: ParamOptions::DEFAULT,
        }
        .logarithmic()
        .smooth(0.05),
        ParamSpec {
            name: "pre_delay",
            label: "Pre-delay",
            description: "The gap between the sound and the start of its reverb.",
            min: 0.0,
            max: MOST_PREDELAY,
            default: 0.02,
            unit: "s",
            options: ParamOptions::DEFAULT,
        }
        .time()
        .smooth(0.05),
        percent(
            "diffusion",
            "Diffusion",
            "How much sharp attacks are smeared into a smooth, dense wash.",
            0.7,
            0.01,
        )
        .shown_when("mode", NETWORK_MODES),
        percent(
            "damping",
            "Damping",
            "How much faster high sounds fade than low ones.",
            0.4,
            0.01,
        ),
        percent(
            "modulation",
            "Modulation",
            "How much the space slowly moves, which breaks up ringing tones.",
            0.25,
            0.01,
        ),
        ParamSpec {
            name: "interval",
            label: "Interval",
            description: "How far the tail moves in pitch on each pass: an octave up, a fifth up, or an octave down.",
            min: 0.0,
            max: (INTERVALS.len() - 1) as f32,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(INTERVALS)
        .shown_when("mode", SHIMMER_MODES),
        percent(
            "shimmer",
            "Shimmer",
            "How much of the tail is moved in pitch and fed back.",
            0.3,
            0.01,
        )
        .shown_when("mode", SHIMMER_MODES),
        ParamSpec {
            name: "mix",
            label: "Mix",
            description: "0 is the sound alone, and 1 is the reverb alone, at equal power.",
            min: 0.0,
            max: 1.0,
            default: 0.25,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .smooth(0.01),
        output_level("The level after the mix.", OUTPUT_TOP, 0.01),
    ],
    role: ModuleRole::Dsp(|config| Box::new(Reverb::new(config))),
    // The face across the top, the mode at its top left and Interval at its
    // top right in its title band. Then two rows: Space (Size, Decay,
    // Pre-delay, Diffusion) and Sound (Damping, Mod, Shimmer, Mix, Output).
    // A hidden knob's row closes up and is centred again, so Spring's Space
    // row and every mode's Sound row but Shimmer's hold four (reverb.md,
    // Panel). The Tab order is the mode, the face, then Interval.
    panel: Panel::new(
        20,
        16,
        &[
            Widget::face(0, 0, 20, 7, &REVERB_FACE),
            Widget::select(0, 7, "mode").wide(6),
            Widget::select(13, 7, "interval").wide(7),
            Widget::knob(2, 10, "size"),
            Widget::knob(6, 10, "decay"),
            Widget::knob(10, 10, "pre_delay"),
            Widget::knob(14, 10, "diffusion"),
            Widget::knob(0, 13, "damping"),
            Widget::knob(4, 13, "modulation").captioned("Mod"),
            Widget::knob(8, 13, "shimmer"),
            Widget::knob(12, 13, "mix"),
            Widget::knob(16, 13, "output"),
        ],
    ),
    displays: &[
        DisplaySpec {
            name: "time_now",
            label: "Decay time now",
            description: "The decay the reverb plays now, after its glide and any modulation.",
            kind: DisplayKind::Level,
            range: DisplayRange {
                format: DisplayFormat::Number { decimals: 2 },
                min: 0.1,
                max: 60.0,
                unit: "s",
            },
            text: None,
        },
        DisplaySpec {
            name: EDGE,
            label: "Tail edge",
            description: "Where the bright edge runs down the tail while sound comes in: 0 while none runs, else the share of the decay it has run.",
            kind: DisplayKind::Level,
            range: DisplayRange::UNIT,
            text: None,
        },
    ],
    data: &[],
    roles: &[FillsRole::of(&roles::EFFECT)],
};

/// What holds memory: each side's pre-delay line, which the early taps also
/// read, each side's diffuser, the network, the spring, and each side's
/// Shimmer shifters. Copied with `copy_from`, which never allocates.
struct Memory {
    lines: [DelayLine; 2],
    diffusers: [Diffuser; 2],
    fdn: Fdn,
    spring: Spring,
    intervals: [Intervals; 2],
}

/// The small running state, copied whole by `copy_state_from`.
#[derive(Clone, Copy)]
struct State {
    /// True until the first frame after `new` or `reset`, which puts every
    /// glide on its target.
    settle: bool,
    /// The mode playing now.
    mode: u32,
    /// The blend from one mode's stages to another's: its early taps, and
    /// Cloud's all-passes in the lines (rule 14).
    blend: Blend,
    /// The blend between the two structures, the network and the spring.
    /// Its own, so a third mode during a blend turns it round instead of
    /// dropping a structure (rule 14).
    structure: Blend,
    /// The share of Cloud's all-passes in the lines that the absorption was
    /// worked out for.
    last_inline_share: f32,
    /// The size the targets were worked out for, or NaN to work them out.
    size: f32,
    /// Each line's prime target and gliding length, in samples.
    line_targets: [f64; LINES],
    lines_now: [f64; LINES],
    /// The first of the two one-poles each gliding value runs through.
    lines_mid: [f64; LINES],
    /// Each side's input all-pass targets and gliding lengths, in samples.
    diffuser_targets: [[f64; STAGES]; 2],
    diffusers_now: [[f64; STAGES]; 2],
    diffusers_mid: [[f64; STAGES]; 2],
    /// Cloud's all-passes in the lines: their prime targets and gliding
    /// lengths, in samples (rules 10 and 13).
    inline_targets: [f64; LINES],
    inline_now: [f64; LINES],
    inline_mid: [f64; LINES],
    /// The early taps' scale, `0.25 + 0.75 × size`, and where it has got to.
    scale_target: f64,
    scale_now: f64,
    scale_mid: f64,
    /// The mode's modulation peak, in seconds, and where it has got to.
    depth_target: f64,
    depth_now: f64,
    depth_mid: f64,
    /// Each network mode's early reflections, for each side, at the scale
    /// now. Spring has none.
    reflections: [[EarlyReflections; 2]; SHAPES.len()],
    /// What the network reads and how it filters.
    settings: Settings,
    /// The decay and damping the absorption was worked out for.
    last_decay: f32,
    last_damping: f32,
    /// Each side's DC blocker on the network's input (rule 5).
    dc: [DcBlocker; 2],
    /// What the spring reads and how it filters.
    spring: SpringSettings,
    /// The decay and the taps' scale the spring's gains were worked out
    /// for, and the damping its low-pass was.
    spring_decay: f32,
    spring_scale: f64,
    spring_damping: f32,
    /// Shimmer's interval now, and the weights it fades from while an
    /// interval change runs (rule 18).
    intervals: IntervalFade,
    /// The frames each side's path input has been exactly 0, up to the
    /// count that clears its shifters (rule 16).
    quiet: [u32; 2],
    /// True while Shimmer's path holds a tail: from its first frame with a
    /// share above 0 until it is cleared, once its share is back at 0.
    path_live: bool,
    /// Each side's path high-pass at 150 Hz (rule 18).
    path_high_pass: [one_pole::OnePole; 2],
    /// What each side's path gave on the last frame, added to that side's
    /// network input on this one.
    returned: [f32; 2],
    mode_value: f32,
    size_value: f32,
    decay: MappedKnob,
    /// Glides in the knob's position, as the engine does, because the time
    /// mapping is logarithmic above 1 ms (modulation.md, rule 9).
    predelay: MappedKnob,
    /// The pre-delay the line reads at: the knob's or the fill's, moved at
    /// [`PREDELAY_RATE`] at most, so a step never jumps the read point.
    predelay_read: Slew,
    diffusion: Smoothed,
    damping: Smoothed,
    modulation: Smoothed,
    interval_value: f32,
    shimmer: Smoothed,
    mix: Smoothed,
    output: MappedKnob,
    /// The decay played on the last frame, for the face's band.
    decay_now: f32,
    /// Where the face's bright edge runs down the tail.
    edge: Edge,
}

/// Runtime state for `core.fx.reverb`.
pub(crate) struct Reverb {
    rate: f64,
    /// The coefficient of each of the glide's two one-poles.
    glide: f64,
    /// The crossfade of the stages that come and go, in frames.
    stage_frames: u32,
    /// The crossfade of an interval change, in frames.
    interval_frames: u32,
    /// [`QUIET_SECONDS`] in frames.
    quiet_frames: u32,
    /// Shimmer's path high-pass.
    path_high_pass: one_pole::Coefficients,
    primes: PrimeTable,
    absorber: Absorber,
    memory: Memory,
    state: State,
}

impl State {
    /// Keeps what the face shows up to date for one frame: the decay played
    /// now, and the edge running down the tail at the decay's pace while
    /// sound comes in, from input `x` at `rate` frames a second (reverb.md,
    /// The running edge). Arithmetic only, for the audio thread.
    fn follow_face(&mut self, decay: f32, x: [f32; 2], rate: f64) {
        self.decay_now = decay;
        self.edge
            .tick(x[0].abs().max(x[1].abs()), 1.0 / (f64::from(decay) * rate));
    }
}

impl Reverb {
    const IN: usize = input_index!(REVERB, "in");
    const OUT: usize = output_index!(REVERB, "out");
    const MODE: usize = param_index!(REVERB, "mode");
    const SIZE: usize = param_index!(REVERB, "size");
    const DECAY: usize = param_index!(REVERB, "decay");
    const PREDELAY: usize = param_index!(REVERB, "pre_delay");
    const DIFFUSION: usize = param_index!(REVERB, "diffusion");
    const DAMPING: usize = param_index!(REVERB, "damping");
    const MODULATION: usize = param_index!(REVERB, "modulation");
    const INTERVAL: usize = param_index!(REVERB, "interval");
    const SHIMMER: usize = param_index!(REVERB, "shimmer");
    const MIX: usize = param_index!(REVERB, "mix");
    const OUTPUT: usize = param_index!(REVERB, "output");

    /// Allocates every line for its longest length in any mode, so nothing
    /// is allocated later (rule 22).
    fn new(config: &ModuleConfig) -> Self {
        let sample_rate = config.sample_rate;
        let rate = f64::from(sample_rate);
        let params = REVERB.params;
        let longest_line = SHAPES.iter().map(|shape| shape.lines.1).fold(0.0, f64::max);
        let longest_diffuser = SHAPES.iter().flat_map(|shape| shape.diffusers).fold(0.0, f64::max);
        let primes = PrimeTable::new((longest_line.max(longest_diffuser * RIGHT_LONGER) * rate).ceil() as usize + 1024);
        // Each line and stage is sized from its prime target at full size in
        // the mode that needs most, plus the modulation's peak (rule 22).
        let most_depth = SHAPES.iter().map(|shape| shape.depth).fold(0.0, f64::max);
        let depth_samples = (most_depth * rate).ceil() as usize;
        let mut longest = [0; LINES];
        let mut longest_inline = [2; LINES];
        let mut stages = [0; STAGES];
        for shape in &SHAPES {
            let full = primes.distinct(&geometric(shape.lines.0 * rate, shape.lines.1 * rate), &[]);
            for (most, length) in longest.iter_mut().zip(full) {
                *most = (*most).max(length + depth_samples + LINE_MARGIN);
            }
            // A taken prime can push an all-pass a few primes up, so each
            // has a wider margin than the lines.
            if let Some((shortest, longest)) = shape.inline {
                let inline = primes.distinct(&geometric(shortest * rate, longest * rate), &full);
                for (most, length) in longest_inline.iter_mut().zip(inline) {
                    *most = (*most).max(length + 4 * LINE_MARGIN);
                }
            }
            for (most, seconds) in stages.iter_mut().zip(shape.diffusers) {
                let length = primes.nearest((seconds * RIGHT_LONGER * rate).round() as usize);
                *most = (*most).max(length + LINE_MARGIN);
            }
        }
        let longest_tap = SHAPES.iter().map(|shape| shape.taps.2).fold(0.0, f64::max);
        let pre_delay = ((f64::from(MOST_PREDELAY) + longest_tap) * rate).ceil() as usize + LINE_MARGIN;
        let reflections = core::array::from_fn(|mode| {
            let shape = &SHAPES[mode];
            core::array::from_fn(|side| {
                let seed = TAP_SEEDS[mode].wrapping_add(if side == 0 { 0 } else { RIGHT_SEED });
                let taps = Taps::stratified(seed, shape.taps.0, shape.taps.1, shape.taps.2);
                EarlyReflections::new(taps, 1.0, rate)
            })
        });
        let smoothed =
            |index: usize| Smoothed::new(params[index].default, sample_rate, params[index].options.smooth_seconds);
        let mode = Self::mode_of(params[Self::MODE].default);
        let mut reverb = Self {
            rate,
            glide: (-1.0 / (GLIDE_SECONDS * rate)).exp(),
            stage_frames: (STAGE_FADE_SECONDS * rate).round() as u32,
            interval_frames: (INTERVAL_FADE_SECONDS * rate).round() as u32,
            quiet_frames: (f64::from(QUIET_SECONDS) * rate).round() as u32,
            path_high_pass: one_pole::Coefficients::new(SHIMMER_HIGH_PASS_HZ, sample_rate),
            primes,
            absorber: Absorber::new(rate),
            memory: Memory {
                lines: [DelayLine::with_samples(pre_delay), DelayLine::with_samples(pre_delay)],
                diffusers: [Diffuser::new(stages), Diffuser::new(stages)],
                fdn: Fdn::new(longest, longest_inline),
                spring: Spring::new(rate, Self::spring_longest(rate), Self::spring_seeds()),
                intervals: [Intervals::new(sample_rate), Intervals::new(sample_rate)],
            },
            state: State {
                settle: true,
                decay_now: params[Self::DECAY].default,
                edge: Edge::default(),
                mode,
                blend: Blend::new(mode),
                structure: Blend::new(Self::structure_of(mode)),
                last_inline_share: f32::NAN,
                size: f32::NAN,
                line_targets: [2.0; LINES],
                lines_now: [2.0; LINES],
                lines_mid: [2.0; LINES],
                diffuser_targets: [[2.0; STAGES]; 2],
                diffusers_now: [[2.0; STAGES]; 2],
                diffusers_mid: [[2.0; STAGES]; 2],
                inline_targets: [2.0; LINES],
                inline_now: [2.0; LINES],
                inline_mid: [2.0; LINES],
                scale_target: 1.0,
                scale_now: 1.0,
                scale_mid: 1.0,
                depth_target: 0.0,
                depth_now: 0.0,
                depth_mid: 0.0,
                reflections,
                settings: Settings::new(),
                last_decay: f32::NAN,
                last_damping: f32::NAN,
                dc: [DcBlocker::new(DC_CUTOFF_HZ, sample_rate); 2],
                spring: SpringSettings {
                    round_trips: [[2.0; 2]; 2],
                    gains: [[0.0; 2]; 2],
                    damping: Coefficients::new(SPRING_DAMPING_HZ, BUTTERWORTH, sample_rate),
                    depth: 0.0,
                },
                spring_decay: f32::NAN,
                spring_scale: f64::NAN,
                spring_damping: f32::NAN,
                intervals: IntervalFade::new(Self::interval_of(params[Self::INTERVAL].default)),
                quiet: [0; 2],
                path_live: false,
                path_high_pass: [one_pole::OnePole::new(); 2],
                returned: [0.0; 2],
                mode_value: params[Self::MODE].default,
                size_value: params[Self::SIZE].default,
                decay: MappedKnob::new(&params[Self::DECAY], sample_rate),
                predelay: MappedKnob::new(&params[Self::PREDELAY], sample_rate),
                predelay_read: Slew::new(sample_rate),
                diffusion: smoothed(Self::DIFFUSION),
                damping: smoothed(Self::DAMPING),
                modulation: smoothed(Self::MODULATION),
                interval_value: params[Self::INTERVAL].default,
                shimmer: smoothed(Self::SHIMMER),
                mix: smoothed(Self::MIX),
                output: MappedKnob::new(&params[Self::OUTPUT], sample_rate),
            },
        };
        reverb.set_rates(mode);
        reverb
    }

    /// The mode a parameter value names.
    /// The early taps' scale at `size`: `0.25 + 0.75 × size`, which the
    /// face's stems take too.
    fn tap_scale(size: f32) -> f64 {
        0.25 + 0.75 * f64::from(size.clamp(0.0, 1.0))
    }

    fn mode_of(value: f32) -> u32 {
        (value.round().max(0.0) as u32).min(MODES.len() as u32 - 1)
    }

    /// The place in [`SHAPES`] of `mode`'s numbers, and of its early
    /// reflections: Shimmer has Hall's, and Spring none (rule 9).
    fn shape_index(mode: u32) -> Option<usize> {
        match mode {
            SHIMMER => Some(HALL_SHAPE),
            _ if (mode as usize) < SHAPES.len() => Some(mode as usize),
            _ => None,
        }
    }

    /// The network's numbers for `mode`, or none for Spring.
    fn shape_of(mode: u32) -> Option<&'static Shape> {
        Self::shape_index(mode).map(|index| &SHAPES[index])
    }

    /// The interval a parameter value names: a modulated one rounds to the
    /// nearest.
    fn interval_of(value: f32) -> u32 {
        (value.round().max(0.0) as u32).min(INTERVALS.len() as u32 - 1)
    }

    /// The structure `mode` runs on: the network, or the spring.
    fn structure_of(mode: u32) -> u32 {
        if mode == SPRING { SPRING_STRUCTURE } else { NETWORK }
    }

    /// Each spring loop's longest round trip in samples: full size, the
    /// right side 7% longer, plus the modulation's peak (rule 22).
    fn spring_longest(rate: f64) -> [[usize; 2]; 2] {
        let extra = (SPRING_DEPTH * rate).ceil() as usize + LINE_MARGIN;
        let low = SPRING_ROUND_TRIP * RIGHT_LONGER * rate;
        [[
            (low).ceil() as usize + extra,
            (SPRING_HIGH_SHARE * low).ceil() as usize + extra,
        ]; 2]
    }

    /// Each spring loop's drift seed, the right side's offset (rule 19).
    fn spring_seeds() -> [[u32; 2]; 2] {
        let right = |seed: u32| seed.wrapping_add(RIGHT_SEED);
        [SPRING_SEEDS, SPRING_SEEDS.map(right)]
    }

    /// Sets each line's modulation rate for `mode`: line i, shortest first,
    /// at `r_min + (r_max - r_min) × i / 7`. Each phase runs on (rule 12).
    fn set_rates(&mut self, mode: u32) {
        let Some(shape) = Self::shape_of(mode) else {
            return;
        };
        let (low, high) = shape.rates;
        for line in 0..LINES {
            let hz = low + (high - low) * line as f64 / (LINES - 1) as f64;
            self.state.settings.set_rate(line, hz, self.rate);
        }
    }

    /// Works out the targets for `mode` at `size` percent: the lines' prime
    /// lengths, the input all-passes', the early taps' scale, the modulation's
    /// peak, and in Cloud the all-passes in the lines, on primes that no other
    /// length takes (rules 6, 7, 8, 10, and 13). Outside Cloud those keep
    /// their last targets: their share is 0, or fading to it. In Spring only
    /// the scale moves, which sets the spring's round trips (rule 17); the
    /// network keeps its targets while it fades out.
    fn set_targets(&mut self, mode: u32, size: f32) {
        let scale = Self::tap_scale(size);
        let Some(shape) = Self::shape_of(mode) else {
            self.state.scale_target = scale;
            return;
        };
        let rate = self.rate;
        let lines = geometric(shape.lines.0 * rate * scale, shape.lines.1 * rate * scale);
        let state = &mut self.state;
        state.line_targets = self.primes.distinct(&lines, &[]).map(|length| length as f64);
        for (side, targets) in state.diffuser_targets.iter_mut().enumerate() {
            let longer = if side == 0 { 1.0 } else { RIGHT_LONGER };
            for (target, seconds) in targets.iter_mut().zip(shape.diffusers) {
                *target = self.primes.nearest((seconds * longer * rate).round() as usize) as f64;
            }
        }
        state.scale_target = scale;
        state.depth_target = shape.depth;
        if let Some((shortest, longest)) = shape.inline {
            let mut taken = [0; LINES + 2 * STAGES];
            for (slot, &length) in taken
                .iter_mut()
                .zip(state.line_targets.iter().chain(state.diffuser_targets.iter().flatten()))
            {
                *slot = length as usize;
            }
            let inline = geometric(shortest * rate * scale, longest * rate * scale);
            state.inline_targets = self.primes.distinct(&inline, &taken).map(|length| length as f64);
        }
    }

    /// The share of Cloud's all-passes in the lines: 1 in Cloud, 0 in the
    /// other modes, and the blend's share while Cloud comes or goes (rule 14).
    fn inline_share(&self) -> f32 {
        let blend = &self.state.blend;
        let cloud = |mode: u32| if mode == CLOUD { 1.0 } else { 0.0 };
        match blend.level(self.stage_frames) {
            Some((from, share)) => cloud(blend.now()) * share + cloud(from) * (1.0 - share),
            None => cloud(blend.now()),
        }
    }

    /// The share of Shimmer's path: 1 in Shimmer, 0 in the other modes, and
    /// the blend's share while Shimmer comes or goes (rule 14).
    fn shimmer_share(&self) -> f32 {
        let blend = &self.state.blend;
        let shimmer = |mode: u32| if mode == SHIMMER { 1.0 } else { 0.0 };
        match blend.level(self.stage_frames) {
            Some((from, share)) => shimmer(blend.now()) * share + shimmer(from) * (1.0 - share),
            None => shimmer(blend.now()),
        }
    }

    /// Clears Shimmer's path once its share is back at 0, after its fade
    /// out, since its shifters still held the tail through that fade. Its
    /// interval then stands still (rule 14).
    fn clear_path(&mut self) {
        self.memory.intervals.iter_mut().for_each(Intervals::reset);
        let state = &mut self.state;
        state.path_high_pass.iter_mut().for_each(one_pole::OnePole::reset);
        state.returned = [0.0; 2];
        state.quiet = [0; 2];
        state.intervals = IntervalFade::new(Self::interval_of(state.interval_value));
        state.path_live = false;
    }

    /// The path gain `g_s = 0.25 × shimmer × √(6 ln(10) × M_total / (decay ×
    /// f_s))`, at most 0.5, from the gliding lengths without modulation
    /// (rule 18).
    fn path_gain(&self, shimmer: f32, decay: f32) -> f32 {
        let total: f64 = self.state.lines_now.iter().sum();
        let share = 6.0 * core::f64::consts::LN_10 * total / (f64::from(decay) * self.rate);
        (0.25 * shimmer * share.sqrt() as f32).min(MOST_PATH_GAIN)
    }

    /// The spring's share of the structure: 1 in Spring, 0 in the other
    /// modes, and the structure blend's share while Spring comes or goes
    /// (rule 14). The network's share is the rest.
    fn spring_share(&self) -> f32 {
        let blend = &self.state.structure;
        let spring = |structure: u32| if structure == SPRING_STRUCTURE { 1.0 } else { 0.0 };
        match blend.level(self.stage_frames) {
            Some((from, share)) => spring(blend.now()) * share + spring(from) * (1.0 - share),
            None => spring(blend.now()),
        }
    }

    /// Clears the network as it comes in after Spring, and puts its lengths
    /// on their targets, since empty lines have nothing to bend. Its
    /// absorption is worked out again on this frame (rule 14).
    fn bring_in_network(&mut self) {
        let memory = &mut self.memory;
        memory.fdn.reset();
        memory.diffusers.iter_mut().for_each(Diffuser::reset);
        let state = &mut self.state;
        state.dc.iter_mut().for_each(DcBlocker::reset);
        state.lines_now = state.line_targets;
        state.lines_mid = state.line_targets;
        state.diffusers_now = state.diffuser_targets;
        state.diffusers_mid = state.diffuser_targets;
        state.inline_now = state.inline_targets;
        state.inline_mid = state.inline_targets;
        state.depth_now = state.depth_target;
        state.depth_mid = state.depth_target;
        state.last_decay = f32::NAN;
    }

    /// Works out what the spring reads for the taps' scale now: each loop's
    /// round trip, its gain `10^(-3 T_loop / decay)` with T_loop the round
    /// trip plus the cascade's delay at 0 Hz, the damping low-pass, and the
    /// modulation's peak (rule 17). The gains and the low-pass are worked out
    /// only when what they use moves.
    fn tune_spring(&mut self, decay: f32, damping: f32, modulation: f32) {
        let rate = self.rate;
        let state = &mut self.state;
        if state.scale_now != state.spring_scale || decay != state.spring_decay {
            let low = SPRING_ROUND_TRIP * state.scale_now * rate;
            for side in 0..2 {
                let longer = if side == 0 { 1.0 } else { RIGHT_LONGER };
                let trips = [low * longer, SPRING_HIGH_SHARE * low * longer];
                for (which, trip) in trips.into_iter().enumerate() {
                    let at_dc = self.memory.spring.loop_at(side, which).cascade().delay_at(0.0);
                    let t_loop = (trip + at_dc) / rate;
                    state.spring.round_trips[side][which] = trip;
                    state.spring.gains[side][which] = 10f64.powf(-3.0 * t_loop / f64::from(decay)) as f32;
                }
            }
            state.spring_scale = state.scale_now;
            state.spring_decay = decay;
        }
        if damping != state.spring_damping {
            let cutoff = SPRING_DAMPING_HZ * SPRING_DAMPING_FALL.powf(damping);
            state.spring.damping = Coefficients::new(cutoff, BUTTERWORTH, rate as f32);
            state.spring_damping = damping;
        }
        state.spring.depth = f64::from(modulation) * SPRING_DEPTH * rate;
    }

    /// Clears Cloud's all-passes in the lines as they come in, and puts their
    /// lengths on their targets, since an empty all-pass has nothing to bend
    /// (rule 14).
    fn bring_in_inline(&mut self) {
        self.memory.fdn.reset_inline();
        let state = &mut self.state;
        state.inline_now = state.inline_targets;
        state.inline_mid = state.inline_targets;
    }

    /// Moves every glide one frame toward its target, through two one-poles
    /// in series, or onto it when settling. True when a length or the taps'
    /// scale moved.
    fn glide(&mut self) -> bool {
        let state = &mut self.state;
        let keep = if state.settle { 0.0 } else { self.glide };
        let step = |mid: &mut f64, now: &mut f64, target: f64| {
            if *now == target && *mid == target {
                return false;
            }
            *mid = target + (*mid - target) * keep;
            *now = *mid + (*now - *mid) * keep;
            if (*now - target).abs() < SNAP && (*mid - target).abs() < SNAP {
                *mid = target;
                *now = target;
            }
            true
        };
        let mut moved = false;
        for ((mid, now), &target) in state
            .lines_mid
            .iter_mut()
            .zip(&mut state.lines_now)
            .zip(&state.line_targets)
        {
            moved |= step(mid, now, target);
        }
        let diffusers = state.diffusers_mid.iter_mut().zip(&mut state.diffusers_now);
        for ((mids, nows), targets) in diffusers.zip(&state.diffuser_targets) {
            for ((mid, now), &target) in mids.iter_mut().zip(nows).zip(targets) {
                moved |= step(mid, now, target);
            }
        }
        for ((mid, now), &target) in state
            .inline_mid
            .iter_mut()
            .zip(&mut state.inline_now)
            .zip(&state.inline_targets)
        {
            moved |= step(mid, now, target);
        }
        moved |= step(&mut state.scale_mid, &mut state.scale_now, state.scale_target);
        // The depth is no length: it changes no filter and no tap.
        step(&mut state.depth_mid, &mut state.depth_now, state.depth_target);
        moved
    }

    /// Places the early taps of the modes heard now at the scale now.
    /// Spring has none.
    fn place_taps(&mut self) {
        let state = &mut self.state;
        let modes = [Some(state.blend.now()), state.blend.leaving()];
        for mode in modes.into_iter().flatten() {
            let Some(reflections) = Self::shape_index(mode).map(|index| &mut state.reflections[index]) else {
                continue;
            };
            for reflections in reflections {
                reflections.set_scale(state.scale_now, self.rate);
            }
        }
    }

    /// Works out every line's absorption for the lengths, decay, and damping
    /// now (rule 11). The lengths are the gliding ones without modulation,
    /// each with its share of its all-pass in the line (rule 10).
    fn absorb(&mut self, decay: f32, damping: f32, inline_share: f32) {
        let state = &mut self.state;
        for line in 0..LINES {
            let length = state.lines_now[line] + f64::from(inline_share) * state.inline_now[line];
            let absorption = self.absorber.absorption(length, f64::from(decay), f64::from(damping));
            state.settings.set_absorption(line, &absorption);
        }
        state.settings.lengths = state.lines_now;
        state.settings.inline_lengths = state.inline_now;
        state.last_decay = decay;
        state.last_damping = damping;
        state.last_inline_share = inline_share;
    }
}

impl Module for Reverb {
    /// Takes over another Reverb's lines and every running state (rule 20).
    /// The lines are copied into this one's, so nothing is allocated.
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        let Some(other) = other.as_any().downcast_ref::<Self>() else {
            return false;
        };
        if self.rate != other.rate {
            return false;
        }
        let memory = &mut self.memory;
        let copied = memory
            .lines
            .iter_mut()
            .zip(&other.memory.lines)
            .all(|(a, b)| a.copy_from(b))
            && memory
                .diffusers
                .iter_mut()
                .zip(&other.memory.diffusers)
                .all(|(a, b)| a.copy_from(b))
            && memory.fdn.copy_from(&other.memory.fdn)
            && memory.spring.copy_from(&other.memory.spring)
            && memory
                .intervals
                .iter_mut()
                .zip(&other.memory.intervals)
                .all(|(a, b)| a.copy_from(b));
        if copied {
            self.state = other.state;
        }
        copied
    }

    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let (mode_p, size_p, decay_p, predelay_p) = (
            io.param(Self::MODE),
            io.param(Self::SIZE),
            io.param(Self::DECAY),
            io.param(Self::PREDELAY),
        );
        let (diffusion_p, damping_p, modulation_p) = (
            io.param(Self::DIFFUSION),
            io.param(Self::DAMPING),
            io.param(Self::MODULATION),
        );
        let (interval_p, shimmer_p) = (io.param(Self::INTERVAL), io.param(Self::SHIMMER));
        let (mix_p, output_p) = (io.param(Self::MIX), io.param(Self::OUTPUT));
        let [left_in, right_in] = io.stereo_input(Self::IN);
        let frames = left_in.len();
        let [left_out, right_out] = io.stereo_output(Self::OUT);
        for i in 0..frames {
            // Settings for this frame. Every smoother steps on every frame,
            // so the output is the same at any block size (rule 21).
            let state = &mut self.state;
            let mode = Self::mode_of(mode_p.at_or(i, state.mode_value));
            let size = size_p.at_or(i, state.size_value);
            let decay = decay_p.at_or(i, state.decay.tick()).clamp(0.1, 60.0);
            let predelay = predelay_p.at_or(i, state.predelay.tick()).clamp(0.0, MOST_PREDELAY);
            let predelay = state
                .predelay_read
                .tick(predelay, 1.0 / PREDELAY_RATE, 1.0 / PREDELAY_RATE);
            let diffusion = diffusion_p.at_or(i, state.diffusion.tick()).clamp(0.0, 1.0);
            let damping = damping_p.at_or(i, state.damping.tick()).clamp(0.0, 1.0);
            let modulation = modulation_p.at_or(i, state.modulation.tick()).clamp(0.0, 1.0);
            let interval = Self::interval_of(interval_p.at_or(i, state.interval_value));
            let shimmer = shimmer_p.at_or(i, state.shimmer.tick()).clamp(0.0, 1.0);
            let mix = mix_p.at_or(i, state.mix.tick()).clamp(0.0, 1.0);
            let gain = output_p.at_or(i, state.output.tick());

            // A new mode: its rates at once, its lengths glide, and its
            // stages crossfade in, a stage that comes in afresh cleared first
            // (rules 12 and 14).
            let new_mode = mode != state.mode;
            let mut fresh = false;
            let mut fresh_structure = false;
            if new_mode {
                let structure = Self::structure_of(mode);
                if !state.settle {
                    fresh = state.blend.change(mode, self.stage_frames);
                    if structure != state.structure.now() {
                        fresh_structure = state.structure.change(structure, self.stage_frames);
                    }
                } else {
                    state.blend = Blend::new(mode);
                    state.structure = Blend::new(structure);
                }
                state.mode = mode;
                state.size = f32::NAN;
                self.set_rates(mode);
            }
            if size != self.state.size {
                self.set_targets(mode, size);
                self.state.size = size;
            }
            if (fresh || self.state.settle) && mode == CLOUD {
                self.bring_in_inline();
            }
            // A structure that comes in afresh starts empty (rule 14).
            if fresh_structure {
                if mode == SPRING {
                    self.memory.spring.reset();
                    self.state.spring_decay = f32::NAN;
                } else {
                    self.bring_in_network();
                }
            }
            let settling = self.state.settle;
            let moved = self.glide();
            if moved || new_mode || settling {
                self.place_taps();
            }
            // Each structure runs only while its share is above 0.
            let spring_share = self.spring_share();
            let network_share = 1.0 - spring_share;
            let inline_share = self.inline_share();
            // Shimmer's path runs only while its share is above 0, and is
            // cleared once it is back at 0 (rule 14). While it rests, its
            // interval follows the knob at once.
            let shimmer_share = self.shimmer_share();
            if shimmer_share > 0.0 {
                self.state.path_live = true;
                self.state.intervals.change(interval, self.interval_frames);
            } else if self.state.path_live {
                self.clear_path();
            } else {
                self.state.intervals = IntervalFade::new(interval);
            }
            let path_gain = if shimmer_share > 0.0 {
                self.path_gain(shimmer, decay)
            } else {
                0.0
            };
            let state = &self.state;
            if network_share > 0.0
                && (moved
                    || settling
                    || decay != state.last_decay
                    || damping != state.last_damping
                    || inline_share != state.last_inline_share)
            {
                self.absorb(decay, damping, inline_share);
            }
            if spring_share > 0.0 {
                if settling {
                    self.state.spring_decay = f32::NAN;
                }
                self.tune_spring(decay, damping, modulation);
            }
            let state = &mut self.state;
            state.settle = false;
            state.settings.depth = f64::from(modulation) * state.depth_now * self.rate;
            state.settings.inline_gain = INLINE_GAIN * diffusion;

            // Each side: the guarded input into the pre-delay, the early taps after it, and the pre-delayed
            // input, scaled and AC-coupled, through the diffuser (rules 5, 6, 8, and 16).
            let x = [kudelma_dsp::guard(left_in[i]), kudelma_dsp::guard(right_in[i])];
            state.follow_face(decay, x, self.rate);
            let delay = f64::from(predelay) * self.rate;
            let diffuser_gain = MOST_DIFFUSER_GAIN * diffusion;
            let blend = state.blend.level(self.stage_frames);
            let now = state.blend.now();
            // Each structure takes √s on its input and on its output (rule 14).
            let (network_root, spring_root) = (network_share.sqrt(), spring_share.sqrt());
            let mut early = [0.0; 2];
            let mut fed = [0.0; 2];
            let mut sprung = [0.0; 2];
            for side in 0..2 {
                let line = &mut self.memory.lines[side];
                line.write(x[side]);
                // Below one sample, the read blends the input with the sample
                // before it, so a pre-delay of 0 has no delay.
                let pre = if delay < 1.0 {
                    let d = delay as f32;
                    (1.0 - d) * x[side] + d * line.read(2.0)
                } else {
                    line.read(delay + 1.0)
                };
                let after = delay + 1.0;
                // Spring has no early taps.
                let taps_of = |mode: u32| {
                    Self::shape_index(mode).map_or(0.0, |index| state.reflections[index][side].read(line, after))
                };
                let taps = taps_of(now);
                let taps = match blend {
                    Some((from, share)) => {
                        let old = taps_of(from);
                        (1.0 - share) * old + share * taps
                    }
                    None => taps,
                };
                early[side] = EARLY_LEVEL * taps;
                if network_share > 0.0 {
                    let coupled = state.dc[side].tick(INPUT_GAIN * pre * network_root);
                    fed[side] = self.memory.diffusers[side].tick(coupled, &state.diffusers_now[side], diffuser_gain);
                    // Shimmer's path enters after the diffusers, at the dry
                    // input's scale (rule 18).
                    fed[side] += INPUT_GAIN * state.returned[side];
                }
                sprung[side] = spring_root * pre;
            }
            state.blend.advance(self.stage_frames);
            state.structure.advance(self.stage_frames);
            let mut wet = early;
            if network_share > 0.0 {
                let late = self.memory.fdn.tick(fed, &state.settings, inline_share);
                for (wet, late) in wet.iter_mut().zip(late) {
                    *wet += network_root * late;
                }
                // Shimmer's path: the late part, times g_s and the stage's
                // √s, through the 150 Hz high-pass and the shifters, the
                // interval's output, faded while it changes, and √s again,
                // for the next frame's input (rules 14 and 18). Values
                // below `PATH_FLUSH` are flushed, and once a side's input
                // has been 0 for `QUIET_SECONDS` its shifters are cleared,
                // so a silent path holds no subnormal (rule 16).
                if shimmer_share > 0.0 {
                    let root = shimmer_share.sqrt();
                    let weights = state.intervals.weights(self.interval_frames);
                    let chosen = state.intervals.now() as usize;
                    for side in 0..2 {
                        let into = flushed(root * path_gain * late[side]);
                        let mut high = state.path_high_pass[side].tick(into, self.path_high_pass).high;
                        if into == 0.0 && high.abs() < PATH_FLUSH {
                            state.path_high_pass[side].reset();
                            high = 0.0;
                        }
                        if high == 0.0 {
                            state.quiet[side] = state.quiet[side].saturating_add(1);
                            if state.quiet[side] == self.quiet_frames {
                                self.memory.intervals[side].reset();
                            }
                        } else {
                            state.quiet[side] = 0;
                        }
                        let shifted = self.memory.intervals[side].tick(high);
                        let out = match weights {
                            Some(w) => w[0] * shifted[0] + w[1] * shifted[1] + w[2] * shifted[2],
                            None => shifted[chosen],
                        };
                        state.returned[side] = flushed(root * out);
                    }
                    state.intervals.advance(self.interval_frames);
                }
            }
            if spring_share > 0.0 {
                let spring = self.memory.spring.tick(sprung, &state.spring);
                for (wet, spring) in wet.iter_mut().zip(spring) {
                    *wet += spring_root * spring;
                }
            }

            // Equal power, exact at both ends (rule 2).
            let dry_gain = ((1.0 - mix) * core::f32::consts::FRAC_PI_2).sin();
            let wet_gain = (mix * core::f32::consts::FRAC_PI_2).sin();
            let wet = wet.map(hold_finite);
            left_out[i] = hold_finite(gain * (dry_gain * x[0] + wet_gain * wet[0]));
            right_out[i] = hold_finite(gain * (dry_gain * x[1] + wet_gain * wet[1]));
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        let state = &mut self.state;
        match index {
            Self::MODE => state.mode_value = value,
            Self::SIZE => state.size_value = value,
            Self::DECAY => state.decay.set_target(value),
            Self::PREDELAY => state.predelay.set_target(value),
            Self::DIFFUSION => state.diffusion.set_target(value),
            Self::DAMPING => state.damping.set_target(value),
            Self::MODULATION => state.modulation.set_target(value),
            Self::INTERVAL => state.interval_value = value,
            Self::SHIMMER => state.shimmer.set_target(value),
            Self::MIX => state.mix.set_target(value),
            Self::OUTPUT => state.output.set_target(value),
            _ => {}
        }
    }

    /// Size is not smoothed as a value, so it reports no glide, as the
    /// Delay's Time does (rule 13).
    fn param_glide(&self, index: usize) -> Option<f32> {
        let state = &self.state;
        match index {
            Self::DECAY => state.decay.gliding(),
            Self::PREDELAY => state.predelay.gliding(),
            Self::DIFFUSION => state.diffusion.gliding(),
            Self::DAMPING => state.damping.gliding(),
            Self::MODULATION => state.modulation.gliding(),
            Self::SHIMMER => state.shimmer.gliding(),
            Self::MIX => state.mix.gliding(),
            Self::OUTPUT => state.output.gliding(),
            _ => None,
        }
    }

    /// The decay played now, for the face's band, and where its edge runs.
    fn displays(&self, values: &mut [f32]) {
        values[0] = self.state.decay_now;
        values[1] = self.state.edge.place();
    }

    /// Clears every line and filter and snaps every smoother (rule 20). The
    /// glides go to their targets on the next frame.
    fn reset(&mut self) {
        let memory = &mut self.memory;
        memory.lines.iter_mut().for_each(DelayLine::reset);
        memory.diffusers.iter_mut().for_each(Diffuser::reset);
        memory.fdn.reset();
        memory.spring.reset();
        memory.intervals.iter_mut().for_each(Intervals::reset);
        let state = &mut self.state;
        state.path_high_pass.iter_mut().for_each(one_pole::OnePole::reset);
        state.returned = [0.0; 2];
        state.quiet = [0; 2];
        state.path_live = false;
        state.intervals = IntervalFade::new(Self::interval_of(state.interval_value));
        state.dc.iter_mut().for_each(DcBlocker::reset);
        state.mode = Self::mode_of(state.mode_value);
        state.blend = Blend::new(state.mode);
        state.structure = Blend::new(Self::structure_of(state.mode));
        state.size = f32::NAN;
        state.settle = true;
        state.edge.clear();
        state.decay.settle();
        state.predelay.settle();
        state.predelay_read.reset();
        for smoothed in [
            &mut state.diffusion,
            &mut state.damping,
            &mut state.modulation,
            &mut state.shimmer,
            &mut state.mix,
        ] {
            smoothed.reset(smoothed.target());
        }
        state.output.settle();
        let mode = state.mode;
        self.set_rates(mode);
    }
}

mod face;
mod interval_fade;
mod text;

#[cfg(test)]
mod tests;
