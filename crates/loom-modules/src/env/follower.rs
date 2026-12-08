//! The Envelope follower (MT-ENV-04): the level of a sound as a control
//! signal. Spec: `docs/design/modulation-sources.md`, Envelope follower. The
//! algorithm is [`loom_dsp::dynamics::follower`].

use crate::cached::Cached;
use crate::mix::stereo_port;
use loom_core::{
    Channels, DisplayKind, DisplayRange, DisplaySpec, Module, ModuleConfig, ModuleDescriptor, ModuleRole, Panel,
    ParamOptions, ParamSpec, PortDefault, PortIo, PortSpec, ProcessContext, SignalType, Widget,
};
use loom_dsp::dynamics::Detection;
use loom_dsp::dynamics::follower::{Coefficients, Follower};
use loom_dsp::filter::svf::{self, Svf};
use loom_rt::Smoothed;

/// The filter choices that use the cutoff: all but Off.
const FILTERED: &[u32] = &[1, 2, 3];

/// How far below the threshold the gate falls back, in dB (rule 7).
const GATE_GAP_DB: f32 = 6.0;

/// The level that reads as silence on the `level` display, in dB.
const FLOOR_DB: f32 = -120.0;

/// The filter's damping, 1/Q for a Q of 0.707 (rule 2).
const DAMPING: f32 = std::f32::consts::SQRT_2;

/// `loom.mod.envelope-follower`: the level of a signal as a control signal,
/// with a gate while it is loud.
pub static ENVELOPE_FOLLOWER: ModuleDescriptor = ModuleDescriptor {
    id: "loom.mod.envelope-follower",
    version: 1,
    name: "Envelope follower",
    category: "Modulation source",
    family: loom_core::Family::Modulation,
    description: "Follows how loud a sound is and gives the level out as a control signal, with a gate while it is above a threshold.",
    inputs: &[stereo_port(
        "in",
        "In",
        "The sound to follow. A stereo cable is followed by its louder side.",
        Channels::Stereo,
    )],
    outputs: &[
        PortSpec {
            name: "out",
            label: "Out",
            signal: SignalType::Modulation,
            description: "The level, as a linear amplitude: a full-scale sine reads 1 in Peak.",
            default: PortDefault::Value(0.0),
            range: loom_core::PortRange::Span(0.0, 1.0),
            channels: Channels::PerChannel,
        },
        PortSpec {
            name: "gate",
            label: "Gate",
            signal: SignalType::Gate,
            description: "High while the level is above the threshold; it falls 6 dB below it.",
            default: PortDefault::Value(0.0),
            range: loom_core::PortRange::Signal,
            channels: Channels::PerChannel,
        },
    ],
    params: &[
        ParamSpec {
            name: "detect",
            label: "Detect",
            description: "Peak follows each sample's size; RMS follows the power, closer to how loud it sounds.",
            min: 0.0,
            max: 1.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["Peak", "RMS"]),
        ParamSpec {
            name: "attack",
            label: "Attack",
            description: "How fast the level rises: the time to cover 63% of a step up.",
            min: 0.0001,
            max: 1.0,
            default: 0.01,
            unit: "s",
            options: ParamOptions::DEFAULT,
        }
        .logarithmic(),
        ParamSpec {
            name: "release",
            label: "Release",
            description: "How fast the level falls: the time to cover 63% of a step down.",
            min: 0.001,
            max: 5.0,
            default: 0.15,
            unit: "s",
            options: ParamOptions::DEFAULT,
        }
        .logarithmic(),
        ParamSpec {
            name: "gain",
            label: "Gain",
            description: "Turns the sound up or down before it is followed.",
            min: 0.0,
            max: 15.848_932,
            default: 1.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .decibels()
        .smooth(0.005),
        ParamSpec {
            name: "filter",
            label: "Filter",
            description: "Chooses what part of the sound is followed: cut the highs to follow a bass, the lows to follow cymbals.",
            min: 0.0,
            max: 3.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["Off", "Low-pass", "Band-pass", "High-pass"]),
        ParamSpec {
            name: "cutoff",
            label: "Cutoff",
            description: "The filter's frequency.",
            min: 20.0,
            max: 20_000.0,
            default: 1_000.0,
            unit: "Hz",
            options: ParamOptions::DEFAULT,
        }
        .logarithmic()
        .smooth(0.005)
        .shown_when("filter", FILTERED),
        ParamSpec {
            name: "threshold",
            label: "Threshold",
            description: "The level above which the gate is high.",
            min: -60.0,
            max: 0.0,
            default: -30.0,
            unit: "dB",
            options: ParamOptions::DEFAULT,
        },
    ],
    role: ModuleRole::Dsp(|config| Box::new(EnvelopeFollower::new(config))),
    panel: Panel::new(
        18,
        6,
        &[
            Widget::select(0, 0, "detect"),
            Widget::select(6, 0, "filter"),
            // The meter at the end, beside the controls that set what it
            // shows (panels.md, Panel layout, rule 4).
            Widget::meter(15, 0, "level"),
            Widget::knob(0, 2, "attack"),
            Widget::knob(3, 2, "release"),
            Widget::knob(6, 2, "gain"),
            Widget::knob(9, 2, "threshold").captioned("Thresh"),
            Widget::knob(12, 2, "cutoff"),
        ],
    ),
    displays: &[DisplaySpec {
        name: "level",
        label: "Level",
        description: "The level being followed.",
        kind: DisplayKind::Level,
        range: DisplayRange {
            format: loom_core::DisplayFormat::Number { decimals: 1 },
            min: -60.0,
            max: 0.0,
            unit: "dB",
        },
        text: None,
    }],
    data: &[],
    roles: &[],
};

/// The filter in front of the detector.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Filter {
    Off,
    LowPass,
    BandPass,
    HighPass,
}

