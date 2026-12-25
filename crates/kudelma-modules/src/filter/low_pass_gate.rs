//! `core.filter.low-pass-gate`: the Low-Pass Gate (MT-FILTER-06), a low-pass
//! filter and an amplifier closed together by one control, so a sound gets
//! darker as it gets quieter. Spec: `docs/design/filters.md`, Low-Pass Gate,
//! rules 21 to 25.
//!
//! The control `c = clamp(open + jack + strike, 0, 1)` passes through a
//! one-pole follower (rise 1 ms, fall 30 ms) to give `r`. The filter is the
//! Multimode Filter's low-pass at `20 Hz × 1000^r`, and the amplifier multiplies by `r²`.

use super::svf_damping;
use kudelma_core::signal::EdgeDetector;
use kudelma_core::{
    Channels, Module, ModuleConfig, ModuleDescriptor, ModuleRole, Panel, PanelRead, ParamOptions, ParamSpec,
    PortDefault, PortIo, PortRange, PortSpec, ProcessContext, SignalType, Widget, param_index,
};
use kudelma_dsp::blend::{Law, MemberFade};
use kudelma_dsp::filter::flushed;
use kudelma_dsp::filter::svf::{Coefficients, Svf};
use kudelma_rt::Smoothed;

/// The modes, in choice order.
const MODES: &[&str] = &["Both", "Filter only", "Amplifier only"];

/// The modes' names in the spoken line.
const SPOKEN_MODES: [&str; 3] = ["both", "filter only", "amplifier only"];

/// The modes that use the filter, so show Resonance.
const FILTERING: &[u32] = &[0, 1];

/// Mode indices.
const BOTH: usize = 0;
const FILTER_ONLY: usize = 1;

/// The follower's rise and fall time constants, in seconds (rule 22).
const RISE_SECONDS: f32 = 0.001;
const FALL_SECONDS: f32 = 0.030;

/// The cutoff at `r` of 0; it is 1000 times this at `r` of 1 (rule 21).
const CLOSED_HZ: f32 = 20.0;

/// A strike falls to this over Decay: -30 dB, `10^-1.5`. The amplifier
/// squares the control, so the output falls to -60 dB over Decay (rule 23).
const STRIKE_END: f32 = 0.031_622_775;

/// A decay time as the natural logarithm of its seconds, the domain its glide
/// runs in, from the exact logarithm so the glide is the same bits on every
/// target.
#[inline]
fn log_seconds(seconds: f32) -> f32 {
    kudelma_dsp::exact::ln(f64::from(seconds)) as f32
}

/// The follower is set to 0 below this, so `r²` stays above the subnormal
/// range and a closed gate reaches exact zeros (rules 6 and 24).
const FLUSH_R: f32 = 1e-10;

/// How long a change of mode fades, and how long the knobs glide.
const GLIDE_SECONDS: f32 = 0.01;

