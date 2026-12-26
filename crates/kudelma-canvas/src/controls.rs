//! Panel controls on tiles: their live values and their GPU instances
//! (ADR-0013). Spec: `docs/design/panels.md`, Module panels on tiles.
//!
//! Values live apart from the [`Scene`]. Changing one rebuilds only the
//! controls' instances, never the tiles, ports, or cables (ADR-0010).

use crate::gpu::Arc as ArcShape;
use crate::input::ControlPart;
use crate::scene::{GRID, NameSide, SHAPE_ROWS, Scene, SymbolLines, WidgetView, WidgetViewKind};
use crate::trace::Segment;
use crate::{cases, crossings};
use kudelma_style::Style;
use kudelma_ui::paint::Shape;
use kudelma_ui_core::{Color, Point, Rect, Size};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};

pub(crate) mod dashes;
mod face_live;
mod live_curves;
mod meter;
mod range_cell;
mod sounding;
mod xy;

pub(crate) use meter::meter_fill;
pub(crate) use range_cell::{range_cell, range_part};
use xy::xy_bar;
pub use xy::{xy_area, xy_edge_point};
pub(crate) use xy::{xy_bar_at, xy_edge_ring, xy_nearest_edge, xy_point, xy_position, xy_throw};

/// Where a press grabs a knob's range arc instead of the knob, from its
/// centre: from just outside its ring to a little past the arc. The sizes
/// and the margins, how far a press may miss, are the style's
/// (`canvas.knob`), so a press lands where the arc is drawn.
pub(crate) fn range_ring_reach(style: &Style) -> std::ops::RangeInclusive<f32> {
    let knob = &style.canvas.knob;
    knob.radius + knob.range_press_inside..=knob.range_press_outside + knob.range_radius
}

/// The fewest screen pixels for a number control's full range.
pub(crate) const MIN_THROW: f32 = 200.0;
/// The fewest screen pixels per whole value on a number.
const MIN_PIXELS_PER_STEP: f32 = 4.0;
/// How far from a handle's centre, along the track, a press takes it:
/// half a pointer target, so each handle takes 24 px along its track at
/// 100% zoom (visual-system.md, Module anatomy, Pointer targets).
const RANGE_REACH: f32 = crate::scene::TARGET * 0.5;
/// How far past either end of a track or an XY pad a press still takes
/// its modulation bar: hit slop.
const BAR_REACH_ALONG: f32 = 2.0;
/// How far either side of a fader's or an XY pad's modulation bar a press
/// still takes it: hit slop.
const BAR_REACH_ACROSS: f32 = 3.5;
/// How far either side of a range handle's modulation bar a press still
/// takes it, narrower since two bars sit close: hit slop.
const RANGE_BAR_NEAR: f32 = 1.5;
/// Where a script aims inside an XY pad for one value, in from the middle
/// of that value's edge, and the side of the box it aims at.
const AIM_INSET: f32 = 4.0;

/// The one number a widget's text says, with the range its drawing spans.
/// It is made where the text is made, so the two cannot disagree.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reading {
    /// The number, in the unit the text names.
    pub value: f32,
    /// The value at the bottom of the drawing.
    pub min: f32,
    /// The value at the top of the drawing.
    pub max: f32,
}

/// The live value of one widget.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct WidgetValue {
    /// Knob and fader: position from 0 to 1. Toggle and button: 0 or 1.
    /// Select: option index. Light: brightness from 0 to 1. Meter: RMS level from 0 to 1.
    pub position: f32,
    /// Meter: peak level from 0 to 1. Unused by other widgets.
    pub peak: f32,
    /// Meter: right-channel RMS and peak, when the source is stereo.
    pub right: Option<(f32, f32)>,
    /// Meter on an output: true while its clip light is on.
    pub clip: bool,
    /// Meter on an output: the peak hold readout.
    pub hold: String,
    /// The value as text, with its unit, shown while a knob is dragged or
    /// focused.
    pub text: String,
    /// Meter: the number `text` says, when it says exactly one. `None` for
    /// other widgets. The canvas draws nothing from it: it is for what
    /// reports the value as a number, such as a screen reader.
    pub reading: Option<Reading>,
    /// What the control shows of its modulation assignments.
    pub modulation: ModulationMark,
    /// Knob: the live modulated value as a position from 0 to 1, drawn as
    /// a dot on the range arc (`docs/design/modulation.md`, Live value).
    /// `None` draws no dot.
    pub live: Option<f32>,
    /// Knob and fader: where the hardware of a waiting pickup stands, as a
    /// position from 0 to 1, drawn as a hollow mark (`docs/design/midi-learn.md`,
    /// Mapping modes). `None` draws none.
    pub ghost: Option<f32>,
    /// Read-only result shape, sampled left to right in the UI thread.
    pub shape: Vec<f32>,
    /// The same shape at the live modulated values, drawn dashed over it
    /// (panel-widgets.md, Read-only shape preview). Empty draws none.
    pub live_shape: Vec<f32>,
    /// True for a control with nothing behind it, such as a surface
    /// control bound to an empty slot's role parameter: it is drawn under
    /// a veil of the tile's colour, and its hover text says why
    /// (sub-patches.md, Empty slots).
    pub dimmed: bool,
    /// Knob: the position the value arc starts from, from 0 to 1: the
    /// place of 0 when the span holds 0 inside it, such as an offset, a
    /// pan, or Macro on -1 to 1, otherwise 0, the minimum
    /// (visual-system.md, Knobs).
    pub origin: f32,
    /// Set while the value is past an end of the control's travel: an arrow
    /// at that end points past it (panels.md, Values on the front panel).
    pub beyond: Option<Beyond>,
    /// A toggle that a cable decides over now: why it takes no press, as
    /// "Set by the cable in Mute gate". Its position is then the state the
    /// cable sets. `None` while the player sets it (panel-widgets.md, A
    /// toggle a cable drives).
    pub driven: Option<String>,
    /// The second value of an XY pad or a range. The fields above then hold
    /// the first value, and `text` holds both, as the widget says them.
    pub second: Option<PartValue>,
    /// A face: its curves, its handles' places, and its words
    /// (module-faces.md). `None` for every other widget.
    pub face: Option<crate::face::FaceValue>,
    /// The Keys widget: which keys are held and latched, and its C's name.
    /// `None` for every other widget.
    pub keys: Option<KeysValue>,
    /// A crossing grid: each crossing's level and mute. `None` for every
    /// other widget.
    pub crossings: Option<crate::CrossingsValue>,
    /// True for a control of a mixer strip with no cable in: drawn under
    /// the veil, still editable, and with no word of why in its hover text
    /// (module-faces.md, The Levels face).
    pub quiet: bool,
    /// A fader that meters its input (module-faces.md, Levels): the level
    /// inside its slot. `None` for every other widget.
    pub slot_meter: Option<SlotMeter>,
    /// True while a readout shows its words for no value yet, such as "No
    /// notes yet", in place of a value: drawn dim (panel-widgets.md,
    /// Readout).
    pub empty: bool,
    /// A readout's status line, drawn under its box; empty for none
    /// (panel-widgets.md, Readout).
    pub status: String,
    /// True when the status line is a problem, drawn in the warning text
    /// style; false for a confirmation, in muted text.
    pub status_warning: bool,
}

/// The level a mixer strip's fader shows inside its slot (module-faces.md,
/// Levels).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct SlotMeter {
    /// The input's RMS level after the fader's gain, as a place on the
    /// fader's own travel, from 0 to 1: the bar meets the cap where the
    /// strip passes a full-scale input (module-faces.md, The Levels face).
    pub rms: f32,
    /// Its peak hold, on the same travel.
    pub peak: f32,
    /// The RMS level after the fader, in dB; negative infinity in silence.
    /// What a reader hears.
    pub db: f32,
    /// True while the peak hold is at or past 0 dB, full scale, the fader's
    /// unity point: its line turns to `warning_text`.
    pub over: bool,
    /// False while no cable reaches the input: the slot shows no level, and
    /// the fader draws as a plain track.
    pub patched: bool,
    /// False while the strip is not heard, muted or left out by a solo: the
    /// slot goes dark and shows no level.
    pub heard: bool,
}

/// What a Keys widget shows (panel-widgets.md, Keys).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct KeysValue {
    /// A bit per key, C in bit 0: high while the key is held, latched or not.
    pub held: u16,
    /// A bit per key: high while the key is latched.
    pub latched: u16,
    /// The name of the C the keys start on, such as "C4".
    pub c_name: String,
    /// The octave number the keys play in: 4 for C4 to B4.
    pub octave: i32,
    /// The octave number each held key sounds in, taken at its press, so a
    /// key held across an octave change keeps its name.
    pub sounding: [i8; crate::keys::KEYS],
}

impl KeysValue {
    /// True while key `key` is held.
    pub fn is_held(&self, key: usize) -> bool {
        self.held & (1 << key) != 0
    }

    /// True while key `key` is held in another octave than the keys play
    /// now, as after Up with a key latched: its fill is dimmed
    /// (panel-widgets.md, Keys).
    pub fn is_away(&self, key: usize) -> bool {
        self.is_held(key) && i32::from(self.sounding[key.min(crate::keys::KEYS - 1)]) != self.octave
    }

    /// True while key `key` is latched.
    pub fn is_latched(&self, key: usize) -> bool {
        self.latched & (1 << key) != 0
    }

    /// The range the keys play, as a screen reader says it: "C4 to B4".
    pub fn range_words(&self) -> String {
        format!("C{0} to B{0}", self.octave)
    }

    /// Key `key` as a screen reader says it, with its state: "C4", "C sharp
    /// 4, held", "C4, latched" (panel-widgets.md, Keys). A held key says the
    /// octave it sounds in, which an octave change since its press leaves.
    pub fn key_words(&self, key: usize) -> String {
        const NAMES: [&str; crate::keys::KEYS] = [
            "C",
            "C sharp",
            "D",
            "D sharp",
            "E",
            "F",
            "F sharp",
            "G",
            "G sharp",
            "A",
            "A sharp",
            "B",
        ];
        let name = NAMES[key.min(crate::keys::KEYS - 1)];
        let octave = if self.is_held(key) {
            i32::from(self.sounding[key.min(crate::keys::KEYS - 1)])
        } else {
            self.octave
        };
        let note = if name.len() > 1 {
            format!("{name} {octave}")
        } else {
            format!("{name}{octave}")
        };
        if self.is_latched(key) {
            format!("{note}, latched")
        } else if self.is_held(key) {
            format!("{note}, held")
        } else {
            note
        }
    }

    /// How many keys are held, latched or not, as words: "2 keys held".
    pub fn held_words(&self) -> String {
        match self.held.count_ones() {
            1 => "1 key held".to_string(),
            count => format!("{count} keys held"),
        }
    }
}

/// The end of a control's travel its value is past.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Beyond {
    /// Below the lowest value the control can set.
    Below,
    /// Above the highest.
    Above,
}

impl Beyond {
    /// What a screen reader says of it.
    pub fn words(self) -> &'static str {
        match self {
            Beyond::Below => "below the range",
            Beyond::Above => "above the range",
        }
    }

    /// What the hover text of a control that shows `value` says of it.
    pub fn sentence(self, value: &str) -> String {
        let side = match self {
            Beyond::Below => "below",
            Beyond::Above => "above",
        };
        format!("{value} is {side} this control's range.")
    }
}

impl WidgetValue {
    /// True when `other` differs at most in what moves while audio plays:
    /// the live dots and the live shape.
    fn same_but_live(&self, other: &Self) -> bool {
        let mut other = other.clone();
        other.live = self.live;
        other.live_shape.clone_from(&self.live_shape);
        if let (Some(theirs), Some(ours)) = (&mut other.second, &self.second) {
            theirs.live = ours.live;
        }
        if let (Some(theirs), Some(ours)) = (&mut other.crossings, &self.crossings) {
            for (theirs, ours) in theirs.cells.iter_mut().zip(&ours.cells) {
                theirs.live = ours.live;
            }
        }
        *self == other
    }
}

/// The second value of a widget that binds two: `y` or `high`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PartValue {
    /// Position from 0 to 1.
    pub position: f32,
    /// The value as text, with its unit.
    pub text: String,
    /// What this value shows of its own modulation assignments.
    pub modulation: ModulationMark,
    /// The live modulated value as a position from 0 to 1.
    pub live: Option<f32>,
}

/// What a control shows of the modulation assignments on its parameter.
/// Spec: `docs/design/modulation.md`, Seeing assignments.
///
/// The application works out the mark, because it needs the parameter's
/// mapping. The canvas only draws it.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum ModulationMark {
    /// No assignments.
    #[default]
    None,
    /// The furthest the enabled assignments can reach, as knob positions
    /// from 0 to 1, with `low < high`. A knob draws it as an arc. Any other
    /// control draws the dot.
    Range {
        /// The lower end.
        low: f32,
        /// The upper end.
        high: f32,
    },
    /// At least one enabled assignment, but no range to draw: a toggle or
    /// select, or a knob whose arc has zero length. A filled dot.
    Dot,
    /// Every assignment is off. A hollow ring in the full modulation
    /// colour: it differs from the dot by shape, so it keeps the dot's
    /// contrast instead of fading.
    Ring,
}

/// One band of a face: the read it is for, and its two ends on the axis.
type Band = (String, [f32; 2]);

/// Live values for every widget, by module ID and widget index.
#[derive(Debug, Clone, Default)]
pub struct PanelValues {
    values: HashMap<(u32, usize), WidgetValue>,
    /// How each handle of a face stands off its point while a drag holds it
    /// ([`PanelValues::hold_sides`]).
    held_sides: HashMap<(u32, usize), Vec<Option<crate::Lift>>>,
    /// Each face's bands, keyed by (module, widget, read): the read is the
    /// frequency a handle sets, by its parameter's name. A band runs from
    /// the knob's value to the value the module uses, as places on the
    /// face's axis (module-faces.md, The band). A live value.
    bands: HashMap<(u32, usize), Vec<Band>>,
    /// Each response curve's live curves, the values in use now, as places on
    /// its graph (module-faces.md, The live curve).
    live_curves: HashMap<(u32, usize), Vec<Vec<[f32; 2]>>>,
    /// Each response curve's live marks: the frequencies in use now, as places
    /// across its graph, on a face that draws several outputs.
    live_marks: HashMap<(u32, usize), Vec<f32>>,
    /// Each face's description: its settings and live values, which move
    /// while audio plays, so a live value apart from the face's picture
    /// (module-faces.md, rule 2).
    face_texts: HashMap<(u32, usize), String>,
    /// Each face's image, for a face that has one (ADR-0107).
    face_images: HashMap<(u32, usize), std::sync::Arc<crate::FaceImage>>,
    /// Each module's spoken line, the words its own panel forms for a
    /// screen reader (canvas-accessibility.md, rule 19). It reads display
    /// values, so it is a live value.
    spoken: HashMap<u32, String>,
    /// Each number line's live marks: its dots and arrows from probes.
    /// The overlay draws them every frame, so a change moves no generation
    /// and rebuilds no control (module-faces.md, Drawing).
    line_live: HashMap<(u32, usize), crate::number_line::LineLive>,
    /// Each phase ring's live phases and step, for the overlay, as
    /// for the number lines.
    ring_live: HashMap<(u32, usize), crate::phase_ring::RingLive>,
    /// How far each body face's body swings, by tile and widget.
    body_live: HashMap<(u32, usize), crate::BodyLive>,
    /// Where each contour face's voice is now (module-faces.md, The contour
    /// form).
    contour_live: HashMap<(u32, usize), crate::ContourLive>,
    /// Where each taps face's running edge is now (module-faces.md, The
    /// running edge).
    taps_live: HashMap<(u32, usize), crate::TapsLive>,
    /// Where each transfer face's input lands now (module-faces.md, The
    /// level form).
    transfer_live: HashMap<(u32, usize), crate::TransferLive>,
    bar_live: HashMap<(u32, usize), crate::BarLive>,
    /// How lit each lamp column's cells are now (module-faces.md, The lamp
    /// column).
    lamps_live: HashMap<(u32, usize), crate::LampsLive>,
    /// What each face of voice cells shows now, by module and widget.
    voices_live: HashMap<(u32, usize), crate::VoicesLive>,
    /// Each step grid's playing steps, for the overlay, as for the number
    /// lines.
    /// A sorted map, so the overlay draws them in the same order every run.
    grid_playing: std::collections::BTreeMap<(u32, usize), GridPlaying>,
    /// The level each bar of a bars grid sounds at, for the overlay, as for
    /// the playing steps.
    grid_sounding: std::collections::BTreeMap<(u32, usize), Vec<f32>>,
    /// Each curve's live position, from 0 to 1 across its time axis, for
    /// the overlay, as for the number lines (panel-widgets.md, Curve, Live
    /// position).
    curve_position: std::collections::BTreeMap<(u32, usize), f32>,
    /// Moves when a face's live words, a number line's or a ring's live
    /// marks, or a step grid's playing step change: what the draw key reads
    /// for them, and the control buffer's key does not.
    marks: u64,
    /// Moves when a step grid's playing step or a curve's live position
    /// changes: the draw key reads it at every motion setting, so a new step
    /// wakes the window.
    playing: u64,
    generation: u64,
    /// Moves when a value set with [`PanelValues::set`] changes: a
    /// control's value, its text, or anything else that is no live value.
    steady: u64,
    /// Moves when a value set with [`PanelValues::set_live`] changes: a
    /// display's reading or a control's live dot, which move while audio
    /// plays.
    live: u64,
}

