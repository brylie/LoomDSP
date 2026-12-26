//! Multi-lane sequencer (MT-SEQ-01): four lanes of stored steps, each with
//! its own length and rate, so lanes run in polymeter
//! (`docs/design/p2-modules.md`, Multi-lane sequencer).
//!
//! The source is read once a frame by the shared [`StepReader`], and each
//! lane turns it into the step it enters with its own [`LaneEntry`] at its
//! own [`Rate`]. A lane that enters a step reads the cell, draws its chance,
//! and sets its value; its gate and accent follow the place within the step.
//! A fifth entry at ×1 counts the shared steps for the line-up readout.

use crate::pitch::{own_bits, own_scale_slot, scale_param};
use crate::rand::{Streams, seed_from, seed_param};
use crate::steps::{Enter, Frame, Input, LaneEntry, Position, Rate, Source, StepReader};
use kudelma_core::scale::{Scale, Tuning};
use kudelma_core::{
    Channels, DataDefault, DataKind, DataSlotSpec, DisplayFormat, DisplayKind, DisplayRange, DisplaySpec, GridLane,
    GridSpec, LabelSpec, LaneKind, Module, ModuleDescriptor, ModuleRole, OutputBands, Panel, ParamOptions, ParamSpec,
    PatternSpec, PortDefault, PortIo, PortRange, PortSpec, PortSymbol, ProcessContext, SignalType, Step, Widget,
    data_index, display_index, input_index, output_index, param_index,
};
use kudelma_dsp::random::Rng;

/// The lanes the module has.
const LANE_COUNT: usize = 4;
/// The most steps a lane holds.
const MAX_STEPS: usize = 64;
/// The steps the grid draws across before it scrolls.
const ACROSS: u8 = 16;
/// The line-up readout's largest length, in bars or clocks: past it the
/// readout says "More than 999 bars" and `cycle_length` reads 0.
const MOST_CYCLE: f64 = 999.0;

/// A `Downmix` input of the sequencer, as Chord's.
const fn input(
    name: &'static str,
    label: &'static str,
    description: &'static str,
    signal: SignalType,
    default: PortDefault,
    range: PortRange,
) -> PortSpec {
    PortSpec {
        name,
        label,
        description,
        signal,
        default,
        range,
        channels: Channels::Downmix,
    }
}

/// An output of the sequencer.
const fn output(name: &'static str, label: &'static str, description: &'static str, signal: SignalType) -> PortSpec {
    PortSpec {
        name,
        label,
        description,
        signal,
        default: PortDefault::Value(0.0),
        range: PortRange::Signal,
        channels: Channels::PerChannel,
    }
}

/// A whole-number parameter of the sequencer.
const fn whole(
    name: &'static str,
    label: &'static str,
    description: &'static str,
    min: f32,
    max: f32,
    default: f32,
) -> ParamSpec {
    ParamSpec {
        name,
        label,
        description,
        min,
        max,
        default,
        unit: "",
        options: ParamOptions::DEFAULT,
    }
    .integer()
}

/// Lane `n`'s length, in steps.
const fn steps(name: &'static str, label: &'static str) -> ParamSpec {
    whole(
        name,
        label,
        "How many steps the row plays before it starts again.",
        1.0,
        MAX_STEPS as f32,
        16.0,
    )
}

/// Lane `n`'s rate.
const fn rate(name: &'static str, label: &'static str) -> ParamSpec {
    whole(
        name,
        label,
        "How many steps the row moves for each step of the shared count, in Phase and Clock modes, and whenever a phase cable is plugged in.",
        0.0,
        6.0,
        3.0,
    )
    .choices(&["×¼", "×⅓", "×½", "×1", "×2", "×3", "×4"])
    // No `shown_when`: a phase cable overrides Select mode and uses the
    // rate, so hiding the list on the stored mode would hide a control that
    // still changes the sound (p2-modules.md, Rate).
}

/// Lane `n`'s type, Gate by default or `default`.
const fn kind(name: &'static str, label: &'static str, default: f32) -> ParamSpec {
    whole(
        name,
        label,
        "What the row's value output gives: the cell's value, the scale note it picks, or the value as is.",
        0.0,
        2.0,
        default,
    )
    .choices(&["Gate", "Pitch", "Value"])
}

