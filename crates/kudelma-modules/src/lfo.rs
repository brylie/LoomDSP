//! The LFO (MT-MOD-01, FR-LIB-01).
//!
//! Spec: `docs/design/p1-modules.md`, LFO, and `docs/design/wavetables.md`,
//! The LFO's Wavetable shape.
//!
//! The `table` slot holds built-in tables only, until each audio file can
//! state its rights (module-data.md, Built-in tables only).

use crate::clock::{NOTE_LENGTHS, rate_beats, rate_index};
use crate::symbols::{SYMBOL_AMOUNT, SYMBOL_OFFSET, SYMBOL_POSITION, SYMBOL_RATE, SYMBOL_SKEW};
use kudelma_core::signal::{EdgeDetector, pitch};
use kudelma_core::{
    BufferSpec, Channels, DataDefault, DataKind, DataSlotSpec, DisplayKind, DisplayRange, DisplaySpec, Module,
    ModuleConfig, ModuleDescriptor, ModuleRole, Panel, ParamOptions, ParamSpec, PortDefault, PortIo, PortSpec,
    ProcessContext, SignalType, Widget, data_index, display_index, input_index, param_index,
};
use kudelma_core::{
    Builtin, FaceDraw, FaceKind, FaceSpec, FillsRole, Handle, PanelRead, SlotData, WaveCapture, WaveCycle,
    WaveformDraw, roles, seconds_text,
};
use kudelma_dsp::oscillator::{SlowWave, skew_corner, skew_phase};
use kudelma_dsp::phase::{LAST, Phasor};
use kudelma_dsp::wavetable::reader::Reader;
use kudelma_rt::Smoothed;

/// `core.mod.lfo`: a slow periodic signal, at its own rate, over minutes to
/// days, or a note length at the tempo.
pub static LFO: ModuleDescriptor = ModuleDescriptor {
    id: "core.mod.lfo",
    version: 1,
    name: "LFO",
    category: "Modulation source",
    family: kudelma_core::Family::Modulation,
    description: "A slow wave, from 50 a second to one in 7 days, or a note length at the tempo, or driven by a phase cable. \
                  Its Wavetable shape reads a table from its list, with Position choosing the frame.",
    inputs: INPUTS,
    outputs: OUTPUTS,
    params: &[
        RATE_MODE_PARAM,
        RATE_PARAM,
        TIME_PARAM,
        NOTE_PARAM,
        CYCLES_PARAM,
        START_PARAM,
        SHAPE_PARAM,
        AMOUNT_PARAM,
        OFFSET_PARAM,
        POSITION_PARAM,
        SKEW_PARAM,
    ],
    role: ModuleRole::Dsp(|config| Box::new(Lfo::new(config))),
    panel: Panel::new(20, 12, WIDGETS),
    displays: &[
        DisplaySpec {
            name: "read_position",
            label: "Read position",
            description: "The frame of the table read now, from 0 to 1, with modulation, on the Wavetable shape.",
            kind: DisplayKind::Level,
            range: DisplayRange {
                min: 0.0,
                max: 1.0,
                unit: "",
                format: kudelma_core::DisplayFormat::Number { decimals: 2 },
            },
            text: None,
        },
        DisplaySpec {
            name: "phase_now",
            label: "Phase now",
            description: "Where the wave is in its cycle now, from 0 to 1: the dot on the face.",
            kind: DisplayKind::Level,
            range: DisplayRange::UNIT,
            text: None,
        },
    ],
    data: &[DataSlotSpec {
        name: "table",
        label: "Table",
        description: "The wavetable the Wavetable shape reads: a built-in table, Basic by default.",
        kind: DataKind::Buffer(BufferSpec {
            channels: 1,
            max_seconds: 1.0,
            frame_length: Some(kudelma_core::WAVETABLE_FRAME),
            wavetable: true,
            files: false,
        }),
        saved: true,
        default: DataDefault::Builtin(kudelma_core::Builtin::Basic),
        shown_when: None,
    }
    .shown_when("shape", &[WAVETABLE_SHAPE])],
    roles: &[FillsRole::of(&roles::MODULATOR)],
};

/// The inputs.
const INPUTS: &[PortSpec] = &[
    PortSpec {
        name: "phase",
        label: "Phase",
        signal: SignalType::Phase,
        description: "The phase to follow. A cable here drives the LFO in every mode. To follow another clock, patch it into Clock to Phase, and its Phase here. \
                      With nothing patched, the LFO's own phase, by Rate mode. \
                      For a different phase per voice, take an LFO's Phase through Phase Shift, with \
                      Voice Spread on its Offset.",
        default: PortDefault::OwnPhase,
        range: kudelma_core::PortRange::Signal,
        channels: Channels::Downmix,
    },
    PortSpec {
        name: "reset",
        label: "Reset",
        signal: SignalType::Gate,
        description: "A rising gate restarts the wave: from Start in Hertz and Time, and from phase 0 while the LFO follows the tempo or a cable. Then only its own copy restarts, and it goes on at the same speed.",
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::Downmix,
    },
];

