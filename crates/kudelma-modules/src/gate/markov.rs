//! Melody Chain (MT-SEQ-10): plays a line in the patch scale, each note picked from
//! chances that depend on the note before. The chances start from a style,
//! published statistics of how melodies move, and notes played into it add
//! to them (`docs/design/generators.md`, Melody Chain). Background:
//! `docs/learn/markov-chains.md`.

use super::gate_output;
use super::hit_length::HitLength;
use super::step_follower::{StepFollower, StepFrame, StepSource};
use crate::pitch::{own_scale, own_scale_slot, scale_param};
use crate::rand::{Streams, seed_from, seed_param};
use kudelma_core::scale::{Scale, Tuning};
use kudelma_core::signal::{EdgeDetector, trigger};
use kudelma_core::{
    CHAIN_NOTES, ChainState, Channels, DisplayKind, DisplayRange, DisplaySpec, FaceDraw, FaceKind, FaceSpec, Module,
    ModuleDescriptor, ModuleRole, Panel, ParamOptions, ParamSpec, PortDefault, PortIo, PortSpec, ProcessContext,
    SignalType, Widget, data_index, input_index, param_index,
};
use kudelma_dsp::markov::{Chain, MAX_STATES};
use kudelma_dsp::random::Rng;
use kudelma_theory::melody::{self, Style};

/// The most steps in one phase cycle.
const MAX_STEPS: u32 = 32;

/// Cents in one unit of pitch: pitch is 0.1 per octave.
const CENTS_PER_UNIT: f64 = 12_000.0;

/// Cents in a semitone.
const SEMITONE: f64 = 100.0;

/// The furthest a learned note may be from middle C: 10 octaves either
/// way, past the ends of a piano and of MIDI notes.
const MAX_PITCH: f32 = 1.0;

/// The most moves the style can count as.
const MAX_WEIGHT: f32 = 64.0;

/// How near two pitches in cents are to count as the same.
const SAME: f64 = 0.5;

// The face draws every note of a register.
const _: () = assert!(CHAIN_NOTES == MAX_STATES);

/// Where each part of Melody Chain's read-out sits, in words (telemetry.md,
/// Module read-outs). `readout` writes them and `chain_state` reads them,
/// so the two never disagree.
mod words {
    use super::CHAIN_NOTES;
    /// How many notes the register has.
    pub const NOTES: usize = 0;
    /// The register's notes in cents, one word each.
    pub const CENTS: usize = 1;
    /// The chances out of the note now, in thousandths, two to a word: the
    /// chance of `to` is in the low half when `to` is even.
    pub const CHANCES: usize = CENTS + CHAIN_NOTES;
    /// The learned counts, two to a word, `from` major, as the chances.
    pub const COUNTS: usize = CHANCES + CHAIN_NOTES / 2;
    /// The note now, plus 1; 0 for none.
    pub const NOW: usize = COUNTS + CHAIN_NOTES * CHAIN_NOTES / 2;
    /// The note heard, plus 1; 0 for none.
    pub const HEARD: usize = NOW + 1;
    /// Bit 0: learning. Bit 1: the register was empty at the last step.
    pub const FLAGS: usize = HEARD + 1;
    /// The read-out's length.
    pub const LEN: usize = FLAGS + 1;
}

/// A note's place plus 1, or 0 for none, as the read-out holds it.
fn place(index: Option<usize>) -> u32 {
    index.map_or(0, |i| i as u32 + 1)
}

/// The place a read-out word holds, back from [`place`].
fn from_place(word: u32) -> Option<usize> {
    (word as usize).checked_sub(1).filter(|&i| i < CHAIN_NOTES)
}

/// Two halves packed in one word, `low` in the low half.
fn pair(low: u16, high: u16) -> u32 {
    u32::from(low) | u32::from(high) << 16
}

/// Half `index` of a row of packed words: the low half when even.
fn half(words: &[u32], index: usize) -> u16 {
    let word = words.get(index / 2).copied().unwrap_or(0);
    if index.is_multiple_of(2) {
        word as u16
    } else {
        (word >> 16) as u16
    }
}

