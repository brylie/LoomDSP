//! What each data widget on a module's panel shows (panel-widgets.md, Step
//! grid): a step grid's lanes from the descriptor, and its cells from the
//! node's pattern, for the canvas's [`DataViews`].
//!
//! A refresh runs on every meter and light tick and every knob turn, so the
//! app works a grid's cells out again only when what they come from moved:
//! its slot's pattern or a length parameter's base value. The canvas then
//! keeps each grid's picture until those cells change.

use loom_canvas::{DataViews, GridCell, GridData, GridLaneView, GridView, LaneForm};
use loom_core::{Controller, DataKind, GridSpec, LaneKind, ModuleDescriptor, Node, Pattern, SlotData, Widget};
use loom_patch::Hierarchy;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

mod curves;
mod pickers;
mod playing;
pub(crate) use curves::curve_view;
pub(crate) use pickers::{picker_view, picker_words};
pub(crate) use playing::fill_playing;

#[cfg(test)]
mod tests;

// The canvas draws a step grid at the size the panel description gives it,
// so the two must agree on its units: the canvas takes plain data and does
// not depend on loom-core, so each has its own constants.
const _: () = assert!(
    loom_canvas::CELL_UNITS == loom_core::CELL_UNITS
        && loom_canvas::LABEL_UNITS == loom_core::LABEL_UNITS
        && loom_canvas::BAR_UNITS == loom_core::BAR_UNITS,
    "the canvas and the panel description size a step grid alike"
);

/// What a lane of kind `kind` draws.
fn form(kind: LaneKind) -> LaneForm {
    match kind {
        LaneKind::Gates => LaneForm::Gates,
        LaneKind::Values => LaneForm::Values,
        LaneKind::Both => LaneForm::Both,
        LaneKind::Chords => LaneForm::Chords,
    }
}

/// The lane kinds of the pattern slot the step grid `widget` of `d` is on.
fn lane_kinds(d: &ModuleDescriptor, widget: &Widget) -> &'static [LaneKind] {
    let slot = widget.data_slot().and_then(|name| d.data_index(name));
    match slot.map(|index| d.data[index].kind) {
        Some(DataKind::Pattern(pattern)) => pattern.lanes,
        _ => &[],
    }
}

/// The canvas view of the step grid `widget`, `spec`, on `d`'s panel: each
/// lane's name and what it holds, the steps across, and whether it scrolls.
pub(crate) fn grid_view(d: &ModuleDescriptor, widget: &Widget, spec: &GridSpec) -> GridView {
    let kinds = lane_kinds(d, widget);
    GridView {
        lanes: spec
            .lanes
            .iter()
            .zip(kinds)
            .map(|(lane, kind)| GridLaneView {
                label: lane.label.to_string(),
                form: form(*kind),
            })
            .collect(),
        across: spec.across,
        scrolls: d.grid_scrolls(widget),
        picker: d.panel.widgets.iter().any(|w| {
            w.picks_chord()
                .is_some_and(|(slot, _)| Some(slot) == widget.data_slot())
        }),
    }
}

/// The pattern a step grid on slot `index` of `node` shows: `newest`, a
/// press's pattern that the engine does not have yet, if there is one, or
/// the slot's own. `None` at the slot's default.
fn shown_pattern(node: &Node, index: usize, newest: Option<&Arc<Pattern>>) -> Option<Arc<Pattern>> {
    match (newest, node.data(index)) {
        (Some(newest), _) => Some(newest.clone()),
        (None, Some(SlotData::Pattern(pattern))) => Some(pattern.clone()),
        _ => None,
    }
}

/// The newest pattern of one slot, while the engine does not have it: the
/// module, the slot, and the pattern.
pub(crate) type Newest<'a> = Option<(loom_core::ModuleId, usize, &'a Arc<Pattern>)>;

