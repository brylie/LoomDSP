//! Delay line and all-pass filter (`FR-LIB-06`, `MT-DELAY-02`, `MT-DELAY-03`).
//!
//! Spec: `docs/design/delay.md`. Theory: `docs/learn/delays-and-interpolation.md`.
//!
//! Both modules allocate their circular buffer on the control thread when the
//! module is created (`NFR-RT-02`), never in `process`, and share a 4-point
//! Catmull-Rom (cubic Hermite) fractional-delay reader.

use loom_core::{
    Channels, DisplayKind, DisplayRange, DisplaySpec, Module, ModuleConfig, ModuleDescriptor, ModuleRole, Panel,
    ParamMapper, ParamOptions, ParamSpec, PortDefault, PortIo, PortSpec, ProcessContext, SignalType, Widget,
};
use loom_core::{FillsRole, roles};
use loom_dsp::delay;
use loom_rt::Smoothed;

mod taps;

/// `loom.fx.delay-line`: interpolated delay line (`MT-DELAY-02`).
pub static DELAY: ModuleDescriptor = ModuleDescriptor {
    id: "loom.fx.delay-line",
    version: 1,
    name: "Delay Line",
    category: "Effect",
    family: loom_core::Family::FiltersAndEffects,
    description: "Plays its input back after a set time, for echoes, chorus, and feedback. The time input adds seconds to the time knob.",
    inputs: &[
        PortSpec {
            name: "in",
            label: "In",
            signal: SignalType::Audio,
            description: "The signal to delay.",
            default: PortDefault::Value(0.0),
            range: loom_core::PortRange::Signal,
            channels: Channels::PerChannel,
        },
        PortSpec {
            name: "time",
            label: "Time",
            signal: SignalType::Modulation,
            description: "Adds to the delay time, in seconds.",
            default: PortDefault::Value(0.0),
            range: loom_core::PortRange::Signal,
            channels: Channels::Downmix,
        },
    ],
    outputs: &[PortSpec {
        name: "out",
        label: "Out",
        signal: SignalType::Audio,
        description: "The delayed signal.",
        default: PortDefault::Value(0.0),
        range: loom_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }],
    params: &[ParamSpec {
        name: "time",
        label: "Time",
        description: "How long the signal is delayed.",
        min: 0.0001,
        max: 2.0,
        default: 0.2,
        unit: "s",
        options: ParamOptions::DEFAULT,
    }
    .logarithmic()
    .smooth(0.01)],
    role: ModuleRole::Dsp(|config| Box::new(Delay::new(config))),
    panel: Panel::new(
        9,
        8,
        &[Widget::face(0, 0, 9, 5, &taps::LINE_FACE), Widget::knob(3, 5, "time")],
    ),
    displays: &[time_now(2.0)],
    data: &[],
    roles: &[FillsRole::of(&roles::EFFECT)],
};