/// A playing-step display of lane `n`.
const fn step_display(name: &'static str, label: &'static str) -> DisplaySpec {
    DisplaySpec {
        name,
        label,
        description: "The step the row plays, counted from 1; 0 before its first.",
        kind: DisplayKind::Level,
        range: DisplayRange {
            min: 0.0,
            max: MAX_STEPS as f32,
            unit: "",
            format: DisplayFormat::Number { decimals: 0 },
        },
        text: None,
    }
}

/// Every step of a lane, for a lane whose gates start on.
const ALL_STEPS: [usize; MAX_STEPS] = {
    let mut steps = [0; MAX_STEPS];
    let mut i = 0;
    while i < MAX_STEPS {
        steps[i] = i;
        i += 1;
    }
    steps
};

/// `core.seq.lanes` (MT-SEQ-01): four lanes of stored steps, each with its
/// own length and rate, for gates, pitches, or values.
pub static LANES: ModuleDescriptor = ModuleDescriptor {
    id: "core.seq.lanes",
    version: 1,
    name: "Multi-Lane Sequencer",
    category: "Sequencer",
    family: kudelma_core::Family::TimeAndRhythm,
    description: "Four rows of steps, each with its own length and rate, that drift against each other and line up again.",
    inputs: &[
        input(
            "phase",
            "Phase",
            "One cycle plays Division steps, and with no cable Phase mode follows the bar.",
            SignalType::Phase,
            PortDefault::BarPhase,
            PortRange::Signal,
        ),
        input(
            "clock",
            "Clock",
            "Each rising edge moves the shared count one step, in Clock mode while the phase input has no cable.",
            SignalType::Gate,
            PortDefault::Value(0.0),
            PortRange::Signal,
        ),
        input(
            "reset",
            "Reset",
            "A rising edge goes back to the first step of every row and starts the chances again; in Clock mode the rows then wait for the next clock. With no cable, the transport's return to bar 1 resets it.",
            SignalType::Gate,
            PortDefault::TransportReset,
            PortRange::Signal,
        ),
        input(
            "select",
            "Select",
            "0 to 1 picks a step from the first to the last of each row, in Select mode while the phase input has no cable.",
            SignalType::Modulation,
            PortDefault::Value(0.0),
            PortRange::Span(0.0, 1.0),
        ),
    ],
    // Grouped by row, in reading order: the labels' numbers carry the
    // grouping (p2-modules.md, Multi-lane sequencer, Panel).
    outputs: &[
        output("gate1", "Row 1 gate", "High for Gate length of each step row 1 plays.", SignalType::Gate),
        output(
            "value1",
            "Row 1 value",
            "Row 1's value, or the note it picks on a Pitch row, held over rests.",
            SignalType::Modulation,
        ),
        output("accent1", "Row 1 accent", "High as gate 1 is, on accented steps only.", SignalType::Gate),
        output("gate2", "Row 2 gate", "High for Gate length of each step row 2 plays.", SignalType::Gate),
        output(
            "value2",
            "Row 2 value",
            "Row 2's value, or the note it picks on a Pitch row, held over rests.",
            SignalType::Modulation,
        ),
        output("accent2", "Row 2 accent", "High as gate 2 is, on accented steps only.", SignalType::Gate),
        output("gate3", "Row 3 gate", "High for Gate length of each step row 3 plays.", SignalType::Gate),
        output(
            "value3",
            "Row 3 value",
            "Row 3's value, or the note it picks on a Pitch row, held over rests.",
            SignalType::Modulation,
        ),
        output("accent3", "Row 3 accent", "High as gate 3 is, on accented steps only.", SignalType::Gate),
        output("gate4", "Row 4 gate", "High for Gate length of each step row 4 plays.", SignalType::Gate),
        output(
            "value4",
            "Row 4 value",
            "Row 4's value, or the note it picks on a Pitch row, held over rests.",
            SignalType::Modulation,
        ),
        output("accent4", "Row 4 accent", "High as gate 4 is, on accented steps only.", SignalType::Gate),
    ],
    params: &[
        whole(
            "read",
            "Source",
            "Where the step comes from: the phase, each clock, or the Select input, with a phase cable overriding all three.",
            0.0,
            2.0,
            0.0,
        )
        .choices(&["Phase", "Clock", "Select"])
        .unplugged(
            "phase",
            &["", "steps on each clock", "plays the step the select input picks"],
            &["clock", "select"],
        ),
        whole(
            "division",
            "Division",
            "Steps of the shared count per phase cycle, used in Phase mode or with a phase cable.",
            1.0,
            64.0,
            16.0,
        ),
        steps("steps1", "Steps 1"),
        steps("steps2", "Steps 2"),
        steps("steps3", "Steps 3"),
        steps("steps4", "Steps 4"),
        rate("rate1", "Rate 1"),
        rate("rate2", "Rate 2"),
        rate("rate3", "Rate 3"),
        rate("rate4", "Rate 4"),
        kind("type1", "Type 1", 0.0),
        kind("type2", "Type 2", 1.0),
        kind("type3", "Type 3", 2.0),
        kind("type4", "Type 4", 0.0),
        ParamSpec {
            name: "length",
            label: "Gate length",
            description: "How much of each step a gate lasts.",
            min: 0.05,
            max: 1.0,
            default: 0.5,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .percent(),
        scale_param("Patch: Pitch rows follow the patch's scale; Own: this module's own scale."),
        whole(
            "root",
            "Scale root",
            "The note the own scale starts on, where a Pitch row's lowest value sits.",
            0.0,
            63.0,
            0.0,
        )
        .shown_when("scale", &[1]),
        seed_param("Picks which steps play by chance. The same seed plays the same way each time."),
    ],
    role: ModuleRole::Dsp(|_| Box::new(Lanes::new())),
    // Beside the outputs, grouped by row: each row's ring, its lane of
    // the grid, its length and its rate, with the line-up readout under
    // the grid (p2-modules.md, Multi-lane sequencer, Panel).
    panel: Panel::new(43, 17, &[
            Widget::select(0, 0, "read"),
            Widget::number(7, 0, "division").wide(4),
            Widget::grid_show(27, 0, "pattern"),
            Widget::grid(0, 3, "pattern", &PATTERN_GRID),

            // Each row's length and rate stand level with its cells, under
            // one heading per column; each keeps its own name, "Steps 2".
            Widget::number(34, 4, "steps1").level_with_cells().wide(4).high(2),
            Widget::select(39, 4, "rate1").level_with_cells().wide(4).high(2),
            Widget::number(34, 6, "steps2").level_with_cells().wide(4).high(2),
            Widget::select(39, 6, "rate2").level_with_cells().wide(4).high(2),
            Widget::number(34, 8, "steps3").level_with_cells().wide(4).high(2),
            Widget::select(39, 8, "rate3").level_with_cells().wide(4).high(2),
            Widget::number(34, 10, "steps4").level_with_cells().wide(4).high(2),
            Widget::select(39, 10, "rate4").level_with_cells().wide(4).high(2),
            Widget::readout_text(0, 14, 14, "cycle", text::line_up_text).strip().captioned("Rows line up again after"),
            Widget::knob(39, 14, "length"),
        ])
    .labels(&[LabelSpec::new(34, 3, 4, "Steps"), LabelSpec::new(39, 3, 4, "Rate")])
    .banded(OutputBands {
        symbols: &[PortSymbol::Gate, PortSymbol::Value, PortSymbol::Accent],
        rows: &[5, 7, 9, 11],
        from: 43,
    })
    .spoken(text::place_text),
    displays: &[
        step_display("step1", "Step 1"),
        step_display("step2", "Step 2"),
        step_display("step3", "Step 3"),
        step_display("step4", "Step 4"),
        DisplaySpec {
            name: "cycle",
            label: "Line-up cycle",
            description: "Where the rows are in the cycle after which they all line up again, from 0 to 1.",
            kind: DisplayKind::Level,
            range: DisplayRange::UNIT,
            text: None,
        },
        DisplaySpec {
            name: "cycle_length",
            label: "Line-up cycle length",
            description: "How long until every row is back at its first step together: bars, or clocks in Clock mode; 0 when it is longer than 999 or in Select mode.",
            kind: DisplayKind::Level,
            range: DisplayRange {
                min: 0.0,
                max: MOST_CYCLE as f32,
                unit: "",
                format: DisplayFormat::Number { decimals: 2 },
            },
            text: None,
        },
    ],
    data: &[
        DataSlotSpec {
            name: "pattern",
            label: "Pattern",
            description: "Four rows of steps, each with a gate, a value, a chance, a repeat count, and an accent.",
            kind: DataKind::Pattern(PatternSpec {
                lanes: &[LaneKind::Both; LANE_COUNT],
                steps: MAX_STEPS,
                attributes: true,
            }),
            saved: true,
            // The Pitch and Value lanes play every step until a rest is made.
            default: DataDefault::Gates(&[&[], &ALL_STEPS, &ALL_STEPS, &[]]),
            shown_when: None,
        },
        own_scale_slot(
            "The module's own scale, used when Scale is Own, with one cell per step of the tuning and every note on to start.",
        ),
    ],
    roles: &[],
};

/// The step grid of the `pattern` slot: four lanes, each as long as its
/// length says, playing its own step.
static PATTERN_GRID: GridSpec = GridSpec::new(
    &[
        GridLane::new("Row 1").length("steps1").playing("step1").kind("type1"),
        GridLane::new("Row 2").length("steps2").playing("step2").kind("type2"),
        GridLane::new("Row 3").length("steps3").playing("step3").kind("type3"),
        GridLane::new("Row 4").length("steps4").playing("step4").kind("type4"),
    ],
    ACROSS,
);

/// The sequencer's random streams: one per lane.
pub(crate) const LANES_STREAMS: Streams = Streams::of(&LANES, LANE_COUNT as u32);

/// What a lane's value output gives, from its `type` choice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    /// The cell's value.
    Gate,
    /// The scale note the cell's value picks.
    Pitch,
    /// The cell's value, as is.
    Value,
}

