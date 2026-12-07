//! Clock to Phase (MT-PHASE-09): turns triggers into a phase, so a clock from
//! outside can be multiplied, shifted, and swung like any other phase
//! (docs/design/clock.md, Clock to phase).

use super::{RING_ONE_ROWS, ring_face};
use crate::math::LINE_COLUMNS;
use loom_core::signal::{EdgeDetector, trigger};
use loom_core::{
    Channels, DisplayKind, DisplayRange, DisplaySpec, FaceSpec, Module, ModuleDescriptor, ModuleRole, Panel,
    PortDefault, PortIo, PortSpec, ProcessContext, RingForm, SignalType, Widget,
};
use loom_dsp::phase::fraction;

/// `loom.phase.from-clock`: a phase that crosses the cycle once per clock
/// period, the time between the last two triggers.
pub static FROM_CLOCK: ModuleDescriptor = ModuleDescriptor {
    id: "loom.phase.from-clock",
    version: 1,
    name: "Clock to Phase",
    category: "Phase",
    family: loom_core::Family::TimeAndRhythm,
    description: "Turns a steady clock's triggers into a phase, one cycle per trigger. Patch Phase Scale and Phase Trigger after it to multiply the clock.",
    inputs: &[PortSpec {
        name: "clock",
        label: "Clock",
        signal: SignalType::Gate,
        description: "The triggers to follow. The time between the last two sets the speed.",
        default: PortDefault::Value(0.0),
        range: loom_core::PortRange::Signal,
        channels: Channels::Downmix,
    }],
    outputs: &[
        PortSpec {
            name: "phase",
            label: "Phase",
            signal: SignalType::Phase,
            description: "Rises from 0 to 1 over each clock period. It holds below 1 when the next trigger is late.",
            default: PortDefault::Value(0.0),
            range: loom_core::PortRange::Signal,
            channels: Channels::PerChannel,
        },
        PortSpec {
            name: "running",
            label: "Running",
            signal: SignalType::Gate,
            description: "High while the clock runs. Goes low after two periods with no trigger.",
            default: PortDefault::Value(0.0),
            range: loom_core::PortRange::Signal,
            channels: Channels::PerChannel,
        },
    ],
    params: &[],
    role: ModuleRole::Dsp(|_| Box::new(FromClock::default())),
    panel: Panel::new(
        LINE_COLUMNS,
        RING_ONE_ROWS + 2,
        &[
            Widget::face(0, 0, LINE_COLUMNS, RING_ONE_ROWS, &FROM_CLOCK_FACE),
            Widget::light(4, RING_ONE_ROWS, "running"),
        ],
    ),
    displays: &[DisplaySpec {
        name: "running",
        label: "Running",
        description: "Lit while the clock runs.",
        kind: DisplayKind::Level,
        range: DisplayRange::UNIT,
        text: None,
    }],
    data: &[],
    roles: &[],
};

/// Clock to Phase's face: one ring, the phase it makes, which says when the
/// clock has stopped (module-faces.md, Which phase ring is which).
static FROM_CLOCK_FACE: FaceSpec = ring_face(
    &[],
    RingForm::One {
        output: "phase",
        words: "Cycle phase",
        from_transport: false,
        running: Some("running"),
    },
);

/// State for `loom.phase.from-clock`. Time is a count of samples, so the output
/// is the same at any block size.
#[derive(Clone, Default)]
struct FromClock {
    edge: EdgeDetector,
    /// Samples since the last trigger. `None` before the first trigger, and
    /// after the clock has stopped.
    since: Option<u64>,
    /// Samples between the last two triggers. `None` until there are two.
    period: Option<u64>,
    /// The output phase, which holds where it is when the clock stops.
    phase: f32,
}

impl FromClock {
    /// Moves on one sample. A trigger starts a new cycle and, when there was one
    /// before it, measures the period.
    fn tick(&mut self, fired: bool) {
        self.since = self.since.map(|since| since.saturating_add(1));
        // The stop comes first: a trigger exactly two periods after the last is
        // in time, and one a sample later starts a new measurement.
        if let (Some(since), Some(period)) = (self.since, self.period)
            && since > period.saturating_mul(2)
        {
            self.since = None;
            self.period = None;
        }
        if fired {
            self.period = self.since;
            self.since = Some(0);
        }
        self.phase = match (self.since, self.period) {
            (Some(since), Some(period)) => fraction(since, period),
            // One trigger, and no period yet.
            (Some(_), None) => 0.0,
            // Not started, or stopped: the phase holds.
            (None, _) => self.phase,
        };
    }
}

impl Module for FromClock {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        loom_core::copy_state(self, other)
    }

    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let ([clock], [phase, running]) = io.split::<1, 2>();
        for ((phase, running), &clock) in phase.iter_mut().zip(running).zip(clock) {
            let fired = self.edge.rising(clock);
            self.tick(fired);
            *phase = self.phase;
            *running = trigger(self.period.is_some());
        }
    }

    fn displays(&self, values: &mut [f32]) {
        values[0] = trigger(self.period.is_some());
    }

    fn reset(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests;
