//! Delay line and all-pass filter (`FR-LIB-06`, `MT-DELAY-02`, `MT-DELAY-03`).
//!
//! Spec: `docs/design/delay.md`. Theory: `docs/learn/delays-and-interpolation.md`.
//!
//! Both modules allocate their circular buffer on the control thread when the
//! module is created (`NFR-RT-02`), never in `process`. Both read between
//! samples at their Quality (TR-06, `docs/design/dsp-algorithms.md`,
//! Quality): Standard is the 4-point Catmull-Rom cubic, High the 6-point
//! Lagrange polynomial.

use crate::clock::{NOTE_LENGTHS, rate_index, rate_seconds};
use kudelma_core::{
    Channels, DisplayKind, DisplayRange, DisplaySpec, Module, ModuleConfig, ModuleDescriptor, ModuleRole, Panel,
    ParamMapper, ParamOptions, ParamSpec, PortDefault, PortIo, PortSpec, ProcessContext, SignalType, Tempo, Widget,
    param_index,
};
use kudelma_core::{FillsRole, roles};
use kudelma_dsp::blend::{Law, MemberFade};
use kudelma_dsp::delay::{self, Interpolation};
use kudelma_rt::Smoothed;

mod taps;

/// Time mode Seconds, as `shown_when` lists it.
const SECONDS: &[u32] = &[0];
/// Time mode Notes.
const NOTES: &[u32] = &[1];
/// "1/8 dotted", the default note length, as the Delay's.
const DOTTED_EIGHTH: f32 = 16.0;

