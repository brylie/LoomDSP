//! Module faces on the canvas (module-faces.md, ADR-0053): a face's view in
//! the scene, its values, its layout, and its still picture.
//!
//! A face is a panel widget. The app gives the canvas what the face shows as
//! plain data: its handles in the scene, and its curves, handle places, and
//! words in the panel values. The canvas only draws them, hit-tests the
//! handles, and reports what the player does, as it does for every control
//! (ADR-0010).
//!
//! **Layout, not look.** The well's padding, the handle's size and target,
//! the focus inset, the legend, and the readout row are read from the definition's
//! `DARK` at compile time, because hit-testing uses them; a restyle moves no
//! handle and no target. Colours and line widths come from the borrowed
//! style (visual-system.md, How the definition is built).

pub mod bar;
pub mod bells;
pub mod body;
pub mod chain;
pub mod contour;
pub mod fan;
pub(crate) mod handle;
pub mod image;
pub mod lamps;
pub(crate) mod mallet;
pub mod notes;
pub mod number_line;
pub mod phase_ring;
pub mod rows;
pub mod slopes;
pub mod split;
pub mod splits;
pub mod state_space;
pub mod sweep;
pub mod taps;
pub mod time_trace;
pub mod transfer;
pub mod voices;
pub mod wave;
pub use handle::stand_apart;

use crate::trace::Segment;
use kudelma_style::{DARK, Style};
use kudelma_ui::paint::Shape;
use kudelma_ui_core::{Color, Point, Rect, Size};

/// The frequency at the left end of every response curve's axis, in Hz: what
/// the picture means, so a behaviour constant, not a token
/// (module-faces.md, The frequency axis).
pub const AXIS_LOW_HZ: f32 = 20.0;
/// The frequency at the right end of the axis, in Hz.
pub const AXIS_HIGH_HZ: f32 = 20_000.0;

/// How far a face keeps its handles in from its edges, in world units at
/// 100% zoom: layout.
pub const HANDLE_MARGIN: f32 = DARK.face_handle_margin();
/// A handle's side: layout, since its target is round it.
pub const HANDLE_SIZE: f32 = DARK.faces.handle.size;
/// The side of the square round a handle's centre that takes a press.
pub const HANDLE_TARGET: f32 = DARK.faces.handle.target;
/// The height of the row of readouts under a response curve.
pub const READOUT_ROW: f32 = DARK.faces.readout_row;
/// The height of a row of the legend under a response curve.
pub const LEGEND_ROW: f32 = DARK.faces.legend.row;
/// The length of a legend slot's sample of its output's line.
pub const LEGEND_SAMPLE: f32 = DARK.faces.legend.sample;
/// The room between a legend slot's sample and its name.
pub const LEGEND_GAP: f32 = DARK.faces.legend.gap;
/// How many legend slots share a row: what the legend is, not a look.
pub const LEGEND_COLUMNS: usize = 2;
/// The room between the well's edge and its text.
pub const WELL_PADDING: f32 = DARK.faces.well.padding;
/// How far a focused face's ring sits inside its area.
pub const FOCUS_INSET: f32 = DARK.faces.focus_inset;
/// A response curve's smallest size at 100% zoom, under which it shows its
/// spoken line as text.
pub const MIN_SIZE: [f32; 2] = DARK.faces.min.response_curve;

/// Which archetype a face draws (module-faces.md, the archetypes table).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Archetype {
    /// Magnitude on a log-frequency axis.
    #[default]
    ResponseCurve,
    /// An axis in the ports' units, or two rulers.
    NumberLine {
        /// True when each ruler has its name at its left, in a column of
        /// its own (Remap's In and Out).
        named: bool,
    },
    /// A track ring, an arc, and a hand, and what it keeps room for.
    PhaseRing(phase_ring::RingRoom),
    /// Stems on a logarithmic time axis (module-faces.md, The taps face).
    Taps {
        /// True to put its axis at the plot's middle, for stems that hang
        /// below it.
        signed: bool,
        /// The title band over the plot, in grid units, where the mode
        /// stands: 0 for none.
        band: u8,
    },
    /// Learned notes on a line and the moves between them (module-faces.md,
    /// The chain form).
    Chain,
    /// What rings, how far it swings, and where it is struck
    /// (module-faces.md, The body form).
    Body {
        /// True for a drum's round skin, whose handle the layout places on
        /// the circle, which the plot's shape sizes.
        round: bool,
    },
    /// Rows of steps stacked as they grow (module-faces.md, The rows form).
    Rows {
        /// The title band over the rows, in grid units, where the controls
        /// that say how they grow stand.
        band: u8,
    },
    /// The shape a gate starts, with handles on its corners
    /// (module-faces.md, The contour form).
    Contour {
        /// The title band over the plot, in grid units, where the mode and
        /// Loop stand.
        band: u8,
    },
    /// A cell for each voice a module sees (module-faces.md, The voice
    /// cells).
    Voices,
    /// A dot for each voice at its offset (module-faces.md, The voice fan).
    Fan,
    /// The beats of one bar as cells that fill as they play
    /// (module-faces.md, The bar form).
    Bar,
    /// A lamp beside each port of a routed group, lit for the one in use
    /// (module-faces.md, The lamp column). Its area is its ports' rows.
    Lamps {
        /// True beside outputs, false beside inputs.
        outputs: bool,
        /// The first routed port on its side.
        first: u8,
        /// How many ports it routes: one row each.
        rows: u8,
        /// True for a key column, whose cells are keys a key wide
        /// (module-faces.md, The lamp column, Keys).
        keys: bool,
        /// True when its ports draw their labels beside the cells
        /// (module-faces.md, The lamp column, Names).
        names: bool,
    },
    /// The input level across and the output level up, with a dot where
    /// the input lands (module-faces.md, The level form).
    Transfer {
        /// The title band over the plot, in grid units, where the mode
        /// stands.
        band: u8,
        /// True when the axis's two ends are written under the plot, as the
        /// level form's "−60 dB" and "0 dB", which keeps a label band
        /// there. The signal form has none: its words say its settings.
        ends: bool,
    },
    /// One cycle of a wave at its settings (module-faces.md, The Waveform
    /// face).
    Waveform,
    /// The last seconds of a module's signals, scrolling to the left
    /// (module-faces.md, The time trace).
    TimeTrace {
        /// True when a gate is lit in a lane under the plot, which makes
        /// the face taller at its smallest.
        lane: bool,
    },
    /// An example tone and the difference and the sum it splits into
    /// (module-faces.md, The split face).
    Split,
    /// A line for each choice of a list, from low frequencies to high
    /// (module-faces.md, The slopes face).
    Slopes,
    /// A frequency that moves from a start to an end, time across
    /// (module-faces.md, The sweep face).
    Sweep,
    /// The notes that go in and the notes that come out (module-faces.md,
    /// The note picture).
    Notes,
    /// The still shape a system moves on, its path, and where it is now
    /// (module-faces.md, The shape form).
    StateSpace {
        /// The colour of the output it draws across.
        signal: kudelma_style::SignalRole,
        /// How its path is drawn.
        path: state_space::PathForm,
    },
    /// The values a system settles on, at every setting of one control
    /// (module-faces.md, The split picture).
    Splits,
}

impl Archetype {
    /// Its smallest size at 100% zoom, under which it shows its spoken line
    /// as text: layout (module-faces.md, A face on a tile).
    pub const fn min_size(self) -> [f32; 2] {
        match self {
            Self::ResponseCurve => MIN_SIZE,
            Self::NumberLine { .. } => DARK.faces.min.number_line,
            Self::PhaseRing(phase_ring::RingRoom::Two) => [DARK.faces.min.phase_ring_two; 2],
            Self::PhaseRing(_) => [DARK.faces.min.phase_ring_one; 2],
            Self::Taps { .. } | Self::Split | Self::Slopes => DARK.faces.min.taps,
            Self::Chain => DARK.faces.min.chain,
            Self::Body { .. } => DARK.faces.min.body,
            Self::Rows { .. } => DARK.faces.min.rows,
            Self::Contour { .. } | Self::Transfer { .. } => DARK.faces.min.contour,
            Self::Bar => DARK.faces.min.bar,
            Self::Voices => DARK.faces.min.voices,
            Self::Fan => DARK.faces.min.fan,
            Self::Lamps { keys: false, .. } => [DARK.faces.lamp.cell; 2],
            Self::Lamps { keys: true, .. } => [DARK.faces.keys.width, DARK.faces.lamp.cell],
            Self::Waveform | Self::Sweep => DARK.faces.min.waveform,
            Self::Notes => DARK.faces.min.notes,
            Self::TimeTrace { lane: false } => DARK.faces.min.time_trace,
            Self::TimeTrace { lane: true } => DARK.faces.min.time_trace_lane,
            Self::StateSpace { .. } => [DARK.faces.min.state_space; 2],
            Self::Splits => DARK.faces.min.splits,
        }
    }

