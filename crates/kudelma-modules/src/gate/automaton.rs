//! Growing Pattern (MT-SEQ-09): a row of steps that grows the next row from its
//! neighbours each time round, played as gates (`docs/design/generators.md`,
//! Growing Pattern). Background: `docs/learn/cellular-automata.md`.

mod rows;

use super::hit_length::HitLength;
use super::step_follower::{StepFollower, StepFrame, StepSource};
use super::{gate_input, gate_output};
use crate::rand::{Streams, seed_from, seed_param};
use kudelma_core::signal::{EdgeDetector, trigger};
use kudelma_core::{
    Channels, DisplayKind, DisplayRange, DisplaySpec, Module, ModuleDescriptor, ModuleRole, Panel, ParamOptions,
    ParamSpec, PortDefault, PortIo, PortSpec, ProcessContext, SignalType, Widget, input_index, param_index,
};
use kudelma_dsp::automaton::{grow, mask};

/// The most steps a row has.
const MAX_STEPS: u32 = 32;

/// How many steps the readout shows.
const SHOWN: u32 = 16;

/// The newest row's first steps as a readout, in groups of four, step 1
/// first: 1 for a live cell and 0 for a dead one.
fn row_text(read: &kudelma_core::PanelRead<'_>) -> String {
    let bits = read.displays.first().copied().unwrap_or(0.0).max(0.0) as u32;
    let steps = read
        .params
        .get(Automaton::STEPS)
        .map_or(SHOWN, |&steps| count(steps).clamp(1, SHOWN));
    let mut text = String::new();
    for step in 0..steps {
        if step > 0 && step % 4 == 0 {
            text.push(' ');
        }
        text.push(if bits >> step & 1 == 1 { '1' } else { '0' });
    }
    text
}