/// The outputs.
const OUTPUTS: &[PortSpec] = &[
    PortSpec {
        name: "out",
        label: "Out",
        signal: SignalType::Modulation,
        description: "The wave, from -1 to 1.",
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::PerChannel,
    },
    PortSpec {
        name: "out90",
        label: "Out +90°",
        signal: SignalType::Modulation,
        description: "The same wave a quarter cycle ahead. With Out on an XY scope, a sine draws a circle.",
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::PerChannel,
    },
    PortSpec {
        name: "out180",
        label: "Out +180°",
        signal: SignalType::Modulation,
        description: "Out half a cycle later. The same as Out inverted while Skew is 0, for the sine, the triangle, and the square.",
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::PerChannel,
    },
    PortSpec {
        name: "out270",
        label: "Out +270°",
        signal: SignalType::Modulation,
        description: "The same wave three quarters of a cycle ahead. With Out, Out +90°, and Out +180° it gives four evenly spaced \
                      copies, for a four-voice chorus.",
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::PerChannel,
    },
    PortSpec {
        name: "phase",
        label: "Phase",
        signal: SignalType::Phase,
        description: "The phase, from 0 to 1, that the wave is using.",
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::PerChannel,
    },
];

/// `rate_mode`: how the wave's speed is set.
const RATE_MODE_PARAM: ParamSpec = ParamSpec {
    name: "rate_mode",
    label: "Rate mode",
    description: "How the wave's speed is set while the phase input has no cable: waves a second, the time one wave lasts, or a note length at the tempo.",
    min: 0.0,
    max: 2.0,
    default: 0.0,
    unit: "",
    options: ParamOptions::DEFAULT,
}
.integer()
.choices(&["Hertz", "Time", "Notes"])
.unplugged(
    "phase",
    &["runs at its own rate", "runs over its own time", "follows the tempo"],
    &["rate", "time", "note", "start"],
);

/// `start`: where in its cycle a wave of its own begins. It is read when the
/// wave begins and never moves one that runs.
const START_PARAM: ParamSpec = ParamSpec {
    name: "start",
    label: "Start",
    description: "Where in its cycle the wave begins: when the patch opens, and at a reset. Turning it does not move a wave that runs.",
    min: 0.0,
    max: 1.0,
    default: 0.0,
    unit: "",
    options: ParamOptions::DEFAULT,
}
.percent()
.set_to_now("phase_now")
.shown_when("rate_mode", OWN);

/// The choices of `rate_mode` that show each control.
const HERTZ: &[u32] = &[0];
/// The wave lasts a time, from a minute to days.
const TIME: &[u32] = &[1];
/// The wave runs by itself.
const OWN: &[u32] = &[0, 1];
/// The wave follows the transport.
const NOTES: &[u32] = &[2];

/// `rate`: the rate in Hertz.
const RATE_PARAM: ParamSpec = ParamSpec {
    name: "rate",
    label: "Rate",
    description: "How many waves a second. An assignment on it speeds the wave up and slows it down.",
    min: 0.01,
    max: 50.0,
    default: 1.0,
    unit: "Hz",
    options: ParamOptions::DEFAULT,
}
.logarithmic()
.smooth(0.005)
.shown_when("rate_mode", HERTZ);

/// `time`: how long one wave lasts. It is not smoothed: a new time changes
/// how fast the phase moves, never where it is, so nothing jumps.
const TIME_PARAM: ParamSpec = ParamSpec {
    name: "time",
    label: "Time",
    description: "How long one wave lasts, from a minute to 7 days. When the patch opens, the wave begins at Start.",
    min: 60.0,
    max: 604_800.0,
    default: 600.0,
    unit: "s",
    options: ParamOptions::DEFAULT,
}
.logarithmic()
.shown_when("rate_mode", TIME);

/// `note`: how long `cycles` waves last, at the tempo.
const NOTE_PARAM: ParamSpec = ParamSpec {
    name: "note",
    label: "Note length",
    description: "How long the wave lasts, as a note at the tempo. Cycles fits more waves into it.",
    min: 0.0,
    max: (NOTE_LENGTHS.len() - 1) as f32,
    default: ONE_BAR,
    unit: "",
    options: ParamOptions::DEFAULT,
}
.integer()
.choices(NOTE_LENGTHS)
.shown_when("rate_mode", NOTES);

/// The place of "1 bar" in [`NOTE_LENGTHS`].
const ONE_BAR: f32 = 6.0;