impl Kind {
    /// The kind a stored choice picks. NaN gives Gate.
    fn from_value(value: f32) -> Self {
        match value.round() as i32 {
            1 => Self::Pitch,
            2 => Self::Value,
            _ => Self::Gate,
        }
    }
}

/// One lane: its place, its stream, and what the step it entered plays.
#[derive(Clone, Debug)]
struct Lane {
    entry: LaneEntry,
    rng: Rng,
    /// True when the step it entered plays: its gate is on and its chance
    /// came up.
    plays: bool,
    /// The step's parts and accent, read when it was entered.
    repeat: u8,
    accent: bool,
    /// The value output, held over rests.
    value: f32,
}

impl Lane {
    /// A lane before its first step, drawing from `rng`.
    fn new(rng: Rng) -> Self {
        Self {
            entry: LaneEntry::new(Enter::OnStep),
            rng,
            plays: false,
            repeat: 1,
            accent: false,
            value: 0.0,
        }
    }

    /// Whether the lane's gate is high on `frame` with a gate of `length`:
    /// for that share of each part of a step that plays, for the whole step
    /// where no place within it is known, and not at all once a Clock mode
    /// step has run its length waiting for a late clock.
    fn gate(&self, frame: &Frame, length: f32) -> bool {
        if !self.plays || self.entry.step().is_none() {
            return false;
        }
        match self.entry.within(frame) {
            // A late clock: the step is over, and the gate waits low.
            Some(within) if within >= 1.0 => false,
            Some(within) => {
                let part = within * f64::from(self.repeat);
                part - part.floor() < f64::from(length)
            }
            None => true,
        }
    }
}