static NEXT_GENERATION: AtomicU64 = AtomicU64::new(1);

/// What a step grid's playing step marks, as the app reads it from its
/// lanes' playing displays (panel-widgets.md, Step grid, Playing step). The
/// overlay draws it every frame, so a new step builds no picture.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GridPlaying {
    /// Each lane's playing step, from 0: `None` for a lane with no playing
    /// display, or whose display says nothing plays.
    pub steps: Vec<Option<usize>>,
    /// True when one display value serves every lane, so the whole column
    /// is marked as one.
    pub column: bool,
}

impl PanelValues {
    /// No values: every widget draws at 0.
    pub fn new() -> Self {
        let generation = NEXT_GENERATION.fetch_add(1, Ordering::Relaxed);
        Self {
            values: HashMap::new(),
            held_sides: HashMap::new(),
            bands: HashMap::new(),
            live_curves: HashMap::new(),
            live_marks: HashMap::new(),
            face_texts: HashMap::new(),
            face_images: HashMap::new(),
            spoken: HashMap::new(),
            line_live: HashMap::new(),
            ring_live: HashMap::new(),
            body_live: HashMap::new(),
            contour_live: HashMap::new(),
            taps_live: HashMap::new(),
            transfer_live: HashMap::new(),
            bar_live: HashMap::new(),
            lamps_live: HashMap::new(),
            voices_live: HashMap::new(),
            grid_playing: std::collections::BTreeMap::new(),
            grid_sounding: std::collections::BTreeMap::new(),
            curve_position: std::collections::BTreeMap::new(),
            marks: 0,
            playing: 0,
            generation,
            steady: generation,
            live: generation,
        }
    }

    /// Sets a widget's value. The generation changes only if the value did,
    /// so setting the same value does not redraw. The steady generation
    /// moves with it.
    pub fn set(&mut self, module: u32, widget: usize, mut value: WidgetValue) {
        self.keep_sides((module, widget), &mut value);
        if self.values.get(&(module, widget)) != Some(&value) {
            self.values.insert((module, widget), value);
            self.generation = NEXT_GENERATION.fetch_add(1, Ordering::Relaxed);
            self.steady = self.generation;
        }
    }

    /// Holds the handles of a face as `sides` says, in the face's order, until
    /// [`PanelValues::release_sides`]: each then keeps its lift, or its place
    /// on its point, as the points move, so none can jump while a drag holds it
    /// (module-faces.md, The look of a handle). A face held already stays as
    /// it was at first.
    pub fn hold_sides(&mut self, module: u32, widget: usize, sides: Vec<Option<crate::Lift>>) {
        self.held_sides.entry((module, widget)).or_insert(sides);
    }

    /// Lets every held side go, from the next time a face is set. True if any
    /// was held.
    pub fn release_sides(&mut self) -> bool {
        !std::mem::take(&mut self.held_sides).is_empty()
    }

    /// Stands each handle of a face as it is held.
    fn keep_sides(&self, key: (u32, usize), value: &mut WidgetValue) {
        let (Some(sides), Some(face)) = (self.held_sides.get(&key), value.face.as_mut()) else {
            return;
        };
        for (place, side) in face.handles.iter_mut().zip(sides) {
            place.lifted = *side;
        }
    }

    /// True for a toggle a cable decides over now ([`WidgetValue::driven`]).
    pub fn is_driven(&self, module: u32, widget: usize) -> bool {
        self.get(module, widget).is_some_and(|value| value.driven.is_some())
    }

    /// Sets a widget's value as a live one, as [`PanelValues::set`] does,
    /// for a display's reading or a control's live dot: the live
    /// generation moves with it, and the steady one does not, so what
    /// follows only steady values does not rebuild while audio plays.
    pub fn set_live(&mut self, module: u32, widget: usize, mut value: WidgetValue) {
        self.keep_sides((module, widget), &mut value);
        if self.values.get(&(module, widget)) != Some(&value) {
            self.values.insert((module, widget), value);
            self.generation = NEXT_GENERATION.fetch_add(1, Ordering::Relaxed);
            self.live = self.generation;
        }
    }

    /// Sets a control's whole value, for a refresh that works out its live
    /// dot or shape with the rest. A change to those alone is a live one, as
    /// [`PanelValues::set_live`] makes, and any other is steady, as
    /// [`PanelValues::set`] makes.
    ///
    /// A metering fader's slot, a strip's quiet mark, and the bars and
    /// the turn of a crossing grid are set apart, by the app's meters, so a refresh keeps
    /// them as they are.
    pub fn refresh(&mut self, module: u32, widget: usize, mut value: WidgetValue) {
        if let Some(old) = self.get(module, widget) {
            value.slot_meter = old.slot_meter;
            value.quiet = old.quiet;
            if let (Some(new), Some(old)) = (value.crossings.as_mut(), old.crossings.as_ref()) {
                new.turn = old.turn;
                for (cell, was) in new.cells.iter_mut().zip(&old.cells) {
                    cell.pass = was.pass;
                }
            }
        }
        match self.get(module, widget) {
            Some(old) if *old == value => {}
            Some(old) if old.same_but_live(&value) => self.set_live(module, widget, value),
            _ => self.set(module, widget, value),
        }
    }

    /// Sets or clears a face's band for `read`, as a live value: from
    /// `band[0]` to `band[1]` on the face's axis, from 0 to 1. The
    /// generation moves only if the band did.
    pub fn set_band(&mut self, module: u32, widget: usize, read: &str, band: Option<[f32; 2]>) {
        if self.band(module, widget, read) == band {
            return;
        }
        let list = self.bands.entry((module, widget)).or_default();
        list.retain(|(name, _)| name != read);
        if let Some(band) = band {
            list.push((read.to_owned(), band));
        }
        self.generation = NEXT_GENERATION.fetch_add(1, Ordering::Relaxed);
        self.live = self.generation;
    }

    /// Sets a face's description, as a live value: the live generation
    /// and the faces' version move only if the words changed. The
    /// generation the control buffer keys on never does, so a face whose
    /// words move with its readings rebuilds no control (#947 fixes, item
    /// 2); a screen reader gets the words at most every 250 ms, as every
    /// live value (ui-layer.md, section 7, rule 7).
    pub fn set_face_text(&mut self, module: u32, widget: usize, text: String) {
        if self.face_texts.get(&(module, widget)) != Some(&text) {
            self.face_texts.insert((module, widget), text);
            self.live = NEXT_GENERATION.fetch_add(1, Ordering::Relaxed);
            self.marks += 1;
        }
    }

    /// Sets or clears the playing steps of the grid at widget `widget`, as
    /// a live mark: the overlay draws them, so only the marks and playing
    /// generations move, and only when they changed. No picture, control, or screen
    /// reader node is built again for a new step.
    pub fn set_grid_playing(&mut self, module: u32, widget: usize, playing: Option<GridPlaying>) {
        let key = (module, widget);
        if self.grid_playing.get(&key) == playing.as_ref() {
            return;
        }
        match playing {
            Some(playing) => self.grid_playing.insert(key, playing),
            None => self.grid_playing.remove(&key),
        };
        self.marks += 1;
        self.playing += 1;
    }

    /// Sets or clears the live position of the curve at widget `widget`,
    /// as a live mark: only the marks and playing generations move, and
    /// only when it changed, so no picture is built again (rule 7), and the
    /// window wakes for it at every motion setting.
    pub fn set_curve_position(&mut self, module: u32, widget: usize, position: Option<f32>) {
        let key = (module, widget);
        if self.curve_position.get(&key).copied() == position {
            return;
        }
        match position {
            Some(position) => self.curve_position.insert(key, position),
            None => self.curve_position.remove(&key),
        };
        self.marks += 1;
        self.playing += 1;
    }

    /// Every curve's live position the app gave, by tile and curve widget.
    pub fn curve_positions(&self) -> impl Iterator<Item = ((u32, usize), f32)> + '_ {
        self.curve_position.iter().map(|(&key, &position)| (key, position))
    }

    /// Every grid's playing steps the app gave, by tile and grid widget.
    pub fn grids_playing(&self) -> impl Iterator<Item = ((u32, usize), &GridPlaying)> {
        self.grid_playing.iter().map(|(&key, playing)| (key, playing))
    }

    /// The playing steps of the grid at widget `widget`, if the app gave
    /// any.
    pub fn grid_playing(&self, module: u32, widget: usize) -> Option<&GridPlaying> {
        self.grid_playing.get(&(module, widget))
    }

    /// Sets a module's spoken line, as a live value: the live generation
    /// moves only if the words changed, so a screen reader gets them at
    /// most every 250 ms (ui-layer.md, section 7, rule 7). Nothing on the
    /// canvas draws them.
    pub fn set_spoken(&mut self, module: u32, line: String) {
        if self.spoken.get(&module) != Some(&line) {
            self.spoken.insert(module, line);
            self.live = NEXT_GENERATION.fetch_add(1, Ordering::Relaxed);
        }
    }

    /// A face's description, if set.
    pub fn face_text(&self, module: u32, widget: usize) -> Option<&str> {
        self.face_texts.get(&(module, widget)).map(String::as_str)
    }

    /// A module's spoken line, as last set.
    pub fn spoken(&self, module: u32) -> Option<&str> {
        self.spoken.get(&module).map(String::as_str)
    }

    /// A face's band for `read`, if it has one. It allocates nothing, so a
    /// control rebuild can ask for every band.
    pub fn band(&self, module: u32, widget: usize, read: &str) -> Option<[f32; 2]> {
        self.bands
            .get(&(module, widget))?
            .iter()
            .find(|(name, _)| name == read)
            .map(|(_, band)| *band)
    }

    /// A widget's value, if set.
    pub fn get(&self, module: u32, widget: usize) -> Option<&WidgetValue> {
        self.values.get(&(module, widget))
    }

    /// The position of a widget's value, or 0.
    pub fn position(&self, module: u32, widget: usize) -> f32 {
        self.get(module, widget).map_or(0.0, |v| v.position)
    }

    /// The position of one value of a widget, or 0.
    pub fn part_position(&self, module: u32, widget: usize, part: ControlPart) -> f32 {
        match part {
            ControlPart::Second => self
                .get(module, widget)
                .and_then(|v| v.second.as_ref())
                .map_or(0.0, |second| second.position),
            ControlPart::Main | ControlPart::Both => self.position(module, widget),
            ControlPart::Level(cell) | ControlPart::Mute(cell) => {
                let state = self
                    .get(module, widget)
                    .and_then(|v| v.crossings.as_ref()?.cells.get(usize::from(cell)));
                state.map_or(0.0, |state| match part {
                    ControlPart::Mute(_) => f32::from(u8::from(state.muted)),
                    _ => state.position,
                })
            }
        }
    }

    /// The modulation mark of one value of a widget.
    pub fn part_mark(&self, module: u32, widget: usize, part: ControlPart) -> ModulationMark {
        let value = self.get(module, widget);
        match part {
            ControlPart::Second => value
                .and_then(|v| v.second.as_ref())
                .map_or(ModulationMark::None, |second| second.modulation),
            ControlPart::Main | ControlPart::Both => value.map_or(ModulationMark::None, |v| v.modulation),
            ControlPart::Level(_) | ControlPart::Mute(_) => ModulationMark::None,
        }
    }

    /// The peak of a meter's value, or 0.
    pub fn peak(&self, module: u32, widget: usize) -> f32 {
        self.get(module, widget).map_or(0.0, |v| v.peak)
    }

    /// Moves whenever a face's live words, a number line's or a ring's live
    /// marks, or a step grid's playing step change: the draw key reads it
    /// under reduced motion, so they draw, and the control buffer's key
    /// does not, so they rebuild no control.
    pub fn marks_generation(&self) -> u64 {
        self.marks
    }

    /// Moves whenever a step grid's playing step or a curve's live position
    /// changes. The draw key reads it at every motion setting: no tick asks
    /// for their frame, so without it a new step would wait for something
    /// else to draw.
    pub fn playing_generation(&self) -> u64 {
        self.playing
    }

    /// Changes whenever a value changes. Unique across all value sets.
    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// Changes whenever a value set with [`PanelValues::set`] changes.
    pub fn steady_generation(&self) -> u64 {
        self.steady
    }

    /// Changes whenever a value set with [`PanelValues::set_live`] changes.
    pub fn live_generation(&self) -> u64 {
        self.live
    }
}

/// GPU instances for every widget in a scene.
#[derive(Debug, Default)]
pub(crate) struct ControlGeometry {
    /// The scene and value generations and the style this was built from.
    pub key: crate::gpu::BuildKey,
    /// Knob rings, drawn first.
    pub arcs: Vec<ArcShape>,
    /// Knob bodies and pointers, toggles, and lights.
    pub shapes: Vec<Shape>,
    /// Result preview curves, drawn over the shapes with the trace
    /// pipeline, and a face's curves.
    pub lines: Vec<Segment>,
    /// Shapes over the lines: a face's cutoff lines and handles
    /// (module-faces.md, H3).
    pub over: Vec<Shape>,
    /// Faces' images, over the shapes and under the lines (ADR-0107).
    pub images: Vec<crate::face::image::DrawnImage>,
}

