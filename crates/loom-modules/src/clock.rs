//! Clock: a phase, trigger, and gate at a musical rate, with swing, and
//! three more gates at their own ratio and swing (MT-CLOCK-02, FR-LIB-27).
//!
//! Every phase is computed from the transport's absolute position, never by
//! adding a step per frame. So it stays aligned with bar 1 after a stop, a
//! tempo change, or a reset, and it is the same at any block size. Swing
//! pairs are counted from each bar line, also from the position alone
//! (`TransportInfo::swing_at`).
//! Spec: `docs/design/clock.md`, the Clock row of Modules and Clock details.
//! Background: `docs/learn/phase-and-cycles.md`, Swing.

use loom_core::signal::{WrapDetector, trigger};
use loom_core::{
    Channels, DisplayKind, DisplayRange, DisplaySpec, Module, ModuleDescriptor, ModuleRole, Panel, ParamOptions,
    ParamSpec, PortDefault, PortIo, PortSpec, ProcessContext, SignalType, TriggerFlag, Widget,
};

/// The note lengths, in order from 0, shared by every module that offers one (ADR-0075). Each length comes straight, dotted, and
/// triplet, from 4 bars down to 1/32.
pub(crate) const NOTE_LENGTHS: &[&str] = &[
    "4 bars",
    "4 bars dotted",
    "4 bars triplet",
    "2 bars",
    "2 bars dotted",
    "2 bars triplet",
    "1 bar",
    "1 bar dotted",
    "1 bar triplet",
    "1/2",
    "1/2 dotted",
    "1/2 triplet",
    "1/4",
    "1/4 dotted",
    "1/4 triplet",
    "1/8",
    "1/8 dotted",
    "1/8 triplet",
    "1/16",
    "1/16 dotted",
    "1/16 triplet",
    "1/32",
    "1/32 dotted",
    "1/32 triplet",
];

/// Index of the default note length, 1/4.
const QUARTER: usize = 12;

/// The ratio names, in order from 0: slowest first, as the rates run, so a
/// Ratio knob turned to the right makes its gate faster, as Note length does.
pub(crate) const RATIO_NAMES: &[&str] = &[
    "1/16", "1/15", "1/14", "1/13", "1/12", "1/11", "1/10", "1/9", "1/8", "1/7", "1/6", "1/5", "1/4", "1/3", "1/2",
    "Same", "2 times", "3 times", "4 times", "5 times", "6 times", "7 times", "8 times", "9 times", "10 times",
    "11 times", "12 times", "13 times", "14 times", "15 times", "16 times",
];

/// Index of the ratio "Same", the default.
const SAME: usize = 15;

/// Lowest swing, as a share: even.
const SWING_MIN: f32 = 0.5;
/// Highest swing, as a share: 4:1.
const SWING_MAX: f32 = 0.8;

/// A swing parameter: the share of each pair of cycles that the first one
/// takes, in percent, not smoothed (clock.md, Swing).
const fn swing_param(name: &'static str, label: &'static str, description: &'static str) -> ParamSpec {
    ParamSpec {
        name,
        label,
        description,
        min: SWING_MIN,
        max: SWING_MAX,
        default: SWING_MIN,
        unit: "",
        options: ParamOptions::DEFAULT,
    }
    .percent()
}

/// A ratio parameter: a choice of [`RATIO_NAMES`], default "Same".
const fn ratio_param(name: &'static str, label: &'static str, description: &'static str) -> ParamSpec {
    ParamSpec {
        name,
        label,
        description,
        min: 0.0,
        max: (RATIO_NAMES.len() - 1) as f32,
        default: SAME as f32,
        unit: "",
        options: ParamOptions::DEFAULT,
    }
    .integer()
    .choices(RATIO_NAMES)
}

/// One of gates 2 to 4.
const fn gate_port(name: &'static str, label: &'static str, description: &'static str) -> PortSpec {
    PortSpec {
        name,
        label,
        signal: SignalType::Gate,
        description,
        default: PortDefault::Value(0.0),
        range: loom_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }
}

