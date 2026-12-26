//! Logic modules: count and route triggers for arrangement (FR-LIB-22,
//! FR-LIB-27, ADR-0012).
//!
//! Inputs count rising edges, and trigger outputs are high for one sample
//! (ADR-0007), so a logic module never misses or merges a trigger.

use kudelma_core::signal::{EdgeDetector, GateReader, trigger};
use kudelma_core::{
    BlockFlag, Channels, DisplayKind, DisplayRange, DisplaySpec, InputLabels, Module, ModuleDescriptor, ModuleRole,
    Panel, ParamOptions, ParamRange, ParamSpec, PortDefault, PortIo, PortSpec, ProcessContext, SignalType, Widget,
    display_index, param_index,
};
use kudelma_core::{
    FaceDraw, FaceKind, FaceSpec, LampCells, LampLit, LampWords, LampsDraw, TraceDraw, TraceFrom, TraceLine, TraceMark,
};

mod bits;
mod counter;
pub(crate) mod shift_register;
mod state_machine;
mod step_select;
mod value_stack;

pub use bits::{FROM_BITS, TO_BITS};
pub use counter::COUNTER;
pub use shift_register::SHIFT_REGISTER;
pub use state_machine::STATE_MACHINE;
pub use step_select::STEP_SELECT;
pub use value_stack::VALUE_STACK;