    /// Its title band over the plot, in grid units: 0 for a face with none
    /// (module-faces.md, The title band).
    pub const fn band(self) -> u8 {
        match self {
            Self::Contour { band } | Self::Taps { band, .. } | Self::Transfer { band, .. } | Self::Rows { band } => {
                band
            }
            Self::ResponseCurve
            | Self::NumberLine { .. }
            | Self::PhaseRing(_)
            | Self::Chain
            | Self::Body { .. }
            | Self::Bar
            | Self::Lamps { .. }
            | Self::Voices
            | Self::Fan
            | Self::Waveform
            | Self::TimeTrace { .. }
            | Self::Split
            | Self::Slopes
            | Self::Sweep
            | Self::Notes
            | Self::StateSpace { .. }
            | Self::Splits => 0,
        }
    }
}

/// The part of a face a widget is: plain data the app fills from the
/// descriptor's `FaceSpec` in `kudelma-core`, so the canvas does not
/// depend on the engine.
#[derive(Debug, Clone, PartialEq)]
pub struct FaceView {
    /// Which archetype it draws.
    pub archetype: Archetype,
    /// Width in panel grid units.
    pub width: u8,
    /// Height in panel grid units.
    pub height: u8,
    /// Its handles, in the face's order.
    pub handles: Vec<HandleView>,
    /// How many rows of readouts sit under the curve: none on a face with
    /// no handle, one where every handle parameter fits on one, and else
    /// one per handle parameter (module-faces.md, G8). On a taps face it is
    /// the count at the face's own width, and the layout counts again from
    /// [`FaceView::readout_widths`] at the width the face is drawn at.
    pub readout_rows: u8,
    /// A taps face's readout lines that show together, as wide as their
    /// widest short forms at the label size: one row holds them where they
    /// fit side by side, and else each takes a row of its own, so the rows
    /// follow the width the face is drawn at, as a designed panel sizes it
    /// ([`FaceView::readout_rows_in`]). Empty on other faces, whose rows
    /// are [`FaceView::readout_rows`] (module-faces.md, The taps face,
    /// Readouts).
    pub readout_widths: Vec<f32>,
    /// The legend under the curve: one slot for each of the module's
    /// responses, in output order, whatever is patched, so patching never
    /// changes the face's height. Empty on a face with one response
    /// (module-faces.md, H3).
    pub legend: Vec<LegendSlot>,
    /// True for a face that draws what it measures, as Spectrum's draws its
    /// output's spectrum from a probe, in the trace buffer (module-faces.md,
    /// Spectrum's face).
    pub measured: bool,
    /// How many grid units of bars stand right under it, in the same well:
    /// 0 on a face alone (module-faces.md, The Waveform face).
    pub bars_below: u8,
    /// The stable name a screen reader hears: its module, its kind of face,
    /// and its mode (module-faces.md, rule 2).
    pub name: String,
}

impl FaceView {
    /// True for a face whose picture, or the moving part of it, is a trace
    /// the app sends from a probe: one that measures, and a state space's
    /// path. A path is no snapshot of a measurement, so it never shows an
    /// age or the no-signal words (module-faces.md, The shape form).
    pub fn draws_a_trace(&self) -> bool {
        self.measured || matches!(self.archetype, Archetype::StateSpace { .. })
    }

    /// How many rows the legend takes.
    pub fn legend_rows(&self) -> u8 {
        u8::try_from(self.legend.len().div_ceil(LEGEND_COLUMNS)).unwrap_or(u8::MAX)
    }
}

/// A place in a face's legend, kept for one output.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LegendSlot {
    /// The output it names, by index.
    pub output: usize,
    /// The output's label.
    pub name: String,
}

/// A handle on a face: one axis, or two.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct HandleView {
    /// Along the main axis first, then across, if it has one, then the one
    /// that takes its place in the modes that hide it (`Handle::instead`).
    pub axes: Vec<AxisView>,
    /// True for a level handle: its one axis follows the pointer's upward
    /// movement, and a sideways drag changes nothing (module-faces.md, The
    /// handles, `Handle::level`).
    pub upright: bool,
    /// The handle that takes its place when a mode hides it, as the
    /// Delay's Note handle takes Time's in Notes: the focus moves there
    /// (module-faces.md, The taps face, The handles).
    pub alternate: Option<usize>,
}

/// One axis of a handle: the parameter it edits, through its knob twin.
#[derive(Debug, Clone, PartialEq)]
pub struct AxisView {
    /// The parameter's label, which names the handle: "Cutoff handle".
    pub label: String,
    /// The parameter's name, the last key of the axis's UI ID.
    pub param: String,
    /// The widget index of its knob twin on the same panel. The axis is
    /// shown exactly while its twin is, and moves exactly as an arrow on
    /// its twin does (module-faces.md, rule 1; ADR-0055).
    pub twin: usize,
    /// True when the twin is a range and this axis is its high piece, so
    /// the axis moves that piece.
    pub second: bool,
    /// The widest its value's text gets, in the face's format: the width
    /// of the box its readout's number sits in, so a number that changes
    /// keeps its place (module-faces.md, rule 8).
    pub widest: String,
}

/// What a face shows now, from the app: its curves, its handles' places,
/// and its words. Built when a parameter or a patched output changes, never
/// per frame.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FaceValue {
    /// The responses it draws, in output order.
    pub curves: Vec<FaceCurve>,
    /// Each handle's place, in [`FaceView::handles`] order.
    pub handles: Vec<HandlePlace>,
    /// The spoken line: drawn as text when the face is under its minimum
    /// size, and its hover text.
    pub line: String,
    /// Each handle axis's readout, its label and its value, ("Cutoff",
    /// "1.2 kHz"), in the order of the face's axes, in the face's one
    /// format per unit (rule 8). A response curve's axis that a mode hides
    /// has two empty texts, and is not drawn.
    pub readouts: Vec<(String, String)>,
    /// What the app built this from, as a hash of the parameters, the
    /// patched outputs, and the sample rate: the app samples the curves
    /// again only when it changes. The canvas never reads it.
    pub key: u64,
    /// The spoken line in its sentences, in order: the name and the mode,
    /// then the settings, then the live values. A face under its minimum
    /// size drops them from the end, never the first (module-faces.md, A
    /// face on a tile).
    pub parts: Vec<String>,
    /// The archetype's own still picture, beside the curves and handles
    /// every face has.
    pub picture: FacePicture,
    /// Each handle's choices, in handle order: for a handle on a choice,
    /// each choice's true place along x, from 0 at the axis start to 1 at
    /// its end and past it, not clamped, so a drag snaps to the nearest
    /// even where several sit at an end; empty for every other handle
    /// (module-faces.md, A choice as a handle's twin).
    pub choices: Vec<Vec<f32>>,
    /// Each handle's stops, in handle order: for a whole number the face
    /// draws a place for, each value's place and its position on the twin,
    /// so a drag snaps to the one nearest the pointer; empty for a handle
    /// that moves by its twin's throw, and for most faces (module-faces.md,
    /// A whole number's handle).
    pub stops: Vec<Vec<HandleStop>>,
    /// Each handle's travel, in handle order, for a face whose axis is a part
    /// of its twin's: the twin's position at the plot's left end and at its
    /// right. A drag then moves the handle with the pointer along the plot and
    /// stops at the ends, and the app holds the axis until the release. `None`
    /// for a handle that moves by its twin's throw, and empty for most faces
    /// (module-faces.md, The voice fan).
    pub travel: Vec<Option<[f32; 2]>>,
    /// What each handle's place means, in handle order, for the words
    /// after its value in its accessibility description: on a taps face,
    /// the level handle's "the height of the second repeat", or the hollow
    /// mark's "the level the next pass comes back at". Empty for a handle
    /// whose value says it all, and for most faces (module-faces.md, The
    /// taps face, The handles).
    pub handle_meanings: Vec<&'static str>,
    /// For each handle, in handle order, true when it goes down as its
    /// parameter rises now, as the Dynamics' Ratio handle does with Manual
    /// make-up, or for a handle that moves sideways, left, as the Wave Shaper's
    /// Bias handle does: a drag that starts then turns that axis over, so
    /// the handle follows the pointer. Its keys stay its twin's. Empty for most
    /// faces (module-faces.md, The level form).
    pub falls: Vec<bool>,
    /// The handles that give way on a tie, by index: where one stands
    /// exactly on another, a press takes the other. An envelope's stage of
    /// no length, whose handle lies on its neighbour's corner. Empty for
    /// most faces (module-faces.md, Handles that overlap).
    pub yields: Vec<usize>,
    /// The handles whose axis across the face sets nothing now, by index: a
    /// drag or an arrow moves them up and down only, as the Ring
    /// Modulator's with a cable in Modulator. Empty for most faces
    /// (module-faces.md, The split face).
    pub still: Vec<usize>,
    /// Places along a response curve's axis, from 0 at its start to 1 at
    /// its end, of a tick under the foot of the plot: one at each of
    /// Formant's peaks, so the count reads even where close peaks merge
    /// into one hump. Empty for every other face (module-faces.md, The
    /// curve's points).
    pub ticks: Vec<f32>,
    /// Each handle's track, in handle order: its knob twin's position at
    /// even places across the plot, from the plot's left edge at the first
    /// to its right edge at the last, and infinity where a drag leaves the
    /// value as it is: not NaN, so two equal tracks compare equal. A drag
    /// on a handle with a track sets the value of the place the handle is
    /// dragged to, so the handle stays under the pointer on an
    /// axis that is not its knob's, as the bells form's Beats does
    /// (module-faces.md, The bells form). Empty for most faces.
    pub tracks: Vec<Vec<f32>>,
}