impl ControlGeometry {
    pub fn build<'s>(
        scene: &Scene,
        values: &PanelValues,
        steps: crate::Steps,
        style: impl Into<crate::gpu::Styled<'s>>,
    ) -> Self {
        let styled = style.into();
        let (style, style_key) = (styled.style(), styled.key());
        crate::stats::count(crate::stats::Counter::ControlBuilds);
        let steps = steps.for_controls(scene.has_faces());
        let mut arcs = Vec::new();
        let mut shapes = Vec::new();
        let mut lines = Vec::new();
        let mut over = Vec::new();
        let mut images = Vec::new();
        // A tile at the header-and-jacks step draws no control
        // (visual-system.md, Level of detail).
        for module in scene
            .modules()
            .iter()
            .filter(|m| steps.of(m.id) != crate::Detail::HeaderAndJacks)
        {
            // A group is a border, under its widgets (panels.md, Groups).
            for rect in (0..module.panel.frames.len()).filter_map(|i| module.frame_bounds(i)) {
                shapes.push(Shape::new(
                    rect,
                    style.canvas.controls.display_radius,
                    Color::TRANSPARENT,
                    style.surfaces.tile_edge,
                    style.canvas.controls.body_edge,
                ));
            }
            let aged = steps.shows_age(module.id);
            // Faces first: a control in a contour face's title band stands
            // on the face's well, so it draws after it (module-faces.md,
            // The contour form, The title band).
            let widgets = module.panel.widgets.iter().enumerate();
            let (faces, rest): (Vec<_>, Vec<_>) = widgets.partition(|(_, w)| matches!(w.kind, WidgetViewKind::Face(_)));
            for (index, widget) in faces.into_iter().chain(rest) {
                let Some(rect) = module.widget_bounds(index) else {
                    continue;
                };
                let position = values.position(module.id, index);
                // A control with nothing behind it shows no value: its
                // track and body only (sub-patches.md, Empty slots).
                let value = values.get(module.id, index);
                let dimmed = value.is_some_and(|v| v.dimmed);
                let origin = value.map_or(0.0, |v| v.origin);
                let modulation = value.map_or(ModulationMark::None, |v| v.modulation);
                if let Some(dot) = modulation_dot(&widget.kind, rect, modulation, style) {
                    shapes.push(dot);
                }
                let (dot, ring) = (style.canvas.controls.modulation_dot, style.canvas.knob.ring);
                match &widget.kind {
                    WidgetViewKind::Knob { .. } => {
                        let centre = knob_centre(rect, style);
                        let t = position.clamp(0.0, 1.0);
                        let knob = &style.canvas.knob;
                        arcs.push(ArcShape::new(
                            centre,
                            knob.radius,
                            knob.track,
                            knob.start,
                            knob.sweep,
                            style.surfaces.tile_edge,
                        ));
                        // At least a short cap, so a knob at its minimum
                        // still reads as live (visual-system.md, Knobs).
                        if !dimmed {
                            // From the origin to the value, either way,
                            // with at least a short cap at the origin, so
                            // a value there still reads as live
                            // (visual-system.md, Knobs).
                            let origin = origin.clamp(0.0, 1.0);
                            let (from, to) = if t >= origin { (origin, t) } else { (t, origin) };
                            let (from, to) = if to - from >= knob.start_cap {
                                (from, to)
                            } else if origin > 0.0 {
                                (origin - knob.start_cap / 2.0, origin + knob.start_cap / 2.0)
                            } else {
                                (0.0, knob.start_cap)
                            };
                            arcs.push(ArcShape::new(
                                centre,
                                knob.radius,
                                knob.arc,
                                knob.start + knob.sweep * from,
                                knob.sweep * (to - from),
                                style.roles.value,
                            ));
                        }
                        if let ModulationMark::Range { low, high } = modulation {
                            arcs.push(ArcShape::new(
                                centre,
                                knob.range_radius,
                                knob.range_arc,
                                knob.start + knob.sweep * low,
                                knob.sweep * (high - low),
                                style.roles.assignment,
                            ));
                        }
                        if let Some(live) = values.get(module.id, index).and_then(|v| v.live) {
                            shapes.push(live_dot(centre, live, style));
                        }
                        if let Some(ghost) = values.get(module.id, index).and_then(|v| v.ghost) {
                            shapes.push(ghost_mark(live_dot_centre(centre, ghost, style), style));
                        }
                        // The body, raised, and a light pointer from near
                        // the centre to the body's edge at the value's angle:
                        // the angle marks the value, so its place never
                        // rests on colour (visual-system.md, Knobs).
                        let body = Rect::new(
                            Point::new(centre.x - knob.body, centre.y - knob.body),
                            Size::new(2.0 * knob.body, 2.0 * knob.body),
                        );
                        shapes.extend(raised(body, knob.body, style.surfaces.cap, style));
                        if !dimmed {
                            shapes.push(knob_pointer(centre, knob.start + knob.sweep * t, style));
                        }
                    }
                    WidgetViewKind::Fader { vertical, .. } => {
                        let t = position.clamp(0.0, 1.0);
                        let track = fader_track(rect, *vertical, style);
                        let metered = values.get(module.id, index).and_then(|v| v.slot_meter);
                        if let Some(meter) = metered.filter(|m| m.patched) {
                            // The slot is the strip's meter, and the cap
                            // shows the setting, so no orange fill
                            // (module-faces.md, Levels).
                            shapes.extend(slot_meter_shapes(track, *vertical, meter, style));
                        } else {
                            // The rest of the track in the colour of a knob's
                            // rest arc, a mark at 3:1 on the tile, so a fader at
                            // its minimum still shows its travel (SC 1.4.11).
                            shapes.push(Shape::new(
                                track,
                                style.canvas.controls.track_radius,
                                style.surfaces.tile_edge,
                                Color::TRANSPARENT,
                                0.0,
                            ));
                        }
                        let origin = values.get(module.id, index).map_or(0.0, |v| v.origin);
                        if !dimmed && metered.is_none() && origin > 0.0 {
                            // A value with a centre, such as a pan, fills
                            // from its centre mark to the cap, and a centred
                            // value shows no fill.
                            let (low, high) = (origin.min(t), origin.max(t));
                            if high > low {
                                shapes.push(Shape::new(
                                    fader_span(track, *vertical, low, high),
                                    style.canvas.controls.track_radius,
                                    style.roles.value,
                                    Color::TRANSPARENT,
                                    0.0,
                                ));
                            }
                            let line = style.canvas.controls.peak_line;
                            let mark = if *vertical {
                                let y = track.y + track.height * (1.0 - origin);
                                Rect::new(
                                    Point::new(track.x - line, y - line / 2.0),
                                    Size::new(track.width + 2.0 * line, line),
                                )
                            } else {
                                let x = track.x + track.width * origin;
                                Rect::new(
                                    Point::new(x - line / 2.0, track.y - line),
                                    Size::new(line, track.height + 2.0 * line),
                                )
                            };
                            shapes.push(Shape::new(mark, 0.0, style.surfaces.text_dim, Color::TRANSPARENT, 0.0));
                        } else if !dimmed && metered.is_none() {
                            let filled = fader_span(track, *vertical, 0.0, t.max(style.canvas.knob.start_cap));
                            shapes.push(Shape::new(
                                filled,
                                style.canvas.controls.track_radius,
                                style.roles.value,
                                Color::TRANSPARENT,
                                0.0,
                            ));
                        }
                        if let ModulationMark::Range { low, high } = modulation {
                            shapes.push(Shape::new(
                                fader_bar(rect, *vertical, low, high, style),
                                style.canvas.controls.bar_radius,
                                style.roles.assignment,
                                Color::TRANSPARENT,
                                0.0,
                            ));
                        }
                        if let Some(live) = values.get(module.id, index).and_then(|v| v.live) {
                            let at = fader_bar_point(rect, *vertical, live, style);
                            shapes.push(circle(
                                at,
                                style.canvas.controls.live_dot,
                                style.roles.assignment,
                                style.surfaces.text,
                                style.canvas.controls.live_dot_edge,
                            ));
                        }
                        if let Some(ghost) = values.get(module.id, index).and_then(|v| v.ghost) {
                            shapes.push(ghost_mark(fader_bar_point(rect, *vertical, ghost, style), style));
                        }
                        if !dimmed {
                            shapes.extend(cap(fader_handle(rect, *vertical, t, style), *vertical, style));
                        }
                    }
                    WidgetViewKind::XyPad { corners, .. } => {
                        let area = xy_area(rect, style);
                        let second = value.and_then(|v| v.second.as_ref());
                        let (x, y) = (
                            position.clamp(0.0, 1.0),
                            second.map_or(0.0, |s| s.position.clamp(0.0, 1.0)),
                        );
                        // The pad is the sunk floor its point slides on, as a
                        // fader's slot is (visual-system.md, Surfaces).
                        shapes.push(sunk(area, style.canvas.controls.pad_radius, style));
                        // A tick in each corner that names an output, so
                        // the corner is its label (panel-widgets.md, XY pad).
                        if corners.is_some() {
                            let line = style.canvas.controls.corner_tick_line;
                            for corner in 0..4 {
                                for arm in corner_tick(area, corner, line, style) {
                                    shapes.push(Shape::new(arm, 0.0, style.surfaces.text_dim, Color::TRANSPARENT, 0.0));
                                }
                            }
                        }
                        let marks = [
                            (ControlPart::Main, modulation),
                            (
                                ControlPart::Second,
                                second.map_or(ModulationMark::None, |s| s.modulation),
                            ),
                        ];
                        for (part, mark) in marks {
                            match mark {
                                ModulationMark::Range { low, high } => shapes.push(Shape::new(
                                    xy_bar(area, part, low, high, style),
                                    style.canvas.controls.bar_radius,
                                    style.roles.assignment,
                                    Color::TRANSPARENT,
                                    0.0,
                                )),
                                ModulationMark::Dot => shapes.push(circle(
                                    xy_edge_point(area, part, 0.5, style),
                                    dot,
                                    style.roles.assignment,
                                    Color::TRANSPARENT,
                                    0.0,
                                )),
                                ModulationMark::Ring => shapes.push(circle(
                                    xy_edge_point(area, part, 0.5, style),
                                    dot,
                                    Color::TRANSPARENT,
                                    style.roles.assignment,
                                    ring,
                                )),
                                ModulationMark::None => {}
                            }
                        }
                        let live = (value.and_then(|v| v.live), second.and_then(|s| s.live));
                        if live.0.is_some() || live.1.is_some() {
                            let at = xy_point(area, live.0.unwrap_or(x), live.1.unwrap_or(y));
                            shapes.push(circle(
                                at,
                                style.canvas.controls.xy_point,
                                Color::TRANSPARENT,
                                style.roles.assignment,
                                style.canvas.controls.xy_live_ring,
                            ));
                        }
                        shapes.push(circle(
                            xy_point(area, x, y),
                            style.canvas.controls.xy_point,
                            style.roles.value,
                            style.canvas.controls.handle_edge,
                            style.canvas.controls.handle_edge_width,
                        ));
                    }
                    WidgetViewKind::Range { vertical, .. } => {
                        let (vertical, rect) = (*vertical, range_cell(&widget.kind, rect, style));
                        let second = value.and_then(|v| v.second.as_ref());
                        let low = position.clamp(0.0, 1.0);
                        let high = second.map_or(0.0, |s| s.position.clamp(0.0, 1.0));
                        let track = range_track(rect, vertical, style);
                        // The rest of the track in the colour of a knob's
                        // rest arc, a mark at 3:1 on the tile, so a fader at
                        // its minimum still shows its travel (SC 1.4.11).
                        shapes.push(Shape::new(
                            track,
                            style.canvas.controls.track_radius,
                            style.surfaces.tile_edge,
                            Color::TRANSPARENT,
                            0.0,
                        ));
                        shapes.push(Shape::new(
                            fader_span(track, vertical, low.min(high), low.max(high)),
                            style.canvas.controls.track_radius,
                            style.roles.value,
                            Color::TRANSPARENT,
                            0.0,
                        ));
                        let parts = [
                            (ControlPart::Main, modulation, low, value.and_then(|v| v.live)),
                            (
                                ControlPart::Second,
                                second.map_or(ModulationMark::None, |s| s.modulation),
                                high,
                                second.and_then(|s| s.live),
                            ),
                        ];
                        for (part, mark, at, live) in parts {
                            let centre = range_bar_point(rect, vertical, part, at, style);
                            match mark {
                                ModulationMark::Range { low, high } => shapes.push(Shape::new(
                                    range_bar(rect, vertical, part, low, high, style),
                                    style.canvas.controls.bar_radius,
                                    style.roles.assignment,
                                    Color::TRANSPARENT,
                                    0.0,
                                )),
                                ModulationMark::Dot => {
                                    shapes.push(circle(centre, dot, style.roles.assignment, Color::TRANSPARENT, 0.0))
                                }
                                ModulationMark::Ring => {
                                    shapes.push(circle(centre, dot, Color::TRANSPARENT, style.roles.assignment, ring))
                                }
                                ModulationMark::None => {}
                            }
                            if let Some(live) = live {
                                shapes.push(Shape::new(
                                    range_live_line(rect, vertical, live, style),
                                    0.0,
                                    style.roles.assignment,
                                    Color::TRANSPARENT,
                                    0.0,
                                ));
                            }
                        }
                        for at in [low, high] {
                            shapes.extend(cap(range_handle(rect, vertical, at, style), vertical, style));
                        }
                    }
                    WidgetViewKind::Toggle { letter: Some(_), name } => {
                        let face = letter_button(rect, *name, style);
                        let on = position >= 0.5;
                        if values.is_driven(module.id, index) {
                            shapes.push(driven_button(face, on, style));
                        } else {
                            shapes.extend(button(face, on, style));
                        }
                    }
                    WidgetViewKind::Toggle { name, .. } => {
                        let on = position >= 0.5;
                        let track = toggle_track(rect, *name, style);
                        let fill = if on { style.roles.value } else { style.surfaces.slot };
                        shapes.push(Shape::new(
                            track,
                            style.canvas.controls.toggle_radius,
                            fill,
                            Color::TRANSPARENT,
                            0.0,
                        ));
                        // The knob sits at the centre of the track's
                        // rounded end, half the track's height in.
                        let end = track.height / 2.0;
                        let x = if on { track.x + track.width - end } else { track.x + end };
                        shapes.push(circle(
                            Point::new(x, track.y + end),
                            style.canvas.controls.toggle_knob,
                            if on { style.surfaces.canvas } else { style.surfaces.text },
                            Color::TRANSPARENT,
                            0.0,
                        ));
                    }
                    WidgetViewKind::Number {
                        symbol: Some(symbol), ..
                    } => {
                        if opens_symbols(&module.panel.widgets, index) {
                            shapes.push(sunk(
                                symbol_well(module, index).unwrap_or(rect),
                                style.canvas.controls.box_radius,
                                style,
                            ));
                        }
                        shapes.extend(symbol_lines(rect, symbol, style));
                        let live = values.get(module.id, index).and_then(|v| v.live);
                        shapes.extend(reach_marks(&widget.kind, rect, modulation, live, style));
                    }
                    WidgetViewKind::Number { name, .. } => {
                        let boxed = control_box(rect, *name, style);
                        shapes.push(sunk(boxed, style.canvas.controls.box_radius, style));
                        // Two small arrows say that it drags both ways.
                        let controls = &style.canvas.controls;
                        let [inset, away] = controls.number_arrow_place;
                        for (way, side) in [(Pointing::Up, -1.0), (Pointing::Down, 1.0)] {
                            let centre = Point::new(boxed.x + boxed.width - inset, boxed.center_y() + side * away);
                            let [wide, _] = controls.number_arrow;
                            shapes.extend(wedge(centre, way, [wide, wide / 2.0], style));
                        }
                        let live = values.get(module.id, index).and_then(|v| v.live);
                        shapes.extend(reach_marks(&widget.kind, rect, modulation, live, style));
                    }
                    WidgetViewKind::Readout { strip, lines, .. } => {
                        shapes.extend(readout_shapes(rect, (*strip, *lines), position, style));
                    }
                    WidgetViewKind::Select { .. } => {
                        let side = widget.kind.name_side();
                        let box_rect = control_box(rect, side, style);
                        // A select is a sunk box one step deeper than what it
                        // sits on: a well on the tile, and a slot on a
                        // face's well, which is the well's colour
                        // (visual-system.md, Selects; designer, 2026-12-19).
                        let radius = style.canvas.controls.box_radius;
                        if side == NameSide::OnFace {
                            shapes.push(slot(box_rect, radius, style));
                        } else {
                            shapes.push(sunk(box_rect, radius, style));
                        }
                        // A read-only list opens nothing, so it draws no
                        // down mark (panel-widgets.md, App list).
                        if !opens_nothing(widget) {
                            let controls = &style.canvas.controls;
                            let arrow_x = box_rect.x + box_rect.width - controls.arrow_inset;
                            let centre = Point::new(arrow_x + controls.arrow[0] * 0.5, box_rect.center_y());
                            // A plain triangle: three stacked strokes read as
                            // a filter sign at 200%.
                            shapes.extend(triangle(centre, Pointing::Down, controls.arrow[0], style));
                        }
                    }
                    WidgetViewKind::TwoWay { .. } => {
                        shapes.extend(two_way_box(rect, widget.kind.name_side(), position, style))
                    }
                    WidgetViewKind::Light { name, beside } => {
                        shapes.extend(light(rect, *name, beside.is_some(), position, style))
                    }
                    WidgetViewKind::Ring { steps } => {
                        shapes.extend(ring_shapes(rect, *steps, position, style, &mut arcs));
                    }
                    WidgetViewKind::Button => {
                        let on = position >= 0.5;
                        shapes.extend(button(button_body(rect, style), on, style));
                    }
                    WidgetViewKind::Scope { .. } => {
                        // The frame and its centre line. The trace has its
                        // own buffer (`trace.rs`), so a new trace never
                        // rebuilds these.
                        let area = crate::trace::trace_area(rect);
                        shapes.push(sunk(area, style.canvas.controls.display_radius, style));
                        // The zero line: thick enough to see at 100% zoom, so
                        // a signal's offset can be judged.
                        let zero = style.canvas.controls.zero_line;
                        let wave = crate::trace::trace_draw_area(rect, &widget.kind, aged);
                        let centre = Rect::new(
                            Point::new(area.x, wave.center_y() - zero / 2.0),
                            Size::new(area.width, zero),
                        );
                        shapes.push(Shape::new(
                            centre,
                            0.0,
                            style.surfaces.tile_edge,
                            Color::TRANSPARENT,
                            0.0,
                        ));
                    }
                    WidgetViewKind::XyScope { .. } => {
                        // The frame and a faint cross at 0. The trace has its
                        // own buffer.
                        let area = crate::trace::trace_draw_area(rect, &widget.kind, aged);
                        shapes.push(sunk(area, style.canvas.controls.display_radius, style));
                        let zero = style.canvas.controls.zero_line;
                        let across = Rect::new(
                            Point::new(area.x, area.center_y() - zero / 2.0),
                            Size::new(area.width, zero),
                        );
                        let up = Rect::new(
                            Point::new(area.center_x() - zero / 2.0, area.y),
                            Size::new(zero, area.height),
                        );
                        for line in [across, up] {
                            shapes.push(Shape::new(line, 0.0, style.surfaces.tile_edge, Color::TRANSPARENT, 0.0));
                        }
                    }
                    WidgetViewKind::LevelHistory | WidgetViewKind::Spectrum => {
                        // The frame. What it shows has its own buffer.
                        let area = crate::trace::trace_area(rect);
                        shapes.push(sunk(area, style.canvas.controls.display_radius, style));
                    }
                    WidgetViewKind::Meter { zero, .. } if *zero > 0.0 => {
                        // A value that runs down from 0 draws from there.
                        let track = meter_track(rect, false, style);
                        shapes.push(slot(track, style.canvas.controls.meter_radius, style));
                        let (low, high) = (position.clamp(0.0, 1.0).min(*zero), position.clamp(0.0, 1.0).max(*zero));
                        if high > low {
                            let bar = Rect::new(
                                Point::new(track.x, track.y + track.height * (1.0 - high)),
                                Size::new(track.width, track.height * (high - low)),
                            );
                            // A value from zero is never a level, so it
                            // takes the neutral fill with no zones.
                            let colour = meter_fill(high, false, style);
                            shapes.push(Shape::new(
                                bar,
                                style.canvas.controls.meter_radius,
                                colour,
                                Color::TRANSPARENT,
                                0.0,
                            ));
                        }
                    }
                    WidgetViewKind::Meter { clips, strip, .. } => {
                        let track = meter_track(rect, *clips && !*strip, style);
                        if *clips && !*strip {
                            // A ring when off and a filled square when on, so
                            // shape says it as well as colour (NFR-UX-03).
                            let centre = Point::new(rect.center_x(), rect.y + CLIP_ROW * 0.5);
                            if values.get(module.id, index).is_some_and(|value| value.clip) {
                                let side = style.canvas.controls.clip_lit;
                                let lit = Rect::new(
                                    Point::new(centre.x - side / 2.0, centre.y - side / 2.0),
                                    Size::new(side, side),
                                );
                                shapes.push(Shape::new(
                                    lit,
                                    style.canvas.controls.clip_radius,
                                    style.roles.warning,
                                    Color::TRANSPARENT,
                                    0.0,
                                ));
                            } else {
                                shapes.push(circle(
                                    centre,
                                    style.canvas.controls.clip_ring,
                                    Color::TRANSPARENT,
                                    style.surfaces.tile_edge,
                                    style.canvas.controls.clip_ring_edge,
                                ));
                            }
                        }
                        let right = values.get(module.id, index).and_then(|value| value.right);
                        // Two channels sit either side of the mono bar's
                        // middle, the gap between them.
                        let channel = style.canvas.controls.meter_channel;
                        let middle = track.center_x();
                        let half_gap = style.canvas.controls.meter_channel_gap / 2.0;
                        let left_track = if right.is_some() {
                            Rect::new(
                                Point::new(middle - half_gap - channel, track.y),
                                Size::new(channel, track.height),
                            )
                        } else {
                            track
                        };
                        let channels = std::iter::once((left_track, position, values.peak(module.id, index))).chain(
                            right.map(|(rms, peak)| {
                                (
                                    Rect::new(Point::new(middle + half_gap, track.y), Size::new(channel, track.height)),
                                    rms,
                                    peak,
                                )
                            }),
                        );
                        for (track, rms, peak) in channels {
                            shapes.push(slot(track, style.canvas.controls.meter_radius, style));
                            let rms = rms.clamp(0.0, 1.0);
                            if rms > 0.0 {
                                let height = track.height * rms;
                                let bar = Rect::new(
                                    Point::new(track.x, track.y + track.height - height),
                                    Size::new(track.width, height),
                                );
                                // A strip's meter is in the audio colour; one
                                // with a clip light is on an output, a level.
                                let colour = if *strip {
                                    style.slot_meter()
                                } else {
                                    meter_fill(rms, *clips, style)
                                };
                                shapes.push(Shape::new(
                                    bar,
                                    style.canvas.controls.meter_radius,
                                    colour,
                                    Color::TRANSPARENT,
                                    0.0,
                                ));
                            }
                            // The peak never shows below the RMS bar.
                            let peak = peak.clamp(rms, 1.0);
                            if peak > 0.0 {
                                let y = track.y + track.height * (1.0 - peak);
                                let width = style.canvas.controls.peak_line;
                                let line =
                                    Rect::new(Point::new(track.x, y - width / 2.0), Size::new(track.width, width));
                                // Above 0 dB a strip's output peak turns to the warning text.
                                let colour = if *strip && peak >= 1.0 {
                                    style.roles.warning_text
                                } else {
                                    style.surfaces.text
                                };
                                shapes.push(Shape::new(line, 0.0, colour, Color::TRANSPARENT, 0.0));
                            }
                        }
                    }
                    WidgetViewKind::Shape { signal, .. } => {
                        // The signal colour of the output it describes, as a
                        // face's curve takes; dim text with none bound.
                        let line_colour = signal.map_or(style.surfaces.text_dim, |role| style.signal(role));
                        let plot = preview_plot(rect, style);
                        shapes.push(sunk(plot, style.canvas.controls.display_radius, style));
                        let samples = value.map_or(&[][..], |v| v.shape.as_slice());
                        lines.extend(preview_line(plot, samples, line_colour, style));
                        // Over it, so a part where the two meet shows the
                        // solid line between the dashes.
                        let live = value.map_or(&[][..], |v| v.live_shape.as_slice());
                        lines.extend(live_line(plot, live, style));
                    }
                    // A note is text only: its caption is the whole widget.
                    // A step grid's cells are in a buffer of their own
                    // (`data_view.rs`).
                    // A curve's picture is in that buffer too.
                    WidgetViewKind::Note { .. } | WidgetViewKind::Grid(_) | WidgetViewKind::Curve(_) => {}
                    WidgetViewKind::Crossings(view) => shapes.extend(crossings::shapes(rect, view, value, style)),
                    WidgetViewKind::Cases => shapes.extend(cases::shapes(rect, position, steps.of(module.id), style)),
                    WidgetViewKind::Keys => {
                        let keys = values.get(module.id, index).and_then(|v| v.keys.as_ref());
                        shapes.extend(keys_shapes(rect, keys, style));
                    }
                    WidgetViewKind::Face(face) => {
                        let value = values.get(module.id, index).and_then(|v| v.face.as_ref());
                        let bands = values.face_bands((module.id, index), face);
                        let full = steps.of(module.id) == crate::Detail::Full;
                        let mut picture = crate::face::Picture {
                            shapes: &mut shapes,
                            lines: &mut lines,
                            over: &mut over,
                        };
                        let layout = crate::face::FaceLayout::drawn(rect, face, full, aged);
                        crate::face::build(&layout, face, value, &bands, full, style, &mut picture);
                        lines.extend(crate::face::live_lines(&layout, values, (module.id, index), style));
                        let key = (module.id, index);
                        images.extend(crate::face::face_image(&layout, key, value, values, style));
                    }
                }
                if let Some(beyond) = values.get(module.id, index).and_then(|v| v.beyond) {
                    shapes.extend(beyond_mark(&widget.kind, rect, beyond, style));
                }
                // Over the widget, since a scope or a readout fills its cell.
                if widget.exposed {
                    shapes.push(exposed_mark(rect, style));
                }
            }
        }
        // A control with nothing behind it goes under a veil of the tile's
        // colour, drawn after every control shape and arc, so it reads as
        // out of use (sub-patches.md, Empty slots). So does a control its
        // inner mode does not use on a designed panel, which keeps its
        // value and its edits (panels.md, Designed panels).
        for module in scene.modules() {
            for (index, widget) in module.panel.widgets.iter().enumerate() {
                let Some(rect) = module.widget_bounds(index) else {
                    continue;
                };
                if widget.unused.is_some() || values.get(module.id, index).is_some_and(|v| v.dimmed || v.quiet) {
                    let veil = style.veil();
                    shapes.push(Shape::new(
                        rect,
                        style.canvas.controls.veil_radius,
                        veil,
                        Color::TRANSPARENT,
                        0.0,
                    ));
                }
            }
        }
        Self {
            key: crate::gpu::BuildKey::new(scene.controls_generation(), values.generation(), steps, style_key),
            arcs,
            shapes,
            lines,
            over,
            images,
        }
    }
}

