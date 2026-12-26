//! State Machine (MT-LOGIC-07): moves between numbered states on events,
//! with one gate out per state (docs/design/logic-and-gate-tools.md, State
//! Machine).

use kudelma_core::signal::{EdgeDetector, trigger};
use kudelma_core::{
    BlockFlag, Channels, DisplayFormat, DisplayKind, DisplayRange, DisplaySpec, Module, ModuleDescriptor, ModuleRole,
    Panel, ParamOptions, ParamSpec, PortDefault, PortIo, PortSpec, ProcessContext, SignalType, Widget, output_index,
    param_index,
};
use kudelma_dsp::phase::fraction;

/// The most states a machine has.
pub(crate) const STATES: usize = 8;

/// How many event inputs it has.
pub(crate) const EVENTS: usize = 4;

/// The names of a move's targets: Stay, then each state.
const TARGETS: &[&str] = &[
    "Stay",
    "State 1",
    "State 2",
    "State 3",
    "State 4",
    "State 5",
    "State 6",
    "State 7",
    "State 8",
];

/// A gate input of State Machine.
const fn gate_input(name: &'static str, label: &'static str, description: &'static str) -> PortSpec {
    PortSpec {
        name,
        label,
        signal: SignalType::Gate,
        description,
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::Downmix,
    }
}

/// A gate output of State Machine.
const fn gate_output(name: &'static str, label: &'static str, description: &'static str) -> PortSpec {
    PortSpec {
        name,
        label,
        signal: SignalType::Gate,
        description,
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }
}

/// The move one event makes from one state: Stay, or a state.
const fn transition(name: &'static str, label: &'static str, default: f32) -> ParamSpec {
    ParamSpec {
        name,
        label,
        description: "Where the machine goes when this event rises in this state. Stay: it does not move. A state above States counts as State 1.",
        min: 0.0,
        max: STATES as f32,
        default,
        unit: "",
        options: ParamOptions::DEFAULT,
    }
    .integer()
    .choices(TARGETS)
}