/// `loom.filter.allpass`: Schroeder delay-line all-pass filter (`MT-DELAY-03`).
pub static ALLPASS: ModuleDescriptor = ModuleDescriptor {
    id: "loom.filter.allpass",
    version: 1,
    name: "All-Pass",
    category: "Filter",
    family: loom_core::Family::FiltersAndEffects,
    description: "A delay-based filter that passes every frequency at the same level but smears their timing. Chains of them build reverbs and diffusers.",
    inputs: &[
        PortSpec {
            name: "in",
            label: "In",
            signal: SignalType::Audio,
            description: "The signal to pass through the filter.",
            default: PortDefault::Value(0.0),
            range: loom_core::PortRange::Signal,
            channels: Channels::PerChannel,
        },
        PortSpec {
            name: "time",
            label: "Time",
            signal: SignalType::Modulation,
            description: "Adds to the delay time, in seconds.",
            default: PortDefault::Value(0.0),
            range: loom_core::PortRange::Signal,
            channels: Channels::Downmix,
        },
    ],
    outputs: &[PortSpec {
        name: "out",
        label: "Out",
        signal: SignalType::Audio,
        description: "The all-pass filtered signal.",
        default: PortDefault::Value(0.0),
        range: loom_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }],
    params: &[
        ParamSpec {
            name: "time",
            label: "Time",
            description: "Delay time of the all-pass loop.",
            min: 0.0001,
            max: 0.2,
            default: 0.01,
            unit: "s",
            options: ParamOptions::DEFAULT,
        }
        .logarithmic()
        .smooth(0.01),
        ParamSpec {
            name: "gain",
            label: "Gain",
            description: "Feedback and feed-forward coefficient. 0 is a plain delay.",
            min: -0.95,
            max: 0.95,
            default: 0.5,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .smooth(0.005),
    ],
    role: ModuleRole::Dsp(|config| Box::new(Allpass::new(config))),
    panel: Panel::new(
        9,
        9,
        &[
            Widget::face(0, 0, 9, 6, &taps::PASS_FACE),
            Widget::knob(1, 6, "time"),
            Widget::knob(5, 6, "gain"),
        ],
    ),
    displays: &[time_now(0.2)],
    data: &[],
    roles: &[FillsRole::of(&roles::EFFECT)],
};

/// The time a line plays now, in seconds, up to `most`: the knob plus the
/// Time input, clamped to the shortest and longest times the line reads
/// (delay.md). The taps face's stem and band read it.
const fn time_now(most: f32) -> DisplaySpec {
    DisplaySpec {
        name: "time_now",
        label: "Time now",
        description: "The time it plays now, after the Time input and its shortest and longest times.",
        kind: DisplayKind::Level,
        range: DisplayRange {
            format: loom_core::DisplayFormat::Number { decimals: 3 },
            min: 0.0,
            max: most,
            unit: "s",
        },
        // Its words go where the value goes, so a sub-patch surface that
        // exposes it shows a readout in the one format for seconds, not a
        // light (delay.md).
        text: Some(time_now_text),
    }
}

/// A line's `time_now` in the one format for seconds: "200 ms".
fn time_now_text(read: &loom_core::PanelRead<'_>) -> String {
    let seconds = read.displays.first().copied().unwrap_or(0.0);
    loom_core::seconds_text(f64::from(seconds), None)
}

/// A logarithmic time knob, shared with the Reverb's Decay. It glides in its
/// 0 to 1 position, as the engine's fill does, and at rest it is the knob's
/// exact value, not one that went through the position and back
/// (modulation.md, rule 9).
#[derive(Clone, Copy)]
pub(crate) struct TimeKnob {
    /// The position, smoothed.
    position: Smoothed,
    /// The knob's exact value.
    seconds: f32,
    mapper: ParamMapper,
}

impl TimeKnob {
    /// A knob at rest on its default.
    pub(crate) fn new(spec: &ParamSpec, sample_rate: f32) -> Self {
        Self {
            position: Smoothed::new(spec.normalize(spec.default), sample_rate, spec.options.smooth_seconds),
            seconds: spec.default,
            mapper: spec.mapper(),
        }
    }

    /// Advances one sample and returns the time in seconds.
    #[inline]
    pub(crate) fn tick(&mut self) -> f32 {
        let position = self.position.tick();
        if position == self.position.target() {
            self.seconds
        } else {
            self.mapper.denormalize(position)
        }
    }

    /// Sets the time to glide to.
    pub(crate) fn set_target(&mut self, seconds: f32) {
        self.position.set_target(self.mapper.spec().normalize(seconds));
        self.seconds = seconds;
    }

    /// The time it is gliding through, or `None` at rest.
    pub(crate) fn gliding(&self) -> Option<f32> {
        self.position
            .gliding()
            .map(|position| self.mapper.denormalize(position))
    }

    /// Jumps to the time it glides to.
    pub(crate) fn settle(&mut self) {
        self.position.reset(self.position.target());
    }

    /// The knob's exact value, in seconds: the time it glides to.
    pub(crate) fn seconds(&self) -> f32 {
        self.seconds
    }
}

/// Runtime state for `loom.fx.delay-line`.
struct Delay {
    sample_rate: f64,
    time: TimeKnob,
    buffer: delay::DelayLine,
    /// The time the last frame read at, in seconds: its `time_now`.
    time_now: f32,
}

impl Delay {
    const TIME: usize = DELAY.param_index("time").unwrap();

    /// Creates a `Delay` with its buffer sized for `DELAY.params[Self::TIME].max`.
    fn new(config: &ModuleConfig) -> Self {
        let spec = &DELAY.params[Self::TIME];
        Self {
            sample_rate: f64::from(config.sample_rate),
            time: TimeKnob::new(spec, config.sample_rate),
            buffer: delay::DelayLine::new(spec.max, config.sample_rate),
            time_now: spec.default,
        }
    }
}

impl Module for Delay {
    /// Takes the running state of another instance, buffer included
    /// (ADR-0022). The buffer is copied into this one's, so nothing is
    /// allocated.
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        let Some(other) = other.as_any().downcast_ref::<Self>() else {
            return false;
        };
        if !self.buffer.copy_from(&other.buffer) {
            return false;
        }
        self.sample_rate = other.sample_rate;
        self.time = other.time;
        self.time_now = other.time_now;
        true
    }

    /// Processes a block of audio through the interpolated delay line.
    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let time_modulated = io.param(Self::TIME);
        let ([input, time_in], [out]) = io.split::<2, 1>();
        let mut last = None;
        for i in 0..input.len() {
            let base_time = time_modulated.at_or(i, self.time.tick());
            let raw_samples = (f64::from(base_time) + f64::from(time_in[i])) * self.sample_rate;
            // A bad sample must not come out again one delay time later (#127).
            let x = loom_dsp::guard(input[i]);
            out[i] = self.buffer.tick(x, raw_samples);
            last = Some(raw_samples);
        }
        if let Some(raw_samples) = last {
            self.time_now = (self.buffer.tick_samples(raw_samples) / self.sample_rate) as f32;
        }
    }

    /// Publishes `time_now`, the last frame's time.
    fn displays(&self, values: &mut [f32]) {
        values[0] = self.time_now;
    }

    /// Updates the target delay time in normalised 0..1 knob position.
    fn set_param(&mut self, index: usize, value: f32) {
        if index == Self::TIME {
            self.time.set_target(value);
        }
    }

    /// Reports the current gliding delay time in seconds while the smoother is moving.
    fn param_glide(&self, index: usize) -> Option<f32> {
        if index == Self::TIME { self.time.gliding() } else { None }
    }

    /// Clears the delay buffer and settles the delay-time smoother. Its
    /// `time_now` is then the knob's time, through the line's clamp, so the
    /// readout shows the knob before the first frame runs.
    fn reset(&mut self) {
        self.buffer.reset();
        self.time.settle();
        let raw = f64::from(self.time.seconds()) * self.sample_rate;
        self.time_now = (self.buffer.tick_samples(raw) / self.sample_rate) as f32;
    }
}