/// `core.fx.simple-delay`: interpolated delay line (`MT-DELAY-02`).
pub static DELAY: ModuleDescriptor = ModuleDescriptor {
    id: "core.fx.simple-delay",
    version: 1,
    name: "Simple Delay",
    category: "Effect",
    family: kudelma_core::Family::FiltersAndEffects,
    description: "A delay line: it plays its input back after a set time, for echoes, chorus, and feedback. The time is set in seconds or as a note at the tempo, and the time input adds seconds to it.",
    inputs: &[
        PortSpec {
            name: "in",
            label: "In",
            signal: SignalType::Audio,
            description: "The signal to delay.",
            default: PortDefault::Value(0.0),
            range: kudelma_core::PortRange::Signal,
            channels: Channels::PerChannel,
        },
        PortSpec {
            name: "time",
            label: "Time",
            signal: SignalType::Modulation,
            description: "Adds to the delay time, in seconds.",
            default: PortDefault::Value(0.0),
            range: kudelma_core::PortRange::Signal,
            channels: Channels::Downmix,
        },
    ],
    outputs: &[PortSpec {
        name: "out",
        label: "Out",
        signal: SignalType::Audio,
        description: "The delayed signal.",
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }],
    params: &[
        ParamSpec {
            name: "time_mode",
            label: "Time mode",
            description: "Whether the time is set in seconds or as a note at the tempo.",
            min: 0.0,
            max: 1.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["Seconds", "Notes"]),
        ParamSpec {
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
        .smooth(0.01)
        .shown_when("time_mode", SECONDS),
        ParamSpec {
            name: "note",
            label: "Note length",
            description: "How long the signal is delayed, as a note at the tempo, up to 2 seconds.",
            min: 0.0,
            max: (NOTE_LENGTHS.len() - 1) as f32,
            default: DOTTED_EIGHTH,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(NOTE_LENGTHS)
        .shown_when("time_mode", NOTES),
        quality(
            "How finely the delay reads between samples. High keeps a little more treble when the delay time \
             moves, as in a chorus, flanger, or vibrato, and costs more CPU. Standard is fine for a fixed delay \
             or a feedback loop.",
        ),
    ],
    role: ModuleRole::Dsp(|config| Box::new(Delay::new(config))),
    panel: Panel::new(
        13,
        11,
        &[
            Widget::face(0, 0, 13, 5, &taps::LINE_FACE),
            Widget::two_way(0, 5, "time_mode"),
            Widget::two_way(7, 5, "quality"),
            // One place for the time: the two never show together
            // (panels.md, A shared place).
            Widget::knob(5, 8, "time"),
            Widget::select(3, 8, "note").wide(7),
        ],
    ),
    displays: &[time_now(2.0)],
    data: &[],
    roles: &[FillsRole::of(&roles::EFFECT)],
};

/// `core.fx.diffuser`: Schroeder delay-line all-pass filter (`MT-DELAY-03`).
pub static ALLPASS: ModuleDescriptor = ModuleDescriptor {
    id: "core.fx.diffuser",
    version: 1,
    name: "Diffuser",
    category: "Effect",
    family: kudelma_core::Family::FiltersAndEffects,
    description: "An all-pass filter made with a delay: it passes every frequency at the same level but smears their timing. Chains of them build reverbs and diffusers.",
    inputs: &[
        PortSpec {
            name: "in",
            label: "In",
            signal: SignalType::Audio,
            description: "The signal to pass through the filter.",
            default: PortDefault::Value(0.0),
            range: kudelma_core::PortRange::Signal,
            channels: Channels::PerChannel,
        },
        PortSpec {
            name: "time",
            label: "Time",
            signal: SignalType::Modulation,
            description: "Adds to the delay time, in seconds.",
            default: PortDefault::Value(0.0),
            range: kudelma_core::PortRange::Signal,
            channels: Channels::Downmix,
        },
    ],
    outputs: &[PortSpec {
        name: "out",
        label: "Out",
        signal: SignalType::Audio,
        description: "The all-pass filtered signal.",
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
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
            name: "feedback",
            label: "Feedback",
            description: "How much of the loop comes back, as a share that may be negative. It is fed forward too, so 0 is a plain delay.",
            min: -0.95,
            max: 0.95,
            default: 0.5,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
.signed()
        .percent()
        .smooth(0.005),
        quality(
            "How finely the all-pass reads between samples. High keeps a little more treble when the time \
             moves, and costs more CPU. Standard is fine for a fixed time.",
        ),
    ],
    role: ModuleRole::Dsp(|config| Box::new(Allpass::new(config))),
    panel: Panel::new(11, 11, &[
            Widget::face(0, 0, 11, 5, &taps::PASS_FACE),
            Widget::two_way(2, 5, "quality").wide(7),
            Widget::knob(2, 8, "time"),
            Widget::knob(6, 8, "feedback"),
        ]),
    displays: &[time_now(0.2)],
    data: &[],
    roles: &[FillsRole::of(&roles::EFFECT)],
};

/// The Quality choice both lines share (TR-06, dsp-algorithms.md,
/// Quality), with each line's own `description`: how finely a line reads
/// between samples. Standard is the default, also for a patch saved with no
/// Quality. It takes no modulation: a change crossfades over
/// [`QUALITY_FADE_SECONDS`], so it is a setting, not a sound to play.
const fn quality(description: &'static str) -> ParamSpec {
    ParamSpec {
        name: "quality",
        label: "Quality",
        description,
        min: 0.0,
        max: 1.0,
        default: 0.0,
        unit: "",
        options: ParamOptions::DEFAULT,
    }
    .integer()
    .choices(&["Standard", "High"])
    .unmodulated()
}

/// How long a Quality change crossfades from the old read to the new.
/// *Why:* the two reads differ only in their treble, but a sudden change of
/// the treble of a loud sweep is still a step; 5 ms is the house fade for
/// a change that must not click.
const QUALITY_FADE_SECONDS: f32 = 0.005;

/// The reads a Quality choice picks, by member: 0 is Standard, 1 High.
const READS: [Interpolation; 2] = [Interpolation::CatmullRom, Interpolation::Lagrange6];

/// The member of [`READS`] a Quality choice picks.
const fn quality_member(choice: f32) -> usize {
    if choice >= 0.5 { 1 } else { 0 }
}

/// The fade between a line's two reads, over [`QUALITY_FADE_SECONDS`] in
/// whole frames, so it ends exactly on the new read. It is the house
/// crossfade between members with linear gains, because the two reads are
/// of the same samples and so correlated. A change back during a fade turns
/// it round where it is, so the output never jumps.
fn quality_fade(sample_rate: f32) -> MemberFade {
    MemberFade::new((QUALITY_FADE_SECONDS * sample_rate).round() as u32, 0)
}

/// One frame of `fade` toward the Quality `member`: the read to fade from,
/// the read to fade to, and how far from the first to the second, 0 to 1.
/// At rest both reads are the same, so the line reads once.
#[inline]
fn quality_tick(fade: &mut MemberFade, member: usize) -> (Interpolation, Interpolation, f32) {
    let blend = fade.tick_with(member, Law::Linear);
    (READS[blend.from], READS[blend.to], blend.gain_to)
}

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
            format: kudelma_core::DisplayFormat::Number { decimals: 3 },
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
fn time_now_text(read: &kudelma_core::PanelRead<'_>) -> String {
    let seconds = read.displays.first().copied().unwrap_or(0.0);
    kudelma_core::seconds_text(f64::from(seconds), None)
}

/// A knob on a curved mapping: the Simple Delay's time, the Reverb's Decay
/// and Pre-delay, and every effect's Output in decibels. It glides in its
/// 0 to 1 position, as the engine's fill does, so an assignment added during
/// a glide does not bend it, and at rest it is the knob's exact value, not
/// one that went through the position and back (modulation.md, rule 9).
#[derive(Clone, Copy)]
pub(crate) struct MappedKnob {
    /// The position, smoothed.
    position: Smoothed,
    /// The knob's exact value, in the parameter's units.
    value: f32,
    mapper: ParamMapper,
}

impl MappedKnob {
    /// A knob at rest on its default.
    pub(crate) fn new(spec: &ParamSpec, sample_rate: f32) -> Self {
        Self {
            position: Smoothed::new(spec.normalize(spec.default), sample_rate, spec.options.smooth_seconds),
            value: spec.default,
            mapper: spec.mapper(),
        }
    }

    /// Advances one sample and returns the value, in the parameter's units.
    #[inline]
    pub(crate) fn tick(&mut self) -> f32 {
        let position = self.position.tick();
        if position == self.position.target() {
            self.value
        } else {
            self.mapper.denormalize(position)
        }
    }

    /// Sets the value to glide to.
    pub(crate) fn set_target(&mut self, value: f32) {
        self.position.set_target(self.mapper.spec().normalize(value));
        self.value = value;
    }

    /// Whether it is still on its way.
    #[inline]
    pub(crate) fn moves(&self) -> bool {
        self.position.gliding().is_some()
    }

    /// The value it is gliding through, or `None` at rest.
    pub(crate) fn gliding(&self) -> Option<f32> {
        self.position
            .gliding()
            .map(|position| self.mapper.denormalize(position))
    }

    /// Jumps to the value it glides to.
    pub(crate) fn settle(&mut self) {
        self.position.reset(self.position.target());
    }

    /// The knob's exact value, in the parameter's units: the value it
    /// glides to, as a time in seconds or an Output factor.
    pub(crate) fn value(&self) -> f32 {
        self.value
    }
}

/// The time in seconds the Simple Delay's Note length `note` lasts at
/// `tempo`, held at the longest time the line keeps, and true when it is
/// held there (delay.md, rule 13). `process` and the taps face both take a
/// note's time from here.
fn note_time(note: f32, tempo: Tempo) -> (f32, bool) {
    let most = DELAY.params[Delay::TIME].max;
    let seconds = rate_seconds(rate_index(note), tempo.bpm, tempo.quarters_per_bar) as f32;
    (seconds.min(most), seconds > most)
}

/// Runtime state for `core.fx.simple-delay`.
struct Delay {
    sample_rate: f64,
    /// The time it reads at, before the Time input. It glides to the Time
    /// knob in Seconds, and to the note's time in Notes.
    time: MappedKnob,
    /// The Time knob, in seconds, which it keeps while Notes plays.
    seconds: f32,
    /// True in Notes, false in Seconds.
    in_notes: bool,
    /// The Note length chosen, as its parameter value.
    note: f32,
    /// True until the first frame after a reset, which starts at its time
    /// with no glide: only a frame knows the tempo a note's time needs.
    settle: bool,
    /// The Quality chosen, as a member of [`READS`].
    quality: usize,
    /// The fade between the two reads after a change of Quality.
    fade: MemberFade,
    buffer: delay::DelayLine,
    /// The time the last frame read at, in seconds: its `time_now`.
    time_now: f32,
}

impl Delay {
    const TIME_MODE: usize = param_index!(DELAY, "time_mode");
    const TIME: usize = param_index!(DELAY, "time");
    const NOTE: usize = param_index!(DELAY, "note");
    const QUALITY: usize = param_index!(DELAY, "quality");

    /// Creates a `Delay` with its buffer sized for `DELAY.params[Self::TIME].max`.
    fn new(config: &ModuleConfig) -> Self {
        let spec = &DELAY.params[Self::TIME];
        Self {
            sample_rate: f64::from(config.sample_rate),
            time: MappedKnob::new(spec, config.sample_rate),
            seconds: spec.default,
            in_notes: false,
            note: DELAY.params[Self::NOTE].default,
            settle: true,
            quality: 0,
            fade: quality_fade(config.sample_rate),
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
        self.seconds = other.seconds;
        self.in_notes = other.in_notes;
        self.note = other.note;
        self.settle = other.settle;
        self.quality = other.quality;
        self.fade = other.fade;
        self.time_now = other.time_now;
        true
    }

    /// Processes a block of audio through the interpolated delay line.
    fn process(&mut self, ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let (time_mode, time_modulated, note) = (io.param(Self::TIME_MODE), io.param(Self::TIME), io.param(Self::NOTE));
        let transport = ctx.transport();
        let tempo = Tempo {
            bpm: transport.tempo(),
            quarters_per_bar: transport.quarters_per_bar(),
        };
        let ([input, time_in], [out]) = io.split::<2, 1>();
        let mut last = None;
        for i in 0..input.len() {
            let in_notes = time_mode.at_or(i, f32::from(u8::from(self.in_notes))) >= 0.5;
            let target = if in_notes {
                note_time(note.at_or(i, self.note), tempo).0
            } else {
                self.seconds
            };
            // A new note, tempo, or mode moves the time as a turn of the
            // Time knob does (delay.md, rule 14).
            if target != self.time.value() {
                self.time.set_target(target);
            }
            if std::mem::take(&mut self.settle) && in_notes {
                self.time.settle();
            }
            let gliding = self.time.tick();
            let base_time = if in_notes {
                gliding
            } else {
                time_modulated.at_or(i, gliding)
            };
            let raw_samples = (f64::from(base_time) + f64::from(time_in[i])) * self.sample_rate;
            // A bad sample must not come out again one delay time later (#127).
            let x = kudelma_dsp::guard(input[i]);
            let (from, to, mix) = quality_tick(&mut self.fade, self.quality);
            out[i] = self.buffer.tick_between(x, raw_samples, from, to, mix);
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

    /// Takes a new time, mode, or note, or starts a fade to a new Quality.
    fn set_param(&mut self, index: usize, value: f32) {
        match index {
            Self::TIME_MODE => self.in_notes = value >= 0.5,
            Self::TIME => {
                self.seconds = value;
                if !self.in_notes {
                    self.time.set_target(value);
                }
            }
            Self::NOTE => self.note = value,
            Self::QUALITY => self.quality = quality_member(value),
            _ => {}
        }
    }

    /// Reports the current gliding delay time in seconds while the smoother
    /// is moving. In Notes it moves to a note's time, not to the knob's.
    fn param_glide(&self, index: usize) -> Option<f32> {
        if index == Self::TIME && !self.in_notes {
            self.time.gliding()
        } else {
            None
        }
    }

    /// Clears the delay buffer and settles the delay-time smoother. Its
    /// `time_now` is then the knob's time, through the line's clamp, so the
    /// readout shows the knob before the first frame runs.
    fn reset(&mut self) {
        self.buffer.reset();
        self.settle = true;
        // The knob may have moved while Notes played, and a mode set since
        // the last frame has not reached the glide yet.
        if !self.in_notes {
            self.time.set_target(self.seconds);
        }
        self.time.settle();
        self.fade.reset(self.quality);
        let raw = f64::from(self.time.value()) * self.sample_rate;
        self.time_now = (self.buffer.tick_samples(raw) / self.sample_rate) as f32;
    }
}

/// Runtime state for `core.fx.diffuser`.
struct Allpass {
    sample_rate: f64,
    time: MappedKnob,
    gain: Smoothed,
    /// The Quality chosen, as a member of [`READS`].
    quality: usize,
    /// The fade between the two reads after a change of Quality.
    fade: MemberFade,
    buffer: delay::Allpass,
    /// The time the last frame read at, in seconds: its `time_now`.
    time_now: f32,
}

impl Allpass {
    const TIME: usize = param_index!(ALLPASS, "time");
    const GAIN: usize = param_index!(ALLPASS, "feedback");
    const QUALITY: usize = param_index!(ALLPASS, "quality");

    /// Creates an `Allpass` with its buffer sized for `ALLPASS.params[Self::TIME].max`.
    fn new(config: &ModuleConfig) -> Self {
        let time_spec = &ALLPASS.params[Self::TIME];
        let gain_spec = &ALLPASS.params[Self::GAIN];
        Self {
            sample_rate: f64::from(config.sample_rate),
            time: MappedKnob::new(time_spec, config.sample_rate),
            gain: Smoothed::new(gain_spec.default, config.sample_rate, gain_spec.options.smooth_seconds),
            quality: 0,
            fade: quality_fade(config.sample_rate),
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
        self.quality = other.quality;
        self.fade = other.fade;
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
            let (from, to, mix) = quality_tick(&mut self.fade, self.quality);
            out[i] = self
                .buffer
                // Held at +60 dB as it enters, as the other long-ringing filters
                // are, so a huge peak rings down from a normal size (delay.md,
                // rule 12).
                .tick_between(crate::filter::guard_ringing(input[i]), raw_samples, gain, from, to, mix);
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

    /// Updates the target delay time or the Diffuser's feedback.
    fn set_param(&mut self, index: usize, value: f32) {
        match index {
            Self::TIME => self.time.set_target(value),
            Self::GAIN => self.gain.set_target(value),
            Self::QUALITY => self.quality = quality_member(value),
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

    /// Clears the delay buffer and settles the time and feedback smoothers. Its
    /// `time_now` is then the knob's time, through the line's clamp, so the
    /// readout shows the knob before the first frame runs.
    fn reset(&mut self) {
        self.buffer.reset();
        self.time.settle();
        self.gain.reset(self.gain.target());
        self.fade.reset(self.quality);
        let raw = f64::from(self.time.value()) * self.sample_rate;
        self.time_now = (self.buffer.tick_samples(raw) / self.sample_rate) as f32;
    }
}

/// The modules of this set, in the order the registry lists them
/// ([`crate::MODULE_SETS`]). A new module of the set goes here, and
/// nowhere else in the crate's lists. One per line, so two new modules
/// merge (CONTRIBUTING.md, Lists Git can merge).
#[rustfmt::skip]
pub(crate) static MODULES: &[&kudelma_core::ModuleDescriptor] = &[
    &DELAY,
    &ALLPASS,
];

#[cfg(test)]
mod tests;
