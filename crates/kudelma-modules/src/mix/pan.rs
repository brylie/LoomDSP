//! `core.mix.pan` (MT-MIX-03): one strip of the Stereo Mixer alone, with a
//! jack for its pan. Spec: `docs/design/stereo.md`, The stereo tool.

use super::stereo::PAN_WORDS;
use super::stereo_port;
use super::strip::PanStrip;
use kudelma_core::{
    Channels, Module, ModuleConfig, ModuleDescriptor, ModuleRole, Panel, ParamOptions, ParamSpec, PortDefault, PortIo,
    PortSpec, ProcessContext, SignalType, Widget, input_index, output_index, param_index,
};

/// `core.mix.pan` (MT-MIX-03): places a sound between left and right.
pub static PAN: ModuleDescriptor = ModuleDescriptor {
    id: "core.mix.pan",
    version: 1,
    name: "Pan",
    category: "Mix",
    family: kudelma_core::Family::LevelAndRouting,
    description: "Places a sound between left and right, keeping its loudness. A stereo cable is balanced instead.",
    inputs: &[
        stereo_port(
            "in",
            "In",
            "The signal to place, mono or stereo. A mono cable is panned and a stereo cable is balanced.",
            Channels::Stereo,
        ),
        PortSpec {
            name: "pan",
            label: "Pan",
            signal: SignalType::Modulation,
            description: "Added to the Pan knob: -1 is a full turn left and 1 a full turn right.",
            default: PortDefault::Value(0.0),
            range: kudelma_core::PortRange::Span(-1.0, 1.0),
            channels: Channels::Downmix,
        },
    ],
    outputs: &[stereo_port(
        "out",
        "Out",
        "The placed signal, on a stereo cable.",
        Channels::Stereo,
    )],
    params: &[ParamSpec {
        name: "pan",
        label: "Pan",
        description: "Where the sound sits between left and right. Pan for a mono cable, balance for a stereo cable.",
        min: -1.0,
        max: 1.0,
        default: 0.0,
        unit: "",
        options: ParamOptions::DEFAULT,
    }
    .centred(&PAN_WORDS)
    .smooth(0.005)],
    role: ModuleRole::Dsp(|config| Box::new(Pan::new(config))),
    panel: Panel::new(3, 3, &[Widget::knob(0, 0, "pan")]),
    displays: &[],
    data: &[],
    roles: &[],
};

/// State for `core.mix.pan`: one pan strip.
#[derive(Clone)]
pub(super) struct Pan {
    strip: PanStrip,
    /// False until the first call, which sets the law at once, so a patch
    /// that opens with a stereo cable does not glide from a pan.
    started: bool,
}

impl Pan {
    pub(super) const PAN: usize = param_index!(PAN, "pan");
    const IN: usize = input_index!(PAN, "in");
    const PAN_IN: usize = input_index!(PAN, "pan");
    const OUT: usize = output_index!(PAN, "out");

    /// A centred Pan.
    fn new(config: &ModuleConfig) -> Self {
        Self {
            strip: PanStrip::new(config.sample_rate, PAN.params[Self::PAN].options.smooth_seconds),
            started: false,
        }
    }
}

impl Module for Pan {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        self.strip.follow_width(io.is_stereo_input(Self::IN), self.started);
        self.started = true;
        let pan_mod = io.param(Self::PAN);
        let [in_left, in_right] = io.stereo_input(Self::IN);
        // On a downmixed input this is the input twice; the slice does not
        // borrow `io`, so it can be held while the output is written.
        let [jack, _] = io.stereo_input(Self::PAN_IN);
        let [out_left, out_right] = io.stereo_output(Self::OUT);
        for i in 0..out_left.len() {
            // The jack adds after the assignments, and the sum is clamped to
            // the knob's range. A jack value that is not finite is left out.
            let knob = pan_mod.at_or(i, self.strip.tick_pan());
            let position = if jack[i].is_finite() {
                (knob + jack[i]).clamp(-1.0, 1.0)
            } else {
                knob
            };
            let (gain_left, gain_right) = self.strip.gains(position);
            out_left[i] = in_left[i] * gain_left;
            out_right[i] = in_right[i] * gain_right;
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        if index == Self::PAN {
            self.strip.set_pan(value);
        }
    }

    /// The pan reports its glide.
    fn param_glide(&self, index: usize) -> Option<f32> {
        (index == Self::PAN).then(|| self.strip.glide()).flatten()
    }

    fn reset(&mut self) {
        self.strip.reset();
    }
}
