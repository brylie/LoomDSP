//! The Modulated delay (MT-DELAY-05): a short delay whose time an own phase
//! sweeps, mixed with the dry sound, for chorus, ensemble, flanging,
//! through-zero flanging, vibrato, and doubling. Spec:
//! `docs/design/modulated-delay.md`. Explainer:
//! `docs/learn/chorus-and-flanging.md`.
//!
//! `phase` is an own phase (ADR-0042): with no cable the module runs its
//! sweep at Rate in hertz, or at a note length from the transport, and a
//! cable replaces it (ADR-0066). Every mode reads the same two delay lines,
//! one per side, so a change of mode fades between two readings of one
//! memory (rule 7).

use crate::clock::{NOTE_LENGTHS, rate_beats, rate_index};
use crate::fade::Fading;
use crate::mix::stereo_port;
use crate::rand::{Streams, seed_from, seed_param};
use kudelma_core::{
    Channels, DisplayFormat, DisplayKind, DisplayRange, DisplaySpec, FillsRole, Module, ModuleConfig, ModuleDescriptor,
    ModuleRole, Panel, ParamOptions, ParamSpec, PortDefault, PortIo, PortRange, PortSpec, ProcessContext, SignalType,
    Widget, input_index, output_index, param_index, roles,
};
use kudelma_dsp::delay::DelayLine;
use kudelma_dsp::echo::soft_limit;
use kudelma_dsp::gradient_noise::gradient_noise;
use kudelma_dsp::oscillator::sine;
use kudelma_dsp::phase::Phasor;
use kudelma_rt::Smoothed;

use super::{OUTPUT_TOP, output_level};

mod face;

/// The modes, in choice order (rule 2).
const MODES: &[&str] = &["Chorus", "Ensemble", "Flanger", "Through-zero", "Vibrato", "Doubler"];
/// Rate mode Hertz.
const HERTZ: &[u32] = &[0];
/// Rate mode Notes.
const NOTES: &[u32] = &[1];
/// The modes that feed the copy back: Flanger and Through-zero.
const FEEDS_BACK: &[u32] = &[2, 3];
/// Ensemble, the one mode with several copies.
const ENSEMBLE: &[u32] = &[1];
/// Every mode but Vibrato, which is wet only.
const MIXED: &[u32] = &[0, 1, 2, 3, 5];
/// Doubler, the one mode with a seed.
const DOUBLER: &[u32] = &[5];
/// "1 bar", the default note.
const ONE_BAR: f32 = 6.0;
/// How long the continuous knobs glide, in seconds (rule 9).
const GLIDE_SECONDS: f32 = 0.01;
/// How long a change of mode fades, in seconds (rule 7).
const MODE_FADE_SECONDS: f32 = 0.03;
/// The shortest and longest centre delay, in seconds (rule 1).
const SHORTEST: f32 = 0.0005;
const LONGEST: f32 = 0.04;

/// A delay time in octaves above 1 s, the domain its glide runs in, from the exact
/// logarithm so the glide is the same bits on every machine.
#[inline]
fn octaves(seconds: f32) -> f32 {
    kudelma_dsp::exact::log2(f64::from(seconds)) as f32
}

/// The most feedback, either sign (rule 5).
const MOST_FEEDBACK: f32 = 0.95;
/// The most copies a side in Ensemble (rule 3).
const MOST_COPIES: usize = 6;
/// How fast the Doubler's drift moves, in lattice points a second: about
/// one change of direction a second (rule 4).
const DRIFT_HZ: f64 = 0.7;
/// The line's length: twice the longest delay, the deepest a copy reads,
/// with room for the 4-point read.
const LINE_SECONDS: f32 = 2.0 * LONGEST + 0.005;

/// The Doubler's drift: one lane a side, each a seed word for the gradient
/// noise (rule 4).
pub(crate) const MODULATED_DELAY_STREAMS: Streams = Streams::of(&MODULATED_DELAY, 2);

