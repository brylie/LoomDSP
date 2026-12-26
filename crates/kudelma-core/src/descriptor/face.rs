//! A module face: a picture of what the module does with its settings and
//! signals, placed on its panel as one widget (ADR-0053, ADR-0013). Plain
//! static data, like [`PortSpec`](super::PortSpec) and
//! [`ParamSpec`](super::ParamSpec). Spec: `docs/design/module-faces.md`, A
//! face as a panel widget.

mod contour;
mod fan;
mod lamps;
mod notes;
mod pitch_line;
mod rows;
mod slopes;
mod split;
mod splits;
mod state;
mod sweep;
mod trace;
mod voices;
pub use contour::{Contour, ContourAxis, ContourPart, ContourStage};
pub use fan::{FanDraw, VoiceFan};
pub use lamps::{LampCells, LampLit, LampWords, LampsDraw};
pub use notes::{NOTE_SPANS, NoteBar, NotePicture, NotePlace, NoteRun, NoteSteps, NoteWords, NotesDraw, NotesInput};
pub use pitch_line::{PitchJoin, PitchLine, PitchLineDraw, PitchLineInput};
pub use rows::{FACE_ROWS, ROW_STEPS, RowsDraw, RowsState};
pub use slopes::{Slope, SlopesDraw};
pub use split::SplitDraw;
pub use splits::{SplitDots, SplitsDraw};
pub use state::{
    ImageView, STATE_PATH_POINTS, STATE_PATH_STEP, StateArms, StateDraw, StateHandle, StateImage, StateLive, StateLook,
    StateNow, StatePath, StatePlace, StateRule, StateRun, StateShape, StateView,
};
pub use sweep::SweepDraw;
pub use trace::{
    MAX_TRACE_LINES, MarkLook, TRACE_SECONDS, TraceDraw, TraceFrom, TraceLine, TraceLook, TraceMark, TraceMarks,
    TraceRange, no_marks,
};
pub use voices::{Followed, VoiceCell, VoiceCells, VoicesDraw};

/// Which of the face archetypes a face is. The others join as they are
/// built.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum FaceKind {
    /// Magnitude on a log-frequency axis, with handles for the frequencies a
    /// module sets (module-faces.md, The response curve's handle).
    ResponseCurve,
    /// An axis in the port's units, with dots for the inputs and the output,
    /// and arrows for adding (module-faces.md, the archetypes table).
    NumberLine,
    /// A track ring, an arc from 0, and a hand: where a cycle is
    /// (module-faces.md, Which phase ring is which).
    PhaseRing,
    /// Stems on a log time axis: when a sound comes back, and how loud
    /// (module-faces.md, The taps face).
    Taps,
    /// The State space archetype in its chain form: learned notes on a
    /// line, moves as arcs, and the note now (module-faces.md, The chain
    /// form).
    Chain,
    /// A keyboard of whole octaves with a chord's notes lit and its root
    /// marked (module-faces.md, The chord keyboard).
    ChordKeys,
    /// The State space archetype in its body form: what rings, how far it
    /// swings, and where it is struck (module-faces.md, The body form).
    Body,
    /// The Event lanes archetype in its rows form: rows of steps stacked as
    /// they grow (module-faces.md, The rows form).
    Rows,
    /// The Transfer curve archetype in its contour form: the shape a gate
    /// starts, with handles on its corners (module-faces.md, The contour
    /// form).
    Contour,
    /// The Event lanes archetype in its bar form: the beats of one bar as
    /// cells that fill as they play (module-faces.md, The bar form).
    Bar,
    /// The Event lanes archetype in its lamp column: a lamp beside each
    /// port of a routed group, lit for the one in use (module-faces.md,
    /// The lamp column).
    Lamps,
    /// The Event lanes archetype in its voice form: a cell for each voice a
    /// module sees (module-faces.md, The voice cells).
    Voices,
    /// The Voice lanes archetype in its fan form: a dot for each voice, at the
    /// offset it gets (module-faces.md, The voice fan).
    Fan,
    /// The Transfer curve archetype in its level form: the input level
    /// across, the output level up, and a dot where the input lands
    /// (module-faces.md, The level form).
    Transfer,
    /// One cycle of the shape at the current settings, and a dot where
    /// the cycle is now (module-faces.md, The Waveform face).
    Waveform,
    /// The last seconds of what goes in and what comes out: inputs faint,
    /// outputs bright, thresholds dashed (module-faces.md, The time trace).
    TimeTrace,
    /// An example tone and the difference and the sum it splits into, on a
    /// linear frequency axis (module-faces.md, The split face).
    Split,
    /// A line for each choice of a list, from low frequencies to high
    /// (module-faces.md, The slopes face).
    Slopes,
    /// A frequency that moves from a start to an end, time across
    /// (module-faces.md, The sweep face).
    Sweep,
    /// The Voice lanes archetype in its note picture form: the notes that go
    /// in and the notes that come out, on one picture (module-faces.md, The
    /// note picture).
    Notes,
    /// The State space archetype in its shape form: the still shape a
    /// system moves on, the last stretch of its path, and where it is now
    /// (module-faces.md, The shape form).
    StateSpace,
    /// The State space archetype as a split picture: the values a system
    /// settles on, at every setting of one control (module-faces.md, The
    /// split picture).
    Splits,
}

impl FaceKind {
    /// The words a screen reader hears for the kind, after the module's
    /// name: "Multimode Filter response curve" (module-faces.md, rule 2).
    pub const fn words(self) -> &'static str {
        match self {
            Self::ResponseCurve => "response curve",
            Self::NumberLine => "number line",
            Self::PhaseRing => "phase ring",
            Self::Taps => "taps",
            Self::Chain => "chain",
            Self::ChordKeys => "keyboard",
            Self::Body => "body",
            Self::Rows => "rows",
            Self::Contour => "contour",
            Self::Bar => "bar",
            Self::Lamps => "lamp column",
            Self::Voices => "voice cells",
            Self::Fan => "voice fan",
            Self::Transfer => "transfer curve",
            Self::Waveform => "waveform",
            Self::TimeTrace => "time trace",
            Self::Split => "sum and difference",
            Self::Slopes => "spectrum slope",
            Self::Sweep => "frequency path",
            Self::Notes => "note picture",
            Self::StateSpace => "state space",
            Self::Splits => "split picture",
        }
    }
}

/// One face: its archetype, its handles, the display values it reads, and
/// what its archetype needs from the module.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FaceSpec {
    /// The archetype.
    pub kind: FaceKind,
    /// Handles that edit the module's parameters, each with a knob twin on
    /// the same panel (module-faces.md, rule 1).
    pub handles: &'static [Handle],
    /// The display values it shows: only what no port carries.
    pub reads: &'static [&'static str],
    /// The choice parameter that is the module's mode, if it has one: the
    /// face's name ends with its choice, and its picture follows it
    /// (module-faces.md, Modes).
    pub mode: Option<&'static str>,
    /// What it draws, and what it needs from the module to draw it.
    pub draws: FaceDraw,
}

/// A handle on a face: the parameter along its main axis, and the one across
/// it, if any. Both are parameter names of the module.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Handle {
    /// The parameter along the main axis: frequency on the response curve.
    pub along: &'static str,
    /// The parameter on the second axis: resonance or gain on the response
    /// curve. `None` for a handle that moves along one axis only.
    pub across: Option<&'static str>,
    /// The parameter on the second axis in the modes that hide `across`, as
    /// the Comb Filter's Depth takes Feedback's place in Notches. The
    /// registry refuses it without `across`, and where both could show.
    pub instead: Option<&'static str>,
    /// True when its one axis is up and down, as the Delay's Feedback mark
    /// is: a drag moves `along` by the pointer's upward movement, and a
    /// sideways drag changes nothing (module-faces.md, The taps face). The
    /// registry refuses it with `across`.
    pub level: bool,
}

