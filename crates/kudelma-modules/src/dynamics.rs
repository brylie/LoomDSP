//! Dynamics (MT-DYN-01): compress, limit, expand, gate, or duck, with a
//! sidechain. Spec: `docs/design/dynamics-eq-crossover.md`. Explainer:
//! `docs/learn/dynamics-detection.md`. The algorithms are in
//! [`kudelma_dsp::dynamics`] and [`kudelma_dsp::loudness`].

use crate::cached::Cached;
use crate::fx::output_level;
use crate::mix::stereo_port;
use crate::time::MappedKnob;
use kudelma_core::{
    Channels, DisplayKind, DisplayRange, DisplaySpec, Module, ModuleConfig, ModuleDescriptor, ModuleRole, Panel,
    ParamOptions, ParamSpec, PortDefault, PortIo, PortSpec, ProcessContext, SignalType, Widget, input_index,
    output_index, param_index,
};
use kudelma_core::{FillsRole, roles};
use kudelma_dsp::dynamics::{Coefficients, Curve, Detection, Dynamics as Algorithm, Mode, Settings};
use kudelma_dsp::loudness::LevelMatch;
use kudelma_rt::Smoothed;

/// The top of Dynamics' Output: +24 dB as a linear gain, more than other
/// effects, to make up a deep reduction (ADR-0076, rule 2).
const DYNAMICS_OUTPUT_TOP: f32 = 15.848_932;

/// The detector's floor: what the `level` display reads before any sound.
const LEVEL_FLOOR_DB: f32 = -120.0;

/// The modes that use the ratio and the knee: compress and expand.
const SLOPED: &[u32] = &[0, 2];
/// The modes with an attack and a choice of detection: all but limit.
const NOT_LIMIT: &[u32] = &[0, 2, 3, 4];
/// The modes that use the range: expand, gate, and duck.
const RANGED: &[u32] = &[2, 3, 4];
/// The modes that hold: Gate and Duck.
const HELD: &[u32] = &[3, 4];

