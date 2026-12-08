//! Panel controls on tiles: their live values and their GPU instances
//! (ADR-0013). Spec: `docs/design/panels.md`, Module panels on tiles.
//!
//! Values live apart from the [`Scene`]. Changing one rebuilds only the
//! controls' instances, never the tiles, ports, or cables (ADR-0010).

use crate::gpu::Arc as ArcShape;
use crate::input::ControlPart;
use crate::scene::{GRID, SHAPE_ROWS, Scene, WidgetView, WidgetViewKind};
use crate::trace::Segment;
use loom_style::{MeterZone, Style};
use loom_ui::paint::Shape;
use loom_ui_core::{Color, Point, Rect, Size};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};

mod dashes;

/// Where a press grabs a knob's range arc instead of the knob, from its
/// centre: from just outside its ring to a little past the arc. The sizes
/// and the margins, how far a press may miss, are the style's
/// (`canvas.knob`), so a press lands where the arc is drawn.
pub(crate) fn range_ring_reach(style: &Style) -> std::ops::RangeInclusive<f32> {
    let knob = &style.canvas.knob;
    knob.radius + knob.range_press_inside..=knob.range_press_outside + knob.range_radius
}

/// The fewest screen pixels for a number control's full range.
const MIN_THROW: f32 = 200.0;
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
const BAR_REACH_ACROSS: f32 = 2.5;
/// How far either side of a range handle's modulation bar a press still
/// takes it, narrower since two bars sit close: hit slop.
const RANGE_BAR_NEAR: f32 = 1.5;
/// Where a script aims inside an XY pad for one value, in from the middle
/// of that value's edge, and the side of the box it aims at.
const AIM_INSET: f32 = 4.0;
/// How far outside a segment a press still takes it: hit slop.
const SEGMENT_SLOP: f32 = 0.5;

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
    /// Knob and fader: position from 0 to 1. Toggle and button: 0 or 1. Radio and
    /// select: option index. Light: brightness from 0 to 1. Meter: RMS level from 0 to 1.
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
    /// Set while the value is past an end of the control's travel: an arrow
    /// at that end points past it (panels.md, Values on the front panel).
    pub beyond: Option<Beyond>,
    /// The second value of an XY pad or a range. The fields above then hold
    /// the first value, and `text` holds both, as the widget says them.
    pub second: Option<PartValue>,
    /// A face: its curves, its handles' places, and its words
    /// (module-faces.md). `None` for every other widget.
    pub face: Option<crate::face::FaceValue>,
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
    /// radio button, or a knob whose arc has zero length. A filled dot.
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
    /// Each face's bands, keyed by (module, widget, read): the read is the
    /// frequency a handle sets, by its parameter's name. A band runs from
    /// the knob's value to the value the module uses, as places on the
    /// face's axis (module-faces.md, The band). A live value.
    bands: HashMap<(u32, usize), Vec<Band>>,
    /// Each face's description: its settings and live values, which move
    /// while audio plays, so a live value apart from the face's picture
    /// (module-faces.md, rule 2).
    face_texts: HashMap<(u32, usize), String>,
    /// The words of each step grid lane's length mark, keyed by (module,
    /// widget, lane): the length, the value playing while it is modulated,
    /// and the knob that sets it. A live value, as a face's words are, so a
    /// modulated length rebuilds no grid (panel-widgets.md, Step grid,
    /// Length mark). Each keeps the mark its words were built from, so a
    /// tick that changes nothing builds no words.
    grid_marks: HashMap<(u32, usize, usize), (crate::LengthMark, String)>,
    /// How many times a length mark's words were built, for a test that
    /// a tick with nothing new builds none.
    #[cfg(test)]
    mark_words_built: usize,
    /// Each module's spoken line, the words its own panel forms for a
    /// screen reader (canvas-accessibility.md, rule 19). It reads display
    /// values, so it is a live value.
    spoken: HashMap<u32, String>,
    /// Each number line's live marks: its dots and arrows from probes.
    /// The overlay draws them every frame, so a change moves no generation
    /// and rebuilds no control (module-faces.md, Drawing).
    line_live: HashMap<(u32, usize), crate::number_line::LineLive>,
    /// Each phase ring's live phases, step, and lamp, for the overlay, as
    /// for the number lines.
    ring_live: HashMap<(u32, usize), crate::phase_ring::RingLive>,
    /// Each step grid's playing steps, for the overlay, as for the number
    /// lines.
    /// A sorted map, so the overlay draws them in the same order every run.
    grid_playing: std::collections::BTreeMap<(u32, usize), GridPlaying>,
    /// Moves when a face's live words, a number line's or a ring's live
    /// marks, or a step grid's playing step change: what the draw key reads
    /// for them, and the control buffer's key does not.
    marks: u64,
    /// Moves when a step grid's playing step changes: the draw key reads it
    /// at every motion setting, so a new step wakes the window.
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
            bands: HashMap::new(),
            face_texts: HashMap::new(),
            grid_marks: HashMap::new(),
            #[cfg(test)]
            mark_words_built: 0,
            spoken: HashMap::new(),
            line_live: HashMap::new(),
            ring_live: HashMap::new(),
            grid_playing: std::collections::BTreeMap::new(),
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
    pub fn set(&mut self, module: u32, widget: usize, value: WidgetValue) {
        if self.values.get(&(module, widget)) != Some(&value) {
            self.values.insert((module, widget), value);
            self.generation = NEXT_GENERATION.fetch_add(1, Ordering::Relaxed);
            self.steady = self.generation;
        }
    }

    /// Sets a widget's value as a live one, as [`PanelValues::set`] does,
    /// for a display's reading or a control's live dot: the live
    /// generation moves with it, and the steady one does not, so what
    /// follows only steady values does not rebuild while audio plays.
    pub fn set_live(&mut self, module: u32, widget: usize, value: WidgetValue) {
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
    pub fn refresh(&mut self, module: u32, widget: usize, value: WidgetValue) {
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

    /// Sets or clears lane `lane`'s length mark on the grid at widget
    /// `widget`, as a live value. The words are built only when the mark
    /// changed, and the live generation moves only when the words did.
    pub fn set_grid_mark(&mut self, module: u32, widget: usize, lane: usize, mark: Option<crate::LengthMark>) {
        let key = (module, widget, lane);
        let Some(mark) = mark else {
            if self.grid_marks.remove(&key).is_some() {
                self.live = NEXT_GENERATION.fetch_add(1, Ordering::Relaxed);
            }
            return;
        };
        let old = self.grid_marks.get_mut(&key);
        if old.as_ref().is_some_and(|(kept, _)| *kept == mark) {
            return;
        }
        let words = mark.words();
        #[cfg(test)]
        {
            self.mark_words_built += 1;
        }
        match old {
            // A mark that says the same, such as a value playing that is
            // the length again, keeps its words and moves nothing.
            Some((kept, old_words)) if *old_words == words => *kept = mark,
            Some(entry) => {
                *entry = (mark, words);
                self.live = NEXT_GENERATION.fetch_add(1, Ordering::Relaxed);
            }
            None => {
                self.grid_marks.insert(key, (mark, words));
                self.live = NEXT_GENERATION.fetch_add(1, Ordering::Relaxed);
            }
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

    /// Every grid's playing steps the app gave, by tile and grid widget.
    pub fn grids_playing(&self) -> impl Iterator<Item = ((u32, usize), &GridPlaying)> {
        self.grid_playing.iter().map(|(&key, playing)| (key, playing))
    }

    /// The playing steps of the grid at widget `widget`, if the app gave
    /// any.
    pub fn grid_playing(&self, module: u32, widget: usize) -> Option<&GridPlaying> {
        self.grid_playing.get(&(module, widget))
    }

    /// The words of lane `lane`'s length mark on the grid at widget
    /// `widget`, if the app gave them.
    pub fn grid_mark(&self, module: u32, widget: usize, lane: usize) -> Option<&str> {
        self.grid_marks
            .get(&(module, widget, lane))
            .map(|(_, words)| words.as_str())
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

    /// Sets what a number line shows live. Gives whether it changed, so the
    /// caller asks for a frame only then. No generation moves: the overlay
    /// and the paint list read it on every frame.
    pub fn set_line_live(&mut self, module: u32, widget: usize, live: crate::number_line::LineLive) -> bool {
        if self.line_live.get(&(module, widget)) == Some(&live) {
            return false;
        }
        self.line_live.insert((module, widget), live);
        self.marks += 1;
        true
    }

    /// Sets what a phase ring shows live, and its handles' places, which
    /// follow its phases (Phase Shift's arc ends at the input's hand plus
    /// the offset). Gives whether anything changed. No generation moves:
    /// the overlay draws a ring's live marks and its handle on every frame.
    pub fn set_ring_live(
        &mut self,
        module: u32,
        widget: usize,
        live: crate::phase_ring::RingLive,
        handles: Vec<crate::HandlePlace>,
    ) -> bool {
        let mut changed = false;
        if let Some(face) = self.values.get_mut(&(module, widget)).and_then(|v| v.face.as_mut())
            && face.handles != handles
        {
            face.handles = handles;
            changed = true;
        }
        if self.ring_live.get(&(module, widget)) != Some(&live) {
            self.ring_live.insert((module, widget), live);
            changed = true;
        }
        if changed {
            self.marks += 1;
        }
        changed
    }

    /// What a phase ring shows live, if it has read anything.
    pub fn ring_live(&self, module: u32, widget: usize) -> Option<&crate::phase_ring::RingLive> {
        self.ring_live.get(&(module, widget))
    }

    /// What a number line shows live, if it has read anything.
    pub fn line_live(&self, module: u32, widget: usize) -> Option<&crate::number_line::LineLive> {
        self.line_live.get(&(module, widget))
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

    /// Moves whenever a step grid's playing step changes. The draw key
    /// reads it at every motion setting: no tick asks for a grid's frame, so
    /// without it a new step would wait for something else to draw.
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
    /// Knob bodies and pointers, toggles, radio buttons, and lights.
    pub shapes: Vec<Shape>,
    /// Result preview curves, drawn over the shapes with the trace
    /// pipeline, and a face's curves.
    pub lines: Vec<Segment>,
    /// Shapes over the lines: a face's cutoff lines and handles
    /// (module-faces.md, H3).
    pub over: Vec<Shape>,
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
            for (index, widget) in module.panel.widgets.iter().enumerate() {
                let Some(rect) = module.widget_bounds(index) else {
                    continue;
                };
                let position = values.position(module.id, index);
                // A control with nothing behind it shows no value: its
                // track and body only (sub-patches.md, Empty slots).
                let dimmed = values.get(module.id, index).is_some_and(|v| v.dimmed);
                let modulation = values
                    .get(module.id, index)
                    .map_or(ModulationMark::None, |v| v.modulation);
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
                            knob.arc,
                            knob.start,
                            knob.sweep,
                            style.surfaces.control_edge,
                        ));
                        // At least a short cap, so a knob at its minimum
                        // still reads as live (visual-system.md, Knobs).
                        if !dimmed {
                            arcs.push(ArcShape::new(
                                centre,
                                knob.radius,
                                knob.arc,
                                knob.start,
                                knob.sweep * t.max(knob.start_cap),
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
                        // The body, recessed, and an orange pointer from near
                        // the centre to the body's edge at the value's angle:
                        // the angle marks the value, so its place never
                        // rests on colour (visual-system.md, Knobs).
                        shapes.push(circle(
                            centre,
                            knob.body,
                            style.surfaces.knob_body,
                            Color::TRANSPARENT,
                            0.0,
                        ));
                        if !dimmed {
                            shapes.push(knob_pointer(centre, knob.start + knob.sweep * t, style));
                        }
                    }
                    WidgetViewKind::Fader { vertical, .. } => {
                        let t = position.clamp(0.0, 1.0);
                        let track = fader_track(rect, *vertical, style);
                        shapes.push(Shape::new(
                            track,
                            style.canvas.controls.track_radius,
                            style.surfaces.control_edge,
                            Color::TRANSPARENT,
                            0.0,
                        ));
                        if !dimmed {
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
                            shapes.push(Shape::new(
                                fader_handle(rect, *vertical, t, style),
                                style.canvas.controls.handle_radius,
                                style.surfaces.control_body,
                                style.canvas.controls.handle_edge,
                                style.canvas.controls.handle_edge_width,
                            ));
                        }
                    }
                    WidgetViewKind::XyPad { .. } => {
                        let area = xy_area(rect, style);
                        let value = values.get(module.id, index);
                        let second = value.and_then(|v| v.second.as_ref());
                        let (x, y) = (
                            position.clamp(0.0, 1.0),
                            second.map_or(0.0, |s| s.position.clamp(0.0, 1.0)),
                        );
                        // A control a player drags has a recessed body, as a
                        // knob does (visual-system.md, Surfaces).
                        shapes.push(Shape::new(
                            area,
                            style.canvas.controls.pad_radius,
                            style.surfaces.knob_body,
                            style.surfaces.control_edge,
                            style.canvas.controls.body_edge,
                        ));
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
                        let vertical = *vertical;
                        let value = values.get(module.id, index);
                        let second = value.and_then(|v| v.second.as_ref());
                        let low = position.clamp(0.0, 1.0);
                        let high = second.map_or(0.0, |s| s.position.clamp(0.0, 1.0));
                        let track = range_track(rect, vertical, style);
                        shapes.push(Shape::new(
                            track,
                            style.canvas.controls.track_radius,
                            style.surfaces.control_edge,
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
                            shapes.push(Shape::new(
                                range_handle(rect, vertical, at, style),
                                style.canvas.controls.handle_radius,
                                style.surfaces.control_body,
                                style.canvas.controls.handle_edge,
                                style.canvas.controls.handle_edge_width,
                            ));
                        }
                    }
                    WidgetViewKind::Toggle => {
                        let on = position >= 0.5;
                        let track = toggle_track(rect, style);
                        let fill = if on {
                            style.roles.value
                        } else {
                            style.surfaces.control_track
                        };
                        let edge = if on { fill } else { style.surfaces.control_edge };
                        shapes.push(Shape::new(
                            track,
                            style.canvas.controls.toggle_radius,
                            fill,
                            edge,
                            style.canvas.controls.body_edge,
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
                    WidgetViewKind::Radio { options } => {
                        let chosen = position.round() as usize;
                        for i in 0..options.len() {
                            let centre = radio_centre(rect, i, style);
                            let fill = if i == chosen {
                                style.roles.value
                            } else {
                                style.surfaces.tile
                            };
                            shapes.push(circle(
                                centre,
                                style.canvas.controls.radio_dot,
                                fill,
                                style.surfaces.control_edge,
                                style.canvas.controls.body_edge,
                            ));
                        }
                    }
                    WidgetViewKind::Segmented { options, .. } => {
                        let chosen = position.round() as usize;
                        for i in 0..options.len() {
                            let fill = if i == chosen {
                                style.roles.value
                            } else {
                                style.surfaces.control_body
                            };
                            shapes.push(Shape::new(
                                segment_rect(rect, i, options.len(), style),
                                style.canvas.controls.segment_radius,
                                fill,
                                style.surfaces.control_edge,
                                style.canvas.controls.body_edge,
                            ));
                        }
                    }
                    WidgetViewKind::Number { .. } => {
                        shapes.push(Shape::new(
                            number_box(rect, style),
                            style.canvas.controls.box_radius,
                            style.surfaces.control_body,
                            style.surfaces.control_edge,
                            style.canvas.controls.body_edge,
                        ));
                    }
                    // A surface that reads as a display, not an editable box.
                    WidgetViewKind::Readout { .. } => {
                        shapes.push(Shape::new(
                            number_box(rect, style),
                            style.canvas.controls.display_radius,
                            style.surfaces.tile,
                            style.surfaces.tile_edge,
                            style.canvas.controls.edge,
                        ));
                    }
                    WidgetViewKind::Select { .. } => {
                        let box_rect = select_box(rect, style);
                        shapes.push(Shape::new(
                            box_rect,
                            style.canvas.controls.box_radius,
                            style.surfaces.control_body,
                            style.surfaces.control_edge,
                            style.canvas.controls.body_edge,
                        ));
                        // A read-only list opens nothing, so it draws no
                        // down mark (panel-widgets.md, App list).
                        if !opens_nothing(widget) {
                            let controls = &style.canvas.controls;
                            let arrow_x = box_rect.x + box_rect.width - controls.arrow_inset;
                            let centre = Point::new(arrow_x + controls.arrow[0] * 0.5, box_rect.center_y());
                            shapes.extend(arrow(centre, Pointing::Down, controls.arrow, style));
                        }
                    }
                    WidgetViewKind::Light => {
                        let b = position.clamp(0.0, 1.0);
                        let fill = style.light(b);
                        shapes.push(circle(
                            light_centre(rect, style),
                            style.canvas.controls.light,
                            fill,
                            style.surfaces.tile_edge,
                            style.canvas.controls.light_edge,
                        ));
                    }
                    WidgetViewKind::Button => {
                        let on = position >= 0.5;
                        let fill = if on {
                            style.roles.value
                        } else {
                            style.surfaces.control_track
                        };
                        let edge = if on { fill } else { style.surfaces.control_edge };
                        shapes.push(Shape::new(
                            button_body(rect, style),
                            style.canvas.controls.button_radius,
                            fill,
                            edge,
                            style.canvas.controls.body_edge,
                        ));
                    }
                    WidgetViewKind::Scope { .. } => {
                        // The frame and its centre line. The trace has its
                        // own buffer (`trace.rs`), so a new trace never
                        // rebuilds these.
                        let area = crate::trace::trace_area(rect);
                        shapes.push(Shape::new(
                            area,
                            style.canvas.controls.display_radius,
                            style.surfaces.canvas,
                            style.surfaces.tile_edge,
                            style.canvas.controls.edge,
                        ));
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
                    WidgetViewKind::XyScope => {
                        // The frame and a faint cross at 0. The trace has its
                        // own buffer.
                        let area = crate::trace::trace_draw_area(rect, &widget.kind, aged);
                        shapes.push(Shape::new(
                            area,
                            style.canvas.controls.display_radius,
                            style.surfaces.canvas,
                            style.surfaces.tile_edge,
                            style.canvas.controls.edge,
                        ));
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
                        shapes.push(Shape::new(
                            area,
                            style.canvas.controls.display_radius,
                            style.surfaces.canvas,
                            style.surfaces.tile_edge,
                            style.canvas.controls.edge,
                        ));
                    }
                    WidgetViewKind::Meter { zero, .. } if *zero > 0.0 => {
                        // A value that runs down from 0 draws from there.
                        let track = meter_track(rect, false, style);
                        shapes.push(Shape::new(
                            track,
                            style.canvas.controls.meter_radius,
                            style.roles.light_off,
                            style.surfaces.tile_edge,
                            style.canvas.controls.edge,
                        ));
                        let (low, high) = (position.clamp(0.0, 1.0).min(*zero), position.clamp(0.0, 1.0).max(*zero));
                        if high > low {
                            let bar = Rect::new(
                                Point::new(track.x, track.y + track.height * (1.0 - high)),
                                Size::new(track.width, track.height * (high - low)),
                            );
                            // An ordinary meter bar's colour, so a meter
                            // has one look whatever its family.
                            let colour = meter_colour(high, style);
                            shapes.push(Shape::new(
                                bar,
                                style.canvas.controls.meter_radius,
                                colour,
                                Color::TRANSPARENT,
                                0.0,
                            ));
                        }
                    }
                    WidgetViewKind::Meter { clips, .. } => {
                        let track = meter_track(rect, *clips, style);
                        if *clips {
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
                            shapes.push(Shape::new(
                                track,
                                style.canvas.controls.meter_radius,
                                style.roles.light_off,
                                style.surfaces.tile_edge,
                                style.canvas.controls.edge,
                            ));
                            let rms = rms.clamp(0.0, 1.0);
                            if rms > 0.0 {
                                let height = track.height * rms;
                                let bar = Rect::new(
                                    Point::new(track.x, track.y + track.height - height),
                                    Size::new(track.width, height),
                                );
                                shapes.push(Shape::new(
                                    bar,
                                    style.canvas.controls.meter_radius,
                                    meter_colour(rms, style),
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
                                shapes.push(Shape::new(line, 0.0, style.surfaces.text, Color::TRANSPARENT, 0.0));
                            }
                        }
                    }
                    WidgetViewKind::Shape { signal, .. } => {
                        // The signal colour of the output it describes, as a
                        // face's curve takes; dim text with none bound.
                        let line_colour = signal.map_or(style.surfaces.text_dim, |role| style.signal(role));
                        let plot = preview_plot(rect, style);
                        shapes.push(Shape::new(
                            plot,
                            style.canvas.controls.display_radius,
                            style.surfaces.tile,
                            style.surfaces.tile_edge,
                            style.canvas.controls.edge,
                        ));
                        let value = values.get(module.id, index);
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
                    WidgetViewKind::Face(face) => {
                        let value = values.get(module.id, index).and_then(|v| v.face.as_ref());
                        let bands: Vec<[f32; 2]> = face
                            .handles
                            .iter()
                            .filter_map(|handle| handle.axes.first())
                            .filter_map(|axis| values.band(module.id, index, &axis.param))
                            .collect();
                        let full = steps.of(module.id) == crate::Detail::Full;
                        let mut picture = crate::face::Picture {
                            shapes: &mut shapes,
                            lines: &mut lines,
                            over: &mut over,
                        };
                        let layout = crate::face::FaceLayout::drawn(rect, face, full, aged);
                        crate::face::build(&layout, face, value, &bands, full, style, &mut picture);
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
        // out of use (sub-patches.md, Empty slots).
        for module in scene.modules() {
            for index in 0..module.panel.widgets.len() {
                let Some(rect) = module.widget_bounds(index) else {
                    continue;
                };
                if values.get(module.id, index).is_some_and(|v| v.dimmed) {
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

/// The box a preview draws in, in its widget's cell `rect`.
fn preview_plot(rect: Rect, style: &Style) -> Rect {
    let [side, top] = style.canvas.controls.plot_inset;
    Rect::new(
        Point::new(rect.x + side, rect.y + top),
        Size::new(rect.width - 2.0 * side, rect.height - GRID - top - side),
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
/// at its back and half as deep, in the dim text colour. The canvas draws
/// boxes, so it is thin strips, half an arrow's stroke each, that narrow
/// evenly to the tip. A step grid's scrollbar ends in these: an arrow that
/// steps one, not the stepped mark of a list (panel-widgets.md, Step grid,
/// Scrolling).
pub(crate) fn triangle(centre: Point, pointing: Pointing, base: f32, style: &Style) -> Vec<Shape> {
    let controls = &style.canvas.controls;
    let strip = controls.arrow[1] / 2.0;
    let count = (base / 2.0 / strip).round().max(1.0);
    let back = -count * strip / 2.0;
    (0..count as usize)
        .map(|i| {
            let i = i as f32;
            let width = base * (1.0 - i / count);
            let along = back + i * strip;
            let across = -width / 2.0;
            let (at, size) = match pointing {
                Pointing::Right => (Point::new(along, across), Size::new(strip, width)),
                Pointing::Left => (Point::new(-along - strip, across), Size::new(strip, width)),
                Pointing::Down => (Point::new(across, along), Size::new(width, strip)),
                Pointing::Up => (Point::new(across, -along - strip), Size::new(width, strip)),
            };
            Shape::new(
                Rect::new(Point::new(centre.x + at.x, centre.y + at.y), size),
                0.0,
                style.surfaces.text_dim,
                Color::TRANSPARENT,
                0.0,
            )
        })
        .collect()
}

/// The arrow of a control whose value is past an end of its travel: beside
/// that end of a knob's arc, outside its focus ring, on a fader's handle,
/// and inside that edge of a number's box. Other controls have no travel to point past.
fn beyond_mark(kind: &WidgetViewKind, rect: Rect, beyond: Beyond, style: &Style) -> Vec<Shape> {
    let controls = &style.canvas.controls;
    let (t, side, level) = match beyond {
        Beyond::Below => (0.0, -1.0, (Pointing::Left, Pointing::Down)),
        Beyond::Above => (1.0, 1.0, (Pointing::Right, Pointing::Up)),
    };
    let mut size = controls.arrow;
    let (centre, pointing) = match kind {
        // In the corner the ring's round corner leaves free, its end level
        // with the ring's, so it stays with the dial and above the caption.
        WidgetViewKind::Knob { .. } => {
            size = controls.knob_arrow;
            let [widest, stroke] = size;
            let away = 1.5 * GRID - 1.5 * stroke;
            let dial = knob_centre(rect, style);
            let end = dial.y + style.canvas.knob.focus_bottom;
            (Point::new(dial.x + side * away, end - 0.5 * widest), level.0)
        }
        WidgetViewKind::Fader { vertical, .. } => {
            let handle = fader_handle(rect, *vertical, t, style);
            (handle.center(), if *vertical { level.1 } else { level.0 })
        }
        WidgetViewKind::Number { .. } => {
            let area = number_box(rect, style);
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
        | (WidgetViewKind::Knob { .. } | WidgetViewKind::Fader { .. }, ModulationMark::Range { .. }) => None,
        // An XY pad draws a mark at each edge.
        (WidgetViewKind::XyPad { .. } | WidgetViewKind::Range { .. }, _) => None,
        // Displays have no parameter, so no assignments.
        (
            WidgetViewKind::Light
            | WidgetViewKind::Readout { .. }
            | WidgetViewKind::Meter { .. }
            | WidgetViewKind::Scope { .. }
            | WidgetViewKind::LevelHistory
            | WidgetViewKind::Spectrum
            | WidgetViewKind::XyScope
            | WidgetViewKind::Shape { .. },
            _,
        ) => None,
        (_, ModulationMark::Ring) => Some(circle(centre, dot, Color::TRANSPARENT, style.roles.assignment, ring)),
        (_, ModulationMark::Range { .. } | ModulationMark::Dot) => {
            Some(circle(centre, dot, style.roles.assignment, Color::TRANSPARENT, 0.0))
        }
    }
}

/// Where a control's modulation dot goes: next to the control, clear of its
/// value and caption.
pub fn modulation_dot_centre(kind: &WidgetViewKind, rect: Rect, style: &Style) -> Point {
    match kind {
        // In the gap at the bottom of the ring, clear of the knob body.
        WidgetViewKind::Knob { .. } => {
            let c = knob_centre(rect, style);
            Point::new(
                c.x,
                c.y + style.canvas.knob.radius + style.canvas.controls.knob_dot_below,
            )
        }
        // In the middle of the bar's place beside the track.
        WidgetViewKind::Fader { vertical, .. } => fader_bar_point(rect, *vertical, 0.5, style),
        // Right of the track.
        WidgetViewKind::Toggle => {
            let track = toggle_track(rect, style);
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

/// True for a toggle or a light in a cell as tall as a knob's, beside knobs
/// (panels.md, A given size).
pub(crate) fn beside_knobs(rect: Rect) -> bool {
    rect.height >= 3.0 * GRID
}

/// Centre of a light: in the top row of its 3 × 2 cell, or level with the
/// dials beside it.
pub(crate) fn light_centre(rect: Rect, style: &Style) -> Point {
    if beside_knobs(rect) {
        return knob_centre(rect, style);
    }
    Point::new(
        rect.x + rect.width * 0.5,
        rect.y + GRID * 0.5 + style.canvas.controls.light_drop,
    )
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

/// Meter level, from 0 to 1, for a decibel value (-60 dB to 0 dB).
fn level_of_db(db: f32) -> f32 {
    (db + 60.0) / 60.0
}

/// Green below -12 dB, amber up to -3 dB, red above (panels.md, Meter
/// widget).
pub(crate) fn meter_colour(level: f32, style: &Style) -> Color {
    let zone = if level < level_of_db(-12.0) {
        MeterZone::Low
    } else if level < level_of_db(-3.0) {
        MeterZone::Middle
    } else {
        MeterZone::High
    };
    style.meter(zone)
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
            let width = drawn.width.min(2.0 * GRID);
            (
                Rect::new(
                    Point::new(drawn.center_x() - width * 0.5, drawn.y),
                    Size::new(width, drawn.height),
                ),
                plain.radius,
            )
        }
        WidgetViewKind::Fader { vertical: false, .. } => (fader_drawn(rect, false, style), plain.radius),
        WidgetViewKind::XyPad { .. } => (fader_drawn(rect, true, style), plain.radius),
        WidgetViewKind::Range { vertical, .. } => (fader_drawn(rect, *vertical, style), plain.radius),
        WidgetViewKind::Toggle => (toggle_track(rect, style).expand(round.gap), round.radius),
        WidgetViewKind::Number { .. } => (number_box(rect, style).expand(boxed.gap), boxed.radius),
        WidgetViewKind::Select { .. } => (select_box(rect, style).expand(boxed.gap), boxed.radius),
        // The segments, below the caption row.
        WidgetViewKind::Segmented { options, .. } => {
            let first = segment_rect(rect, 0, options.len(), style);
            let last = segment_rect(rect, options.len().saturating_sub(1), options.len(), style);
            (
                first.union(last).expand(controls.focus_segments.gap),
                controls.focus_segments.radius,
            )
        }
        WidgetViewKind::Button => (button_body(rect, style).expand(round.gap), round.radius),
        // The options, below the caption row.
        WidgetViewKind::Radio { .. } => (
            Rect::new(
                Point::new(rect.x, rect.y + GRID),
                Size::new(rect.width, rect.height - GRID),
            )
            .expand(plain.gap),
            plain.radius,
        ),
        // Displays and notes never take focus.
        WidgetViewKind::Light
        | WidgetViewKind::Readout { .. }
        | WidgetViewKind::Meter { .. }
        | WidgetViewKind::Scope { .. }
        | WidgetViewKind::LevelHistory
        | WidgetViewKind::Spectrum
        | WidgetViewKind::XyScope
        | WidgetViewKind::Shape { .. }
        | WidgetViewKind::Note { .. }
        // A curve is no focus stop, so it takes no ring.
        | WidgetViewKind::Curve(_) => (rect.expand(plain.gap), plain.radius),
        // A step grid is a focus stop, but the overlay places its ring in
        // screen pixels, wholly outside it (`overlay.rs`).
        WidgetViewKind::Grid(_) => (rect.expand(plain.gap), plain.radius),
        // Inside its own area, so it never covers a port row or a control
        // (module-faces.md, A face as a focus stop). The overlay keeps the
        // inset in screen pixels.
        WidgetViewKind::Face(_) => (rect.expand(-crate::face::FOCUS_INSET), style.faces.well.radius),
    }
}

/// A fader's track: down the cell above the caption row, or across the cell
/// below it.
pub(crate) fn fader_track(rect: Rect, vertical: bool, style: &Style) -> Rect {
    let controls = &style.canvas.controls;
    let (width, inset) = (controls.track_width, controls.track_inset);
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
        WidgetViewKind::Range { vertical, .. } => Some(range_handle(rect, *vertical, position, style)),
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
pub fn xy_area(rect: Rect, style: &Style) -> Rect {
    let away = style.canvas.controls.xy_bar_away + style.canvas.controls.xy_bar;
    let inset = style.canvas.controls.xy_inset;
    let side = (rect.height - GRID - away - inset).min(rect.width - 2.0 * away);
    Rect::new(
        Point::new(rect.center_x() - side * 0.5, rect.y + inset),
        Size::new(side, side),
    )
}

/// The world point of the pad's point at these positions: `x` grows to the
/// right, and `y` grows upward.
pub(crate) fn xy_point(area: Rect, x: f32, y: f32) -> Point {
    Point::new(area.x + area.width * x, area.y + area.height * (1.0 - y))
}

/// The positions of a world point on the pad, inside its square.
pub(crate) fn xy_position(area: Rect, world: Point) -> (f32, f32) {
    (
        ((world.x - area.x) / area.width).clamp(0.0, 1.0),
        (1.0 - (world.y - area.y) / area.height).clamp(0.0, 1.0),
    )
}

/// The modulation bar of one axis, from position `low` to `high`: along the
/// bottom edge for `x`, and along the left edge for `y`.
fn xy_bar(area: Rect, part: ControlPart, low: f32, high: f32, style: &Style) -> Rect {
    let width = style.canvas.controls.xy_bar;
    if part == ControlPart::Second {
        Rect::new(
            Point::new(
                area.x - style.canvas.controls.xy_bar_away - width * 0.5,
                area.y + area.height * (1.0 - high),
            ),
            Size::new(width, area.height * (high - low)),
        )
    } else {
        Rect::new(
            Point::new(
                area.x + area.width * low,
                area.y + area.height + style.canvas.controls.xy_bar_away - width * 0.5,
            ),
            Size::new(area.width * (high - low), width),
        )
    }
}

/// The point at position `t` on one axis's bar. With `t` at 0.5, tests and
/// scripts press here to drag depth.
pub fn xy_edge_point(area: Rect, part: ControlPart, t: f32, style: &Style) -> Point {
    if part == ControlPart::Second {
        Point::new(
            area.x - style.canvas.controls.xy_bar_away,
            area.y + area.height * (1.0 - t),
        )
    } else {
        Point::new(
            area.x + area.width * t,
            area.y + area.height + style.canvas.controls.xy_bar_away,
        )
    }
}

/// The axis whose modulation bar, or its place, is under `world`. There a
/// drag changes depth, not the value.
pub(crate) fn xy_bar_at(area: Rect, world: Point, style: &Style) -> Option<ControlPart> {
    let beside = |distance: f32| {
        let away = style.canvas.controls.xy_bar_away;
        (away - BAR_REACH_ACROSS..=away + BAR_REACH_ACROSS).contains(&distance)
    };
    let along_x = area.x - BAR_REACH_ALONG <= world.x && world.x <= area.x + area.width + BAR_REACH_ALONG;
    let along_y = area.y - BAR_REACH_ALONG <= world.y && world.y <= area.y + area.height + BAR_REACH_ALONG;
    if along_x && beside(world.y - (area.y + area.height)) {
        Some(ControlPart::Main)
    } else if along_y && beside(area.x - world.x) {
        Some(ControlPart::Second)
    } else {
        None
    }
}

/// The axis whose edge is nearest `world`: the bottom edge for `x`, and the
/// left edge for `y`. A dropped cable goes to it (panel-widgets.md, XY pad).
pub(crate) fn xy_nearest_edge(area: Rect, world: Point) -> ControlPart {
    let bottom = (area.y + area.height - world.y).abs();
    let left = (world.x - area.x).abs();
    if bottom <= left {
        ControlPart::Main
    } else {
        ControlPart::Second
    }
}

/// The outline that shows which edge takes a dropped cable.
pub(crate) fn xy_edge_ring(area: Rect, part: ControlPart, style: &Style) -> Rect {
    xy_bar(area, part, 0.0, 1.0, style).expand(1.5)
}

/// How many screen pixels make an XY pad's full range: its square on screen,
/// and at least 200 pixels, as for a fader.
pub(crate) fn xy_throw(area: Rect, zoom: f32) -> f32 {
    (area.width * zoom).max(MIN_THROW)
}

/// A number's box, leaving a caption row above it.
pub(crate) fn number_box(rect: Rect, style: &Style) -> Rect {
    select_box(rect, style)
}

/// True for a select list that is drawn but opens for nobody: an app list
/// with nothing to choose, or a control with nothing behind it on an empty
/// slot. It draws no down mark, so it does not look like it opens, and
/// keeps its text colour, since its text is information.
pub(crate) fn opens_nothing(widget: &WidgetView) -> bool {
    widget.inert || widget.app_list().is_some_and(|list| list.inert.is_some())
}

/// The closed select box, leaving a caption row above it.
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

/// The face of a button: its whole cell, with its caption on it
/// (panels.md, Panel layout, principle 10).
pub(crate) fn button_body(rect: Rect, style: &Style) -> Rect {
    let inset = style.canvas.controls.button_inset;
    Rect::new(
        Point::new(rect.x + inset, rect.y + inset),
        Size::new(rect.width - 2.0 * inset, rect.height - 2.0 * inset),
    )
}

/// The track of a toggle switch: in the top row of its 3 × 2 cell, or level
/// with the dials beside it.
fn toggle_track(rect: Rect, style: &Style) -> Rect {
    let [left, top] = style.canvas.controls.toggle_inset;
    let [width, height] = style.canvas.controls.toggle_track;
    let top = if beside_knobs(rect) {
        knob_centre(rect, style).y - height * 0.5
    } else {
        rect.y + top
    };
    Rect::new(Point::new(rect.x + left, top), Size::new(width, height))
}

/// Centre of radio option `i`: two grid rows each, below the label row,
/// so each option is a 24 px target at 100% zoom.
pub(crate) fn radio_centre(rect: Rect, i: usize, style: &Style) -> Point {
    Point::new(
        rect.x + style.canvas.controls.radio_inset,
        rect.y + GRID * (2.0 * i as f32 + 2.0),
    )
}

/// The radio option under a world point, if any.
/// Segment `index` of a segmented control with `count` segments: equal
/// shares of the bottom row, with a 1-unit gap between them.
pub(crate) fn segment_rect(rect: Rect, index: usize, count: usize, style: &Style) -> Rect {
    let (inset, gap) = (style.canvas.controls.segment_inset, style.canvas.controls.segment_gap);
    let count = count.max(1) as f32;
    let width = (rect.width - 2.0 * inset) / count;
    Rect::new(
        Point::new(rect.x + inset + width * index as f32, rect.y + GRID),
        Size::new(width - gap, GRID - gap),
    )
}

/// Where option `index` of a radio or a segmented control is drawn: the
/// option's row, or its segment. `None` for any other widget, and for an
/// index past the last option. A screen reader's cursor goes here.
pub fn option_bounds(kind: &WidgetViewKind, rect: Rect, index: usize, style: &Style) -> Option<Rect> {
    match kind {
        WidgetViewKind::Radio { options } if index < options.len() => Some(Rect::new(
            Point::new(rect.x, rect.y + GRID * (2.0 * index as f32 + 1.0)),
            Size::new(rect.width, 2.0 * GRID),
        )),
        WidgetViewKind::Segmented { options, .. } if index < options.len() => {
            Some(segment_rect(rect, index, options.len(), style))
        }
        _ => None,
    }
}

/// The centre of segment `index`, for tests and scripts that click it.
pub fn segment_centre(rect: Rect, index: usize, count: usize, style: &Style) -> Point {
    segment_rect(rect, index, count, style).center()
}

/// The segment of a segmented control under a world point, if any.
/// Where a press takes segment `index` of a segmented control in `rect`:
/// its whole column, the caption row included, so it is a 24 px target at
/// 100% zoom though the segment drawn is shorter (visual-system.md, Module
/// anatomy, Pointer targets).
pub fn segment_target(rect: Rect, index: usize, count: usize, style: &Style) -> Rect {
    let segment = segment_rect(rect, index, count, style).expand(SEGMENT_SLOP);
    Rect::new(Point::new(segment.x, rect.y), Size::new(segment.width, rect.height))
}

pub(crate) fn segment_at(rect: Rect, count: usize, point: Point, style: &Style) -> Option<usize> {
    (0..count).find(|&i| segment_target(rect, i, count, style).contains(point))
}

pub(crate) fn radio_option(rect: Rect, options: usize, point: Point) -> Option<usize> {
    let rows = (point.y - rect.y) / GRID - 1.0;
    let row = (rows / 2.0).floor() as isize;
    (rows >= 0.0 && row >= 0 && (row as usize) < options).then_some(row as usize)
}

/// A knob's pointer at `angle`, clockwise from the top: a box
/// `canvas.knob.pointer` wide from `pointer_from` out to the body's edge,
/// turned to the angle, in the value orange.
pub(crate) fn knob_pointer(centre: Point, angle: f32, style: &Style) -> Shape {
    let knob = &style.canvas.knob;
    let length = knob.body - knob.pointer_from;
    let middle = knob.pointer_from + length * 0.5;
    let at = Point::new(centre.x + middle * angle.sin(), centre.y - middle * angle.cos());
    let rect = Rect::new(
        Point::new(at.x - knob.pointer * 0.5, at.y - length * 0.5),
        Size::new(knob.pointer, length),
    );
    Shape::new(rect, knob.pointer * 0.5, style.roles.value, Color::TRANSPARENT, 0.0).turned(angle)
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
    /// Screen pixels for the full range.
    throw: f32,
}

impl ValueDrag {
    /// A knob: up raises, and the full range is 200 pixels at any zoom.
    pub const KNOB: Self = Self {
        horizontal: false,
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
            throw: xy_throw(area, zoom),
        }
    }

    /// A number: up raises. A whole number takes `200 / steps` pixels per
    /// value, and at least 4, so a small range feels like a knob and a large
    /// range never skips a value (panel-widgets.md, Number).
    pub fn number(steps: u32) -> Self {
        let steps = steps as f32;
        Self {
            horizontal: false,
            throw: (steps * (MIN_THROW / steps.max(1.0)).max(MIN_PIXELS_PER_STEP)).max(MIN_THROW),
        }
    }

    /// Where a screen point lies along the drag, growing as the value does.
    pub fn along(&self, screen: Point) -> f32 {
        if self.horizontal { screen.x } else { -screen.y }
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
        | WidgetViewKind::Range { .. } => Some(ARROW_SHARE),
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
        WidgetViewKind::Toggle => Some((if up { 1.0 } else { 0.0 }, second)),
        // A choice's position is the index of its option.
        WidgetViewKind::Radio { options }
        | WidgetViewKind::Select { options, .. }
        | WidgetViewKind::Segmented { options, .. } => {
            let last = options.len().saturating_sub(1) as f32;
            Some(((main.round() + sign).clamp(0.0, last), second))
        }
        WidgetViewKind::XyPad { .. } => match part {
            ControlPart::Main => Some((knob_step(main, up, fine, 0), second)),
            ControlPart::Second => Some((main, knob_step(second, up, fine, 0))),
            ControlPart::Both => None,
        },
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