/// `cycles`: waves per note length, or per cycle of the phase input.
const CYCLES_PARAM: ParamSpec = ParamSpec {
    name: "cycles",
    label: "Cycles",
    description: "How many waves fit in one note length, or in one cycle of the phase input with a cable in it.",
    min: 1.0,
    max: 16.0,
    default: 1.0,
    unit: "",
    options: ParamOptions::DEFAULT,
}
.integer()
.shown_when("rate_mode", NOTES);

/// `shape`: the wave, of six.
const SHAPE_PARAM: ParamSpec = ParamSpec {
    name: "shape",
    label: "Shape",
    description: "The wave: sine, triangle, ramp up, ramp down, square, or the table, read at Position.",
    min: 0.0,
    max: 5.0,
    default: 0.0,
    unit: "",
    options: ParamOptions::DEFAULT,
}
.integer()
.choices(&["Sine", "Triangle", "Ramp up", "Ramp down", "Square", "Wavetable"]);

/// `amount`: how much of the wave the outputs give.
const AMOUNT_PARAM: ParamSpec = ParamSpec {
    name: "amount",
    label: "Amount",
    description: "How much of the wave the four wave outputs give. Below 0 turns it upside down; 0 leaves a flat line at Offset.",
    min: -1.0,
    max: 1.0,
    default: 1.0,
    unit: "",
    options: ParamOptions::DEFAULT,
}
.signed()
.smooth(0.005);

/// `offset`: added after Amount.
const OFFSET_PARAM: ParamSpec = ParamSpec {
    name: "offset",
    label: "Offset",
    description: "Added to the four wave outputs after Amount. Amount 0.5 and Offset 0.5 give a wave from 0 to 1. Nothing is clipped.",
    min: -1.0,
    max: 1.0,
    default: 0.0,
    unit: "",
    options: ParamOptions::DEFAULT,
}
.signed()
.smooth(0.005);

/// `skew`: where the wave's peak falls in its cycle.
const SKEW_PARAM: ParamSpec = ParamSpec {
    name: "skew",
    label: "Skew",
    description: "Where the peak falls in the cycle. 0 is even; below 0 the wave rises faster and falls slower, above 0 the reverse. \
                  A triangle becomes a ramp at the ends, and a square becomes a pulse of another width. \
                  At fast rates the ends are held back a little, so the steep side stays a slope.",
    min: -1.0,
    max: 1.0,
    default: 0.0,
    unit: "",
    options: ParamOptions::DEFAULT,
}
.percent()
.signed()
.smooth(0.005);

/// The shortest time the shorter part of a skewed cycle lasts, in seconds:
/// its length at a skew of 95% at the top rate, 50 Hz. A shorter edge would
/// click (p1-modules.md, LFO, Skew).
const SKEW_EDGE: f64 = 0.0005;

/// The largest skew while a phase drives the LFO, which knows no rate then:
/// the limit at the top rate.
const SKEW_DRIVEN: f64 = 0.95;

/// The largest skew at a free rate in Hz, so the shorter part of the cycle
/// lasts at least [`SKEW_EDGE`]: 95% at 50 Hz, 99.9% at 1 Hz.
fn skew_limit(rate: f64) -> f64 {
    let rate = if rate.is_finite() { rate.abs() } else { 0.0 };
    (1.0 - 2.0 * SKEW_EDGE * rate).max(0.0)
}

/// The shape of the LFO that reads its table.
const WAVETABLE_SHAPE: u32 = 5;

/// `position`: which frame of the table plays, on the Wavetable shape only.
const POSITION_PARAM: ParamSpec = ParamSpec {
    name: "position",
    label: "Position",
    description: "Which wave of the table plays: 0 is the first, 1 the last, and between them two neighbours are mixed.",
    min: 0.0,
    max: 1.0,
    default: 0.0,
    unit: "",
    options: ParamOptions::DEFAULT,
}
.smooth(0.005)
.shown_when("shape", &[WAVETABLE_SHAPE]);