/// `core.fx.modulated-delay`.
pub static MODULATED_DELAY: ModuleDescriptor = ModuleDescriptor {
    id: "core.fx.modulated-delay",
    version: 1,
    name: "Modulated Delay",
    category: "Effect",
    family: kudelma_core::Family::FiltersAndEffects,
    description: "A short delay whose time sweeps, mixed with the dry sound: chorus, ensemble, flanger, vibrato, and doubling.",
    inputs: &[
        stereo_port("in", "In", "The sound to modulate.", Channels::Stereo),
        PortSpec {
            name: "phase",
            label: "Phase",
            signal: SignalType::Phase,
            description: "The sweep's phase. With nothing patched, the module's own phase at Rate or Note length.",
            default: PortDefault::OwnPhase,
            range: PortRange::Signal,
            channels: Channels::Downmix,
        },
    ],
    outputs: &[stereo_port(
        "out",
        "Out",
        "The dry sound and the moving copies, mixed.",
        Channels::Stereo,
    )],
    params: &[
        ParamSpec {
            name: "mode",
            label: "Mode",
            description: "What the delay does: Chorus, Ensemble, Flanger, Through-zero (its whole output is Delay late), Vibrato, or Doubler.",
            min: 0.0,
            max: (MODES.len() - 1) as f32,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(MODES),
        ParamSpec {
            name: "rate_mode",
            label: "Rate mode",
            description: "Whether the sweep's rate is set in hertz or as a note at the tempo.",
            min: 0.0,
            max: 1.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["Hertz", "Notes"]),
        ParamSpec {
            name: "rate",
            label: "Rate",
            description: "How many sweeps a second.",
            min: 0.01,
            max: 10.0,
            default: 0.8,
            unit: "Hz",
            options: ParamOptions::DEFAULT,
        }
        .logarithmic()
        .shown_when("rate_mode", HERTZ),
        ParamSpec {
            name: "note",
            label: "Note length",
            description: "How long one sweep lasts, as a note at the tempo.",
            min: 0.0,
            max: (NOTE_LENGTHS.len() - 1) as f32,
            default: ONE_BAR,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(NOTE_LENGTHS)
        .shown_when("rate_mode", NOTES),
        ParamSpec {
            name: "delay",
            label: "Delay",
            description: "The copies' delay in the middle of the sweep: about 1 to 5 ms for Flanger and Through-zero, 10 to 30 ms for the others.",
            min: SHORTEST,
            max: LONGEST,
            default: 0.012,
            unit: "s",
            options: ParamOptions::DEFAULT,
        }
        .logarithmic()
        .smooth(GLIDE_SECONDS),
        ParamSpec {
            name: "depth",
            label: "Depth",
            description: "How far the sweep moves the delay, as a share of Delay: 1 sweeps from none to twice.",
            min: 0.0,
            max: 1.0,
            default: 0.3,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .percent()
        .smooth(GLIDE_SECONDS),
        ParamSpec {
            name: "feedback",
            label: "Feedback",
            description: "How much of the copy comes back into the delay: ringing peaks between the notches. Far below 0 the peaks are where the notches were.",
            min: -MOST_FEEDBACK,
            max: MOST_FEEDBACK,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
.signed()
        .percent()
        .smooth(GLIDE_SECONDS)
        .shown_when("mode", FEEDS_BACK),
        ParamSpec {
            name: "spread",
            label: "Spread",
            description: "How far apart the two sides' sweeps run: from together to a quarter of a sweep apart.",
            min: 0.0,
            max: 1.0,
            default: 0.5,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .percent()
        .smooth(GLIDE_SECONDS),
        ParamSpec {
            name: "mix",
            label: "Mix",
            description: "How much of the moving copies: half gives the deepest notches.",
            min: 0.0,
            max: 1.0,
            default: 0.5,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .percent()
        .smooth(GLIDE_SECONDS)
        .shown_when("mode", MIXED),
        output_level("The level of the mixed sound.", OUTPUT_TOP, GLIDE_SECONDS),
        ParamSpec {
            name: "copies",
            label: "Copies",
            description: "How many copies a side in Ensemble, their sweeps spaced evenly.",
            min: 2.0,
            max: MOST_COPIES as f32,
            default: 3.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .shown_when("mode", ENSEMBLE),
        seed_param("Which drift the Doubler takes: the same seed gives the same drift.").shown_when("mode", DOUBLER),
    ],
    role: ModuleRole::Dsp(|config| Box::new(ModulatedDelay::new(config))),
    panel: Panel::new(24, 11, &[
            Widget::face(0, 0, 24, 5, &face::MODULATED_DELAY_FACE),
            Widget::select(0, 5, "mode").wide(7),
            Widget::two_way(7, 5, "rate_mode"),
            Widget::select(13, 5, "note").wide(7),
            Widget::number(20, 5, "copies").wide(4),
            Widget::knob(0, 8, "rate"),
            Widget::knob(3, 8, "delay"),
            Widget::knob(6, 8, "depth"),
            Widget::knob(9, 8, "feedback"),
            Widget::knob(12, 8, "spread"),
            Widget::knob(18, 8, "mix"),
            Widget::knob(21, 8, "output"),
        ]),
    displays: &[
        DisplaySpec {
            name: "time_now",
            label: "Delay now",
            description: "The middle of the sweep the module uses now, after its glide and any modulation.",
            kind: DisplayKind::Level,
            range: DisplayRange {
                format: DisplayFormat::Number { decimals: 4 },
                min: SHORTEST,
                max: LONGEST,
                unit: "s",
            },
            text: None,
        },
        copy_now("copy1", "Copy 1 now"),
        copy_now("copy2", "Copy 2 now"),
        copy_now("copy3", "Copy 3 now"),
        copy_now("copy4", "Copy 4 now"),
        copy_now("copy5", "Copy 5 now"),
        copy_now("copy6", "Copy 6 now"),
    ],
    data: &[],
    roles: &[FillsRole::of(&roles::EFFECT)],
};

/// The display of where one left copy is now, along the face's axis.
const fn copy_now(name: &'static str, label: &'static str) -> DisplaySpec {
    DisplaySpec {
        name,
        label,
        description: "Where this copy on the left side is now, as a share of the picture's time axis: 0 for a copy the mode does not make.",
        kind: DisplayKind::Level,
        range: DisplayRange::UNIT,
        text: None,
    }
}

/// The wave a mode sweeps the delay with (rule 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Wave {
    Sine,
    Triangle,
    /// The Doubler's seeded drift.
    Drift,
}

/// One row of the mode table (rule 2): what a mode reads from the lines and
/// how it mixes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Shape {
    wave: Wave,
    /// Several copies a side, as many as Copies.
    ensemble: bool,
    /// The copy comes back into the line.
    feeds_back: bool,
    /// The dry sound is read from the line at Delay, so the copy passes it.
    dry_late: bool,
    /// The output is the copy alone.
    wet_only: bool,
}

/// The mode table, in [`MODES`] order.
const SHAPES: [Shape; 6] = [
    // Chorus.
    Shape {
        wave: Wave::Sine,
        ensemble: false,
        feeds_back: false,
        dry_late: false,
        wet_only: false,
    },
    // Ensemble.
    Shape {
        wave: Wave::Sine,
        ensemble: true,
        feeds_back: false,
        dry_late: false,
        wet_only: false,
    },
    // Flanger.
    Shape {
        wave: Wave::Triangle,
        ensemble: false,
        feeds_back: true,
        dry_late: false,
        wet_only: false,
    },
    // Through-zero.
    Shape {
        wave: Wave::Triangle,
        ensemble: false,
        feeds_back: true,
        dry_late: true,
        wet_only: false,
    },
    // Vibrato.
    Shape {
        wave: Wave::Sine,
        ensemble: false,
        feeds_back: false,
        dry_late: false,
        wet_only: true,
    },
    // Doubler.
    Shape {
        wave: Wave::Drift,
        ensemble: false,
        feeds_back: false,
        dry_late: false,
        wet_only: false,
    },
];

/// The mode index of a `mode` value. NaN gives Chorus.
fn mode_index(value: f32) -> usize {
    let index = if value.is_nan() { 0.0 } else { value.round() };
    index.clamp(0.0, (MODES.len() - 1) as f32) as usize
}

/// The copies a side of a `copies` value: 2 to 6. NaN gives 3.
fn copy_count(value: f32) -> usize {
    let count = if value.is_nan() { 3.0 } else { value.round() };
    count.clamp(2.0, MOST_COPIES as f32) as usize
}

/// A triangle from -1 to 1 at phase `p`: -1 at 0, 1 at a half.
#[inline]
fn triangle(p: f64) -> f32 {
    let p = p - p.floor();
    (1.0 - 4.0 * (p - 0.5).abs()) as f32
}

/// The running state of one mode: what it fed back on the last sample, and
/// the Doubler's drift. A change of mode fades to a fresh one (rule 7).
#[derive(Debug, Clone, Copy, PartialEq)]
struct Reading {
    mode: usize,
    /// The copy on the last sample, a side each: the feedback's one-sample
    /// delay.
    last: [f32; 2],
    /// How far the drift has moved, in lattice points.
    drift: f64,
}

impl Reading {
    /// A reading of `mode` at rest.
    fn new(mode: usize) -> Self {
        Self {
            mode,
            last: [0.0; 2],
            drift: 0.0,
        }
    }
}

/// State for `core.fx.modulated-delay`: both sides at once.
#[derive(Clone)]
struct ModulatedDelay {
    sample_rate: f32,
    lines: [DelayLine; 2],
    reading: Fading<Reading>,
    mode: f32,
    rate_mode: f32,
    rate: f32,
    note: f32,
    copies: f32,
    seed: f32,
    /// Delay as `log2` of seconds, so it glides evenly on its log knob.
    delay: Smoothed,
    depth: Smoothed,
    feedback: Smoothed,
    spread: Smoothed,
    mix: Smoothed,
    output: Smoothed,
    /// The own phase in Hertz. While the sweep follows the transport or a
    /// cable it holds the last phase used, so Hertz goes on from there.
    phasor: Phasor,
    /// The middle of the sweep on the last frame, in seconds, and where each
    /// left copy read then, 0 for a copy the mode does not make: what the
    /// face shows.
    now: (f32, [f32; MOST_COPIES]),
}

impl ModulatedDelay {
    const IN: usize = input_index!(MODULATED_DELAY, "in");
    const PHASE_IN: usize = input_index!(MODULATED_DELAY, "phase");
    const OUT: usize = output_index!(MODULATED_DELAY, "out");
    const MODE: usize = param_index!(MODULATED_DELAY, "mode");
    const RATE_MODE: usize = param_index!(MODULATED_DELAY, "rate_mode");
    const RATE: usize = param_index!(MODULATED_DELAY, "rate");
    const NOTE: usize = param_index!(MODULATED_DELAY, "note");
    const DELAY: usize = param_index!(MODULATED_DELAY, "delay");
    const DEPTH: usize = param_index!(MODULATED_DELAY, "depth");
    const FEEDBACK: usize = param_index!(MODULATED_DELAY, "feedback");
    const SPREAD: usize = param_index!(MODULATED_DELAY, "spread");
    const MIX: usize = param_index!(MODULATED_DELAY, "mix");
    const OUTPUT: usize = param_index!(MODULATED_DELAY, "output");
    const COPIES: usize = param_index!(MODULATED_DELAY, "copies");
    const SEED: usize = param_index!(MODULATED_DELAY, "seed");

    /// A module at rest. The two lines are allocated here, never in
    /// `process`.
    fn new(config: &ModuleConfig) -> Self {
        let params = MODULATED_DELAY.params;
        let rate = config.sample_rate;
        let smoothed = |index: usize| Smoothed::new(params[index].default, rate, GLIDE_SECONDS);
        let mode = params[Self::MODE].default;
        Self {
            sample_rate: rate,
            lines: [DelayLine::new(LINE_SECONDS, rate), DelayLine::new(LINE_SECONDS, rate)],
            reading: Fading::new(
                Reading::new(mode_index(mode)),
                (MODE_FADE_SECONDS * rate).round() as u32,
            ),
            mode,
            rate_mode: params[Self::RATE_MODE].default,
            rate: params[Self::RATE].default,
            note: params[Self::NOTE].default,
            copies: params[Self::COPIES].default,
            seed: params[Self::SEED].default,
            delay: Smoothed::new(octaves(params[Self::DELAY].default), rate, GLIDE_SECONDS),
            depth: smoothed(Self::DEPTH),
            feedback: smoothed(Self::FEEDBACK),
            spread: smoothed(Self::SPREAD),
            mix: smoothed(Self::MIX),
            output: smoothed(Self::OUTPUT),
            phasor: Phasor::new(),
            now: (params[Self::DELAY].default, [0.0; MOST_COPIES]),
        }
    }
}

/// A value that is not finite as `fallback`, and any other held to
/// `low..=high`.
#[inline]
fn held(value: f32, fallback: f32, low: f32, high: f32) -> f32 {
    if value.is_finite() {
        value.clamp(low, high)
    } else {
        fallback
    }
}

/// What one sample needs to read a mode: the sweep, the delay, and the
/// knobs, the same for every mode in a fade.
#[derive(Debug, Clone, Copy)]
struct Sweep {
    /// The sweep's phase on the left; the right is `ahead` later.
    phase: f64,
    ahead: f64,
    /// Delay and the depth's share of it, in samples.
    centre: f64,
    depth: f64,
    copies: usize,
    seed: u32,
    spread: f32,
}

/// How many copies a side `shape` reads.
#[inline]
fn count(shape: Shape, sweep: &Sweep) -> usize {
    if shape.ensemble { sweep.copies } else { 1 }
}

/// Where in its sweep copy `k` of one side of `reading` is, about -1 to 1
/// (rules 1 to 4).
#[inline]
fn wave(shape: Shape, reading: &Reading, sweep: &Sweep, side: usize, k: usize) -> f32 {
    let phase = sweep.phase + side as f64 * sweep.ahead;
    match shape.wave {
        Wave::Sine if shape.ensemble => sine((phase + k as f64 / sweep.copies as f64) as f32),
        Wave::Sine => sine(phase as f32),
        Wave::Triangle => triangle(phase),
        Wave::Drift => {
            let point = reading.drift.floor();
            let along = reading.drift - point;
            // Each side drifts on its own layer; Spread moves the right
            // from the left's drift to its own.
            let word = |lane: u32| MODULATED_DELAY_STREAMS.word(sweep.seed, 0, lane);
            let left = 2.0 * gradient_noise(word(0), 0, point as u32, along) as f32;
            if side == 0 {
                left
            } else {
                let own = 2.0 * gradient_noise(word(1), 0, point as u32, along) as f32;
                left + sweep.spread * (own - left)
            }
        }
    }
}

/// The copy one side of `reading` hears this sample (rules 1 to 4), read
/// before the line is written.
#[inline]
fn copy(line: &DelayLine, shape: Shape, reading: &Reading, sweep: &Sweep, side: usize) -> f32 {
    let at = |k: usize| {
        let w = wave(shape, reading, sweep, side, k);
        line.read(sweep.centre * (1.0 + sweep.depth * f64::from(w)))
    };
    if shape.ensemble {
        let n = count(shape, sweep);
        let sum: f32 = (0..n).map(at).sum();
        sum / (n as f32).sqrt()
    } else {
        at(0)
    }
}

/// Where each left copy of `reading` reads now, in seconds, around `delay`:
/// the same wave its sound uses; 0 for a copy the mode does not make.
fn copies_now(reading: &Reading, sweep: &Sweep, delay: f32) -> [f32; MOST_COPIES] {
    let shape = SHAPES[reading.mode];
    let mut seconds = [0.0; MOST_COPIES];
    for (k, at) in seconds.iter_mut().enumerate().take(count(shape, sweep)) {
        let w = f64::from(wave(shape, reading, sweep, 0, k));
        *at = (f64::from(delay) * (1.0 + sweep.depth * w)) as f32;
    }
    seconds
}

impl Module for ModulatedDelay {
    /// Takes the running state of another instance (ADR-0022): the lines,
    /// the fade, and the own phase go on where they were. The lines are
    /// copied in place, so nothing is allocated.
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        let Some(other) = other.as_any().downcast_ref::<Self>() else {
            return false;
        };
        if self.sample_rate != other.sample_rate {
            return false;
        }
        for (mine, theirs) in self.lines.iter_mut().zip(&other.lines) {
            if !mine.copy_from(theirs) {
                return false;
            }
        }
        self.reading = other.reading;
        self.phasor = other.phasor;
        self.now = other.now;
        self.delay = other.delay;
        self.depth = other.depth;
        self.feedback = other.feedback;
        self.spread = other.spread;
        self.mix = other.mix;
        self.output = other.output;
        true
    }

    fn process(&mut self, ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let (mode_p, rate_mode_p, rate_p, note_p) = (
            io.param(Self::MODE),
            io.param(Self::RATE_MODE),
            io.param(Self::RATE),
            io.param(Self::NOTE),
        );
        let (delay_p, depth_p, feedback_p, spread_p) = (
            io.param(Self::DELAY),
            io.param(Self::DEPTH),
            io.param(Self::FEEDBACK),
            io.param(Self::SPREAD),
        );
        let (mix_p, output_p, copies_p, seed_p) = (
            io.param(Self::MIX),
            io.param(Self::OUTPUT),
            io.param(Self::COPIES),
            io.param(Self::SEED),
        );
        // A voice past a narrower `phase` cable counts as unplugged.
        let cabled = !io.uses_default(Self::PHASE_IN);
        let transport = ctx.transport();
        let quarters = transport.quarters_per_bar();
        let [phase_in, _] = io.stereo_input(Self::PHASE_IN);
        let [left_in, right_in] = io.stereo_input(Self::IN);
        let [left_out, right_out] = io.stereo_output(Self::OUT);
        let drift_step = DRIFT_HZ / f64::from(self.sample_rate);
        for i in 0..left_out.len() {
            let x = [kudelma_dsp::guard(left_in[i]), kudelma_dsp::guard(right_in[i])];

            // The sweep's phase (rule 6).
            let notes = rate_mode_p.at_or(i, self.rate_mode) >= 0.5;
            let phase = if cabled {
                let p = f64::from(kudelma_dsp::phase::wrap(kudelma_dsp::guard(phase_in[i])));
                self.phasor.set(p);
                p
            } else if notes {
                let beats = rate_beats(rate_index(note_p.at_or(i, self.note)), quarters);
                let p = f64::from(transport.phase_at(i, beats));
                self.phasor.set(p);
                p
            } else {
                let hz = held(rate_p.at_or(i, self.rate), 0.8, 0.0, 1_000.0);
                let p = self.phasor.phase();
                self.phasor.advance(Phasor::step_for(hz, self.sample_rate));
                p
            };
            let delay = held(
                kudelma_dsp::exact::exp2(delay_p.map_or(i, self.delay.tick(), octaves)),
                0.012,
                SHORTEST,
                LONGEST,
            );
            let spread = held(spread_p.at_or(i, self.spread.tick()), 0.0, 0.0, 1.0);
            let sweep = Sweep {
                phase,
                ahead: f64::from(spread) * 0.25,
                centre: f64::from(delay * self.sample_rate),
                depth: f64::from(held(depth_p.at_or(i, self.depth.tick()), 0.0, 0.0, 1.0)),
                copies: copy_count(copies_p.at_or(i, self.copies)),
                seed: seed_from(seed_p.at_or(i, self.seed)),
                spread,
            };
            let feedback = held(
                feedback_p.at_or(i, self.feedback.tick()),
                0.0,
                -MOST_FEEDBACK,
                MOST_FEEDBACK,
            );
            let mix = held(mix_p.at_or(i, self.mix.tick()), 0.0, 0.0, 1.0);
            let output = held(output_p.at_or(i, self.output.tick()), 0.0, 0.0, OUTPUT_TOP);

            let mode = mode_index(mode_p.at_or(i, self.mode));
            let target = self.reading.target(|r| r.mode == mode, |_| Reading::new(mode));
            let blend = self.reading.tick(target);
            let fading = blend.from != blend.to;
            let members = [(blend.to, blend.gain_to), (blend.from, blend.gain_from)];
            let mut out = [0.0; 2];
            let mut fed = [0.0; 2];
            for &(member, gain) in &members[..if fading { 2 } else { 1 }] {
                let reading = *self.reading.side_mut(member);
                let shape = SHAPES[reading.mode];
                let mut last = [0.0; 2];
                for side in 0..2 {
                    let wet = copy(&self.lines[side], shape, &reading, &sweep, side);
                    let dry = if shape.dry_late {
                        self.lines[side].read(sweep.centre)
                    } else {
                        x[side]
                    };
                    // Linear mix (rule 8); Vibrato is the copy alone.
                    let mixed = if shape.wet_only {
                        wet
                    } else {
                        (1.0 - mix) * dry + mix * wet
                    };
                    out[side] += gain * mixed;
                    if shape.feeds_back {
                        fed[side] += gain * feedback * reading.last[side];
                    }
                    last[side] = wet;
                }
                let reading = self.reading.side_mut(member);
                reading.last = last;
                if shape.wave == Wave::Drift {
                    reading.drift += drift_step;
                }
            }
            // The copy that comes back is soft-limited on the write, so a
            // loop at 95% cannot run away (rule 5).
            for side in 0..2 {
                self.lines[side].write(soft_limit(x[side] + fed[side]));
            }
            if i + 1 == left_out.len() {
                let reading = *self.reading.side_mut(blend.to);
                self.now = (delay, copies_now(&reading, &sweep, delay));
            }
            left_out[i] = output * out[0];
            right_out[i] = output * out[1];
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        match index {
            Self::MODE => self.mode = value,
            Self::RATE_MODE => self.rate_mode = value,
            Self::RATE => self.rate = value,
            Self::NOTE => self.note = value,
            Self::COPIES => self.copies = value,
            Self::SEED => self.seed = value,
            Self::DELAY => self.delay.set_target(octaves(value.max(SHORTEST))),
            Self::DEPTH => self.depth.set_target(value),
            Self::FEEDBACK => self.feedback.set_target(value),
            Self::SPREAD => self.spread.set_target(value),
            Self::MIX => self.mix.set_target(value),
            Self::OUTPUT => self.output.set_target(value),
            _ => {}
        }
    }

    fn param_glide(&self, index: usize) -> Option<f32> {
        match index {
            Self::DELAY => self.delay.gliding().map(kudelma_dsp::exact::exp2),
            Self::DEPTH => self.depth.gliding(),
            Self::FEEDBACK => self.feedback.gliding(),
            Self::SPREAD => self.spread.gliding(),
            Self::MIX => self.mix.gliding(),
            Self::OUTPUT => self.output.gliding(),
            _ => None,
        }
    }

    /// The middle of the sweep now, for the face's band, and where along the
    /// face's axis each left copy reads.
    fn displays(&self, values: &mut [f32]) {
        values[0] = self.now.0;
        for (value, seconds) in values[1..].iter_mut().zip(self.now.1) {
            *value = face::place(seconds);
        }
    }

    /// Clears the lines, restarts the own phase and the drift at 0, and
    /// snaps the knobs to their targets.
    fn reset(&mut self) {
        for line in &mut self.lines {
            line.reset();
        }
        self.reading.reset(Reading::new(mode_index(self.mode)));
        self.phasor = Phasor::new();
        self.now.1 = [0.0; MOST_COPIES];
        for smoothed in [
            &mut self.delay,
            &mut self.depth,
            &mut self.feedback,
            &mut self.spread,
            &mut self.mix,
            &mut self.output,
        ] {
            smoothed.reset(smoothed.target());
        }
    }
}

#[cfg(test)]
mod tests;