/// The multi-lane sequencer's state, all fixed-size (hard rule 1).
#[derive(Clone, Debug)]
struct Lanes {
    reader: StepReader,
    lanes: [Lane; LANE_COUNT],
    /// The shared count, at ×1 on a lane of one step.
    pulse: LaneEntry,
    seed: u32,
    active: u32,
    /// The stored parameters.
    read: Source,
    division: u32,
    steps: [u32; LANE_COUNT],
    rates: [Rate; LANE_COUNT],
    kinds: [Kind; LANE_COUNT],
    length: f32,
    own: bool,
    root: u8,
    /// The displays, from the last frame.
    cycle: f32,
    cycle_length: f32,
}

impl Lanes {
    const PHASE_IN: usize = input_index!(LANES, "phase");
    const CLOCK_IN: usize = input_index!(LANES, "clock");
    const RESET_IN: usize = input_index!(LANES, "reset");
    const SELECT_IN: usize = input_index!(LANES, "select");
    const GATE_OUT: [usize; LANE_COUNT] = [
        output_index!(LANES, "gate1"),
        output_index!(LANES, "gate2"),
        output_index!(LANES, "gate3"),
        output_index!(LANES, "gate4"),
    ];
    const VALUE_OUT: [usize; LANE_COUNT] = [
        output_index!(LANES, "value1"),
        output_index!(LANES, "value2"),
        output_index!(LANES, "value3"),
        output_index!(LANES, "value4"),
    ];
    const ACCENT_OUT: [usize; LANE_COUNT] = [
        output_index!(LANES, "accent1"),
        output_index!(LANES, "accent2"),
        output_index!(LANES, "accent3"),
        output_index!(LANES, "accent4"),
    ];
    const READ: usize = param_index!(LANES, "read");
    const DIVISION: usize = param_index!(LANES, "division");
    const STEPS: [usize; LANE_COUNT] = [
        param_index!(LANES, "steps1"),
        param_index!(LANES, "steps2"),
        param_index!(LANES, "steps3"),
        param_index!(LANES, "steps4"),
    ];
    const RATE: [usize; LANE_COUNT] = [
        param_index!(LANES, "rate1"),
        param_index!(LANES, "rate2"),
        param_index!(LANES, "rate3"),
        param_index!(LANES, "rate4"),
    ];
    const TYPE: [usize; LANE_COUNT] = [
        param_index!(LANES, "type1"),
        param_index!(LANES, "type2"),
        param_index!(LANES, "type3"),
        param_index!(LANES, "type4"),
    ];
    const LENGTH: usize = param_index!(LANES, "length");
    const SCALE: usize = param_index!(LANES, "scale");
    const ROOT: usize = param_index!(LANES, "root");
    const SEED: usize = param_index!(LANES, "seed");
    const PATTERN_DATA: usize = data_index!(LANES, "pattern");
    const STEP_DISPLAY: [usize; LANE_COUNT] = [
        display_index!(LANES, "step1"),
        display_index!(LANES, "step2"),
        display_index!(LANES, "step3"),
        display_index!(LANES, "step4"),
    ];
    const CYCLE_DISPLAY: usize = display_index!(LANES, "cycle");
    const CYCLE_LENGTH_DISPLAY: usize = display_index!(LANES, "cycle_length");
    const SCALE_DATA: usize = data_index!(LANES, "scale");