/// The newest pattern for slot `index` of module `module`, if `newest` is
/// of that slot.
fn newest_of<'a>(newest: Newest<'a>, module: u32, index: usize) -> Option<&'a Arc<Pattern>> {
    newest
        .filter(|&(id, slot, _)| id.0 == module && slot == index)
        .map(|(_, _, pattern)| pattern)
}

/// The pattern a step grid shows, its slot's lane kinds and steps, and
/// each lane's drawn length: what its cells and its chord words come from.
struct Shown {
    pattern: Arc<Pattern>,
    kinds: &'static [LaneKind],
    steps: usize,
    lengths: Vec<usize>,
}

impl Shown {
    /// What the step grid `widget`, `spec`, of `node` shows now. A lane
    /// with a length parameter is as long as the parameter's base value,
    /// from 1 to the steps its slot holds; a modulated length moves no
    /// cells. `newest` is a press's pattern that the engine does not have
    /// yet, which the grid shows at once. `None` for a grid on no pattern.
    fn of(node: &Node, widget: &Widget, spec: &GridSpec, newest: Option<&Arc<Pattern>>) -> Option<Self> {
        let d = node.descriptor;
        let index = widget.data_slot().and_then(|name| d.data_index(name))?;
        let DataKind::Pattern(slot) = d.data[index].kind else {
            return None;
        };
        // A slot at its default holds nothing, and plays its default: the
        // grid shows what plays.
        let pattern =
            shown_pattern(node, index, newest).unwrap_or_else(|| match SlotData::played_default(&d.data[index]) {
                SlotData::Pattern(pattern) => pattern,
                _ => Arc::new(Pattern::empty()),
            });
        let lengths = spec
            .lanes
            .iter()
            .map(|shown| {
                shown
                    .length
                    .and_then(|name| d.param_index(name))
                    .and_then(|p| node.params.get(p))
                    .map_or(slot.steps, |&value| (value.round().max(1.0) as usize).min(slot.steps))
            })
            .collect();
        Some(Self {
            pattern,
            kinds: slot.lanes,
            steps: slot.steps,
            lengths,
        })
    }

    /// Each chord lane's cells as they draw, one for each drawn step: a
    /// chord with its symbol, a Rest, a tie where an empty cell goes on with
    /// a chord, or an empty cell that plays nothing, over the lane's drawn
    /// length; empty for a lane of another kind.
    fn chord_marks(&self) -> Vec<Vec<loom_canvas::ChordMark>> {
        use loom_canvas::ChordMark;
        self.lengths
            .iter()
            .zip(self.kinds)
            .enumerate()
            .map(|(lane, (&length, kind))| match kind {
                LaneKind::Chords => (0..length)
                    .map(|step| match self.pattern.chord(lane, step) {
                        Some(loom_core::ChordEntry::Rest) => ChordMark::Rest,
                        Some(loom_core::ChordEntry::Chord(chord)) if !chord.is_unknown() => {
                            match crate::chord_words::cell_symbol(&chord) {
                                Some((symbol, root)) => ChordMark::Chord { symbol, root },
                                None => ChordMark::Empty,
                            }
                        }
                        // An empty cell, and a chord this build does not
                        // know, which plays as one, show what plays.
                        _ => match self.pattern.chord_entry_at(lane, step, length) {
                            Some(loom_core::ChordEntry::Chord(_)) => ChordMark::Tie,
                            _ => ChordMark::Empty,
                        },
                    })
                    .collect(),
                _ => Vec::new(),
            })
            .collect()
    }

    /// Each chord lane's cells in words of `form`, one for each drawn step:
    /// its entry, or what an empty cell plays, worked out over the lane's
    /// drawn length, the base `steps` value ([`crate::chord_words::cell_words`]);
    /// empty for a lane of another kind.
    fn chords(&self, form: crate::chord_words::Form) -> Vec<Vec<Option<String>>> {
        self.lengths
            .iter()
            .zip(self.kinds)
            .enumerate()
            .map(|(lane, (&length, kind))| match kind {
                LaneKind::Chords => (0..length)
                    .map(|step| Some(crate::chord_words::cell_words(&self.pattern, lane, step, length, form)))
                    .collect(),
                _ => Vec::new(),
            })
            .collect()
    }
}