/// A result preview's curve: one joined line through the samples, from 0
/// at the bottom of `plot` to 1 at the top, inside a 2-unit margin. Each
/// piece is an anti-aliased capsule, drawn like a scope trace, so the line
/// stays smooth at every zoom (#455).
fn preview_line<'a>(
    plot: Rect,
    samples: &'a [f32],
    colour: Color,
    style: &Style,
) -> impl Iterator<Item = Segment> + use<'a> {
    let at = preview_points(plot, samples.len(), style);
    let (width, min_px) = (style.canvas.controls.preview_line, style.canvas.trace.min_px);
    samples
        .windows(2)
        .enumerate()
        .map(move |(i, pair)| Segment::with_width(at(i, pair[0]), at(i + 1, pair[1]), colour, plot, width, min_px))
}

/// A preview's shape at the live modulated values: a thin dashed line in
/// the assignment colour, on the same places as [`preview_line`]
/// (panel-widgets.md, Read-only shape preview).
fn live_line(plot: Rect, samples: &[f32], style: &Style) -> impl Iterator<Item = Segment> + use<> {
    let at = preview_points(plot, samples.len(), style);
    let points: Vec<Point> = samples.iter().enumerate().map(|(i, &y)| at(i, y)).collect();
    let colour = style.roles.assignment;
    let (width, min_px) = (style.canvas.controls.live_shape_line, style.canvas.trace.min_px);
    dashes::dashes(&points, style.canvas.controls.live_shape_dash)
        .into_iter()
        .map(move |(from, to)| Segment::with_width(from, to, colour, plot, width, min_px))
}

/// A live shape's dashes along `points`, as a preview's live shape draws
/// them, for a face that draws one too (module-faces.md, The contour form).
pub(crate) fn live_dashes(points: &[Point], style: &Style) -> Vec<(Point, Point)> {
    dashes::dashes(points, style.canvas.controls.live_shape_dash)
}

/// The box a preview draws in, in its widget's cell `rect`.
fn preview_plot(rect: Rect, style: &Style) -> Rect {
    let controls = &style.canvas.controls;
    let side = controls.box_inset[0];
    Rect::new(
        Point::new(rect.x + side, rect.y),
        Size::new(rect.width - 2.0 * side, rect.height - 2.0 * controls.box_below),
    )
}

/// Where sample `i` of `count` at height `y` lies in a preview's `plot`.
fn preview_points(plot: Rect, count: usize, style: &Style) -> impl Fn(usize, f32) -> Point + use<> {
    let last = count.saturating_sub(1).max(1) as f32;
    let inset = style.canvas.controls.preview_inset;
    move |i, y| {
        Point::new(
            plot.x + inset + (plot.width - 2.0 * inset) * i as f32 / last,
            plot.y + inset + (plot.height - 2.0 * inset) * (1.0 - y.clamp(0.0, 1.0)),
        )
    }
}

/// How far apart, in world units, the farthest two samples of two shapes are
/// drawn in a preview: what a player could see of the difference.
pub fn preview_distance(a: &[f32], b: &[f32], style: &Style) -> f32 {
    let cell = Rect::new(Point::new(0.0, 0.0), Size::new(GRID, f32::from(SHAPE_ROWS) * GRID));
    let travel = preview_plot(cell, style).height - 2.0 * style.canvas.controls.preview_inset;
    let farthest = a.iter().zip(b).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
    farthest * travel
}

/// The live value dot: on the range arc, at the knob angle of `position`.
/// A light outline keeps it apart from the arc under it.
fn live_dot(centre: Point, position: f32, style: &Style) -> Shape {
    circle(
        live_dot_centre(centre, position, style),
        style.canvas.controls.live_dot,
        style.roles.assignment,
        style.surfaces.text,
        style.canvas.controls.live_dot_edge,
    )
}

/// The mark of a widget inside a sub-patch that is exposed on its
/// surface: a small filled square in the top left corner of its cell
/// (sub-patches.md, Exposing). It differs from the round modulation dot
/// and the hollow ghost ring by shape, so colour need not tell them apart
/// (NFR-UX-03).
pub(crate) fn exposed_mark(rect: Rect, style: &Style) -> Shape {
    Shape::new(
        Rect::new(
            Point::new(
                rect.x + style.canvas.controls.exposed_inset,
                rect.y + style.canvas.controls.exposed_inset,
            ),
            Size::new(style.canvas.controls.exposed_side, style.canvas.controls.exposed_side),
        ),
        style.canvas.controls.exposed_radius,
        style.surfaces.text_dim,
        Color::TRANSPARENT,
        0.0,
    )
}

/// A hollow ring at `centre`: where a waiting pickup's hardware stands. It
/// differs from the filled live value dot by shape, so colour need not tell
/// them apart.
fn ghost_mark(centre: Point, style: &Style) -> Shape {
    let ring = style.canvas.knob.ring;
    circle(
        centre,
        style.canvas.controls.live_dot,
        Color::TRANSPARENT,
        style.surfaces.text,
        ring,
    )
}

/// Where the live value dot of a knob centred at `centre` goes.
fn live_dot_centre(centre: Point, position: f32, style: &Style) -> Point {
    let knob = &style.canvas.knob;
    let angle = knob.start + knob.sweep * position.clamp(0.0, 1.0);
    Point::new(
        centre.x + knob.range_radius * angle.sin(),
        centre.y - knob.range_radius * angle.cos(),
    )
}

/// The way an arrow points.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Pointing {
    Up,
    Down,
    Left,
    Right,
}

/// An arrow centred on `centre`: three strokes, each narrower than the one
/// before it.
pub(crate) fn arrow(centre: Point, pointing: Pointing, size: [f32; 2], style: &Style) -> [Shape; 3] {
    let controls = &style.canvas.controls;
    let [widest, stroke] = size;
    let narrower = controls.arrow_step * widest / controls.arrow[0];
    [0.0, 1.0, 2.0].map(|step| {
        let width = widest - step * narrower;
        let along = (step - 1.5) * stroke;
        let (across, size) = (-width * 0.5, Size::new(width, stroke));
        let (at, size) = match pointing {
            Pointing::Down => (Point::new(across, along), size),
            Pointing::Up => (Point::new(across, -along - stroke), size),
            Pointing::Right => (Point::new(along, across), Size::new(stroke, width)),
            Pointing::Left => (Point::new(-along - stroke, across), Size::new(stroke, width)),
        };
        Shape::new(
            Rect::new(Point::new(centre.x + at.x, centre.y + at.y), size),
            controls.arrow_radius,
            style.surfaces.text_dim,
            Color::TRANSPARENT,
            0.0,
        )
    })
}

/// A plain triangle pointing `pointing`, centred on `centre`: `base` wide
/// at its back and half as deep, in the dim text colour. A list's down
/// mark and a number's two small arrows are these too. The canvas draws
/// boxes, so it is nested strips, each a quarter of an arrow's stroke
/// longer and narrower than the last, that narrow evenly to the tip. A step grid's scrollbar ends in these: an arrow that
/// steps one, not the stepped mark of a list (panel-widgets.md, Step grid,
/// Scrolling).
pub(crate) fn triangle(centre: Point, pointing: Pointing, base: f32, style: &Style) -> Vec<Shape> {
    wedge(centre, pointing, [base, base / 2.0], style)
}

/// A two-way box in `rect`, with its name on `side`: the same sunk box as
/// a select list, so the two line up in a row, and its two pips
/// (panel-widgets.md, Two-way box).
fn two_way_box(rect: Rect, side: NameSide, position: f32, style: &Style) -> [Shape; 3] {
    let box_rect = control_box(rect, side, style);
    let radius = style.canvas.controls.box_radius;
    let body = if side == NameSide::OnFace {
        slot(box_rect, radius, style)
    } else {
        sunk(box_rect, radius, style)
    };
    let [first, second] = two_way_pips(box_rect, position, style);
    [body, first, second]
}

