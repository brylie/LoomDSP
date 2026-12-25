//! `core.osc.oscillator`: the four basic waves in one module, chosen by
//! Shape (ADR-0103, `docs/design/oscillators.md`, The Oscillator).

use super::face::{self, NOTE_DISPLAYS};
use super::saw_table;
use crate::own_phase::{
    self, HardSync, OWN_OCTAVE, OWN_TUNE, OwnPhasePorts, PHASE_PORT, PITCH_PORT, PM_PORT, PitchedPhase, SYNC_PORT,
};
use kudelma_core::{
    Channels, FillsRole, Module, ModuleConfig, ModuleDescriptor, ModuleRole, Panel, ParamOptions, ParamSpec,
    PortDefault, PortIo, PortSpec, ProcessContext, SignalType, param_index, roles,
};
use kudelma_dsp::blend::{Law, MemberFade};
use kudelma_dsp::oscillator::{Basic, Blended, Shaped};
use kudelma_dsp::saw_table::SawTable;
use kudelma_rt::Smoothed;

/// How long a change of shape fades, in seconds.
const SHAPE_FADE: f32 = 0.005;

/// The number of the Pulse in the Shape list, the one shape with a width.
const PULSE_SHAPE: u32 = 3;

/// `shape`: the wave, of four.
const SHAPE_PARAM: ParamSpec = ParamSpec {
    name: "shape",
    label: "Shape",
    description: "The wave: sine, triangle, saw or pulse. A change fades in 5 ms, so it does not click.",
    min: 0.0,
    max: 3.0,
    default: 0.0,
    unit: "",
    options: ParamOptions::DEFAULT,
}
.integer()
.choices(&["Sine", "Triangle", "Saw", "Pulse"]);

/// `width`: how long the pulse is high, on the Pulse shape only.
const WIDTH_PARAM: ParamSpec = ParamSpec {
    name: "width",
    label: "Width",
    description: "Share of the cycle the pulse spends high. 50% is a square wave.",
    min: 0.01,
    max: 0.99,
    default: 0.5,
    unit: "",
    options: ParamOptions::DEFAULT,
}
.smooth(0.005)
.percent()
.shown_when("shape", &[PULSE_SHAPE]);

/// `core.osc.oscillator`: a sine, triangle, saw, or pulse at its pitch, or
/// shaped from a phase cable.
pub static OSCILLATOR: ModuleDescriptor = ModuleDescriptor {
    id: "core.osc.oscillator",
    version: 1,
    name: "Oscillator",
    category: "Oscillator",
    family: kudelma_core::Family::Sources,
    description: "A sine, triangle, saw, or pulse wave at the pitch, clean on high notes too. A Phase cable drives it, Phase mod moves where the wave is read, and Sync restarts it when another phase wraps.",
    inputs: &[PITCH_PORT, PHASE_PORT, PM_PORT, SYNC_PORT],
    outputs: &[PortSpec {
        name: "out",
        label: "Out",
        signal: SignalType::Audio,
        description: "The wave, about -1 to 1. A saw and a pulse ripple beside their jumps, up to about 1.2, or 1.4 for a narrow pulse, more under Sync or fast Phase mod.",
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }],
    params: &[SHAPE_PARAM, WIDTH_PARAM, OWN_TUNE, OWN_OCTAVE],
    role: ModuleRole::Dsp(|config| Box::new(Oscillator::new(config))),
    panel: Panel::new(11, 10, &face::OSCILLATOR_WIDGETS),
    displays: NOTE_DISPLAYS,
    data: &[],
    roles: &[FillsRole::of(&roles::SOURCE)],
};

/// State for `core.osc.oscillator`.
#[derive(Clone)]
struct Oscillator {
    /// Reads every shape from one last phase, so a new shape goes on where
    /// the old one was.
    reader: Shaped,
    table: &'static SawTable,
    phase: PitchedPhase,
    sync: HardSync,
    /// The shape set, a number in the Shape list.
    shape: usize,
    /// The fade between two shapes, by their numbers.
    fade: MemberFade,
    /// Glides on every shape, so it is where it would be when the shape
    /// becomes Pulse.
    width: Smoothed,
}

impl Oscillator {
    const PORTS: OwnPhasePorts = OwnPhasePorts::of(&OSCILLATOR);
    const SHAPE: usize = param_index!(OSCILLATOR, "shape");
    const WIDTH: usize = param_index!(OSCILLATOR, "width");

    /// An Oscillator at its defaults, at phase 0.
    fn new(config: &ModuleConfig) -> Self {
        let rate = config.sample_rate;
        let width = &WIDTH_PARAM;
        let shape = shape_number(SHAPE_PARAM.default);
        Self {
            reader: Shaped::new(),
            table: saw_table(),
            phase: PitchedPhase::new(rate),
            sync: HardSync::new(),
            shape,
            fade: MemberFade::new((SHAPE_FADE * rate).round() as u32, shape),
            width: Smoothed::new(width.default, rate, width.options.smooth_seconds),
        }
    }
}

/// A `shape` value as a number in the list. The engine rounds a modulated
/// value, and this holds any other to the list; NaN gives the first.
#[inline]
pub(super) fn shape_number(value: f32) -> usize {
    (value.round().max(0.0) as usize).min(Basic::ALL.len() - 1)
}

/// A width the pulse can play: both its parts last some of the cycle.
#[inline]
pub(super) fn limited_width(width: f32) -> f32 {
    width.clamp(WIDTH_PARAM.min, WIDTH_PARAM.max)
}

impl Module for Oscillator {
    /// Takes the running state of another instance, a fade included
    /// (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let (shape_p, width_p) = (io.param(Self::SHAPE), io.param(Self::WIDTH));
        let (phase_in, out) = own_phase::split(io, Self::PORTS);
        let Self {
            reader,
            table,
            phase,
            sync,
            shape,
            fade,
            width,
        } = self;
        // The shapes and gains of frame `i`, called once per frame.
        let mut wave = |i: usize| {
            let width = limited_width(width_p.at_or(i, width.tick()));
            let target = shape_p.map_or(i, *shape, shape_number);
            Blended::new(fade.tick_with(target, Law::Linear), width)
        };
        if phase_in.syncing() || sync.fading() {
            return sync.run(&phase_in, phase, out, wave, |wave, p| reader.tick(table, wave, p));
        }
        for (i, out) in out.iter_mut().enumerate() {
            *out = reader.tick(table, &wave(i), phase_in.at(i, phase));
        }
        sync.rest();
    }

    fn set_param(&mut self, index: usize, value: f32) {
        if Self::PORTS.set_param(&mut self.phase, index, value) {
            return;
        }
        match index {
            Self::SHAPE => self.shape = shape_number(value),
            Self::WIDTH => self.width.set_target(value),
            _ => {}
        }
    }

    fn param_glide(&self, index: usize) -> Option<f32> {
        if index == Self::WIDTH {
            self.width.gliding()
        } else {
            None
        }
    }

    /// Each voice's note, for the face (oscillators.md, Face).
    fn displays(&self, values: &mut [f32]) {
        values[0] = self.phase.pitch();
    }

    fn reset(&mut self) {
        let width = self.width.target();
        self.width.reset(width);
        self.reader.reset(limited_width(width));
        self.fade.reset(self.shape);
        self.phase.reset();
        self.sync.reset();
    }
}

#[cfg(test)]
mod tests;