impl Handle {
    /// A handle on one axis.
    pub const fn along(along: &'static str) -> Self {
        Self {
            along,
            across: None,
            instead: None,
            level: false,
        }
    }

    /// A handle on two axes.
    pub const fn both(along: &'static str, across: &'static str) -> Self {
        Self {
            along,
            across: Some(across),
            instead: None,
            level: false,
        }
    }

    /// A handle on two axes, whose second is `across`, or `instead` in the
    /// modes that hide `across`.
    pub const fn either(along: &'static str, across: &'static str, instead: &'static str) -> Self {
        Self {
            along,
            across: Some(across),
            instead: Some(instead),
            level: false,
        }
    }

    /// A handle that moves up and down only, on the parameter `along`.
    pub const fn level(along: &'static str) -> Self {
        Self {
            along,
            across: None,
            instead: None,
            level: true,
        }
    }

    /// Its parameter names: `along`, then `across` if it has one.
    pub fn params(&self) -> impl Iterator<Item = &'static str> + use<> {
        std::iter::once(self.along).chain(self.across).chain(self.instead)
    }
}

/// The magnitude of one response of a module, in dB: the module's parameter
/// values, the response's index in [`FaceDraw::ResponseCurve::responses`], a
/// frequency in Hz, and the sample rate. It runs on the control thread when
/// a parameter changes, never on the audio thread. NaN means the response is
/// not there in the module's mode, as Crossover's mid band with two bands,
/// so the face does not draw it.
pub type Magnitude = fn(&[f32], usize, f32, f32) -> f32;

/// Where a response curve has a peak narrower than its even points, in Hz:
/// the module's parameter values and the sample rate. The face puts a point
/// on each, so the peak is drawn to its full height, as Formant's are
/// (module-faces.md, The curve's points). It runs on the control thread,
/// with the magnitude.
pub type ResponsePeaks = fn(&[f32], f32) -> Vec<f32>;

/// Where a response curve turns, in Hz, low to high: every peak and every
/// floor, by turns, of a curve that may have more of them than it has points,
/// as the Comb Filter's teeth. The module's parameter values and the sample
/// rate. The face draws each tooth that has room, and the line of the peaks
/// over a fill where they crowd (module-faces.md, A curve with many teeth).
/// It runs on the control thread, with the magnitude.
pub type ResponseTurns = fn(&[f32], f32) -> Vec<f32>;

/// The levels of a response at many places at once: the module's parameter
/// values, the response's index, the places in Hz, and the sample rate. It
/// gives what the magnitude gives at each place, and runs on the control
/// thread (module-faces.md, The live curve).
pub type ResponseLevels = fn(&[f32], usize, &[f32], f32) -> Vec<f32>;

/// What a ruler of a number line reads in, for its tick labels and its
/// spacing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RulerUnit {
    /// A plain number.
    Value,
    /// Decibels.
    Decibels,
    /// Pitch, 0.1 per octave, 0 at middle C (ADR-0007).
    Pitch,
    /// Hertz, ticked by the logarithm of the frequency.
    Hertz,
}

/// One ruler of a number line: the values at its two ends, and its unit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ruler {
    /// The values at the left and right ends.
    pub range: [f32; 2],
    /// What it reads in.
    pub unit: RulerUnit,
}

/// A value a number line face draws from a module's parameters: a
/// constant's output, or a conversion. Runs on the control thread when a
/// parameter changes, never on the audio thread.
pub type LineValue = fn(&[f32], f32) -> f32;

/// The picture a number line draws, by what the module does to its values
/// (module-faces.md, the number line rows). Every name is a port or a
/// parameter of the module, which the registry checks.
#[derive(Debug, Clone, Copy)]
pub enum LineForm {
    /// Walking: an arrow from 0 to A, then B from A's head, to the output
    /// (Add, Subtract).
    Walk {
        /// The first input.
        a: &'static str,
        /// The second input.
        b: &'static str,
        /// True when B is taken away, so its arrow points back.
        negate_b: bool,
        /// The output.
        output: &'static str,
    },
    /// A over B, with a line at zero and the module's guard and clip counts
    /// (module-faces.md, Divide near zero).
    Quotient {
        /// The dividend.
        a: &'static str,
        /// The divisor.
        b: &'static str,
        /// The output.
        output: &'static str,
    },
    /// One value set by a parameter: the output's dot is the handle
    /// (Constant, Level Constant, Pitch Constant, Macro). `value` gives the
    /// output from the parameters, so the handle sits where the value is
    /// set, not where the last reading was.
    Constant {
        /// The output.
        output: &'static str,
        /// The output for the parameters (the sample rate is unused).
        value: LineValue,
    },
    /// Two rulers on one scale, input above and output below, with a line
    /// from the input's dot to the output's, and the offset as an arrow on
    /// the output ruler (Scale; module-faces.md, G26).
    Scale {
        /// The input.
        input: &'static str,
        /// The output.
        output: &'static str,
        /// The output for an input value, with no offset: where the offset's
        /// arrow starts.
        scaled: LineValue,
    },
    /// Two rulers on one scale, input above and output below, with a band on
    /// each: the input's from the `in_low` parameter to `in_high`, the
    /// output's from `out_low` to `out_high`, and a handle on each of the
    /// four ends (Remap; module-faces.md, G26).
    Remap {
        /// The input.
        input: &'static str,
        /// The output.
        output: &'static str,
    },
    /// Two rulers in two units, input above and output below; the output
    /// ruler is the input ruler's image under `map`, so its spacing shows
    /// the conversion (Convert; module-faces.md, G26).
    Convert {
        /// The input.
        input: &'static str,
        /// The output.
        output: &'static str,
        /// The input ruler and the output ruler's unit, by the parameters.
        rulers: fn(&[f32]) -> (Ruler, RulerUnit),
        /// The output for an input value.
        map: LineValue,
    },
    /// A value wrapped or folded into 0 to 1, on a fixed axis with the 0
    /// to 1 zone shaded (Phase Wrap and Fold; module-faces.md, G22).
    Wrap {
        /// The input.
        input: &'static str,
        /// The output.
        output: &'static str,
        /// The axis's two ends: part of the picture, so a behaviour
        /// constant.
        axis: [f32; 2],
    },
    /// A pitch on an axis of pitch, two octaves wide, ticked at the notes of
    /// the scale the module follows (Pitch Quantiser, Pitch Math;
    /// module-faces.md, The pitch line).
    Pitch(PitchLineDraw),
}

impl LineForm {
    /// The inputs whose values it draws, in order.
    pub fn inputs(&self) -> Vec<&'static str> {
        match *self {
            Self::Walk { a, b, .. } | Self::Quotient { a, b, .. } => vec![a, b],
            Self::Scale { input, .. }
            | Self::Remap { input, .. }
            | Self::Convert { input, .. }
            | Self::Wrap { input, .. } => vec![input],
            Self::Pitch(draw) => vec![draw.input],
            Self::Constant { .. } => Vec::new(),
        }
    }

    /// The output whose value it draws.
    pub fn output(&self) -> &'static str {
        match *self {
            Self::Walk { output, .. }
            | Self::Quotient { output, .. }
            | Self::Constant { output, .. }
            | Self::Scale { output, .. }
            | Self::Remap { output, .. }
            | Self::Convert { output, .. }
            | Self::Wrap { output, .. } => output,
            Self::Pitch(draw) => draw.output,
        }
    }
}