/// The panel: the waveform face across the top, then what is set: Rate mode,
/// Note length in Notes only, and Shape; then what is played: how fast, as
/// Rate, Time, or Cycles, then Amount, Offset, Skew, and Position on the
/// Wavetable shape only (module-faces.md, The Waveform face).
const WIDGETS: &[Widget] = &[
    Widget::face(0, 0, 20, 6, &LFO_FACE),
    Widget::select(0, 6, "rate_mode").wide(5),
    Widget::select(5, 6, "note").wide(7),
    // 8 units wide, so "Ramp down" is not cut beside its icon.
    Widget::select(12, 6, "shape").wide(8),
    // One of these shows, by the rate mode (ADR-0030), so the knobs beside
    // it keep their places. It is 6 units wide, so "23 h 59 min" is not cut
    // and the row fills the panel on the Wavetable shape, and Skew 4, so
    // "+100%" keeps its unit (designer, 2026-12-21).
    Widget::symbol(0, 9, "rate", SYMBOL_RATE).wide(6),
    Widget::symbol(0, 9, "time", SYMBOL_RATE).wide(6),
    Widget::symbol(0, 9, "cycles", SYMBOL_RATE).wide(6),
    Widget::symbol(6, 9, "amount", SYMBOL_AMOUNT),
    Widget::symbol(9, 9, "offset", SYMBOL_OFFSET),
    Widget::symbol(12, 9, "skew", SYMBOL_SKEW).wide(4),
    Widget::symbol(16, 9, "position", SYMBOL_POSITION).wide(4),
];

/// The LFO's face: one cycle of what Out sends, in its real range, with
/// handles for Offset, Amount, and Skew, and a dot at the phase now
/// (module-faces.md, The Waveform face).
static LFO_FACE: FaceSpec = FaceSpec {
    kind: FaceKind::Waveform,
    handles: &[Handle::level("offset"), Handle::level("amount"), Handle::along("skew")],
    reads: &["phase_now"],
    mode: Some("shape"),
    draws: FaceDraw::Waveform(WaveformDraw {
        wave: WaveCycle::Params(lfo_cycle),
        handle: lfo_handle,
        start: lfo_start,
        range: [-1.0, 1.0],
        phase: Some("phase_now"),
        out: None,
        notes: None,
        row: has_words,
        words: Some(table_text),
        words_left: false,
        under: None,
        tick: None,
        note: None,
        place: Some(place_text),
        said: &["rate", "time", "note", "cycles", "amount", "offset", "skew"],
        capture: Some(WaveCapture {
            input: "phase",
            phase: "phase",
            out: "out",
        }),
        stack: None,
    }),
};

/// The parameter `index` at `params`, or its default.
fn param_at(params: &[f32], index: usize) -> f32 {
    params.get(index).copied().unwrap_or(LFO.params[index].default)
}

/// The corner of the skew the face draws at `params`, as the engine bends
/// it with no cable: by how fast it runs, or at 95% in Notes.
fn face_corner(params: &[f32]) -> f64 {
    let at = |index| param_at(params, index);
    let limit = match RateMode::of(at(Lfo::RATE_MODE)) {
        RateMode::Hertz => skew_limit(f64::from(at(Lfo::RATE))),
        RateMode::Time => skew_limit(time_hz(at(Lfo::TIME))),
        RateMode::Notes => SKEW_DRIVEN,
    };
    skew_corner(at(Lfo::SKEW), limit)
}

/// The shape at `params`, from 0 to 5.
fn shape_at(params: &[f32]) -> u8 {
    param_at(params, Lfo::SHAPE).round().clamp(0.0, WAVETABLE_SHAPE as f32) as u8
}

/// The phase at the face's left edge: 0.5 for the ramps, drawn from their
/// jump, so one whole rise or fall spans the face and Skew's handle starts
/// in its middle; 0 for the other shapes.
fn lfo_start(params: &[f32]) -> f32 {
    if matches!(shape_at(params), 2 | 3) { 0.5 } else { 0.0 }
}

/// What Out sends at `t`, from 0 to 1 across the face, at `params`, with
/// Amount, Offset, and Skew, from the phase [`lfo_start`]. The Wavetable
/// shape reads the table in `data` at Position ([`picture`]), so it shows at
/// once in every rate mode, however slow the wave.
fn lfo_cycle(params: &[f32], data: &[SlotData], t: f32) -> f32 {
    let shape = shape_at(params);
    let (amount, offset) = (param_at(params, Lfo::AMOUNT), param_at(params, Lfo::OFFSET));
    let p = (f64::from(t.clamp(0.0, 1.0 - 1e-6)) + f64::from(lfo_start(params))).fract();
    let corner = face_corner(params);
    let wave = if u32::from(shape) == WAVETABLE_SHAPE {
        let at = skew_phase(p, 0.0, corner);
        picture::at(table_in(data), at, param_at(params, Lfo::POSITION))
    } else {
        Lfo::wave(shape, p, corner)
    };
    amount * wave + offset
}

/// The table the LFO's slot holds: Basic where it names none.
fn table_in(data: &[SlotData]) -> Builtin {
    match data.get(Lfo::TABLE) {
        Some(SlotData::Builtin(table)) => *table,
        _ => Builtin::Basic,
    }
}