/// Runtime state for `loom.filter.allpass`.
struct Allpass {
    sample_rate: f64,
    time: TimeKnob,
    gain: Smoothed,
    buffer: delay::Allpass,
    /// The time the last frame read at, in seconds: its `time_now`.
    time_now: f32,
}

impl Allpass {
    const TIME: usize = ALLPASS.param_index("time").unwrap();
    const GAIN: usize = ALLPASS.param_index("gain").unwrap();

    /// Creates an `Allpass` with its buffer sized for `ALLPASS.params[Self::TIME].max`.
    fn new(config: &ModuleConfig) -> Self {
        let time_spec = &ALLPASS.params[Self::TIME];
        let gain_spec = &ALLPASS.params[Self::GAIN];
        Self {
            sample_rate: f64::from(config.sample_rate),
            time: TimeKnob::new(time_spec, config.sample_rate),
            gain: Smoothed::new(gain_spec.default, config.sample_rate, gain_spec.options.smooth_seconds),
            buffer: delay::Allpass::new(time_spec.max, config.sample_rate),
            time_now: time_spec.default,
        }
    }
}

impl Module for Allpass {
    /// Takes the running state of another instance, buffer included
    /// (ADR-0022). The buffer is copied into this one's, so nothing is
    /// allocated.
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        let Some(other) = other.as_any().downcast_ref::<Self>() else {
            return false;
        };
        if !self.buffer.copy_from(&other.buffer) {
            return false;
        }
        self.sample_rate = other.sample_rate;
        self.time = other.time;
        self.gain = other.gain;
        self.time_now = other.time_now;
        true
    }

    /// Processes a block of audio through the Schroeder delay-line all-pass filter.
    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let time_modulated = io.param(Self::TIME);
        let gain_modulated = io.param(Self::GAIN);
        let ([input, time_in], [out]) = io.split::<2, 1>();
        let mut last = None;
        for i in 0..input.len() {
            let base_time = time_modulated.at_or(i, self.time.tick());
            let gain = gain_modulated.at_or(i, self.gain.tick()).clamp(-0.95, 0.95);
            let raw_samples = (f64::from(base_time) + f64::from(time_in[i])) * self.sample_rate;
            out[i] = self.buffer.tick(loom_dsp::guard(input[i]), raw_samples, gain);
            last = Some(raw_samples);
        }
        if let Some(raw_samples) = last {
            self.time_now = (self.buffer.tick_samples(raw_samples) / self.sample_rate) as f32;
        }
    }

    /// Publishes `time_now`, the last frame's time.
    fn displays(&self, values: &mut [f32]) {
        values[0] = self.time_now;
    }

    /// Updates the target delay time or all-pass gain.
    fn set_param(&mut self, index: usize, value: f32) {
        match index {
            Self::TIME => self.time.set_target(value),
            Self::GAIN => self.gain.set_target(value),
            _ => {}
        }
    }

    /// Reports the current gliding parameter value while its smoother is moving.
    fn param_glide(&self, index: usize) -> Option<f32> {
        match index {
            Self::TIME => self.time.gliding(),
            Self::GAIN => self.gain.gliding(),
            _ => None,
        }
    }

    /// Clears the delay buffer and settles the time and gain smoothers. Its
    /// `time_now` is then the knob's time, through the line's clamp, so the
    /// readout shows the knob before the first frame runs.
    fn reset(&mut self) {
        self.buffer.reset();
        self.time.settle();
        self.gain.reset(self.gain.target());
        let raw = f64::from(self.time.seconds()) * self.sample_rate;
        self.time_now = (self.buffer.tick_samples(raw) / self.sample_rate) as f32;
    }
}

#[cfg(test)]
mod tests;