    /// The default of parameter `index`.
    fn default_of(index: usize) -> f32 {
        LANES.params[index].default
    }

    /// A whole-number parameter's value, rounded into its range. NaN gives
    /// its default.
    fn whole(index: usize, value: f32) -> i32 {
        let spec = &LANES.params[index];
        let value = if value.is_nan() { spec.default } else { value };
        value.round().clamp(spec.min, spec.max) as i32
    }

    /// A new sequencer with every parameter at its default.
    fn new() -> Self {
        let seed = Self::default_of(Self::SEED) as u32;
        Self {
            reader: StepReader::new(),
            lanes: Self::fresh_lanes(seed),
            pulse: LaneEntry::new(Enter::OnCount),
            seed,
            active: seed,
            read: Source::from_value(Self::default_of(Self::READ)),
            division: Self::default_of(Self::DIVISION) as u32,
            steps: Self::STEPS.map(|index| Self::default_of(index) as u32),
            rates: Self::RATE.map(|index| Rate::from_value(Self::default_of(index))),
            kinds: Self::TYPE.map(|index| Kind::from_value(Self::default_of(index))),
            length: Self::default_of(Self::LENGTH),
            own: Self::default_of(Self::SCALE) >= 0.5,
            root: Self::default_of(Self::ROOT) as u8,
            cycle: 0.0,
            cycle_length: 0.0,
        }
    }

    /// Four lanes before their first step, with streams from `seed`.
    fn fresh_lanes(seed: u32) -> [Lane; LANE_COUNT] {
        core::array::from_fn(|lane| Lane::new(LANES_STREAMS.rng(seed, 0, lane as u32)))
    }