/// Reads the chain its face draws back from Melody Chain's read-out.
fn chain_state(read: &[u32]) -> ChainState {
    let at = |i: usize| read.get(i).copied().unwrap_or(0);
    let tail = |from: usize| read.get(from..).unwrap_or(&[]);
    let mut state = ChainState {
        notes: (at(words::NOTES) as usize).min(CHAIN_NOTES),
        now: from_place(at(words::NOW)),
        heard: from_place(at(words::HEARD)),
        learning: at(words::FLAGS) & 1 != 0,
        empty: at(words::FLAGS) & 2 != 0,
        ..ChainState::default()
    };
    for (i, cents) in state.cents.iter_mut().enumerate() {
        *cents = at(words::CENTS + i) as i32;
    }
    for (to, chance) in state.chances.iter_mut().enumerate() {
        *chance = half(tail(words::CHANCES), to);
    }
    for (from, row) in state.counts.iter_mut().enumerate() {
        for (to, count) in row.iter_mut().enumerate() {
            *count = half(tail(words::COUNTS + from * CHAIN_NOTES / 2), to);
        }
    }
    state
}

/// Melody Chain's face: the register's notes, the moves out of the note now by
/// their chance, the learned moves, and the note now (module-faces.md, The
/// chain form).
static MARKOV_FACE: FaceSpec = FaceSpec {
    kind: FaceKind::Chain,
    handles: &[],
    reads: &[],
    mode: None,
    draws: FaceDraw::Chain {
        words: words::LEN,
        chain: chain_state,
    },
};

/// What the face shows of the step playing now: the register it was
/// picked in and the chances of the moves out of it.
#[derive(Clone, Copy)]
struct Shown {
    /// The register's notes in cents, rounded.
    cents: [i32; MAX_STATES],
    /// How many notes the register has.
    len: usize,
    /// The chance of each move out of the note now, in thousandths.
    chances: [u16; MAX_STATES],
    /// The note now, by its place in the register.
    now: Option<usize>,
    /// True when the last step found no scale note in the register.
    empty: bool,
}

impl Shown {
    /// Nothing shown: an empty register.
    const EMPTY: Shown = Shown {
        cents: [0; MAX_STATES],
        len: 0,
        chances: [0; MAX_STATES],
        now: None,
        empty: false,
    };
}

/// The `mode` display's values: the scale's colour, plus 2 while learned
/// moves are set aside.
const MODES: [&str; 4] = ["Minor", "Major", "Minor, moves set aside", "Major, moves set aside"];

/// The styles' names, in the order of the select list.
const STYLE_NAMES: [&str; 5] = ["Folk", "Hymn", "Song", "Wide", "Even"];

/// A pitch's name, by its nearest semitone, with cents only when it is more
/// than 5 cents off: "G4", "G4 +12¢".
fn note_name(pitch: f32) -> String {
    const NAMES: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
    let cents = (f64::from(pitch) * CENTS_PER_UNIT).round() as i64;
    let semitones = (cents as f64 / SEMITONE).round() as i64;
    let off = cents - semitones * 100;
    let name = NAMES[semitones.rem_euclid(12) as usize];
    let octave = 4 + semitones.div_euclid(12);
    if off.abs() > 5 {
        format!("{name}{octave} {off:+}¢")
    } else {
        format!("{name}{octave}")
    }
}

/// The readout: the style, the scale's colour, the degree and note playing,
/// and what it learned.
fn degree_text(read: &kudelma_core::PanelRead<'_>) -> String {
    let display = |i: usize| read.displays.get(i).copied().unwrap_or(0.0);
    let style = read.params.get(Markov::STYLE).copied().unwrap_or(0.0).round().max(0.0) as usize;
    let style = STYLE_NAMES.get(style).copied().unwrap_or("Even");
    let degree = display(0).round().max(0.0) as u32;
    let mode = display(3).round().clamp(0.0, 3.0) as u32;
    let mut text = if style == "Even" {
        style.to_string()
    } else {
        format!("{style}, {}", if mode & 1 == 1 { "major" } else { "minor" })
    };
    if degree > 0 {
        text.push_str(&format!(" · degree {degree}, {}", note_name(display(1))));
    }
    let moves = display(2).round().max(0.0) as u32;
    if moves > 0 {
        let noun = if moves == 1 { "move" } else { "moves" };
        if mode & 2 == 2 {
            text.push_str(&format!(" · {moves} learned {noun} set aside"));
        } else {
            text.push_str(&format!(" · learned {moves} {noun}, not saved"));
        }
    }
    text
}

