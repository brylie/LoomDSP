//! Span Phase (MT-PHASE-07): a phase over a number of bars, fixed to bar 1
//! (`docs/design/clock.md`, Span Phase details).

use super::{RING_ONE_ROWS, ring_face};
use loom_core::signal::{WrapDetector, trigger};
use loom_core::{
    Channels, DisplayKind, DisplayRange, DisplaySpec, FaceSpec, Module, ModuleDescriptor, ModuleRole, Panel,
    ParamOptions, ParamSpec, PortDefault, PortIo, PortSpec, ProcessContext, RingForm, SignalType, TriggerFlag, Widget,
};
use loom_dsp::phase::fraction;

/// The panel's width: a number and a light side by side, as on the Clock.
const COLUMNS: u8 = 12;

/// The most bars a span covers.
const BARS_MAX: f32 = 64.0;

/// `loom.phase.span`: a phase that covers a number of bars, counted from
/// bar 1.
pub static SPAN: ModuleDescriptor = ModuleDescriptor {
    id: "loom.phase.span",
    version: 1,
    name: "Span Phase",
    category: "Phase",
    family: loom_core::Family::TimeAndRhythm,
    description: "A phase that runs once across a number of bars, counted from bar 1, so it has the same value at the same place in the song after any stop, jump, or reset.",
    inputs: &[],
    outputs: &[
        PortSpec {
            name: "phase",
            label: "Phase",
            signal: SignalType::Phase,
            description: "From 0 at the start of each span to 1 at its end.",
            default: PortDefault::Value(0.0),
            range: loom_core::PortRange::Signal,
            channels: Channels::PerChannel,
        },
        PortSpec {
            name: "trigger",
            label: "Trigger",
            signal: SignalType::Gate,
            description: "Fires at the start of each span while the transport runs.",
            default: PortDefault::Value(0.0),
            range: loom_core::PortRange::Signal,
            channels: Channels::PerChannel,
        },
        PortSpec {
            name: "bar",
            label: "Bar",
            signal: SignalType::Phase,
            description: "The bar inside the span as a count: 0 in the first, then up by 1 / Bars for each.",
            default: PortDefault::Value(0.0),
            range: loom_core::PortRange::Signal,
            channels: Channels::PerChannel,
        },
    ],
    params: &[ParamSpec {
        name: "bars",
        label: "Bars",
        description: "How many bars one cycle covers.",
        min: 1.0,
        max: BARS_MAX,
        default: 4.0,
        unit: "",
        options: ParamOptions::DEFAULT,
    }
    .integer()],
    role: ModuleRole::Dsp(|_| Box::new(SpanPhase::new())),
    panel: Panel::new(
        COLUMNS,
        RING_ONE_ROWS + 2,
        &[
            Widget::face(0, 0, COLUMNS, RING_ONE_ROWS, &SPAN_FACE),
            Widget::number(0, RING_ONE_ROWS, "bars"),
            Widget::light(9, RING_ONE_ROWS, "fired"),
        ],
    ),
    displays: &[DisplaySpec {
        name: "fired",
        label: "Fired",
        description: "Flashes at the start of each span.",
        kind: DisplayKind::Trigger,
        range: DisplayRange::UNIT,
        text: None,
    }],
    data: &[],
    roles: &[],
};

/// Span Phase's face: one ring, the phase it makes from the transport.
static SPAN_FACE: FaceSpec = ring_face(
    &[],
    RingForm::One {
        output: "phase",
        words: "Span phase",
        from_transport: true,
        running: None,
    },
);

/// A whole-number parameter's value as a number of bars.
fn bars(value: f32) -> u32 {
    value.round().clamp(1.0, BARS_MAX) as u32
}

/// State for `loom.phase.span`. The phase needs none: it comes from the
/// transport's position. The state is for the trigger.
#[derive(Clone)]
struct SpanPhase {
    bars: u32,
    /// The bars the last frame used. A change re-arms the trigger.
    active: u32,
    wrap: WrapDetector,
    fired: TriggerFlag,
}

impl SpanPhase {
    const BARS: usize = SPAN.param_index("bars").unwrap();

    fn new() -> Self {
        Self {
            bars: 4,
            active: 4,
            wrap: WrapDetector::new(),
            fired: TriggerFlag::default(),
        }
    }
}

impl Module for SpanPhase {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        loom_core::copy_state(self, other)
    }

    fn process(&mut self, ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let transport = ctx.transport();
        let playing = transport.playing();
        // As on the Clock: a stop or a jump starts the wrap rule afresh, so
        // the next playing frame fires only exactly at a span's start.
        if transport.jumped() || !playing {
            self.wrap.reset();
        }
        let bars_mod = io.param(Self::BARS);
        let quarters_per_bar = transport.quarters_per_bar();
        let ([], [phase_out, trigger_out, bar_out]) = io.split::<0, 3>();
        for i in 0..phase_out.len() {
            let bars = bars_mod.map_or(i, self.bars, bars);
            if bars != self.active {
                // A new length moves the phase at once; it must not fire.
                self.active = bars;
                self.wrap.reset();
            }
            let phase = transport.phase_at(i, f64::from(bars) * quarters_per_bar);
            let fired = playing && self.wrap.wrapped(phase);
            self.fired.record(fired);
            phase_out[i] = phase;
            trigger_out[i] = trigger(fired);
            let bar = transport.bar_at(i).0.rem_euclid(i64::from(bars));
            bar_out[i] = fraction(bar as u64, u64::from(bars));
        }
    }

    fn displays(&self, values: &mut [f32]) {
        values[0] = self.fired.take();
    }

    fn set_param(&mut self, index: usize, value: f32) {
        if index == Self::BARS {
            self.bars = bars(value);
        }
    }

    fn reset(&mut self) {
        self.wrap.reset();
    }
}

#[cfg(test)]
mod tests;
