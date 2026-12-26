//! `core.fx.subharmonic`: the Subharmonic (MT-SHAPE-04), which follows the
//! pitch of a single-note input and adds a sine at a whole-number fraction
//! of it. Spec: `docs/design/subharmonic.md`. The algorithm is
//! [`kudelma_dsp::subharmonic`].

use kudelma_core::role::roles;
use kudelma_core::{
    Channels, DisplayKind, DisplayRange, DisplaySpec, FillsRole, Module, ModuleConfig, ModuleDescriptor, ModuleRole,
    Panel, PanelRead, ParamOptions, ParamSpec, PortDefault, PortIo, PortRange, PortSpec, ProcessContext, SignalType,
    Widget, param_index,
};
use kudelma_dsp::subharmonic::{DIVISIONS, Subharmonic as Tracker};
use kudelma_rt::Smoothed;

/// How long Mix glides.
const GLIDE_SECONDS: f32 = 0.01;

/// `core.fx.subharmonic`.
pub static SUBHARMONIC: ModuleDescriptor = ModuleDescriptor {
    id: "core.fx.subharmonic",
    version: 1,
    name: "Subharmonic",
    category: "Effect",
    family: kudelma_core::Family::FiltersAndEffects,
    description: "Follows the pitch of a single-note input and adds a sine at a half, a third, or a smaller fraction of it.",
    inputs: &[PortSpec {
        name: "in",
        label: "In",
        signal: SignalType::Audio,
        description: "One note at a time: a bass, a voice, a lead. A chord gives an unsteady sub tone.",
        default: PortDefault::Value(0.0),
        range: PortRange::Signal,
        channels: Channels::PerChannel,
    }],
    outputs: &[
        PortSpec {
            name: "out",
            label: "Out",
            signal: SignalType::Audio,
            description: "The mix of the input and the sub tone.",
            default: PortDefault::Value(0.0),
            range: PortRange::Signal,
            channels: Channels::PerChannel,
        },
        PortSpec {
            name: "sub",
            label: "Sub",
            signal: SignalType::Audio,
            description: "The sub tone alone, before the mix.",
            default: PortDefault::Value(0.0),
            range: PortRange::Signal,
            channels: Channels::PerChannel,
        },
    ],
    params: &[
        ParamSpec {
            name: "division",
            label: "Division",
            description: "The sub tone is the input's frequency divided by this: 2 is an octave down, 3 an octave and a fifth. On the picture, drag to the left for more.",
            min: 2.0,
            max: 8.0,
            default: 2.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer(),
        ParamSpec {
            name: "mix",
            label: "Mix",
            description: "0% is the input alone, and 100% the sub tone alone.",
            min: 0.0,
            max: 1.0,
            default: 0.5,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .percent()
        .smooth(GLIDE_SECONDS),
    ],
    role: ModuleRole::Dsp(|config| Box::new(Subharmonic::new(config))),
    // The picture first, then its controls, centred. Division is a count,
    // so a number tile, level with the knob's dial, as on the Delay.
    panel: Panel::new(11, 8, &[
            Widget::face(0, 0, 11, 5, &face::FACE),
            Widget::number(2, 5, "division").wide(3),
            Widget::knob(6, 5, "mix"),
        ])
    .spoken(spoken_line),
    displays: &[DisplaySpec {
        name: "sub_frequency",
        label: "Sub frequency",
        description: "The sub tone's frequency once a period is found, and 0 before.",
        kind: DisplayKind::Level,
        range: DisplayRange {
            format: kudelma_core::DisplayFormat::Number { decimals: 1 },
            min: 0.0,
            max: 1_000.0,
            unit: "Hz",
        },
        text: None,
    }],
    data: &[],
    roles: &[FillsRole::of(&roles::EFFECT)],
};

/// "Subharmonic, divide by 2. Mix 50%.", and with a period found
/// "Subharmonic, divide by 2, sub 55 Hz. Mix 50%." (rule 9).
fn spoken_line(read: &PanelRead<'_>) -> String {
    let params = read.params;
    let division = division_from(params[Subharmonic::DIVISION]);
    let mix = SUBHARMONIC.params[Subharmonic::MIX].value_text(params[Subharmonic::MIX]);
    let sub = match read.displays.first() {
        Some(&hz) if hz > 0.0 => format!(", sub {} Hz", (hz * 10.0).round() / 10.0),
        _ => String::new(),
    };
    format!("Subharmonic, divide by {division}{sub}. Mix {mix}.")
}

/// The division a `division` value names, 2 to 8; NaN reads 2.
#[inline]
fn division_from(value: f32) -> u32 {
    let (low, high) = (*DIVISIONS.start(), *DIVISIONS.end());
    if value.is_nan() {
        low
    } else {
        value.round().clamp(low as f32, high as f32) as u32
    }
}

/// State for `core.fx.subharmonic`: one channel.
#[derive(Clone)]
struct Subharmonic {
    tracker: Tracker,
    mix: Smoothed,
    division: f32,
}

impl Subharmonic {
    const DIVISION: usize = param_index!(SUBHARMONIC, "division");
    const MIX: usize = param_index!(SUBHARMONIC, "mix");

    fn new(config: &ModuleConfig) -> Self {
        let params = SUBHARMONIC.params;
        Self {
            tracker: Tracker::new(config.sample_rate),
            mix: Smoothed::new(params[Self::MIX].default, config.sample_rate, GLIDE_SECONDS),
            division: params[Self::DIVISION].default,
        }
    }
}

impl Module for Subharmonic {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        let Some(other) = other.as_any().downcast_ref::<Self>() else {
            return false;
        };
        *self = other.clone();
        true
    }

    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let (division_p, mix_p) = (io.param(Self::DIVISION), io.param(Self::MIX));
        // `split` binds by position: `in`, then `out` and `sub`.
        let ([input], [out, sub]) = io.split::<1, 2>();
        for i in 0..input.len() {
            let x = kudelma_dsp::guard(input[i]);
            let division = division_from(division_p.at_or(i, self.division));
            let tone = self.tracker.tick(x, division);
            let mix = mix_p.at_or(i, self.mix.tick());
            let mix = if mix.is_nan() { 0.0 } else { mix.clamp(0.0, 1.0) };
            sub[i] = tone;
            out[i] = (1.0 - mix) * x + mix * tone;
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        match index {
            Self::DIVISION => self.division = value,
            Self::MIX => self.mix.set_target(value),
            _ => {}
        }
    }

    fn param_glide(&self, index: usize) -> Option<f32> {
        (index == Self::MIX).then(|| self.mix.gliding()).flatten()
    }

    /// Forgets the period and snaps Mix to its target.
    fn reset(&mut self) {
        self.tracker.reset();
        self.mix.reset(self.mix.target());
    }

    fn displays(&self, values: &mut [f32]) {
        values[0] = self.tracker.frequency().unwrap_or(0.0);
    }
}

mod face;
#[cfg(test)]
mod tests;