/// Where the face's handle `n` stands at `params`: Offset on the centre line
/// at the left, Amount on the top line at the right, and Skew on the bent
/// cycle's half-way point: the peak of a sine or triangle, the falling edge
/// of a square, a ramp's zero crossing.
fn lfo_handle(params: &[f32], n: usize) -> [f32; 2] {
    let (amount, offset) = (param_at(params, Lfo::AMOUNT), param_at(params, Lfo::OFFSET));
    match n {
        0 => [0.0, offset],
        1 => [1.0, offset + amount],
        _ => {
            let shape = shape_at(params);
            let start = if u32::from(shape) == WAVETABLE_SHAPE {
                0.0
            } else {
                Lfo::slow(shape).rise_start()
            };
            let x = (start + face_corner(params) - f64::from(lfo_start(params))).rem_euclid(1.0) as f32;
            let y = match shape {
                0 | 1 | 4 => offset + amount,
                _ => offset,
            };
            [x, y]
        }
    }
}

/// The words on the face on the Wavetable shape: the table, and the two
/// frames Position mixes, by name for Basic and by number for the
/// others: `Basic · triangle → ramp`, `Harmonics · 24 → 25`. On a frame it
/// names that one alone.
fn table_text(read: &PanelRead<'_>) -> String {
    if u32::from(shape_at(read.params)) != WAVETABLE_SHAPE {
        return String::new();
    }
    let table = table_in(read.data);
    // The set position: the face's words change on an edit, not as
    // modulation moves the frame.
    let at = param_at(read.params, Lfo::POSITION).clamp(0.0, 1.0);
    let last = table.frames() - 1;
    let place = f64::from(at) * last as f64;
    let (from, to) = (place.floor() as usize, (place.ceil() as usize).min(last));
    let frame = |j: usize| match table {
        Builtin::Basic => ["sine", "triangle", "ramp", "square"][j].to_string(),
        _ => (j + 1).to_string(),
    };
    if from == to {
        format!("{} · {}", table.name(), frame(from))
    } else {
        format!("{} · {} → {}", table.name(), frame(from), frame(to))
    }
}

/// Whether the face has words to say under the wave: how far in it is, in
/// Time, or its table, on the Wavetable shape. The other settings, the
/// defaults among them, leave the wave the whole height.
fn has_words(params: &[f32]) -> bool {
    RateMode::of(param_at(params, Lfo::RATE_MODE)) == RateMode::Time || u32::from(shape_at(params)) == WAVETABLE_SHAPE
}

/// Where a wave in Time is now: `1 h 12 min into 3 h`, since its dot moves
/// too slowly to see. While a cable in Phase sets the place, and Time does
/// not, it says so. Empty in Hertz and Notes.
fn place_text(read: &PanelRead<'_>) -> String {
    if RateMode::of(param_at(read.params, Lfo::RATE_MODE)) != RateMode::Time {
        return String::new();
    }
    if read.inputs_cabled >> Lfo::PHASE_IN & 1 == 1 {
        return "Place from the Phase input".to_string();
    }
    let time = f64::from(param_at(read.params, Lfo::TIME));
    let phase = f64::from(read.displays.get(Lfo::PHASE_NOW).copied().unwrap_or(0.0));
    format!("{} into {}", elapsed_text(phase * time), seconds_text(time, None))
}

/// A time gone by, rounded down so it never says more than has passed: in
/// whole seconds below an hour, so the words change at most once a second,
/// in whole minutes below a day, and in whole hours from there.
fn elapsed_text(seconds: f64) -> String {
    let unit = match seconds {
        s if s < 3_600.0 => 1.0,
        s if s < 86_400.0 => 60.0,
        _ => 3_600.0,
    };
    let whole = (seconds / unit).floor().max(0.0) * unit;
    if whole < 60.0 {
        format!("{whole} s")
    } else {
        seconds_text(whole, None)
    }
}

mod picture;

#[cfg(test)]
mod face_tests;

/// How the speed is set while nothing is patched into `phase`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RateMode {
    /// At `rate`, in waves a second.
    Hertz,
    /// One wave over `time`.
    Time,
    /// `cycles` waves over `note`, locked to the transport.
    Notes,
}

impl RateMode {
    /// The mode at a `rate_mode` value. NaN gives Hertz.
    fn of(value: f32) -> Self {
        match value {
            v if v >= 1.5 => Self::Notes,
            v if v >= 0.5 => Self::Time,
            _ => Self::Hertz,
        }
    }
}

/// Waves a second of one that lasts `time` seconds, in `f64`: an `f32` rate
/// would drift by an eighth of a second in a wave of 7 days. A time below
/// one second, or not a number, counts as one second.
fn time_hz(time: f32) -> f64 {
    1.0 / f64::from(time).max(1.0)
}

/// Where the LFO takes its phase from on a frame (ADR-0066).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Source {
    /// Its own free phase.
    Own,
    /// The transport, in Notes with no cable, at this place in
    /// [`NOTE_LENGTHS`].
    Note(usize),
    /// A cable in `phase`, in every mode.
    Cable,
}

