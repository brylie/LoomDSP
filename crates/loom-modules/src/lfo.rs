//! The LFO (MT-MOD-01, FR-LIB-01).
//!
//! Spec: `docs/design/p1-modules.md`, LFO.

use loom_core::signal::{EdgeDetector, pitch};
use loom_core::{
    Channels, Module, ModuleConfig, ModuleDescriptor, ModuleRole, Panel, ParamOptions, ParamSpec, PortDefault, PortIo,
    PortSpec, ProcessContext, SignalType, Widget,
};
use loom_core::{FillsRole, roles};
use loom_dsp::oscillator::SlowWave;
use loom_dsp::phase::Phasor;
use loom_rt::Smoothed;

/// `loom.mod.lfo`: a slow periodic signal, free-running or locked to the
/// transport.
pub static LFO: ModuleDescriptor = ModuleDescriptor {
    id: "loom.mod.lfo",
    version: 1,
    name: "LFO",
    category: "Modulation source",
    family: loom_core::Family::Modulation,
    description: "A slow wave. Free mode runs at a rate in Hz, synced mode follows the bar phase, and a cable in the phase input drives it in either mode.",
    inputs: &[
        PortSpec {
            name: "phase",
            label: "Phase",
            signal: SignalType::Phase,
            description: "The phase to follow. A cable here drives the LFO in either mode. With no cable, synced mode follows the bar phase. \
                          For a different phase per voice, take a free LFO's Phase through Phase Shift, with \
                          Voice Spread on its Offset.",
            default: PortDefault::BarPhase,
            range: loom_core::PortRange::Signal,
            channels: Channels::Downmix,
        },
        PortSpec {
            name: "reset",
            label: "Reset",
            signal: SignalType::Gate,
            description: "A rising gate restarts the wave from phase 0. It acts only in Free mode, with no cable on Phase.",
            default: PortDefault::Value(0.0),
            range: loom_core::PortRange::Signal,
            channels: Channels::Downmix,
        },
    ],
    outputs: &[
        PortSpec {
            name: "out",
            label: "Out",
            signal: SignalType::Modulation,
            description: "The wave, from -1 to 1.",
            default: PortDefault::Value(0.0),
            range: loom_core::PortRange::Signal,
            channels: Channels::PerChannel,
        },
        PortSpec {
            name: "out90",
            label: "Out +90°",
            signal: SignalType::Modulation,
            description: "The same wave a quarter cycle ahead. With Out on an XY scope, a sine draws a circle.",
            default: PortDefault::Value(0.0),
            range: loom_core::PortRange::Signal,
            channels: Channels::PerChannel,
        },
        PortSpec {
            name: "out180",
            label: "Out +180°",
            signal: SignalType::Modulation,
            description: "The same wave half a cycle ahead. For the sine, the triangle, and the square it is Out inverted.",
            default: PortDefault::Value(0.0),
            range: loom_core::PortRange::Signal,
            channels: Channels::PerChannel,
        },
        PortSpec {
            name: "out270",
            label: "Out +270°",
            signal: SignalType::Modulation,
            description: "The same wave three quarters of a cycle ahead. With Out, Out +90°, and Out +180° it gives four evenly spaced \
                          copies, for a four-voice chorus.",
            default: PortDefault::Value(0.0),
            range: loom_core::PortRange::Signal,
            channels: Channels::PerChannel,
        },
        PortSpec {
            name: "phase",
            label: "Phase",
            signal: SignalType::Phase,
            description: "The phase, from 0 to 1, that the wave is using.",
            default: PortDefault::Value(0.0),
            range: loom_core::PortRange::Signal,
            channels: Channels::PerChannel,
        },
    ],
    params: &[
        ParamSpec {
            name: "sync",
            label: "Sync",
            description: "Free: run at the rate while the phase input has no cable. Synced: follow the phase input.",
            min: 0.0,
            max: 1.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["Free", "Synced"])
        .unplugged("phase", &["runs at its own rate", ""], &["rate"]),
        ParamSpec {
            name: "rate",
            label: "Rate",
            description: "How many waves per second in free mode, while the phase input has no cable.",
            min: 0.01,
            max: 50.0,
            default: 1.0,
            unit: "Hz",
            options: ParamOptions::DEFAULT,
        }
        .logarithmic()
        .smooth(0.005)
        .shown_when("sync", &[0]),
        ParamSpec {
            name: "cycles",
            label: "Cycles",
            description: "How many waves fit in one cycle of the phase input, in synced mode or with a cable in it.",
            min: 1.0,
            max: 16.0,
            default: 1.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .shown_when("sync", &[1]),
        ParamSpec {
            name: "shape",
            label: "Shape",
            description: "The wave: sine, triangle, ramp up, ramp down, or square.",
            min: 0.0,
            max: 4.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["Sine", "Triangle", "Ramp up", "Ramp down", "Square"]),
    ],
    role: ModuleRole::Dsp(|config| Box::new(Lfo::new(config))),
    panel: Panel::new(
        15,
        10,
        &[
            Widget::shape(0, 0, 15, "out", "Wave", |params, x, _| lfo_preview(params, x)),
            Widget::select(1, 5, "sync"),
            Widget::select(8, 5, "shape"),
            // One of these shows, by the sync mode (ADR-0030).
            Widget::knob(6, 7, "rate"),
            Widget::number(5, 7, "cycles"),
        ],
    ),
    displays: &[],
    data: &[],
    roles: &[FillsRole::of(&roles::MODULATOR)],
};

/// One cycle of the selected wave for the read-only tile preview.
fn lfo_preview(params: &[f32], x: f32) -> f32 {
    let shape = params.get(Lfo::SHAPE).copied().unwrap_or_default().round() as u8;
    (Lfo::wave(shape, f64::from(loom_dsp::phase::wrap(x))) + 1.0) * 0.5
}

#[cfg(test)]
mod preview_tests;

#[derive(Clone)]
struct Lfo {
    sample_rate: f64,
    synced: bool,
    cycles: f64,
    shape: u8,
    /// The rate in pitch units, so a glide spends equal time per octave, as the
    /// engine's does when the rate is modulated (modulation spec, rule 7).
    rate: Smoothed,
    /// The knob's exact rate. A settled LFO runs at this, not at a value that
    /// went through pitch and back, so depth 0 adds nothing (rule 9).
    rate_hz: f32,
    /// The free-running phase. While the LFO follows a phase, it holds the
    /// last phase used, so free running goes on from there (ADR-0066).
    phasor: Phasor,
    /// Rising edges on `reset`, read on every frame in every mode, so a
    /// gate held across a switch to Free mode does not restart the wave.
    reset: EdgeDetector,
}

impl Lfo {
    const SYNC: usize = LFO.param_index("sync").unwrap();
    const RATE: usize = LFO.param_index("rate").unwrap();
    const CYCLES: usize = LFO.param_index("cycles").unwrap();
    const SHAPE: usize = LFO.param_index("shape").unwrap();
    const PHASE_IN: usize = LFO.input_index("phase").unwrap();
    /// Where each output reads the wave, ahead of the phase: `out`, `out90`,
    /// `out180`, and `out270`.
    const OFFSETS: [f64; 4] = [0.0, 0.25, 0.5, 0.75];

    fn new(config: &ModuleConfig) -> Self {
        let rate = &LFO.params[Self::RATE];
        Self {
            sample_rate: f64::from(config.sample_rate),
            synced: false,
            cycles: 1.0,
            shape: 0,
            rate: Smoothed::new(
                pitch::from_hz(rate.default),
                config.sample_rate,
                rate.options.smooth_seconds,
            ),
            rate_hz: rate.default,
            phasor: Phasor::new(),
            reset: EdgeDetector::new(),
        }
    }

    /// The wave at phase `p` in `[0, 1)`.
    #[inline]
    fn wave(shape: u8, p: f64) -> f32 {
        let wave = match shape {
            0 => SlowWave::Sine,
            1 => SlowWave::Triangle,
            2 => SlowWave::RampUp,
            3 => SlowWave::RampDown,
            _ => SlowWave::Square,
        };
        wave.value(p)
    }
}

impl Module for Lfo {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        loom_core::copy_state(self, other)
    }

    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let (sync_mod, rate_mod, cycles_mod, shape_mod) = (
            io.param(Self::SYNC),
            io.param(Self::RATE),
            io.param(Self::CYCLES),
            io.param(Self::SHAPE),
        );
        // A cable in `phase` drives the LFO in either mode (ADR-0066). A
        // voice past a narrower cable counts as unplugged.
        let cabled = !io.uses_default(Self::PHASE_IN);
        let ([phase_in, reset_in], [out, out90, out180, out270, phase_out]) = io.split::<2, 5>();
        for i in 0..out.len() {
            let reset = self.reset.rising(reset_in[i]);
            // Modulated values count for this frame only, so removing an
            // assignment returns to the base value in the field.
            let synced = sync_mod.map_or(i, self.synced, |v| v >= 0.5);
            let cycles = cycles_mod.map_or(i, self.cycles, |v| f64::from(v.round().max(1.0)));
            let shape = shape_mod.map_or(i, self.shape, |v| v.round().max(0.0) as u8);
            let gliding = self.rate.tick();
            let base = if self.rate.current() == self.rate.target() {
                self.rate_hz
            } else {
                pitch::to_hz(gliding)
            };
            let rate = f64::from(rate_mod.at_or(i, base));
            let p = if synced || cabled {
                // `cycles` waves per input cycle. A whole number keeps the
                // wave continuous where the input wraps.
                let x = f64::from(phase_in[i]) * cycles;
                let p = if x.is_finite() { x - x.floor() } else { 0.0 };
                // Free running goes on from the last phase used, with no jump.
                self.phasor.set(p);
                self.phasor.phase()
            } else {
                // The wave starts at phase 0, then the phase moves on. A
                // reset starts it at 0 again, on its own frame.
                if reset {
                    self.phasor.reset();
                }
                let p = self.phasor.phase();
                self.phasor.advance(rate / self.sample_rate);
                p
            };
            let [at0, at90, at180, at270] = Self::OFFSETS.map(|offset| {
                let ahead = p + offset;
                Self::wave(shape, ahead - ahead.floor())
            });
            (out[i], out90[i], out180[i], out270[i]) = (at0, at90, at180, at270);
            phase_out[i] = p as f32;
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        match index {
            Self::SYNC => self.synced = value >= 0.5,
            Self::RATE => {
                self.rate.set_target(pitch::from_hz(value));
                self.rate_hz = value;
            }
            Self::CYCLES => self.cycles = f64::from(value.round().max(1.0)),
            Self::SHAPE => self.shape = value as u8,
            _ => {}
        }
    }

    fn param_glide(&self, index: usize) -> Option<f32> {
        // The rate glides in pitch. The engine glides in the knob's position,
        // which is also logarithmic, so the paths match.
        if index == Self::RATE {
            self.rate.gliding().map(pitch::to_hz)
        } else {
            None
        }
    }

    fn reset(&mut self) {
        self.phasor.reset();
        self.reset.reset();
        let target = self.rate.target();
        self.rate.reset(target);
    }
}

#[cfg(test)]
mod tests;