/// A Euclidean pattern from a module's parameters: its number of steps
/// and its hits, one bit per step from bit 0, as the module plays them.
pub type StepPattern = fn(&[f32]) -> (u32, u32);

/// What a taps picture reads of the transport, in `f64` as the transport
/// keeps it, so a time from it equals the module's own (module-faces.md,
/// The taps face).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tempo {
    /// Beats per minute.
    pub bpm: f64,
    /// Quarter notes in a bar: 4 in 4/4, 3 in 6/8.
    pub quarters_per_bar: f64,
}

/// A module's own time from its parameters, the tempo, and the sample
/// rate: the time T in seconds that its echoes move to, and whether a limit
/// or a floor holds it. It allocates nothing, so the module's `process`
/// takes its time from the same code on every frame (module-faces.md, The
/// taps face).
pub type TapsTime = fn(&[f32], Tempo, f64) -> (f64, bool);

/// A module's own picture of its echoes, from its parameters, the tempo,
/// and the sample rate: the time from its [`TapsTime`], the stems, and
/// each handle's place. It runs on the control thread when a parameter
/// changes, never on the audio thread (module-faces.md, The taps face).
pub type TapsStems = fn(&[f32], Tempo, f64) -> TapsPicture;

/// Where each choice of a choice handle sits: from the parameters, the
/// tempo, and the choice's index, its time in seconds, before any hold, as
/// the Delay's Note gives a note's own length (module-faces.md, A choice as
/// a handle's twin).
pub type ChoicePlace = fn(&[f32], Tempo, usize) -> f64;

/// A taps face's picture, from the module's own function.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TapsPicture {
    /// T, the time the module moves to, in seconds, from its [`TapsTime`].
    pub time: f64,
    /// True when a limit or a floor holds T.
    pub held: bool,
    /// The echoes, in time order, before any merge.
    pub stems: Vec<Stem>,
    /// A falling envelope after the stems, as the Reverb's tail; `None`
    /// for a module of echoes alone.
    pub tail: Option<Tail>,
    /// Each handle's place, (seconds, level), in the order of
    /// [`FaceSpec::handles`].
    pub handles: Vec<[f32; 2]>,
    /// The stem each handle sits on, by its index in `stems`, in the
    /// order of [`FaceSpec::handles`]: `None` for a handle on no stem, as
    /// a held time's handle at its knob or the hollow mark. A stem that
    /// holds a handle never merges (module-faces.md, Close stems merge).
    pub handle_stems: Vec<Option<usize>>,
    /// The handle drawn as the hollow mark, by its place in
    /// [`FaceSpec::handles`]: the Delay's Feedback in Reverse and Shimmer,
    /// the level the next pass comes back at. `None` on most faces.
    pub hollow: Option<usize>,
}

/// One echo on a taps face.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stem {
    /// When it comes back, in seconds.
    pub time: f32,
    /// Its level, linear and signed: below 0 it hangs below the axis,
    /// hollow.
    pub level: f32,
    /// True for a later repeat, drawn in the face's dim token; false for
    /// the first repeat, in the audio role's colour.
    pub faded: bool,
}

/// A falling envelope on a taps face, in seconds: from its level 1 point
/// to -60 dB.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tail {
    /// Where it starts at full level.
    pub from: f32,
    /// Where it reaches -60 dB.
    pub to: f32,
    /// The share of it, from its start, drawn bright, from 0 to 1: after
    /// it the line fades to the dim colour by its end, as a module's
    /// damping makes the high frequencies die first. 1 for none.
    pub bright: f32,
}

/// The picture a phase ring draws, by what the module reads and makes
/// (module-faces.md, Which phase ring is which). Every name is a port, a
/// parameter, or a display value of the module, which the registry checks.
#[derive(Debug, Clone, Copy)]
pub enum RingForm {
    /// One ring: a phase the module makes, read from its output (Phase,
    /// Clock, Transport's bar phase). `words` names it in the spoken line,
    /// as "Cycle phase" or "Bar phase".
    One {
        /// The output whose phase it shows.
        output: &'static str,
        /// What the spoken line calls the phase.
        words: &'static str,
        /// True when the phase is the transport's, so the line says where
        /// it comes from: "from the transport" (Clock).
        from_transport: bool,
        /// The gate output that is low while the phase stands still, so the
        /// line says "Stopped." (Clock to Phase).
        running: Option<&'static str>,
        /// The phase input whose cable the module follows. While it has
        /// one, a thin ring outside shows the phase that comes in (Phase
        /// Generator).
        follows: Option<&'static str>,
    },
    /// Two rings: the phase input outside, the output phase inside (Phase
    /// Shift).
    Two {
        /// The phase input.
        input: &'static str,
        /// The output phase.
        output: &'static str,
    },
    /// One ring of steps: hits, rests, and the step it is on (Euclidean
    /// Rhythm; G21). In Phase mode the hand is the input's phase; in Clock
    /// mode the step the module counts, which it publishes as `step`.
    Euclid {
        /// The phase input.
        input: &'static str,
        /// The choice parameter that is Phase (0) or Clock (1).
        source: &'static str,
        /// The display value of the step it is on, counted from 1.
        step: &'static str,
        /// The pattern, from the module's own Euclidean function.
        pattern: StepPattern,
    },
    /// One ring of the phase input, with a dot at each place where the
    /// output starts again and the ratio in the middle (Phase Ratio).
    Ratio {
        /// The phase input.
        input: &'static str,
        /// The output phase.
        output: &'static str,
        /// The display value of the input's cycle it is in, counted from 1,
        /// of the cycles after which the output meets the input again.
        turn: &'static str,
    },
    /// One ring of the phase input in equal parts, with the part that plays
    /// lit and its number in the middle (Phase Split).
    Split {
        /// The phase input.
        input: &'static str,
        /// The display value that counts the parts as the module plays
        /// them, with modulation counted.
        parts_now: &'static str,
        /// How many parts there are, and the part a phase is in, counted
        /// from 0, by the module's own function.
        part: PartOf,
    },
    /// One dot for each of the module's phases, on one ring (Coupled
    /// Phases).
    Runners {
        /// The output phases, in order.
        outputs: [&'static str; RUNNERS],
        /// The trigger display of each, lit when it starts a cycle.
        fired: [&'static str; RUNNERS],
        /// The display value of how many of them last fired together.
        together: &'static str,
    },
}

/// How many phases [`RingForm::Runners`] draws.
pub const RUNNERS: usize = 4;

/// The number of parts at a module's parameters, and the part a phase is in,
/// counted from 0.
pub type PartOf = fn(&[f32], f32) -> (usize, usize);

impl RingForm {
    /// The phase input it draws, if it has one.
    pub fn input(&self) -> Option<&'static str> {
        match *self {
            Self::One { follows, .. } => follows,
            Self::Two { input, .. }
            | Self::Euclid { input, .. }
            | Self::Ratio { input, .. }
            | Self::Split { input, .. } => Some(input),
            Self::Runners { .. } => None,
        }
    }

    /// The output phase it draws, if it draws one.
    pub fn output(&self) -> Option<&'static str> {
        match *self {
            Self::One { output, .. } | Self::Two { output, .. } | Self::Ratio { output, .. } => Some(output),
            Self::Euclid { .. } | Self::Split { .. } | Self::Runners { .. } => None,
        }
    }

