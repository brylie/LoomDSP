//! The Phase Generator (FR-LIB-01): a phase at a pitch, or another phase
//! followed at a speed of its own (`docs/design/oscillators.md`, The Phase
//! module).

use super::cycle::{CycleStart, FIRED, fired_light, trigger_port};
use super::ring_face;
use crate::own_phase::{OCTAVE_PARAM, PitchedPhase, TUNE_PARAM};
use kudelma_core::signal::{EdgeDetector, WrapDetector, pitch};
use kudelma_core::{
    Channels, FaceSpec, Module, ModuleConfig, ModuleDescriptor, ModuleRole, Panel, PortDefault, PortIo, PortSpec,
    ProcessContext, RingForm, SignalType, Widget, input_index, param_index,
};
use kudelma_dsp::exact::exp2_wide;
use kudelma_dsp::phase::{MAX_STEP, wrap};

/// `core.phase.generator`: a ramp from 0 to 1 at the frequency set by pitch,
/// or a copy of the phase patched into it.
pub static PHASE: ModuleDescriptor = ModuleDescriptor {
    id: "core.phase.generator",
    version: 1,
    name: "Phase Generator",
    category: "Phase",
    family: kudelma_core::Family::TimeAndRhythm,
    description: "A phase generator: a ramp from 0 to 1 at a pitch, to share between oscillators or to bend. With a cable in Phase, it follows that phase, and Reset restarts only this copy.",
    inputs: &[
        PortSpec {
            name: "pitch",
            label: "Pitch",
            signal: SignalType::Pitch,
            description: "Sets the frequency. 0 is middle C, and +0.1 is one octave up. With a cable in Phase, 0 is the speed of that phase, and +0.1 is twice as fast.",
            default: PortDefault::Value(0.0),
            range: kudelma_core::PortRange::Signal,
            channels: Channels::Downmix,
        },
        PortSpec {
            name: "phase",
            label: "Phase",
            signal: SignalType::Phase,
            description: "A phase to follow. With no cable, the module runs its own phase at the pitch.",
            default: PortDefault::OwnPhase,
            range: kudelma_core::PortRange::Signal,
            channels: Channels::Downmix,
        },
        PortSpec {
            name: "reset",
            label: "Reset",
            signal: SignalType::Gate,
            description: "A rising edge sets the phase back to 0. A phase it follows does not move.",
            default: PortDefault::Value(0.0),
            range: kudelma_core::PortRange::Signal,
            channels: Channels::Downmix,
        },
    ],
    outputs: &[
        PortSpec {
            name: "phase",
            label: "Phase",
            signal: SignalType::Phase,
            description: "A ramp from 0 up to 1, once per cycle.",
            default: PortDefault::Value(0.0),
            range: kudelma_core::PortRange::Signal,
            channels: Channels::PerChannel,
        },
        trigger_port("Fires at the start of each cycle, and on each reset."),
    ],
    params: &[TUNE_PARAM, OCTAVE_PARAM],
    role: ModuleRole::Dsp(|config| Box::new(Phase::new(config))),
    panel: Panel::new(
        11,
        8,
        &[
            Widget::face(0, 0, 11, 5, &PHASE_FACE),
            Widget::number(1, 5, "octave").wide(4),
            Widget::knob(6, 5, "tune"),
            fired_light(),
        ],
    ),
    displays: &[FIRED],
    data: &[],
    roles: &[],
};

/// Phase Generator's face: one ring, the phase it makes, and with a cable in `phase`
/// a thin one outside, the phase it follows (module-faces.md, Which phase
/// ring is which).
static PHASE_FACE: FaceSpec = ring_face(
    &[],
    RingForm::One {
        output: "phase",
        words: "Phase",
        from_transport: false,
        running: None,
        follows: Some("phase"),
    },
);

/// How fast the module runs, next to the phase it follows.
#[derive(Clone, Copy, PartialEq)]
enum Speed {
    /// A whole number of cycles per cycle of the source: 1, 2, 4, and so on.
    /// The place comes from the source's place on each frame, so it never
    /// drifts.
    Locked(f64),
    /// Any other speed. The place adds up the source's movement.
    Free(f64),
}

impl Speed {
    /// The speed for one frame. Only Octave locks: a pitch cable of 0.1 is
    /// not exactly one octave in `f32`.
    fn of(pitch_in: f32, tune: f32, octave: f32) -> Self {
        let speed = |octaves: f64| f64::from(exp2_wide(octaves));
        if pitch_in == 0.0 && tune == 0.0 && octave >= 0.0 {
            Self::Locked(speed(f64::from(octave)))
        } else {
            let octaves =
                f64::from(octave) + f64::from(tune) / 12.0 + f64::from(pitch_in) / f64::from(pitch::PER_OCTAVE);
            Self::Free(speed(octaves))
        }
    }
}

/// A place in the cycle, in `f64`.
fn place(x: f64) -> f64 {
    let place = x - x.floor();
    // A tiny negative `x` rounds up to 1.
    if place >= 1.0 { 0.0 } else { place }
}

/// The phase this module makes from another one.
#[derive(Clone)]
struct Follower {
    /// The source's last finite place, from 0 to 1. `None` before the first
    /// frame of a cable.
    previous: Option<f32>,
    speed: Speed,
    /// What a locked speed takes away from the source's place.
    offset: f64,
    /// The place it gave last.
    last: f64,
}