impl Filter {
    /// The choice for a parameter value; a modulated value rounds.
    fn of(value: f32) -> Self {
        match value.round() as i32 {
            1 => Self::LowPass,
            2 => Self::BandPass,
            3 => Self::HighPass,
            _ => Self::Off,
        }
    }
}

/// The settings the follower's shares come from.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Times {
    attack: f32,
    release: f32,
    sample_rate: f32,
}

/// The shares for some times.
fn shares(times: Times) -> Coefficients {
    Coefficients::new(times.attack, times.release, times.sample_rate)
}

/// The filter's coefficients for a cutoff, with the sample rate it needs.
fn filter_coefficients((cutoff, sample_rate): (f32, f32)) -> svf::Coefficients {
    svf::Coefficients::new(cutoff, DAMPING, sample_rate)
}

/// State for `loom.mod.envelope-follower`.
#[derive(Clone)]
struct EnvelopeFollower {
    sample_rate: f32,
    follower: Follower,
    /// One filter for each side.
    filters: [Svf; 2],
    coefficients: Cached<Times, Coefficients>,
    filter_coefficients: Cached<(f32, f32), svf::Coefficients>,
    gain: Smoothed,
    cutoff: Smoothed,
    detect: f32,
    attack: f32,
    release: f32,
    filter: f32,
    threshold: f32,
    /// Whether the gate is high, kept between frames for its two thresholds.
    open: bool,
    /// The last level, in dB, for the display.
    level_db: f32,
}

impl EnvelopeFollower {
    const DETECT: usize = ENVELOPE_FOLLOWER.param_index("detect").unwrap();
    const ATTACK: usize = ENVELOPE_FOLLOWER.param_index("attack").unwrap();
    const RELEASE: usize = ENVELOPE_FOLLOWER.param_index("release").unwrap();
    const GAIN: usize = ENVELOPE_FOLLOWER.param_index("gain").unwrap();
    const FILTER: usize = ENVELOPE_FOLLOWER.param_index("filter").unwrap();
    const CUTOFF: usize = ENVELOPE_FOLLOWER.param_index("cutoff").unwrap();
    const THRESHOLD: usize = ENVELOPE_FOLLOWER.param_index("threshold").unwrap();
    const IN: usize = ENVELOPE_FOLLOWER.input_index("in").unwrap();
    const OUT: usize = ENVELOPE_FOLLOWER.output_index("out").unwrap();
    const GATE_OUT: usize = ENVELOPE_FOLLOWER.output_index("gate").unwrap();