    /// Every output it reads: its phase, or each runner's, and the gate that
    /// says whether it runs.
    pub fn outputs(&self) -> Vec<&'static str> {
        match *self {
            Self::Runners { outputs, .. } => outputs.to_vec(),
            _ => self.output().into_iter().chain(self.running()).collect(),
        }
    }

    /// The display values it reads, which its face must name.
    pub fn reads(&self) -> Vec<&'static str> {
        match *self {
            Self::One { .. } | Self::Two { .. } => Vec::new(),
            Self::Euclid { step, .. } => vec![step],
            Self::Ratio { turn, .. } => vec![turn],
            Self::Split { parts_now, .. } => vec![parts_now],
            Self::Runners { fired, together, .. } => fired.into_iter().chain([together]).collect(),
        }
    }

    /// The gate output that says whether its phase runs, if it has one.
    pub fn running(&self) -> Option<&'static str> {
        match *self {
            Self::One { running, .. } => running,
            _ => None,
        }
    }
}

/// One tone of a bell, as its module plays it: a mode, or a pair of modes
/// that beat (module-faces.md, The bells form).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BodyTone {
    /// Its pitch as a ratio to the note.
    pub ratio: f32,
    /// How loud it is in the module's table, for a blow that wakes every mode
    /// alike.
    pub level: f32,
    /// For a pair, how many times a second it beats; `None` for one mode.
    pub beat: Option<f32>,
    /// For a pair, the upper mode's level as a share of the lower's, as the
    /// module mixes them; 0 for one mode.
    pub upper: f32,
}

/// What the bells form reads from its module (module-faces.md, The bells
/// form).
#[derive(Debug, Clone, Copy)]
pub struct BodyTones {
    /// The chosen instrument's tones, lowest first, by the module's
    /// parameters: from the same tables and the same beat as its sound.
    pub tones: fn(&[f32]) -> Vec<BodyTone>,
    /// The parameter that sets how fast the pairs beat: the handle's twin.
    pub beats: &'static str,
    /// The parameter of the mallet, which the ring at the body's edge shows.
    pub hardness: &'static str,
}

/// What a face's archetype needs from its module.
#[derive(Debug, Clone, Copy)]
pub enum FaceDraw {
    /// A response curve computed from the parameters.
    ResponseCurve {
        /// The outputs that have a response, in output order.
        responses: &'static [&'static str],
        /// The magnitude of each response.
        magnitude: Magnitude,
        /// The axis's dB range, bottom and top: what the picture means, so
        /// part of the face, not a token. A line outside it is cut at the
        /// edge (module-faces.md, Past the axis).
        range_db: [f32; 2],
        /// True to draw every response the mode has, as Crossover draws each
        /// band; false to draw each patched output's, and the first when
        /// none is patched, as Multimode Filter does (module-faces.md, Multimode Filter's responses).
        every_response: bool,
        /// The places of its narrow peaks, for a curve with peaks narrower
        /// than its even points, as Formant's; `None` for the rest.
        peaks: Option<ResponsePeaks>,
        /// Every place the curve turns, for a curve with many teeth; `None`
        /// for the rest.
        turns: Option<ResponseTurns>,
        /// The same levels as `magnitude`, for many places at once, for a
        /// module that works out one thing for the whole curve, as Formant's
        /// trim; `None` asks `magnitude` for each place.
        whole: Option<ResponseLevels>,
        /// Its own words after its name, through the panel's spoken path,
        /// as Formant lists its peaks; `None` speaks the handle settings
        /// (module-faces.md, A face on a tile).
        line: Option<super::PanelText>,
    },
    /// A response measured from an output's spectrum probe, as Spectrum's
    /// face draws it (module-faces.md, Spectrum's face).
    Measured {
        /// The output whose spectrum it draws.
        output: &'static str,
    },
    /// A number line: values on an axis in the ports' units
    /// (module-faces.md, the number line).
    NumberLine {
        /// What it draws.
        form: LineForm,
    },
    /// A phase ring: where a cycle is (module-faces.md, Which phase ring is
    /// which).
    PhaseRing {
        /// What it draws.
        form: RingForm,
    },
    /// Stems on a log time axis: when a sound comes back, and how loud
    /// (module-faces.md, The taps face). Its face reads `time_now`.
    Taps {
        /// The module's own time, from the code its `process` runs.
        time: TapsTime,
        /// The module's own picture of its echoes.
        stems: TapsStems,
        /// Its words, through the panel's spoken path, from the same
        /// reading as a readout.
        line: super::PanelText,
        /// The time axis's ends in seconds, logarithmic: what the picture
        /// means, so part of the face, not a token.
        axis: [f32; 2],
        /// True for a face whose picture follows the tempo, the Delay's and
        /// the Simple Delay's. It puts the tempo and the quarter notes in a
        /// bar in the picture's cache key, which also picks the faces a
        /// tempo ramp fills again on the live frames (module-faces.md, The
        /// taps face, Drawing).
        follows_tempo: bool,
        /// True for a face that draws beat ticks at the tempo, the Delay's.
        /// It follows the tempo too, or its ticks would not follow a ramp.
        beats: bool,
        /// True when its stems can hang below the axis, as the Diffuser's
        /// do: its axis sits at the plot's middle at every setting, so the
        /// picture does not jump when a level changes sign.
        signed: bool,
        /// Where each choice of a choice handle sits, for a face whose
        /// handle twins a choice, as the Delay's Note does.
        choice_place: Option<ChoicePlace>,
        /// The face's title band, in grid units from its top, where its
        /// mode stands, as on the Reverb; 0 for none (module-faces.md, The
        /// title band).
        band: u8,
        /// The display value of where a bright edge runs down the tail,
        /// from 0 at its start to 1 at its end, and 0 at rest, as the
        /// Reverb's runs while sound comes in (reverb.md, The running
        /// edge); `None` for a face with no edge.
        edge: Option<&'static str>,
    },
    /// A chain of learned notes and the moves between them, read from the
    /// module's read-out (module-faces.md, The chain form; telemetry.md,
    /// Module read-outs).
    Chain {
        /// How many words the module's read-out has.
        words: usize,
        /// Turns the read-out's words into the chain the face draws. The
        /// module owns the layout of its words; the face reads only this.
        chain: fn(&[u32]) -> ChainState,
    },
    /// Rows of steps stacked as they grow, read from the module's read-out
    /// (module-faces.md, The rows form; telemetry.md, Module read-outs).
    Rows(RowsDraw),
    /// A chord's notes on a keyboard, read from the module's read-out
    /// (module-faces.md, The chord keyboard; telemetry.md, Module
    /// read-outs).
    ChordKeys {
        /// How many words the module's read-out has.
        words: usize,
        /// Turns the read-out's words into the chord the face draws. The
        /// module owns the layout of its words; the face reads only this.
        chord: fn(&[u32]) -> ChordKeysState,
        /// The chord the set values make, from the parameters in the
        /// descriptor's order and the 12-note equal tuning, with no cable
        /// and no modulation: what sets the keyboard's width, and what a
        /// face with no running module draws.
        set: fn(&[f32]) -> ChordKeysState,
        /// The parameters whose modulation may widen the keyboard: while
        /// one is modulated, it never narrows.
        widens: &'static [&'static str],
        /// The set chord in the Chord Sequencer's terms, from the
        /// parameters in the descriptor's order, and its drop's words ("" for
        /// none): what the line under the face says, in the Sequencer's
        /// words.
        named: fn(&[f32]) -> (crate::Chord, &'static str),
        /// The input whose cable takes the place of the named root.
        root: &'static str,
    },
    /// What rings, the band it swings in, and where it is struck
    /// (module-faces.md, The body form). Its one handle, if it has one, is
    /// that place.
    Body {
        /// What rings, by the module's parameters.
        shape: fn(&[f32]) -> BodyShape,
        /// Where its handle stands, by the module's parameters: a share of the
        /// body from its left end, so half is its middle.
        place: fn(&[f32]) -> f32,
        /// The parameter that says how much of the sound comes from the body
        /// behind a string, which glows with it.
        glow: Option<&'static str>,
        /// The display value of its swing, from 0 at rest to 1.
        swing: &'static str,
        /// The display value of how long its note rings, in seconds; 0 before
        /// the module has run.
        rings: &'static str,
        /// The display value of how far the wires under a skin are thrown,
        /// from 0 at rest to 1, on a module that has them.
        rattle: Option<&'static str>,
        /// The display value of where the hand or the stick is, from 0 at the
        /// left to 1 at the right, on a module that a hand moves.
        moves: Option<&'static str>,
        /// The parameter of the mallet, which the ring round the handle
        /// shows, on a module that has a handle and a mallet.
        hardness: Option<&'static str>,
        /// The words at its corner, by the module's parameters.
        words: fn(&[f32]) -> BodyWords,
        /// A bell's tones and the parameter of their beat, which make it the
        /// bells form (module-faces.md, The bells form); `None` for every
        /// other body.
        tones: Option<BodyTones>,
    },
    /// The contour a gate starts, with handles on its corners and a dot
    /// where voice 1 is (module-faces.md, The contour form).
    Contour(ContourDraw),
    /// The beats of one bar, grouped as the time signature counts them, and
    /// where the transport is in it (module-faces.md, The bar form).
    Bar(BarDraw),
    /// A lamp beside each port of a routed group, lit for the one in use
    /// (module-faces.md, The lamp column).
    Lamps(LampsDraw),
    /// A cell for each voice the module sees: which are held, and which go
    /// to its output (module-faces.md, The voice cells).
    Voices(VoicesDraw),
    /// A dot for each voice, at the offset the module adds to it
    /// (module-faces.md, The voice fan).
    Fan(FanDraw),
    /// The input level across and the output level up, with a dot where
    /// the input lands (module-faces.md, The level form).
    Transfer(TransferDraw),
    /// The last seconds of the module's signals, scrolling to the left
    /// (module-faces.md, The time trace). Its lines come from scope probes.
    TimeTrace(TraceDraw),
    /// One cycle of the module's output, its handles, and a dot at the
    /// phase now (module-faces.md, The Waveform face).
    Waveform(WaveformDraw),
    /// An example tone and the difference and the sum it splits into
    /// (module-faces.md, The split face).
    Split(SplitDraw),
    /// A line for each choice of a list, from low frequencies to high
    /// (module-faces.md, The slopes face).
    Slopes(SlopesDraw),
    /// A frequency that moves from a start to an end, time across
    /// (module-faces.md, The sweep face).
    Sweep(SweepDraw),
    /// The notes that go in and the notes that come out, for an example
    /// (module-faces.md, The note picture).
    Notes(NotesDraw),
    /// The still shape a system moves on, the last stretch of its path, and
    /// where it is now (module-faces.md, The shape form). The path comes
    /// from a paired probe on two of its outputs.
    StateSpace(StateDraw),
    /// The values a system settles on, at every setting of one control
    /// (module-faces.md, The split picture).
    Splits(SplitsDraw),
}