/// What the step grid `widget`, `spec`, of `node` shows now: each lane's
/// cells up to its drawn length ([`Shown::of`]), and its chords in words
/// for the hover text. `newest` is a press's pattern that the engine does
/// not have yet, which the grid shows at once.
pub(crate) fn grid_data(node: &Node, widget: &Widget, spec: &GridSpec, newest: Option<&Arc<Pattern>>) -> GridData {
    let Some(shown) = Shown::of(node, widget, spec, newest) else {
        return GridData::default();
    };
    let pattern = &shown.pattern;
    let lanes = shown
        .lengths
        .iter()
        .zip(shown.kinds)
        .enumerate()
        .map(|(lane, (&length, kind))| {
            (0..length)
                .map(|step| match kind {
                    // A Rest is not filled, so it never reads as a chord
                    // (panel-widgets.md, Step grid, Chord lanes).
                    LaneKind::Chords => GridCell::new(
                        matches!(pattern.chord(lane, step), Some(loom_core::ChordEntry::Chord(_))),
                        0.0,
                    ),
                    _ => {
                        let step = pattern.step(lane, step);
                        GridCell {
                            on: step.on,
                            value: step.value,
                            chance: step.chance,
                            repeat: step.repeat,
                            accent: step.accent,
                        }
                    }
                })
                .collect()
        })
        .collect();
    GridData {
        steps: vec![shown.steps; shown.lengths.len().min(shown.kinds.len())],
        lanes,
        chords: shown.chords(crate::chord_words::Form::Written),
        chord_marks: shown.chord_marks(),
        // The Value view: `DataWidgets::refresh` gives the grid's own.
        shows: loom_canvas::GridAttribute::Value,
    }
}

/// The chords of the step grid `widget`, `spec`, of `node` as a screen
/// reader says them ("B flat major"), laid out as [`GridData::chords`].
fn spoken_chords(
    node: &Node,
    widget: &Widget,
    spec: &GridSpec,
    newest: Option<&Arc<Pattern>>,
) -> Vec<Vec<Option<String>>> {
    Shown::of(node, widget, spec, newest).map_or_else(Vec::new, |shown| shown.chords(crate::chord_words::Form::Spoken))
}

/// Writes the words of every step grid lane's length mark into `values`,
/// under the tile that draws the grid, and clears a lane's that has no
/// mark: the length the grid draws, the value playing while a modulation
/// moves it, the most the slot holds, and the knob that sets it
/// (panel-widgets.md, Step grid, Length mark). They are a live value, so a
/// modulated length rebuilds no grid; the hover text reads them.
pub(crate) fn fill_marks(values: &mut loom_canvas::PanelValues, controller: &Controller, hierarchy: &Hierarchy) {
    for (id, node) in controller.graph().nodes() {
        let d = node.descriptor;
        for (index, widget) in d.panel.widgets.iter().enumerate() {
            let loom_core::WidgetKind::Grid { spec } = widget.kind else {
                continue;
            };
            let Some(DataKind::Pattern(slot)) = widget
                .data_slot()
                .and_then(|name| d.data_index(name))
                .map(|i| d.data[i].kind)
            else {
                continue;
            };
            let tile = crate::surface::drawn_tile(hierarchy, id.0);
            for (lane, shown) in spec.lanes.iter().enumerate() {
                let mark = shown.length.and_then(|name| {
                    let p = d.param_index(name)?;
                    let steps = |value: f32| (value.round().max(1.0) as usize).min(slot.steps);
                    let length = steps(*node.params.get(p)?);
                    // A lane that draws every step has no mark. On a grid that
                    // scrolls, the canvas draws it while its gap is in view.
                    if length >= slot.steps {
                        return None;
                    }
                    // The live value is a position on the parameter's range.
                    let now = controller
                        .modulated(id, p)
                        .and_then(|position| Some(steps(node.control_spec(p)?.denormalize(position))));
                    let knob = d
                        .panel
                        .widgets
                        .iter()
                        .any(|w| w.kind.has_range() && w.binds(name))
                        .then_some(d.params[p].label);
                    Some(loom_canvas::LengthMark {
                        length,
                        now,
                        most: slot.steps,
                        knob,
                    })
                });
                values.set_grid_mark(tile, index, lane, mark);
            }
        }
    }
}