/// An archetype's own still picture. One variant per archetype that has
/// one, so a new archetype is a new variant, and every `match` on it fails
/// to build until the new one is wired (module-faces.md, How it is built).
#[derive(Debug, Clone, Default, PartialEq)]
pub enum FacePicture {
    /// A response curve, computed or measured: it draws
    /// [`FaceValue::curves`] and needs nothing more.
    #[default]
    Response,
    /// A number line's rulers, ticks, zone, guard line, and notes.
    NumberLine(number_line::LinePicture),
    /// A phase ring's one ring or two, its steps, and its fire mark.
    PhaseRing(phase_ring::RingPicture),
    /// A taps face's axis, ticks, and stems.
    Taps(taps::EchoPicture),
    /// A chain face's notes, moves, and words.
    Chain(chain::ChainPicture),
    /// What a body face rings with, and its swing now.
    Body(body::BodyPicture),
    /// A rows face's rows.
    Rows(rows::RowsPicture),
    /// A contour face's line colour; its shape is the face's one curve.
    Contour(contour::ContourPicture),
    /// A bar face's cells, grouped as the time signature counts them.
    Bar(bar::BarPicture),
    /// A lamp column's cells, one for each port in use.
    Lamps(lamps::LampPicture),
    /// The voice cells: how many voices there are.
    Voices(voices::VoicesPicture),
    /// A voice fan's axis, dots, and words.
    Fan(fan::FanPicture),
    /// A transfer face's modulated curve; its curve is the face's one
    /// curve.
    Transfer(transfer::TransferPicture),
    /// A waveform face's 0 line, guide, handle marks, and notes; its cycle
    /// is the face's one curve.
    Wave(wave::WavePicture),
    /// A note picture's bars, its box, and its words.
    Notes(notes::NotesPicture),
    /// A time trace: its lines, lane, and marks are all in its trace, drawn
    /// in the trace buffer, so the still picture is the well alone.
    TimeTrace,
    /// A split face's axis, stems, and names.
    Split(split::SplitPicture),
    /// A slopes face's other lines and its words.
    Slopes(slopes::SlopesPicture),
    /// A sweep face's axis and its other path.
    Sweep(sweep::SweepPicture),
    /// A state space face's still shape; its path and its dot are in its
    /// trace.
    StateSpace(state_space::StatePicture),
    /// A split picture's dots, and its control's value now.
    Splits(splits::SplitsPicture),
}

/// One response curve.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FaceCurve {
    /// The response's name, for the spoken line; the legend names it on the
    /// face.
    pub name: String,
    /// The output it is the response of, by index.
    pub output: usize,
    /// Its points, left to right: each one's place across the axis, from 0
    /// to 1, and its height, from 0 at the bottom to 1 at the top, and past
    /// them where the response is.
    pub points: Vec<[f32; 2]>,
    /// Where a curve's teeth crowd, the fill under the line of its peaks:
    /// columns from left to right, each its left and right places across the
    /// axis, the height of its floors, and the line's. Empty for the rest
    /// (module-faces.md, A curve with many teeth).
    pub columns: Vec<[f32; 4]>,
}

#[cfg(test)]
impl FaceCurve {
    /// Points at `heights`, evenly spaced across the axis.
    pub(crate) fn even(heights: &[f32]) -> Vec<[f32; 2]> {
        let last = heights.len().saturating_sub(1).max(1) as f32;
        let places = heights.iter().enumerate();
        places.map(|(i, &height)| [i as f32 / last, height]).collect()
    }
}

/// A handle's place on the face's axes, from 0 to 1 each way, and whether
/// any of its axes is shown.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct HandlePlace {
    /// Across, from the axis's low end: the `along` parameter in Hz on the
    /// log axis, at the end for a value outside it.
    pub x: f32,
    /// Up, from the bottom: the `across` parameter through its twin's
    /// mapping, or the curve's height at `x` for a handle with none.
    pub y: f32,
    /// False when every axis of the handle is hidden by a mode.
    pub shown: bool,
    /// The side its dot stands on, `faces.handle.lift` off its point and
    /// tied to it by a thin line, where a dot on the point would hide what is
    /// there or be hidden by it (module-faces.md, The look of a handle).
    /// `None` for a dot on its point.
    pub lifted: Option<Lift>,
}

/// How a lifted handle stands off its point (module-faces.md, The look of a
/// handle).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum Lift {
    /// Over it, and round to its right side near the plot's top.
    #[default]
    Swing,
    /// Straight over it, or straight under it where the plot has no room
    /// above: never beside it.
    Upright,
    /// Straight over it, always: the side a drag holds
    /// ([`crate::PanelValues::hold_sides`]).
    Above,
    /// Straight under it, always.
    Below,
    /// Straight under it, two lifts off, where another handle hangs one lift
    /// below ([`stand_apart`]).
    BelowTwice,
}

/// One value a handle can stop at: where the handle stands for it, and the
/// position it gives the handle's twin, from 0 to 1.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct HandleStop {
    /// Where the handle stands at this value.
    pub place: HandlePlace,
    /// The twin's position at this value.
    pub position: f32,
}

/// Where a face's parts lie inside its widget's rectangle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FaceLayout {
    /// The whole face: its well.
    pub area: Rect,
    /// The axes: the area less the handle margin on each side, the legend,
    /// and the readout rows. Every curve and handle is placed in it.
    pub plot: Rect,
    /// The legend, if the face has one: under the plot, over the readouts.
    pub legend: Option<Rect>,
    /// The readout row, if the face has one.
    pub readouts: Option<Rect>,
    /// How many rows of readouts it holds: what the painter splits the
    /// readouts into, so the rows drawn and the rows laid out are one count.
    pub readout_rows: u8,
    /// The column right of a transfer face's square plot that holds its
    /// words, top-aligned with the plot. `None` on other faces, or where
    /// the well leaves no room.
    pub words: Option<Rect>,
    /// True when the area is at least the kind's minimum size, so the face
    /// draws its picture; otherwise it shows its spoken line as text.
    pub fits: bool,
    /// The archetype it lays out, which places its handles.
    pub archetype: Archetype,
}

impl FaceView {
    /// How many rows of readouts the face takes in a row `room` px wide: on
    /// a taps face, one where its lines fit side by side with a gap of
    /// three spaces, as the app measures them, and else one each; on other
    /// faces, [`FaceView::readout_rows`] at every width.
    pub fn readout_rows_in(&self, room: f32) -> u8 {
        if self.readout_widths.is_empty() {
            return self.readout_rows;
        }
        rows_for(&self.readout_widths, room)
    }
}

/// How many rows readout lines `widths` px wide take in a row `room` px
/// wide: one where they fit side by side with a gap of three spaces, at
/// least `space.section`, and else one each, and two for a line wider than the row, which wraps
/// between its label and its value; none for no line. The one rule for a
/// taps face's rows, which the app also sizes a face's own view by
/// (module-faces.md, The taps face, Readouts).
pub fn rows_for(widths: &[f32], room: f32) -> u8 {
    if widths.is_empty() {
        return 0;
    }
    // As the painter spaces them: three spaces, and never under
    // `space.section`, so a value never touches the next label.
    let gap = crate::text_width("   ", DARK.canvas.text.label).max(DARK.chrome.space.section);
    let gaps = gap * widths.len().saturating_sub(1) as f32;
    if widths.iter().sum::<f32>() + gaps <= room {
        1
    } else {
        let rows: usize = widths.iter().map(|&w| if w > room { 2 } else { 1 }).sum();
        u8::try_from(rows).unwrap_or(u8::MAX)
    }
}

