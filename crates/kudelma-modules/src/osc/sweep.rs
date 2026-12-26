//! `core.osc.sweep`: the Swept Sine (MT-SRC-05), a sine whose frequency
//! moves from Start to End over a set time. Spec: `docs/design/sound-sources.md`,
//! Swept sine. The algorithm is [`kudelma_dsp::sweep`]; this module adds ports,
//! parameters, and guards.

use kudelma_core::signal::{EdgeDetector, pitch, trigger};
use kudelma_core::{
    BlockFlag, Channels, DisplayKind, DisplayRange, DisplaySpec, FaceDraw, FaceKind, FaceSpec, Handle, Module,
    ModuleConfig, ModuleDescriptor, ModuleRole, Panel, ParamOptions, ParamSpec, PortDefault, PortIo, PortRange,
    PortSpec, ProcessContext, SignalType, SweepDraw, Widget, input_index, param_index,
};
use kudelma_dsp::sweep::{Curve, Repeat, Sweep as Sweeper, frequency};

/// The lowest and highest frequency of Start and End, in hertz.
const LOWEST_HZ: f32 = 1.0;
const HIGHEST_HZ: f32 = 20_000.0;

/// The shortest and longest sweep, in seconds.
const SHORTEST: f32 = 0.01;
const LONGEST: f32 = 60.0;

/// `core.osc.sweep` (MT-SRC-05): a sine that sweeps from Start to End.
pub static SWEEP: ModuleDescriptor = ModuleDescriptor {
    id: "core.osc.sweep",
    version: 1,
    name: "Swept Sine",
    category: "Oscillator",
    family: kudelma_core::Family::Sources,
    description: "A sine whose frequency moves from Start to End over a set time, for test signals, risers, and \
                  effects.",
    inputs: &[
        PortSpec {
            name: "trigger",
            label: "Trigger",
            signal: SignalType::Gate,
            description: "A rising edge starts the sweep again from Start.",
            default: PortDefault::Value(0.0),
            range: PortRange::Signal,
            channels: Channels::Downmix,
        },
        PortSpec {
            name: "phase",
            label: "Phase",
            signal: SignalType::Phase,
            description: "The position in the sweep, from 0 at Start to 1 at End. A cable replaces the own \
                          position, so a bar phase gives a sweep a bar long.",
            default: PortDefault::OwnPhase,
            range: PortRange::Signal,
            channels: Channels::Downmix,
        },
    ],
    outputs: &[
        PortSpec {
            name: "out",
            label: "Out",
            signal: SignalType::Audio,
            description: "The sine, from -1 to 1.",
            default: PortDefault::Value(0.0),
            range: PortRange::Signal,
            channels: Channels::PerChannel,
        },
        PortSpec {
            name: "done",
            label: "Done",
            signal: SignalType::Gate,
            description: "Fires when the sweep reaches End.",
            default: PortDefault::Value(0.0),
            range: PortRange::Signal,
            channels: Channels::PerChannel,
        },
        PortSpec {
            name: "pitch",
            label: "Pitch",
            signal: SignalType::Pitch,
            description: "The frequency the sine plays now, so a filter can follow the sweep.",
            default: PortDefault::Value(0.0),
            range: PortRange::Signal,
            channels: Channels::PerChannel,
        },
    ],
    params: &[
        ParamSpec {
            name: "start",
            label: "Start",
            description: "The frequency at the start of the sweep.",
            min: LOWEST_HZ,
            max: HIGHEST_HZ,
            default: 20.0,
            unit: "Hz",
            options: ParamOptions::DEFAULT,
        }
        .logarithmic(),
        ParamSpec {
            name: "end",
            label: "End",
            description: "The frequency at the end of the sweep. Below Start, it sweeps down.",
            min: LOWEST_HZ,
            max: HIGHEST_HZ,
            default: 20_000.0,
            unit: "Hz",
            options: ParamOptions::DEFAULT,
        }
        .logarithmic(),
        ParamSpec {
            name: "time",
            label: "Time",
            description: "How long one sweep takes, when no cable sets the position.",
            min: SHORTEST,
            max: LONGEST,
            default: 2.0,
            unit: "s",
            options: ParamOptions::DEFAULT,
        }
        .logarithmic(),
        ParamSpec {
            name: "curve",
            label: "Curve",
            description: "Exponential spends the same time on each octave. Linear spends the same time on each \
                          hertz.",
            min: 0.0,
            max: 1.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["Exponential", "Linear"]),
        ParamSpec {
            name: "repeat",
            label: "Repeat",
            description: "Loop starts again from Start. Once sweeps once, then falls silent until a trigger.",
            min: 0.0,
            max: 1.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["Loop", "Once"]),
    ],
    role: ModuleRole::Dsp(|config| Box::new(Sweep::new(config))),
    panel: Panel::new(
        15,
        13,
        &[
            Widget::face(0, 0, 15, 7, &SWEEP_FACE),
            Widget::select(0, 7, "curve").wide(7),
            Widget::select(7, 7, "repeat").wide(8),
            Widget::light(0, 0, "swept").beside("done"),
            Widget::symbol(0, 10, "start", crate::symbols::SYMBOL_START).wide(5),
            Widget::symbol(5, 10, "end", crate::symbols::SYMBOL_END).wide(5),
            Widget::symbol(10, 10, "time", crate::symbols::SYMBOL_TIME).wide(5),
        ],
    ),
    displays: &[DisplaySpec {
        name: "swept",
        label: "Swept",
        description: "Flashes each time the sweep reaches End.",
        kind: DisplayKind::Trigger,
        range: DisplayRange::UNIT,
        text: None,
    }],
    data: &[],
    roles: &[],
};