/// What a step grid's cells are worked out from: the module, its slot's
/// pattern, held so that it is never freed while kept, or none at the
/// slot's default, and each lane's length parameter's base value. A grid
/// is kept by the tile that draws it, and a slot's tile keeps its ID when
/// the slot takes another part, so the source names the module: two parts
/// at their defaults would otherwise compare equal.
#[derive(Debug, Clone)]
struct GridSource {
    module: u32,
    pattern: Option<Arc<Pattern>>,
    lengths: Vec<Option<u32>>,
    /// What the grid shows, so a pick works its cells out again.
    shows: loom_canvas::GridAttribute,
}

impl PartialEq for GridSource {
    fn eq(&self, other: &Self) -> bool {
        let same_pattern = match (&self.pattern, &other.pattern) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        self.module == other.module && same_pattern && self.lengths == other.lengths && self.shows == other.shows
    }
}

impl GridSource {
    /// What the step grid `widget`, `spec`, of `node`, module `module`,
    /// comes from now, showing `shows`. `newest` is as for [`grid_data`].
    fn of(
        module: u32,
        node: &Node,
        (widget, spec): (&Widget, &GridSpec),
        newest: Newest<'_>,
        shows: loom_canvas::GridAttribute,
    ) -> Self {
        let d = node.descriptor;
        let pattern = widget
            .data_slot()
            .and_then(|name| d.data_index(name))
            .and_then(|i| shown_pattern(node, i, newest_of(newest, module, i)));
        let lengths = spec
            .lanes
            .iter()
            .map(|lane| {
                let p = lane.length.and_then(|name| d.param_index(name))?;
                node.params.get(p).map(|value| value.to_bits())
            })
            .collect();
        Self {
            module,
            pattern,
            lengths,
            shows,
        }
    }
}

/// The cells of every step grid, for the canvas, and what each grid's cells
/// were worked out from.
#[derive(Debug, Default)]
pub(crate) struct DataWidgets {
    views: DataViews,
    /// Each grid's chords as a screen reader says them, laid out as its
    /// view's chords.
    spoken: HashMap<(u32, usize), Vec<Vec<Option<String>>>>,
    sources: HashMap<(u32, usize), GridSource>,
    /// What each curve's data was worked out from.
    curve_sources: HashMap<(u32, usize), curves::CurveSource>,
    /// The last step each grid's first column can show: its longest drawn
    /// lane less the steps it draws across, or 0 for a grid that does not
    /// scroll (panel-widgets.md, Step grid, Scrolling).
    last_firsts: HashMap<(u32, usize), usize>,
    /// What each step grid shows, as its attribute picker chose, where
    /// that is not Value (panel-widgets.md, Step grid, Step attributes).
    shows: HashMap<(u32, usize), loom_canvas::GridAttribute>,
    /// How many times a grid's cells were worked out, for tests.
    builds: u64,
}

impl DataWidgets {
    /// The data widgets of the graph `controller` holds, laid out in
    /// `hierarchy`.
    pub(crate) fn new(controller: &Controller, hierarchy: &Hierarchy) -> Self {
        let mut widgets = Self::default();
        widgets.refresh(controller, hierarchy, None);
        widgets
    }

    /// The cells of every step grid, for the canvas.
    pub(crate) fn views(&self) -> &DataViews {
        &self.views
    }