impl FaceLayout {
    /// The layout of a face in `rect`, at the Full step. A taps face keeps
    /// a row under its axis for the ticks' labels, as a transfer face does
    /// for its ends' labels, and a taps face leaves its readouts
    /// out under the size that holds them, where its words keep their
    /// values: each row past the first needs one row's height more
    /// (module-faces.md, The taps face, Readouts).
    pub fn new(rect: Rect, face: &FaceView) -> Self {
        let taps = matches!(face.archetype, Archetype::Taps { .. });
        let [width, height] = DARK.faces.min.taps_readouts;
        let rows = face.readout_rows_in(rect.width - 2.0 * WELL_PADDING);
        let height = height + f32::from(rows.saturating_sub(1)) * READOUT_ROW;
        let readout_rows = if taps && (rect.width < width || rect.height < height) {
            0
        } else {
            rows
        };
        let mut layout = Self {
            archetype: face.archetype,
            ..Self::sized(rect, face.legend_rows(), readout_rows, face.archetype.min_size())
        };
        // A taps face and a transfer face keep a row under the plot for
        // their axis's labels; a transfer face's clears a handle on its
        // floor too.
        let band = match face.archetype {
            Archetype::Taps { .. } => taps::LABEL_BAND,
            Archetype::Transfer { ends: true, .. } => transfer::LABEL_BAND,
            Archetype::Split => split::LABEL_BAND,
            Archetype::Slopes => slopes::LABEL_BAND,
            _ if face.measured => FREQUENCY_BAND,
            _ => 0.0,
        };
        layout.plot.height = (layout.plot.height - band).max(0.0);
        // Over bars, the wave has the bars' own edges, and a row under it
        // for its words.
        if face.bars_below > 0 {
            let side = DARK.faces.levels.pad;
            layout.plot = Rect::new(
                Point::new(rect.x + side, rect.y + WELL_PADDING),
                Size::new(
                    (rect.width - 2.0 * side).max(0.0),
                    (rect.height - WELL_PADDING - DARK.faces.levels.words).max(0.0),
                ),
            );
        }
        // Named rulers keep a column left of the plot for their names, so a
        // handle at a low end covers no word.
        if let Archetype::NumberLine { named: true } = face.archetype {
            let column = number_line::name_column().min(layout.plot.width);
            layout.plot.x += column;
            layout.plot.width -= column;
        }
        // A split face keeps a row over its plot too, for the tone's name.
        if matches!(face.archetype, Archetype::Split) {
            layout.plot.y += split::TOP_BAND;
            layout.plot.height = (layout.plot.height - split::TOP_BAND).max(0.0);
        }
        // A sweep face keeps a column left of its plot for its axis's labels.
        if matches!(face.archetype, Archetype::Sweep) {
            let column = sweep::label_column().min(layout.plot.width);
            layout.plot.x += column;
            layout.plot.width -= column;
        }
        // A plot starts under its face's title band, so no handle sits
        // under the mode or Loop (module-faces.md, The title band).
        // A handle at full level clears the band's controls, which are as
        // tall as a button and inset from the well's top by `space.row`,
        // by `band_clear`.
        if face.archetype.band() > 0 {
            let inset = if matches!(face.archetype, Archetype::Rows { .. }) {
                // Rows have no handles, and the squares over them fill
                // their band, with room at its foot.
                (layout.band_foot() - layout.plot.y).max(0.0)
            } else {
                let controls_bottom = DARK.chrome.space.row + DARK.canvas.controls.button_height;
                let top = controls_bottom + DARK.faces.band_clear + DARK.faces.handle.size * 0.5;
                (top - HANDLE_MARGIN).max(0.0)
            };
            layout.plot.y += inset;
            layout.plot.height = (layout.plot.height - inset).max(0.0);
            // Too short a plot under the band shows the line as text.
            if layout.plot.height < DARK.faces.min.band_plot {
                layout.fits = false;
            }
        }
        // A state space's two coordinates share one scale, so it is square,
        // in the middle of its room (module-faces.md, The shape form).
        if matches!(face.archetype, Archetype::StateSpace { .. }) {
            layout.plot = crate::trace::square_in(layout.plot);
        }
        // A transfer plot is read by its slopes, so it is square: the same
        // px per dB across and up, the 1:1 line at 45 degrees. It stands at
        // the left, and its words at its right, one fact a line
        // (module-faces.md, rule G8 on a transfer face).
        if matches!(face.archetype, Archetype::Transfer { .. }) && layout.plot.width > layout.plot.height {
            layout.plot.width = layout.plot.height;
            let x = layout.plot.x + layout.plot.width + DARK.faces.curve.words_gap;
            let right = layout.area.x + layout.area.width - WELL_PADDING;
            layout.words =
                (right > x).then(|| Rect::new(Point::new(x, layout.plot.y), Size::new(right - x, layout.plot.height)));
        }
        layout
    }

    /// The foot of the title band, for a band that its controls fill.
    fn band_foot(&self) -> f32 {
        self.area.y + f32::from(self.archetype.band()) * DARK.canvas.tile.grid
    }

    /// Where a face too small for its picture writes its spoken line:
    /// `inner`, the area inside its padding, starting below its title
    /// band's controls when it has a band, as they stay on the face
    /// (module-faces.md, The title band).
    pub(crate) fn text_area(&self, inner: Rect) -> Rect {
        if self.archetype.band() == 0 {
            return inner;
        }
        let top = if matches!(self.archetype, Archetype::Rows { .. }) {
            self.band_foot()
        } else {
            self.area.y + DARK.chrome.space.row + DARK.canvas.controls.button_height + DARK.faces.band_clear
        };
        let top = top.max(inner.y);
        Rect::new(
            Point::new(inner.x, top),
            Size::new(inner.width, (inner.y + inner.height - top).max(0.0)),
        )
    }

    /// The layout of a face in `rect` at the Reduced step. A response curve
    /// draws no legend and no readouts there, so its graph takes their
    /// rows: a zoom step changes the detail, not the size, and the graph
    /// fills the box it keeps (module-faces.md, SVF's responses). Every
    /// other face keeps its Full layout.
    /// So does a measured one, whose trace lays out one plot at every step.
    pub fn reduced(rect: Rect, face: &FaceView) -> Self {
        match face.archetype {
            Archetype::ResponseCurve if face.measured => Self::new(rect, face),
            Archetype::ResponseCurve => Self::curve(rect, 0),
            Archetype::NumberLine { .. }
            | Archetype::Bar
            | Archetype::Lamps { .. }
            | Archetype::Voices
            | Archetype::Fan
            | Archetype::TimeTrace { .. }
            | Archetype::StateSpace { .. }
            | Archetype::Splits
            | Archetype::PhaseRing(_)
            | Archetype::Taps { .. }
            | Archetype::Chain
            | Archetype::Body { .. }
            | Archetype::Rows { .. }
            | Archetype::Contour { .. }
            | Archetype::Transfer { .. }
            | Archetype::Waveform
            | Archetype::Split
            | Archetype::Slopes
            | Archetype::Sweep
            | Archetype::Notes => Self::new(rect, face),
        }
    }

    /// The layout of a face in `rect` as it is drawn: at the Full step or at
    /// Reduced, and with a row for its snapshot's age where it shows one
    /// (`aged`; only a measured face has a snapshot).
    pub(crate) fn drawn(rect: Rect, face: &FaceView, full: bool, aged: bool) -> Self {
        let mut layout = if full {
            Self::new(rect, face)
        } else {
            Self::reduced(rect, face)
        };
        layout.plot = crate::trace::over_age_row(layout.plot, aged && face.measured);
        layout
    }

    /// The layout of a response curve with `readout_rows` rows of readouts
    /// in `rect`.
    pub fn curve(rect: Rect, readout_rows: u8) -> Self {
        Self::sized(rect, 0, readout_rows, MIN_SIZE)
    }