    /// Starts every lane's stream again from `seed`.
    fn restart(&mut self, seed: u32) {
        self.active = seed;
        for (index, lane) in self.lanes.iter_mut().enumerate() {
            lane.rng = LANES_STREAMS.rng(seed, 0, index as u32);
        }
    }

    /// The pitch a Pitch cell's `value` picks: a note of `scale` over two
    /// octaves above its root, the nearest of the `2n + 1` notes there.
    /// `None` when the scale has no note in.
    fn pitch(value: f32, scale: Scale, tuning: &Tuning) -> Option<f32> {
        let count = tuning.count();
        let notes = scale.notes(count) as f32;
        let degree = (value.clamp(0.0, 1.0) * 2.0 * notes).round() as i32;
        let (class, octave) = scale.step(degree, count)?;
        Some(tuning.pitch_of(class, octave))
    }

    /// Sets the `cycle` and `cycle_length` displays for lanes of `steps` at
    /// `rates`, with `division` steps per cycle, read from `position`.
    fn show(&mut self, steps: [u32; LANE_COUNT], rates: [Rate; LANE_COUNT], division: u32, position: Position) {
        let twelfths = Self::cycle_twelfths(steps, rates);
        let length = match position {
            Position::Select(_) => 0.0,
            Position::Clock(_) => text::length_in(text::Unit::Clocks, twelfths, division),
            Position::Cycles { .. } => text::length_in(text::Unit::Bars, twelfths, division),
        };
        if length > MOST_CYCLE || matches!(position, Position::Select(_)) {
            self.cycle_length = 0.0;
            self.cycle = 0.0;
            return;
        }
        self.cycle_length = length as f32;
        // `twelfths` is at most 999 bars of 64 steps here, so it fits.
        let twelfths = twelfths as i64;
        self.cycle = self.pulse.count().map_or(0.0, |pulse| {
            (pulse.saturating_mul(12).rem_euclid(twelfths) as f64 / twelfths as f64) as f32
        });
    }

    /// Twelfths of a shared step that the line-up cycle lasts: the least
    /// common multiple of the four lanes' cycles.
    fn cycle_twelfths(steps: [u32; LANE_COUNT], rates: [Rate; LANE_COUNT]) -> u64 {
        steps
            .iter()
            .zip(rates)
            .map(|(&steps, rate)| u64::from(steps.max(1)) * rate.twelfths())
            .fold(1, lcm)
    }
}

/// The greatest common divisor of `a` and `b`.
const fn gcd(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a
}

/// The least common multiple of `a` and `b`, saturating.
const fn lcm(a: u64, b: u64) -> u64 {
    (a / gcd(a, b)).saturating_mul(b)
}