/// The light of one of gates 2 to 4.
const fn gate_light(name: &'static str, label: &'static str, description: &'static str) -> DisplaySpec {
    DisplaySpec {
        name,
        label,
        description,
        kind: DisplayKind::Trigger,
        range: DisplayRange::UNIT,
        text: None,
    }
}

/// Columns of the Clock's tile: three knobs and a light.
const COLUMNS: u8 = 12;
/// Grid rows of one row of knobs.
const KNOB_ROWS: u8 = 3;
/// The grid row of the main knobs, under the phase ring.
const MAIN_ROW: u8 = crate::phase::RING_ONE_ROWS;
/// The grid row of gate `n`'s knobs, for `n` from 2 to 4.
const fn gate_row(n: u8) -> u8 {
    MAIN_ROW + (n - 1) * KNOB_ROWS
}

mod quantise;
mod start_reset;

pub use quantise::QUANTISE;
pub use start_reset::START_RESET;

/// `loom.clock.clock`: a phase at a musical rate, read from the transport,
/// with a trigger on each wrap, a gate for the first part of each cycle,
/// swing, and three more gates at their own ratio and swing.
pub static CLOCK: ModuleDescriptor = ModuleDescriptor {
    id: "loom.clock.clock",
    version: 2,
    name: "Clock",
    category: "Clock",
    family: loom_core::Family::TimeAndRhythm,
    description: "A phase, trigger, and gates at musical rates, locked to the transport's bar 1.",
    inputs: &[],
    outputs: &[
        PortSpec {
            name: "phase",
            label: "Phase",
            signal: SignalType::Phase,
            description: "Rises from 0 to 1 once per note length, counted from bar 1.",
            default: PortDefault::Value(0.0),
            range: loom_core::PortRange::Signal,
            channels: Channels::PerChannel,
        },
        PortSpec {
            name: "trigger",
            label: "Trigger",
            signal: SignalType::Gate,
            description: "Fires once at the start of each cycle while the transport runs.",
            default: PortDefault::Value(0.0),
            range: loom_core::PortRange::Signal,
            channels: Channels::PerChannel,
        },
        PortSpec {
            name: "gate",
            label: "Gate",
            signal: SignalType::Gate,
            description: "High for the first part of each cycle, as long as the gate width says; it rises only at the start of a cycle.",
            default: PortDefault::Value(0.0),
            range: loom_core::PortRange::Signal,
            channels: Channels::PerChannel,
        },
        gate_port(
            "gate2",
            "Gate 2",
            "A gate at Ratio 2 and Swing 2. It rises at the start of each cycle.",
        ),
        gate_port(
            "gate3",
            "Gate 3",
            "A gate at Ratio 3 and Swing 3. It rises at the start of each cycle.",
        ),
        gate_port(
            "gate4",
            "Gate 4",
            "A gate at Ratio 4 and Swing 4. It rises at the start of each cycle.",
        ),
    ],
    params: &[
        ParamSpec {
            name: "note",
            label: "Note length",
            description: "The length of one cycle: 4 bars to 1/32, straight, dotted, or triplet.",
            min: 0.0,
            max: 23.0,
            default: QUARTER as f32,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(NOTE_LENGTHS),
        ParamSpec {
            name: "width",
            label: "Width",
            description: "How much of each cycle every gate is high.",
            min: 0.01,
            max: 0.99,
            default: 0.5,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .percent(),
        swing_param(
            "swing",
            "Swing",
            "How late the second cycle of each pair starts: 50% is even, about 67% gives a triplet feel. Cycles of a bar or longer are not swung.",
        ),
        ratio_param(
            "ratio2",
            "Ratio 2",
            "How fast Gate 2 runs compared with Note length. From 1/16 (slower) to 16 times (faster). Same follows Note length.",
        ),
        swing_param(
            "swing2",
            "Swing 2",
            "How late the second cycle of each pair starts on Gate 2: 50% is even, about 67% gives a triplet feel. Cycles of a bar or longer are not swung.",
        ),
        ratio_param(
            "ratio3",
            "Ratio 3",
            "How fast Gate 3 runs compared with Note length. From 1/16 (slower) to 16 times (faster). Same follows Note length.",
        ),
        swing_param(
            "swing3",
            "Swing 3",
            "How late the second cycle of each pair starts on Gate 3: 50% is even, about 67% gives a triplet feel. Cycles of a bar or longer are not swung.",
        ),
        ratio_param(
            "ratio4",
            "Ratio 4",
            "How fast Gate 4 runs compared with Note length. From 1/16 (slower) to 16 times (faster). Same follows Note length.",
        ),
        swing_param(
            "swing4",
            "Swing 4",
            "How late the second cycle of each pair starts on Gate 4: 50% is even, about 67% gives a triplet feel. Cycles of a bar or longer are not swung.",
        ),
    ],
    role: ModuleRole::Dsp(|_| Box::new(Clock::new())),
    // Each column holds one kind of control: Note length and the ratios, Width,
    // the swings, and the lights. The space under Width says the gates share
    // it (clock.md, Clock details, Panel).
    panel: Panel::new(
        COLUMNS,
        gate_row(4) + KNOB_ROWS,
        &[
            Widget::face(0, 0, COLUMNS, crate::phase::RING_ONE_ROWS, &CLOCK_FACE),
            Widget::knob(0, MAIN_ROW, "note").captioned("Note"),
            Widget::knob(3, MAIN_ROW, "width"),
            Widget::knob(6, MAIN_ROW, "swing"),
            Widget::light(9, MAIN_ROW, "fired").beside_knobs(),
            Widget::knob(0, gate_row(2), "ratio2"),
            Widget::knob(6, gate_row(2), "swing2"),
            Widget::light(9, gate_row(2), "fired2").beside_knobs(),
            Widget::knob(0, gate_row(3), "ratio3"),
            Widget::knob(6, gate_row(3), "swing3"),
            Widget::light(9, gate_row(3), "fired3").beside_knobs(),
            Widget::knob(0, gate_row(4), "ratio4"),
            Widget::knob(6, gate_row(4), "swing4"),
            Widget::light(9, gate_row(4), "fired4").beside_knobs(),
        ],
    ),
    displays: &[
        DisplaySpec {
            name: "fired",
            label: "Fired",
            description: "Flashes on each trigger.",
            kind: DisplayKind::Trigger,
            range: DisplayRange::UNIT,
            text: None,
        },
        gate_light("fired2", "Fired 2", "Flashes when Gate 2 rises."),
        gate_light("fired3", "Fired 3", "Flashes when Gate 3 rises."),
        gate_light("fired4", "Fired 4", "Flashes when Gate 4 rises."),
    ],
    data: &[],
    roles: &[],
};

/// Clock's face: one ring, the phase of its cycle, locked to the
/// transport; its rate is its mode (module-faces.md, Which phase ring is
/// which).
static CLOCK_FACE: loom_core::FaceSpec = loom_core::FaceSpec {
    mode: Some("note"),
    ..crate::phase::ring_face(
        &[],
        loom_core::RingForm::One {
            output: "phase",
            words: "Cycle phase",
            from_transport: true,
            running: None,
        },
    )
};

/// Index of `note`.
const RATE: usize = CLOCK.param_index("note").unwrap();
/// Index of `width`.
const WIDTH: usize = CLOCK.param_index("width").unwrap();
/// Index of each output's swing: the main output's, then gates 2 to 4.
const SWINGS: [usize; GATES] = [
    CLOCK.param_index("swing").unwrap(),
    CLOCK.param_index("swing2").unwrap(),
    CLOCK.param_index("swing3").unwrap(),
    CLOCK.param_index("swing4").unwrap(),
];
/// Index of the ratio of gates 2 to 4.
const RATIOS: [usize; GATES - 1] = [
    CLOCK.param_index("ratio2").unwrap(),
    CLOCK.param_index("ratio3").unwrap(),
    CLOCK.param_index("ratio4").unwrap(),
];
/// Every gate output: the main one, then gates 2 to 4.
const GATES: usize = 4;

/// The length of one cycle of rate `index`, in quarter notes.
///
/// Bar rates follow the time signature; note rates do not, so 1/4 is one
/// quarter note in any metre, whatever the beat is. Dotted is 3/2 of straight, triplet 2/3.
pub(crate) fn rate_beats(index: usize, quarters_per_bar: f64) -> f64 {
    let straight = match index / 3 {
        0 => 4.0 * quarters_per_bar,
        1 => 2.0 * quarters_per_bar,
        2 => quarters_per_bar,
        3 => 2.0,
        4 => 1.0,
        5 => 0.5,
        6 => 0.25,
        _ => 0.125,
    };
    match index % 3 {
        0 => straight,
        1 => straight * 1.5,
        _ => straight * 2.0 / 3.0,
    }
}

/// The length of rate `index` in seconds, at `tempo` quarter notes per minute: from
/// the tempo and not from how fast the position moves, which is 0 while the
/// transport is stopped, so a length still holds then.
pub(crate) fn rate_seconds(index: usize, tempo: f64, quarters_per_bar: f64) -> f64 {
    rate_beats(index, quarters_per_bar) * 60.0 / tempo
}

/// A rate parameter value as an index into [`NOTE_LENGTHS`]. NaN gives 0.
pub(crate) fn rate_index(value: f32) -> usize {
    (value.round().max(0.0) as usize).min(NOTE_LENGTHS.len() - 1)
}

/// A ratio parameter value as an index into [`RATIO_NAMES`]. NaN gives 0.
pub(crate) fn ratio_index(value: f32) -> usize {
    (value.round().max(0.0) as usize).min(RATIO_NAMES.len() - 1)
}

/// The length of a cycle at ratio `index` to a rate cycle `beats` long:
/// "3 times" is a third as long, "1/3" three times as long, and "Same"
/// leaves it as it is, bit for bit.
pub(crate) fn ratio_beats(index: usize, beats: f64) -> f64 {
    match index.cmp(&SAME) {
        std::cmp::Ordering::Less => beats * (16 - index) as f64,
        std::cmp::Ordering::Equal => beats,
        std::cmp::Ordering::Greater => beats / (index - SAME + 1) as f64,
    }
}

/// A swing parameter value inside its range, as a share. NaN gives even.
fn held_swing(value: f32) -> f32 {
    if value.is_nan() {
        SWING_MIN
    } else {
        value.clamp(SWING_MIN, SWING_MAX)
    }
}

/// The running state of one gate output.
#[derive(Clone)]
struct Output {
    /// The rate and ratio the last frame used. A change re-arms the wrap
    /// detector and reads the swing again.
    active: (usize, usize),
    /// The pair the held swing belongs to; `None` reads it again.
    pair: Option<i64>,
    /// The swing held for this pair, as a share.
    swing: f32,
    wrap: WrapDetector,
    /// The gate's level on the last frame.
    gate: bool,
    /// Whether the light's event (the trigger, or this gate's rise) came
    /// since the light last read it.
    fired: TriggerFlag,
}

impl Output {
    fn new() -> Self {
        Self {
            active: (QUARTER, SAME),
            pair: None,
            swing: SWING_MIN,
            wrap: WrapDetector::new(),
            gate: false,
            fired: TriggerFlag::default(),
        }
    }

    /// Starts afresh: the next playing frame fires only at exactly 0, and
    /// the swing is read again.
    fn rearm(&mut self) {
        self.wrap.reset();
        self.pair = None;
    }
}

/// State for `loom.clock.clock`.
///
/// The phases need no state: they come from the transport. The state is for
/// the triggers and gates, which must know the previous frame, and for the
/// swing each output holds for a pair.
#[derive(Clone)]
struct Clock {
    rate: usize,
    width: f32,
    /// Each output's swing parameter, as a share.
    swings: [f32; GATES],
    /// Each output's ratio; the main output's is always "Same".
    ratios: [usize; GATES],
    outputs: [Output; GATES],
}

impl Clock {
    fn new() -> Self {
        Self {
            rate: QUARTER,
            width: 0.5,
            swings: [SWING_MIN; GATES],
            ratios: [SAME; GATES],
            outputs: [Output::new(), Output::new(), Output::new(), Output::new()],
        }
    }
}

impl Module for Clock {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        loom_core::copy_state(self, other)
    }

    fn process(&mut self, ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let transport = ctx.transport();
        let playing = transport.playing();
        let quarters_per_bar = transport.quarters_per_bar();
        // A jump, or a stopped transport, starts the wrap rule afresh: the
        // next playing frame fires only when it is exactly on a cycle start.
        // So a reset fires once on bar 1 (rule 8), and starting again after
        // a stop does not fire a trigger or raise a gate halfway through a
        // cycle. Each output reads its swing again.
        if transport.jumped() || !playing {
            for output in &mut self.outputs {
                output.rearm();
            }
        }
        let (rate_mod, width_mod) = (io.param(RATE), io.param(WIDTH));
        let swing_mods = SWINGS.map(|index| io.param(index));
        let ratio_mods = RATIOS.map(|index| io.param(index));
        let ([], [phase_out, trigger_out, gate_out, gate2_out, gate3_out, gate4_out]) = io.split::<0, 6>();
        let gates = [gate_out, gate2_out, gate3_out, gate4_out];
        for i in 0..phase_out.len() {
            // A modulated value counts for this frame only.
            let rate = rate_mod.map_or(i, self.rate, rate_index);
            let width = width_mod.at_or(i, self.width).clamp(0.01, 0.99);
            let rate_beats = rate_beats(rate, quarters_per_bar);
            for (n, output) in self.outputs.iter_mut().enumerate() {
                let ratio = match n {
                    0 => SAME,
                    _ => ratio_mods[n - 1].map_or(i, self.ratios[n], ratio_index),
                };
                if (rate, ratio) != output.active {
                    // A new rate or ratio moves the phase at once. Re-arm,
                    // so the move itself never fires or raises a gate.
                    output.active = (rate, ratio);
                    output.rearm();
                }
                let beats = ratio_beats(ratio, rate_beats);
                let place = transport.swing_at(i, beats);
                if output.pair != Some(place.pair()) {
                    // The first frame of a pair, or after a re-arm: read the
                    // swing and hold it for the pair.
                    output.swing = held_swing(swing_mods[n].at_or(i, self.swings[n]));
                    output.pair = Some(place.pair());
                }
                let phase = if output.swing == SWING_MIN {
                    // Even: the rate phase itself, bit for bit.
                    transport.phase_at(i, beats)
                } else {
                    place.phase(f64::from(output.swing))
                };
                let fired = playing && output.wrap.wrapped(phase);
                // Rises only on a wrap; falls once the phase reaches the
                // width, at any time, and on every stopped frame: a stop is
                // a note-off, so the next start rises again.
                let gate = playing && (fired || (output.gate && phase < width));
                if n == 0 {
                    output.fired.record(fired);
                    phase_out[i] = phase;
                    trigger_out[i] = trigger(fired);
                } else {
                    output.fired.record(gate && !output.gate);
                }
                output.gate = gate;
                gates[n][i] = if gate { 1.0 } else { 0.0 };
                if !playing {
                    // While stopped, the swing follows its knob on every
                    // frame, so the frames do not depend on the block size,
                    // and the first frame after a start reads it again.
                    output.pair = None;
                }
            }
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        match index {
            RATE => self.rate = rate_index(value),
            WIDTH => self.width = value,
            _ => {
                if let Some(n) = SWINGS.iter().position(|&swing| swing == index) {
                    self.swings[n] = value;
                } else if let Some(n) = RATIOS.iter().position(|&ratio| ratio == index) {
                    self.ratios[n + 1] = ratio_index(value);
                }
            }
        }
    }

    fn displays(&self, values: &mut [f32]) {
        for (value, output) in values.iter_mut().zip(&self.outputs) {
            *value = output.fired.take();
        }
    }

    fn reset(&mut self) {
        for output in &mut self.outputs {
            output.rearm();
            output.gate = false;
            output.fired.clear();
        }
    }
}

#[cfg(test)]
mod tests;