/// `core.clock.divide`: fires on the first trigger after a reset, then on
/// every Nth.
///
/// Counting starts again at each reset. Like every module a clock moves one
/// step at a time, it fires on the first trigger after the start or a reset,
/// then on every Nth: triggers 1, N + 1, 2N + 1 (clock.md, Clock Divide).
/// `offset` makes each firing that many triggers later. Offset N minus 1
/// fires on the Nth trigger, so it counts whole groups; lowering N keeps
/// that meaning. So an offset of N or more counts as N minus 1.
pub static DIVIDE: ModuleDescriptor = ModuleDescriptor {
    id: "core.clock.divide",
    version: 1,
    name: "Clock Divide",
    category: "Clock",
    family: kudelma_core::Family::TimeAndRhythm,
    description: "With Offset 0 it fires on the first clock after the start or a reset, then once every Division clocks. Offset makes each firing later: with Division 4 and Offset 3 it fires on the 4th, 8th, and 12th clock.",
    inputs: &[
        PortSpec {
            name: "clock",
            label: "Clock",
            signal: SignalType::Gate,
            description: "The clock to count.",
            default: PortDefault::Value(0.0),
            range: kudelma_core::PortRange::Signal,
            channels: Channels::Downmix,
        },
        PortSpec {
            name: "reset",
            label: "Reset",
            signal: SignalType::Gate,
            description: "Starts the count again, so the next clock is the first. With no cable, the transport's return to bar 1 resets it.",
            default: PortDefault::TransportReset,
            range: kudelma_core::PortRange::Signal,
            channels: Channels::Downmix,
        },
    ],
    outputs: &[PortSpec {
        name: "trigger",
        label: "Trigger",
        signal: SignalType::Gate,
        description: "Fires once every Division clocks.",
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }],
    params: &[
        ParamSpec {
            name: "division",
            label: "Division",
            description: "How many clocks make one firing.",
            min: 1.0,
            max: 64.0,
            default: 2.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer(),
        ParamSpec {
            name: "offset",
            label: "Offset",
            description: "Makes each firing this many clocks later. Offset Division minus 1 fires on the last clock of each group. A larger offset counts as Division minus 1.",
            min: 0.0,
            max: 63.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer(),
    ],
    role: ModuleRole::Dsp(|_| Box::new(Divide::new())),
    // The face shows the group and the pulse that goes through; its two
    // numbers stand under it.
    panel: Panel::new(12, 7, &[
            Widget::face(0, 0, 12, 4, &DIVIDE_FACE),
            Widget::number(1, 4, "division").wide(4),
            Widget::number(7, 4, "offset").wide(4),
            Widget::light(0, 0, "fired").beside("trigger"),
        ]),
    displays: &[
        DisplaySpec {
            name: "fired",
            label: "Fired",
            description: "Flashes each time the output fires.",
            kind: DisplayKind::Trigger,
            range: DisplayRange::UNIT,
            text: None,
        },
        DisplaySpec {
            name: "pulse",
            label: "Pulse",
            description: "The clock it counted last in its group, from 1. 0 before the first.",
            kind: DisplayKind::Level,
            range: DisplayRange {
                min: 0.0,
                max: 64.0,
                unit: "",
                format: kudelma_core::DisplayFormat::Number { decimals: 0 },
            },
            text: None,
        },
    ],
    data: &[],
    roles: &[],
};

/// Clock Divide's face: a group of clocks as a row of cells, the one that
/// goes through in the gate's colour (module-faces.md, Counting pulses).
const DIVIDE_FACE: kudelma_core::FaceSpec = kudelma_core::FaceSpec {
    kind: kudelma_core::FaceKind::Bar,
    handles: &[
        kudelma_core::Handle::along("division"),
        kudelma_core::Handle::along("offset"),
    ],
    reads: &["pulse"],
    mode: None,
    draws: kudelma_core::FaceDraw::Bar(kudelma_core::BarDraw::Steps {
        step: "pulse",
        steps: "division",
        fires: Some("offset"),
    }),
};

#[derive(Clone)]
struct Divide {
    n: u64,
    offset: u64,
    /// Triggers counted since the last reset. Kept whole, not modulo N, so
    /// changing N gives the same result as if N had been set at the reset.
    count: u64,
    /// The Division the last frame used, a modulated one too, which the
    /// face's pulse is counted by.
    n_used: u64,
    trigger_in: EdgeDetector,
    reset_in: EdgeDetector,
    /// Whether the output fired since the light last read it.
    fired: BlockFlag,
}

impl Divide {
    const DIVISION: usize = param_index!(DIVIDE, "division");
    const OFFSET: usize = param_index!(DIVIDE, "offset");
    const FIRED: usize = kudelma_core::display_index!(DIVIDE, "fired");
    const PULSE: usize = kudelma_core::display_index!(DIVIDE, "pulse");

    fn new() -> Self {
        Self {
            n: 2,
            offset: 0,
            count: 0,
            n_used: 2,
            trigger_in: EdgeDetector::new(),
            reset_in: EdgeDetector::new(),
            fired: BlockFlag::default(),
        }
    }

    /// The trigger counted last, from 1 in its group of N; 0 before the
    /// first after a reset.
    fn pulse(&self) -> u64 {
        match self.count {
            0 => 0,
            count => (count - 1) % self.n_used + 1,
        }
    }

    /// Counts one trigger. True when this trigger fires the output: the
    /// trigger `k`, counted from 0 at the first after a reset, fires when
    /// `k >= offset` and `k - offset` is a multiple of N.
    fn count_trigger(&mut self, n: u64, offset: u64) -> bool {
        let k = self.count;
        self.count = self.count.wrapping_add(1);
        let offset = offset.min(n - 1);
        k >= offset && (k - offset).is_multiple_of(n)
    }
}

impl Module for Divide {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let n = io.param(Self::DIVISION);
        let offset = io.param(Self::OFFSET);
        let ([trigger_in, reset], [out]) = io.split::<2, 1>();
        for (i, ((out, &t), &r)) in out.iter_mut().zip(trigger_in).zip(reset).enumerate() {
            // Modulated values live only for this frame. The fields keep the
            // knob's base, so removing an assignment returns to it.
            let n = n.map_or(i, self.n, |v| (v as u64).max(1));
            let offset = offset.map_or(i, self.offset, |v| v as u64);
            self.n_used = n;
            // Reset first, so a trigger on the same frame as a reset counts
            // as the first trigger after it.
            if self.reset_in.rising(r) {
                self.count = 0;
            }
            let fired = self.trigger_in.rising(t) && self.count_trigger(n, offset);
            self.fired.record(fired);
            *out = trigger(fired);
        }
    }

    fn displays(&self, values: &mut [f32]) {
        values[Self::FIRED] = self.fired.take();
        values[Self::PULSE] = self.pulse() as f32;
    }

    fn set_param(&mut self, index: usize, value: f32) {
        // The engine clamps and rounds whole-number parameters, so the
        // casts below are exact. `max(1)` guards the division all the same.
        match index {
            Self::DIVISION => self.n = (value as u64).max(1),
            Self::OFFSET => self.offset = value as u64,
            _ => {}
        }
    }

    fn reset(&mut self) {
        self.count = 0;
        self.trigger_in.reset();
        self.reset_in.reset();
        self.fired.clear();
    }
}

/// The band of Compare's Equal mode, either side of B: far below a cent of
/// pitch, far above the rounding of an `f32` up to about 10
/// (p1-modules.md, Compare). It is also the narrowest window.
pub(crate) const EQUAL_BAND: f32 = 1e-5;

/// The control ranges of Compare's `width`: fine, normal, and wide windows
/// (control-ranges.md). A half-width is in signal units, so the knob is
/// linear in each.
const WIDTH_RANGES: &[ParamRange] = &[
    ParamRange::new(0.0, 0.1),
    ParamRange::new(0.0, 1.0),
    ParamRange::new(0.0, 10.0),
];

/// Threshold's control ranges: fine, the default, and wide, as Width's
/// (p1-modules.md, Compare).
const THRESHOLD_RANGES: &[ParamRange] = &[
    ParamRange::new(-0.1, 0.1),
    ParamRange::new(-1.0, 1.0),
    ParamRange::new(-10.0, 10.0),
];

/// `core.logic.compare` (MT-LOGIC-01): a gate, or a pulse, from comparing
/// two signals.
pub static COMPARE: ModuleDescriptor = ModuleDescriptor {
    id: "core.logic.compare",
    version: 1,
    name: "Compare",
    category: "Logic",
    family: kudelma_core::Family::LogicAndMath,
    description: "Compares A with a level, B plus Threshold: a gate while A is above, below, equal to, or near the level, or one short pulse when A crosses it, with hysteresis to stop chatter.",
    inputs: &[
        PortSpec {
            name: "a",
            label: "A",
            signal: SignalType::Modulation,
            description: "The signal to test.",
            default: PortDefault::Value(0.0),
            range: kudelma_core::PortRange::Signal,
            channels: Channels::Downmix,
        },
        PortSpec {
            name: "b",
            label: "B",
            signal: SignalType::Modulation,
            description: "Added to Threshold: A is compared with the sum, the level, which is also the window's centre.",
            default: PortDefault::Value(0.0),
            range: kudelma_core::PortRange::Signal,
            channels: Channels::Downmix,
        },
    ],
    outputs: &[PortSpec {
        name: "gate",
        label: "Gate",
        signal: SignalType::Gate,
        description: "High while the test is true; in Rises and Falls it gives one short pulse instead, when A crosses B.",
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }],
    params: &[
        ParamSpec {
            name: "mode",
            label: "Mode",
            description: "Above, Below, Equal, or Window give a gate while the test is true; Rises and Falls give one short pulse when A crosses B.",
            min: 0.0,
            max: 5.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["Above", "Below", "Equal", "Window", "Rises", "Falls"]),
        ParamSpec {
            name: "hysteresis",
            label: "Hysteresis",
            description: "A dead band against chatter: once a test is true, A must move this far back past its edge to end it, so Rises and Falls give one pulse per crossing.",
            min: 0.0,
            max: 1.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        },
        ParamSpec {
            name: "width",
            label: "Width",
            description: "How far A may be from B and still be inside the window: the half-width, so the window is B plus or minus this.",
            min: 0.0,
            max: 10.0,
            default: 0.1,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .ranges(WIDTH_RANGES, ParamRange::new(0.0, 1.0))
        .shown_when("mode", &[Compare::WINDOW_MODE as u32]),
        ParamSpec {
            name: "threshold",
            label: "Threshold",
            description: "The level A must pass. A cable in B is added to it.",
            min: -10.0,
            max: 10.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .signed()
        .ranges(THRESHOLD_RANGES, ParamRange::new(-1.0, 1.0)),
    ],
    role: ModuleRole::Dsp(|_| Box::new(Compare::new())),
    panel: Panel::new(13, 12, &[
            // The time trace across the tile, the controls under it
            // (module-faces.md, The time trace).
            Widget::face(0, 0, 13, 6, &COMPARE_FACE),
            // Mode alone on its row, as wide as the face, so it never moves
            // when Width hides.
            Widget::select(0, 6, "mode").wide(13),
            // The three controls measured from the level stand together.
            // Threshold and Hysteresis are 4 columns wide, so their
            // captions are not cut and keep apart from their neighbours'
            // (D3a look review, finding 8).
            Widget::knob(1, 9, "threshold").wide(4),
            Widget::knob(5, 9, "hysteresis").wide(4),
            Widget::knob(9, 9, "width"),
        ]),
    displays: &[],
    data: &[],
    roles: &[],
};

/// Compare's time trace: A bright, as the signal it is about, B dashed as
/// the threshold A is measured against, the gate lit in the lane under them, and the bands its mode
/// tests filled round B (module-faces.md, The time trace).
static COMPARE_FACE: FaceSpec = FaceSpec {
    kind: FaceKind::TimeTrace,
    handles: &[],
    reads: &[],
    mode: Some("mode"),
    draws: FaceDraw::TimeTrace(TraceDraw {
        lines: &[
            TraceLine::subject("a"),
            // The level: B plus Threshold.
            TraceLine::threshold("b").plus("threshold"),
            TraceLine::lane(TraceFrom::Output("gate")),
        ],
        range: None,
        marks: compare_marks,
    }),
};

/// Compare's marks, each following B (line 1). Window draws its band, B
/// plus and minus Width, filled with dashed edges. Hysteresis draws the hold
/// zone where a test that is high stays high, with no edge: under B for
/// Above and Rises, over it for Below and Falls, and past the band on both
/// sides for Equal and Window. Equal's own band is far too narrow to draw
/// (p1-modules.md, Compare).
fn compare_marks(params: &[f32]) -> Vec<TraceMark> {
    let mode = params[Compare::MODE].round() as u8;
    let h = params[Compare::HYSTERESIS].max(0.0);
    let width = params[Compare::WIDTH].max(0.0);
    let mut marks = Vec::new();
    match mode {
        Compare::WINDOW_MODE => {
            marks.extend([
                TraceMark::zone(1, -width, width),
                TraceMark::edge(1, width),
                TraceMark::edge(1, -width),
            ]);
            if h > 0.0 {
                marks.extend([
                    TraceMark::zone(1, width, width + h),
                    TraceMark::zone(1, -width - h, -width),
                ]);
            }
        }
        Compare::ABOVE_MODE | Compare::RISES_MODE if h > 0.0 => marks.push(TraceMark::zone(1, -h, 0.0)),
        Compare::BELOW_MODE | Compare::LAST_MODE if h > 0.0 => marks.push(TraceMark::zone(1, 0.0, h)),
        Compare::EQUAL_MODE if h > 0.0 => marks.push(TraceMark::zone(1, -h, h)),
        _ => {}
    }
    marks
}

/// State for `core.logic.compare`: the settings, and the four tests, each
/// with its own hysteresis, kept on every frame in every mode, so a mode
/// switch never looks like an edge (p1-modules.md, Compare).
#[derive(Clone)]
struct Compare {
    mode: u8,
    hysteresis: f32,
    width: f32,
    /// The level with no cable in B: B plus this is what A is compared with.
    threshold: f32,
    above: bool,
    below: bool,
    equal: bool,
    window: bool,
    /// False until the first frame after a reset has set the tests: that
    /// frame fires nothing, unlike `EdgeDetector`.
    started: bool,
}

impl Compare {
    const MODE: usize = param_index!(COMPARE, "mode");
    const HYSTERESIS: usize = param_index!(COMPARE, "hysteresis");
    const WIDTH: usize = param_index!(COMPARE, "width");
    const THRESHOLD: usize = param_index!(COMPARE, "threshold");
    /// The modes, as their choice values.
    const ABOVE_MODE: u8 = 0;
    const BELOW_MODE: u8 = 1;
    const EQUAL_MODE: u8 = 2;
    const WINDOW_MODE: u8 = 3;
    const RISES_MODE: u8 = 4;
    /// The last choice, Falls.
    const LAST_MODE: u8 = 5;

    /// A new Compare in Above, with every test low.
    fn new() -> Self {
        Self {
            mode: Self::ABOVE_MODE,
            hysteresis: 0.0,
            width: 0.1,
            threshold: 0.0,
            above: false,
            below: false,
            equal: false,
            window: false,
            started: false,
        }
    }

    /// Runs the four tests on one frame and gives the output for `mode`.
    fn step(&mut self, mode: u8, a: f32, b: f32, hysteresis: f32, width: f32) -> bool {
        // Each test, once true, holds until A is `hysteresis` further back
        // past its edge.
        let grow = |held: bool| if held { hysteresis } else { 0.0 };
        let above = a > b - grow(self.above);
        let below = a < b + grow(self.below);
        let distance = (a - b).abs();
        let equal = distance <= EQUAL_BAND + grow(self.equal);
        let window = distance <= width + grow(self.window);
        // Rises and Falls are the rising edges of Above and Below, so both
        // fire at B. The first frame after a reset only sets the tests.
        let rises = self.started && above && !self.above;
        let falls = self.started && below && !self.below;
        (self.above, self.below, self.equal, self.window) = (above, below, equal, window);
        self.started = true;
        match mode {
            Self::ABOVE_MODE => above,
            Self::BELOW_MODE => below,
            Self::EQUAL_MODE => equal,
            Self::WINDOW_MODE => window,
            Self::RISES_MODE => rises,
            _ => falls,
        }
    }
}

impl Module for Compare {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let mode_mod = io.param(Self::MODE);
        let (hysteresis_mod, width_mod) = (io.param(Self::HYSTERESIS), io.param(Self::WIDTH));
        let threshold_mod = io.param(Self::THRESHOLD);
        let ([a, b], [gate]) = io.split::<2, 1>();
        for (i, gate) in gate.iter_mut().enumerate() {
            // A modulated mode is the nearest choice, inside the list.
            let mode = mode_mod.map_or(i, self.mode, |v| v.round().clamp(0.0, f32::from(Self::LAST_MODE)) as u8);
            let hysteresis = hysteresis_mod.at_or(i, self.hysteresis).max(0.0);
            let width = width_mod.at_or(i, self.width).max(EQUAL_BAND);
            // The level: B, whose normal is 0, plus Threshold, read each
            // frame and not smoothed (p1-modules.md, Compare).
            let level = b[i] + threshold_mod.at_or(i, self.threshold);
            *gate = trigger(self.step(mode, a[i], level, hysteresis, width));
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        match index {
            Self::MODE => self.mode = (value as u8).min(Self::LAST_MODE),
            Self::HYSTERESIS => self.hysteresis = value,
            Self::WIDTH => self.width = value,
            Self::THRESHOLD => self.threshold = value,
            _ => {}
        }
    }

    fn reset(&mut self) {
        (self.above, self.below, self.equal, self.window) = (false, false, false, false);
        self.started = false;
    }
}

/// One gate input of the logic module.
const fn logic_input(name: &'static str, label: &'static str) -> PortSpec {
    PortSpec {
        name,
        label,
        signal: SignalType::Gate,
        description: "A gate to combine. An input with no cable is ignored, not counted as low.",
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::Downmix,
    }
}

/// `core.logic.logic` (MT-LOGIC-02): And, Or, and Xor of two gates, or
/// Not of one.
pub static LOGIC: ModuleDescriptor = ModuleDescriptor {
    id: "core.logic.logic",
    version: 1,
    name: "Logic",
    category: "Logic",
    family: kudelma_core::Family::LogicAndMath,
    description: "Combines two gates with And, Or, or Xor; only inputs with a cable count. Invert gives Nand, Nor, Xnor, and, with one input, Not; to join more, chain modules.",
    inputs: &[logic_input("a", "A"), logic_input("b", "B")],
    outputs: &[PortSpec {
        name: "out",
        label: "Out",
        signal: SignalType::Gate,
        description: "The result: exactly 0 or 1.",
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }],
    params: &[
        ParamSpec {
            name: "mode",
            label: "Mode",
            description: "And: all connected inputs are high. Or: any is high. Xor: an odd number are high.",
            min: 0.0,
            max: 2.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["And", "Or", "Xor"]),
        ParamSpec {
            name: "invert",
            label: "Invert",
            description: "Flips the result.",
            min: 0.0,
            max: 1.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["Off", "On"]),
    ],
    role: ModuleRole::Dsp(|_| {
        Box::new(Logic {
            op: 0,
            invert: false,
            gates: [GateReader::new(); 2],
            lit: Default::default(),
        })
    }),
    panel: Panel::new(
        8,
        3,
        &[
            Widget::face(0, 0, 0, 0, &LOGIC_FACE),
            Widget::select(0, 0, "mode").wide(5),
            Widget::toggle(5, 0, "invert"),
            Widget::light(0, 0, "out").beside("out"),
        ],
    ),
    displays: &[
        DisplaySpec {
            name: "inputs",
            label: "Inputs",
            description: "Which inputs are high: A, then B.",
            kind: DisplayKind::Gate,
            range: DisplayRange::gates(2),
            text: None,
        },
        DisplaySpec {
            name: "out",
            label: "Out",
            description: "Lit while the result is high.",
            kind: DisplayKind::Gate,
            range: DisplayRange::UNIT,
            text: None,
        },
    ],
    data: &[],
    roles: &[],
};

/// Logic's lamps beside A and B, lit while that input is high
/// (module-faces.md, The lamp column). An input with no cable has no
/// cell; its name stays.
static LOGIC_FACE: FaceSpec = FaceSpec {
    kind: FaceKind::Lamps,
    handles: &[],
    reads: &["inputs"],
    mode: None,
    draws: FaceDraw::Lamps(LampsDraw {
        outputs: false,
        first: 0,
        cells: LampCells::Ports(2),
        lit: LampLit::Mask("inputs"),
        fade: None,
        noun: "inputs",
        words: LampWords::Port("high"),
        off: Some("No input high."),
        names: true,
    }),
};

/// State for `core.logic.logic`: the operation, the invert flag, and one
/// gate reader per input, which keeps each input's level between the two
/// gate thresholds (ADR-0068).
#[derive(Clone)]
struct Logic {
    op: u8,
    invert: bool,
    gates: [GateReader; 2],
    /// Whether A, B, and the output were high at any frame since the last
    /// display read (telemetry.md, Gate values).
    lit: [BlockFlag; 3],
}

impl Logic {
    const OP: usize = param_index!(LOGIC, "mode");
    const INVERT: usize = param_index!(LOGIC, "invert");
    const INPUTS: usize = display_index!(LOGIC, "inputs");
    const OUT: usize = display_index!(LOGIC, "out");
}

impl Module for Logic {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let connected: [bool; 2] = std::array::from_fn(|n| io.is_connected(n));
        let (op_mod, invert_mod) = (io.param(Self::OP), io.param(Self::INVERT));
        let (inputs, [out]) = io.split::<2, 1>();
        for (i, out) in out.iter_mut().enumerate() {
            // Modulated values count for this frame only; the base stays in
            // the fields.
            let op = op_mod.map_or(i, self.op, |v| v.round().clamp(0.0, 2.0) as u8);
            let invert = invert_mod.map_or(i, self.invert, |v| v >= 0.5);
            let mut count = 0;
            let mut high = 0;
            for n in 0..2 {
                // Every reader sees every frame, so a cable plugged in later
                // starts from a known state.
                let is_high = self.gates[n].read(inputs[n][i]);
                if connected[n] {
                    count += 1;
                    high += usize::from(is_high);
                    // An input with no cable is ignored, so its lamp never lights.
                    self.lit[n].record(is_high);
                }
            }
            // With no cable at all the result is low before `invert`.
            let result = match op {
                _ if count == 0 => false,
                0 => high == count,
                1 => high > 0,
                _ => high % 2 == 1,
            };
            let result = result != invert;
            self.lit[2].record(result);
            *out = trigger(result);
        }
    }

    fn displays(&self, values: &mut [f32]) {
        let [a, b, out] = &self.lit;
        values[Self::INPUTS] = a.take() + 2.0 * b.take();
        values[Self::OUT] = out.take();
    }

    fn set_param(&mut self, index: usize, value: f32) {
        match index {
            Self::OP => self.op = value as u8,
            Self::INVERT => self.invert = value >= 0.5,
            _ => {}
        }
    }

    fn reset(&mut self) {
        self.gates = [GateReader::new(); 2];
        // Defensive: the engine takes the flags after each block
        // (telemetry.md, Gate values, rule 6).
        self.lit.iter().for_each(BlockFlag::clear);
    }
}

/// `core.logic.memory` (MT-LOGIC-03): keeps a gate until told. In Data mode
/// it is a D flip-flop: it samples A on B's rising edge.
pub static MEMORY: ModuleDescriptor = ModuleDescriptor {
    id: "core.logic.memory",
    version: 1,
    name: "Memory",
    category: "Logic",
    family: kudelma_core::Family::LogicAndMath,
    description: "Remembers a gate, in set and reset, toggle, or data mode, where it takes Data on each rising edge of Clock, as a D flip-flop does. In set and reset or toggle mode, reset wins a tie.",
    inputs: &[
        PortSpec {
            name: "a",
            label: "Set",
            signal: SignalType::Gate,
            description: "In Set/Reset, a rising edge turns the output on. In Toggle, a rising edge flips it. In Data, this is the gate to remember.",
            default: PortDefault::Value(0.0),
            range: kudelma_core::PortRange::Signal,
            channels: Channels::Downmix,
        },
        PortSpec {
            name: "b",
            label: "Reset",
            signal: SignalType::Gate,
            description: "In Set/Reset and Toggle, a rising edge turns the output off. In Data, it is the clock that remembers the other input.",
            default: PortDefault::Value(0.0),
            range: kudelma_core::PortRange::Signal,
            channels: Channels::Downmix,
        },
    ],
    outputs: &[PortSpec {
        name: "out",
        label: "Out",
        signal: SignalType::Gate,
        description: "The remembered gate. It starts low.",
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }],
    params: &[ParamSpec {
        name: "mode",
        label: "Mode",
        description: "What the two inputs do, and their labels. Modulation changes what they do, not their labels. A change keeps the stored state.",
        min: 0.0,
        max: 2.0,
        default: 0.0,
        unit: "",
        options: ParamOptions::DEFAULT,
    }
    .integer()
    .choices(&["Set/Reset", "Toggle", "Data"])
    .input_labels(&[
        InputLabels {
            input: "a",
            labels: &["Set", "Toggle", "Data"],
        },
        InputLabels {
            input: "b",
            labels: &["Reset", "Reset", "Clock"],
        },
    ])],
    role: ModuleRole::Dsp(|_| Box::new(Memory::default())),
    panel: Panel::new(
        6,
        3,
        &[Widget::select(0, 0, "mode"), Widget::light(0, 0, "state").beside("out")],
    ),
    displays: &[DisplaySpec {
        name: "state",
        label: "State",
        description: "Lit while the remembered gate is high.",
        kind: DisplayKind::Level,
        range: DisplayRange::UNIT,
        text: None,
    }],
    data: &[],
    roles: &[],
};

/// State for `core.logic.memory`: the mode, the remembered gate, and one edge
/// detector for each input.
#[derive(Default, Clone)]
struct Memory {
    mode: u8,
    out: bool,
    edge_a: EdgeDetector,
    edge_b: EdgeDetector,
}

impl Memory {
    const MODE: usize = param_index!(MEMORY, "mode");
}

impl Module for Memory {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let mode_mod = io.param(Self::MODE);
        let ([a, b], [out]) = io.split::<2, 1>();
        for (i, out) in out.iter_mut().enumerate() {
            let mode = mode_mod.map_or(i, self.mode, |v| v.round().clamp(0.0, 2.0) as u8);
            // Both detectors see every frame in every mode, so changing the
            // mode never looks like an edge.
            let rise_a = self.edge_a.rising(a[i]);
            let rise_b = self.edge_b.rising(b[i]);
            match mode {
                0 | 1 if rise_b => self.out = false, // reset wins a tie
                0 if rise_a => self.out = true,
                1 if rise_a => self.out.toggle(),
                2 if rise_b => self.out = self.edge_a.is_high(),
                _ => {}
            }
            *out = trigger(self.out);
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        if index == Self::MODE {
            self.mode = value as u8;
        }
    }

    fn reset(&mut self) {
        self.out = false;
        self.edge_a.reset();
        self.edge_b.reset();
    }

    fn displays(&self, values: &mut [f32]) {
        values[0] = trigger(self.out);
    }
}

/// The modules of this set, in the order the registry lists them
/// ([`crate::MODULE_SETS`]). A new module of the set goes here, and
/// nowhere else in the crate's lists. One per line, so two new modules
/// merge (CONTRIBUTING.md, Lists Git can merge).
#[rustfmt::skip]
pub(crate) static MODULES: &[&kudelma_core::ModuleDescriptor] = &[
    &DIVIDE,
    &COMPARE,
    &LOGIC,
    &MEMORY,
    &COUNTER,
    &STEP_SELECT,
    &SHIFT_REGISTER,
    &STATE_MACHINE,
    &VALUE_STACK,
    &TO_BITS,
    &FROM_BITS,
];

#[cfg(test)]
mod tests;

#[cfg(test)]
mod gate_tests;

#[cfg(test)]
mod value_stack_tests;

#[cfg(test)]
mod bits_tests;

#[cfg(test)]
mod compare_tests;
