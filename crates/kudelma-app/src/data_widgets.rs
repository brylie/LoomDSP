//! What each data widget on a module's panel shows (panel-widgets.md, Step
//! grid): a step grid's lanes from the descriptor, and its cells from the
//! node's pattern, for the canvas's [`DataViews`].
//!
//! A refresh runs on every meter and light tick and every knob turn, so the
//! app works a grid's cells out again only when what they come from moved:
//! its slot's pattern or a length parameter's base value. The canvas then
//! keeps each grid's picture until those cells change.

#![expect(
    clippy::disallowed_methods,
    reason = "edge: reads names from a descriptor's own panel, face, and data specs (ADR-0080)"
)]

use kudelma_canvas::{DataViews, GridCell, GridData, GridLaneView, GridView, LaneForm};
use kudelma_core::{Controller, DataKind, GridSpec, LaneKind, ModuleDescriptor, Node, Pattern, SlotData, Widget};
use kudelma_patch::Hierarchy;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

mod bars;
mod curves;
mod pickers;
mod playing;
pub(crate) use curves::{curve_view, point_kind, point_words, snap_steps};
pub(crate) use pickers::{picker_view, picker_words};
pub(crate) use playing::{fill_playing, fill_positions};

#[cfg(test)]
mod tests;

// The canvas draws a step grid at the size the panel description gives it,
// so the two must agree on its units: the canvas takes plain data and does
// not depend on kudelma-core, so each has its own constants.
const _: () = assert!(
    kudelma_canvas::CELL_UNITS == kudelma_core::CELL_UNITS && kudelma_canvas::BAR_UNITS == kudelma_core::BAR_UNITS,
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

/// How many steps the pattern slot of the step grid `widget` of `d` holds.
fn slot_steps(d: &ModuleDescriptor, widget: &Widget) -> u8 {
    let slot = widget.data_slot().and_then(|name| d.data_index(name));
    match slot.map(|index| d.data[index].kind) {
        Some(DataKind::Pattern(pattern)) => u8::try_from(pattern.steps).unwrap_or(u8::MAX),
        _ => 0,
    }
}

/// What a step grid draws: how many cells it shows across at once, and how
/// many each lane has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Cells {
    across: u8,
    steps: u8,
    /// The first lane of the slot it draws: the one lane a grid that shows
    /// one at a time draws now, and 0 on any other.
    lane: usize,
    /// How many of the slot's lanes are in use on such a grid, and 0 on any
    /// other.
    in_use: usize,
}

impl Cells {
    /// What the step grid `widget`, `spec`, of `d` draws on a tile, in a
    /// patch whose tuning has `tuning_steps` steps. A keys grid has a cell for
    /// each of those, not for each its slot holds (panel-widgets.md, Step
    /// grid, Layouts, Keys).
    fn of(d: &ModuleDescriptor, widget: &Widget, spec: &GridSpec, tuning_steps: usize) -> Self {
        let held = slot_steps(d, widget);
        if spec.layout != kudelma_core::GridLayout::Keys {
            return Self {
                across: spec.across,
                steps: held,
                lane: 0,
                in_use: 0,
            };
        }
        let steps = u8::try_from(tuning_steps).unwrap_or(u8::MAX).min(held);
        let across = if steps == spec.across {
            steps
        } else {
            steps.min(kudelma_canvas::NOTES_ACROSS)
        };
        Self {
            across,
            steps,
            lane: 0,
            in_use: 0,
        }
    }

    /// The same cells of the slot's lane `lane`, of `in_use`, held to the
    /// last lane in use.
    fn showing(self, lane: usize, in_use: usize) -> Self {
        Self {
            lane: lane.min(in_use.saturating_sub(1)),
            in_use,
            ..self
        }
    }