#[derive(Clone)]
struct Lfo {
    sample_rate: f64,
    mode: RateMode,
    /// How long one wave lasts in Time, in seconds.
    time: f32,
    /// The place of the note length in [`NOTE_LENGTHS`].
    note: usize,
    cycles: f64,
    shape: u8,
    /// The rate in pitch units, so a glide spends equal time per octave, as the
    /// engine's does when the rate is modulated (modulation spec, rule 7).
    rate: Smoothed,
    /// The knob's exact rate. A settled LFO runs at this, not at a value that
    /// went through pitch and back, so depth 0 adds nothing (rule 9).
    rate_hz: f32,
    /// How much of the wave the four wave outputs give.
    amount: Smoothed,
    /// Added to the four wave outputs after `amount`.
    offset: Smoothed,
    /// Where the peak falls, from -1 to 1.
    skew: Smoothed,
    /// The free-running phase. While the LFO follows a phase, it holds the
    /// last phase used, so free running goes on from there (ADR-0066).
    phasor: Phasor,
    /// Rising edges on `reset`, read on every frame in every mode, so a
    /// gate held across a change of source does not restart the wave.
    reset: EdgeDetector,
    /// Where the phase came from on the last frame.
    source: Source,
    /// The followed phase's place at the last reset, where this copy's
    /// cycle starts. 0 in line with the source.
    origin: f64,
    /// One reader of the table for each wave output, each with its own
    /// level pick and ramp (wavetables.md, rule 14).
    readers: [Reader; 4],
    /// The base position, smoothed over 5 ms.
    position: Smoothed,
    /// Whether the last frame read the table. The readers start again on the
    /// frame the shape becomes Wavetable.
    reading: bool,
    /// The position read last, from 0 to 1, with modulation: the
    /// `read_position` display value. It is apart from the `position` knob's
    /// name, so a panel finds each by its own name.
    read: f32,
    /// The phase used last, from 0 to 1: the `phase_now` display value, the
    /// face's dot.
    now: f32,
    /// The rate mode of the last frame it played, with modulation; `None`
    /// before the first. Panic leaves a wave that plays in Time where it
    /// is, and one that has not played begins at `begin`.
    played: Option<RateMode>,
    /// Where in its cycle a wave of its own begins, from 0 to 1.
    begin: f32,
}

impl Lfo {
    const RATE_MODE: usize = param_index!(LFO, "rate_mode");
    const RATE: usize = param_index!(LFO, "rate");
    const TIME: usize = param_index!(LFO, "time");
    const NOTE: usize = param_index!(LFO, "note");
    const CYCLES: usize = param_index!(LFO, "cycles");
    const START: usize = param_index!(LFO, "start");
    const SHAPE: usize = param_index!(LFO, "shape");
    const AMOUNT: usize = param_index!(LFO, "amount");
    const OFFSET: usize = param_index!(LFO, "offset");
    const PHASE_IN: usize = input_index!(LFO, "phase");
    const POSITION: usize = param_index!(LFO, "position");
    const SKEW: usize = param_index!(LFO, "skew");
    const TABLE: usize = data_index!(LFO, "table");
    const PHASE_NOW: usize = display_index!(LFO, "phase_now");
    /// Where each output reads the wave, ahead of the phase: `out`, `out90`,
    /// `out180`, and `out270`.
    const OFFSETS: [f64; 4] = [0.0, 0.25, 0.5, 0.75];

    /// An LFO at its defaults.
    fn new(config: &ModuleConfig) -> Self {
        let rate = &LFO.params[Self::RATE];
        let position = &LFO.params[Self::POSITION];
        Self {
            sample_rate: f64::from(config.sample_rate),
            mode: RateMode::Hertz,
            time: LFO.params[Self::TIME].default,
            note: rate_index(LFO.params[Self::NOTE].default),
            cycles: 1.0,
            shape: 0,
            rate: Smoothed::new(
                pitch::from_hz(rate.default),
                config.sample_rate,
                rate.options.smooth_seconds,
            ),
            rate_hz: rate.default,
            amount: Self::smoothed(Self::AMOUNT, config),
            offset: Self::smoothed(Self::OFFSET, config),
            skew: Self::smoothed(Self::SKEW, config),
            phasor: Phasor::new(),
            reset: EdgeDetector::new(),
            source: Source::Own,
            origin: 0.0,
            begin: LFO.params[Self::START].default,
            readers: std::array::from_fn(|_| Reader::new(config.sample_rate)),
            position: Smoothed::new(position.default, config.sample_rate, position.options.smooth_seconds),
            reading: false,
            read: position.default,
            now: 0.0,
            played: None,
        }
    }

