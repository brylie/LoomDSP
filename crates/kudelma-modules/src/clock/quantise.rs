//! Clock Quantise (MT-CLOCK-04): holds an event until the next grid
//! point, so a launch lands on the beat or the bar (`docs/design/clock.md`,
//! Clock Quantise details).

use super::{NOTE_LENGTHS, rate_beats, rate_index};
use crate::gate::step_follower::{StepFollower, StepFrame, StepSource};
use crate::gate::{gate_input, gate_output};
use kudelma_core::signal::{EdgeDetector, WrapDetector, trigger};
use kudelma_core::{
    BlockFlag, Channels, DisplayKind, DisplayRange, DisplaySpec, Module, ModuleDescriptor, ModuleRole, Panel,
    ParamOptions, ParamSpec, PortDefault, PortIo, PortSpec, ProcessContext, SignalType, TransportInfo, Widget,
    input_index, param_index,
};

/// The most grid points in one cycle of the phase.
const STEPS_MAX: f32 = 64.0;

/// The index of the default note length, 1 bar, in [`NOTE_LENGTHS`].
const ONE_BAR: usize = 6;

/// `core.clock.quantise`: holds an event until the next grid point.
pub static QUANTISE: ModuleDescriptor = ModuleDescriptor {
    id: "core.clock.quantise",
    // Version 2: `source` starts with Notes, so the numbers of Phase and
    // Clock moved up by one.
    version: 2,
    name: "Clock Quantise",
    category: "Clock",
    family: kudelma_core::Family::TimeAndRhythm,
    description: "Holds a trigger or a gate until the next grid point, so a launch lands on time: the next bar, the next quarter note, or any note length. A phase or a clock can set the grid too.",
    inputs: &[
        gate_input(
            "trigger",
            "Trigger",
            "The event to hold. A rising edge waits for the next grid point, and a gate ends on one too.",
        ),
        PortSpec {
            name: "phase",
            label: "Phase",
            signal: SignalType::Phase,
            description: "The grid: a grid point each time the phase enters one of its steps. A cable here sets the grid in every mode, with Steps grid points in each cycle. With no cable, Phase mode follows the bar and waits while the transport is stopped.",
            default: PortDefault::BarPhase,
            range: kudelma_core::PortRange::Signal,
            channels: Channels::Downmix,
        },
        gate_input(
            "clock",
            "Clock",
            "Each rising edge is a grid point, in Clock mode while the phase input has no cable.",
        ),
        gate_input(
            "reset",
            "Reset",
            "A rising edge drops a held event and ends the output gate, with no trigger.",
        ),
    ],
    outputs: &[
        gate_output("trigger", "Trigger", "Fires on the grid point that lets an event through."),
        gate_output(
            "gate",
            "Gate",
            "The input gate with both its edges moved to grid points. A short trigger gives one grid step.",
        ),
    ],
    params: &[
        ParamSpec {
            name: "source",
            label: "Source",
            description: "Notes: a grid point at each note length, with the transport. Phase: the grid comes from the phase. Clock: each clock is a grid point. A cable in Phase always wins: it sets the grid in every mode.",
            min: 0.0,
            max: 2.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["Notes", "Phase", "Clock"])
        .unplugged(
            "phase",
            &["a grid point at each note length", "", "a grid point on each clock"],
            &["clock", "note"],
        ),
        ParamSpec {
            name: "steps",
            label: "Steps",
            description: "How many grid points each cycle of the phase has: 1 is each bar line with no cable, 4 each beat of a bar of 4/4.",
            min: 1.0,
            max: STEPS_MAX,
            default: 1.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .shown_when("source", &[1]),
        ParamSpec {
            name: "note",
            label: "Note length",
            description: "The time from one grid point to the next, counted from bar 1: 4 bars to 1/32, straight, dotted, or triplet.",
            min: 0.0,
            max: (NOTE_LENGTHS.len() - 1) as f32,
            default: ONE_BAR as f32,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(NOTE_LENGTHS)
        .shown_when("source", &[0]),
    ],
    role: ModuleRole::Dsp(|_| Box::new(Quantise::new())),
    panel: Panel::new(15, 3, &[
            Widget::select(0, 0, "source").wide(5),
            // At most one of the pair shows, by Source (ADR-0030). Both are
            // boxes, so the row stands at one height whichever shows.
            Widget::select(5, 0, "note").wide(7),
            Widget::number(5, 0, "steps").wide(4),
            Widget::light(12, 0, "waiting"),
            Widget::light(0, 0, "fired").beside("trigger"),
        ]),
    displays: &[
        DisplaySpec {
            name: "waiting",
            label: "Waiting",
            description: "Lit while an event waits for the next grid point.",
            kind: DisplayKind::Level,
            range: DisplayRange::UNIT,
            text: None,
        },
        DisplaySpec {
            name: "fired",
            label: "Fired",
            description: "Flashes when an event goes through.",
            kind: DisplayKind::Trigger,
            range: DisplayRange::UNIT,
            text: None,
        },
    ],
    data: &[],
    roles: &[],
};

/// A whole-number parameter's value as a number of steps.
fn steps(value: f32) -> u32 {
    value.round().clamp(1.0, STEPS_MAX) as u32
}

/// Where the grid comes from while `phase` has no cable: the choices of
/// `source`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Source {
    Notes,
    Phase,
    Clock,
}

impl Source {
    /// The choice at a value of the `source` parameter.
    fn from_value(value: f32) -> Self {
        match value {
            v if v >= 1.5 => Self::Clock,
            v if v >= 0.5 => Self::Phase,
            _ => Self::Notes,
        }
    }
}

/// The grid of a note length: the frames where a Clock of that length, with
/// no swing, fires.
#[derive(Clone)]
struct NoteGrid {
    /// The note length of the last frame, or `None` when that frame did not
    /// use this grid.
    note: Option<usize>,
    wrap: WrapDetector,
}

impl NoteGrid {
    /// A grid that has not been used.
    const fn new() -> Self {
        Self {
            note: None,
            wrap: WrapDetector::new(),
        }
    }

    /// Whether frame `i` of a call is a grid point of `note`, an index into
    /// [`NOTE_LENGTHS`]. While the transport is stopped, none is. After a
    /// stop, a jump, or a change of `note` or of the source, the first frame
    /// is one only at exactly the start of a cycle, as on the Clock.
    fn is_point(&mut self, transport: &TransportInfo, i: usize, note: usize) -> bool {
        if !transport.playing() {
            self.leave();
            return false;
        }
        if self.note != Some(note) || (i == 0 && transport.jumped()) {
            self.wrap.reset();
            self.note = Some(note);
        }
        let beats = rate_beats(note, transport.quarters_per_bar());
        self.wrap.wrapped(transport.phase_at(i, beats))
    }

    /// Another source sets the grid on this frame.
    fn leave(&mut self) {
        self.note = None;
    }
}

/// State for `core.clock.quantise`.
#[derive(Clone)]
struct Quantise {
    source: Source,
    steps: u32,
    /// The note length, an index into [`NOTE_LENGTHS`].
    note: usize,
    /// The grid of Notes.
    notes: NoteGrid,
    /// The grid of a phase or a clock, shared with Euclidean Rhythm.
    follower: StepFollower,
    /// The input rose since the last grid point.
    waiting: bool,
    /// The output gate, held between grid points.
    gate: bool,
    input: EdgeDetector,
    clock: EdgeDetector,
    reset: EdgeDetector,
    fired: BlockFlag,
}

impl Quantise {
    const SOURCE: usize = param_index!(QUANTISE, "source");
    const STEPS: usize = param_index!(QUANTISE, "steps");
    const NOTE: usize = param_index!(QUANTISE, "note");
    const PHASE_IN: usize = input_index!(QUANTISE, "phase");

    /// A module with every parameter at its default, holding nothing.
    fn new() -> Self {
        Self {
            source: Source::Notes,
            steps: 1,
            note: ONE_BAR,
            notes: NoteGrid::new(),
            follower: StepFollower::new(),
            waiting: false,
            gate: false,
            input: EdgeDetector::new(),
            clock: EdgeDetector::new(),
            reset: EdgeDetector::new(),
            fired: BlockFlag::default(),
        }
    }
}

impl Module for Quantise {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let transport = ctx.transport();
        let source = io.param(Self::SOURCE);
        let steps_mod = io.param(Self::STEPS);
        let note_mod = io.param(Self::NOTE);
        // A cable in `phase` sets the grid in every mode (ADR-0066).
        let cabled = !io.uses_default(Self::PHASE_IN);
        let ([input, phase, clock, reset], [trigger_out, gate_out]) = io.split::<4, 2>();
        for i in 0..phase.len() {
            let source = if cabled {
                Source::Phase
            } else {
                source.map_or(i, self.source, Source::from_value)
            };
            let note = note_mod.map_or(i, self.note, rate_index);
            let steps = steps_mod.map_or(i, self.steps, steps);
            // Every detector sees every frame, so a change of source is no
            // event.
            let clock_rose = self.clock.rising(clock[i]);
            let reset_rose = self.reset.rising(reset[i]);
            let input_rose = self.input.rising(input[i]);
            let step_source = match source {
                Source::Phase => StepSource::Phase { follows_bar: !cabled },
                // In Notes the follower takes no step, and still sees the
                // phase.
                Source::Notes | Source::Clock => StepSource::Clock {
                    clock: clock_rose && source == Source::Clock,
                    reset: false,
                },
            };
            // A stopped transport and a silent entry are no grid point.
            let stepped = matches!(
                self.follower.frame(phase[i], steps, step_source, transport, i),
                StepFrame::Running {
                    enter: Some(_),
                    silent: false,
                    ..
                }
            );
            let grid = if source == Source::Notes {
                self.notes.is_point(transport, i, note)
            } else {
                self.notes.leave();
                stepped
            };

            // On one frame: the reset, then the input's edge, then the grid.
            if reset_rose {
                self.waiting = false;
                self.gate = false;
            }
            if input_rose {
                self.waiting = true;
            }
            let mut fired = false;
            if grid {
                // The input sampled at the grid point; a rise since the last
                // one counts, so a short trigger is never lost. Each rise
                // that waited fires, even while the gate stays high, so two
                // launches in two grid steps give two triggers.
                let gate = self.input.is_high() || self.waiting;
                fired = self.waiting || (gate && !self.gate);
                self.gate = gate;
                self.waiting = false;
            }
            self.fired.record(fired);
            trigger_out[i] = trigger(fired);
            gate_out[i] = trigger(self.gate);
        }
    }

    fn displays(&self, values: &mut [f32]) {
        values[0] = if self.waiting { 1.0 } else { 0.0 };
        values[1] = self.fired.take();
    }

    fn set_param(&mut self, index: usize, value: f32) {
        match index {
            Self::SOURCE => self.source = Source::from_value(value),
            Self::STEPS => self.steps = steps(value),
            Self::NOTE => self.note = rate_index(value),
            _ => {}
        }
    }

    /// Holds nothing, and waits for the first grid point.
    fn reset(&mut self) {
        self.follower.reset();
        self.notes.leave();
        self.waiting = false;
        self.gate = false;
        self.input.reset();
        self.clock.reset();
        self.reset.reset();
    }
}

#[cfg(test)]
mod tests;