/// `core.seq.melody-chain` (MT-SEQ-10): plays a line in the patch scale, each note
/// picked from a style's chances for what follows the note before, with
/// learned moves added.
pub static MARKOV: ModuleDescriptor = ModuleDescriptor {
    id: "core.seq.melody-chain",
    version: 1,
    name: "Melody Chain",
    category: "Sequencer",
    family: kudelma_core::Family::TimeAndRhythm,
    description: "A Markov chain of notes: a line in the patch scale, each note picked from a style (Folk, Hymn, Song, or Wide) and from what you teach it. What it learns is not saved: reopening or Panic forgets it.",
    inputs: &[
        PortSpec {
            name: "phase",
            label: "Phase",
            signal: SignalType::Phase,
            description: "One cycle plays Steps steps. A cable here drives it in either mode. With no cable, Phase mode follows the bar and waits while the transport is stopped.",
            default: PortDefault::BarPhase,
            range: kudelma_core::PortRange::Signal,
            channels: Channels::Downmix,
        },
        super::gate_input(
            "clock",
            "Clock",
            "Each rising edge plays one step, in Clock mode while the phase input has no cable.",
        ),
        super::gate_input(
            "reset",
            "Reset",
            "A rising edge goes back to the first note at the next step. It does not forget what it learned. With no cable, the transport's return to bar 1 resets it.",
        )
        .with_default(PortDefault::TransportReset),
        PortSpec {
            name: "pitch",
            label: "Pitch",
            signal: SignalType::Pitch,
            description: "The notes to learn from, read as each one starts on Played, moved by octaves into the register and snapped to its nearest note. A note more than 10 octaves from middle C is not learned.",
            default: PortDefault::Value(0.0),
            range: kudelma_core::PortRange::Signal,
            channels: Channels::PerChannel,
        },
        PortSpec {
            name: "played",
            label: "Played",
            signal: SignalType::Gate,
            description: "The gate of the notes to learn from. While Learn is on, each rising edge learns the note on Pitch. With no cable there is nothing to learn, and the style plays.",
            default: PortDefault::Value(0.0),
            range: kudelma_core::PortRange::Signal,
            channels: Channels::PerChannel,
        },
    ],
    outputs: &[
        PortSpec {
            name: "pitch",
            label: "Pitch",
            signal: SignalType::Pitch,
            description: "The note it plays, held between steps. 0 until its first step.",
            default: PortDefault::Value(0.0),
            range: kudelma_core::PortRange::Signal,
            channels: Channels::PerChannel,
        },
        gate_output(
            "gate",
            "Gate",
            "Rises on each step and falls after the length. Low while the register has no note.",
        ),
        gate_output("trigger", "Trigger", "Fires once on each step that plays a note."),
    ],
    params: &[
        ParamSpec {
            name: "source",
            label: "Source",
            description: "Phase: the steps come from the phase. Clock: each clock plays one step, while the phase input has no cable.",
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
            description: "How many steps one phase cycle plays: 8 in a bar plays eighth notes in 4/4.",
            min: 1.0,
            max: MAX_STEPS as f32,
            default: 8.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer(),
        ParamSpec {
            name: "style",
            label: "Style",
            description: "How the line moves, from published statistics of melodies. Folk: mostly steps, in a narrow range. Hymn: the smallest steps, the narrowest range. Song: steps with more room. Wide: larger leaps over a wide range. Even: every note alike, to hear what the others add.",
            min: 0.0,
            max: 4.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&STYLE_NAMES),
        ParamSpec {
            name: "lowest",
            label: "Lowest",
            description: "The lowest note it plays, in semitones from middle C.",
            min: -36.0,
            max: 36.0,
            default: 0.0,
            unit: "st",
            options: ParamOptions::DEFAULT,
        }
.signed()
        .arc_from_minimum()
        .integer(),
        ParamSpec {
            name: "span",
            label: "Span",
            description: "How far above Lowest it may go, in semitones. The scale's notes in this register are the notes it plays, at most 32.",
            min: 1.0,
            max: 48.0,
            default: 24.0,
            unit: "st",
            options: ParamOptions::DEFAULT,
        }
        .integer(),
        ParamSpec {
            name: "learn",
            label: "Learn",
            description: "On: each note played on Pitch and Played adds one move from the note before. Turning it on starts a new take, so no move joins two takes.",
            min: 0.0,
            max: 1.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["Off", "On"]),
        ParamSpec {
            name: "weight",
            label: "Weight",
            description: "How many learned moves the style counts as. At 16, sixteen learned moves out of a note weigh as much as the style. At 0, a note with learned moves plays only those.",
            min: 0.0,
            max: MAX_WEIGHT,
            default: 16.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer(),
        ParamSpec {
            name: "clear",
            label: "Clear",
            description: "Forgets every move it learned, once per press, and the style plays on. Never saved.",
            min: 0.0,
            max: 1.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .transient(),
        ParamSpec {
            name: "length",
            label: "Length",
            description: "How much of each step the gate is high, read as the step starts.",
            min: 0.01,
            max: 1.0,
            default: 0.5,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .percent(),
        seed_param("Picks the line. The same seed, style, and moves give the same line."),
        scale_param(
            "Patch: the notes follow the patch's scale. Own: this module's own notes, over the patch tuning, with every note on until you edit them.",
        ),
    ],
    role: ModuleRole::Dsp(|_| Box::new(Markov::new())),
    panel: Panel::new(15, 18, &[
            Widget::face(0, 0, 15, 7, &MARKOV_FACE),
            Widget::readout_text(0, 7, 15, "degree", degree_text).high(2),
            Widget::select(0, 9, "style"),
            Widget::number(6, 9, "seed"),
            Widget::number(11, 9, "steps").wide(4),
            Widget::toggle(0, 12, "learn"),
            Widget::number(4, 12, "weight").wide(4),
            Widget::momentary(9, 12, "clear"),
            Widget::select(0, 15, "source"),
            Widget::knob(6, 15, "lowest"),
            Widget::knob(9, 15, "span"),
            Widget::knob(12, 15, "length"),
        ]),
    displays: &[
        DisplaySpec {
            name: "degree",
            label: "Degree",
            description: "The degree of the scale it is playing, counted from 1 at the root; 0 before the first step.",
            kind: DisplayKind::Level,
            range: DisplayRange {
                min: 0.0,
                max: 64.0,
                unit: "",
                format: kudelma_core::DisplayFormat::Number { decimals: 0 },
            },
            text: Some(degree_text),
        },
        DisplaySpec {
            name: "note",
            label: "Note",
            description: "The note it is playing.",
            kind: DisplayKind::Level,
            range: DisplayRange {
                min: -1.0,
                max: 1.0,
                unit: "",
                format: kudelma_core::DisplayFormat::Note,
            },
            text: None,
        },
        DisplaySpec {
            name: "moves",
            label: "Moves",
            description: "How many moves it has learned. Not saved yet: closing or reopening the patch, or Panic, forgets them.",
            kind: DisplayKind::Level,
            range: DisplayRange {
                min: 0.0,
                max: 65_535.0 * 1024.0,
                unit: "",
                format: kudelma_core::DisplayFormat::Number { decimals: 0 },
            },
            text: None,
        },
        DisplaySpec {
            name: "mode",
            label: "Mode",
            description: "Whether the scale reads as major (it has a major third above its root) or minor, and whether the learned moves are set aside, waiting for a register of the size they were learned in.",
            kind: DisplayKind::Level,
            range: DisplayRange {
                min: 0.0,
                max: 3.0,
                unit: "",
                format: kudelma_core::DisplayFormat::Choices(&MODES),
            },
            text: None,
        },
    ],
    data: &[own_scale_slot(
        "The module's own scale, used when Scale is Own: one cell per step of the tuning. A cell that is on puts that step in the scale. It starts with every note on.",
    )],
    roles: &[],
};

/// Melody Chain's streams: one lane, the picks.
pub(crate) const MARKOV_STREAMS: Streams = Streams::of(&MARKOV, 1).first_named("seq.markov");

/// A whole-number parameter's value as a count.
fn count(value: f32) -> u32 {
    // A cast from a float holds at the ends, and NaN gives 0.
    value.round().max(0.0) as u32
}

/// The notes it plays now: the scale's notes in the register, lowest first.
#[derive(Clone, Copy)]
struct Register {
    /// Each note's cents from middle C.
    cents: [f64; MAX_STATES],
    /// Each note's cents above the root, within one period.
    above_root: [f64; MAX_STATES],
    /// Each note's degree, counted from 1 at the root.
    degree: [u8; MAX_STATES],
    /// How many notes it has.
    len: usize,
    /// Whether the scale reads as major.
    major: bool,
    /// The middle of the register, in cents.
    centre: f64,
    /// The tuning's period, in cents.
    period: f64,
}

impl Register {
    /// The scale's notes from `lowest` to `lowest + span` cents, at most
    /// [`MAX_STATES`]: past that, the lowest ones.
    fn new(tuning: &Tuning, scale: Scale, lowest: f64, span: f64) -> Register {
        let count = tuning.count();
        let scale = scale.fit(count);
        let period = tuning.period_cents();
        let root = tuning.classes()[scale.root().min(count - 1)];
        let notes = scale.notes(count);
        let mut register = Register {
            cents: [0.0; MAX_STATES],
            above_root: [0.0; MAX_STATES],
            degree: [0; MAX_STATES],
            len: 0,
            major: melody::is_major(
                tuning
                    .classes()
                    .iter()
                    .enumerate()
                    .filter(|&(class, _)| scale.contains(class))
                    .map(|(_, &cents)| (cents - root).rem_euclid(period)),
            ),
            centre: lowest + span / 2.0,
            period,
        };
        if notes == 0 {
            return register;
        }
        // Each class's degree, from step 0, the first class at or below the
        // root (scale-and-tuning.md, Counting scale steps).
        let mut degree_of = [0u8; kudelma_theory::MAX_CLASSES];
        for step in 0..notes {
            if let Some((class, _)) = scale.step(step as i32, count) {
                degree_of[class] = (step + 1) as u8;
            }
        }
        let first = (lowest / period).floor() as i32 - 1;
        let last = ((lowest + span) / period).ceil() as i32 + 1;
        'fill: for octave in first..=last {
            for class in (0..count).filter(|&class| scale.contains(class)) {
                let cents = tuning.cents_of(class, octave);
                if cents < lowest - SAME || cents > lowest + span + SAME {
                    continue;
                }
                if register.len == MAX_STATES {
                    break 'fill;
                }
                register.cents[register.len] = cents;
                register.above_root[register.len] = (cents - root).rem_euclid(period);
                register.degree[register.len] = degree_of[class];
                register.len += 1;
            }
        }
        register
    }

    /// The note nearest `cents`, the lower on a tie; `None` when empty.
    fn nearest(&self, cents: f64) -> Option<usize> {
        (0..self.len).min_by(|&a, &b| {
            let (da, db) = ((self.cents[a] - cents).abs(), (self.cents[b] - cents).abs());
            // A pitch arrives through `f32`, so a tie is within half a cent.
            if (da - db).abs() < SAME {
                a.cmp(&b)
            } else {
                da.total_cmp(&db)
            }
        })
    }

    /// The first note after a start: the root nearest the middle, or the
    /// note nearest the middle when the root is not in.
    fn start(&self) -> Option<usize> {
        let roots = (0..self.len).filter(|&i| {
            let above = self.above_root[i];
            above < SAME || self.period - above < SAME
        });
        roots
            .min_by(|&a, &b| {
                (self.cents[a] - self.centre)
                    .abs()
                    .total_cmp(&(self.cents[b] - self.centre).abs())
            })
            .or_else(|| self.nearest(self.centre))
    }

    /// A played pitch in cents, moved by whole periods into the register and
    /// snapped to its nearest note.
    fn learnable(&self, mut cents: f64) -> Option<usize> {
        if self.len == 0 {
            return None;
        }
        let (low, high) = (self.cents[0], self.cents[self.len - 1]);
        // Down below the top, then up past the bottom: a register narrower
        // than a period may leave it between, where the nearest note takes
        // it. The pitch is within 10 octaves, so each loop is short.
        while cents > high + SAME {
            cents -= self.period;
        }
        while cents < low - SAME {
            cents += self.period;
        }
        self.nearest(cents)
    }

    /// The style's weights for each move out of note `from`.
    fn prior(&self, style: Style, from: usize, row: &mut [f64; MAX_STATES]) {
        for (to, weight) in row.iter_mut().enumerate().take(self.len) {
            *weight = melody::weight(
                style,
                self.major,
                self.cents[from],
                self.cents[to],
                self.centre,
                self.above_root[to],
            );
        }
    }
}

/// State for `core.seq.melody-chain`.
#[derive(Clone)]
struct Markov {
    source: bool,
    steps: u32,
    style: u32,
    lowest: f32,
    span: f32,
    learn: bool,
    weight: f32,
    clear: bool,
    length: f32,
    /// Own scale, rather than the patch's.
    own: bool,
    /// The knob's base seed. Only `set_param` writes it.
    seed: u32,
    /// The seed the picks come from: the modulated seed while an assignment
    /// is active, otherwise the base.
    active: u32,
    /// The stereo channel and voice the picks come from.
    channel: Option<usize>,
    /// The picks' random stream.
    rng: Rng,
    /// The moves learned, by place in the register.
    chain: Chain,
    /// The size of the register the moves were learned in; 0 with none.
    learned_in: usize,
    /// The register note learned last in this take, which the next one
    /// moves from. `None` at the start of a take.
    last: Option<usize>,
    /// Learn on the frame before, so turning it on starts a take.
    learning: bool,
    /// Clear held on the frame before, so a press forgets once.
    clearing: bool,
    /// The note playing, in cents from middle C, or `None` before the first
    /// step after a start or a reset.
    current: Option<f64>,
    /// The degree playing, from 1, or 0 before the first step.
    degree: u8,
    /// Whether the register read at the last step was major.
    major: bool,
    /// The size of the register at the last step.
    size: usize,
    /// The pitch out, held between steps.
    pitch: f32,
    /// The steps, from the phase or the clock (shared with Growing Pattern).
    follower: StepFollower,
    /// How long the step playing now holds its gate.
    hit: HitLength,
    /// The gate's level.
    gate: bool,
    clock: EdgeDetector,
    reset: EdgeDetector,
    played: EdgeDetector,
    /// What the face shows of the step playing now.
    shown: Shown,
    /// The note just heard while learning, by its place in the register,
    /// until the next one.
    heard: Option<usize>,
    /// Changes whenever the read-out would (telemetry.md, Module
    /// read-outs).
    version: u32,
}

impl Markov {
    const SOURCE: usize = param_index!(MARKOV, "source");
    const STEPS: usize = param_index!(MARKOV, "steps");
    const STYLE: usize = param_index!(MARKOV, "style");
    const LOWEST: usize = param_index!(MARKOV, "lowest");
    const SPAN: usize = param_index!(MARKOV, "span");
    const LEARN: usize = param_index!(MARKOV, "learn");
    const WEIGHT: usize = param_index!(MARKOV, "weight");
    const CLEAR: usize = param_index!(MARKOV, "clear");
    const LENGTH: usize = param_index!(MARKOV, "length");
    const SEED: usize = param_index!(MARKOV, "seed");
    const SCALE: usize = param_index!(MARKOV, "scale");
    const SCALE_DATA: usize = data_index!(MARKOV, "scale");
    const PHASE_IN: usize = input_index!(MARKOV, "phase");

    /// At the default settings, with nothing learned.
    fn new() -> Self {
        let mut markov = Self {
            source: false,
            steps: 8,
            style: 0,
            lowest: 0.0,
            span: 24.0,
            learn: false,
            weight: 16.0,
            clear: false,
            length: 0.5,
            own: false,
            seed: 1,
            active: 1,
            channel: Some(0),
            rng: MARKOV_STREAMS.rng(1, 0, 0),
            chain: Chain::EMPTY,
            learned_in: 0,
            last: None,
            learning: false,
            clearing: false,
            current: None,
            degree: 0,
            major: true,
            size: 0,
            pitch: 0.0,
            follower: StepFollower::new(),
            hit: HitLength::new(),
            gate: false,
            clock: EdgeDetector::new(),
            reset: EdgeDetector::new(),
            played: EdgeDetector::new(),
            shown: Shown::EMPTY,
            heard: None,
            version: 0,
        };
        markov.restart_stream();
        markov
    }

    /// Starts the picks' stream again from the active seed, for the
    /// module's own channel and voice.
    fn restart_stream(&mut self) {
        let channel = *self.channel.get_or_insert(0);
        self.rng = MARKOV_STREAMS.rng(self.active, channel, 0);
    }

    /// Whether the learned moves apply to a register of `size` notes.
    fn applies(&self, size: usize) -> bool {
        self.learned_in == size && self.chain.moves() > 0
    }

    /// Learns `pitch` as one note of the take, in `register`. A take in a
    /// register of another size than the learned moves' starts the table
    /// again for the register now.
    fn learn_note(&mut self, pitch: f32, register: &Register) {
        if pitch.is_nan() || pitch.abs() > MAX_PITCH {
            return;
        }
        let Some(index) = register.learnable(f64::from(pitch) * CENTS_PER_UNIT) else {
            return;
        };
        if self.learned_in != register.len {
            self.chain = Chain::EMPTY;
            self.learned_in = register.len;
            self.last = None;
        }
        if let Some(from) = self.last {
            self.chain.add(from, index);
        }
        self.last = Some(index);
        self.heard = Some(index);
        self.touch();
    }

    /// Notes that the read-out changed, so the engine copies it after this
    /// block.
    fn touch(&mut self) {
        self.version = self.version.wrapping_add(1);
    }

    /// Forgets every learned move; the style plays on.
    fn forget(&mut self) {
        self.chain = Chain::EMPTY;
        self.learned_in = 0;
        self.last = None;
        self.heard = None;
        self.touch();
    }

    /// The note for the step entered now, in `register`: the start note
    /// after a start or a reset, then a pick from the moves out of the note
    /// nearest the one playing. `None` when the register is empty.
    fn next_note(&mut self, register: &Register, style: Style, weight: f64) -> Option<usize> {
        let next = match self.current.and_then(|cents| register.nearest(cents)) {
            None => register.start()?,
            Some(from) => {
                let mut prior = [0.0; MAX_STATES];
                register.prior(style, from, &mut prior);
                let prior = &prior[..register.len];
                let u = self.rng.draw();
                let learned = if self.applies(register.len) {
                    &self.chain
                } else {
                    &Chain::EMPTY
                };
                learned
                    .pick_blended(from, prior, weight, u)
                    .or_else(|| Chain::EMPTY.pick_blended(from, prior, 1.0, u))
                    .unwrap_or(from)
            }
        };
        self.current = Some(register.cents[next]);
        self.degree = register.degree[next];
        self.show(register, style, weight, next);
        Some(next)
    }

    /// Keeps what the face shows of the step to note `now`: the register,
    /// and the chances of the moves out of `now` as the next pick will
    /// weigh them, while the learned moves stay as they are.
    fn show(&mut self, register: &Register, style: Style, weight: f64, now: usize) {
        let mut prior = [0.0; MAX_STATES];
        register.prior(style, now, &mut prior);
        let learned = if self.applies(register.len) {
            &self.chain
        } else {
            &Chain::EMPTY
        };
        let mut weights = [0.0; MAX_STATES];
        let mut total = learned.blended_weights(now, &prior[..register.len], weight, &mut weights);
        if total <= 0.0 {
            total = Chain::EMPTY.blended_weights(now, &prior[..register.len], 1.0, &mut weights);
        }
        let mut shown = Shown::EMPTY;
        shown.len = register.len;
        shown.now = Some(now);
        for to in 0..register.len {
            shown.cents[to] = register.cents[to].round() as i32;
            if total > 0.0 {
                shown.chances[to] = (weights[to] / total * 1000.0).round() as u16;
            }
        }
        self.shown = shown;
        self.touch();
    }
}

impl Module for Markov {
    /// Takes the running state of another instance, what it learned and
    /// its stream included. A copy that runs on another channel starts its
    /// own stream there when it first runs (stereo spec, rule 27).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        let Some(other) = other.as_any().downcast_ref::<Self>() else {
            return false;
        };
        *self = other.clone();
        true
    }

    fn process(&mut self, ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let transport = ctx.transport();
        let tuning = *ctx.tuning();
        let own = self.own.then(|| own_scale(io, Self::SCALE_DATA, tuning.count()));
        let source = io.param(Self::SOURCE);
        let steps = io.param(Self::STEPS);
        let style = io.param(Self::STYLE);
        let lowest = io.param(Self::LOWEST);
        let span = io.param(Self::SPAN);
        let learn = io.param(Self::LEARN);
        let weight = io.param(Self::WEIGHT);
        let clear = io.param(Self::CLEAR);
        let length = io.param(Self::LENGTH);
        let seed = io.param(Self::SEED);
        let channel = (ctx.voice() - 1) * 2 + ctx.channel();
        if self.channel != Some(channel) {
            self.channel = Some(channel);
            self.restart_stream();
        }
        // A cable in `phase` drives the module in either mode (ADR-0066).
        let cabled = !io.uses_default(Self::PHASE_IN);
        let (base_lowest, base_span) = (self.lowest, self.span);
        let ([phase, clock, reset, pitch_in, played], [pitch_out, gate_out, trigger_out]) = io.split::<5, 3>();
        for i in 0..phase.len() {
            let clocked = !cabled && source.map_or(i, self.source, |v| v >= 0.5);
            let next_seed = seed.map_or(i, self.seed, seed_from);
            if next_seed != self.active {
                self.active = next_seed;
                self.restart_stream();
            }
            // The register is read only when a note is learned or a step is
            // entered, so it costs nothing on the frames between.
            let register = |i: usize| {
                let scale = own.unwrap_or_else(|| ctx.scale_at(i).scale.fit(tuning.count()));
                let lowest = f64::from(lowest.map_or(i, base_lowest, |v| v).clamp(-36.0, 36.0).round());
                let span = f64::from(span.map_or(i, base_span, |v| v).clamp(1.0, 48.0).round());
                Register::new(&tuning, scale, lowest * SEMITONE, span * SEMITONE)
            };
            // Clear first, so a note learned on the frame of a press stays.
            let clearing = clear.map_or(i, self.clear, |v| v >= 0.5);
            if clearing && !self.clearing {
                self.forget();
            }
            self.clearing = clearing;
            let learning = learn.map_or(i, self.learn, |v| v >= 0.5);
            if learning && !self.learning {
                self.last = None;
            }
            if learning != self.learning {
                self.heard = None;
                self.touch();
            }
            self.learning = learning;
            // The detectors see every frame, so turning Learn on while a
            // note is held learns nothing until the next note.
            if self.played.rising(played[i]) && learning {
                self.learn_note(pitch_in[i], &register(i));
            }
            let clock_rose = self.clock.rising(clock[i]);
            let reset_rose = self.reset.rising(reset[i]);
            self.hit.clock(clock_rose);
            if reset_rose {
                self.current = None;
                self.shown.now = None;
                self.touch();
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
                enter, silent, cleared, ..
            } = self.follower.frame(phase[i], steps, step_source, transport, i)
            else {
                self.gate = false;
                pitch_out[i] = self.pitch;
                gate_out[i] = 0.0;
                trigger_out[i] = 0.0;
                continue;
            };
            if cleared {
                self.gate = false;
            }
            let mut fired = false;
            if enter.is_some() {
                let register = register(i);
                self.major = register.major;
                self.size = register.len;
                let style = Style::from_index(style.map_or(i, self.style, count) as usize);
                let weight = f64::from(weight.map_or(i, self.weight, |v| v).clamp(0.0, MAX_WEIGHT));
                if let Some(note) = self.next_note(&register, style, weight) {
                    self.pitch = (register.cents[note] / CENTS_PER_UNIT) as f32;
                    self.gate = !silent;
                    fired = self.gate;
                    if self.gate {
                        let length = length.map_or(i, self.length, |v| v).clamp(0.01, 1.0);
                        self.hit.start(clocked, phase[i], steps, length);
                    }
                } else {
                    self.gate = false;
                    if !self.shown.empty {
                        self.shown = Shown {
                            empty: true,
                            ..Shown::EMPTY
                        };
                        self.touch();
                    }
                }
            } else if self.gate && self.hit.falls(phase[i]) {
                self.gate = false;
            }
            pitch_out[i] = self.pitch;
            gate_out[i] = trigger(self.gate);
            trigger_out[i] = trigger(fired);
        }
    }

    /// The degree and note playing, the learned moves, and the mode: 1 when
    /// the scale reads as major, plus 2 while the moves are set aside.
    fn readout_version(&self) -> u32 {
        self.version
    }

    /// The register, the chances out of the note now, the learned moves
    /// (none while they are set aside), the note now, the note heard, and
    /// Learn (module-faces.md, The chain form).
    fn readout(&self, out: &mut [u32]) {
        let mut put = |at: usize, value: u32| {
            if let Some(word) = out.get_mut(at) {
                *word = value;
            }
        };
        let shown = &self.shown;
        put(words::NOTES, shown.len as u32);
        for (i, &cents) in shown.cents.iter().enumerate() {
            put(words::CENTS + i, cents as u32);
        }
        for p in 0..MAX_STATES / 2 {
            put(words::CHANCES + p, pair(shown.chances[p * 2], shown.chances[p * 2 + 1]));
        }
        let learned = self.applies(shown.len);
        for from in 0..MAX_STATES {
            for p in 0..MAX_STATES / 2 {
                let count = |to: usize| if learned { self.chain.count(from, to) } else { 0 };
                put(
                    words::COUNTS + from * MAX_STATES / 2 + p,
                    pair(count(p * 2), count(p * 2 + 1)),
                );
            }
        }
        put(words::NOW, place(shown.now));
        put(words::HEARD, place(self.heard.filter(|_| self.learning)));
        put(words::FLAGS, u32::from(self.learning) | u32::from(shown.empty) << 1);
    }

    fn displays(&self, values: &mut [f32]) {
        values[0] = f32::from(self.degree);
        values[1] = self.pitch;
        values[2] = self.chain.moves() as f32;
        let aside = self.chain.moves() > 0 && self.learned_in != self.size && self.size > 0;
        values[3] = f32::from(u8::from(self.major) + 2 * u8::from(aside));
    }

    fn set_param(&mut self, index: usize, value: f32) {
        self.touch();
        match index {
            Self::SOURCE => self.source = value >= 0.5,
            Self::STEPS => self.steps = count(value),
            Self::STYLE => self.style = count(value),
            Self::LOWEST => self.lowest = value,
            Self::SPAN => self.span = value,
            Self::LEARN => self.learn = value >= 0.5,
            Self::WEIGHT => self.weight = value,
            Self::CLEAR => self.clear = value >= 0.5,
            Self::LENGTH => self.length = value,
            Self::SEED => self.seed = seed_from(value),
            Self::SCALE => self.own = value >= 0.5,
            _ => {}
        }
    }

    /// Back to a new module: learned moves are forgotten and the style plays
    /// on (Panic, module-test-harness.md, Reset returns a module to its
    /// start), the stream starts again, and the inputs' edges are forgotten.
    fn reset(&mut self) {
        self.forget();
        self.current = None;
        self.degree = 0;
        self.pitch = 0.0;
        self.gate = false;
        self.follower.reset();
        self.hit.reset();
        self.clock.reset();
        self.reset.reset();
        self.played.reset();
        self.learning = false;
        self.clearing = false;
        self.shown = Shown::EMPTY;
        self.active = self.seed;
        self.restart_stream();
        self.touch();
    }
}

#[cfg(test)]
mod tests;