    /// A smoother for the level parameter at `index`, at its default.
    fn smoothed(index: usize, config: &ModuleConfig) -> Smoothed {
        let spec = &LFO.params[index];
        Smoothed::new(spec.default, config.sample_rate, spec.options.smooth_seconds)
    }

    /// The slow wave of shape `shape`, 0 to 4.
    #[inline]
    fn slow(shape: u8) -> SlowWave {
        match shape {
            0 => SlowWave::Sine,
            1 => SlowWave::Triangle,
            2 => SlowWave::RampUp,
            3 => SlowWave::RampDown,
            _ => SlowWave::Square,
        }
    }

    /// The wave at phase `p` in `[0, 1)`, bent so its half-way point falls
    /// at `corner` ([`skew_corner`]).
    #[inline]
    fn wave(shape: u8, p: f64, corner: f64) -> f32 {
        Self::slow(shape).skewed(p, corner)
    }
}

impl Module for Lfo {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let (mode_mod, rate_mod, time_mod, note_mod, cycles_mod, shape_mod) = (
            io.param(Self::RATE_MODE),
            io.param(Self::RATE),
            io.param(Self::TIME),
            io.param(Self::NOTE),
            io.param(Self::CYCLES),
            io.param(Self::SHAPE),
        );
        let (amount_mod, offset_mod, skew_mod) = (io.param(Self::AMOUNT), io.param(Self::OFFSET), io.param(Self::SKEW));
        // A cable in `phase` drives the LFO in every mode (ADR-0066). A
        // voice past a narrower cable counts as unplugged.
        let cabled = !io.uses_default(Self::PHASE_IN);
        let transport = ctx.transport();
        let quarters = transport.quarters_per_bar();
        // A return to bar 1 or a new time signature starts the bar afresh, so
        // an LFO that follows it is in line with it again.
        if matches!(self.source, Source::Note(_)) && transport.jumped() {
            self.origin = 0.0;
        }
        let position_mod = io.param(Self::POSITION);
        let begin_mod = io.param(Self::START);
        let table = io.wavetable(Self::TABLE);
        let ([phase_in, reset_in], [out, out90, out180, out270, phase_out]) = io.split::<2, 5>();
        for i in 0..out.len() {
            let reset = self.reset.rising(reset_in[i]);
            // Modulated values count for this frame only, so removing an
            // assignment returns to the base value in the field.
            let mode = mode_mod.map_or(i, self.mode, RateMode::of);
            let cycles = cycles_mod.map_or(i, self.cycles, |v| f64::from(v.round().max(1.0)));
            let shape = shape_mod
                .map_or(i, self.shape, |v| v.round().max(0.0) as u8)
                .min(WAVETABLE_SHAPE as u8);
            let gliding = self.rate.tick();
            let base = if self.rate.current() == self.rate.target() {
                self.rate_hz
            } else {
                pitch::to_hz(gliding)
            };
            let rate = f64::from(rate_mod.at_or(i, base));
            let amount = amount_mod.at_or(i, self.amount.tick());
            let offset = offset_mod.at_or(i, self.offset.tick());
            let skew = skew_mod.at_or(i, self.skew.tick());
            // How fast its own phase runs, in waves a second.
            let own_hz = match mode {
                RateMode::Time => time_hz(time_mod.at_or(i, self.time)),
                _ => rate,
            };
            let source = match mode {
                _ if cabled => Source::Cable,
                RateMode::Notes => Source::Note(note_mod.map_or(i, self.note, rate_index)),
                _ => Source::Own,
            };
            if source != self.source {
                self.source = source;
                self.origin = 0.0;
            }
            let driven = source != Source::Own;
            let corner = skew_corner(skew, if driven { SKEW_DRIVEN } else { skew_limit(own_hz) });
            let p = if driven {
                // `cycles` waves per cycle of the source, from the last reset
                // on. A whole number keeps the wave continuous where the
                // source wraps.
                let phase = f64::from(match source {
                    Source::Note(note) => transport.phase_at(i, rate_beats(note, quarters)),
                    _ => phase_in[i],
                });
                if reset {
                    // Inside one cycle: a huge place would swallow every
                    // later phase in the subtraction below.
                    self.origin = if phase.is_finite() { phase - phase.floor() } else { 0.0 };
                }
                let x = (phase - self.origin) * cycles;
                let p = if x.is_finite() { x - x.floor() } else { 0.0 };
                // Free running goes on from the last phase used, with no jump.
                self.phasor.set(p);
                self.phasor.phase()
            } else {
                // The wave begins at Start, then the phase moves on. A
                // reset takes it there again, on its own frame.
                if reset || self.played.is_none() {
                    self.phasor.set(f64::from(begin_mod.at_or(i, self.begin)));
                }
                let p = self.phasor.phase();
                self.phasor.advance(own_hz / self.sample_rate);
                p
            };
            self.played = Some(mode);
            // The position glides on every shape, so it is where it would be
            // when the shape becomes Wavetable.
            let base = self.position.tick();
            let reads = shape == WAVETABLE_SHAPE as u8;
            if reads && !self.reading {
                // Off the Wavetable shape the readers rest. They start again
                // with no ramp and a first step of 0 (wavetables.md, rules
                // 11 and 14).
                self.readers.iter_mut().for_each(Reader::reset);
            }
            self.reading = reads;
            let waves: [f32; 4] = if reads {
                let position = position_mod.at_or(i, base);
                // The reader reads a position that is not a number as 0.
                self.read = if position.is_nan() {
                    0.0
                } else {
                    position.clamp(0.0, 1.0)
                };
                let mut at = 0;
                Self::OFFSETS.map(|quarter| {
                    let ahead = p + quarter;
                    let reader = &mut self.readers[at];
                    at += 1;
                    // A slot whose levels are not built yet plays nothing.
                    table.as_ref().map_or(0.0, |table| {
                        let ahead = skew_phase(ahead - ahead.floor(), 0.0, corner);
                        reader.tick(table, ahead as f32, position)
                    })
                })
            } else {
                Self::OFFSETS.map(|quarter| {
                    let ahead = p + quarter;
                    Self::wave(shape, ahead - ahead.floor(), corner)
                })
            };
            // Nothing is clamped: a cable carries any value (ADR-0007).
            let [at0, at90, at180, at270] = waves.map(|wave| amount * wave + offset);
            (out[i], out90[i], out180[i], out270[i]) = (at0, at90, at180, at270);
            // Held below 1: near the end of a wave of a day, the nearest
            // `f32` is 1 for milliseconds, which is no place in the cycle.
            let p = (p as f32).min(LAST);
            phase_out[i] = p;
            self.now = p;
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        match index {
            Self::RATE_MODE => self.mode = RateMode::of(value),
            Self::TIME => self.time = value,
            Self::NOTE => self.note = rate_index(value),
            Self::RATE => {
                self.rate.set_target(pitch::from_hz(value));
                self.rate_hz = value;
            }
            Self::CYCLES => self.cycles = f64::from(value.round().max(1.0)),
            Self::START => self.begin = value,
            Self::SHAPE => self.shape = value as u8,
            Self::AMOUNT => self.amount.set_target(value),
            Self::OFFSET => self.offset.set_target(value),
            Self::SKEW => self.skew.set_target(value),
            Self::POSITION => self.position.set_target(value),
            _ => {}
        }
    }