    /// A follower at silence with the default parameters.
    fn new(config: &ModuleConfig) -> Self {
        let params = ENVELOPE_FOLLOWER.params;
        let rate = config.sample_rate;
        let smoothed = |index: usize| Smoothed::new(params[index].default, rate, params[index].options.smooth_seconds);
        let times = Times {
            attack: params[Self::ATTACK].default,
            release: params[Self::RELEASE].default,
            sample_rate: rate,
        };
        Self {
            sample_rate: rate,
            follower: Follower::new(),
            filters: [Svf::new(); 2],
            coefficients: Cached::new(times, shares),
            filter_coefficients: Cached::new((params[Self::CUTOFF].default, rate), filter_coefficients),
            gain: smoothed(Self::GAIN),
            cutoff: smoothed(Self::CUTOFF),
            detect: params[Self::DETECT].default,
            attack: times.attack,
            release: times.release,
            filter: params[Self::FILTER].default,
            threshold: params[Self::THRESHOLD].default,
            open: false,
            level_db: FLOOR_DB,
        }
    }
}

/// A linear level in dB, floored at [`FLOOR_DB`].
fn decibels(level: f32) -> f32 {
    if level > 0.0 {
        (20.0 * level.log10()).max(FLOOR_DB)
    } else {
        FLOOR_DB
    }
}

impl Module for EnvelopeFollower {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        loom_core::copy_state(self, other)
    }

    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let (detect, attack, release, gain) = (
            io.param(Self::DETECT),
            io.param(Self::ATTACK),
            io.param(Self::RELEASE),
            io.param(Self::GAIN),
        );
        let (filter, cutoff, threshold) = (
            io.param(Self::FILTER),
            io.param(Self::CUTOFF),
            io.param(Self::THRESHOLD),
        );
        let [left_in, right_in] = io.stereo_input(Self::IN);
        let frames = left_in.len();
        let ([out, gate_out], []) = io.split_outputs([Self::OUT, Self::GATE_OUT], []);
        for i in 0..frames {
            let detection = if detect.at_or(i, self.detect) >= 0.5 {
                Detection::Rms
            } else {
                Detection::Peak
            };
            let coefficients = self.coefficients.get(
                Times {
                    attack: attack.at_or(i, self.attack),
                    release: release.at_or(i, self.release),
                    sample_rate: self.sample_rate,
                },
                shares,
            );
            let gain = gain.at_or(i, self.gain.tick()).max(0.0);
            // Rule 9: a bad sample never reaches the filters.
            let sides = [loom_dsp::guard(left_in[i]) * gain, loom_dsp::guard(right_in[i]) * gain];
            let filter = Filter::of(filter.at_or(i, self.filter));
            let cutoff = cutoff.at_or(i, self.cutoff.tick());
            let key = if filter == Filter::Off {
                sides[0].abs().max(sides[1].abs())
            } else {
                let c = self.filter_coefficients.get(
                    (cutoff.clamp(20.0, 0.45 * self.sample_rate), self.sample_rate),
                    filter_coefficients,
                );
                let mut key = 0.0f32;
                for (side, state) in sides.into_iter().zip(&mut self.filters) {
                    let o = state.tick(side, c);
                    let y = match filter {
                        Filter::LowPass => o.low,
                        Filter::BandPass => o.band,
                        _ => o.high,
                    };
                    key = key.max(loom_dsp::guard(y).abs());
                }
                key
            };
            let level = self.follower.tick(key, detection, coefficients);
            let level_db = decibels(level);
            let threshold = threshold.at_or(i, self.threshold);
            if level_db > threshold {
                self.open = true;
            } else if level_db < threshold - GATE_GAP_DB {
                self.open = false;
            }
            out[i] = level;
            gate_out[i] = f32::from(u8::from(self.open));
            self.level_db = level_db;
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        match index {
            Self::DETECT => self.detect = value,
            Self::ATTACK => self.attack = value,
            Self::RELEASE => self.release = value,
            Self::GAIN => self.gain.set_target(value),
            Self::FILTER => self.filter = value,
            Self::CUTOFF => self.cutoff.set_target(value),
            Self::THRESHOLD => self.threshold = value,
            _ => {}
        }
    }

    fn param_glide(&self, index: usize) -> Option<f32> {
        match index {
            Self::GAIN => self.gain.gliding(),
            Self::CUTOFF => self.cutoff.gliding(),
            _ => None,
        }
    }

    fn reset(&mut self) {
        self.follower.reset();
        for filter in &mut self.filters {
            filter.reset();
        }
        self.gain.reset(self.gain.target());
        self.cutoff.reset(self.cutoff.target());
        self.open = false;
        self.level_db = FLOOR_DB;
    }

    fn displays(&self, values: &mut [f32]) {
        values[0] = self.level_db;
    }
}

#[cfg(test)]
mod tests;