    /// The layout in `rect` of a face with `legend_rows` rows of legend,
    /// `readout_rows` rows of readouts, and a smallest size of `min`.
    fn sized(rect: Rect, legend_rows: u8, readout_rows: u8, min: [f32; 2]) -> Self {
        let row = f32::from(readout_rows) * READOUT_ROW;
        let legend = f32::from(legend_rows) * LEGEND_ROW;
        let plot = Rect::new(
            Point::new(rect.x + HANDLE_MARGIN, rect.y + HANDLE_MARGIN),
            Size::new(
                (rect.width - 2.0 * HANDLE_MARGIN).max(0.0),
                (rect.height - 2.0 * HANDLE_MARGIN - legend - row).max(0.0),
            ),
        );
        let readouts = (readout_rows > 0).then(|| {
            Rect::new(
                Point::new(rect.x + WELL_PADDING, rect.y + rect.height - WELL_PADDING - row),
                Size::new((rect.width - 2.0 * WELL_PADDING).max(0.0), row),
            )
        });
        let legend = (legend_rows > 0).then(|| {
            Rect::new(
                Point::new(
                    rect.x + WELL_PADDING,
                    rect.y + rect.height - WELL_PADDING - row - legend,
                ),
                Size::new((rect.width - 2.0 * WELL_PADDING).max(0.0), legend),
            )
        });
        Self {
            readout_rows,
            area: rect,
            plot,
            legend,
            readouts,
            words: None,
            fits: rect.width >= min[0] && rect.height >= min[1],
            archetype: Archetype::ResponseCurve,
        }
    }

    /// The world point at `x` across and `y` up the axes, each from 0 to 1.
    pub fn at(&self, x: f32, y: f32) -> Point {
        Point::new(
            self.plot.x + x.clamp(0.0, 1.0) * self.plot.width,
            self.plot.y + (1.0 - y.clamp(0.0, 1.0)) * self.plot.height,
        )
    }

    /// The centre of a handle at `place`: its point, or over it where it is
    /// lifted. The mark, the press target, and the focus ring are round it.
    pub fn handle_centre(&self, place: HandlePlace) -> Point {
        let point = self.handle_point(place);
        place
            .lifted
            .map_or(point, |side| handle::lifted(point, self.plot, side))
    }

    /// How a lifted handle at `place` stands now: for [`Lift::Upright`], the
    /// side it is on, and else its own way.
    pub fn handle_side(&self, place: HandlePlace) -> Option<Lift> {
        place
            .lifted
            .map(|lift| handle::side(self.handle_point(place), self.plot, lift))
    }

    /// The point a handle moves: on a phase ring, by its phase and its
    /// radius; else by its place on the axes.
    pub fn handle_point(&self, place: HandlePlace) -> Point {
        match self.archetype {
            Archetype::PhaseRing(_) => phase_ring::handle_centre(self, place),
            Archetype::Taps { .. } => taps::handle_centre(self, place),
            Archetype::Waveform => wave::handle_centre(self, place),
            Archetype::Body { round: true } => body::handle_centre(self, place),
            Archetype::Sweep => sweep::handle_centre(self, place),
            Archetype::Notes => notes::handle_point(self, place),
            Archetype::ResponseCurve
            | Archetype::Bar
            | Archetype::Lamps { .. }
            | Archetype::Voices
            | Archetype::Fan
            | Archetype::TimeTrace { .. }
            | Archetype::StateSpace { .. }
            | Archetype::Splits
            | Archetype::NumberLine { .. }
            | Archetype::Chain
            | Archetype::Body { round: false }
            | Archetype::Rows { .. }
            | Archetype::Contour { .. }
            | Archetype::Split
            | Archetype::Slopes
            | Archetype::Transfer { .. } => self.at(place.x, place.y),
        }
    }

    /// Where `x`, a place across the world, stands along the axis that a
    /// handle's `x` is read on: a share of the plot's width, or on a round
    /// skin of the skin's width from its left rim. The inverse of
    /// [`Self::handle_point`] across, so a handle with a track stays under
    /// the pointer.
    pub fn handle_share(&self, x: f32) -> f32 {
        self.handle_share_along(x)
    }

    /// Where `y`, a height in the world, stands along the axis that an
    /// upright handle's `y` is read on: a share of the plot's height from
    /// its bottom. The inverse of [`Self::at`] up, so an upright handle with
    /// a track stays under the pointer, as a hi-hat's top plate does.
    pub fn handle_share_up(&self, y: f32) -> f32 {
        (self.plot.y + self.plot.height - y) / self.plot.height.max(f32::EPSILON)
    }

    /// [`Self::handle_share`]'s working.
    fn handle_share_along(&self, x: f32) -> f32 {
        let (from, width) = match self.archetype {
            Archetype::Body { round: true } => body::handle_span(self),
            _ => (self.plot.x, self.plot.width),
        };
        (x - from) / width.max(f32::EPSILON)
    }

    /// Slot `index` of the legend: two to a row, by rows, in output order.
    pub fn legend_slot(&self, index: usize) -> Option<Rect> {
        let legend = self.legend?;
        let width = legend.width / LEGEND_COLUMNS as f32;
        Some(Rect::new(
            Point::new(
                legend.x + (index % LEGEND_COLUMNS) as f32 * width,
                legend.y + (index / LEGEND_COLUMNS) as f32 * LEGEND_ROW,
            ),
            Size::new(width, LEGEND_ROW),
        ))
    }

    /// The well as it is drawn: the area, less its inset at each side.
    pub(crate) fn well(&self) -> Rect {
        let (rect, inset) = (self.area, DARK.faces.well.inset);
        Rect::new(
            Point::new(rect.x + inset, rect.y),
            Size::new((rect.width - 2.0 * inset).max(0.0), rect.height),
        )
    }

    /// A handle's drawn square.
    pub fn handle_rect(&self, place: HandlePlace) -> Rect {
        square(self.handle_centre(place), HANDLE_SIZE)
    }

    /// The square round a handle that takes a press: at least 24 px at 100%
    /// zoom (visual-system.md, the floors).
    pub fn handle_target(&self, place: HandlePlace) -> Rect {
        square(self.handle_centre(place), HANDLE_TARGET)
    }
}

/// A square of side `side` round `centre`.
fn square(centre: Point, side: f32) -> Rect {
    Rect::new(
        Point::new(centre.x - side * 0.5, centre.y - side * 0.5),
        Size::new(side, side),
    )
}

/// The room round the backing of a mark in a display's corner, which keeps
/// a line's stroke clear of its text: layout.
pub const CORNER_PAD: f32 = DARK.faces.focus_inset;

/// What a face that measures shows with no signal, in `text_dim`.
pub const NO_SIGNAL: &str = "No signal";

/// The height of a line of a face's text, as a share of its size.
pub const LINE_HEIGHT: f32 = 1.2;

/// The spoken line's sentences as the lines that fit in `width` by `height`
/// at `size`: whole sentences from the front, wrapped at spaces, and "…"
/// where a sentence was dropped. The first sentence, the name and the mode,
/// is always kept, even when it does not fit (module-faces.md, A face on a
/// tile).
pub fn fit_line(parts: &[String], width: f32, height: f32, size: f32) -> Vec<String> {
    let rows = ((height / (size * LINE_HEIGHT)).floor() as usize).max(1);
    let wrap = |text: &str| -> Vec<String> {
        let mut lines: Vec<String> = Vec::new();
        for word in text.split_whitespace() {
            match lines.last_mut() {
                Some(line) if crate::scene::text_width(&format!("{line} {word}"), size) <= width => {
                    line.push(' ');
                    line.push_str(word);
                }
                _ => lines.push(word.to_owned()),
            }
        }
        lines
    };
    let mut kept = 0;
    for count in 1..=parts.len() {
        let all = parts[..count].join(" ");
        let cut = count < parts.len();
        let text = if cut { format!("{all} …") } else { all };
        if count == 1 || wrap(&text).len() <= rows {
            kept = count;
        } else {
            break;
        }
    }
    let mut text = parts[..kept].join(" ");
    if kept < parts.len() {
        text.push_str(" …");
    }
    wrap(&text)
}

/// The readouts under the curve, in the knobs' words (G8), as the axes on
/// each row, indices into `value`'s readouts: each shown handle's axes, on
/// one row or one per axis as the face's rows say. A face with more than two handles, as
/// EQ's five, shows only the picked or hovered handle's, and nothing at
/// rest. A taps face counts only the handles it shows: the Delay's Time
/// and Note never show together, so its two show at rest
/// (module-faces.md, The taps face, Readouts).
/// `rows` is how many rows the layout gives them.
pub fn readouts(face: &FaceView, value: &FaceValue, picked: Option<usize>, rows: u8) -> Vec<Vec<usize>> {
    let shown = |h: &usize| value.handles.get(*h).is_some_and(|place| place.shown);
    let many = if matches!(face.archetype, Archetype::Taps { .. }) {
        (0..face.handles.len()).filter(shown).count() > 2
    } else {
        face.handles.len() > 2
    };
    let handles: Vec<usize> = if many {
        picked.into_iter().collect()
    } else {
        (0..face.handles.len()).collect()
    };
    // Where each handle's axes start in the face's list of readouts. A
    // taps face lists the shown handles' readouts only.
    let taps = matches!(face.archetype, Archetype::Taps { .. });
    let starts: Vec<usize> = face
        .handles
        .iter()
        .enumerate()
        .scan(0, |at, (h, handle)| {
            let start = *at;
            if !taps || shown(&h) {
                *at += handle.axes.len();
            }
            Some(start)
        })
        .collect();
    let axes: Vec<usize> = handles
        .into_iter()
        .filter(|&h| value.handles.get(h).is_some_and(|place| place.shown))
        // An axis that sets nothing now has no readout.
        .flat_map(|h| starts[h] + usize::from(value.still.contains(&h))..starts[h] + face.handles[h].axes.len())
        // An axis a mode hides has no label, so it takes no place.
        .filter(|&a| value.readouts.get(a).is_some_and(|(label, _)| !label.is_empty()))
        .collect();
    if rows > 1 {
        axes.into_iter().map(|a| vec![a]).collect()
    } else {
        vec![axes]
    }
}

