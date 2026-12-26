//! The Envelope follower (MT-ENV-04): the level of a sound as a control
//! signal. Spec: `docs/design/modulation-sources.md`, Envelope follower. The
//! algorithm is [`kudelma_dsp::dynamics::follower`].

use crate::cached::Cached;
use crate::mix::stereo_port;
use kudelma_core::signal::pitch;
use kudelma_core::{
    BlockFlag, Channels, DisplayKind, DisplayRange, DisplaySpec, Module, ModuleConfig, ModuleDescriptor, ModuleRole,
    Panel, PanelRead, ParamOptions, ParamSpec, PortDefault, PortIo, PortSpec, ProcessContext, SignalType, Widget,
    input_index, output_index, param_index,
};
use kudelma_dsp::dynamics::Detection;
use kudelma_dsp::dynamics::follower::{Coefficients, Follower};
use kudelma_dsp::filter::svf::{self, Svf};
use kudelma_rt::Smoothed;

/// The filter choices that use the cutoff: all but Off.
const FILTERED: &[u32] = &[1, 2, 3];

/// The largest sample the detector reads, +24 dB: a full-scale sound at the
/// top of Gain. A larger one is held here, so a huge peak leaves a level the
/// release brings down (rule 9).
const MAX_LEVEL: f32 = 15.848_932;

/// How far below the threshold the gate falls back, in dB (rule 7).
const GATE_GAP_DB: f32 = 6.0;

/// The level in dB that silence reads as, below any threshold.
const FLOOR_DB: f32 = -120.0;

/// The filter's damping, 1/Q for a Q of 0.707 (rule 2).
const DAMPING: f32 = std::f32::consts::SQRT_2;

/// `core.mod.envelope-follower`: the level of a signal as a control signal,
/// with a gate while it is loud.
pub static ENVELOPE_FOLLOWER: ModuleDescriptor = ModuleDescriptor {
    id: "core.mod.envelope-follower",
    version: 1,
    name: "Envelope Follower",
    category: "Modulation source",
    family: kudelma_core::Family::Modulation,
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
            description: "The level: 0 to 1 for a sound up to full scale at 0 dB Gain, higher for a louder sound or more Gain. A full-scale sine reads 1 in Peak with a short attack.",
            default: PortDefault::Value(0.0),
            // The usual range at unity Gain. A range is a hint, never a
            // limit (port-ranges.md), and Gain above 0 dB can read up to
            // +24 dB, but spanning that would leave a scope of a normal
            // level near the floor.
            range: kudelma_core::PortRange::Span(0.0, 1.0),
            channels: Channels::PerChannel,
        },
        PortSpec {
            name: "gate",
            label: "Gate",
            signal: SignalType::Gate,
            description: "High while the level is above the threshold. It stays high until the level drops a little below it (6 dB).",
            default: PortDefault::Value(0.0),
            range: kudelma_core::PortRange::Signal,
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
            description: "How fast the level rises: the time to cover 63% of a step up. In RMS the times apply to the power.",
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
            description: "How fast the level falls: the time to cover 63% of a step down. In RMS the times apply to the power.",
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
        .choices(&["Off", "Low-pass", "Band-pass", "High-pass"])
        .off_is_a_choice("The other names are three kinds of filter, not amounts of one."),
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
        }
.signed(),
    ],
    role: ModuleRole::Dsp(|config| Box::new(EnvelopeFollower::new(config))),
    panel: Panel::new(21, 6, &[
            Widget::select(0, 0, "filter").wide(9),
            Widget::two_way(9, 0, "detect").wide(9),
            // The knobs stand under the lists that go with them: the filter's
            // cutoff, the gain, and the attack under Filter, the release and
            // the threshold under Detect.
            Widget::knob(0, 3, "cutoff"),
            Widget::knob(3, 3, "gain"),
            Widget::knob(6, 3, "attack"),
            Widget::knob(10, 3, "release"),
            Widget::knob(14, 3, "threshold").captioned("Thresh"),
            Widget::light(0, 0, "gate").beside("gate"),

            // The meter at the end, beside the controls that set what it
            // shows (panels.md, Panel layout, rule 4). It meters `out`, so
            // it reads the level in dB from the bottom, as an output meter.
            Widget::meter(18, 0, "out").captioned("Level"),
        ])
    .spoken(spoken_line),
    displays: &[DisplaySpec {
        name: "gate",
        label: "Gate",
        description: "Lit while the level is above the threshold.",
        // A short hit can open and close the gate inside one block, so the
        // gate kind latches it.
        kind: DisplayKind::Gate,
        range: DisplayRange::UNIT,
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

/// State for `core.mod.envelope-follower`.
#[derive(Clone)]
struct EnvelopeFollower {
    sample_rate: f32,
    /// One follower for each side; the output is the larger level (rule 5).
    followers: [Follower; 2],
    /// The detection the followers' state was last read in, so a switch
    /// converts it.
    detection: Detection,
    /// Whether the filter ran on the last frame, so the filters start from
    /// rest when it turns on.
    filtering: bool,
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
    /// Whether the gate was high at a frame of the block, for its lamp.
    lit: BlockFlag,
}

impl EnvelopeFollower {
    const DETECT: usize = param_index!(ENVELOPE_FOLLOWER, "detect");
    const ATTACK: usize = param_index!(ENVELOPE_FOLLOWER, "attack");
    const RELEASE: usize = param_index!(ENVELOPE_FOLLOWER, "release");
    const GAIN: usize = param_index!(ENVELOPE_FOLLOWER, "gain");
    const FILTER: usize = param_index!(ENVELOPE_FOLLOWER, "filter");
    const CUTOFF: usize = param_index!(ENVELOPE_FOLLOWER, "cutoff");
    const THRESHOLD: usize = param_index!(ENVELOPE_FOLLOWER, "threshold");
    const IN: usize = input_index!(ENVELOPE_FOLLOWER, "in");
    const OUT: usize = output_index!(ENVELOPE_FOLLOWER, "out");
    const GATE_OUT: usize = output_index!(ENVELOPE_FOLLOWER, "gate");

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
            followers: [Follower::new(); 2],
            detection: Detection::Peak,
            filtering: false,
            filters: [Svf::new(); 2],
            coefficients: Cached::new(times, shares),
            filter_coefficients: Cached::new((params[Self::CUTOFF].default, rate), filter_coefficients),
            gain: smoothed(Self::GAIN),
            // Smoothed in the pitch domain, so a sweep moves evenly per
            // octave, as the engine glides a logarithmic knob.
            cutoff: Smoothed::new(
                pitch::from_hz(params[Self::CUTOFF].default),
                rate,
                params[Self::CUTOFF].options.smooth_seconds,
            ),
            detect: params[Self::DETECT].default,
            attack: times.attack,
            release: times.release,
            filter: params[Self::FILTER].default,
            threshold: params[Self::THRESHOLD].default,
            open: false,
            lit: BlockFlag::default(),
        }
    }
}