/// A two-way box's two pips side by side, centred where a list's arrow is:
/// the chosen one filled, the other a ring, both in `text_dim`, so the
/// shape says which is chosen and not only a colour (panel-widgets.md,
/// Two-way box). `position` 0 is the first choice and 1 the second.
pub(crate) fn two_way_pips(box_rect: Rect, position: f32, style: &Style) -> [Shape; 2] {
    let controls = &style.canvas.controls;
    let centre_x = box_rect.x + box_rect.width - controls.arrow_inset + controls.arrow[0] * 0.5;
    let radius = controls.two_way_pip * 0.5;
    let offset = (controls.two_way_pip + controls.two_way_pip_gap) * 0.5;
    let dim = style.surfaces.text_dim;
    let second = position >= 0.5;
    let pip = |x: f32, chosen: bool| {
        let centre = Point::new(x, box_rect.center_y());
        if chosen {
            circle(centre, radius, dim, Color::TRANSPARENT, 0.0)
        } else {
            circle(centre, radius, Color::TRANSPARENT, dim, controls.two_way_pip_ring)
        }
    };
    [pip(centre_x - offset, !second), pip(centre_x + offset, second)]
}

/// [`triangle`], `size[0]` wide at its back and `size[1]` deep.
pub(crate) fn wedge(centre: Point, pointing: Pointing, size: [f32; 2], style: &Style) -> Vec<Shape> {
    wedge_in(centre, pointing, size, style.surfaces.text_dim, style)
}

/// [`wedge`] in `colour`.
pub(crate) fn wedge_in(centre: Point, pointing: Pointing, size: [f32; 2], colour: Color, style: &Style) -> Vec<Shape> {
    let [base, depth] = size;
    let controls = &style.canvas.controls;
    // Thin strips, a quarter of an arrow's stroke, so the sides read as
    // straight lines at 200% and not as steps.
    let strip = controls.arrow[1] / 4.0;
    let count = (depth / strip).round().max(1.0);
    let back = -count * strip / 2.0;
    // Each strip reaches back to the base, so neighbours overlap and no
    // soft edge falls between them: a seam would show as a light line. The
    // colour is opaque, so the overlap does not show.
    (0..count as usize)
        .map(|i| {
            let i = i as f32;
            let width = base * (1.0 - i / count);
            let long = (i + 1.0) * strip;
            let across = -width / 2.0;
            let (at, size) = match pointing {
                Pointing::Right => (Point::new(back, across), Size::new(long, width)),
                Pointing::Left => (Point::new(-back - long, across), Size::new(long, width)),
                Pointing::Down => (Point::new(across, back), Size::new(width, long)),
                Pointing::Up => (Point::new(across, -back - long), Size::new(width, long)),
            };
            Shape::new(
                Rect::new(Point::new(centre.x + at.x, centre.y + at.y), size),
                0.0,
                colour,
                Color::TRANSPARENT,
                0.0,
            )
        })
        .collect()
}

/// The arrow of a control whose value is past an end of its travel: beside
/// that end of a knob's arc, inside its focus ring, on a fader's handle,
/// and inside that edge of a number's box. Other controls have no travel to point past.
fn beyond_mark(kind: &WidgetViewKind, rect: Rect, beyond: Beyond, style: &Style) -> Vec<Shape> {
    let controls = &style.canvas.controls;
    let (t, side, level) = match beyond {
        Beyond::Below => (0.0, -1.0, (Pointing::Left, Pointing::Down)),
        Beyond::Above => (1.0, 1.0, (Pointing::Right, Pointing::Up)),
    };
    let mut size = controls.arrow;
    let (centre, pointing) = match kind {
        // Under the body, beside that end of the arc and inside the focus
        // ring, so it stays with the dial and above the caption.
        WidgetViewKind::Knob { .. } => {
            size = controls.knob_arrow;
            let dial = knob_centre(rect, style);
            let [aside, under] = style.canvas.knob.beyond;
            (Point::new(dial.x + side * aside, dial.y + under), level.0)
        }
        WidgetViewKind::Fader { vertical, .. } => {
            let handle = fader_handle(rect, *vertical, t, style);
            (handle.center(), if *vertical { level.1 } else { level.0 })
        }
        WidgetViewKind::Number { .. } => {
            let area = number_area(kind, rect, style);
            let away = area.width * 0.5 - controls.arrow[0] * 0.5;
            (Point::new(area.center_x() + side * away, area.center_y()), level.0)
        }
        _ => return Vec::new(),
    };
    arrow(centre, pointing, size, style).into()
}

/// The modulation dot of a control, if it shows one. A knob shows it only
/// when it has no range arc to draw.
fn modulation_dot(kind: &WidgetViewKind, rect: Rect, mark: ModulationMark, style: &Style) -> Option<Shape> {
    let centre = modulation_dot_centre(kind, rect, style);
    let (dot, ring) = (style.canvas.controls.modulation_dot, style.canvas.knob.ring);
    match (kind, mark) {
        (_, ModulationMark::None)
        | (
            WidgetViewKind::Knob { .. } | WidgetViewKind::Fader { .. } | WidgetViewKind::Number { .. },
            ModulationMark::Range { .. },
        ) => None,
        // An XY pad draws a mark at each edge.
        (WidgetViewKind::XyPad { .. } | WidgetViewKind::Range { .. }, _) => None,
        // Displays have no parameter, so no assignments.
        (
            WidgetViewKind::Light { .. }
            | WidgetViewKind::Ring { .. }
            | WidgetViewKind::Readout { .. }
            | WidgetViewKind::Meter { .. }
            | WidgetViewKind::Scope { .. }
            | WidgetViewKind::LevelHistory
            | WidgetViewKind::Spectrum
            | WidgetViewKind::XyScope { .. }
            | WidgetViewKind::Shape { .. },
            _,
        ) => None,
        (_, ModulationMark::Ring) => Some(circle(centre, dot, Color::TRANSPARENT, style.roles.assignment, ring)),
        (_, ModulationMark::Range { .. } | ModulationMark::Dot) => {
            Some(circle(centre, dot, style.roles.assignment, Color::TRANSPARENT, 0.0))
        }
    }
}

/// A light at brightness `position`: a round light by its name, or a lamp
/// cell when it stands `beside` a jack (module-faces.md, A lamp beside one
/// jack).
fn light(rect: Rect, name: NameSide, beside: bool, position: f32, style: &Style) -> Vec<Shape> {
    if beside {
        return crate::face::lamps::port_lamp(rect, position, style);
    }
    let b = position.clamp(0.0, 1.0);
    vec![circle(
        light_centre(rect, name, style),
        style.canvas.controls.light,
        style.lamp_fill(b),
        style.light(b),
        style.canvas.controls.light_edge,
    )]
}

/// Where a number shows how far its modulation reaches: a thin line inside
/// the foot of its box, on the foot itself in a port row, or under a
/// symbol's value. Its left end is the
/// parameter's lowest setting and its right end the highest.
fn reach_track(kind: &WidgetViewKind, rect: Rect, style: &Style) -> Rect {
    let controls = &style.canvas.controls;
    let boxed = match kind {
        WidgetViewKind::Number { symbol: None, name, .. } => control_box(rect, *name, style),
        _ => rect,
    };
    let [side, mut foot] = controls.reach_inset;
    if let NameSide::InPortRow(_) = kind.name_side() {
        foot = -controls.row_reach_below;
    }
    let height = controls.reach_bar;
    Rect::new(
        Point::new(boxed.x + side, boxed.y + boxed.height - foot - height),
        Size::new((boxed.width - 2.0 * side).max(0.0), height),
    )
}

/// A number's modulation: a bar from the lowest to the highest value it can
/// reach, and an upright line at the value now (panel-widgets.md, Number,
/// Modulation). It only shows: a press there works the number.
fn reach_marks(
    kind: &WidgetViewKind,
    rect: Rect,
    mark: ModulationMark,
    live: Option<f32>,
    style: &Style,
) -> Vec<Shape> {
    let ModulationMark::Range { low, high } = mark else {
        return Vec::new();
    };
    let (track, [width, height]) = (reach_track(kind, rect, style), style.canvas.controls.reach_now);
    let (low, high) = (low.clamp(0.0, 1.0), high.clamp(0.0, 1.0));
    let bar = Rect::new(
        Point::new(track.x + track.width * low, track.y),
        Size::new((track.width * (high - low)).max(track.height), track.height),
    );
    let mut shapes = vec![Shape::new(
        bar,
        track.height * 0.5,
        style.roles.assignment,
        Color::TRANSPARENT,
        0.0,
    )];
    if let Some(live) = live {
        let at = track.x + track.width * live.clamp(0.0, 1.0);
        let line = Rect::new(
            Point::new(at - width * 0.5, track.center_y() - height * 0.5),
            Size::new(width, height),
        );
        shapes.push(Shape::new(
            line,
            width * 0.5,
            style.surfaces.text,
            Color::TRANSPARENT,
            0.0,
        ));
    }
    shapes
}

/// Where a control's modulation dot goes: next to the control, clear of its
/// value and caption.
pub fn modulation_dot_centre(kind: &WidgetViewKind, rect: Rect, style: &Style) -> Point {
    match kind {
        // On a face's title band: on the control's top right corner, as a
        // badge. Beside it there is only the band's inset before the well's
        // edge, and the face's picture under it.
        WidgetViewKind::Toggle {
            name: NameSide::OnFace, ..
        } => {
            let track = toggle_track(rect, NameSide::OnFace, style);
            Point::new(track.x + track.width, track.y)
        }
        _ if kind.name_side() == NameSide::OnFace => {
            let control = control_box(rect, NameSide::OnFace, style);
            Point::new(control.x + control.width, control.y)
        }
        // At the top right, between the ring and the focus ring: the name
        // stands too near the bottom of the ring to leave room there.
        WidgetViewKind::Knob { .. } => {
            let c = knob_centre(rect, style);
            let [right, up] = style.canvas.controls.knob_dot;
            Point::new(c.x + right, c.y - up)
        }
        // In the middle of the bar's place beside the track.
        WidgetViewKind::Fader { vertical, .. } => fader_bar_point(rect, *vertical, 0.5, style),
        // In the middle of its reach bar's line.
        WidgetViewKind::Number { .. } => reach_track(kind, rect, style).center(),
        // Right of the track.
        WidgetViewKind::Toggle { name, .. } => {
            let track = toggle_track(rect, *name, style);
            let [inset, _] = style.canvas.controls.dot_inset;
            let beside = track.x + track.width + style.canvas.controls.toggle_dot_away;
            Point::new(beside.min(rect.x + rect.width - inset), track.y + track.height * 0.5)
        }
        // The top right corner of the cell, beside the caption or the face.
        // Clear of the tile's edge on a panel's last column.
        _ => {
            let [right, top] = style.canvas.controls.dot_inset;
            Point::new(rect.x + rect.width - right, rect.y + top)
        }
    }
}

/// An XY pad's focus ring, round the square and the bars on its left and
/// bottom edges, for a stroke `focus.width * px` wide, where `px` is one
/// screen pixel in canvas units. The stroke is drawn in screen pixels, so
/// below 100% zoom it is wider in canvas units, and the ring stands further
/// out so the stroke still covers neither bar.
pub(crate) fn xy_focus_ring(rect: Rect, px: f32, style: &Style) -> Rect {
    let controls = &style.canvas.controls;
    let area = xy_area(rect, style);
    let stroke = style.chrome.focus.width * px;
    let away = controls.xy_bar_away + controls.xy_bar * 0.5 + stroke;
    let over = style.chrome.focus.gap * px + stroke;
    Rect::new(
        Point::new(area.x - away, area.y - over),
        Size::new(area.width + 2.0 * away, area.height + over + away),
    )
}

/// Centre of a knob's dial: in the top rows of its 3 × 3 cell.
pub(crate) fn knob_centre(rect: Rect, style: &Style) -> Point {
    Point::new(rect.x + rect.width * 0.5, rect.y + GRID + style.canvas.knob.drop)
}

/// What a knob always draws: its ring, range arc, and live dot. Text beside
/// a knob may use the rest of the knob's cell (tile_text.rs). The focus
/// ring is left out: it shows only while the knob has keyboard focus, and
/// it stays above the caption anyway.
pub(crate) fn knob_drawn(rect: Rect, style: &Style) -> Rect {
    let centre = knob_centre(rect, style);
    let reach = style.canvas.knob.range_radius + style.canvas.controls.live_dot;
    Rect::new(
        Point::new(centre.x - reach, centre.y - reach),
        Size::new(2.0 * reach, 2.0 * reach),
    )
}

/// Centre of a knob's dial and the radius halfway across its range ring:
/// where a press on a modulated knob drags depth, not the value
/// (modulation.md, Arc drag). Both in world units. Tests use it to press
/// on the ring without counting pixels.
pub fn knob_range_ring(rect: Rect, style: &Style) -> (Point, f32) {
    let reach = range_ring_reach(style);
    (knob_centre(rect, style), (reach.start() + reach.end()) * 0.5)
}

/// The middle of what a switch, a light, a list, or a number draws: level
/// with the dials when its name is below it, and under its name otherwise
/// (panels.md, Two kinds of row).
fn named_centre(rect: Rect, name: NameSide, style: &Style) -> f32 {
    let controls = &style.canvas.controls;
    match name {
        // Inset from the well's top, inside the face, not on its rim.
        NameSide::OnFace => rect.y + style.chrome.space.row + controls.button_height / 2.0,
        // Level with a step grid's row, or with a strip above it, the box is
        // alone in its cell.
        _ if rect.height < 2.5 * GRID => rect.center_y(),
        NameSide::InPortRow(_) => rect.center_y(),
        NameSide::Below => knob_centre(rect, style).y,
        NameSide::Above => rect.y + controls.box_inset[1] + controls.button_height / 2.0,
    }
}

/// Centre of a light.
pub(crate) fn light_centre(rect: Rect, name: NameSide, style: &Style) -> Point {
    Point::new(rect.center_x(), named_centre(rect, name, style))
}

/// The bar of a meter: a narrow column in its 3 × 6 cell, above the label
/// row.
pub(crate) fn meter_track(rect: Rect, clips: bool, style: &Style) -> Rect {
    let top = if clips { CLIP_ROW } else { 0.0 };
    let (width, inset) = (style.canvas.controls.meter_width, style.canvas.controls.meter_inset);
    Rect::new(
        Point::new(rect.x + (rect.width - width) * 0.5, rect.y + top + inset),
        Size::new(width, rect.height - top - GRID - 2.0 * inset),
    )
}

/// Where a meter's peak hold readout is centred: the row below its bar.
pub(crate) fn meter_hold_centre(rect: Rect) -> Point {
    Point::new(rect.center_x(), rect.y + rect.height - GRID * 0.5)
}

/// The height of the row that holds a meter's clip light.
pub(crate) const CLIP_ROW: f32 = GRID;

/// A metering fader's slot: sunk, with the level after the fader rising
/// from the bottom in the audio colour and a peak hold line in the text
/// colour; dark, with no level, while the strip is not heard
/// (module-faces.md, Levels).
fn slot_meter_shapes(track: Rect, vertical: bool, meter: SlotMeter, style: &Style) -> Vec<Shape> {
    let radius = style.canvas.controls.track_radius;
    let mut shapes = vec![slot(track, radius, style)];
    if !meter.heard {
        shapes.push(Shape::new(
            track,
            radius,
            style.slot_silenced(),
            Color::TRANSPARENT,
            0.0,
        ));
        return shapes;
    }
    let rms = meter.rms.clamp(0.0, 1.0);
    if rms > 0.0 {
        shapes.push(Shape::new(
            fader_span(track, vertical, 0.0, rms),
            radius,
            style.slot_meter(),
            Color::TRANSPARENT,
            0.0,
        ));
    }
    let peak = meter.peak.clamp(rms, 1.0);
    if peak > 0.0 {
        let width = style.canvas.controls.peak_line;
        let line = if vertical {
            let y = track.y + track.height * (1.0 - peak);
            Rect::new(Point::new(track.x, y - width / 2.0), Size::new(track.width, width))
        } else {
            let x = track.x + track.width * peak;
            Rect::new(Point::new(x - width / 2.0, track.y), Size::new(width, track.height))
        };
        let colour = if meter.over {
            style.roles.warning_text
        } else {
            style.surfaces.text
        };
        shapes.push(Shape::new(line, 0.0, colour, Color::TRANSPARENT, 0.0));
    }
    shapes
}