/// The axis an index into [`FaceValue::readouts`] names: the face's axes in
/// order, across its handles, and on a taps face across the handles it
/// shows only, as [`readouts`] counts them, so a hidden Time never lends
/// Note its widest value.
pub fn axis<'a>(face: &'a FaceView, value: &FaceValue, index: usize) -> Option<&'a AxisView> {
    let taps = matches!(face.archetype, Archetype::Taps { .. });
    face.handles
        .iter()
        .enumerate()
        .filter(|(h, _)| !taps || value.handles.get(*h).is_some_and(|place| place.shown))
        .flat_map(|(_, handle)| &handle.axes)
        .nth(index)
}

/// Where `hz` falls on the frequency axis, from 0 at 20 Hz to 1 at 20 kHz, by
/// its logarithm, clamped: a frequency outside the axis sits at its end
/// (module-faces.md, The frequency axis).
pub fn axis_position(hz: f32) -> f32 {
    log_position(hz, [AXIS_LOW_HZ, AXIS_HIGH_HZ])
}

/// Where `value` falls on a logarithmic axis from `ends[0]` to `ends[1]`,
/// from 0 to 1, clamped: a value outside the axis sits at its end, and one
/// that is not a positive number at the start (module-faces.md, The
/// frequency axis; The taps face, The axis).
pub fn log_position(value: f32, [low, high]: [f32; 2]) -> f32 {
    if value.is_nan() || value <= 0.0 {
        return 0.0;
    }
    ((value / low).ln() / (high / low).ln()).clamp(0.0, 1.0)
}

/// The frequency at `position` on the axis, the inverse of
/// [`axis_position`] inside the axis.
pub fn axis_hz(position: f32) -> f32 {
    AXIS_LOW_HZ * (AXIS_HIGH_HZ / AXIS_LOW_HZ).powf(position.clamp(0.0, 1.0))
}

/// The height of the row under a measured face's plot that holds its
/// frequencies: layout, so the plot keeps room for them.
const FREQUENCY_BAND: f32 = crate::tile_text::LABEL_SIZE * LINE_HEIGHT;

/// The frequencies a spectrum's grid marks, in Hz, each with the text a
/// measured face writes under its line (module-faces.md, Spectrum's face).
/// The Spectrum widget draws the same lines, with no text.
pub(crate) const SPECTRUM_MARKS: [(&str, f32); 3] = [("100", 100.0), ("1k", 1_000.0), ("10k", 10_000.0)];

/// The text of each of a measured face's frequencies, with the point its
/// middle stands on, under its grid line. A curve's readouts say its
/// frequencies already, so it has none.
pub(crate) fn frequency_labels(layout: &FaceLayout) -> [(&'static str, Point); 3] {
    SPECTRUM_MARKS.map(|(text, hz)| {
        let x = layout.at(axis_position(hz), 0.0).x;
        (
            text,
            Point::new(x, layout.plot.y + layout.plot.height + FREQUENCY_BAND * 0.5),
        )
    })
}

/// The places of the octave grid's lines on the axis: one at each doubling
/// from 40 Hz up to the last below 20 kHz, nine in all (G12).
pub fn octave_lines() -> impl Iterator<Item = f32> {
    let octaves = (AXIS_HIGH_HZ / AXIS_LOW_HZ).log2();
    (1..).map(move |k| k as f32 / octaves).take_while(|&x| x < 1.0)
}

/// The places of `face`'s grid lines on the axis: the marked frequencies
/// under a measured one, so each number stands under its own line, else the
/// octaves (module-faces.md, The frequency axis).
pub(crate) fn grid_lines(face: &FaceView) -> Vec<f32> {
    if face.measured {
        SPECTRUM_MARKS.iter().map(|&(_, hz)| axis_position(hz)).collect()
    } else {
        octave_lines().collect()
    }
}

/// Where a face's picture goes: the control buffer's lists, in the order
/// the canvas draws them.
pub(crate) struct Picture<'a> {
    /// Under the curves: the well, the grid, and the bands.
    pub shapes: &'a mut Vec<Shape>,
    /// The curves, and the legend's samples of them.
    pub lines: &'a mut Vec<Segment>,
    /// Over the curves: the cutoff lines and the handles.
    pub over: &'a mut Vec<Shape>,
}

/// The face's picture, for the control buffer, bottom to top (H3): the
/// well, the frequency grid, each band, each curve with the first output's on
/// top, each handle's cutoff line, and each shown handle; and the legend's
/// line samples. The bands are live values, which already rebuild the
/// control buffer as lights do, and a band must lie behind the curve it
/// tints. The focus rings and the thicker curve under focus or hover are
/// the overlay's. A face under its minimum size draws its well only; its
/// words are text in the paint list. At the Reduced step (`full` false) it
/// draws only its main mark, the well and its curves (panel-widgets.md,
/// rule 9).
pub(crate) fn build(
    layout: &FaceLayout,
    face: &FaceView,
    value: Option<&FaceValue>,
    bands: &[[f32; 2]],
    full: bool,
    style: &Style,
    picture: &mut Picture<'_>,
) {
    let Picture { shapes, lines, over } = picture;
    shapes.extend(well(layout, face, style));
    let Some(value) = value.filter(|_| layout.fits) else {
        return;
    };
    match &value.picture {
        FacePicture::NumberLine(picture) => {
            number_line::build(layout, picture, &value.handles, full, style, shapes);
        }
        FacePicture::PhaseRing(picture) => {
            phase_ring::build(layout, picture, full, style, shapes);
        }
        FacePicture::Chain(picture) => {
            chain::build(layout, picture, full, style, shapes);
        }
        FacePicture::Rows(picture) => {
            rows::build(layout, picture, full, style, shapes);
        }
        FacePicture::Bar(picture) => {
            bar::build(layout, picture, style, shapes);
        }
        FacePicture::Lamps(picture) => {
            lamps::build(layout, picture, style, shapes);
        }
        FacePicture::Voices(picture) => {
            voices::build(layout, picture, style, shapes);
        }
        FacePicture::Fan(picture) => {
            fan::build(
                layout,
                value,
                picture,
                full,
                style,
                &mut Picture { shapes, lines, over },
            );
        }
        FacePicture::TimeTrace => {}
        FacePicture::Sweep(picture) => {
            sweep::build(
                layout,
                value,
                picture,
                full,
                style,
                &mut Picture { shapes, lines, over },
            );
        }
        FacePicture::Slopes(picture) => {
            slopes::build(layout, value, picture, style, &mut Picture { shapes, lines, over });
        }
        FacePicture::Split(picture) => {
            split::build(
                layout,
                value,
                picture,
                full,
                style,
                &mut Picture { shapes, lines, over },
            );
        }
        FacePicture::StateSpace(picture) => {
            state_space::build(
                layout,
                value,
                picture,
                full,
                style,
                &mut Picture { shapes, lines, over },
            );
        }
        FacePicture::Splits(picture) => {
            let out = &mut Picture { shapes, lines, over };
            splits::build(layout, value, picture, full, style, out);
        }
        FacePicture::Body(picture) => {
            body::build(layout, picture, full, style, shapes);
            if full {
                over.extend(handle_marks(layout, value, style));
            }
        }
        FacePicture::Wave(picture) => {
            wave::build(
                layout,
                value,
                picture,
                full,
                style,
                &mut Picture { shapes, lines, over },
            );
        }
        FacePicture::Notes(picture) => {
            notes::build(
                layout,
                value,
                picture,
                full,
                style,
                &mut Picture { shapes, lines, over },
            );
        }
        FacePicture::Contour(picture) => {
            contour::build(
                layout,
                value,
                picture,
                full,
                style,
                &mut Picture { shapes, lines, over },
            );
        }
        FacePicture::Transfer(picture) => {
            transfer::build(
                layout,
                value,
                picture,
                full,
                style,
                &mut Picture { shapes, lines, over },
            );
        }
        FacePicture::Taps(picture) => {
            taps::build(
                layout,
                picture,
                &value.handles,
                bands,
                full,
                style,
                &mut Picture { shapes, lines, over },
            );
        }
        FacePicture::Response => response(layout, face, value, bands, full, style, picture),
    }
}