    fn param_glide(&self, index: usize) -> Option<f32> {
        // The rate glides in pitch. The engine glides in the knob's position,
        // which is also logarithmic, so the paths match.
        match index {
            Self::RATE => self.rate.gliding().map(pitch::to_hz),
            Self::AMOUNT => self.amount.gliding(),
            Self::OFFSET => self.offset.gliding(),
            Self::SKEW => self.skew.gliding(),
            Self::POSITION => self.position.gliding(),
            _ => None,
        }
    }

    /// Clears the module. A wave in Time that plays keeps its place, so
    /// Panic does not send a wave of a day back to its beginning: an LFO is
    /// not what makes a player press Panic (p1-modules.md, LFO).
    fn reset(&mut self) {
        if self.played != Some(RateMode::Time) {
            // The next frame begins the wave at Start.
            self.played = None;
            self.phasor.reset();
            self.now = 0.0;
        }
        self.reset.reset();
        self.source = Source::Own;
        self.origin = 0.0;
        let target = self.rate.target();
        self.rate.reset(target);
        self.amount.reset(self.amount.target());
        self.offset.reset(self.offset.target());
        self.skew.reset(self.skew.target());
        self.position.reset(self.position.target());
        self.readers.iter_mut().for_each(Reader::reset);
        self.reading = false;
        self.read = self.position.target().clamp(0.0, 1.0);
    }

    /// The position read now, from 0 to 1, with modulation, and the phase
    /// used last.
    fn displays(&self, values: &mut [f32]) {
        values[0] = self.read;
        values[1] = self.now;
    }
}

/// The modules of this set, in the order the registry lists them
/// ([`crate::MODULE_SETS`]). A new module of the set goes here, and
/// nowhere else in the crate's lists. One per line, so two new modules
/// merge (CONTRIBUTING.md, Lists Git can merge).
#[rustfmt::skip]
pub(crate) static MODULES: &[&kudelma_core::ModuleDescriptor] = &[
    &LFO,
];

#[cfg(test)]
mod skew_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod wavetable_tests;
