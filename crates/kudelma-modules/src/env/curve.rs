//! `core.mod.curve` (MT-MOD-02): one drawn curve read by a phase.
//!
//! Spec: `docs/design/modulation-sources.md`, Curve.

use kudelma_core::{
    Channels, CurvePoint, CurveSnap, CurveSpec, CurveWidget, DataDefault, DataKind, DataSlotSpec, DisplayKind,
    DisplayRange, DisplaySpec, Module, ModuleDescriptor, ModuleRole, Panel, PortDefault, PortIo, PortSpec,
    ProcessContext, SignalType, Widget, data_index, input_index, output_index,
};
use kudelma_core::{FillsRole, roles};
use kudelma_dsp::phase::wrap;

/// `core.mod.curve`: reads its drawn curve at the phase, so a curve drawn
/// once plays once a cycle. Unpatched, the phase is the bar's.
pub static CURVE: ModuleDescriptor = ModuleDescriptor {
    id: "core.mod.curve",
    version: 1,
    name: "Curve",
    category: "Modulation source",
    family: kudelma_core::Family::Modulation,
    description: "Plays a curve you draw, once each cycle of its phase: a drawn LFO shape, or a rise and fall over a bar.",
    inputs: &[PortSpec {
        name: "phase",
        label: "Phase",
        description: "Where to read the curve, from 0 to 1. With no cable, it follows the bar.",
        signal: SignalType::Phase,
        default: PortDefault::BarPhase,
        range: kudelma_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }],
    outputs: &[PortSpec {
        name: "out",
        label: "Out",
        description: "The curve's level at the phase, from 0 to 1.",
        signal: SignalType::Modulation,
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Span(0.0, 1.0),
        channels: Channels::PerChannel,
    }],
    params: &[],
    role: ModuleRole::Dsp(|_| Box::new(CurveReader::default())),
    panel: Panel::new(15, 7, &WIDGETS),
    displays: &DISPLAYS,
    data: &[DataSlotSpec {
        name: "curve",
        label: "Curve",
        description: "The curve to play: its level, from 0 to 1, over one cycle of the phase.",
        kind: DataKind::Curve(CurveSpec {
            wrap: false,
            odd: false,
            pins: None,
            markers: &[],
        }),
        saved: true,
        default: DataDefault::Curve(&[CurvePoint::new(0.0, 0.0), CurvePoint::new(1.0, 1.0)]),
        shown_when: None,
    }],
    roles: &[FillsRole::of(&roles::MODULATOR)],
};

/// The panel: the curve, editable on the tile, with its live position,
/// coloured as `out`'s signal.
static WIDGETS: [Widget; 1] = [Widget::curve(0, 0, "curve", &PLAYED)];

/// The curve widget of [`CURVE`].
static PLAYED: CurveWidget = CurveWidget::new(15, 7, "phase", "level")
    .position("position")
    .snap(CurveSnap::Beats)
    .signal_of("out");

/// The display value of [`CURVE`]: where the curve is read.
static DISPLAYS: [DisplaySpec; 1] = [DisplaySpec {
    name: "position",
    label: "Position",
    description: "Where the curve is read, from 0 to 1.",
    kind: DisplayKind::Level,
    range: DisplayRange::UNIT,
    text: None,
}];

/// The module behind [`CURVE`].
#[derive(Debug, Default, Clone)]
struct CurveReader {
    /// The segment the last frame read, so the next read walks on from it.
    /// Only a speed-up: the value is the same bits for any hint.
    hint: usize,
    /// Where the last frame read the curve, for the display `position`.
    position: f32,
}

impl CurveReader {
    const PHASE_IN: usize = input_index!(CURVE, "phase");
    const OUT: usize = output_index!(CURVE, "out");
    const CURVE: usize = data_index!(CURVE, "curve");
}

impl Module for CurveReader {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let curve = io.curve(Self::CURVE);
        for frame in 0..io.frames() {
            let phase = io.input(Self::PHASE_IN)[frame];
            // A non-finite phase reads as 0 and leaves nothing behind.
            let x = if phase.is_finite() { wrap(phase) } else { 0.0 };
            io.output(Self::OUT)[frame] = curve.value_from(x, &mut self.hint);
            self.position = x;
        }
    }

    fn reset(&mut self) {
        *self = Self::default();
    }

    fn displays(&self, values: &mut [f32]) {
        values[0] = self.position;
    }
}

#[cfg(test)]
mod tests;
