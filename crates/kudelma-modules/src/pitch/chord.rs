//! Chord (MT-NOTE-02): one pitch in, a chord out, on outputs four voices
//! wide (`docs/design/p2-modules.md`, Chord; ADR-0082).
//!
//! It runs as one: its outputs have a fixed width, so it is never copied per
//! voice, and its inputs are `Downmix`, read from their first voice
//! (polyphony.md, rules 3 to 5). The chord comes from
//! `kudelma_theory::chord`, the code the Chord Sequencer uses, so a chord has
//! the same notes in both. It follows the patch's tuning and never the scale.

use kudelma_core::{
    Channels, Chord, ChordKeysState, ChordRoot, ChordShape, FaceDraw, FaceKind, FaceSpec, Module, ModuleDescriptor,
    ModuleRole, NoteName, Panel, ParamOptions, ParamSpec, PortDefault, PortIo, PortRange, PortSpec, ProcessContext,
    SignalType, Widget, input_index, output_index, param_index,
};
use kudelma_theory::chord::{self, Drop, MAX_NOTES, Pitches, Root, Shape, Voicing, intervals};
use kudelma_theory::tuning::Tuning;

/// The notes a root list names, in the chord words' spelling, as the
/// Chord Sequencer's Root list does.
const NOTES: [&str; 12] = kudelma_core::CHORD_NAMES;

/// What `root` plays unplugged, for each of [`NOTES`].
const PLAYS: [&str; 12] = ["plays the note in the octave Octave sets"; 12];

/// A whole-number setting of Chord, from `min` to `max`, default `default`.
const fn whole(
    name: &'static str,
    label: &'static str,
    description: &'static str,
    (min, max, default): (f32, f32, f32),
    unit: &'static str,
) -> ParamSpec {
    ParamSpec {
        name,
        label,
        description,
        min,
        max,
        default,
        unit,
        options: ParamOptions::DEFAULT,
    }
    .integer()
}

/// A port of Chord: `Downmix` for an input, so a bundle is read from its
/// first voice, and four voices wide for an output.
const fn port(
    name: &'static str,
    label: &'static str,
    description: &'static str,
    signal: SignalType,
    (default, channels): (f32, Channels),
) -> PortSpec {
    PortSpec {
        name,
        label,
        description,
        signal,
        default: PortDefault::Value(default),
        range: PortRange::Signal,
        channels,
    }
}

/// The layout of Chord's read-out (telemetry.md, Module read-outs): the root
/// and the four pitches as `f32` bits, and the count between them.
mod words {
    /// The root's pitch.
    pub(super) const ROOT: usize = 0;
    /// How many notes the chord has after the merge, 0 to 4.
    pub(super) const COUNT: usize = 1;
    /// The pitches of voices 1 to 4.
    pub(super) const PITCHES: usize = 2;
    /// Words in all.
    pub(super) const LEN: usize = PITCHES + super::MAX_NOTES;
}

/// The face's reading of the read-out's words. The module owns the layout;
/// the app reads only this.
fn keys_state(words: &[u32]) -> ChordKeysState {
    let word = |at: usize| words.get(at).copied().unwrap_or(0);
    let mut pitches = [0.0; MAX_NOTES];
    for (i, pitch) in pitches.iter_mut().enumerate() {
        *pitch = f32::from_bits(word(words::PITCHES + i));
    }
    ChordKeysState {
        root: f32::from_bits(word(words::ROOT)),
        notes: (word(words::COUNT) as usize).min(MAX_NOTES),
        pitches,
    }
}

/// Chord's face: a keyboard of whole octaves with the chord's notes lit and
/// R above the root (p2-modules.md, Chord, The face).
/// The chord that `params`, in the descriptor's order, make in the 12-note
/// equal tuning, with no cable: what the face's width follows
/// (module-faces.md, The chord keyboard).
fn set_state(params: &[f32]) -> ChordKeysState {
    let mut module = ChordMaker::new();
    for (index, &value) in params.iter().enumerate().take(CHORD.params.len()) {
        module.set_param(index, value);
    }
    module.make(Made::Named(module.settings), &Tuning::EQUAL_12);
    let mut words = [0; words::LEN];
    module.readout(&mut words);
    keys_state(&words)
}

/// The Chord Sequencer's shape for each of the Shape list's choices: the
/// same order as [`intervals::ALL`], which the theory crate's tests check
/// against the core shapes' semitones.
const NAMED_SHAPES: [ChordShape; 12] = [
    ChordShape::Major,
    ChordShape::Minor,
    ChordShape::Dim,
    ChordShape::Aug,
    ChordShape::Sus2,
    ChordShape::Sus4,
    ChordShape::Seventh,
    ChordShape::Maj7,
    ChordShape::Min7,
    ChordShape::Dim7,
    ChordShape::Min7b5,
    ChordShape::Sixth,
];