/// `core.fx.dynamics`: one gain on both sides, from a level and a curve.
pub static DYNAMICS: ModuleDescriptor = ModuleDescriptor {
    id: "core.fx.dynamics",
    version: 2,
    name: "Dynamics",
    category: "Effect",
    family: kudelma_core::Family::FiltersAndEffects,
    description: "Compresses, limits, expands, gates, or ducks a signal, with a sidechain that can come from another signal.",
    inputs: &[
        stereo_port("in", "In", "The signal to process.", Channels::Stereo),
        stereo_port(
            "sidechain",
            "Sidechain",
            "When connected, sets the level instead of the input.",
            Channels::Downmix,
        ),
    ],
    outputs: &[
        stereo_port("out", "Out", "The processed signal.", Channels::Stereo),
        PortSpec {
            name: "factor",
            label: "Factor",
            signal: SignalType::Modulation,
            description: "The factor applied to the signal: 1 when nothing is reduced. It leaves out make-up, match, output, and mix, to drive anything else.",
            default: PortDefault::Value(0.0),
            range: kudelma_core::PortRange::Span(0.0, 1.0),
            channels: Channels::PerChannel,
        },
    ],
    params: &[
        ParamSpec {
            name: "mode",
            label: "Mode",
            description: "What it does about the level.",
            min: 0.0,
            max: 4.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["Compress", "Limit", "Expand", "Gate", "Duck"]),
        ParamSpec {
            name: "threshold",
            label: "Threshold",
            description: "The level where it starts to act.",
            min: -60.0,
            max: 0.0,
            default: -18.0,
            unit: "dB",
            options: ParamOptions::DEFAULT,
        }
.signed()
        .smooth(0.005),
        ParamSpec {
            name: "ratio",
            label: "Ratio",
            description: "How strongly it acts past the threshold.",
            min: 1.0,
            max: 20.0,
            default: 4.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .logarithmic()
        .shown_when("mode", SLOPED),
        ParamSpec {
            name: "knee",
            label: "Knee",
            description: "How gently it starts, as a width around the threshold.",
            min: 0.0,
            max: 24.0,
            default: 6.0,
            unit: "dB",
            options: ParamOptions::DEFAULT,
        }
        .shown_when("mode", SLOPED),
        ParamSpec {
            name: "range",
            label: "Range",
            description: "The most the gain can fall.",
            min: 0.0,
            max: 96.0,
            default: 40.0,
            unit: "dB",
            options: ParamOptions::DEFAULT,
        }
        .shown_when("mode", RANGED),
        ParamSpec {
            name: "attack",
            label: "Attack",
            description: "How fast the gain moves when the signal rises, as one time constant.",
            min: 0.000_1,
            max: 0.2,
            default: 0.01,
            unit: "s",
            options: ParamOptions::DEFAULT,
        }
        .logarithmic()
        .shown_when("mode", NOT_LIMIT),
        ParamSpec {
            name: "hold",
            label: "Hold",
            description: "How long it stays as it is after the signal falls, before the release begins.",
            min: 0.001,
            max: 2.0,
            default: 0.02,
            unit: "s",
            options: ParamOptions::DEFAULT,
        }
        .logarithmic()
        .shown_when("mode", HELD),
        ParamSpec {
            name: "release",
            label: "Release",
            description: "How fast the gain moves when the signal falls, as one time constant.",
            min: 0.01,
            max: 2.0,
            default: 0.15,
            unit: "s",
            options: ParamOptions::DEFAULT,
        }
        .logarithmic(),
        ParamSpec {
            name: "detect",
            label: "Detect",
            description: "How it reads the level: each peak, or the average power.",
            min: 0.0,
            max: 1.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["Peak", "RMS"])
        .shown_when("mode", NOT_LIMIT),
        ParamSpec {
            name: "make_up",
            label: "Make-up",
            description: "Manual leaves the level to Output. Auto make-up, in Compress only, turns the result up by what the curve takes off a 0 dB input, at most 24 dB. Match follows the loudness of the input, so you compare the sound and not the level.",
            min: 0.0,
            max: 2.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["Manual", "Auto", "Match"]),
        output_level("The level after everything else.", DYNAMICS_OUTPUT_TOP, 0.005),
        ParamSpec {
            name: "mix",
            label: "Mix",
            description: "0 is the input alone, and 1 is the processed signal alone.",
            min: 0.0,
            max: 1.0,
            default: 1.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .smooth(0.005),
    ],
    role: ModuleRole::Dsp(|config| Box::new(Dynamics::new(config))),
    // The transfer face, with the mode in its title band and the reduction
    // meter beside it; then Detect and Make-up; then the curve's knobs and
    // the times, mix, and output (dynamics-eq-crossover.md, Dynamics). The
    // Tab order is the mode, the face, the meter, then the rest.
    panel: Panel::new(18, 17, &[
            Widget::face(0, 0, 14, 8, &face::DYNAMICS_FACE),
            Widget::meter(14, 0, "reduction").wide(4).high(8),
            Widget::select(0, 8, "mode").wide(6),
            Widget::two_way(6, 8, "detect").wide(6),
            Widget::select(12, 8, "make_up").wide(6),
            Widget::knob(3, 11, "threshold").captioned("Thresh"),
            Widget::knob(6, 11, "ratio"),
            Widget::knob(9, 11, "knee"),
            Widget::knob(12, 11, "range"),
            Widget::knob(0, 14, "attack"),
            Widget::knob(3, 14, "hold"),
            Widget::knob(6, 14, "release"),
            Widget::knob(12, 14, "mix"),
            Widget::knob(15, 14, "output"),
        ]),
    displays: &[
        DisplaySpec {
            name: "reduction",
            label: "Reduction",
            description: "How far the gain has fallen.",
            kind: DisplayKind::Level,
            range: DisplayRange {
                format: kudelma_core::DisplayFormat::Number { decimals: 1 },
                min: -36.0,
                max: 0.0,
                unit: "dB",
            },
            text: None,
        },
        DisplaySpec {
            name: face::LEVEL,
            label: "Input level",
            description: "The loudest level the detector read in the last call, after the key ceiling: where the face's dot stands.",
            kind: DisplayKind::Level,
            range: DisplayRange {
                format: kudelma_core::DisplayFormat::Number { decimals: 1 },
                min: -120.0,
                max: 24.0,
                unit: "dB",
            },
            text: None,
        },
    ],
    data: &[],
    roles: &[FillsRole::of(&roles::EFFECT)],
};

/// The mode for a parameter value.
#[inline]
fn mode_of(value: f32) -> Mode {
    match value as u32 {
        0 => Mode::Compress,
        1 => Mode::Limit,
        2 => Mode::Expand,
        3 => Mode::Gate,
        _ => Mode::Duck,
    }
}

/// What `make_up` asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Makeup {
    /// `output` alone sets the level.
    Manual,
    /// The curve's make-up gain, in Compress.
    Auto,
    /// The loudness of the input.
    Match,
}

/// The make-up choice for a parameter value.
#[inline]
fn makeup_of(value: f32) -> Makeup {
    if value >= 1.5 {
        Makeup::Match
    } else if value >= 0.5 {
        Makeup::Auto
    } else {
        Makeup::Manual
    }
}

/// State for `core.fx.dynamics`.
#[derive(Clone)]
struct Dynamics {
    sample_rate: f32,
    algorithm: Algorithm,
    level_match: LevelMatch,
    coefficients: Cached<Settings, Coefficients>,
    threshold: Smoothed,
    output: MappedKnob,
    mix: Smoothed,
    /// 0 is off and 1 is on, so Match does not click.
    match_amount: Smoothed,
    /// The make-up gain in dB, smoothed so a change of settings or of `make_up`
    /// does not step.
    makeup_db: Smoothed,
    mode: f32,
    ratio: f32,
    knee: f32,
    range: f32,
    attack: f32,
    hold: f32,
    release: f32,
    detect: f32,
    makeup: f32,
    /// Whether the matcher has run since its last reset.
    match_used: bool,
    /// The lowest gain in dB in the last call.
    reduction: f32,
    /// The loudest detected level in dB in the last call.
    level: f32,
}

impl Dynamics {
    const IN: usize = input_index!(DYNAMICS, "in");
    const SIDECHAIN_IN: usize = input_index!(DYNAMICS, "sidechain");
    const OUT: usize = output_index!(DYNAMICS, "out");
    const GAIN_OUT: usize = output_index!(DYNAMICS, "factor");
    const MODE: usize = param_index!(DYNAMICS, "mode");
    const THRESHOLD: usize = param_index!(DYNAMICS, "threshold");
    const RATIO: usize = param_index!(DYNAMICS, "ratio");
    const KNEE: usize = param_index!(DYNAMICS, "knee");
    const RANGE: usize = param_index!(DYNAMICS, "range");
    const ATTACK: usize = param_index!(DYNAMICS, "attack");
    const HOLD: usize = param_index!(DYNAMICS, "hold");
    const RELEASE: usize = param_index!(DYNAMICS, "release");
    const DETECT: usize = param_index!(DYNAMICS, "detect");
    const MAKEUP: usize = param_index!(DYNAMICS, "make_up");
    const OUTPUT: usize = param_index!(DYNAMICS, "output");
    const MIX: usize = param_index!(DYNAMICS, "mix");

    fn new(config: &ModuleConfig) -> Self {
        let params = DYNAMICS.params;
        let rate = config.sample_rate;
        let smoothed = |index: usize| Smoothed::new(params[index].default, rate, params[index].options.smooth_seconds);
        let settings = Settings {
            curve: Curve {
                mode: mode_of(params[Self::MODE].default),
                threshold_db: params[Self::THRESHOLD].default,
                ratio: params[Self::RATIO].default,
                knee_db: params[Self::KNEE].default,
                range_db: params[Self::RANGE].default,
            },
            detection: Detection::Peak,
            attack_seconds: params[Self::ATTACK].default,
            hold_seconds: params[Self::HOLD].default,
            release_seconds: params[Self::RELEASE].default,
            sample_rate: rate,
        };
        Self {
            sample_rate: rate,
            algorithm: Algorithm::new(rate),
            level_match: LevelMatch::new(rate),
            coefficients: Cached::new(settings, Coefficients::new),
            threshold: smoothed(Self::THRESHOLD),
            output: MappedKnob::new(&params[Self::OUTPUT], rate),
            mix: smoothed(Self::MIX),
            match_amount: Smoothed::new(0.0, rate, 0.005),
            makeup_db: Smoothed::new(0.0, rate, 0.005),
            mode: params[Self::MODE].default,
            ratio: params[Self::RATIO].default,
            knee: params[Self::KNEE].default,
            range: params[Self::RANGE].default,
            attack: params[Self::ATTACK].default,
            hold: params[Self::HOLD].default,
            release: params[Self::RELEASE].default,
            detect: params[Self::DETECT].default,
            makeup: params[Self::MAKEUP].default,
            match_used: false,
            reduction: 0.0,
            level: LEVEL_FLOOR_DB,
        }
    }
}

impl Module for Dynamics {
    /// Takes the running state of another instance (ADR-0022). The engine does
    /// not copy a module with `Stereo` ports, but a replacement can still take over.
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let (threshold, ratio, knee, range) = (
            io.param(Self::THRESHOLD),
            io.param(Self::RATIO),
            io.param(Self::KNEE),
            io.param(Self::RANGE),
        );
        let (mode, attack, hold, release, detect) = (
            io.param(Self::MODE),
            io.param(Self::ATTACK),
            io.param(Self::HOLD),
            io.param(Self::RELEASE),
            io.param(Self::DETECT),
        );
        let (makeup, output, mix) = (io.param(Self::MAKEUP), io.param(Self::OUTPUT), io.param(Self::MIX));
        let sidechained = !io.uses_default(Self::SIDECHAIN_IN);
        let [left_in, right_in] = io.stereo_input(Self::IN);
        let [sidechain, _] = io.stereo_input(Self::SIDECHAIN_IN);
        let frames = left_in.len();
        let ([gain_out], [[left_out, right_out]]) = io.split_outputs([Self::GAIN_OUT], [Self::OUT]);
        let mut reduction = 0.0f32;
        let mut level = LEVEL_FLOOR_DB;
        for i in 0..frames {
            let settings = Settings {
                curve: Curve {
                    mode: mode_of(mode.at_or(i, self.mode)),
                    threshold_db: threshold.at_or(i, self.threshold.tick()),
                    ratio: ratio.at_or(i, self.ratio),
                    knee_db: knee.at_or(i, self.knee),
                    range_db: range.at_or(i, self.range),
                },
                detection: if detect.at_or(i, self.detect) >= 0.5 {
                    Detection::Rms
                } else {
                    Detection::Peak
                },
                attack_seconds: attack.at_or(i, self.attack),
                hold_seconds: hold.at_or(i, self.hold),
                release_seconds: release.at_or(i, self.release),
                sample_rate: self.sample_rate,
            };
            let coefficients = self.coefficients.get(settings, Coefficients::new);
            // A bad sample cannot reach the state.
            let (left, right) = (kudelma_dsp::guard(left_in[i]), kudelma_dsp::guard(right_in[i]));
            let key = if sidechained {
                kudelma_dsp::guard(sidechain[i]).abs()
            } else {
                left.abs().max(right.abs())
            };
            let gain = self.algorithm.tick(key, coefficients);
            reduction = reduction.min(self.algorithm.applied_db());
            level = level.max(self.algorithm.level_db());
            let choice = makeup_of(makeup.at_or(i, self.makeup));
            // Worked out on every frame from the same curve as the gain, so it
            // is the same at any block size.
            self.makeup_db.set_target(if choice == Makeup::Auto {
                settings.curve.makeup_db()
            } else {
                0.0
            });
            let makeup_db = self.makeup_db.tick();
            let makeup = if makeup_db == 0.0 {
                1.0
            } else {
                kudelma_dsp::decibels::db_to_gain(makeup_db)
            };
            let (wet_left, wet_right) = (left * gain * makeup, right * gain * makeup);

            let matching = choice == Makeup::Match;
            self.match_amount.set_target(if matching { 1.0 } else { 0.0 });
            let amount = self.match_amount.tick();
            // A matcher that was off has nothing to say yet.
            let matched = if amount > 0.0 {
                self.match_used = true;
                1.0 + amount * (self.level_match.tick([left, right], [wet_left, wet_right]) - 1.0)
            } else {
                if self.match_used {
                    self.level_match.reset();
                    self.match_used = false;
                }
                1.0
            };

            let blend = mix.at_or(i, self.mix.tick());
            let out_gain = output.at_or(i, self.output.tick());
            let blended = |dry: f32, wet: f32| (dry + blend * (wet * matched - dry)) * out_gain;
            gain_out[i] = gain;
            left_out[i] = blended(left, wet_left);
            right_out[i] = blended(right, wet_right);
        }
        self.reduction = reduction;
        self.level = level;
    }

    fn set_param(&mut self, index: usize, value: f32) {
        match index {
            Self::MODE => self.mode = value,
            Self::THRESHOLD => self.threshold.set_target(value),
            Self::RATIO => self.ratio = value,
            Self::KNEE => self.knee = value,
            Self::RANGE => self.range = value,
            Self::ATTACK => self.attack = value,
            Self::HOLD => self.hold = value,
            Self::RELEASE => self.release = value,
            Self::DETECT => self.detect = value,
            Self::MAKEUP => self.makeup = value,
            Self::OUTPUT => self.output.set_target(value),
            Self::MIX => self.mix.set_target(value),
            _ => {}
        }
    }

    fn param_glide(&self, index: usize) -> Option<f32> {
        match index {
            Self::THRESHOLD => self.threshold.gliding(),
            Self::OUTPUT => self.output.gliding(),
            Self::MIX => self.mix.gliding(),
            _ => None,
        }
    }

    fn reset(&mut self) {
        self.algorithm.reset();
        self.level_match.reset();
        self.match_used = false;
        self.threshold.reset(self.threshold.target());
        self.output.settle();
        self.mix.reset(self.mix.target());
        let choice = makeup_of(self.makeup);
        self.match_amount.reset(if choice == Makeup::Match { 1.0 } else { 0.0 });
        let curve = Curve {
            mode: mode_of(self.mode),
            threshold_db: self.threshold.target(),
            ratio: self.ratio,
            knee_db: self.knee,
            range_db: self.range,
        };
        self.makeup_db
            .reset(if choice == Makeup::Auto { curve.makeup_db() } else { 0.0 });
        self.reduction = 0.0;
        self.level = LEVEL_FLOOR_DB;
    }

    fn displays(&self, values: &mut [f32]) {
        values[0] = self.reduction;
        values[1] = self.level;
    }
}

/// The modules of this set, in the order the registry lists them
/// ([`crate::MODULE_SETS`]). A new module of the set goes here, and
/// nowhere else in the crate's lists. One per line, so two new modules
/// merge (CONTRIBUTING.md, Lists Git can merge).
#[rustfmt::skip]
pub(crate) static MODULES: &[&kudelma_core::ModuleDescriptor] = &[
    &DYNAMICS,
];

mod face;

#[cfg(test)]
mod tests;