/// `core.filter.low-pass-gate`.
pub static LOW_PASS_GATE: ModuleDescriptor = ModuleDescriptor {
    id: "core.filter.low-pass-gate",
    version: 1,
    name: "Low-Pass Gate",
    category: "Filter",
    family: kudelma_core::Family::FiltersAndEffects,
    description: "Closes a low-pass filter and an amplifier together with one control, so a sound gets darker as it gets quieter. Strike it with a trigger for a pluck.",
    inputs: &[
        PortSpec {
            name: "in",
            label: "In",
            signal: SignalType::Audio,
            description: "The audio to pass through the gate.",
            default: PortDefault::Value(0.0),
            range: PortRange::Signal,
            channels: Channels::PerChannel,
        },
        PortSpec {
            name: "open",
            label: "Open",
            signal: SignalType::Modulation,
            description: "Adds to Open, as a share: +1 opens the gate fully. An envelope goes here.",
            default: PortDefault::Value(0.0),
            range: PortRange::Signal,
            channels: Channels::Downmix,
        },
        PortSpec {
            name: "trigger",
            label: "Trigger",
            signal: SignalType::Gate,
            description: "A rising edge strikes the gate: it opens at once, then closes over Decay. A short Decay opens it only part way, and darker.",
            default: PortDefault::Value(0.0),
            range: PortRange::Signal,
            channels: Channels::Downmix,
        },
    ],
    outputs: &[PortSpec {
        name: "out",
        label: "Out",
        signal: SignalType::Audio,
        description: "The gated audio: darker and quieter as the gate closes.",
        default: PortDefault::Value(0.0),
        range: PortRange::Signal,
        channels: Channels::PerChannel,
    }],
    params: &[
        ParamSpec {
            name: "mode",
            label: "Mode",
            description: "Both closes the filter and the amplifier together. Filter only keeps the level; Amplifier only keeps the brightness.",
            min: 0.0,
            max: 2.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(MODES),
        ParamSpec {
            name: "open",
            label: "Open",
            description: "How far the gate is open. At 0% it is closed and silent in Both.",
            min: 0.0,
            max: 1.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .percent()
        .smooth(GLIDE_SECONDS),
        ParamSpec {
            name: "decay",
            label: "Decay",
            description: "How long a strike takes to fade out almost completely.",
            min: 0.01,
            max: 5.0,
            default: 0.4,
            unit: "s",
            options: ParamOptions::DEFAULT,
        }
        .logarithmic()
        .smooth(GLIDE_SECONDS),
        ParamSpec {
            name: "resonance",
            label: "Resonance",
            description: "Boosts the frequencies near the filter's cutoff. High values ring.",
            min: 0.0,
            max: 1.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .smooth(GLIDE_SECONDS)
        .shown_when("mode", FILTERING),
    ],
    role: ModuleRole::Dsp(|config| Box::new(LowPassGate::new(config))),
    // A unit of margin each side, so the edge knobs' labels fit, and the
    // select is wide enough for "Amplifier only".
    panel: Panel::new(11, 6, &[
            Widget::select(1, 0, "mode").wide(9),
            Widget::knob(0, 3, "open"),
            Widget::knob(4, 3, "decay"),
            Widget::knob(8, 3, "resonance"),
        ])
    .spoken(spoken_line),
    displays: &[],
    data: &[],
    roles: &[],
};

/// "Low-Pass Gate, both, closed. Decay 0.4 s." With Open above 0:
/// "Low-Pass Gate, both, 40% open." (rule 25).
fn spoken_line(read: &PanelRead<'_>) -> String {
    let params = read.params;
    let mode = SPOKEN_MODES[mode_index(params[LowPassGate::MODE])];
    let open = params[LowPassGate::OPEN];
    if open > 0.0 {
        let percent = (open * 100.0).round();
        format!("Low-Pass Gate, {mode}, {percent}% open.")
    } else {
        let decay = LOW_PASS_GATE.params[LowPassGate::DECAY].value_text(params[LowPassGate::DECAY]);
        format!("Low-Pass Gate, {mode}, closed. Decay {decay}.")
    }
}

/// The mode a `mode` value names, 0 to 2; NaN reads Both.
#[inline]
fn mode_index(mode: f32) -> usize {
    if mode.is_nan() {
        BOTH
    } else {
        mode.round().clamp(0.0, 2.0) as usize
    }
}

/// The follower's coefficient for a time constant: `1 - e^(-1 / (τ f_s))`.
#[inline]
fn follower_step(seconds: f32, sample_rate: f32) -> f32 {
    1.0 - (-1.0 / (seconds * sample_rate)).exp()
}

/// State for `core.filter.low-pass-gate`: one channel.
#[derive(Clone, Copy)]
struct LowPassGate {
    sample_rate: f32,
    filter: Svf,
    /// The follower's output, `r`.
    response: f32,
    rise: f32,
    fall: f32,
    /// The strike, 1 at a rising edge, falling to `STRIKE_END` over Decay.
    strike: f32,
    edges: EdgeDetector,
    fade: MemberFade,
    mode: f32,
    open: Smoothed,
    /// Decay as its natural log, so it glides as a logarithmic knob turns.
    decay: Smoothed,
    resonance: Smoothed,
}

impl LowPassGate {
    const MODE: usize = param_index!(LOW_PASS_GATE, "mode");
    const OPEN: usize = param_index!(LOW_PASS_GATE, "open");
    const DECAY: usize = param_index!(LOW_PASS_GATE, "decay");
    const RESONANCE: usize = param_index!(LOW_PASS_GATE, "resonance");

    fn new(config: &ModuleConfig) -> Self {
        let params = LOW_PASS_GATE.params;
        let rate = config.sample_rate;
        let smoothed = |index: usize| Smoothed::new(params[index].default, rate, GLIDE_SECONDS);
        let mode = params[Self::MODE].default;
        Self {
            sample_rate: rate,
            filter: Svf::new(),
            response: 0.0,
            rise: follower_step(RISE_SECONDS, rate),
            fall: follower_step(FALL_SECONDS, rate),
            strike: 0.0,
            edges: EdgeDetector::new(),
            fade: MemberFade::new((GLIDE_SECONDS * rate).round() as u32, mode_index(mode)),
            mode,
            open: smoothed(Self::OPEN),
            decay: Smoothed::new(log_seconds(params[Self::DECAY].default), rate, GLIDE_SECONDS),
            resonance: smoothed(Self::RESONANCE),
        }
    }

    /// The strike's fall per frame for `decay` seconds: it reaches
    /// `STRIKE_END` at the end of Decay.
    #[inline]
    fn strike_step(&self, decay: f32) -> f32 {
        (STRIKE_END.ln() / (decay * self.sample_rate)).exp()
    }

    /// One frame of the control: takes the knob, the jack, and the trigger,
    /// and returns `r` (rules 21 to 23).
    #[inline]
    fn control(&mut self, open: f32, jack: f32, trigger: f32, decay: f32) -> f32 {
        if self.edges.rising(trigger) {
            self.strike = 1.0;
        } else {
            self.strike = flushed(self.strike * self.strike_step(decay));
        }
        let c = kudelma_dsp::guard(open + jack + self.strike).clamp(0.0, 1.0);
        let step = if c > self.response { self.rise } else { self.fall };
        self.response += step * (c - self.response);
        if self.response < FLUSH_R {
            self.response = 0.0;
        }
        self.response
    }
}

/// Reads a finite value in `min..=max`; NaN reads `fallback`.
#[inline]
fn finite_in(value: f32, min: f32, max: f32, fallback: f32) -> f32 {
    if value.is_nan() {
        fallback
    } else {
        value.clamp(min, max)
    }
}

impl Module for LowPassGate {
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let (mode_p, open_p, decay_p, resonance_p) = (
            io.param(Self::MODE),
            io.param(Self::OPEN),
            io.param(Self::DECAY),
            io.param(Self::RESONANCE),
        );
        let decay_spec = &LOW_PASS_GATE.params[Self::DECAY];
        // `split` binds by position: `in`, `open`, `trigger`, then `out`.
        let ([input, open_in, trigger_in], [out]) = io.split::<3, 1>();
        for i in 0..input.len() {
            let x = kudelma_dsp::guard(input[i]);
            let open = finite_in(open_p.at_or(i, self.open.tick()), 0.0, 1.0, 0.0);
            let decay = finite_in(
                decay_p.at_or(i, kudelma_dsp::exact::exp(self.decay.tick())),
                decay_spec.min,
                decay_spec.max,
                decay_spec.default,
            );
            let resonance = finite_in(resonance_p.at_or(i, self.resonance.tick()), 0.0, 1.0, 0.0);
            let r = self.control(open, kudelma_dsp::guard(open_in[i]), trigger_in[i], decay);

            let cutoff = (CLOSED_HZ * 1000f32.powf(r)).clamp(5.0, 0.45 * self.sample_rate);
            let coefficients = Coefficients::new(cutoff, svf_damping(resonance), self.sample_rate);
            let low = self.filter.tick(x, coefficients).low;
            let low = if low.is_finite() {
                // A ringing filter reaches exact zeros (rule 6).
                self.filter.flush();
                flushed(low)
            } else {
                self.filter.reset();
                0.0
            };
            let amp = r * r;
            let mode_out = |mode: usize| match mode {
                BOTH => amp * low,
                FILTER_ONLY => low,
                _ => amp * x,
            };

            let target = mode_index(mode_p.at_or(i, self.mode));
            let blend = self.fade.tick_with(target, Law::Linear);
            let mut y = blend.gain_to * mode_out(blend.to);
            if blend.from != blend.to {
                y += blend.gain_from * mode_out(blend.from);
            }
            out[i] = y;
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        match index {
            Self::MODE => self.mode = value,
            Self::OPEN => self.open.set_target(value),
            Self::DECAY => self.decay.set_target(log_seconds(value)),
            Self::RESONANCE => self.resonance.set_target(value),
            _ => {}
        }
    }

    fn param_glide(&self, index: usize) -> Option<f32> {
        match index {
            Self::OPEN => self.open.gliding(),
            Self::DECAY => self.decay.gliding().map(kudelma_dsp::exact::exp),
            Self::RESONANCE => self.resonance.gliding(),
            _ => None,
        }
    }

    /// Closes the gate, clears the filter, and snaps the knobs to their
    /// targets.
    fn reset(&mut self) {
        self.filter.reset();
        self.response = 0.0;
        self.strike = 0.0;
        self.edges.reset();
        self.fade.reset(mode_index(self.mode));
        for smoothed in [&mut self.open, &mut self.decay, &mut self.resonance] {
            smoothed.reset(smoothed.target());
        }
    }
}

#[cfg(test)]
mod tests;