/// A response curve's picture, bottom to top: the frequency grid, the bands,
/// the ticks, each curve with the first output's on top, the legend's line
/// samples, and the handles.
fn response(
    layout: &FaceLayout,
    face: &FaceView,
    value: &FaceValue,
    bands: &[[f32; 2]],
    full: bool,
    style: &Style,
    Picture { shapes, lines, over }: &mut Picture<'_>,
) {
    let plot = layout.plot;
    for x in grid_lines(face).into_iter().filter(|_| full) {
        let at = layout.at(x, 0.0);
        let width = style.faces.grid_width;
        shapes.push(Shape::new(
            Rect::new(Point::new(at.x - width * 0.5, plot.y), Size::new(width, plot.height)),
            0.0,
            style.faces.grid,
            Color::TRANSPARENT,
            0.0,
        ));
    }
    if full {
        band_shapes(layout, bands, style, shapes);
        shapes.extend(tick_shapes(layout, &value.ticks, style));
    }
    let audio = style.signal(kudelma_style::SignalRole::Audio);
    let (width, min_px) = (style.faces.curve.width, style.canvas.trace.min_px);
    let mut draw = |pieces: Vec<(Point, Point)>| {
        lines.extend(
            pieces
                .into_iter()
                .map(|(from, to)| Segment::with_width(from, to, audio, layout.area, width, min_px)),
        );
    };
    for curve in &value.curves {
        shapes.extend(column_shapes(layout, curve, style));
    }
    // The last output's first, so the first output's curve is on top (H3).
    for curve in value.curves.iter().rev() {
        draw(curve_pieces(layout, curve, width, style));
    }
    for (index, slot) in shown_slots(face, value).filter(|_| full) {
        let Some(at) = layout.legend_slot(index) else { continue };
        // In by half the width at each end, where the line's round ends
        // reach out, so the sample is as long as its token says.
        let from = Point::new(at.x + width * 0.5, at.center_y());
        let to = Point::new(at.x + LEGEND_SAMPLE - width * 0.5, from.y);
        draw(cut(&[(from, to, true)], line_style(slot.output, style), width));
    }
    if full {
        over.extend(handle_marks(layout, value, style));
    }
}

/// The image of the face at `key`, if it has one that is worked out and the
/// face is large enough for its picture (ADR-0107).
pub(crate) fn face_image(
    layout: &FaceLayout,
    key: (u32, usize),
    value: Option<&FaceValue>,
    values: &crate::PanelValues,
    style: &Style,
) -> Option<image::DrawnImage> {
    let FacePicture::StateSpace(picture) = &value?.picture else {
        return None;
    };
    let image = values
        .face_image(key.0, key.1)
        .filter(|_| picture.image && layout.fits)?;
    Some(image::drawn(layout, key, image, picture.signal, style))
}

/// The fill where a curve's teeth crowd, a box per column, cut to the plot. A
/// column the line covers by itself has none (module-faces.md, A curve with
/// many teeth).
fn column_shapes(layout: &FaceLayout, curve: &FaceCurve, style: &Style) -> Vec<Shape> {
    let line = style.faces.curve.width;
    curve
        .columns
        .iter()
        .filter_map(|&[from, to, low, high]| {
            let (foot, top) = (
                layout.at(from, low.clamp(0.0, 1.0)),
                layout.at(to, high.clamp(0.0, 1.0)),
            );
            let (width, height) = (top.x - foot.x, foot.y - top.y);
            (height > line).then(|| {
                Shape::new(
                    Rect::new(Point::new(foot.x, top.y), Size::new(width, height)),
                    0.0,
                    style.face_teeth(),
                    Color::TRANSPARENT,
                    0.0,
                )
            })
        })
        .collect()
}

/// Where the well of a face lies. A split picture stands beside a scope, so
/// its well has the scope's top and bottom (module-faces.md, The split
/// picture).
fn well_rect(layout: &FaceLayout, face: &FaceView) -> Rect {
    let mut rect = layout.well();
    if face.archetype == Archetype::Splits {
        let scope = crate::trace::trace_area(layout.area);
        (rect.y, rect.height) = (scope.y, scope.height);
    }
    rect
}

/// The sunk well behind a face. The face is as wide as the tile, and its
/// well stands inside the tile's edge, so the edge shows along the face
/// too. A lamp column's cells stand beside their jacks on the tile itself,
/// so it has no well (module-faces.md, The lamp column).
fn well(layout: &FaceLayout, face: &FaceView, style: &Style) -> Option<Shape> {
    if matches!(face.archetype, Archetype::Lamps { .. }) {
        return None;
    }
    // Over bars the well is theirs too: as wide as theirs, and down to
    // their foot.
    let well = match face.bars_below {
        0 => well_rect(layout, face),
        units => {
            let area = layout.area;
            let below = f32::from(units) * kudelma_style::tile::GRID;
            Rect::new(area.position(), Size::new(area.width, area.height + below))
        }
    };
    Some(sunk_well(well, style))
}

/// A sunk well that fills `rect`: a face's, and the one behind a readout's
/// lines (panel-widgets.md, Readout).
pub(crate) fn sunk_well(rect: Rect, style: &Style) -> Shape {
    let (radius, fill) = (style.faces.well.radius, style.surfaces.face_well);
    Shape::new(rect, radius, fill, Color::TRANSPARENT, 0.0).sunk(style.canvas.controls.well_shade)
}

/// A tick at each place in `ticks`, hanging just under the foot of the plot,
/// as long as the number line's, in `text_dim`: a mark at 3:1 or more on
/// the well. Under the foot no centre line, grid line, or band crosses it
/// (module-faces.md, The curve's points).
fn tick_shapes(layout: &FaceLayout, ticks: &[f32], style: &Style) -> Vec<Shape> {
    let plot = layout.plot;
    let line = &style.faces.line;
    let (length, width) = (line.tick, line.tick_width);
    let top = plot.y + plot.height + line.tick_gap;
    ticks
        .iter()
        .map(|&place| {
            let x = layout.at(place, 0.0).x;
            Shape::new(
                Rect::new(Point::new(x - width * 0.5, top), Size::new(width, length)),
                0.0,
                style.surfaces.text_dim,
                Color::TRANSPARENT,
                0.0,
            )
        })
        .collect()
}

/// Each band as a fill the plot's height, from one place on the axis to
/// the other, with a line in the full colour at each end: the band's reach
/// is a mark at 3:1 on the well, where the fill alone is not. A response
/// curve and a taps face draw their bands the same way (module-faces.md,
/// The band).
pub(crate) fn band_shapes(layout: &FaceLayout, bands: &[[f32; 2]], style: &Style, shapes: &mut Vec<Shape>) {
    let plot = layout.plot;
    for &[low, high] in bands {
        let (from, to) = (layout.at(low.min(high), 0.0).x, layout.at(low.max(high), 0.0).x);
        shapes.push(Shape::new(
            Rect::new(Point::new(from, plot.y), Size::new(to - from, plot.height)),
            0.0,
            style.face_band(),
            Color::TRANSPARENT,
            0.0,
        ));
        let edge = style.faces.band_edge;
        for x in [from, to] {
            shapes.push(Shape::new(
                Rect::new(Point::new(x - edge * 0.5, plot.y), Size::new(edge, plot.height)),
                0.0,
                style.roles.assignment,
                Color::TRANSPARENT,
                0.0,
            ));
        }
    }
}

/// The legend slots that show now, with their places: each output whose
/// curve is drawn. A slot keeps its place whatever the others do (H3).
pub(crate) fn shown_slots<'a>(
    face: &'a FaceView,
    value: &'a FaceValue,
) -> impl Iterator<Item = (usize, &'a LegendSlot)> {
    face.legend
        .iter()
        .enumerate()
        .filter(|(_, slot)| value.curves.iter().any(|curve| curve.output == slot.output))
}

/// The labels a face writes under its plot, each with its text, anchor, and
/// side: a taps face's ends and decades, and a transfer face's ends and
/// what its axis reads. None on other faces.
pub(crate) fn axis_labels<'a>(layout: &FaceLayout, picture: &'a FacePicture) -> Vec<(&'a str, Point, taps::Side)> {
    match picture {
        FacePicture::Taps(picture) => taps::labels(layout, picture),
        FacePicture::Transfer(picture) => transfer::labels(layout, picture),
        FacePicture::Split(picture) => split::labels(layout, picture),
        FacePicture::Slopes(picture) => slopes::labels(layout, picture),
        FacePicture::Sweep(picture) => sweep::labels(layout, picture),
        _ => Vec::new(),
    }
}