/// What a transfer face needs from its module: a level's curve in dB, or a
/// signal's in its own units (module-faces.md, The level form, The signal
/// form).
#[derive(Debug, Clone, Copy)]
pub struct TransferDraw {
    /// What leaves for what comes in, by the module's parameters: its
    /// static curve. A level's is in dB, make-up included. NaN for none.
    pub curve: fn(&[f32], f32) -> f32,
    /// Where each handle stands, `[in, out]` in the axes' units, by the
    /// module's parameters and the handle's index in [`FaceSpec::handles`].
    pub places: fn(&[f32], usize) -> [f32; 2],
    /// Both axes' ends, low then high, in dB for a level and in the
    /// signal's units for a signal: what the picture means, so part of the
    /// face, not a token.
    pub range: [f32; 2],
    /// The face's title band, in grid units from its top; 0 for none.
    pub band: u8,
    /// What the axes measure, and what the face shows live.
    pub form: TransferForm,
}

/// What a transfer face's axes measure.
#[derive(Debug, Clone, Copy)]
pub enum TransferForm {
    /// Levels in dB, with a dot where the input lands, as the Dynamics'.
    Level(LevelForm),
    /// The signal itself, with the part of the curve the sound uses now
    /// drawn over it, as the Drive's and the Wave Shaper's.
    Signal(SignalForm),
}

impl TransferForm {
    /// The display values it draws live, which the face must read.
    pub const fn reads(&self) -> [&'static str; 2] {
        match self {
            Self::Level(form) => [form.level, form.reduction],
            Self::Signal(form) => [form.reach, form.reach],
        }
    }

    /// The level form, if it is one.
    pub const fn level(&self) -> Option<LevelForm> {
        match self {
            Self::Level(form) => Some(*form),
            Self::Signal(_) => None,
        }
    }

    /// The signal form's needs, if it is one.
    pub const fn signal(&self) -> Option<SignalForm> {
        match self {
            Self::Signal(form) => Some(*form),
            Self::Level(_) => None,
        }
    }
}

/// The point of a transfer curve a signal rests on, `[in, out]`, from a
/// module's parameter values.
pub type RestPoint = fn(&[f32]) -> [f32; 2];

/// The words beside a signal form's plot, one fact a line, from the
/// parameters and a function that gives parameter `index`'s value in its
/// knob's own words, so the face and the knob never read a value two ways
/// (module-faces.md, rule 8). The spoken line joins them with commas.
pub type SignalWords = fn(&[f32], &dyn Fn(usize) -> String) -> Vec<String>;

/// What a transfer face of a signal needs (module-faces.md, The signal
/// form).
#[derive(Debug, Clone, Copy)]
pub struct SignalForm {
    /// The display value of how far from 0 the input reaches now, in the
    /// signal's units: the curve between minus and plus that is in use.
    pub reach: &'static str,
    /// The point of the curve the signal rests on, `[in, out]`, marked with
    /// a cross; `None` for a module that cannot move it.
    pub centre: Option<RestPoint>,
    /// The handle that stands lifted over the cross, its point, tied to it
    /// (module-faces.md, A lifted handle); `None` for none.
    pub lifted: Option<usize>,
    /// The words beside the plot: the settings the handles set.
    pub words: SignalWords,
}

/// What a transfer face of a level needs (module-faces.md, The level form).
#[derive(Debug, Clone, Copy)]
pub struct LevelForm {
    /// The display value of the level the input reads now, in dB: where
    /// the dot stands across.
    pub level: &'static str,
    /// The display value of the gain the module takes off now, in dB, 0 or
    /// less: with the level and the make-up, where the dot stands up, so
    /// the dot shows what the module does, attack and release included.
    pub reduction: &'static str,
    /// The make-up the curve includes, in dB, by the module's parameters.
    pub makeup: fn(&[f32]) -> f32,
    /// True, by the module's parameters, when the curve is the gain the
    /// module applies against the level it reads, not the level that
    /// leaves: a ducker's, whose level comes from its sidechain, and whose
    /// output level depends on another signal (module-faces.md, The level
    /// form, Gain against the key).
    pub gain: fn(&[f32]) -> bool,
}