/// "Envelope follower. Peak, attack 10.0 ms, release 150 ms. Gate open."
fn spoken_line(read: &PanelRead<'_>) -> String {
    let params = read.params;
    let detect = ENVELOPE_FOLLOWER.params[EnvelopeFollower::DETECT]
        .choice_name(params[EnvelopeFollower::DETECT])
        .unwrap_or("Peak");
    let time = |index: usize| kudelma_core::seconds_text(f64::from(params[index]), None);
    let gate = if read.displays[0] >= 0.5 { "open" } else { "closed" };
    format!(
        "Envelope follower. {detect}, attack {}, release {}. Gate {gate}.",
        time(EnvelopeFollower::ATTACK),
        time(EnvelopeFollower::RELEASE)
    )
}

/// A linear level in dB, floored at [`FLOOR_DB`].
fn decibels(level: f32) -> f32 {
    if level > 0.0 {
        kudelma_dsp::decibels::gain_to_db(level).max(FLOOR_DB)
    } else {
        FLOOR_DB
    }
}

impl Module for EnvelopeFollower {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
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
            if detection != self.detection {
                for follower in &mut self.followers {
                    follower.switch_detection(self.detection, detection);
                }
                self.detection = detection;
            }
            let gain = gain.at_or(i, self.gain.tick()).max(0.0);
            // Rule 9: a bad sample never reaches the filters, and a sample
            // past +24 dB is held there.
            let side = |x: f32| (kudelma_dsp::guard(x) * gain).clamp(-MAX_LEVEL, MAX_LEVEL);
            let mut sides = [side(left_in[i]), side(right_in[i])];
            let filter = Filter::of(filter.at_or(i, self.filter));
            // The smoother moves even while the filter is off, so it is
            // where the knob is when the filter turns on.
            let cutoff_pitch = self.cutoff.tick();
            if filter == Filter::Off {
                self.filtering = false;
            } else {
                if !self.filtering {
                    // The filters did not run while off: start them at rest,
                    // not from what they held when they last ran.
                    for state in &mut self.filters {
                        state.reset();
                    }
                    self.filtering = true;
                }
                let cutoff = cutoff.at_or(i, pitch::to_hz(cutoff_pitch));
                let c = self.filter_coefficients.get(
                    (cutoff.clamp(20.0, 0.45 * self.sample_rate), self.sample_rate),
                    filter_coefficients,
                );
                for (side, state) in sides.iter_mut().zip(&mut self.filters) {
                    let o = state.tick(*side, c);
                    *side = kudelma_dsp::guard(match filter {
                        Filter::LowPass => o.low,
                        Filter::BandPass => o.band,
                        _ => o.high,
                    });
                }
            }
            // Each side is followed on its own, and the louder one is the
            // level (rule 5).
            let [left, right] = &mut self.followers;
            let level = left
                .tick(sides[0], detection, coefficients)
                .max(right.tick(sides[1], detection, coefficients));
            let level_db = decibels(level);
            let threshold = threshold.at_or(i, self.threshold);
            if level_db > threshold {
                self.open = true;
            } else if level_db < threshold - GATE_GAP_DB {
                self.open = false;
            }
            out[i] = level;
            gate_out[i] = f32::from(u8::from(self.open));
            self.lit.record(self.open);
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        match index {
            Self::DETECT => self.detect = value,
            Self::ATTACK => self.attack = value,
            Self::RELEASE => self.release = value,
            Self::GAIN => self.gain.set_target(value),
            Self::FILTER => self.filter = value,
            Self::CUTOFF => self.cutoff.set_target(pitch::from_hz(value)),
            Self::THRESHOLD => self.threshold = value,
            _ => {}
        }
    }

    fn param_glide(&self, index: usize) -> Option<f32> {
        match index {
            Self::GAIN => self.gain.gliding(),
            Self::CUTOFF => self.cutoff.gliding().map(pitch::to_hz),
            _ => None,
        }
    }

    fn reset(&mut self) {
        for follower in &mut self.followers {
            follower.reset();
        }
        self.filtering = false;
        for filter in &mut self.filters {
            filter.reset();
        }
        self.gain.reset(self.gain.target());
        self.cutoff.reset(self.cutoff.target());
        self.open = false;
        // Defensive: the engine takes the flag after each block, so it is
        // almost always empty here (telemetry.md, Gate values, rule 6).
        self.lit.clear();
    }

    fn displays(&self, values: &mut [f32]) {
        values[0] = self.lit.take();
    }
}

#[cfg(test)]
mod tests;