/// `core.seq.growing-pattern` (MT-SEQ-09): grows a row of steps from the row
/// before it by a rule over each step and its two neighbours, one row each
/// time round, and plays the newest row as gates.
pub static AUTOMATON: ModuleDescriptor = ModuleDescriptor {
    id: "core.seq.growing-pattern",
    version: 1,
    name: "Growing Pattern",
    category: "Sequencer",
    family: kudelma_core::Family::TimeAndRhythm,
    description: "A cellular automaton: plays a row of steps as gates, and each time round grows the next row by a rule over each step and its neighbours. Some rules give order, some look random, and some build moving shapes.",
    inputs: &[
        PortSpec {
            name: "phase",
            label: "Phase",
            signal: SignalType::Phase,
            description: "One cycle plays the whole row, and each wrap grows the next one. A cable here drives it in either mode. With no cable, Phase mode follows the bar and waits while the transport is stopped.",
            default: PortDefault::BarPhase,
            range: kudelma_core::PortRange::Signal,
            channels: Channels::Downmix,
        },
        gate_input(
            "clock",
            "Clock",
            "Each rising edge moves one step, in Clock mode while the phase input has no cable. The clock that goes from the last step to the first grows the next row.",
        ),
        gate_input(
            "reset",
            "Reset",
            "A rising edge goes back to the start row. In Clock mode the next clock then plays step 1. With no cable, the transport's return to bar 1 resets it.",
        )
        .with_default(PortDefault::TransportReset),
    ],
    outputs: &[
        gate_output("trigger", "Trigger", "Fires once on entering each live step."),
        gate_output(
            "gate",
            "Gate",
            "Rises on each live step and falls after the length, or when the step ends.",
        ),
        gate_output("grown", "Grown", "Fires once each time a new row grows."),
    ],
    params: &[
        ParamSpec {
            name: "source",
            label: "Source",
            description: "Phase: the step comes from the phase. Clock: each clock moves one step, while the phase input has no cable.",
            min: 0.0,
            max: 1.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["Phase", "Clock"])
        .unplugged("phase", &["", "steps on each clock"], &["clock"]),
        ParamSpec {
            name: "steps",
            label: "Steps",
            description: "How many steps the playhead passes, at once. The row itself takes the new length when it next grows. In Clock mode, a playhead already past a lower value wraps at the next clock.",
            min: 1.0,
            max: MAX_STEPS as f32,
            default: 16.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer(),
        ParamSpec {
            name: "rule",
            label: "Rule",
            description: "Which of the 256 rules grows the next row: each bit says whether a step lives for one pattern of the step and its two neighbours. Read when the next row grows.",
            min: 0.0,
            max: 255.0,
            default: 30.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer(),
        ParamSpec {
            name: "start",
            label: "Start",
            description: "The row it starts from, and goes back to on a reset or when a row dies out. One cell: step 1 alone is live. Random: each step is live with even odds, from the seed.",
            min: 0.0,
            max: 1.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["One cell", "Random"]),
        ParamSpec {
            name: "length",
            label: "Length",
            description: "How much of each live step the gate is high, read as the step starts. At 100% live steps next to each other join into one gate; lower it, or use Trigger, to start each one again.",
            min: 0.01,
            max: 1.0,
            default: 1.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .percent(),
        seed_param("Picks the random start row. The same seed gives the same rows."),
    ],
    role: ModuleRole::Dsp(|_| Box::new(Automaton::new())),
    panel: Panel::new(16, 20, &[
            // In the face's title band: they say how the rows under them grow.
            Widget::cases(0, 0, "rule"),
            Widget::face(0, 0, 16, 14, &rows::FACE),
            Widget::two_way(0, 14, "source").wide(8),
            Widget::two_way(8, 14, "start").wide(8),
            Widget::number(0, 17, "rule").wide(4),
            Widget::number(6, 17, "steps").wide(4),
            Widget::knob(13, 17, "length"),
        ]),
    displays: &[
        DisplaySpec {
            name: "row",
            label: "Row",
            description: "The newest row, steps 1 to 16: 1 for a live step, step 1 first.",
            kind: DisplayKind::Level,
            range: DisplayRange {
                min: 0.0,
                max: 65535.0,
                unit: "",
                format: kudelma_core::DisplayFormat::Number { decimals: 0 },
            },
            text: Some(row_text),
        },
        DisplaySpec {
            name: "step",
            label: "Step",
            description: "The step it is on, counted from 1; 0 before the first.",
            kind: DisplayKind::Level,
            range: DisplayRange {
                min: 0.0,
                max: MAX_STEPS as f32,
                unit: "",
                format: kudelma_core::DisplayFormat::Number { decimals: 0 },
            },
            text: None,
        },
    ],
    data: &[],
    roles: &[],
};

/// Growing Pattern's streams: one lane, the random start row.
pub(crate) const AUTOMATON_STREAMS: Streams = Streams::of(&AUTOMATON, 1).first_named("seq.automaton");

/// A whole-number parameter's value as a count.
fn count(value: f32) -> u32 {
    // A cast from a float holds at the ends, and NaN gives 0.
    value.round().max(0.0) as u32
}

/// State for `core.seq.growing-pattern`.
#[derive(Clone)]
struct Automaton {
    source: bool,
    steps: u32,
    rule: u32,
    /// The start is Random.
    random: bool,
    /// The gate's share of a step, 0.01 to 1.
    length: f32,
    /// The knob's base seed. Only `set_param` writes it.
    seed: u32,
    /// The seed the random start row last came from: the modulated seed
    /// while an assignment is active, otherwise the base.
    active: u32,
    /// The stereo channel and voice the random row last came from. `None`
    /// after a state copy, until the copy runs and learns its own.
    channel: Option<usize>,
    /// The random start row, all 32 steps, drawn from the seed.
    random_row: u64,
    /// The row playing now. Bit i is step i + 1.
    row: u64,
    /// The steps the row playing now was grown with.
    width: u32,
    /// The steps, from the phase or the clock (shared with Euclidean Rhythm).
    follower: StepFollower,
    /// How long the step playing now holds its gate.
    hit: HitLength,
    /// The gate's level.
    gate: bool,
    /// The last rows, for the face only.
    grown: rows::Grown,
    clock: EdgeDetector,
    reset: EdgeDetector,
}

impl Automaton {
    const SOURCE: usize = param_index!(AUTOMATON, "source");
    const STEPS: usize = param_index!(AUTOMATON, "steps");
    const RULE: usize = param_index!(AUTOMATON, "rule");
    const START: usize = param_index!(AUTOMATON, "start");
    const LENGTH: usize = param_index!(AUTOMATON, "length");
    const SEED: usize = param_index!(AUTOMATON, "seed");
    const PHASE_IN: usize = input_index!(AUTOMATON, "phase");

    /// At the default settings, on the start row, before its first step.
    fn new() -> Self {
        let mut automaton = Self {
            source: false,
            steps: 16,
            rule: 30,
            random: false,
            length: 1.0,
            seed: 1,
            active: 1,
            channel: Some(0),
            random_row: 0,
            row: 1,
            width: 16,
            follower: StepFollower::new(),
            hit: HitLength::new(),
            gate: false,
            grown: rows::Grown::default(),
            clock: EdgeDetector::new(),
            reset: EdgeDetector::new(),
        };
        automaton.draw_random_row();
        automaton.start(automaton.random);
        automaton
    }

    /// Draws the random start row from the active seed, for the module's
    /// own channel and voice: each of the 32 steps live with even odds.
    fn draw_random_row(&mut self) {
        let channel = *self.channel.get_or_insert(0);
        let mut rng = AUTOMATON_STREAMS.rng(self.active, channel, 0);
        self.random_row = (0..MAX_STEPS).fold(0, |row, step| row | u64::from(rng.draw() >= 0.5) << step);
    }

    /// Goes back to the start row, as wide as the row playing now.
    fn start(&mut self, random: bool) {
        self.row = self.start_row(random, self.width);
        self.grown.start(self.row);
    }

    /// The start row, `width` steps wide.
    fn start_row(&self, random: bool, width: u32) -> u64 {
        (if random { self.random_row } else { 1 }) & mask(width)
    }

    /// Grows the next row over `steps` steps by `rule`. New steps at the end
    /// start dead and a shorter row is cut from the end, before the rule
    /// runs. A row with no live step is replaced by the start row.
    fn grow_row(&mut self, steps: u32, rule: u32, random: bool) {
        let next = grow(self.row & mask(steps), steps, rule.min(255) as u8);
        self.width = steps;
        self.row = if next == 0 { self.start_row(random, steps) } else { next };
        self.grown.push(self.row);
    }

    /// Whether `step`, from 0, of the row playing now is live.
    fn is_live(&self, step: u32) -> bool {
        step < self.width && self.row >> step & 1 == 1
    }
}

impl Module for Automaton {
    /// Takes the running state of another instance, its row included. Its
    /// random start row is drawn again for its own channel when it first
    /// runs and learns that channel (stereo spec, rule 27).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        let Some(other) = other.as_any().downcast_ref::<Self>() else {
            return false;
        };
        *self = other.clone();
        self.channel = None;
        true
    }

    fn process(&mut self, ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let transport = ctx.transport();
        let source = io.param(Self::SOURCE);
        let steps = io.param(Self::STEPS);
        let rule = io.param(Self::RULE);
        let start = io.param(Self::START);
        let length = io.param(Self::LENGTH);
        let seed = io.param(Self::SEED);
        let channel = (ctx.voice() - 1) * 2 + ctx.channel();
        if self.channel != Some(channel) {
            // A copy keeps its row and only draws its random start row for
            // its own channel. A fresh module on another channel also starts
            // from that row.
            let copied = self.channel.is_none();
            self.channel = Some(channel);
            self.draw_random_row();
            if !copied {
                self.start(start.map_or(0, self.random, |v| v >= 0.5));
            }
        }
        // A cable in `phase` drives the module in either mode (ADR-0066).
        let cabled = !io.uses_default(Self::PHASE_IN);
        let ([phase, clock, reset], [trigger_out, gate_out, grown_out]) = io.split::<3, 3>();
        for i in 0..phase.len() {
            let clocked = !cabled && source.map_or(i, self.source, |v| v >= 0.5);
            let random = start.map_or(i, self.random, |v| v >= 0.5);
            let next_seed = seed.map_or(i, self.seed, seed_from);
            if next_seed != self.active {
                // A new seed gives a new random start row at once, and keeps
                // the step.
                self.active = next_seed;
                self.draw_random_row();
                if random {
                    self.start(true);
                }
            }
            // The detectors see every frame, so a change of source is no event.
            let clock_rose = self.clock.rising(clock[i]);
            let reset_rose = self.reset.rising(reset[i]);
            self.hit.clock(clock_rose);
            if reset_rose {
                // Back to the start row in every mode. The step follower
                // takes the reset to the wait in Clock mode.
                self.draw_random_row();
                self.start(random);
            }
            let steps = steps.map_or(i, self.steps, count).clamp(1, MAX_STEPS);
            let step_source = if clocked {
                StepSource::Clock {
                    clock: clock_rose,
                    reset: reset_rose,
                }
            } else {
                StepSource::Phase { follows_bar: !cabled }
            };
            let StepFrame::Running {
                enter,
                silent,
                cleared,
                wrapped,
            } = self.follower.frame(phase[i], steps, step_source, transport, i)
            else {
                self.gate = false;
                trigger_out[i] = 0.0;
                gate_out[i] = 0.0;
                grown_out[i] = 0.0;
                continue;
            };
            if cleared {
                self.gate = false;
            }
            // The row grows first, so the step entered on this frame is read
            // from the new row. A reset on the frame of a wrap keeps the start
            // row, so it plays the whole way round.
            let grown = wrapped && !reset_rose;
            if grown {
                let rule = rule.map_or(i, self.rule, count);
                self.grow_row(steps, rule, random);
            }
            let mut fired = false;
            if let Some(step) = enter {
                // The row is read only here, and the gate holds the result,
                // so a change waits for the next step.
                self.gate = self.is_live(step) && !silent;
                fired = self.gate;
                if self.gate {
                    let length = length.map_or(i, self.length, |v| v).clamp(0.01, 1.0);
                    self.hit.start(clocked, phase[i], steps, length);
                }
            } else if self.gate && self.hit.falls(phase[i]) {
                self.gate = false;
            }
            trigger_out[i] = trigger(fired);
            gate_out[i] = trigger(self.gate);
            grown_out[i] = trigger(grown);
        }
        if let Some(last) = phase.len().checked_sub(1) {
            self.grown
                .set_steps(steps.map_or(last, self.steps, count).clamp(1, MAX_STEPS));
        }
    }

    /// The newest row's steps 1 to 16, as a number whose bit k is step
    /// k + 1, and the step it is on, counted from 1, or 0 before the first.
    fn displays(&self, values: &mut [f32]) {
        values[0] = (self.row & 0xffff) as f32;
        values[1] = self.follower.step().map_or(0.0, |step| (step + 1) as f32);
    }

    fn readout_version(&self) -> u32 {
        self.grown.version()
    }

    /// The last rows and how many steps play, for the face (module-faces.md,
    /// The rows form).
    fn readout(&self, words: &mut [u32]) {
        self.grown.write(words);
    }

    fn set_param(&mut self, index: usize, value: f32) {
        match index {
            Self::SOURCE => self.source = value >= 0.5,
            Self::STEPS => self.steps = count(value),
            Self::RULE => self.rule = count(value),
            Self::START => self.random = value >= 0.5,
            Self::LENGTH => self.length = value,
            // The random row is drawn again on the next frame, where
            // `process` reads the start in use, which an assignment may move.
            Self::SEED => self.seed = seed_from(value),
            _ => {}
        }
    }

    /// Back to the start row and before the first step, with the inputs'
    /// edges forgotten (live patching spec, rule 7).
    fn reset(&mut self) {
        self.follower.reset();
        self.hit.reset();
        self.gate = false;
        self.clock.reset();
        self.reset.reset();
        self.draw_random_row();
        self.start(self.random);
    }
}

#[cfg(test)]
mod tests;