    /// The lanes of `spec` these cells draw.
    fn lanes<'a>(&self, spec: &'a GridSpec) -> &'a [kudelma_core::GridLane] {
        if spec.one_of.is_some() {
            spec.lanes.get(self.lane..=self.lane).unwrap_or_default()
        } else {
            spec.lanes
        }
    }

    /// The name of the one lane these cells draw of several in use, "Scale
    /// 2", or nothing where the lane's own label says it.
    fn name(&self, spec: &GridSpec) -> String {
        match self.lanes(spec) {
            [lane] if self.in_use > 1 => format!("{} {}", lane.label, self.lane + 1),
            _ => String::new(),
        }
    }

    /// The same cells as the larger view draws them: all at once.
    fn larger(self) -> Self {
        Self {
            across: self.steps,
            ..self
        }
    }
}

/// The canvas view of the step grid `widget`, `spec`, on `d`'s panel: each
/// lane's name and what it holds, the steps across, and whether it scrolls.
/// `tuning_steps` is how many steps the patch's tuning has, which lays out a
/// keys grid, and `values` are the module's parameters, which can say what a
/// lane is for.
pub(crate) fn grid_view(
    d: &ModuleDescriptor,
    widget: &Widget,
    spec: &GridSpec,
    tuning_steps: usize,
    values: &[f32],
) -> GridView {
    let kinds = lane_kinds(d, widget);
    let cells = Cells::of(d, widget, spec, tuning_steps);
    let notes = spec.layout == kudelma_core::GridLayout::Keys;
    GridView {
        lanes: cells
            .lanes(spec)
            .iter()
            .zip(kinds)
            .map(|(lane, holds)| {
                let kind = lane.kind.and_then(|param| d.choice_name(param, values));
                GridLaneView {
                    // "Row 2, Pitch": the hover text and a screen reader
                    // say what the lane is for as well.
                    label: kind.map_or_else(|| lane.label.to_string(), |kind| format!("{}, {kind}", lane.label)),
                    form: form(*holds),
                    kind: kind.map(str::to_string),
                }
            })
            .collect(),
        across: cells.across,
        steps: cells.steps,
        larger: false,
        names: kudelma_canvas::LABEL_UNITS,
        layout: match spec.layout {
            kudelma_core::GridLayout::Rows => kudelma_canvas::GridLayout::Rows,
            kudelma_core::GridLayout::Ring => kudelma_canvas::GridLayout::Ring,
            kudelma_core::GridLayout::Bars { width, height } => kudelma_canvas::GridLayout::Bars { width, height },
            kudelma_core::GridLayout::Keys if cells.steps == spec.across => kudelma_canvas::GridLayout::Keys,
            kudelma_core::GridLayout::Keys => kudelma_canvas::GridLayout::NoteRow,
        },
        notes: match spec.lanes {
            [lane, ..] if notes && lane.root.is_some() => kudelma_canvas::NoteSet::Rooted,
            _ if notes => kudelma_canvas::NoteSet::Plain,
            _ => kudelma_canvas::NoteSet::No,
        },
        scrolls: d.grid_scrolls(widget) || (notes && cells.across < cells.steps),
        picker: d.panel.widgets.iter().any(|w| {
            w.picks_chord()
                .is_some_and(|(slot, _)| Some(slot) == widget.data_slot())
        }),
        under_face: d
            .panel
            .widgets
            .iter()
            .any(|w| d.bars_below(w).is_some_and(|(bars, _)| bars == widget)),
        adds: spec.adds,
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

/// The newest pattern or curve of one slot, while the engine does not have
/// it: the module, the slot, and the data.
pub(crate) type Newest<'a> = Option<(kudelma_core::ModuleId, usize, &'a SlotData)>;

/// The newest pattern for slot `index` of module `module`, if `newest` is
/// a pattern of that slot.
fn newest_of<'a>(newest: Newest<'a>, module: u32, index: usize) -> Option<&'a Arc<Pattern>> {
    match newest.filter(|&(id, slot, _)| id.0 == module && slot == index)? {
        (_, _, SlotData::Pattern(pattern)) => Some(pattern),
        _ => None,
    }
}