impl Module for Lanes {
    fn process(&mut self, ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let tuning = *ctx.tuning();
        let count = tuning.count();
        let transport = *ctx.transport();
        let own_bits = self.own.then(|| own_bits(io, Self::SCALE_DATA));
        // A voice past a narrower phase cable reads its own source.
        let cabled = !io.uses_default(Self::PHASE_IN);
        let [read, division, length, root, seed] =
            [Self::READ, Self::DIVISION, Self::LENGTH, Self::ROOT, Self::SEED].map(|index| io.param(index));
        let steps = Self::STEPS.map(|index| io.param(index));
        let rates = Self::RATE.map(|index| io.param(index));
        let kinds = Self::TYPE.map(|index| io.param(index));
        let mut last = None;
        for i in 0..io.frames() {
            let next = seed.map_or(i, self.seed, seed_from);
            if next != self.active {
                self.restart(next);
            }
            let select = io.input(Self::SELECT_IN)[i];
            let frame = self.reader.frame(Input {
                source: read.map_or(i, self.read, Source::from_value),
                cabled,
                phase: io.input(Self::PHASE_IN)[i],
                bars: transport.position_at(i) / transport.quarters_per_bar(),
                jumped: i == 0 && transport.jumped(),
                clock: io.input(Self::CLOCK_IN)[i],
                reset: io.input(Self::RESET_IN)[i],
                select: if select.is_finite() { select } else { 0.0 },
            });
            if frame.reset {
                self.restart(self.active);
            }
            let division = division.map_or(i, self.division, |value| Self::whole(Self::DIVISION, value) as u32);
            let length = length.at_or(i, self.length);
            let length = if length.is_finite() {
                length.clamp(0.05, 1.0)
            } else {
                Self::default_of(Self::LENGTH)
            };
            let pattern = io.pattern(Self::PATTERN_DATA);
            let mut lane_steps = [0; LANE_COUNT];
            let mut lane_rates = [Rate::ONE; LANE_COUNT];
            for (n, lane) in self.lanes.iter_mut().enumerate() {
                let steps = steps[n].map_or(i, self.steps[n], |value| Self::whole(Self::STEPS[n], value) as u32);
                let rate = rates[n].map_or(i, self.rates[n], Rate::from_value);
                lane_steps[n] = steps;
                lane_rates[n] = rate;
                if let Some(step) = lane.entry.frame_at(&frame, steps, division, rate) {
                    let cell: Step = pattern.step(n, step as usize);
                    // Every step entered draws, so one step's chance never
                    // changes what the others do.
                    let draw = lane.rng.draw();
                    lane.plays = cell.on && draw < cell.chance;
                    if lane.plays {
                        lane.repeat = cell.repeat.max(1);
                        lane.accent = cell.accent;
                        let kind = kinds[n].map_or(i, self.kinds[n], Kind::from_value);
                        lane.value = match kind {
                            Kind::Gate | Kind::Value => cell.value,
                            Kind::Pitch => {
                                let scale = match own_bits {
                                    Some(bits) => {
                                        let root = root
                                            .map_or(i, i32::from(self.root), |value| Self::whole(Self::ROOT, value));
                                        Scale::new(root as u8, bits).fit(count)
                                    }
                                    None => ctx.scale_at(i).scale.fit(count),
                                };
                                Self::pitch(cell.value, scale, &tuning).unwrap_or(lane.value)
                            }
                        };
                    }
                }
                let gate = if lane.gate(&frame, length) { 1.0 } else { 0.0 };
                let (value, accent) = (lane.value, if lane.accent { gate } else { 0.0 });
                io.output(Self::GATE_OUT[n])[i] = gate;
                io.output(Self::VALUE_OUT[n])[i] = value;
                io.output(Self::ACCENT_OUT[n])[i] = accent;
            }
            self.pulse.frame(&frame, 1, division);
            last = Some((lane_steps, lane_rates, division, frame.position));
        }
        // The displays are read once a block, so they are worked out once,
        // from the last frame: the same at any block size.
        if let Some((steps, rates, division, position)) = last {
            self.show(steps, rates, division, position);
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        match index {
            Self::READ => self.read = Source::from_value(Self::whole(index, value) as f32),
            Self::DIVISION => self.division = Self::whole(index, value) as u32,
            Self::LENGTH => self.length = value,
            Self::SCALE => self.own = Self::whole(index, value) == 1,
            Self::ROOT => self.root = Self::whole(index, value) as u8,
            Self::SEED => {
                self.seed = seed_from(value);
                self.restart(self.seed);
            }
            _ => {
                for n in 0..LANE_COUNT {
                    if index == Self::STEPS[n] {
                        self.steps[n] = Self::whole(index, value) as u32;
                    } else if index == Self::RATE[n] {
                        self.rates[n] = Rate::from_value(value);
                    } else if index == Self::TYPE[n] {
                        self.kinds[n] = Kind::from_value(value);
                    }
                }
            }
        }
    }

    fn reset(&mut self) {
        self.reader = StepReader::new();
        self.lanes = Self::fresh_lanes(self.active);
        self.pulse = LaneEntry::new(Enter::OnCount);
        self.cycle = 0.0;
        self.cycle_length = 0.0;
    }

    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn displays(&self, values: &mut [f32]) {
        for (lane, index) in self.lanes.iter().zip(Self::STEP_DISPLAY) {
            values[index] = lane.entry.step().map_or(0.0, |step| (step + 1) as f32);
        }
        values[Self::CYCLE_DISPLAY] = self.cycle;
        values[Self::CYCLE_LENGTH_DISPLAY] = self.cycle_length;
    }
}

mod text;

#[cfg(test)]
mod tests;