/// The words for each drop after the chord's, "" for none.
const DROP_WORDS: [&str; 4] = ["", "drop 2", "drop 3", "drop 2 and 4"];

/// The set chord that `params`, in the descriptor's order, name, in the
/// Chord Sequencer's terms, and its drop's words: what the face's line says
/// (module-faces.md, The chord keyboard).
fn named_chord(params: &[f32]) -> (Chord, &'static str) {
    let mut module = ChordMaker::new();
    for (index, &value) in params.iter().enumerate().take(CHORD.params.len()) {
        module.set_param(index, value);
    }
    let settings = module.settings;
    let root =
        NoteName::parse(NOTES[usize::from(settings.note) % NOTES.len()]).map_or(ChordRoot::Unknown(0), ChordRoot::Name);
    let chord = Chord {
        root,
        shape: NAMED_SHAPES[settings.shape.min(NAMED_SHAPES.len() - 1)],
        inversion: Some(settings.inversion),
        octave_spread: Some(settings.spread),
    };
    (chord, DROP_WORDS[settings.drop.min(DROP_WORDS.len() - 1)])
}

static KEYS_FACE: FaceSpec = FaceSpec {
    kind: FaceKind::ChordKeys,
    handles: &[],
    reads: &[],
    mode: None,
    draws: FaceDraw::ChordKeys {
        words: words::LEN,
        chord: keys_state,
        set: set_state,
        widens: &["shape", "inversion", "drop", "spread"],
        named: named_chord,
        root: "root",
    },
};

/// `core.pitch.chord` (MT-NOTE-02): one pitch in, a chord out.
pub static CHORD: ModuleDescriptor = ModuleDescriptor {
    id: "core.pitch.chord",
    version: 1,
    name: "Chord",
    category: "Pitch",
    family: kudelma_core::Family::NotesAndPitch,
    description: "Makes one chord from a pitch: a root from a keyboard, a sequencer, or the Note setting, with a shape and a voicing, as four voices of pitch and gate.",
    inputs: &[
        port(
            "root",
            "Root",
            "The chord's root. With no cable, Note and Octave set it.",
            SignalType::Pitch,
            (0.0, Channels::Downmix),
        ),
        port(
            "gate",
            "Gate",
            "Plays every note of the chord while high. With no cable, the notes always play.",
            SignalType::Gate,
            (1.0, Channels::Downmix),
        ),
    ],
    outputs: &[
        port(
            "pitch",
            "Pitch",
            "The chord's notes, lowest on voice 1. A voice past the last note repeats the top note.",
            SignalType::Pitch,
            (0.0, Channels::FixedVoices(4)),
        ),
        port(
            "gate",
            "Gate",
            "The incoming gate on each voice that holds a note, and 0 on the others.",
            SignalType::Gate,
            (0.0, Channels::FixedVoices(4)),
        ),
    ],
    params: &[
        whole(
            "note",
            "Note",
            "The root's note while no cable reaches Root.",
            (0.0, 11.0, 0.0),
            "",
        )
        .choices(&NOTES)
        .unplugged("root", &PLAYS, &["octave"]),
        whole(
            "octave",
            "Octave",
            "The root's octave while no cable reaches Root. Octave 0 holds middle C.",
            (-4.0, 4.0, 0.0),
            "oct",
        )
        .signed(),
        whole("shape", "Shape", "Which notes the chord has.", (0.0, 11.0, 0.0), "").choices(&[
            "Major",
            "Minor",
            "Diminished",
            "Augmented",
            "Sus2",
            "Sus4",
            "Dominant 7",
            "Major 7",
            "Minor 7",
            "Diminished 7",
            "Minor 7 flat 5",
            "6",
        ]),
        whole(
            "inversion",
            "Inversion",
            "How many of the lowest notes move up an octave.",
            (0.0, 3.0, 0.0),
            "",
        ),
        whole(
            "drop",
            "Drop",
            "Moves notes down an octave, counted from the top, as an arranger opens a chord for four voices.",
            (0.0, 3.0, 0.0),
            "",
        )
        .choices(&["None", "Drop 2", "Drop 3", "Drop 2 and 4"]),
        whole(
            "spread",
            "Spread",
            "How far the notes open up over the octaves.",
            (0.0, 3.0, 0.0),
            "",
        ),
    ],
    role: ModuleRole::Dsp(|_| Box::new(ChordMaker::new())),
    panel: Panel::new(
        18,
        11,
        &[
            Widget::face(0, 0, 18, 5, &KEYS_FACE),
            Widget::select(0, 5, "note").wide(6),
            Widget::number(6, 5, "octave").wide(5),
            Widget::select(11, 5, "shape").wide(7),
            Widget::number(0, 8, "inversion").wide(5),
            Widget::select(5, 8, "drop").wide(7),
            Widget::number(12, 8, "spread").wide(6),
        ],
    ),
    displays: &[],
    data: &[],
    roles: &[],
};