/// The newest pattern of the slot that the wave `draw` of module `id` is
/// made from, if `newest` is a pattern of that slot.
pub(crate) fn drawn_of<'a>(
    newest: Newest<'a>,
    id: kudelma_core::ModuleId,
    draw: &kudelma_core::WaveformDraw,
    node: &Node,
) -> Option<&'a Arc<Pattern>> {
    let kudelma_core::WaveCycle::Drawn(drawn) = draw.wave else {
        return None;
    };
    newest_of(newest, id.0, node.descriptor.data_index(drawn.slot)?)
}

/// The newest curve for slot `index` of module `module`, if `newest` is a
/// curve of that slot.
fn newest_curve_of<'a>(newest: Newest<'a>, module: u32, index: usize) -> Option<&'a Arc<kudelma_core::Curve>> {
    match newest.filter(|&(id, slot, _)| id.0 == module && slot == index)? {
        (_, _, SlotData::Curve(curve)) => Some(curve),
        _ => None,
    }
}

/// The pattern a step grid shows, its slot's lane kinds, each
/// lane's played length, and how many cells every lane draws: what its
/// cells and its chord words come from.
struct Shown {
    pattern: Arc<Pattern>,
    kinds: &'static [LaneKind],
    lengths: Vec<usize>,
    drawn: usize,
    /// The slot's lane the first of these draws.
    lane: usize,
}

impl Shown {
    /// What the step grid `widget`, `spec`, of `node` shows now. A lane
    /// with a length parameter is as long as the parameter's base value,
    /// from 1 to the steps its slot holds; a modulated length moves no
    /// cells. `newest` is a press's pattern that the engine does not have
    /// yet, which the grid shows at once. `None` for a grid on no pattern.
    /// `cells` is what the grid draws, on its tile or in the larger view.
    fn of(node: &Node, widget: &Widget, spec: &GridSpec, cells: Cells, newest: Option<&Arc<Pattern>>) -> Option<Self> {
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
        let steps = usize::from(cells.steps);
        let lengths: Vec<usize> = cells
            .lanes(spec)
            .iter()
            .map(|shown| {
                shown
                    .length
                    .and_then(|name| d.param_index(name))
                    .and_then(|p| node.params.get(p))
                    .map_or(steps, |&value| (value.round().max(1.0) as usize).min(steps))
            })
            .collect();
        let drawn = drawn_steps(cells.across, &lengths, steps);
        Some(Self {
            pattern,
            kinds: slot.lanes,
            lengths,
            drawn,
            lane: cells.lane,
        })
    }