/// The keys of a Keys widget: white keys first, then the black keys over
/// them, each held key in the amber of its own kind, and a dot at the foot
/// of each latched key (panel-widgets.md, Keys). The gaps are the tile's
/// colour showing between the keys, so a key has no edge.
fn keys_shapes(rect: Rect, keys: Option<&crate::KeysValue>, style: &Style) -> Vec<Shape> {
    let controls = &style.canvas.controls;
    let surfaces = &style.surfaces;
    let order = (0..crate::keys::KEYS)
        .filter(|&key| !crate::keys::is_black(key))
        .chain((0..crate::keys::KEYS).filter(|&key| crate::keys::is_black(key)));
    let mut shapes = Vec::with_capacity(crate::keys::KEYS + 2);
    for key in order {
        let black = crate::keys::is_black(key);
        let held = keys.is_some_and(|k| k.is_held(key));
        let away = keys.is_some_and(|k| k.is_away(key));
        let fill = match (black, held, away) {
            (false, false, _) => surfaces.key_white,
            (true, false, _) => surfaces.key_black,
            (false, true, false) => surfaces.key_held_white,
            (true, true, false) => surfaces.key_held_black,
            (false, true, true) => surfaces.key_away_white,
            (true, true, true) => surfaces.key_away_black,
        };
        let body = crate::keys::key_rect(rect, key, style);
        shapes.push(Shape::new(body, controls.key_radius, fill, fill, 0.0));
        if keys.is_some_and(|k| k.is_latched(key)) {
            // Against the held fill: the light of a white key on a dark
            // amber, the dark of a black key on a bright one.
            let dot = if black { surfaces.key_black } else { surfaces.key_white };
            let size = controls.key_dot;
            let centre = Point::new(body.center_x(), body.y + body.height - size * 1.5);
            shapes.push(circle(centre, size * 0.5, dot, dot, 0.0));
        }
    }
    shapes
}

/// The keyboard focus ring of a control, and its corner radius: around the
/// control itself, never its caption, so a value shown there stays clear
/// (panels.md, Interaction).
pub fn focus_ring(kind: &WidgetViewKind, rect: Rect, style: &Style) -> (Rect, f32) {
    let controls = &style.canvas.controls;
    let (round, boxed, plain) = (&controls.focus_round, &controls.focus_box, &controls.focus_plain);
    match kind {
        // Outside the modulation range arc, so focus never hides it. A
        // circle that wide would cut into the caption, so the ring is a
        // rounded rectangle: as far out as the arc needs at the top and
        // sides, and flatter at the bottom, where the arc has its gap.
        WidgetViewKind::Knob { .. } => {
            let c = knob_centre(rect, style);
            (
                Rect::new(
                    Point::new(
                        c.x - style.canvas.knob.focus_half_width,
                        c.y - style.canvas.knob.focus_top,
                    ),
                    Size::new(
                        2.0 * style.canvas.knob.focus_half_width,
                        style.canvas.knob.focus_top + style.canvas.knob.focus_bottom,
                    ),
                ),
                style.canvas.knob.focus_corner,
            )
        }
        // A wider fader's ring keeps its kind's own width round the track, so
        // it is clear of the tile's edge (panels.md, A given size).
        WidgetViewKind::Fader { vertical: true, .. } => {
            let drawn = fader_drawn(rect, true, style);
            let width = drawn.width.min(2.5 * GRID);
            (
                Rect::new(
                    Point::new(drawn.center_x() - width * 0.5, drawn.y),
                    Size::new(width, drawn.height),
                ),
                plain.radius,
            )
        }
        WidgetViewKind::Fader { vertical: false, .. } => (fader_drawn(rect, false, style), plain.radius),
        // Round the square and the bars on its left and bottom edges, not
        // the cell, which is wider. Over the square there is no bar, only
        // the focus ring's own gap, so it is clear of what is above.
        WidgetViewKind::XyPad { .. } => (xy_focus_ring(rect, 1.0, style), plain.radius),
        WidgetViewKind::Range { vertical, .. } => (fader_drawn(range_cell(kind, rect, style), *vertical, style), plain.radius),
        WidgetViewKind::Toggle { letter: Some(_), name } => (letter_button(rect, *name, style).expand(boxed.gap), boxed.radius),
        WidgetViewKind::Toggle { name, .. } => (toggle_track(rect, *name, style).expand(round.gap), round.radius),
        WidgetViewKind::Number { .. } => (number_area(kind, rect, style), boxed.radius),
        WidgetViewKind::Select { .. } | WidgetViewKind::TwoWay { .. } => {
            (control_box(rect, kind.name_side(), style).expand(boxed.gap), boxed.radius)
        }
        WidgetViewKind::Button => (button_body(rect, style).expand(round.gap), round.radius),
        // Round the whole keyboard; the focused key has its own ring and
        // bar inside (panel-widgets.md, Keys).
        WidgetViewKind::Keys | WidgetViewKind::Cases => (rect.expand(plain.gap), plain.radius),
        // Displays and notes never take focus.
        WidgetViewKind::Light { .. }
        | WidgetViewKind::Ring { .. }
        | WidgetViewKind::Readout { .. }
        | WidgetViewKind::Meter { .. }
        | WidgetViewKind::Scope { .. }
        | WidgetViewKind::LevelHistory
        | WidgetViewKind::Spectrum
        | WidgetViewKind::XyScope { .. }
        | WidgetViewKind::Shape { .. }
        | WidgetViewKind::Note { .. }
        // A curve is no focus stop, so it takes no ring.
        | WidgetViewKind::Curve(_) => (rect.expand(plain.gap), plain.radius),
        // A step grid and a crossing grid are focus stops, but the overlay
        // places a ring in screen pixels, wholly outside it (`overlay.rs`).
        WidgetViewKind::Grid(_) | WidgetViewKind::Crossings(_) => (rect.expand(plain.gap), plain.radius),
        // Inside its own area, so it never covers a port row or a control
        // (module-faces.md, A face as a focus stop). The overlay keeps the
        // inset in screen pixels.
        WidgetViewKind::Face(_) => (rect.expand(-crate::face::FOCUS_INSET), style.faces.well.radius),
    }
}

/// MIDI learn's armed mark on a control that also has the focus ring, inside
/// that ring, so the focus stays the outer mark (visual-system.md, Marks on
/// controls).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ArmedInFocus {
    /// A whole ring: its outer box and its corner radius.
    Ring(Rect, f32),
    /// A bar at each end of a list's or a number's box. Their text fills the
    /// box's height and their caption stands close above it, so a second ring
    /// would cover letters inside the focus ring or outside it.
    Ends([Rect; 2]),
}

/// Where the armed mark goes inside the focus ring of a control, at `px`
/// world units a screen pixel.
pub fn armed_in_focus(kind: &WidgetViewKind, rect: Rect, style: &Style, px: f32) -> ArmedInFocus {
    let (ring, radius) = focus_ring(kind, rect, style);
    let focus = style.chrome.focus.width * px;
    let inner = ring.expand(-focus);
    match kind {
        WidgetViewKind::Select { .. } | WidgetViewKind::TwoWay { .. } | WidgetViewKind::Number { .. } => {
            let width = style.canvas.learn_armed_width * px;
            // In a symbol's cell the bars run down the symbol and end a
            // little above its value's digits, so the value stays whole
            // while it changes (designer, 2026-12-21).
            let height = if matches!(kind, WidgetViewKind::Number { symbol: Some(_), .. }) {
                let digits = symbol_value_centre(rect, style).y
                    - kudelma_style::text::ABOVE_MIDDLE * crate::tile_text::LABEL_SIZE;
                digits - style.canvas.controls.symbol_clear * px - inner.y
            } else {
                inner.height
            };
            let bar = |x: f32| Rect::new(Point::new(x, inner.y), Size::new(width, height));
            ArmedInFocus::Ends([bar(inner.x), bar(inner.x + inner.width - width)])
        }
        _ => ArmedInFocus::Ring(inner, (radius - focus).max(0.0)),
    }
}

/// A fader's track: down the cell above the caption row, or across the cell
/// below it.
pub(crate) fn fader_track(rect: Rect, vertical: bool, style: &Style) -> Rect {
    let controls = &style.canvas.controls;
    let (width, inset) = (controls.track_width, controls.track_inset);
    if is_short_bar(rect, vertical) {
        // A pan bar: across the middle of its two rows, near their ends.
        let inset = controls.pan_inset;
        return Rect::new(
            Point::new(rect.x + inset, rect.center_y() - width / 2.0),
            Size::new(rect.width - 2.0 * inset, width),
        );
    }
    if vertical {
        Rect::new(
            Point::new(rect.center_x() - width / 2.0, rect.y + inset),
            Size::new(width, rect.height - GRID - 2.0 * inset),
        )
    } else {
        Rect::new(
            Point::new(rect.x + inset, rect.y + GRID + controls.fader_across - width / 2.0),
            Size::new(rect.width - 2.0 * inset, width),
        )
    }
}

/// True for a horizontal fader only two rows high, such as a mixer strip's
/// pan bar, which has no caption row (module-faces.md, The Levels face).
pub(crate) fn is_short_bar(rect: Rect, vertical: bool) -> bool {
    !vertical && rect.height < 3.0 * GRID
}

/// The part of a track from position `low` to position `high`.
fn fader_span(track: Rect, vertical: bool, low: f32, high: f32) -> Rect {
    if vertical {
        Rect::new(
            Point::new(track.x, track.y + track.height * (1.0 - high)),
            Size::new(track.width, track.height * (high - low)),
        )
    } else {
        Rect::new(
            Point::new(track.x + track.width * low, track.y),
            Size::new(track.width * (high - low), track.height),
        )
    }
}

/// A fader's handle at position `t`.
pub(crate) fn fader_handle(rect: Rect, vertical: bool, t: f32, style: &Style) -> Rect {
    let track = fader_track(rect, vertical, style);
    let centre = if vertical {
        Point::new(track.center_x(), track.y + track.height * (1.0 - t))
    } else {
        Point::new(track.x + track.width * t, track.center_y())
    };
    let [width, height] = if vertical {
        style.canvas.controls.upright_handle
    } else if is_short_bar(rect, vertical) {
        style.canvas.controls.pan_handle
    } else {
        style.canvas.controls.fader_handle
    };
    Rect::new(
        Point::new(centre.x - width / 2.0, centre.y - height / 2.0),
        Size::new(width, height),
    )
}

/// The modulation bar beside a track, from position `low` to `high`.
fn fader_bar(rect: Rect, vertical: bool, low: f32, high: f32, style: &Style) -> Rect {
    let track = fader_track(rect, vertical, style);
    let bar = style.canvas.controls.bar_width;
    fader_span(
        if vertical {
            Rect::new(
                Point::new(
                    track.center_x() + style.canvas.controls.fader_bar_away - bar / 2.0,
                    track.y,
                ),
                Size::new(bar, track.height),
            )
        } else {
            Rect::new(
                Point::new(
                    track.x,
                    track.center_y() + style.canvas.controls.fader_bar_away - bar / 2.0,
                ),
                Size::new(track.width, bar),
            )
        },
        vertical,
        low,
        high,
    )
}

/// The point at position `t` on the modulation bar: where the live dot goes.
/// With `t` at 0.5, tests and scripts press here to drag depth.
pub fn fader_bar_point(rect: Rect, vertical: bool, t: f32, style: &Style) -> Point {
    let track = fader_track(rect, vertical, style);
    let t = t.clamp(0.0, 1.0);
    if vertical {
        Point::new(
            track.center_x() + style.canvas.controls.fader_bar_away,
            track.y + track.height * (1.0 - t),
        )
    } else {
        Point::new(
            track.x + track.width * t,
            track.center_y() + style.canvas.controls.fader_bar_away,
        )
    }
}

/// True if a press at `world` is on the fader's modulation bar, or its place
/// beside the track: there a drag changes depth, not the value.
pub(crate) fn on_fader_bar(rect: Rect, vertical: bool, world: Point, style: &Style) -> bool {
    let track = fader_track(rect, vertical, style);
    let away = if vertical {
        world.x - track.center_x()
    } else {
        world.y - track.center_y()
    };
    let along = if vertical {
        track.y - BAR_REACH_ALONG <= world.y && world.y <= track.y + track.height + BAR_REACH_ALONG
    } else {
        track.x - BAR_REACH_ALONG <= world.x && world.x <= track.x + track.width + BAR_REACH_ALONG
    };
    let away_bar = style.canvas.controls.fader_bar_away;
    along && (away_bar - BAR_REACH_ACROSS..=away_bar + BAR_REACH_ACROSS).contains(&away)
}

/// What a fader always draws: its cell without the caption row. Text beside
/// it may use the rest.
pub(crate) fn fader_drawn(rect: Rect, vertical: bool, style: &Style) -> Rect {
    let overhang = style.canvas.controls.fader_overhang;
    if vertical {
        Rect::new(rect.position(), Size::new(rect.width, rect.height - GRID))
    } else {
        Rect::new(
            Point::new(rect.x, rect.y + GRID - overhang),
            Size::new(rect.width, rect.height - GRID + overhang),
        )
    }
}

/// A range's track: as a fader's, with more room around it on a horizontal
/// one for a bar on each side of the handles.
pub(crate) fn range_track(rect: Rect, vertical: bool, style: &Style) -> Rect {
    let track = fader_track(rect, vertical, style);
    if vertical {
        track
    } else {
        Rect::new(
            Point::new(
                track.x,
                rect.y + GRID + style.canvas.controls.range_across - style.canvas.controls.track_width / 2.0,
            ),
            track.size(),
        )
    }
}

/// The point at position `t` on a range's track.
pub(crate) fn range_point(rect: Rect, vertical: bool, t: f32, style: &Style) -> Point {
    let track = range_track(rect, vertical, style);
    if vertical {
        Point::new(track.center_x(), track.y + track.height * (1.0 - t))
    } else {
        Point::new(track.x + track.width * t, track.center_y())
    }
}

/// A range's handle at position `t`.
pub(crate) fn range_handle(rect: Rect, vertical: bool, t: f32, style: &Style) -> Rect {
    let at = range_point(rect, vertical, t, style);
    let [width, height] = if vertical {
        style.canvas.controls.upright_handle
    } else {
        style.canvas.controls.range_handle
    };
    Rect::new(
        Point::new(at.x - width / 2.0, at.y - height / 2.0),
        Size::new(width, height),
    )
}

/// How far a handle's modulation bar sits from the track: `low` before it and
/// `high` after it, so the two bars never overlap (panel-widgets.md, Range).
fn range_bar_offset(vertical: bool, part: ControlPart, style: &Style) -> f32 {
    let away = if vertical {
        style.canvas.controls.fader_bar_away
    } else {
        style.canvas.controls.range_bar_away
    };
    if part == ControlPart::Second { away } else { -away }
}

/// The point at position `t` on a handle's bar. With `t` at 0.5, tests and
/// scripts press here to drag depth.
pub fn range_bar_point(rect: Rect, vertical: bool, part: ControlPart, t: f32, style: &Style) -> Point {
    let at = range_point(rect, vertical, t.clamp(0.0, 1.0), style);
    let offset = range_bar_offset(vertical, part, style);
    if vertical {
        Point::new(at.x + offset, at.y)
    } else {
        Point::new(at.x, at.y + offset)
    }
}

/// A handle's modulation bar, from position `low` to `high`.
fn range_bar(rect: Rect, vertical: bool, part: ControlPart, low: f32, high: f32, style: &Style) -> Rect {
    let track = range_track(rect, vertical, style);
    let offset = range_bar_offset(vertical, part, style);
    let bar = style.canvas.controls.bar_width;
    let beside = if vertical {
        Rect::new(
            Point::new(track.center_x() + offset - bar / 2.0, track.y),
            Size::new(bar, track.height),
        )
    } else {
        Rect::new(
            Point::new(track.x, track.center_y() + offset - bar / 2.0),
            Size::new(track.width, bar),
        )
    };
    fader_span(beside, vertical, low, high)
}

/// The thin line at a handle's live value, across the track.
fn range_live_line(rect: Rect, vertical: bool, t: f32, style: &Style) -> Rect {
    let at = range_point(rect, vertical, t.clamp(0.0, 1.0), style);
    let width = style.canvas.controls.live_line;
    let [upright, flat] = style.canvas.controls.live_line_across;
    if vertical {
        Rect::new(
            Point::new(at.x - upright / 2.0, at.y - width / 2.0),
            Size::new(upright, width),
        )
    } else {
        Rect::new(
            Point::new(at.x - width / 2.0, at.y - flat / 2.0),
            Size::new(width, flat),
        )
    }
}

