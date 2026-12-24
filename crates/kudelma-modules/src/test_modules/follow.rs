//! `test.follow`: a module that follows the patch scale, standing in for the
//! pitch quantiser in engine tests (scale-and-tuning.md).

use super::*;
use kudelma_core::param_index;
use kudelma_core::scale::Scale;

/// Follows the patch scale, or its own, and writes what it read.
pub static FOLLOW: ModuleDescriptor = ModuleDescriptor {
    id: "test.follow",
    version: 1,
    name: "Test follow",
    category: "Test",
    family: kudelma_core::Family::Interface,
    description: "Writes the root and the number of notes of the scale it follows, on each frame.",
    inputs: &[PortSpec {
        name: "in",
        label: "In",
        description: "Added to the root output, so a test can make a loop through it.",
        signal: SignalType::Modulation,
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }],
    outputs: &[
        PortSpec {
            name: "root",
            label: "Root",
            description: "The pitch of the scale's root in octave 0, plus the input.",
            signal: SignalType::Pitch,
            default: PortDefault::Value(0.0),
            range: kudelma_core::PortRange::Signal,
            channels: Channels::PerChannel,
        },
        PortSpec {
            name: "notes",
            label: "Notes",
            description: "How many notes the scale has in one period of the tuning.",
            signal: SignalType::Modulation,
            default: PortDefault::Value(0.0),
            range: kudelma_core::PortRange::Span(0.0, 64.0),
            channels: Channels::PerChannel,
        },
    ],
    params: &[
        ParamSpec {
            name: "scale",
            label: "Scale",
            description: "Patch follows the patch's active scale; Own uses this module's own.",
            min: 0.0,
            max: 1.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .shapes_graph()
        .patch_scale()
        .choices(&["Patch", "Own"]),
        ParamSpec {
            name: "own_root",
            label: "Own root",
            description: "The root of the module's own scale, which has every step in.",
            min: 0.0,
            max: 63.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer(),
    ],
    role: ModuleRole::Dsp(|_| Box::new(Follow::default())),
    panel: Panel::new(6, 6, &[Widget::select(0, 0, "scale"), Widget::number(0, 3, "own_root")]),
    displays: &[],
    data: &[],
    roles: &[],
};

/// State for [`FOLLOW`].
#[derive(Debug, Clone, Default)]
struct Follow {
    own: bool,
    own_root: u8,
}

impl Follow {
    const SCALE: usize = param_index!(FOLLOW, "scale");
    const OWN_ROOT: usize = param_index!(FOLLOW, "own_root");
}

impl Module for Follow {
    fn process(&mut self, ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let count = ctx.tuning().count();
        let own = Scale::new(self.own_root.min((count - 1) as u8), u64::MAX).fit(count);
        let ([input], [root, notes]) = io.split::<1, 2>();
        for i in 0..root.len() {
            let view = if self.own { ctx.own_scale(&own) } else { ctx.scale_at(i) };
            root[i] = view.tuning.pitch_of(view.scale.root(), 0) + input[i];
            notes[i] = view.scale.notes(count) as f32;
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        match index {
            Self::SCALE => self.own = value >= 0.5,
            Self::OWN_ROOT => self.own_root = value.round().clamp(0.0, 63.0) as u8,
            _ => {}
        }
    }

    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }
}