    /// Each chord lane's cells as they draw, one for each drawn step: a
    /// chord with its root and shape, a Rest, a tie where an empty cell goes on with
    /// a chord, or an empty cell that plays nothing, over the lane's drawn
    /// length; empty for a lane of another kind.
    fn chord_marks(&self) -> Vec<Vec<kudelma_canvas::ChordMark>> {
        use kudelma_canvas::ChordMark;
        self.lengths
            .iter()
            .zip(self.kinds)
            .enumerate()
            .map(|(lane, (&length, kind))| match kind {
                LaneKind::Chords => (0..length.min(self.drawn))
                    .map(|step| match self.pattern.chord(lane, step) {
                        Some(kudelma_core::ChordEntry::Rest) => ChordMark::Rest,
                        Some(kudelma_core::ChordEntry::Chord(chord)) if !chord.is_unknown() => {
                            match crate::chord_words::cell_lines(&chord) {
                                Some((root, shape)) => ChordMark::Chord { root, shape },
                                None => ChordMark::Empty,
                            }
                        }
                        // An empty cell, and a chord this build does not
                        // know, which plays as one, show what plays.
                        _ => match self.pattern.chord_entry_at(lane, step, length) {
                            Some(kudelma_core::ChordEntry::Chord(_)) => ChordMark::Tie,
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
                LaneKind::Chords => (0..length.min(self.drawn))
                    .map(|step| Some(crate::chord_words::cell_words(&self.pattern, lane, step, length, form)))
                    .collect(),
                _ => Vec::new(),
            })
            .collect()
    }
}

/// True while the length parameter of `spec`'s first lane is below its
/// highest value, so a "+" cell can add a step.
fn can_be_longer(node: &Node, spec: &GridSpec) -> bool {
    let length = spec.lanes.first().and_then(|lane| lane.length);
    length
        .and_then(|name| node.descriptor.param_index(name))
        .is_some_and(|index| node.params[index].round() < node.descriptor.params[index].max)
}

/// How many cells every lane of a grid draws: the larger of its steps
/// `across` and its longest lane's played length, and no more than its
/// slot holds, so lanes of 5 and 16 steps both draw 16 cells
/// (panel-widgets.md, Step grid, Cells).
fn drawn_steps(across: u8, lengths: &[usize], steps: usize) -> usize {
    lengths
        .iter()
        .copied()
        .chain([usize::from(across)])
        .max()
        .unwrap_or(0)
        .min(steps)
}

/// What the step grid `widget`, `spec`, of `node` shows now: each lane's
/// cells, as many as every lane draws, and its played length ([`Shown::of`]), and its chords in words
/// for the hover text. `newest` is a press's pattern that the engine does
/// not have yet, which the grid shows at once.
/// `cells` is as for [`Shown::of`].
pub(crate) fn grid_data(
    node: &Node,
    widget: &Widget,
    spec: &GridSpec,
    cells: Cells,
    newest: Option<&Arc<Pattern>>,
) -> GridData {
    let Some(shown) = Shown::of(node, widget, spec, cells, newest) else {
        return GridData::default();
    };
    let pattern = &shown.pattern;
    let lanes = shown
        .lengths
        .iter()
        .zip(shown.kinds)
        .enumerate()
        .map(|(lane, (&length, kind))| {
            (0..length.min(shown.drawn))
                .map(|step| match kind {
                    // A Rest is not filled, so it never reads as a chord
                    // (panel-widgets.md, Step grid, Chord lanes).
                    LaneKind::Chords => GridCell::new(
                        matches!(pattern.chord(lane, step), Some(kudelma_core::ChordEntry::Chord(_))),
                        0.0,
                    ),
                    _ => {
                        let step = pattern.step(shown.lane + lane, step);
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
    let mut lanes: Vec<Vec<GridCell>> = lanes;
    let gains = match spec.layout {
        kudelma_core::GridLayout::Bars { .. } => bars::to_heights(&mut lanes),
        _ => Vec::new(),
    };
    GridData {
        adds: spec.adds && can_be_longer(node, spec),
        lanes,
        gains,
        chords: shown.chords(crate::chord_words::Form::Written),
        chord_marks: shown.chord_marks(),
        // The Value view: `DataWidgets::refresh` gives the grid's own.
        shows: kudelma_canvas::GridAttribute::Value,
        notes: (spec.layout == kudelma_core::GridLayout::Keys).then(|| notes(node, spec, cells)),
        unit: match spec.unit {
            kudelma_core::GridUnit::Step => kudelma_canvas::GridUnit::Step,
            kudelma_core::GridUnit::Partial => kudelma_canvas::GridUnit::Partial,
        },
    }
}

/// The cell that is the root of a keys grid that draws `cells`, at the base
/// value of the parameter that says it, held to the last cell as the module
/// holds it (panel-widgets.md, Step grid, Layouts, Keys).
fn root(node: &Node, spec: &GridSpec, cells: Cells) -> Option<usize> {
    let name = cells.lanes(spec).first()?.root?;
    let value = node.params.get(node.descriptor.param_index(name)?)?;
    Some((value.round().max(0.0) as usize).min(usize::from(cells.steps).saturating_sub(1)))
}

/// What the larger view's list calls each of the first `in_use` sets that
/// the keys grid `widget` of `node` can show: the set and its root, "Scale
/// 3, root Eb", then the same for a screen reader, "Scale 3, root E flat".
/// In a tuning of other than 12 steps the root is its control's number.
pub(crate) fn set_choices(
    node: &Node,
    widget: usize,
    in_use: usize,
    tuning_steps: usize,
) -> (Vec<String>, Vec<String>) {
    let Some(kudelma_core::WidgetKind::Grid { spec }) = node.descriptor.panel.widgets.get(widget).map(|w| w.kind)
    else {
        return Default::default();
    };
    let twelve = tuning_steps == usize::from(spec.across);
    let cells = Cells::of(
        node.descriptor,
        &node.descriptor.panel.widgets[widget],
        spec,
        tuning_steps,
    );
    (0..in_use)
        .map(|lane| {
            let cells = cells.showing(lane, in_use);
            let name = cells.name(spec);
            let Some(root) = root(node, spec, cells) else {
                return (name.clone(), name);
            };
            match crate::chord_words::ROOT_NAMES.get(root).filter(|_| twelve) {
                Some(note) => (
                    format!("{name}, root {note}"),
                    format!("{name}, root {}", crate::chord_words::spoken_name(note)),
                ),
                None => (format!("{name}, root {root}"), format!("{name}, root {root}")),
            }
        })
        .unzip()
}

/// The names of the notes a keys grid draws, its [`root`], and which of
/// several sets it shows: note names for a tuning of 12, and each step's
/// number for any other.
fn notes(node: &Node, spec: &GridSpec, cells: Cells) -> kudelma_canvas::GridNotes {
    let steps = cells.steps;
    let numbered = steps != spec.across;
    let names = if numbered {
        (0..usize::from(steps))
            .map(|step| format!("Step {} of the tuning", kudelma_canvas::step_number(step, true)))
            .collect()
    } else {
        (crate::chord_words::ROOT_NAMES.into_iter())
            .map(crate::chord_words::spoken_name)
            .collect()
    };
    kudelma_canvas::GridNotes {
        names,
        numbered,
        root: root(node, spec, cells),
        name: cells.name(spec),
    }
}

/// The chords of the step grid `widget`, `spec`, of `node` as a screen
/// reader says them ("B flat major"), laid out as [`GridData::chords`].
fn spoken_chords(
    node: &Node,
    widget: &Widget,
    spec: &GridSpec,
    cells: Cells,
    newest: Option<&Arc<Pattern>>,
) -> Vec<Vec<Option<String>>> {
    Shown::of(node, widget, spec, cells, newest)
        .map_or_else(Vec::new, |shown| shown.chords(crate::chord_words::Form::Spoken))
}

/// What a step grid's cells are worked out from: the module, its slot's
/// pattern, held so that it is never freed while kept, or none at the
/// slot's default, each lane's length parameter's base value, and its root. A grid
/// is kept by the tile that draws it, and a slot's tile keeps its ID when
/// the slot takes another part, so the source names the module: two parts
/// at their defaults would otherwise compare equal.
#[derive(Debug, Clone)]
struct GridSource {
    module: u32,
    pattern: Option<Arc<Pattern>>,
    lengths: Vec<Option<u32>>,
    /// What the grid draws, which moves with the patch's tuning.
    cells: Cells,
    /// The root a keys grid marks, which moves with no edit of the pattern.
    root: Option<usize>,
    /// What the grid shows, so a pick works its cells out again.
    shows: kudelma_canvas::GridAttribute,
}

impl PartialEq for GridSource {
    fn eq(&self, other: &Self) -> bool {
        let same_pattern = match (&self.pattern, &other.pattern) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        self.module == other.module
            && same_pattern
            && self.lengths == other.lengths
            && self.cells == other.cells
            && self.root == other.root
            && self.shows == other.shows
    }
}

impl GridSource {
    /// What the step grid `widget`, `spec`, of `node`, module `module`,
    /// comes from now, showing `shows`. `newest` is as for [`grid_data`].
    fn of(
        module: u32,
        node: &Node,
        (widget, spec, cells): (&Widget, &GridSpec, Cells),
        newest: Newest<'_>,
        shows: kudelma_canvas::GridAttribute,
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
            cells,
            root: root(node, spec, cells),
            shows,
        }
    }
}

/// The lane of its slot a grid showed as a press on it began.
#[derive(Debug, Clone, Copy)]
struct HeldLane {
    /// The grid, by tile and widget.
    grid: (u32, usize),
    /// The lane.
    lane: usize,
    /// True until the press ends.
    down: bool,
}

/// Which lane of its slot is active on the step grid `spec`, widget `index`
/// of module `module`, and how many are in use, for a grid that draws one at
/// a time. The light thread's reading says it, which reduced motion slows as
/// it does a playing step, and the display itself before the first reading.
/// It counts from 1, and 0, before the engine has run, is the first lane.
fn lane_choice(
    controller: &Controller,
    (module, node): (kudelma_core::ModuleId, &Node),
    index: usize,
    spec: &GridSpec,
    lights: &BTreeMap<crate::lights::Light, f32>,
) -> Option<(usize, usize)> {
    let choice = spec.one_of?;
    let d = node.descriptor;
    let reading = lights.get(&(module.0, index, 0)).copied().or_else(|| {
        let display = d.display_index(choice.display)?;
        controller.display(module, display)
    });
    let count = d.param_index(choice.count).and_then(|p| node.params.get(p))?;
    let in_use = (count.round().max(1.0) as usize).min(spec.lanes.len());
    let active = reading.and_then(playing::step_of).unwrap_or(0).min(in_use - 1);
    Some((active, in_use))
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
    shows: HashMap<(u32, usize), kudelma_canvas::GridAttribute>,
    /// The grid its larger view shows, by tile and widget, while one is
    /// open.
    larger: Option<(u32, usize)>,
    /// That grid's cells with every step of its slot, which the tile may
    /// not draw, so the tile keeps its own cells and its own scroll.
    larger_views: DataViews,
    /// That grid's chords as a screen reader says them.
    larger_spoken: Vec<Vec<Option<String>>>,
    /// What that grid's cells were worked out from.
    larger_source: Option<GridSource>,
    /// The lane the larger view shows, of a grid that shows one of its
    /// slot's lanes at a time: the active one as it opened, then the one its
    /// list picked. `None` until the grid is first worked out there.
    larger_lane: Option<usize>,
    /// The lane the grid under a press showed as the press began, by tile
    /// and widget. The grid draws it, and the press edits it, until the
    /// release, whatever becomes active meanwhile.
    held: Option<HeldLane>,
    /// How many times a grid's cells were worked out, for tests.
    builds: u64,
}

impl DataWidgets {
    /// The data widgets of the graph `controller` holds, laid out in
    /// `hierarchy`.
    pub(crate) fn new(controller: &Controller, hierarchy: &Hierarchy) -> Self {
        let mut widgets = Self::default();
        widgets.refresh(controller, hierarchy, None, &BTreeMap::new());
        widgets
    }

    /// The cells of every step grid, for the canvas.
    pub(crate) fn views(&self) -> &DataViews {
        &self.views
    }

    /// The data of every step grid and curve as `view` draws it: in the
    /// larger view of a grid, that grid's whole slot.
    pub(crate) fn views_in(&self, view: crate::canvas::View) -> &DataViews {
        if view == crate::canvas::View::Larger && self.larger.is_some() {
            &self.larger_views
        } else {
            &self.views
        }
    }

    /// The step grid `widget` on `tile` as `view` draws it, for a screen
    /// reader: its cells, its spoken chords, and its first step in view.
    pub(crate) fn cells_in(&self, view: crate::canvas::View, tile: u32, widget: usize) -> crate::a11y::tree::GridCells {
        let views = self.views_in(view);
        let larger = view == crate::canvas::View::Larger && self.larger.is_some();
        let spoken = if larger {
            &self.larger_spoken
        } else {
            self.spoken(tile, widget)
        };
        crate::a11y::tree::GridCells {
            data: views.grid(tile, widget).cloned().unwrap_or_default(),
            spoken: spoken.to_vec(),
            first: views.first(tile, widget),
            sounding: None,
        }
    }

    /// Says which grid the larger view shows, or that none does. The next
    /// [`Self::refresh`] works its cells out. True when a grid new to it
    /// waits for that.
    pub(crate) fn set_larger(&mut self, grid: Option<(u32, usize)>) -> bool {
        if self.larger == grid {
            return false;
        }
        self.larger = grid;
        self.larger_source = None;
        self.larger_lane = None;
        grid.is_some()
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

    /// The steps the grid `widget` on `tile` shows now: from its first in view
    /// to as many as it draws across.
    pub(crate) fn in_view(&self, tile: u32, widget: usize) -> std::ops::Range<usize> {
        let first = self.views.first(tile, widget);
        let across = self
            .sources
            .get(&(tile, widget))
            .map_or(0, |source| source.cells.across);
        first..first + usize::from(across)
    }

    /// The lane of its slot that lane `lane` of the grid `widget` on `tile`
    /// is, as the view that has the input draws it: the larger view while it
    /// shows this grid, since it covers the tile. An edit goes to the lane
    /// its cells were drawn from, so the two never differ.
    pub(crate) fn slot_lane(&self, tile: u32, widget: usize, lane: usize) -> usize {
        let key = (tile, widget);
        let source = if self.larger == Some(key) {
            self.larger_source.as_ref()
        } else {
            self.sources.get(&key)
        };
        source.map_or(0, |source| source.cells.lane) + lane
    }

    /// Keeps the lane the grid `widget` on `tile` shows until
    /// [`Self::let_lane_go`], as a press on it begins. The second press of a
    /// double-click, `again`, keeps the lane the first one did, so the two
    /// never change two lanes. True when the grid must be drawn again.
    pub(crate) fn hold_lane(&mut self, tile: u32, widget: usize, again: bool) -> bool {
        let grid = (tile, widget);
        let shown = self.slot_lane(tile, widget, 0);
        let lane = (self.held.filter(|held| again && held.grid == grid)).map_or(shown, |held| held.lane);
        self.held = Some(HeldLane { grid, lane, down: true });
        lane != shown
    }

    /// Lets a lane a press kept go, as the press ends. True when the grid
    /// must be drawn again, since the active lane may be another one.
    pub(crate) fn let_lane_go(&mut self) -> bool {
        self.held
            .as_mut()
            .is_some_and(|held| std::mem::replace(&mut held.down, false))
    }

    /// True while the set of notes the grid `widget` on `tile` shows, in the
    /// view that has the input, holds none.
    pub(crate) fn no_notes(&self, tile: u32, widget: usize) -> bool {
        let views = if self.larger == Some((tile, widget)) {
            self.views_in(crate::canvas::View::Larger)
        } else {
            self.views()
        };
        views.grid(tile, widget).is_some_and(GridData::no_notes)
    }

    /// Which lane the larger view shows, from 0.
    pub(crate) fn larger_lane(&self) -> usize {
        self.larger_source.as_ref().map_or(0, |source| source.cells.lane)
    }

    /// The lane that is active on the grid `widget` on `tile`, as its tile
    /// shows it, and how many are in use, when it shows one of several.
    pub(crate) fn tile_lanes(&self, tile: u32, widget: usize) -> Option<(usize, usize)> {
        let cells = self.sources.get(&(tile, widget))?.cells;
        (cells.in_use > 1).then_some((cells.lane, cells.in_use))
    }

    /// Shows lane `lane` in the larger view, as its list picks. The next
    /// [`Self::refresh`] draws it.
    pub(crate) fn pick_lane(&mut self, lane: usize) {
        if self.larger.is_some() {
            self.larger_lane = Some(lane);
        }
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
    /// yet, which its grid shows at once. `lights` says which lane is active
    /// on a grid that shows one at a time.
    pub(crate) fn refresh(
        &mut self,
        controller: &Controller,
        hierarchy: &Hierarchy,
        newest: Newest<'_>,
        lights: &BTreeMap<crate::lights::Light, f32>,
    ) {
        let mut seen = HashSet::new();
        let tuning_steps = controller.graph().scale_tables().tuning.count();
        for (id, node) in controller.graph().nodes() {
            for (index, widget) in node.descriptor.panel.widgets.iter().enumerate() {
                if let kudelma_core::WidgetKind::Curve { .. } = widget.kind {
                    let key = (crate::surface::drawn_tile(hierarchy, id.0), index);
                    seen.insert(key);
                    let slot = widget.data_slot().and_then(|name| node.descriptor.data_index(name));
                    let newest = slot.and_then(|slot| newest_curve_of(newest, id.0, slot));
                    let source = curves::CurveSource::of(id.0, node, widget, newest);
                    if self.curve_sources.get(&key) != Some(&source) {
                        self.builds += 1;
                        let data = curves::shown(node, widget, &source);
                        self.views.set_curve(key.0, key.1, data);
                        self.curve_sources.insert(key, source);
                    }
                    continue;
                }
                let kudelma_core::WidgetKind::Grid { spec } = widget.kind else {
                    continue;
                };
                let tile = crate::surface::drawn_tile(hierarchy, id.0);
                let key = (tile, index);
                seen.insert(key);
                let shows = self.shown(tile, index);
                let cells = Cells::of(node.descriptor, widget, spec, tuning_steps);
                let choice = lane_choice(controller, (id, node), index, spec, lights);
                let (cells, in_larger) = match choice {
                    Some((active, in_use)) => {
                        let held = self
                            .held
                            .filter(|held| held.down && held.grid == key)
                            .map(|held| held.lane);
                        // The larger view opens on the active lane and stays
                        // on it. A lane that goes out of use gives way to the
                        // last in use, for good.
                        let picked = (self.larger == Some(key)).then(|| {
                            let lane = self.larger_lane.unwrap_or(active).min(in_use.saturating_sub(1));
                            *self.larger_lane.insert(lane)
                        });
                        let on_tile = held.filter(|_| picked.is_none()).unwrap_or(active);
                        (
                            cells.showing(on_tile, in_use),
                            cells.showing(picked.unwrap_or(active), in_use),
                        )
                    }
                    None => (cells, cells),
                };
                let source = GridSource::of(id.0, node, (widget, spec, cells), newest, shows);
                let larger = GridSource {
                    cells: in_larger,
                    root: root(node, spec, in_larger),
                    ..source.clone()
                };
                if self.larger == Some(key) && self.larger_source.as_ref() != Some(&larger) {
                    self.builds += 1;
                    let cells = in_larger.larger();
                    let slot = widget.data_slot().and_then(|name| node.descriptor.data_index(name));
                    let newest = slot.and_then(|slot| newest_of(newest, id.0, slot));
                    let data = GridData {
                        shows,
                        ..grid_data(node, widget, spec, cells, newest)
                    };
                    self.larger_views.set(tile, index, data);
                    self.larger_views.retain(|module, widget| (module, widget) == key);
                    self.larger_spoken = spoken_chords(node, widget, spec, cells, newest);
                    self.larger_source = Some(larger);
                }
                if self.sources.get(&key) == Some(&source) {
                    continue;
                }
                self.builds += 1;
                let slot = widget.data_slot().and_then(|name| node.descriptor.data_index(name));
                let newest = slot.and_then(|slot| newest_of(newest, id.0, slot));
                let data = GridData {
                    shows,
                    ..grid_data(node, widget, spec, cells, newest)
                };
                // A shorter lane can leave the view past the last step:
                // it moves back to show the last steps there are.
                let most = GridView::extent(&data).saturating_sub(usize::from(cells.across));
                self.views.set(tile, index, data);
                if self.views.first(tile, index) > most {
                    self.views.set_first(tile, index, most);
                }
                self.last_firsts.insert(key, most);
                self.spoken
                    .insert(key, spoken_chords(node, widget, spec, cells, newest));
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