/// Where a waveform face's cycle comes from.
#[derive(Debug, Clone, Copy)]
pub enum WaveCycle {
    /// The parameters and the module's data, as the LFO's table: the output's
    /// value at a place from 0 to 1 across the cycle, in time. NaN past a
    /// place ends the line there.
    Params(fn(&[f32], &[crate::SlotData], f32) -> f32),
    /// The parameters and what the player drew, as the Additive's levels.
    Drawn(DrawnCycle),
}

/// A cycle made from a pattern the player draws (module-faces.md, The
/// Waveform face, The Additive's picture).
#[derive(Debug, Clone, Copy)]
pub struct DrawnCycle {
    /// The pattern slot it reads. A slot at its default gives that default.
    pub slot: &'static str,
    /// How many even steps the cycle is drawn in: enough for its highest
    /// partial.
    pub steps: usize,
    /// The cycle, by the module's parameters, the pattern, and the steps:
    /// its value at each step and at the end, so one more than the steps.
    pub cycle: fn(&[f32], &crate::Pattern, usize) -> Vec<f32>,
}

/// What a waveform face needs from its module (module-faces.md, The
/// Waveform face).
#[derive(Debug, Clone, Copy)]
pub struct WaveformDraw {
    /// One cycle of the output.
    pub wave: WaveCycle,
    /// Where handle `n` stands, by the module's parameters: its place
    /// across the cycle, from 0 to 1, and its height in the output's units.
    pub handle: fn(&[f32], usize) -> [f32; 2],
    /// The phase at the face's left edge, by the module's parameters: 0
    /// for most shapes, and 0.5 for a ramp, which is drawn from its jump,
    /// so one whole rise or fall spans the face. `wave` and `handle` are
    /// in the face's places already; the dot and a captured cycle, which
    /// come in phase, move by it (module-faces.md, The Waveform face).
    pub start: fn(&[f32]) -> f32,
    /// The axis's bottom and top, in the output's units: what the picture
    /// means, so part of the face, not a token.
    pub range: [f32; 2],
    /// The display value of the phase now, from 0 to 1, which the dot
    /// rides; `None` for a face with no dot, as an audio-rate oscillator's,
    /// whose dot would blur.
    pub phase: Option<&'static str>,
    /// The display value of what goes out now, for a picture of what comes
    /// out over the phase that comes in: the face's whole line then says
    /// both, "Input 0.37, output 0.74" (Phase Mirror); `None` for a cycle.
    pub out: Option<&'static str>,
    /// The voice display of the pitch each voice sounds, in pitch units
    /// (ADR-0007), which the face writes as note names; `None` for none.
    pub notes: Option<&'static str>,
    /// True, by the module's parameters, while the face has a row of words
    /// under its picture. Without one the picture takes the row's height
    /// (module-faces.md, The Waveform face, The row of words).
    pub row: fn(&[f32]) -> bool,
    /// Its own words at the right of the row, as the LFO names the table
    /// its Wavetable shape reads; `None` for none, and an empty string says
    /// nothing.
    pub words: Option<super::PanelText>,
    /// Whether `words` stand at the left of the row, as a module's readout
    /// does, and not at its right.
    pub words_left: bool,
    /// A second wave, drawn thin and faint under the first on the same axis:
    /// what goes in, as the input of the Subharmonic. `None` for none. As in
    /// `wave`, NaN past a place ends the line there.
    pub under: Option<fn(&[f32], f32) -> f32>,
    /// A place across the face, from 0 to 1, marked by a short tick on its
    /// floor, by the module's parameters; `None` for none.
    pub tick: Option<fn(&[f32]) -> f32>,
    /// One sentence on how the picture is drawn, for one that differs from
    /// the sound on purpose, as the Bit Reducer's: its hover text and its
    /// spoken description say it. `None` for none.
    pub note: Option<&'static str>,
    /// Where the cycle is now, in words at the left of the row and in the
    /// whole line, for a cycle too slow to see move, as the LFO's in
    /// Time: "1 h 12 min into 3 h". It reads the phase from the displays.
    /// `None` for none, and an empty string says nothing.
    pub place: Option<super::PanelText>,
    /// The parameters its spoken line says, in order, while each shows.
    pub said: &'static [&'static str],
    /// How the face takes the cycle from the engine while a cable bends the
    /// phase, which the parameters cannot say; `None` draws from the
    /// parameters always.
    pub capture: Option<WaveCapture>,
    /// A table's waves, standing one behind another, in place of the one
    /// cycle `wave` gives: the parameters cannot say what a table holds, so
    /// the face reads it as the module does. `None` for every other face.
    pub stack: Option<WaveStack>,
}

/// What a waveform face draws as a stack of waves (module-faces.md, A
/// table's waves).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WaveStack {
    /// The data slot of the wavetable.
    pub table: &'static str,
    /// The parameter, from 0 to 1, that picks the wave: 0 the first, 1 the
    /// last. The face's one handle moves it.
    pub position: &'static str,
}

/// Where a waveform face captures its cycle from: a pair probe on the
/// module's own phase output and its wave output, cut where the phase
/// wraps (module-faces.md, The Waveform face, Captured).
#[derive(Debug, Clone, Copy)]
pub struct WaveCapture {
    /// The input whose cable means the cycle is captured.
    pub input: &'static str,
    /// The output of the phase the wave uses, from 0 to 1.
    pub phase: &'static str,
    /// The output the face draws.
    pub out: &'static str,
}

/// What a bar face needs from its module (module-faces.md, The bar form):
/// the transport's place in its bar, or a count of steps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BarDraw {
    /// The beats of one bar, from the Transport.
    Transport {
        /// The display value of where the transport is: the bar from 0
        /// plus the bar phase, in one value so the two always agree.
        place: &'static str,
        /// The display value that is 1 while the transport runs.
        running: &'static str,
        /// The beat display the face stands for, if any: the face shows
        /// the beat, so the tile draws no light for it, and a sub-patch can
        /// still expose it, where it draws as a light.
        beat: Option<&'static str>,
    },
    /// A count of steps in rows of 16, from a step display and a count
    /// parameter (module-faces.md, Counting steps).
    Steps {
        /// The display value of the step now, counted from 1.
        step: &'static str,
        /// The whole-number parameter that says how many steps there are.
        steps: &'static str,
        /// The whole-number parameter, from 0, of the one step that goes
        /// through, for a count of pulses that lets one in each group
        /// through (module-faces.md, Counting pulses). A larger value
        /// means the last. `None` for a plain count.
        fires: Option<&'static str>,
    },
}

impl BarDraw {
    /// The display value of the transport's place, if it draws one.
    pub const fn place(&self) -> Option<&'static str> {
        match self {
            Self::Transport { place, .. } => Some(place),
            Self::Steps { .. } => None,
        }
    }

    /// The trigger display the face stands for, if any.
    pub const fn beat(&self) -> Option<&'static str> {
        match self {
            Self::Transport { beat, .. } => *beat,
            Self::Steps { .. } => None,
        }
    }

    /// The display the face stands for where it is exposed, if any: the
    /// Transport's beat, drawn as a light, or a counter's step, drawn as a
    /// readout (module-faces.md, The bar form and Counting steps).
    pub const fn shown(&self) -> Option<&'static str> {
        match self {
            Self::Transport { beat, .. } => *beat,
            Self::Steps { step, .. } => Some(step),
        }
    }
}