impl Follower {
    fn new() -> Self {
        Self {
            previous: None,
            speed: Speed::Locked(1.0),
            offset: 0.0,
            last: 0.0,
        }
    }

    /// The output for a finite source `phase`. The source is wrapped first,
    /// so a huge value leaves nothing behind that later fractions are lost in.
    #[inline]
    fn tick(&mut self, phase: f32, speed: Speed, restart: bool) -> f32 {
        let source = wrap(phase);
        let now = f64::from(source);
        let out = match (self.previous, speed) {
            // The cable went in: it takes over at its own place.
            (None, Speed::Locked(speed) | Speed::Free(speed)) => {
                self.offset = 0.0;
                if speed.is_finite() { place(speed * now) } else { 0.0 }
            }
            (Some(previous), Speed::Locked(times)) => {
                if speed != self.speed {
                    // It goes on from where it is, so a turned knob is no jump.
                    self.offset = place(times * f64::from(previous) - self.last);
                }
                if times == 1.0 {
                    // In `f32`, as a reset phase always was, bit for bit.
                    f64::from(wrap(source - self.offset as f32))
                } else {
                    place(times * now - self.offset)
                }
            }
            (Some(previous), Speed::Free(times)) => {
                // The shorter way round.
                let moved = now - f64::from(previous);
                let moved = moved - moved.round();
                // A still source stands still at any speed, and a speed that
                // is not a number runs at the largest step, as an own phase.
                let step = if moved == 0.0 {
                    0.0
                } else if times.is_nan() {
                    MAX_STEP.copysign(moved)
                } else {
                    (times * moved).clamp(-MAX_STEP, MAX_STEP)
                };
                place(self.last + step)
            }
        };
        self.last = if restart {
            let times = match speed {
                Speed::Locked(times) => times,
                Speed::Free(_) => 1.0,
            };
            self.offset = place(times * now);
            0.0
        } else {
            out
        };
        self.previous = Some(source);
        self.speed = speed;
        let out = self.last as f32;
        // An f32 can round up to exactly 1.
        if out >= 1.0 { 0.0 } else { out }
    }
}

/// State for `core.phase.generator`.
#[derive(Clone)]
struct Phase {
    /// The phase it runs with no cable.
    own: PitchedPhase,
    /// The phase it makes from a cable.
    follower: Follower,
    /// Whether the last call had a cable.
    cabled: bool,
    tune: f32,
    octave: f32,
    reset_in: EdgeDetector,
    wrap: WrapDetector,
    start: CycleStart,
}

impl Phase {
    const PHASE_IN: usize = input_index!(PHASE, "phase");
    const TUNE: usize = param_index!(PHASE, "tune");
    const OCTAVE: usize = param_index!(PHASE, "octave");

    fn new(config: &ModuleConfig) -> Self {
        Self {
            own: PitchedPhase::new(config.sample_rate),
            follower: Follower::new(),
            cabled: false,
            tune: 0.0,
            octave: 0.0,
            reset_in: EdgeDetector::new(),
            wrap: WrapDetector::new(),
            start: CycleStart::default(),
        }
    }
}

impl Module for Phase {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let cabled = !io.uses_default(Self::PHASE_IN);
        let pulled = self.cabled && !cabled;
        if cabled && !self.cabled {
            // The source takes over at its own place, and that is no wrap.
            self.follower.previous = None;
            self.wrap.reset();
        }
        self.cabled = cabled;
        let (tune, octave) = (io.param(Self::TUNE), io.param(Self::OCTAVE));
        let ([pitch_in, phase_in, reset], [phase_out, trigger_out]) = io.split::<3, 2>();
        for i in 0..phase_out.len() {
            let restart = self.reset_in.rising(reset[i]);
            if cabled {
                // A bad phase gives 0. It is no place to restart from, and
                // it must not play a note.
                if !phase_in[i].is_finite() {
                    phase_out[i] = 0.0;
                    trigger_out[i] = 0.0;
                    continue;
                }
                let speed = Speed::of(
                    pitch_in[i],
                    tune.at_or(i, self.tune),
                    octave.map_or(i, self.octave, f32::round),
                );
                phase_out[i] = self.follower.tick(phase_in[i], speed, restart);
            } else {
                if pulled && i == 0 {
                    // It runs on from where it is, at its own pitch.
                    let step = self.own.step(i, pitch_in[i], tune, octave);
                    self.own.set_phase(self.follower.last + step);
                }
                if restart {
                    self.own.reset();
                }
                phase_out[i] = self.own.tick(i, pitch_in[i], tune, octave);
            }
            let wrapped = self.wrap.wrapped(phase_out[i]);
            trigger_out[i] = self.start.fire(wrapped || restart);
        }
    }

    fn displays(&self, values: &mut [f32]) {
        values[0] = self.start.shown();
    }

    fn set_param(&mut self, index: usize, value: f32) {
        match index {
            Self::TUNE => {
                self.tune = value;
                self.own.set_tune(value);
            }
            Self::OCTAVE => {
                self.octave = value.round();
                self.own.set_octave(value);
            }
            _ => {}
        }
    }

    fn reset(&mut self) {
        self.own.reset();
        self.follower = Follower::new();
        self.cabled = false;
        self.reset_in.reset();
        self.wrap.reset();
        self.start.reset();
    }
}

#[cfg(test)]
mod tests;