/// The handle whose modulation bar, or its place, is under `world`. There a
/// drag changes depth, not the value.
pub(crate) fn range_bar_at(rect: Rect, vertical: bool, world: Point, style: &Style) -> Option<ControlPart> {
    let track = range_track(rect, vertical, style);
    let (away, along) = if vertical {
        (
            world.x - track.center_x(),
            track.y - BAR_REACH_ALONG <= world.y && world.y <= track.y + track.height + BAR_REACH_ALONG,
        )
    } else {
        (
            world.y - track.center_y(),
            track.x - BAR_REACH_ALONG <= world.x && world.x <= track.x + track.width + BAR_REACH_ALONG,
        )
    };
    let near = |part| (away - range_bar_offset(vertical, part, style)).abs() <= RANGE_BAR_NEAR;
    if !along {
        None
    } else if near(ControlPart::Main) {
        Some(ControlPart::Main)
    } else if near(ControlPart::Second) {
        Some(ControlPart::Second)
    } else {
        None
    }
}

/// How far `world` lies from position `t`, along the track, in world units.
fn range_distance(rect: Rect, vertical: bool, t: f32, world: Point, style: &Style) -> f32 {
    let at = range_point(rect, vertical, t, style);
    if vertical {
        (world.y - at.y).abs()
    } else {
        (world.x - at.x).abs()
    }
}

/// Where a press takes a range's handle at `t` of its travel: within
/// `RANGE_REACH` of it along the track, across the whole widget `rect`.
/// What the target report measures (visual-system.md, Module anatomy).
pub fn range_handle_target(rect: Rect, vertical: bool, t: f32, style: &Style) -> Rect {
    let at = range_point(rect, vertical, t, style);
    if vertical {
        Rect::new(
            Point::new(rect.x, at.y - RANGE_REACH),
            Size::new(rect.width, 2.0 * RANGE_REACH),
        )
    } else {
        Rect::new(
            Point::new(at.x - RANGE_REACH, rect.y),
            Size::new(2.0 * RANGE_REACH, rect.height),
        )
    }
}

/// The handle nearer `world` along the track. A dropped cable goes to it, and
/// that handle's hover text shows (panel-widgets.md, Range).
pub(crate) fn range_nearest(
    rect: Rect,
    vertical: bool,
    low: f32,
    high: f32,
    world: Point,
    style: &Style,
) -> ControlPart {
    if range_distance(rect, vertical, low, world, style) <= range_distance(rect, vertical, high, world, style) {
        ControlPart::Main
    } else {
        ControlPart::Second
    }
}

/// What a press on a range takes (panel-widgets.md, Range).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum RangeGrab {
    /// One handle, on its side of the other. It stops at the other handle.
    Handle {
        /// `Main` for `low`, `Second` for `high`.
        part: ControlPart,
        /// True if it stays above the other handle. Set when it is taken, so a
        /// handle resting on the other cannot pass it on the next move.
        above: bool,
    },
    /// The band: both handles together, keeping the width.
    Band,
    /// Handles that overlap: the first movement decides.
    Either,
}

impl RangeGrab {
    /// A handle, on the side of the other that it is on now.
    pub(crate) fn handle(part: ControlPart, low: f32, high: f32) -> Self {
        let above = if part == ControlPart::Second {
            high >= low
        } else {
            low > high
        };
        Self::Handle { part, above }
    }

    /// What a press at `world` takes, or `None` on the track outside the band.
    pub(crate) fn at(rect: Rect, vertical: bool, low: f32, high: f32, world: Point, style: &Style) -> Option<Self> {
        let on_low = range_distance(rect, vertical, low, world, style) <= RANGE_REACH;
        let on_high = range_distance(rect, vertical, high, world, style) <= RANGE_REACH;
        let track = range_point(rect, vertical, 0.0, style);
        let end = range_point(rect, vertical, 1.0, style);
        let along = if vertical {
            (track.y - world.y) / (track.y - end.y)
        } else {
            (world.x - track.x) / (end.x - track.x)
        };
        match (on_low, on_high) {
            (true, true) => Some(Self::Either),
            (true, false) => Some(Self::handle(ControlPart::Main, low, high)),
            (false, true) => Some(Self::handle(ControlPart::Second, low, high)),
            (false, false) => (low.min(high) < along && along < low.max(high)).then_some(Self::Band),
        }
    }

    /// What a double-click here resets: the handle, or both.
    pub(crate) fn reset(self) -> ControlPart {
        match self {
            Self::Handle { part, .. } => part,
            Self::Band | Self::Either => ControlPart::Both,
        }
    }

    /// New positions after a move of `delta` along the track, and what the
    /// grab is from now on.
    pub(crate) fn moved(self, low: f32, high: f32, delta: f32) -> (Self, f32, f32) {
        match self {
            Self::Either if delta == 0.0 => (self, low, high),
            // The handle on that side of the other (panel-widgets.md, Range).
            Self::Either => {
                let part = match (delta > 0.0, high >= low) {
                    (true, true) | (false, false) => ControlPart::Second,
                    (true, false) | (false, true) => ControlPart::Main,
                };
                Self::Handle {
                    part,
                    above: delta > 0.0,
                }
                .moved(low, high, delta)
            }
            Self::Band => {
                let delta = delta.clamp(-low.min(high), 1.0 - low.max(high));
                (self, low + delta, high + delta)
            }
            Self::Handle { part, above } => {
                let (own, other) = if part == ControlPart::Second {
                    (high, low)
                } else {
                    (low, high)
                };
                let next = own + delta;
                let next = if above { next.max(other) } else { next.min(other) }.clamp(0.0, 1.0);
                if part == ControlPart::Second {
                    (self, low, next)
                } else {
                    (self, next, high)
                }
            }
        }
    }
}

/// Where a script aims to reach one value of a widget that binds two: the
/// handle of a range, or inside an XY pad at the middle of that value's edge.
/// `None` for any other widget.
pub fn part_bounds(kind: &WidgetViewKind, rect: Rect, position: f32, part: ControlPart, style: &Style) -> Option<Rect> {
    match kind {
        WidgetViewKind::Range { vertical, .. } => {
            Some(range_handle(range_cell(kind, rect, style), *vertical, position, style))
        }
        WidgetViewKind::XyPad { .. } => {
            let area = xy_area(rect, style);
            let at = if part == ControlPart::Second {
                Point::new(area.x + AIM_INSET, area.center_y())
            } else {
                Point::new(area.center_x(), area.y + area.height - AIM_INSET)
            };
            Some(Rect::new(
                Point::new(at.x - AIM_INSET / 2.0, at.y - AIM_INSET / 2.0),
                Size::new(AIM_INSET, AIM_INSET),
            ))
        }
        _ => None,
    }
}

/// An XY pad's square: above the caption row, with room at the left and at
/// the bottom for the modulation bars.
/// The two arms of the L-shaped tick in corner `corner` of an XY pad's
/// `area`, top left, top right, bottom left, then bottom right: a line
/// `line` wide along each edge, from the corner inward (panel-widgets.md,
/// XY pad).
pub fn corner_tick(area: Rect, corner: usize, line: f32, style: &Style) -> [Rect; 2] {
    let (length, inset) = (
        style.canvas.controls.corner_tick,
        style.canvas.controls.corner_tick_inset,
    );
    let left = area.x + inset;
    let right = area.x + area.width - inset;
    let top = area.y + inset;
    let bottom = area.y + area.height - inset;
    let (x, y) = match corner {
        0 => (left, top),
        1 => (right - line, top),
        2 => (left, bottom - line),
        _ => (right - line, bottom - line),
    };
    // Each arm runs from the corner's own point into the pad.
    let across_x = if corner.is_multiple_of(2) { x } else { right - length };
    let down_y = if corner < 2 { y } else { bottom - length };
    [
        Rect::new(Point::new(across_x, y), Size::new(length, line)),
        Rect::new(Point::new(x, down_y), Size::new(line, length)),
    ]
}

/// A number's width on the panel's grid.
const NUMBER_UNITS: u8 = 5;

/// The box of a list or a number, at the box height of the shared measures,
/// on the side of its name `name` gives.
pub(crate) fn control_box(rect: Rect, name: NameSide, style: &Style) -> Rect {
    let controls = &style.canvas.controls;
    // In a port row, as wide as in a cell of its own, and low enough that
    // the focus ring clears the row under it.
    if let NameSide::InPortRow(_) = name {
        let width = f32::from(NUMBER_UNITS) * GRID - 2.0 * controls.box_inset[0];
        return Rect::new(
            Point::new(
                rect.x + rect.width - width,
                rect.center_y() - controls.row_box_height / 2.0,
            ),
            Size::new(width, controls.row_box_height),
        );
    }
    let (side, height) = (controls.box_inset[0], controls.button_height);
    // On a face, inset from the well's side as from its top.
    let left = if name == NameSide::OnFace {
        style.chrome.space.row
    } else {
        side
    };
    Rect::new(
        Point::new(rect.x + left, named_centre(rect, name, style) - height / 2.0),
        Size::new(rect.width - left - side, height),
    )
}

/// What a number draws in its cell, for its focus ring and its arrows: its
/// box with the ring's gap, or a symbol's whole cell inside its well.
fn number_area(kind: &WidgetViewKind, rect: Rect, style: &Style) -> Rect {
    let controls = &style.canvas.controls;
    match kind {
        WidgetViewKind::Number { symbol: Some(_), .. } => rect.expand(-controls.symbol_inset),
        _ => control_box(rect, kind.name_side(), style).expand(controls.focus_box.gap),
    }
}

/// True for the first symbol of a row of them that touch: it draws the one
/// well they share.
fn opens_symbols(widgets: &[WidgetView], index: usize) -> bool {
    let at = &widgets[index];
    !widgets
        .iter()
        .any(|w| is_symbol(w) && w.y == at.y && w.x + w.size().0 == at.x)
}

/// True for a symbol over a value that shows.
fn is_symbol(widget: &WidgetView) -> bool {
    !widget.hidden && matches!(widget.kind, WidgetViewKind::Number { symbol: Some(_), .. })
}

/// The well shared by the symbols that touch in a row, from the one at
/// `index` on.
fn symbol_well(module: &crate::scene::ModuleView, index: usize) -> Option<Rect> {
    let widgets = &module.panel.widgets;
    let mut well = module.widget_bounds(index)?;
    let (mut end, y) = (widgets[index].x + widgets[index].size().0, widgets[index].y);
    while let Some(next) = widgets.iter().position(|w| is_symbol(w) && w.y == y && w.x == end) {
        well = well.union(module.widget_bounds(next)?);
        end = widgets[next].x + widgets[next].size().0;
    }
    // Inset at the top as at the sides, so a row of symbols under a face
    // stands apart from it, as every other box does (panel-widgets.md, Number).
    Some(Rect::new(
        Point::new(well.x + style_side(), well.y + style_side()),
        Size::new(well.width - 2.0 * style_side(), well.height - style_side()),
    ))
}

/// How far a box stands inside its cell: layout, so from the one definition.
fn style_side() -> f32 {
    kudelma_style::DARK.canvas.controls.box_inset[0]
}

/// A symbol's two lines in its cell: the whole shape, and the part its value
/// changes over it (panel-widgets.md, Symbol over a value).
fn symbol_lines(rect: Rect, symbol: &SymbolLines, style: &Style) -> Vec<Shape> {
    let controls = &style.canvas.controls;
    let [width, height] = controls.symbol;
    let (left, top) = (rect.center_x() - width / 2.0, rect.y + controls.symbol_top);
    let at = |[x, y]: [f32; 2]| Point::new(left + width * x, top + height * (1.0 - y));
    let line = |points: &'static [[f32; 2]], colour: Color| {
        points
            .windows(2)
            .map(move |ends| crate::face::phase_ring::segment(at(ends[0]), at(ends[1]), controls.symbol_line, colour))
    };
    line(symbol.rest, style.surfaces.control_edge)
        .chain(line(symbol.lit, style.roles.value))
        .collect()
}

/// Where a symbol's lines are drawn in its cell, with the width of a line
/// round them: what its name covers while it has the focus.
pub(crate) fn symbol_area(rect: Rect, style: &Style) -> Rect {
    let controls = &style.canvas.controls;
    let [width, height] = controls.symbol;
    Rect::new(
        Point::new(rect.center_x() - width / 2.0, rect.y + controls.symbol_top),
        Size::new(width, height),
    )
    .expand(controls.symbol_line)
}

/// The middle of a symbol's value text in its cell.
pub(crate) fn symbol_value_centre(rect: Rect, style: &Style) -> Point {
    Point::new(rect.center_x(), rect.y + style.canvas.controls.symbol_value)
}

/// The face of a button with a letter on it: the box height, inside its
/// cell.
pub(crate) fn letter_button(rect: Rect, name: NameSide, style: &Style) -> Rect {
    control_box(rect, name, style)
}

/// A readout's box, leaving a caption row above it.
pub(crate) fn number_box(rect: Rect, style: &Style) -> Rect {
    select_box(rect, style)
}

/// The thin track under a readout's text, which its strip fills.
fn readout_track(rect: Rect, style: &Style) -> Rect {
    let under = readout_box(rect, false, style);
    let height = style.canvas.controls.readout_strip;
    Rect::new(
        Point::new(under.x, under.y + under.height - height),
        Size::new(under.width, height),
    )
}

/// What a readout draws besides its text: the well behind its lines, or its
/// strip. Text alone has no box, which would look like a number to drag
/// (panel-widgets.md, Readout).
fn readout_shapes(rect: Rect, (strip, lines): (bool, u8), position: f32, style: &Style) -> Vec<Shape> {
    if lines > 0 {
        return vec![crate::face::sunk_well(rect, style)];
    }
    if !strip {
        return Vec::new();
    }
    let (track, slot) = (readout_track(rect, style), style.surfaces.slot);
    let mut shapes = vec![Shape::new(track, track.height / 2.0, slot, slot, 0.0)];
    shapes.extend(readout_strip(rect, position, style));
    shapes
}

/// A readout's strip (panel-widgets.md, Readout, Strip): `place`, 0 to 1,
/// as a bar in the phase colour along the inside of the box's bottom edge,
/// from the left. At 0 it draws nothing, so a cycle with no place to show
/// (its module writes 0) shows no bar.
pub fn readout_strip(rect: Rect, place: f32, style: &Style) -> Option<Shape> {
    let place = if place.is_finite() { place.clamp(0.0, 1.0) } else { 0.0 };
    if place <= 0.0 {
        return None;
    }
    let track = readout_track(rect, style);
    let width = (track.width * place).max(track.height);
    Some(Shape::new(
        Rect::new(track.position(), Size::new(width, track.height)),
        track.height / 2.0,
        style.roles.phase,
        Color::TRANSPARENT,
        0.0,
    ))
}

/// A ring widget's marks in `rect` (panel-widgets.md, Ring): the track in
/// the edge colour, the part of the cycle played in the phase colour, from
/// the top clockwise, and the hand at the step playing, `step` counted from
/// 1 out of `steps`. Step 0 plays nothing and draws the track alone. The
/// circles go to `arcs`; the hand is returned.
pub fn ring_shapes(rect: Rect, steps: u16, step: f32, style: &Style, arcs: &mut Vec<ArcShape>) -> Option<Shape> {
    let [radius, width] = style.canvas.controls.cycle_ring;
    let centre = rect.center();
    let tau = std::f32::consts::TAU;
    arcs.push(ArcShape::new(
        centre,
        radius,
        width,
        0.0,
        tau,
        style.surfaces.control_edge,
    ));
    if step < 1.0 || steps == 0 {
        return None;
    }
    let place = ((step.round() - 1.0) / f32::from(steps)).clamp(0.0, 1.0);
    if place > 0.0 {
        arcs.push(ArcShape::new(
            centre,
            radius,
            width,
            0.0,
            tau * place,
            style.roles.phase,
        ));
    }
    let hand = crate::face::phase_ring::polar(centre, radius, place);
    let inner = crate::face::phase_ring::polar(centre, radius * 0.35, place);
    Some(crate::face::phase_ring::segment(inner, hand, width, style.faces.now))
}