/// What a contour face needs from its module (module-faces.md, The contour
/// form).
#[derive(Debug, Clone, Copy)]
pub struct ContourDraw {
    /// The shape, by the module's parameters.
    pub contour: fn(&[f32]) -> Contour,
    /// The stage each handle stands on, one per handle, in handle order.
    pub parts: &'static [ContourPart],
    /// The display value of where voice 1 is: the stage's number plus how
    /// far through it, 0 at idle ([`ContourPart`]).
    pub place: &'static str,
    /// The face's title band, in grid units from its top: the only place a
    /// control may stand on a face, and the plot starts below it
    /// (module-faces.md, The contour form, The mode and Loop sit on the
    /// face).
    pub band: u8,
    /// The level display the face stands for, if any: the face shows it as
    /// its dots, so the tile draws no light for it, and a sub-patch can
    /// still expose it, where it draws as a light (module-faces.md, The
    /// contour form, The level).
    pub level: Option<&'static str>,
}

/// The words at the corner of a body face: the one thing a player most needs to
/// know now (module-faces.md, The body form).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BodyWords {
    /// A word for the value of `rings`, and that time: "Rings 720 ms". Nothing
    /// before the module has run.
    Time(&'static str),
    /// One word alone: "Growls".
    Says(&'static str),
    /// A number of something: "8 players".
    Counts(u8, &'static str),
    /// No words: the readout says what matters, as a hi-hat's "Closed".
    Nothing,
}

/// What rings on a body face: its outline, and how it swings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BodyShape {
    /// A bar free at both ends, over two cords.
    Bar,
    /// A tube hung by its top.
    Tube,
    /// A bowl on its foot.
    Bowl,
    /// A tine held at one end.
    Tine,
    /// A string from its bridge, on the left, to its nut, over a body.
    String,
    /// A drum's round skin, seen from above. Its left end is the rim.
    Skin {
        /// Whether wires lie under it, as a snare drum's do.
        wires: bool,
    },
    /// A closed shell that a hand shakes, with beads in it.
    Shell {
        /// How many beads are drawn. They stand for many more.
        beads: u8,
        /// How large it is, in percent of the largest: 55 to 100.
        size: u8,
    },
    /// The part of a string next to its bridge, with the bows that cross it.
    Bowed {
        /// How many bows cross it. None is a string that the hand plucks.
        bows: u8,
        /// How hard a bow presses, in percent of what the string bears.
        weight: u8,
        /// Whether a bow has ends, and turns there.
        turns: bool,
    },
    /// A string section's six strings, one above another, the chosen one
    /// drawn whole with the bows that cross it (bowed-string.md, Face).
    Section {
        /// The instruments' names, one a row, from the top.
        rows: &'static [&'static str],
        /// The row of the instrument in use.
        chosen: u8,
        /// How many bows cross it. None is a string that the hand plucks.
        bows: u8,
        /// How hard a bow presses, in percent of what the string bears.
        weight: u8,
        /// Whether a bow has ends, and turns there.
        turns: bool,
    },
    /// Two plates on a rod, seen from the side, which a foot opens and closes.
    Plates {
        /// The gap between them, in percent of the widest: 0 is closed.
        gap: u8,
    },
}

/// What a chord keyboard draws, decoded from a module's read-out: plain
/// data, so the app needs no module's word layout (module-faces.md, The
/// chord keyboard).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ChordKeysState {
    /// The root's pitch, for the R mark and the words.
    pub root: f32,
    /// How many notes the chord has, 0 to 4: the first `notes` of
    /// `pitches` are lit.
    pub notes: usize,
    /// The pitch of each voice, lowest first.
    pub pitches: [f32; 4],
}

/// The most notes a chain face draws: as many as a Melody Chain register holds.
pub const CHAIN_NOTES: usize = 32;

/// What a chain face draws, decoded from a module's read-out: plain data,
/// so the app needs no module's word layout (module-faces.md, The chain
/// form).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChainState {
    /// How many notes the register has, at most [`CHAIN_NOTES`].
    pub notes: usize,
    /// Each register note in cents from middle C, lowest first.
    pub cents: [i32; CHAIN_NOTES],
    /// The chance of each move out of the note now, in thousandths: the
    /// style and the learned moves together, as the pick used them.
    pub chances: [u16; CHAIN_NOTES],
    /// `counts[from][to]`: how many times note `to` was learned after note
    /// `from`. All 0 while the learned moves are set aside.
    pub counts: [[u16; CHAIN_NOTES]; CHAIN_NOTES],
    /// The note playing now, by its place in the register.
    pub now: Option<usize>,
    /// The note just heard while learning, until the next one.
    pub heard: Option<usize>,
    /// True while Learn is on.
    pub learning: bool,
    /// True when the last step found no scale note in the register.
    pub empty: bool,
}

impl Default for ChainState {
    /// An empty register with nothing playing.
    fn default() -> Self {
        Self {
            notes: 0,
            cents: [0; CHAIN_NOTES],
            chances: [0; CHAIN_NOTES],
            counts: [[0; CHAIN_NOTES]; CHAIN_NOTES],
            now: None,
            heard: None,
            learning: false,
            empty: false,
        }
    }
}