/// The settings that make a chord, as whole numbers.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Settings {
    /// The root's note, 0 to 11 semitones above C.
    note: u8,
    /// The root's octave.
    octave: i8,
    /// The shape, by its place in [`intervals::ALL`].
    shape: usize,
    /// How many of the lowest notes move up.
    inversion: u8,
    /// The drop, by its place in [`Drop::ALL`].
    drop: usize,
    /// How far the notes open.
    spread: u8,
}

impl Settings {
    /// The voicing these settings give, with `octave` for a name root.
    fn voicing(self, octave: i8) -> Voicing {
        Voicing {
            octave,
            inversion: self.inversion,
            spread: self.spread,
            drop: Drop::ALL[self.drop.min(Drop::ALL.len() - 1)],
        }
    }

    /// The shape these settings give.
    fn shape(self) -> Shape {
        Shape::Intervals(intervals::ALL[self.shape.min(intervals::ALL.len() - 1)])
    }
}

/// What the chord was last made from, so it is made again only when one of
/// them changes.
#[derive(Clone, Copy, PartialEq)]
enum Made {
    /// Nothing yet.
    Nothing,
    /// The name root, from the settings.
    Named(Settings),
    /// A root cable at this pitch's bits, with these settings.
    Cabled(u32, Settings),
}

/// The state of Chord.
#[derive(Clone)]
struct ChordMaker {
    /// The stored settings.
    settings: Settings,
    /// The chord playing now, from the highest.
    pitches: Pitches,
    /// The root it was made from, for the read-out.
    root: f32,
    /// What it was made from.
    made: Made,
    /// The tuning the chord was made in, so a new tuning alone makes it
    /// again.
    tuned: Tuning,
    /// The last finite root a cable gave, held while the cable is not a
    /// number; pitch 0 before the first.
    held_root: f32,
    /// Changes whenever the read-out would change.
    version: u32,
}

impl ChordMaker {
    const ROOT_IN: usize = input_index!(CHORD, "root");
    const GATE_IN: usize = input_index!(CHORD, "gate");
    const PITCH_OUT: usize = output_index!(CHORD, "pitch");
    const GATE_OUT: usize = output_index!(CHORD, "gate");
    const NOTE: usize = param_index!(CHORD, "note");
    const OCTAVE: usize = param_index!(CHORD, "octave");
    const SHAPE: usize = param_index!(CHORD, "shape");
    const INVERSION: usize = param_index!(CHORD, "inversion");
    const DROP: usize = param_index!(CHORD, "drop");
    const SPREAD: usize = param_index!(CHORD, "spread");

    /// A new Chord with every setting at its default.
    fn new() -> Self {
        let at = |index: usize| CHORD.params[index].default as i32;
        Self {
            settings: Settings {
                note: at(Self::NOTE) as u8,
                octave: at(Self::OCTAVE) as i8,
                shape: at(Self::SHAPE) as usize,
                inversion: at(Self::INVERSION) as u8,
                drop: at(Self::DROP) as usize,
                spread: at(Self::SPREAD) as u8,
            },
            pitches: Pitches::default(),
            root: 0.0,
            made: Made::Nothing,
            tuned: Tuning::EQUAL_12,
            held_root: 0.0,
            version: 0,
        }
    }

    /// Parameter `index`'s `value` as a whole number in its range. NaN reads
    /// the parameter's default.
    fn whole(index: usize, value: f32) -> i32 {
        let spec = &CHORD.params[index];
        let value = if value.is_nan() { spec.default } else { value };
        value.round().clamp(spec.min, spec.max) as i32
    }

    /// Forgets the chord if `tuning` is not the one it was made in, so the
    /// next [`Self::make`] makes it again. Called once a block: the tuning
    /// is the same for every frame of one call.
    fn retune(&mut self, tuning: &Tuning) {
        if *tuning != self.tuned {
            self.tuned = *tuning;
            self.made = Made::Nothing;
        }
    }