/// True for a select list that is drawn but opens for nobody: an app list
/// with nothing to choose, or a control with nothing behind it on an empty
/// slot. It draws no down mark, so it does not look like it opens, and
/// keeps its text colour, since its text is information.
pub(crate) fn opens_nothing(widget: &WidgetView) -> bool {
    widget.inert || widget.app_list().is_some_and(|list| list.inert.is_some())
}

/// A readout's box: as a number box's, under its caption. A status line
/// takes the row under it (panel-widgets.md, Readout).
pub(crate) fn readout_box(rect: Rect, status: bool, style: &Style) -> Rect {
    if status {
        // The rows between the caption's, if any, and the status line's.
        let caption = if rect.height < 2.5 * GRID { 0.0 } else { GRID };
        let rows = Rect::new(
            Point::new(rect.x, rect.y + caption),
            Size::new(rect.width, rect.height - caption - GRID),
        );
        return control_box(rows, NameSide::Above, style);
    }
    number_box(rect, style)
}

/// A readout's box in its cell.
pub(crate) fn select_box(rect: Rect, style: &Style) -> Rect {
    let [side, top] = style.canvas.controls.box_inset;
    Rect::new(
        Point::new(rect.x + side, rect.y + top),
        Size::new(
            rect.width - 2.0 * side,
            rect.height - top - style.canvas.controls.box_below,
        ),
    )
}

/// The face of a button: the width of its cell, with its caption on it
/// (panels.md, Panel layout, principle 10).
pub(crate) fn button_body(rect: Rect, style: &Style) -> Rect {
    let (inset, height) = (style.canvas.controls.button_inset, style.canvas.controls.button_height);
    let middle = named_centre(rect, NameSide::Above, style);
    Rect::new(
        Point::new(rect.x + inset, middle - height / 2.0),
        Size::new(rect.width - 2.0 * inset, height),
    )
}

/// The track of a toggle switch, level with the rest of its row.
pub(crate) fn toggle_track(rect: Rect, name: NameSide, style: &Style) -> Rect {
    let [width, height] = style.canvas.controls.toggle_track;
    // On a face its name stands to its left, so it keeps to the cell's
    // right edge.
    let x = match name {
        NameSide::OnFace => rect.x + rect.width - style.chrome.space.row - width,
        _ => rect.center_x() - width / 2.0,
    };
    Rect::new(
        Point::new(x, named_centre(rect, name, style) - height / 2.0),
        Size::new(width, height),
    )
}

/// A raised body, which a hand moves or presses, and the shadow under it
/// (visual-system.md, Shared measures).
pub(crate) fn raised(rect: Rect, radius: f32, fill: Color, style: &Style) -> [Shape; 2] {
    let controls = &style.canvas.controls;
    let under = &controls.cap_shadow;
    let below = Rect::new(
        Point::new(rect.x + under.offset_x, rect.y + under.offset_y),
        rect.size(),
    );
    [
        Shape::shadow(below, radius, under.colour, under.blur),
        Shape::new(rect, radius, fill, Color::TRANSPARENT, 0.0).raised(controls.cap_shade, controls.cap_light),
    ]
}

/// A sunk body, which is read or filled in: a box or a display.
pub(crate) fn sunk(rect: Rect, radius: f32, style: &Style) -> Shape {
    Shape::new(rect, radius, style.surfaces.well, Color::TRANSPARENT, 0.0).sunk(style.canvas.controls.well_shade)
}

/// A sunk slot, which a bar or a cap fills: a track or an empty cell.
pub(crate) fn slot(rect: Rect, radius: f32, style: &Style) -> Shape {
    Shape::new(rect, radius, style.surfaces.slot, Color::TRANSPARENT, 0.0).sunk(style.canvas.controls.well_shade)
}

/// The cap of a fader or a range: a raised body with a line across it at
/// the value.
fn cap(rect: Rect, vertical: bool, style: &Style) -> [Shape; 3] {
    let controls = &style.canvas.controls;
    let [thick, long] = controls.cap_line;
    let size = if vertical {
        Size::new(long, thick)
    } else {
        Size::new(thick, long)
    };
    let centre = rect.center();
    let line = Rect::new(
        Point::new(centre.x - size.width / 2.0, centre.y - size.height / 2.0),
        size,
    );
    let [shadow, body] = raised(rect, controls.handle_radius, style.surfaces.cap, style);
    [
        shadow,
        body,
        Shape::new(line, thick / 2.0, style.surfaces.text, Color::TRANSPARENT, 0.0),
    ]
}

/// How far a lit button's body sits below its resting body's centre: the
/// body drops by the shadow's offset, and its lit face starts one more
/// offset down. A label moves down by this while the button is on, so it
/// stays centred in the box that is drawn, as an unlit button's is.
pub(crate) fn button_label_drop(style: &Style) -> f32 {
    style.canvas.controls.cap_shadow.offset_y * 1.5
}

/// A button's body: raised while it is off, and pressed in and lit while it
/// is on, its label moved down with it ([`button_label_drop`]).
pub(crate) fn button(rect: Rect, on: bool, style: &Style) -> Vec<Shape> {
    let radius = style.canvas.controls.button_radius;
    if on {
        // Pressed in, so the state never rests on colour alone: the body
        // moves down by its shadow's drop, where it rested on the tile, and
        // the shadow falls inside along its top edge.
        let drop = style.canvas.controls.cap_shadow.offset_y;
        let pressed = Rect::new(Point::new(rect.x, rect.y + drop), rect.size());
        let shade = Shape::new(
            pressed,
            radius,
            style.canvas.controls.cap_shadow.colour,
            Color::TRANSPARENT,
            0.0,
        );
        let lit_rect = Rect::new(
            Point::new(pressed.x, pressed.y + drop),
            Size::new(pressed.width, pressed.height - drop),
        );
        let lit = Shape::new(lit_rect, radius, style.roles.value, Color::TRANSPARENT, 0.0);
        vec![shade, lit.sunk(style.canvas.controls.well_shade)]
    } else {
        raised(rect, radius, style.surfaces.cap, style).to_vec()
    }
}

/// A two-state button while a cable decides over it: sunk whether it is on or
/// off, with no raise, so it does not look like it takes a press. On is lit
/// (panel-widgets.md, A toggle a cable drives).
pub(crate) fn driven_button(rect: Rect, on: bool, style: &Style) -> Shape {
    let fill = if on { style.roles.value } else { style.surfaces.slot };
    Shape::new(rect, style.canvas.controls.button_radius, fill, Color::TRANSPARENT, 0.0)
        .sunk(style.canvas.controls.well_shade)
}

/// A knob's pointer at `angle`, clockwise from the top: a box
/// `canvas.knob.pointer` wide from `pointer_from` out to the body's edge,
/// turned to the angle, in the text colour, so it reads on the raised body.
pub(crate) fn knob_pointer(centre: Point, angle: f32, style: &Style) -> Shape {
    let knob = &style.canvas.knob;
    let length = knob.body - knob.pointer_from;
    let middle = knob.pointer_from + length * 0.5;
    let at = Point::new(centre.x + middle * angle.sin(), centre.y - middle * angle.cos());
    let rect = Rect::new(
        Point::new(at.x - knob.pointer * 0.5, at.y - length * 0.5),
        Size::new(knob.pointer, length),
    );
    Shape::new(rect, knob.pointer * 0.5, style.surfaces.text, Color::TRANSPARENT, 0.0).turned(angle)
}

fn circle(centre: Point, radius: f32, fill: Color, border: Color, border_width: f32) -> Shape {
    let rect = Rect::new(
        Point::new(centre.x - radius, centre.y - radius),
        Size::new(radius * 2.0, radius * 2.0),
    );
    Shape::new(rect, radius, fill, border, border_width)
}

/// How a drag on a number control turns pointer movement into a new value:
/// which way it reads, and how many screen pixels make the full range.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ValueDrag {
    /// True if movement along the screen's x axis counts. Otherwise y does.
    horizontal: bool,
    /// True if movement along either axis counts: right and up both raise.
    both: bool,
    /// Screen pixels for the full range.
    throw: f32,
}

impl ValueDrag {
    /// A knob: up raises, and the full range is 200 pixels at any zoom.
    pub const KNOB: Self = Self {
        horizontal: false,
        both: false,
        throw: MIN_THROW,
    };

    /// A fader: along its track. The full range is the track on screen, and
    /// at least 200 pixels, so a short fader is never coarse (panel-widgets.md,
    /// Fader).
    pub fn fader(rect: Rect, vertical: bool, zoom: f32, style: &Style) -> Self {
        let track = fader_track(rect, vertical, style);
        let length = if vertical { track.height } else { track.width };
        Self {
            horizontal: !vertical,
            both: false,
            throw: (length * zoom).max(MIN_THROW),
        }
    }

    /// A range: along its track, like a fader.
    pub fn range(rect: Rect, vertical: bool, zoom: f32, style: &Style) -> Self {
        Self::fader(rect, vertical, zoom, style)
    }

    /// A bar on one axis of an XY pad: along that axis, over the pad's throw.
    pub fn xy_axis(area: Rect, part: ControlPart, zoom: f32) -> Self {
        Self {
            horizontal: part != ControlPart::Second,
            both: false,
            throw: xy_throw(area, zoom),
        }
    }

    /// A number: up or right raises. A whole number takes `200 / steps` pixels per
    /// value, and at least 4, so a small range feels like a knob and a large
    /// range never skips a value (panel-widgets.md, Number).
    pub fn number(steps: u32) -> Self {
        let steps = steps as f32;
        Self {
            horizontal: false,
            both: true,
            throw: (steps * (MIN_THROW / steps.max(1.0)).max(MIN_PIXELS_PER_STEP)).max(MIN_THROW),
        }
    }

    /// Where a screen point lies along the drag, growing as the value does.
    pub fn along(&self, screen: Point) -> f32 {
        if self.both {
            screen.x - screen.y
        } else if self.horizontal {
            screen.x
        } else {
            -screen.y
        }
    }

    /// A new position after the pointer moved `moved` pixels along the drag.
    /// Shift is 10 times finer.
    pub fn moved(&self, position: f32, moved: f32, fine: bool) -> f32 {
        (position + self.delta(moved, fine)).clamp(0.0, 1.0)
    }

    /// How far `moved` pixels go, as a share of the full range. Not clamped:
    /// a change that is not one value's position can be as large as the move.
    pub fn delta(&self, moved: f32, fine: bool) -> f32 {
        let scale = if fine { 0.1 } else { 1.0 };
        moved / self.throw * scale
    }

    /// Whether this drag goes left and right. Otherwise it goes up and down.
    pub fn is_horizontal(&self) -> bool {
        self.horizontal
    }
}

/// What one arrow key press adds to a continuous control, as a share of its
/// travel.
const ARROW_SHARE: f32 = 0.01;
/// The same with Shift held.
const ARROW_SHARE_FINE: f32 = 0.001;

/// How far one arrow key press, without Shift, moves a control that holds a
/// number, as a share of its travel: 1% for a continuous value, one step
/// for a whole-number parameter, or the step the parameter declares.
/// `None` for a control with no travel, such as a toggle or a choice.
///
/// A screen reader's slider declares this as its step, so what it says and
/// what [`arrow_step`] does cannot differ.
pub fn arrow_share(kind: &WidgetViewKind) -> Option<f32> {
    match kind {
        WidgetViewKind::Number { key_step, .. } if *key_step > 0.0 => Some(*key_step),
        WidgetViewKind::Knob { steps } | WidgetViewKind::Fader { steps, .. } | WidgetViewKind::Number { steps, .. }
            if *steps > 0 =>
        {
            Some(1.0 / *steps as f32)
        }
        WidgetViewKind::Knob { .. }
        | WidgetViewKind::Fader { .. }
        | WidgetViewKind::Number { .. }
        | WidgetViewKind::XyPad { .. }
        | WidgetViewKind::Range { .. }
        | WidgetViewKind::Crossings(_) => Some(ARROW_SHARE),
        _ => None,
    }
}

/// Where one arrow key press moves a control: the new positions of its
/// first and second value, from the ones it has now. `part` is the value
/// the key moves: `Main` or `Second` for one value of an XY pad or one
/// handle of a range, `Both` for a range's band. `up` is Up or Right, or Down
/// or Right on a select, whose next choice is the one below.
/// `fine` is Shift, 10 times finer on a continuous value. A control with
/// one value gets `second` back as it was.
///
/// `None` for a widget an arrow key does not move this way: a button, or
/// one that only shows a value.
///
/// This is the one place that says what an arrow key does to a control.
/// The keyboard uses it, and so does a screen reader's Increment and
/// Decrement (ui-layer.md, section 7, rule 5).
pub fn arrow_step(
    kind: &WidgetViewKind,
    part: ControlPart,
    main: f32,
    second: f32,
    up: bool,
    fine: bool,
) -> Option<(f32, f32)> {
    let sign = if up { 1.0 } else { -1.0 };
    match kind {
        // A parameter can declare its own step (panel-widgets.md, Number).
        WidgetViewKind::Number { key_step, .. } if *key_step > 0.0 => {
            let step = key_step * if fine { 0.1 } else { 1.0 };
            Some(((main + sign * step).clamp(0.0, 1.0), second))
        }
        WidgetViewKind::Knob { steps } | WidgetViewKind::Fader { steps, .. } | WidgetViewKind::Number { steps, .. } => {
            Some((knob_step(main, up, fine, *steps), second))
        }
        // Two ends, as a toggle's: the second choice is "up", and a key
        // stops there (panel-widgets.md, Two-way box).
        WidgetViewKind::Toggle { .. } | WidgetViewKind::TwoWay { .. } => Some((if up { 1.0 } else { 0.0 }, second)),
        // A choice's position is the index of its option. A step passes over
        // the options the list leaves out, and stays put when no other is
        // left that way.
        WidgetViewKind::Select { options, held, .. } => {
            let now = main.round().max(0.0) as usize;
            let mut rows = listed_options(options.len(), held, now).into_iter();
            let next = if up {
                rows.find(|&row| row > now)
            } else {
                rows.rfind(|&row| row < now)
            };
            Some((next.unwrap_or(now.min(options.len().saturating_sub(1))) as f32, second))
        }
        WidgetViewKind::XyPad { .. } => match part {
            ControlPart::Main => Some((knob_step(main, up, fine, 0), second)),
            ControlPart::Second => Some((main, knob_step(second, up, fine, 0))),
            _ => None,
        },
        // A crossing's level steps as a knob's; its mute takes no arrow.
        WidgetViewKind::Crossings(_) => {
            matches!(part, ControlPart::Level(_)).then(|| (knob_step(main, up, fine, 0), second))
        }
        WidgetViewKind::Range { .. } => {
            let grab = match part {
                ControlPart::Both => RangeGrab::Band,
                part => RangeGrab::handle(part, main, second),
            };
            Some(range_step(grab, main, second, up, fine))
        }
        _ => None,
    }
}

/// The option each row of a select's list shows, while the control is at
/// option `now`: every one of its `count` options but the `held` ones, and
/// `now` even when it is held (panels.md, Choices held back).
pub fn listed_options(count: usize, held: &[u32], now: usize) -> Vec<usize> {
    (0..count)
        .filter(|&option| option == now || !held.contains(&(option as u32)))
        .collect()
}

/// A range's positions after one arrow key press on one piece, `Main` for
/// the low and `Second` for the high, which stops at the other: what an
/// arrow on a face handle whose twin is a range piece does.
pub fn range_piece_step(part: ControlPart, low: f32, high: f32, up: bool, fine: bool) -> (f32, f32) {
    let grab = RangeGrab::Handle {
        part,
        above: part == ControlPart::Second,
    };
    range_step(grab, low, high, up, fine)
}

/// A range's positions after one arrow key press on what `grab` holds.
pub(crate) fn range_step(grab: RangeGrab, low: f32, high: f32, up: bool, fine: bool) -> (f32, f32) {
    let step = if fine { ARROW_SHARE_FINE } else { ARROW_SHARE };
    let (_, low, high) = grab.moved(low, high, if up { step } else { -step });
    (low, high)
}

/// A knob's new position after one arrow key press: 1% of the range, 0.1%
/// with Shift, or one step for a whole-number parameter.
pub(crate) fn knob_step(position: f32, up: bool, fine: bool, steps: u32) -> f32 {
    let step = if steps > 0 {
        1.0 / steps as f32
    } else if fine {
        ARROW_SHARE_FINE
    } else {
        ARROW_SHARE
    };
    let next = if up { position + step } else { position - step };
    next.clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests;