    /// The chords of the grid `widget` on `tile` as a screen reader says
    /// them, laid out as its view's chords: empty for a grid with no chord
    /// lane.
    pub(crate) fn spoken(&self, tile: u32, widget: usize) -> &[Vec<Option<String>>] {
        self.spoken.get(&(tile, widget)).map_or(&[], Vec::as_slice)
    }

    /// Scrolls the grid `widget` on `tile` to show step `first` first, no
    /// farther than its last step allows. True when it moved. The scroll is
    /// view state: it is not undone, and New and Open start at step 1.
    pub(crate) fn scroll(&mut self, tile: u32, widget: usize, first: usize) -> bool {
        let most = self.last_firsts.get(&(tile, widget)).copied().unwrap_or(0);
        self.views.set_first(tile, widget, first.min(most))
    }

    /// How many times a grid's cells were worked out.
    #[cfg(test)]
    pub(crate) fn builds(&self) -> u64 {
        self.builds
    }

    /// Gives the views the cells of every step grid in the graph whose
    /// pattern or length moved, and forgets the grids that are gone. A grid
    /// whose cells came out the same moves no generation. Each grid is kept
    /// by the tile that draws it and its widget index: a slot's part is
    /// drawn on its slot's tile, under the slot's ID (sub-patches.md,
    /// Slots). `newest` is a press's pattern that the engine does not have
    /// yet, which its grid shows at once.
    pub(crate) fn refresh(&mut self, controller: &Controller, hierarchy: &Hierarchy, newest: Newest<'_>) {
        let mut seen = HashSet::new();
        for (id, node) in controller.graph().nodes() {
            for (index, widget) in node.descriptor.panel.widgets.iter().enumerate() {
                if let loom_core::WidgetKind::Curve { .. } = widget.kind {
                    let key = (crate::surface::drawn_tile(hierarchy, id.0), index);
                    seen.insert(key);
                    let source = curves::CurveSource::of(id.0, node, widget);
                    if self.curve_sources.get(&key) != Some(&source) {
                        self.builds += 1;
                        let data = source.curve().map(curves::curve_data).unwrap_or_default();
                        self.views.set_curve(key.0, key.1, data);
                        self.curve_sources.insert(key, source);
                    }
                    continue;
                }
                let loom_core::WidgetKind::Grid { spec } = widget.kind else {
                    continue;
                };
                let tile = crate::surface::drawn_tile(hierarchy, id.0);
                let key = (tile, index);
                seen.insert(key);
                let shows = self.shown(tile, index);
                let source = GridSource::of(id.0, node, (widget, spec), newest, shows);
                if self.sources.get(&key) == Some(&source) {
                    continue;
                }
                self.builds += 1;
                let slot = widget.data_slot().and_then(|name| node.descriptor.data_index(name));
                let newest = slot.and_then(|slot| newest_of(newest, id.0, slot));
                let data = GridData {
                    shows,
                    ..grid_data(node, widget, spec, newest)
                };
                // A shorter lane can leave the view past the last step:
                // it moves back to show the last steps there are.
                let most = if node.descriptor.grid_scrolls(widget) {
                    GridView::extent(&data).saturating_sub(usize::from(spec.across))
                } else {
                    0
                };
                self.views.set(tile, index, data);
                if self.views.first(tile, index) > most {
                    self.views.set_first(tile, index, most);
                }
                self.last_firsts.insert(key, most);
                self.spoken.insert(key, spoken_chords(node, widget, spec, newest));
                self.sources.insert(key, source);
            }
        }
        self.views.retain(|module, widget| seen.contains(&(module, widget)));
        self.spoken.retain(|key, _| seen.contains(key));
        self.sources.retain(|key, _| seen.contains(key));
        self.curve_sources.retain(|key, _| seen.contains(key));
        self.last_firsts.retain(|key, _| seen.contains(key));
        self.shows.retain(|key, _| seen.contains(key));
    }
}