/// The face: the path from Start to End, time across and frequency up, with
/// a bar on each end, and a dot where the sweep is now (module-faces.md, The
/// sweep face).
static SWEEP_FACE: FaceSpec = FaceSpec {
    kind: FaceKind::Sweep,
    handles: &[Handle::level("start"), Handle::level("end")],
    reads: &[],
    mode: None,
    draws: FaceDraw::Sweep(SweepDraw {
        path: |params, place| path_at(params, place, curve_of(params[Sweep::CURVE])),
        other: |params, place| {
            let other = match curve_of(params[Sweep::CURVE]) {
                Curve::Exponential => Curve::Linear,
                Curve::Linear => Curve::Exponential,
            };
            path_at(params, place, other)
        },
        axis: [LOWEST_HZ, HIGHEST_HZ],
        now: "pitch",
        follows: "phase",
        time: "time",
        curve: "curve",
    }),
};

/// The curve a value of the Curve parameter picks.
fn curve_of(value: f32) -> Curve {
    if value.round() >= 1.0 {
        Curve::Linear
    } else {
        Curve::Exponential
    }
}

/// The frequency at `place` through the sweep at these parameters, on
/// `curve`: what the module plays there.
fn path_at(params: &[f32], place: f32, curve: Curve) -> f32 {
    let (start, end) = (params[Sweep::START], params[Sweep::END]);
    frequency(f64::from(start), f64::from(end), curve, f64::from(place)) as f32
}

/// State for `core.osc.sweep`.
#[derive(Clone)]
struct Sweep {
    sweep: Sweeper,
    trigger: EdgeDetector,
    start: f32,
    end: f32,
    time: f32,
    curve: f32,
    repeat: f32,
    /// The last finite position a phase cable gave.
    cable: f64,
    sample_rate: f32,
    /// Whether the sweep reached End since the light last read it.
    swept: BlockFlag,
}

impl Sweep {
    const START: usize = param_index!(SWEEP, "start");
    const END: usize = param_index!(SWEEP, "end");
    const TIME: usize = param_index!(SWEEP, "time");
    const CURVE: usize = param_index!(SWEEP, "curve");
    const REPEAT: usize = param_index!(SWEEP, "repeat");
    const PHASE_IN: usize = input_index!(SWEEP, "phase");

    /// A sweep at its start, with every parameter at its default.
    fn new(config: &ModuleConfig) -> Self {
        Self {
            sweep: Sweeper::new(),
            trigger: EdgeDetector::new(),
            start: SWEEP.params[Self::START].default,
            end: SWEEP.params[Self::END].default,
            time: SWEEP.params[Self::TIME].default,
            curve: SWEEP.params[Self::CURVE].default,
            repeat: SWEEP.params[Self::REPEAT].default,
            cable: 0.0,
            sample_rate: config.sample_rate,
            swept: BlockFlag::default(),
        }
    }
}

/// `value` held in `low` to `high`, or `last` when it is not a finite number
/// (sound-sources.md, Swept sine, rule 7).
fn bounded(value: f32, low: f32, high: f32, last: f32) -> f32 {
    if value.is_finite() {
        value.clamp(low, high)
    } else {
        last
    }
}

impl Module for Sweep {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let own = io.uses_default(Self::PHASE_IN);
        let (start, end, time) = (io.param(Self::START), io.param(Self::END), io.param(Self::TIME));
        let (curve, repeat) = (io.param(Self::CURVE), io.param(Self::REPEAT));
        let ([gate, phase], [out, done, pitch_out]) = io.split::<2, 3>();
        let rate = f64::from(self.sample_rate);
        for i in 0..out.len() {
            let start = f64::from(bounded(start.at_or(i, self.start), LOWEST_HZ, HIGHEST_HZ, self.start));
            let end = f64::from(bounded(end.at_or(i, self.end), LOWEST_HZ, HIGHEST_HZ, self.end));
            let curve = curve_of(curve.at_or(i, self.curve));
            let tick = if own {
                if self.trigger.rising(gate[i]) {
                    self.sweep.restart();
                }
                let time = f64::from(bounded(time.at_or(i, self.time), SHORTEST, LONGEST, self.time));
                let repeat = if repeat.at_or(i, self.repeat).round() >= 1.0 {
                    Repeat::Once
                } else {
                    Repeat::Loop
                };
                self.sweep.tick(start, end, curve, repeat, 1.0 / (time * rate), rate)
            } else {
                // Read the gate on every frame, so an edge after the cable
                // goes is seen; while the cable plays, an edge does nothing.
                self.trigger.rising(gate[i]);
                if phase[i].is_finite() {
                    self.cable = f64::from(phase[i]);
                }
                self.sweep.tick_at(start, end, curve, self.cable, rate)
            };
            self.swept.record(tick.done);
            out[i] = tick.value;
            done[i] = trigger(tick.done);
            pitch_out[i] = pitch::from_hz(tick.hz as f32);
        }
    }

    fn displays(&self, values: &mut [f32]) {
        if let Some(swept) = values.first_mut() {
            *swept = self.swept.take();
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        match index {
            Self::START => self.start = bounded(value, LOWEST_HZ, HIGHEST_HZ, self.start),
            Self::END => self.end = bounded(value, LOWEST_HZ, HIGHEST_HZ, self.end),
            Self::TIME => self.time = bounded(value, SHORTEST, LONGEST, self.time),
            Self::CURVE => self.curve = value,
            Self::REPEAT => self.repeat = value,
            _ => {}
        }
    }

    /// At the start, with the wave at phase 0 (live patching spec, rule 7).
    fn reset(&mut self) {
        self.sweep = Sweeper::new();
        self.trigger.reset();
        self.cable = 0.0;
        self.swept.clear();
    }
}

#[cfg(test)]
mod tests;
