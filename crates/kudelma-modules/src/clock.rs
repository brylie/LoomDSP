//! Clock: a phase, trigger, and gate at a musical rate, with swing
//! (MT-CLOCK-02, FR-LIB-27). A gate at another rate comes from Clock Divide
//! or a second Clock (ADR-0081).
//!
//! Every phase is computed from the transport's absolute position, never by
//! adding a step per frame. So it stays aligned with bar 1 after a stop, a
//! tempo change, or a reset, and it is the same at any block size. Swing
//! pairs are counted from each bar line, also from the position alone
//! (`TransportInfo::swing_at`).
//! Spec: `docs/design/clock.md`, the Clock row of Modules and Clock details.
//! Background: `docs/learn/phase-and-cycles.md`, Swing.

use kudelma_core::signal::{WrapDetector, trigger};
use kudelma_core::{
    BlockFlag, Channels, DisplayKind, DisplayRange, DisplaySpec, Module, ModuleDescriptor, ModuleRole, Panel,
    ParamOptions, ParamSpec, PortDefault, PortIo, PortSpec, ProcessContext, SignalType, Widget, param_index,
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

mod quantise;
mod start_reset;

pub use quantise::QUANTISE;
pub use start_reset::START_RESET;

/// `core.clock.clock`: a phase at a musical rate, read from the transport,
/// with a trigger on each wrap, a gate for the first part of each cycle,
/// and swing.
pub static CLOCK: ModuleDescriptor = ModuleDescriptor {
    id: "core.clock.clock",
    version: 2,
    name: "Clock",
    category: "Clock",
    family: kudelma_core::Family::TimeAndRhythm,
    description: "A phase, trigger, and gate at a musical rate, locked to the transport's bar 1. For a gate at another rate, patch the trigger into Clock Divide, or add a second Clock: every Clock counts from the same bar 1.",
    inputs: &[],
    outputs: &[
        PortSpec {
            name: "phase",
            label: "Phase",
            signal: SignalType::Phase,
            description: "Rises from 0 to 1 once per note length, counted from bar 1.",
            default: PortDefault::Value(0.0),
            range: kudelma_core::PortRange::Signal,
            channels: Channels::PerChannel,
        },
        PortSpec {
            name: "trigger",
            label: "Trigger",
            signal: SignalType::Gate,
            description: "Fires once at the start of each cycle while the transport runs.",
            default: PortDefault::Value(0.0),
            range: kudelma_core::PortRange::Signal,
            channels: Channels::PerChannel,
        },
        PortSpec {
            name: "gate",
            label: "Gate",
            signal: SignalType::Gate,
            description: "High for the first part of each cycle, as long as the gate width says; it rises only at the start of a cycle.",
            default: PortDefault::Value(0.0),
            range: kudelma_core::PortRange::Signal,
            channels: Channels::PerChannel,
        },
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
            description: "How much of each cycle the gate is high.",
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
    ],
    role: ModuleRole::Dsp(|_| Box::new(Clock::new())),
    // One row of knobs under the phase ring, and the Fired lamp beside the
    // Trigger jack (clock.md, Clock details, Panel).
    panel: Panel::new(
        12,
        7,
        &[
            Widget::face(0, 0, 12, 4, &CLOCK_FACE),
            Widget::knob(0, 4, "note").captioned("Note"),
            Widget::knob(4, 4, "width"),
            Widget::knob(8, 4, "swing"),
            Widget::light(0, 0, "fired").beside("trigger"),
        ],
    ),
    displays: &[DisplaySpec {
        name: "fired",
        label: "Fired",
        description: "Flashes on each trigger.",
        kind: DisplayKind::Trigger,
        range: DisplayRange::UNIT,
        text: None,
    }],
    data: &[],
    roles: &[],
};

/// Clock's face: one ring, the phase of its cycle, locked to the
/// transport; its rate is its mode (module-faces.md, Which phase ring is
/// which).
static CLOCK_FACE: kudelma_core::FaceSpec = kudelma_core::FaceSpec {
    mode: Some("note"),
    ..crate::phase::ring_face(
        &[],
        kudelma_core::RingForm::One {
            output: "phase",
            words: "Cycle phase",
            from_transport: true,
            running: None,
            follows: None,
        },
    )
};

/// Index of `note`.
const RATE: usize = param_index!(CLOCK, "note");
/// Index of `width`.
const WIDTH: usize = param_index!(CLOCK, "width");
/// Index of `swing`.
const SWING: usize = param_index!(CLOCK, "swing");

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

/// A swing parameter value inside its range, as a share. NaN gives even.
fn held_swing(value: f32) -> f32 {
    if value.is_nan() {
        SWING_MIN
    } else {
        value.clamp(SWING_MIN, SWING_MAX)
    }
}

/// State for `core.clock.clock`.
///
/// The phase needs no state: it comes from the transport. The state is for
/// the trigger and gate, which must know the previous frame, and for the
/// swing held for a pair.
#[derive(Clone)]
struct Clock {
    rate: usize,
    width: f32,
    /// The swing parameter, as a share.
    swing_knob: f32,
    /// The rate the last frame used. A change re-arms the wrap detector and
    /// reads the swing again.
    active: usize,
    /// The pair the held swing belongs to; `None` reads it again.
    pair: Option<i64>,
    /// The swing held for this pair, as a share.
    swing: f32,
    wrap: WrapDetector,
    /// The gate's level on the last frame.
    gate: bool,
    /// Whether a trigger came since the light last read it.
    fired: BlockFlag,
}

impl Clock {
    fn new() -> Self {
        Self {
            rate: QUARTER,
            width: 0.5,
            swing_knob: SWING_MIN,
            active: QUARTER,
            pair: None,
            swing: SWING_MIN,
            wrap: WrapDetector::new(),
            gate: false,
            fired: BlockFlag::default(),
        }
    }

    /// Starts afresh: the next playing frame fires only at exactly 0, and
    /// the swing is read again.
    fn rearm(&mut self) {
        self.wrap.reset();
        self.pair = None;
    }
}

impl Module for Clock {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let transport = ctx.transport();
        let playing = transport.playing();
        let quarters_per_bar = transport.quarters_per_bar();
        // A jump, or a stopped transport, starts the wrap rule afresh: the
        // next playing frame fires only when it is exactly on a cycle start.
        // So a reset fires once on bar 1 (rule 8), and starting again after
        // a stop does not fire a trigger or raise a gate halfway through a
        // cycle. The swing is read again.
        if transport.jumped() || !playing {
            self.rearm();
        }
        let (rate_mod, width_mod, swing_mod) = (io.param(RATE), io.param(WIDTH), io.param(SWING));
        let ([], [phase_out, trigger_out, gate_out]) = io.split::<0, 3>();
        for i in 0..phase_out.len() {
            // A modulated value counts for this frame only.
            let rate = rate_mod.map_or(i, self.rate, rate_index);
            let width = width_mod.at_or(i, self.width).clamp(0.01, 0.99);
            if rate != self.active {
                // A new rate moves the phase at once. Re-arm, so the move
                // itself never fires or raises a gate.
                self.active = rate;
                self.rearm();
            }
            let beats = rate_beats(rate, quarters_per_bar);
            let place = transport.swing_at(i, beats);
            if self.pair != Some(place.pair()) {
                // The first frame of a pair, or after a re-arm: read the
                // swing and hold it for the pair.
                self.swing = held_swing(swing_mod.at_or(i, self.swing_knob));
                self.pair = Some(place.pair());
            }
            let phase = if self.swing == SWING_MIN {
                // Even: the rate phase itself, bit for bit.
                transport.phase_at(i, beats)
            } else {
                place.phase(f64::from(self.swing))
            };
            let fired = playing && self.wrap.wrapped(phase);
            // Rises only on a wrap; falls once the phase reaches the width,
            // at any time, and on every stopped frame: a stop is a note-off,
            // so the next start rises again.
            let gate = playing && (fired || (self.gate && phase < width));
            self.fired.record(fired);
            self.gate = gate;
            phase_out[i] = phase;
            trigger_out[i] = trigger(fired);
            gate_out[i] = if gate { 1.0 } else { 0.0 };
            if !playing {
                // While stopped, the swing follows its knob on every frame,
                // so the frames do not depend on the block size, and the
                // first frame after a start reads it again.
                self.pair = None;
            }
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        match index {
            RATE => self.rate = rate_index(value),
            WIDTH => self.width = value,
            SWING => self.swing_knob = value,
            _ => {}
        }
    }

    fn displays(&self, values: &mut [f32]) {
        if let Some(value) = values.first_mut() {
            *value = self.fired.take();
        }
    }

    fn reset(&mut self) {
        self.rearm();
        self.gate = false;
        self.fired.clear();
    }
}

/// The modules of this set, in the order the registry lists them
/// ([`crate::MODULE_SETS`]). A new module of the set goes here, and
/// nowhere else in the crate's lists. One per line, so two new modules
/// merge (CONTRIBUTING.md, Lists Git can merge).
#[rustfmt::skip]
pub(crate) static MODULES: &[&kudelma_core::ModuleDescriptor] = &[
    &CLOCK,
    &QUANTISE,
    &START_RESET,
];

#[cfg(test)]
mod tests;