/// `core.logic.state-machine`: numbered states, moved by four events.
pub static STATE_MACHINE: ModuleDescriptor = ModuleDescriptor {
    id: "core.logic.state-machine",
    version: 1,
    name: "State Machine",
    category: "Logic",
    family: kudelma_core::Family::LogicAndMath,
    description: "Moves between numbered states when an event rises, by a table of moves, with one gate out per state. At first, event 1 steps through the states in turn.",
    inputs: &[
        gate_input(
            "event1",
            "Event 1",
            "A rising edge makes this state's move for event 1.",
        ),
        gate_input(
            "event2",
            "Event 2",
            "A rising edge makes this state's move for event 2.",
        ),
        gate_input(
            "event3",
            "Event 3",
            "A rising edge makes this state's move for event 3.",
        ),
        gate_input(
            "event4",
            "Event 4",
            "A rising edge makes this state's move for event 4.",
        ),
        gate_input(
            "reset",
            "Reset",
            "A rising edge goes back to State 1. Changed does not fire. With no cable, the transport's return to bar 1 resets it.",
        )
        .with_default(PortDefault::TransportReset),
    ],
    outputs: &[
        gate_output("state1", "State 1", "High while the machine is in state 1."),
        gate_output("state2", "State 2", "High while the machine is in state 2."),
        gate_output(
            "state3",
            "State 3",
            "High while the machine is in state 3. Not in use while States is below 3.",
        ),
        gate_output(
            "state4",
            "State 4",
            "High while the machine is in state 4. Not in use while States is below 4.",
        ),
        gate_output(
            "state5",
            "State 5",
            "High while the machine is in state 5. Not in use while States is below 5.",
        ),
        gate_output(
            "state6",
            "State 6",
            "High while the machine is in state 6. Not in use while States is below 6.",
        ),
        gate_output(
            "state7",
            "State 7",
            "High while the machine is in state 7. Not in use while States is below 7.",
        ),
        gate_output(
            "state8",
            "State 8",
            "High while the machine is in state 8. Not in use while States is below 8.",
        ),
        PortSpec {
            name: "state",
            label: "State",
            signal: SignalType::Phase,
            description: "The state as a phase: state 1 is 0 and each state adds 1 / States, so Step Select with as many steps reads the same state.",
            default: PortDefault::Value(0.0),
            range: kudelma_core::PortRange::Signal,
            channels: Channels::PerChannel,
        },
        gate_output("changed", "Changed", "Fires when the machine moves to another state."),
    ],
    params: &[
        ParamSpec {
            name: "states",
            label: "States",
            description: "How many states the machine uses.",
            min: 2.0,
            max: STATES as f32,
            default: 4.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer(),
        transition("state1_event1", "State 1, event 1", 2.0),
        transition("state1_event2", "State 1, event 2", 0.0),
        transition("state1_event3", "State 1, event 3", 0.0),
        transition("state1_event4", "State 1, event 4", 0.0),
        transition("state2_event1", "State 2, event 1", 3.0),
        transition("state2_event2", "State 2, event 2", 0.0),
        transition("state2_event3", "State 2, event 3", 0.0),
        transition("state2_event4", "State 2, event 4", 0.0),
        transition("state3_event1", "State 3, event 1", 4.0),
        transition("state3_event2", "State 3, event 2", 0.0),
        transition("state3_event3", "State 3, event 3", 0.0),
        transition("state3_event4", "State 3, event 4", 0.0),
        transition("state4_event1", "State 4, event 1", 5.0),
        transition("state4_event2", "State 4, event 2", 0.0),
        transition("state4_event3", "State 4, event 3", 0.0),
        transition("state4_event4", "State 4, event 4", 0.0),
        transition("state5_event1", "State 5, event 1", 6.0),
        transition("state5_event2", "State 5, event 2", 0.0),
        transition("state5_event3", "State 5, event 3", 0.0),
        transition("state5_event4", "State 5, event 4", 0.0),
        transition("state6_event1", "State 6, event 1", 7.0),
        transition("state6_event2", "State 6, event 2", 0.0),
        transition("state6_event3", "State 6, event 3", 0.0),
        transition("state6_event4", "State 6, event 4", 0.0),
        transition("state7_event1", "State 7, event 1", 8.0),
        transition("state7_event2", "State 7, event 2", 0.0),
        transition("state7_event3", "State 7, event 3", 0.0),
        transition("state7_event4", "State 7, event 4", 0.0),
        transition("state8_event1", "State 8, event 1", 1.0),
        transition("state8_event2", "State 8, event 2", 0.0),
        transition("state8_event3", "State 8, event 3", 0.0),
        transition("state8_event4", "State 8, event 4", 0.0),
    ],
    role: ModuleRole::Dsp(|_| Box::new(StateMachine::new())),
    // The lamps beside the gates show the state, so it has no readout.
    panel: Panel::new(
        6,
        3,
        &[
            Widget::face(0, 0, 0, 0, &STATE_MACHINE_FACE),
            Widget::number(0, 0, "states").wide(6),
            Widget::light(0, 0, "changed").beside("changed"),
        ],
    )
    .beside_ports(),
    displays: &[
        DisplaySpec {
            name: "state",
            label: "State",
            description: "The state the machine is in, counted from 1.",
            kind: DisplayKind::Level,
            range: DisplayRange {
                min: 0.0,
                max: STATES as f32,
                unit: "",
                format: DisplayFormat::Number { decimals: 0 },
            },
            text: None,
        },
        DisplaySpec {
            name: "changed",
            label: "Changed",
            description: "Flashes when the machine moves to another state.",
            kind: DisplayKind::Trigger,
            range: DisplayRange::UNIT,
            text: None,
        },
    ],
    data: &[],
    roles: &[],
};

/// State Machine's face: a lamp beside each gate, lit for the state it is
/// in (module-faces.md, The lamp column). Its place comes from the gates,
/// not from the panel grid, so it declares no size there.
static STATE_MACHINE_FACE: kudelma_core::FaceSpec = kudelma_core::FaceSpec {
    kind: kudelma_core::FaceKind::Lamps,
    handles: &[],
    reads: &["state"],
    mode: None,
    draws: kudelma_core::FaceDraw::Lamps(kudelma_core::LampsDraw {
        outputs: true,
        first: 0,
        cells: kudelma_core::LampCells::Count("states"),
        lit: kudelma_core::LampLit::Port("state"),
        fade: None,
        noun: "states",
        words: kudelma_core::LampWords::Numbered("State"),
        off: None,
        names: true,
    }),
};

/// State for `core.logic.state-machine`.
#[derive(Clone)]
struct StateMachine {
    /// The current state, from 1.
    state: usize,
    states: f32,
    /// The base value of each move, by state and then event.
    moves: [[f32; EVENTS]; STATES],
    events: [EdgeDetector; EVENTS],
    reset_in: EdgeDetector,
    /// Whether the machine moved since the light last read it.
    moved: BlockFlag,
}

impl StateMachine {
    const STATES: usize = param_index!(STATE_MACHINE, "states");
    const FIRST_MOVE: usize = param_index!(STATE_MACHINE, "state1_event1");
    const STATE_OUT: usize = output_index!(STATE_MACHINE, "state");
    const CHANGED: usize = output_index!(STATE_MACHINE, "changed");

    /// In State 1, with the default moves.
    fn new() -> Self {
        let params = STATE_MACHINE.params;
        Self {
            state: 1,
            states: params[Self::STATES].default,
            moves: std::array::from_fn(|s| std::array::from_fn(|e| params[Self::move_index(s, e)].default)),
            events: std::array::from_fn(|_| EdgeDetector::new()),
            reset_in: EdgeDetector::new(),
            moved: BlockFlag::default(),
        }
    }

    /// The parameter index of the move for state `s` and event `e`, both
    /// counted from 0.
    const fn move_index(s: usize, e: usize) -> usize {
        Self::FIRST_MOVE + s * EVENTS + e
    }

    /// The number of states, 2 to [`STATES`].
    fn states(value: f32) -> usize {
        // A cast from a float holds at the ends, and NaN gives 0.
        (value.round() as usize).clamp(2, STATES)
    }

    /// The state a move's value goes to from `state`, with `states` in use:
    /// `None` for Stay, State 1 for a state above `states`.
    fn target(value: f32, states: usize) -> Option<usize> {
        match (value.round().max(0.0) as usize).min(STATES) {
            0 => None,
            target if target > states => Some(1),
            target => Some(target),
        }
    }
}

impl Module for StateMachine {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let states_param = io.param(Self::STATES);
        let moves: [[_; EVENTS]; STATES] =
            std::array::from_fn(|s| std::array::from_fn(|e| io.param(Self::move_index(s, e))));
        let ([event1, event2, event3, event4, reset], mut outs) = io.split::<5, { STATES + 2 }>();
        let events = [event1, event2, event3, event4];
        for i in 0..reset.len() {
            let states = Self::states(states_param.at_or(i, self.states));
            // A machine past the last state in use, after States was
            // lowered, is in State 1.
            if self.state > states {
                self.state = 1;
            }
            if self.reset_in.rising(reset[i]) {
                self.state = 1;
            }
            // Every event's edge is read on every frame, so an edge on a
            // frame where another event moved is used up, not saved.
            let mut changed = false;
            let mut target = None;
            for (e, (detector, input)) in self.events.iter_mut().zip(&events).enumerate() {
                if detector.rising(input[i]) && target.is_none() {
                    let s = self.state - 1;
                    target = Self::target(moves[s][e].at_or(i, self.moves[s][e]), states);
                }
            }
            if let Some(next) = target {
                changed = next != self.state;
                self.state = next;
            }
            self.moved.record(changed);
            for (s, out) in outs.iter_mut().take(STATES).enumerate() {
                out[i] = trigger(s + 1 == self.state);
            }
            outs[Self::STATE_OUT][i] = fraction((self.state - 1) as u64, states as u64);
            outs[Self::CHANGED][i] = trigger(changed);
        }
    }

    fn displays(&self, values: &mut [f32]) {
        values[0] = self.state as f32;
        values[1] = self.moved.take();
    }

    fn set_param(&mut self, index: usize, value: f32) {
        if index == Self::STATES {
            self.states = value;
        } else if let Some(offset) = index.checked_sub(Self::FIRST_MOVE)
            && offset < STATES * EVENTS
        {
            self.moves[offset / EVENTS][offset % EVENTS] = value;
        }
    }

    /// Back to State 1, with the inputs' edges forgotten (live patching
    /// spec, rule 7).
    fn reset(&mut self) {
        self.state = 1;
        self.events.iter_mut().for_each(EdgeDetector::reset);
        self.reset_in.reset();
        self.moved.clear();
    }
}

#[cfg(test)]
mod tests;