/// Each shown handle over its cutoff line: the top of a face's picture, so
/// no curve runs over the part the player takes hold of (H3). The overlay
/// draws them again over a thicker curve.
pub(crate) fn handle_marks(layout: &FaceLayout, value: &FaceValue, style: &Style) -> Vec<Shape> {
    let mut shapes = Vec::new();
    // A contour's corners are its own shape's, so no line runs through them
    // (module-faces.md, The contour form). A transfer face's handles stand
    // on its curve, a wave's on its cycle, a split face's on its stem, a
    // sweep's on its path, a note picture's on its bars, a state space's on
    // its shape, a bell's Beats on its beat line (module-faces.md, The bells
    // form), a shell's Size on its edge, a hi-hat's Pedal on its top plate,
    // and a split picture and a lifted one have their own line.
    let bell = matches!(&value.picture, FacePicture::Body(picture)
        if picture.bells.is_some()
            || matches!(picture.shape, body::BodyShape::Shell { .. } | body::BodyShape::Plates { .. }));
    let lined = !matches!(
        value.picture,
        FacePicture::Contour(_)
            | FacePicture::StateSpace(_)
            | FacePicture::Transfer(_)
            | FacePicture::Wave(_)
            | FacePicture::Split(_)
            | FacePicture::Sweep(_)
            | FacePicture::Notes(_)
            | FacePicture::Splits(_)
    ) && !bell;
    for (index, place) in value.handles.iter().enumerate().filter(|(_, place)| place.shown) {
        if lined && place.lifted.is_none() {
            cutoff_line(layout, *place, style, &mut shapes);
        }
        shapes.extend(handle::marks(layout, value, index, style));
    }
    shapes
}

/// Each shown handle alone, for a face whose live marks would cover its
/// handles: the overlay draws them over the marks.
pub(crate) fn handle_discs(layout: &FaceLayout, value: &FaceValue, style: &Style) -> Vec<Shape> {
    let shown = value.handles.iter().enumerate().filter(|(_, place)| place.shown);
    shown
        .flat_map(|(index, _)| handle::marks(layout, value, index, style))
        .collect()
}

/// Handle `handle`'s mark alone, as the face's picture draws it: the overlay
/// draws the hovered or focused handle again, so it is on top of the
/// others where they meet (module-faces.md, Handles that overlap). Nothing
/// for a handle not shown, or a face whose handles are drawn elsewhere.
pub(crate) fn top_handle(layout: &FaceLayout, value: &FaceValue, handle: usize, style: &Style) -> Vec<Shape> {
    let Some(place) = value.handles.get(handle).filter(|place| place.shown) else {
        return Vec::new();
    };
    match &value.picture {
        FacePicture::Contour(_)
        | FacePicture::Wave(_)
        | FacePicture::Response
        | FacePicture::Body(_)
        | FacePicture::Split(_)
        | FacePicture::Sweep(_)
        | FacePicture::Notes(_)
        | FacePicture::Fan(_)
        | FacePicture::StateSpace(_)
        | FacePicture::Transfer(_)
        | FacePicture::Splits(_)
        | FacePicture::Bar(_) => handle::marks(layout, value, handle, style),
        FacePicture::Taps(picture) => taps::handle_mark(layout, picture, handle, *place, style),
        FacePicture::PhaseRing(picture) if picture.discs() => handle::marks(layout, value, handle, style),
        FacePicture::NumberLine(_)
        | FacePicture::PhaseRing(_)
        | FacePicture::Chain(_)
        | FacePicture::Rows(_)
        | FacePicture::Lamps(_)
        | FacePicture::Voices(_)
        | FacePicture::Slopes(_)
        | FacePicture::TimeTrace => Vec::new(),
    }
}

mod strokes;
use strokes::{capsule, crossings, cutoff_line};
pub(crate) use strokes::{cut, emphasis, line_style};

/// A curve's line at `width`, cut to its output's line style.
fn curve_pieces(layout: &FaceLayout, curve: &FaceCurve, width: f32, style: &Style) -> Vec<(Point, Point)> {
    // Half the line's own width, so the thicker line is cut where the line
    // under it is.
    let touches = style.faces.curve.width * 0.5 / layout.plot.height;
    cut(
        &curve_points(layout, &curve.points, touches).collect::<Vec<_>>(),
        line_style(curve.output, style),
        width,
    )
}

/// The live curves of a response curve, the values in use now, dashed over
/// its solid ones in the assignment colour, as every live shape is
/// (module-faces.md, The live curve). Each is cut where it leaves the graph,
/// as a solid curve is.
pub(crate) fn live_curve_lines(layout: &FaceLayout, curves: &[Vec<[f32; 2]>], style: &Style) -> Vec<Segment> {
    if !layout.fits {
        return Vec::new();
    }
    let (colour, width) = (style.roles.assignment, style.canvas.controls.live_shape_line);
    let touches = width * 0.5 / layout.plot.height;
    let mut lines = Vec::new();
    for curve in curves {
        let pieces: Vec<_> = curve_points(layout, curve, touches).collect();
        for run in pieces.chunk_by(|a, b| a.2 == b.2).filter(|run| run[0].2) {
            let points: Vec<Point> = [run[0].0].into_iter().chain(run.iter().map(|piece| piece.1)).collect();
            lines.extend(
                crate::controls::live_dashes(&points, style)
                    .into_iter()
                    .map(|(from, to)| {
                        Segment::with_width(from, to, colour, layout.area, width, style.canvas.trace.min_px)
                    }),
            );
        }
    }
    lines
}

/// What the response curve `(module, widget)` draws at the values in use now:
/// its live curves, and its live marks (module-faces.md, The live curve).
/// Nothing on a face of another kind.
pub(crate) fn live_lines(
    layout: &FaceLayout,
    values: &crate::controls::PanelValues,
    (module, widget): (u32, usize),
    style: &Style,
) -> Vec<Segment> {
    let picture = values.get(module, widget).and_then(|value| value.face.as_ref());
    if picture.is_none_or(|value| value.picture != FacePicture::Response) {
        return Vec::new();
    }
    let mut lines = live_curve_lines(layout, values.live_curves(module, widget), style);
    lines.extend(live_mark_lines(layout, values.live_marks(module, widget), style));
    lines
}

/// The live marks of a response curve: a solid line over the graph's height
/// at each frequency in use now, in the assignment colour (module-faces.md,
/// The live curve). A mark is solid, for the knob's cutoff line is dotted.
pub(crate) fn live_mark_lines(layout: &FaceLayout, marks: &[f32], style: &Style) -> Vec<Segment> {
    if !layout.fits {
        return Vec::new();
    }
    let (colour, width) = (style.roles.assignment, style.canvas.controls.live_shape_line);
    marks
        .iter()
        .map(|&x| {
            let (from, to) = (layout.at(x, 0.0), layout.at(x, 1.0));
            Segment::with_width(from, to, colour, layout.area, width, style.canvas.trace.min_px)
        })
        .collect()
}

/// Each piece of a curve's line, as world points, and whether it is drawn.
/// Where the response leaves the axis its piece is cut at the edge, so the
/// line ends there at its own slope. Outside, a part that is at most
/// `touches` from the edge, as a height, is drawn on the edge, for its stroke
/// still touches it: a shelf at the edge is one line. Nothing else is drawn
/// there: a line along the edge would say a level that is not there. A part
/// not drawn still has its width, so a dash pattern keeps its place.
fn curve_points<'a>(
    layout: &'a FaceLayout,
    points: &'a [[f32; 2]],
    touches: f32,
) -> impl Iterator<Item = (Point, Point, bool)> + 'a {
    points.windows(2).flat_map(move |pair| {
        let ([x0, y0], [x1, y1]) = (pair[0], pair[1]);
        let height = move |t: f32| y0 + (y1 - y0) * t;
        let at = move |t: f32| layout.at(x0 + (x1 - x0) * t, height(t));
        let drawn = move |from: f32, to: f32| {
            let near = |y: f32| (-touches..=1.0 + touches).contains(&y);
            let middle = height((from + to) * 0.5);
            (0.0..=1.0).contains(&middle) || (near(height(from)) && near(height(to)))
        };
        let [first, second] = crossings(y0, y1);
        [(0.0, first), (first, second), (second, 1.0)]
            .into_iter()
            .filter(|(from, to)| from < to)
            .map(move |(from, to)| (at(from), at(to), drawn(from, to)))
    })
}

#[cfg(test)]
mod tests;