    /// Makes the chord for `made` again if it changed, and moves the
    /// read-out's version when the pitches or the root change.
    fn make(&mut self, made: Made, tuning: &Tuning) {
        if made == self.made {
            return;
        }
        let (root, pitches) = match made {
            Made::Nothing => (0.0, Pitches::default()),
            Made::Named(settings) => {
                let root = Root::Name {
                    semitone: settings.note,
                };
                let pitches = chord::resolve(
                    root,
                    settings.shape(),
                    settings.voicing(settings.octave),
                    tuning,
                    kudelma_theory::scale::Scale::CHROMATIC,
                );
                // The class the chord is built on: the one nearest the note's
                // 12-note place, as `resolve` takes it, so R stands over the
                // root that sounds in any tuning.
                let nominal = f64::from(settings.note) * 100.0;
                let root_cents =
                    kudelma_theory::snap::nearest(tuning, kudelma_theory::scale::Scale::CHROMATIC, nominal)
                        .map_or(nominal, |note| note.cents(tuning))
                        + f64::from(settings.octave) * tuning.period_cents();
                (kudelma_theory::tuning::pitch_of_cents(root_cents), pitches)
            }
            Made::Cabled(bits, settings) => {
                let root = f32::from_bits(bits);
                let pitches = chord::resolve_from_pitch(root, settings.shape(), settings.voicing(0), tuning);
                (root, pitches)
            }
        };
        self.made = made;
        if root.to_bits() != self.root.to_bits() || pitches != self.pitches {
            self.version = self.version.wrapping_add(1);
        }
        self.root = root;
        self.pitches = pitches;
    }

    /// Voice `voice`'s pitch and whether it holds a note: the notes take
    /// voices 1 to n, lowest first, and a voice above n repeats the top note.
    fn voice(&self, voice: usize) -> (f32, bool) {
        let notes = self.pitches.as_slice();
        // `as_slice` runs from the highest.
        match notes.len().checked_sub(voice + 1) {
            Some(from_top) => (notes[from_top], true),
            None => (notes.first().copied().unwrap_or(0.0), false),
        }
    }
}

impl Module for ChordMaker {
    fn process(&mut self, ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let tuning = *ctx.tuning();
        self.retune(&tuning);
        let cabled = io.is_connected(Self::ROOT_IN);
        let params = [
            Self::NOTE,
            Self::OCTAVE,
            Self::SHAPE,
            Self::INVERSION,
            Self::DROP,
            Self::SPREAD,
        ]
        .map(|index| io.param(index));
        let base = self.settings;
        // Four voices in a patch; a host that gives a port fewer, as a
        // plain test does, gets those it holds, lowest first.
        let voices = io
            .output_width(Self::PITCH_OUT)
            .voices
            .min(io.output_width(Self::GATE_OUT).voices)
            .min(MAX_NOTES);
        for i in 0..io.frames() {
            let at = |param: kudelma_core::Param<'_>, index: usize, stored: i32| {
                param.map_or(i, stored, |value| Self::whole(index, value))
            };
            let [note, octave, shape, inversion, drop, spread] = params;
            let settings = Settings {
                note: at(note, Self::NOTE, i32::from(base.note)) as u8,
                octave: at(octave, Self::OCTAVE, i32::from(base.octave)) as i8,
                shape: at(shape, Self::SHAPE, base.shape as i32) as usize,
                inversion: at(inversion, Self::INVERSION, i32::from(base.inversion)) as u8,
                drop: at(drop, Self::DROP, base.drop as i32) as usize,
                spread: at(spread, Self::SPREAD, i32::from(base.spread)) as u8,
            };
            let made = if cabled {
                let root = io.input(Self::ROOT_IN)[i];
                if root.is_finite() {
                    self.held_root = root;
                }
                Made::Cabled(self.held_root.to_bits(), settings)
            } else {
                Made::Named(settings)
            };
            self.make(made, &tuning);
            let gate = io.input(Self::GATE_IN)[i];
            let gate = if gate.is_finite() { gate } else { 0.0 };
            for voice in 0..voices {
                let (pitch, holds) = self.voice(voice);
                io.voice_output(Self::PITCH_OUT, voice, 0)[i] = pitch;
                io.voice_output(Self::GATE_OUT, voice, 0)[i] = if holds { gate } else { 0.0 };
            }
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        let whole = Self::whole(index.min(CHORD.params.len() - 1), value);
        let settings = &mut self.settings;
        match index {
            Self::NOTE => settings.note = whole as u8,
            Self::OCTAVE => settings.octave = whole as i8,
            Self::SHAPE => settings.shape = whole as usize,
            Self::INVERSION => settings.inversion = whole as u8,
            Self::DROP => settings.drop = whole as usize,
            Self::SPREAD => settings.spread = whole as u8,
            _ => {}
        }
    }

    fn reset(&mut self) {
        let settings = self.settings;
        *self = Self::new();
        self.settings = settings;
    }

    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn readout_version(&self) -> u32 {
        self.version
    }

    /// The root, the count, and the four voices' pitches.
    fn readout(&self, out: &mut [u32]) {
        let mut put = |at: usize, value: u32| {
            if let Some(word) = out.get_mut(at) {
                *word = value;
            }
        };
        put(words::ROOT, self.root.to_bits());
        put(words::COUNT, self.pitches.as_slice().len() as u32);
        for voice in 0..MAX_NOTES {
            put(words::PITCHES + voice, self.voice(voice).0.to_bits());
        }
    }
}

#[cfg(test)]
mod tests;
