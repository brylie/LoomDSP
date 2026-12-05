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

#[cfg(test)]
mod tests;

// The canvas draws a step grid at the size the panel description gives it,
// so the two must agree on its units: the canvas takes plain data and does
// not depend on loom-core, so each has its own constants.
const _: () = assert!(
    loom_canvas::CELL_UNITS == loom_core::CELL_UNITS && loom_canvas::LABEL_UNITS == loom_core::LABEL_UNITS,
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

/// What the step grid `widget`, `spec`, of `node` shows now: each lane's
/// cells up to its drawn length. A lane with a length parameter is as long
/// as the parameter's base value, from 1 to the steps its slot holds; a
/// modulated length moves no cells. `newest` is a press's pattern that the
/// engine does not have yet, which the grid shows at once.
pub(crate) fn grid_data(node: &Node, widget: &Widget, spec: &GridSpec, newest: Option<&Arc<Pattern>>) -> GridData {
    let d = node.descriptor;
    let Some(index) = widget.data_slot().and_then(|name| d.data_index(name)) else {
        return GridData::default();
    };
    let DataKind::Pattern(slot) = d.data[index].kind else {
        return GridData::default();
    };
    // A slot at its default holds nothing, and plays its default: the grid
    // shows what plays.
    let default;
    let shown = shown_pattern(node, index, newest);
    let pattern = match &shown {
        Some(pattern) => &**pattern,
        None => {
            default = match SlotData::played_default(&d.data[index]) {
                SlotData::Pattern(pattern) => pattern,
                _ => std::sync::Arc::new(Pattern::empty()),
            };
            &*default
        }
    };
    let length = |shown: &loom_core::GridLane| {
        shown
            .length
            .and_then(|name| d.param_index(name))
            .and_then(|p| node.params.get(p))
            .map_or(slot.steps, |&value| (value.round().max(1.0) as usize).min(slot.steps))
    };
    // A chord lane's entries in words, for the hover text.
    let chords = spec
        .lanes
        .iter()
        .zip(slot.lanes)
        .enumerate()
        .map(|(lane, (shown, kind))| match kind {
            LaneKind::Chords => (0..length(shown))
                .map(|step| {
                    pattern
                        .chord(lane, step)
                        .map(|entry| crate::chord_words::entry_words(&entry))
                })
                .collect(),
            _ => Vec::new(),
        })
        .collect();
    let lanes = spec
        .lanes
        .iter()
        .zip(slot.lanes)
        .enumerate()
        .map(|(lane, (shown, kind))| {
            let length = length(shown);
            (0..length)
                .map(|step| match kind {
                    LaneKind::Chords => GridCell {
                        on: pattern.chord(lane, step).is_some(),
                        value: 0.0,
                    },
                    _ => {
                        let step = pattern.step(lane, step);
                        GridCell {
                            on: step.on,
                            value: step.value,
                        }
                    }
                })
                .collect()
        })
        .collect();
    GridData {
        steps: vec![slot.steps; spec.lanes.len().min(slot.lanes.len())],
        lanes,
        chords,
    }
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
                    if length >= slot.steps || length >= usize::from(spec.across) {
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
}

impl PartialEq for GridSource {
    fn eq(&self, other: &Self) -> bool {
        let same_pattern = match (&self.pattern, &other.pattern) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        self.module == other.module && same_pattern && self.lengths == other.lengths
    }
}

impl GridSource {
    /// What the step grid `widget`, `spec`, of `node`, module `module`,
    /// comes from now. `newest` is as for [`grid_data`].
    fn of(module: u32, node: &Node, widget: &Widget, spec: &GridSpec, newest: Newest<'_>) -> Self {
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
        }
    }
}

/// The cells of every step grid, for the canvas, and what each grid's cells
/// were worked out from.
#[derive(Debug, Default)]
pub(crate) struct DataWidgets {
    views: DataViews,
    sources: HashMap<(u32, usize), GridSource>,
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
                let loom_core::WidgetKind::Grid { spec } = widget.kind else {
                    continue;
                };
                let tile = crate::surface::drawn_tile(hierarchy, id.0);
                let key = (tile, index);
                seen.insert(key);
                let source = GridSource::of(id.0, node, widget, spec, newest);
                if self.sources.get(&key) == Some(&source) {
                    continue;
                }
                self.builds += 1;
                let slot = widget.data_slot().and_then(|name| node.descriptor.data_index(name));
                let newest = slot.and_then(|slot| newest_of(newest, id.0, slot));
                self.views.set(tile, index, grid_data(node, widget, spec, newest));
                self.sources.insert(key, source);
            }
        }
        self.views.retain(|module, widget| seen.contains(&(module, widget)));
        self.sources.retain(|key, _| seen.contains(key));
    }
}