impl PartialEq for FaceDraw {
    /// Compares the visible form. Function addresses are not stable
    /// identities across codegen units, as for a shape's sampler.
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (
                Self::ResponseCurve {
                    responses: a,
                    range_db: ar,
                    every_response: ae,
                    ..
                },
                Self::ResponseCurve {
                    responses: b,
                    range_db: br,
                    every_response: be,
                    ..
                },
            ) => a == b && ar == br && ae == be,
            (Self::Measured { output: a }, Self::Measured { output: b }) => a == b,
            (Self::PhaseRing { form: a }, Self::PhaseRing { form: b }) => {
                std::mem::discriminant(a) == std::mem::discriminant(b)
                    && a.input() == b.input()
                    && a.outputs() == b.outputs()
                    && a.reads() == b.reads()
            }
            (Self::NumberLine { form: a }, Self::NumberLine { form: b }) => {
                std::mem::discriminant(a) == std::mem::discriminant(b)
                    && a.inputs() == b.inputs()
                    && a.output() == b.output()
            }
            (
                Self::Taps {
                    axis: a,
                    follows_tempo: af,
                    beats: ab,
                    signed: sa,
                    choice_place: ac,
                    band: an,
                    edge: ae,
                    ..
                },
                Self::Taps {
                    axis: b,
                    follows_tempo: bf,
                    beats: bb,
                    signed: sb,
                    choice_place: bc,
                    band: bn,
                    edge: be,
                    ..
                },
            ) => a == b && af == bf && ab == bb && sa == sb && ac.is_some() == bc.is_some() && an == bn && ae == be,
            (Self::Chain { words: a, .. }, Self::Chain { words: b, .. }) => a == b,
            (Self::ChordKeys { words: a, .. }, Self::ChordKeys { words: b, .. }) => a == b,
            (
                Self::Body {
                    glow: ag,
                    swing: a,
                    rings: ar,
                    rattle: at,
                    moves: am,
                    hardness: ah,
                    tones: an,
                    ..
                },
                Self::Body {
                    glow: bg,
                    swing: b,
                    rings: br,
                    rattle: bt,
                    moves: bm,
                    hardness: bh,
                    tones: bn,
                    ..
                },
            ) => {
                ag == bg
                    && a == b
                    && ar == br
                    && at == bt
                    && am == bm
                    && ah == bh
                    && an.map(|t| (t.beats, t.hardness)) == bn.map(|t| (t.beats, t.hardness))
            }
            (Self::Rows(a), Self::Rows(b)) => a == b,
            (Self::Contour(a), Self::Contour(b)) => a.parts == b.parts && a.place == b.place,
            (Self::Bar(a), Self::Bar(b)) => a == b,
            (Self::Lamps(a), Self::Lamps(b)) => a == b,
            (Self::Voices(a), Self::Voices(b)) => a.words == b.words,
            (Self::Fan(a), Self::Fan(b)) => a.amount == b.amount,
            (Self::Transfer(a), Self::Transfer(b)) => {
                a.range == b.range && a.form.reads() == b.form.reads() && a.band == b.band
            }
            (Self::Waveform(a), Self::Waveform(b)) => {
                a.range == b.range
                    && a.phase == b.phase
                    && a.notes == b.notes
                    && a.stack == b.stack
                    && a.capture.map(|c| (c.input, c.phase, c.out)) == b.capture.map(|c| (c.input, c.phase, c.out))
            }
            (Self::TimeTrace(a), Self::TimeTrace(b)) => a == b,
            (Self::Split(a), Self::Split(b)) => a == b,
            (Self::Slopes(a), Self::Slopes(b)) => a == b,
            (Self::Sweep(a), Self::Sweep(b)) => a == b,
            (Self::StateSpace(a), Self::StateSpace(b)) => a == b,
            (Self::Splits(a), Self::Splits(b)) => a == b,
            (Self::Notes(a), Self::Notes(b)) => {
                a.choice_place.is_some() == b.choice_place.is_some() && a.own_scale == b.own_scale && a.rows == b.rows
            }
            // Every variant named, so a new one fails to build here until
            // it says how it compares.
            (
                Self::ResponseCurve { .. }
                | Self::Measured { .. }
                | Self::NumberLine { .. }
                | Self::PhaseRing { .. }
                | Self::Taps { .. }
                | Self::Chain { .. }
                | Self::ChordKeys { .. }
                | Self::Body { .. }
                | Self::Rows(_)
                | Self::Contour(_)
                | Self::Bar(_)
                | Self::Lamps(_)
                | Self::Voices(_)
                | Self::Fan(_)
                | Self::Transfer(_)
                | Self::Waveform(_)
                | Self::TimeTrace(_)
                | Self::Split(_)
                | Self::Slopes(_)
                | Self::Sweep(_)
                | Self::Notes(_)
                | Self::StateSpace(_)
                | Self::Splits(_),
                _,
            ) => false,
        }
    }
}

impl Eq for FaceDraw {}

impl FaceDraw {
    /// The face's title band, in grid units from its top: the only place a
    /// control may stand on a face, and its plot starts below it. 0 for a
    /// face with none (module-faces.md, The title band).
    pub const fn band(&self) -> u8 {
        match self {
            Self::Contour(draw) => draw.band,
            Self::Taps { band, .. } => *band,
            Self::Transfer(draw) => draw.band,
            Self::Rows(draw) => draw.band,
            Self::ResponseCurve { .. }
            | Self::Measured { .. }
            | Self::NumberLine { .. }
            | Self::PhaseRing { .. }
            | Self::Chain { .. }
            | Self::ChordKeys { .. }
            | Self::Body { .. }
            | Self::Bar(_)
            | Self::Lamps(_)
            | Self::Voices(_)
            | Self::Fan(_)
            | Self::Waveform(_)
            | Self::TimeTrace(_)
            | Self::Split(_)
            | Self::Slopes(_)
            | Self::Sweep(_)
            | Self::Notes(_)
            | Self::StateSpace(_)
            | Self::Splits(_) => 0,
        }
    }
}

impl FaceSpec {
    /// The output a measured face draws, read from its probe.
    pub const fn measured_output(&self) -> Option<&'static str> {
        match self.draws {
            FaceDraw::Measured { output } => Some(output),
            FaceDraw::ResponseCurve { .. }
            | FaceDraw::NumberLine { .. }
            | FaceDraw::PhaseRing { .. }
            | FaceDraw::Taps { .. }
            | FaceDraw::Chain { .. }
            | FaceDraw::ChordKeys { .. }
            | FaceDraw::Body { .. }
            | FaceDraw::Rows(_)
            | FaceDraw::Contour(_)
            | FaceDraw::Bar(_)
            | FaceDraw::Lamps(_)
            | FaceDraw::Voices(_)
            | FaceDraw::Fan(_)
            | FaceDraw::Transfer(_)
            | FaceDraw::Waveform(_)
            | FaceDraw::TimeTrace(_)
            | FaceDraw::Split(_)
            | FaceDraw::Slopes(_)
            | FaceDraw::Sweep(_)
            | FaceDraw::Notes(_)
            | FaceDraw::StateSpace(_)
            | FaceDraw::Splits(_) => None,
        }
    }

    /// What a time trace face draws, if it is one.
    pub const fn time_trace(&self) -> Option<TraceDraw> {
        match self.draws {
            FaceDraw::TimeTrace(draw) => Some(draw),
            _ => None,
        }
    }

    /// What a state space face draws in its shape form, if it is one.
    pub const fn state_space(&self) -> Option<StateDraw> {
        match self.draws {
            FaceDraw::StateSpace(draw) => Some(draw),
            _ => None,
        }
    }

    /// True for a face that draws what it measures from probes, in the
    /// trace buffer: a measured response or a time trace. It moves on the
    /// frame budget and shows a snapshot under reduced motion.
    pub const fn is_measured(&self) -> bool {
        matches!(self.draws, FaceDraw::Measured { .. } | FaceDraw::TimeTrace(_))
    }

    /// The outputs whose response a computed curve draws; none for a
    /// measured face.
    pub const fn responses(&self) -> &'static [&'static str] {
        match self.draws {
            FaceDraw::ResponseCurve { responses, .. } => responses,
            FaceDraw::Measured { .. }
            | FaceDraw::NumberLine { .. }
            | FaceDraw::PhaseRing { .. }
            | FaceDraw::Taps { .. }
            | FaceDraw::Chain { .. }
            | FaceDraw::ChordKeys { .. }
            | FaceDraw::Body { .. }
            | FaceDraw::Rows(_)
            | FaceDraw::Contour(_)
            | FaceDraw::Bar(_)
            | FaceDraw::Lamps(_)
            | FaceDraw::Voices(_)
            | FaceDraw::Fan(_)
            | FaceDraw::Transfer(_)
            | FaceDraw::Waveform(_)
            | FaceDraw::TimeTrace(_)
            | FaceDraw::StateSpace(_)
            | FaceDraw::Splits(_)
            | FaceDraw::Split(_)
            | FaceDraw::Slopes(_)
            | FaceDraw::Sweep(_)
            | FaceDraw::Notes(_) => &[],
        }
    }

    /// Where the face places each choice of a handle on a choice, or `None`
    /// for a face that places none (module-faces.md, A choice as a handle's
    /// twin).
    pub const fn choice_place(&self) -> Option<ChoicePlace> {
        match self.draws {
            FaceDraw::Taps { choice_place, .. } => choice_place,
            FaceDraw::Notes(draw) => draw.choice_place,
            _ => None,
        }
    }

    /// Every parameter a handle edits, in handle order.
    pub fn handle_params(&self) -> impl Iterator<Item = &'static str> + use<> {
        let handles: &'static [Handle] = self.handles;
        handles.iter().flat_map(Handle::params)
    }
}
