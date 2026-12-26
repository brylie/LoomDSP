//! Chord's chord lists (p2-modules.md, The chord picker): three app lists,
//! Root, Shape, and Inversion, that edit the chord in their step grid's
//! current cell. The app works out what each list offers from the cell, the
//! pattern, and the scale, publishes it to the canvas as an app list's
//! choices, and turns a pick into a pattern edit.
//!
//! The words come from one table, [`crate::chord_words`], so a list, a
//! cell's hover text, and a screen reader never name a chord two ways.

#![expect(
    clippy::disallowed_methods,
    reason = "edge: reads names from a descriptor's own panel, face, and data specs (ADR-0080)"
)]

use crate::App;
use crate::chord_words::{self, Form, ROOT_NAMES};
use crate::edits::{ArrowEvent, ArrowGroup, ClickEvent, ClickGroup, GridCell};
use crate::grid_edits::Unsent;
use kudelma_canvas::{AppList, WidgetValue};
use kudelma_core::{
    Chord, ChordEntry, ChordField, ChordRoot, ChordShape, Controller, DataKey, DataKind, ModuleId, Node, NoteName,
    ParamKey, Pattern, SlotData, data, display, param,
};
use kudelma_modules::{note, pitch};

/// The Chord module's Patch or Own scale setting.
const CHORD_SCALE: ParamKey = param!(note::CHORD_SEQUENCER, "scale");
/// The Chord module's own root note.
const CHORD_ROOT: ParamKey = param!(note::CHORD_SEQUENCER, "root");
/// The Chord module's own scale.
const CHORD_OWN_SCALE: DataKey = data!(note::CHORD_SEQUENCER, "scale");

/// The value of `key` on `node`, when `node` is of the key's module.
fn param_on(node: &Node, key: ParamKey) -> Option<f32> {
    key.is_of(node.descriptor)
        .then(|| node.params.get(key.index()).copied())
        .flatten()
}

/// The data in slot `key` of `node`, when `node` is of the key's module.
fn data_on(node: &Node, key: DataKey) -> Option<&SlotData> {
    key.is_of(node.descriptor).then(|| node.data(key.index())).flatten()
}
use std::collections::HashMap;
use std::sync::Arc;

mod add_step;
mod first_chord;
mod remove_step;
mod row_length;
pub(crate) use first_chord::first_chord;
#[cfg(test)]
mod picker_tests;
#[cfg(test)]
mod tests;

thread_local! {
    /// The pattern of a slot at its default, shared, so a sync of an empty
    /// lane builds nothing and its list keeps its state.
    static EMPTY: Arc<Pattern> = Arc::new(Pattern::empty());
}

/// What an inert Shape or Inversion list shows in its box. Why it is not
/// used is its hover text's value line and its screen reader description.
pub(crate) const NOT_USED: &str = "Not used";

/// Why Shape and Inversion are not used while the cell is empty and
/// continues an entry before it.
pub(crate) const WHY_CONTINUE: &str = "Continue uses the chord before it";

/// Why Shape and Inversion are not used while the cell is empty and no
/// entry comes before it, where Root says "No chord".
pub(crate) const WHY_NO_CHORD: &str = "Pick a root first";

/// Why Shape and Inversion are not used while the cell is a Rest.
pub(crate) const WHY_REST: &str = "A rest has no shape";

/// What the Root list shows for an empty cell with no chord before it,
/// where "Continue" would name a chord that is not there. Its current
/// choice is still Continue.
pub(crate) const NO_CHORD: &str = "No chord";

/// What a choice of a chord list writes into the current cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Write {
    /// Clears the cell, so it goes on with the entry before it.
    Continue,
    /// A Rest.
    Rest,
    /// This root. A cell with no chord takes the shape and the inversion of
    /// the chord before it.
    Root(ChordRoot),
    /// This shape, which lowers the inversion where the shape has fewer
    /// notes.
    Shape(ChordShape),
    /// This inversion, or the module's setting.
    Inversion(Option<u8>),
    /// Nothing: the choice that shows what the cell holds as written, a
    /// name this build does not know.
    Keep,
}

/// A chord list as the app gives it for one cell: its choices, what each
/// writes, the current one, what its box shows, and why it is inert.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ListState {
    /// The choices, as written, in sentence case.
    pub(crate) choices: Vec<String>,
    /// What each choice writes, one for each.
    pub(crate) writes: Vec<Write>,
    /// The choice the cell holds, which the open list highlights.
    pub(crate) current: usize,
    /// What the box shows: the current choice, a spelling as written ("A#",
    /// on the Bb choice), "No chord", or "Not used" on an inert list.
    pub(crate) text: String,
    /// Why the list has nothing to choose, which its hover text and a
    /// screen reader's description give. `None` for a list in use.
    pub(crate) inert: Option<&'static str>,
}

/// The canvas view of a chord list before the app works out its cell: an
/// app list of an empty cell's choices, which a double-click does not
/// change, since its reset would be an edit ([`App::fill_chord_lists`]
/// gives it its own).
pub(crate) fn list_view(field: ChordField) -> kudelma_canvas::WidgetViewKind {
    let state = list_state(field, &Pattern::empty(), 0, 0, 1, 12);
    kudelma_canvas::WidgetViewKind::Select {
        icons: Vec::new(),
        held: &[],
        name: kudelma_canvas::NameSide::Above,
        options: state.choices,
        app: Some(AppList {
            reset: None,
            generation: 0,
            inert: state.inert,
        }),
    }
}

/// A chord list's caption and hover text: what it edits in the grid's
/// selected step.
pub(crate) fn list_words(field: ChordField) -> (&'static str, kudelma_canvas::HoverText) {
    let how = match field {
        ChordField::Root => {
            "The root of the chord in the grid's selected step. Continue goes on with the chord before it, and Rest is silent."
        }
        ChordField::Shape => "The shape of the chord in the grid's selected step.",
        ChordField::Inversion => {
            "How many of the lowest notes of the chord in the grid's selected step move up an octave. Auto leaves it to the module: its Invert number, or with Voice leading on, the chord before."
        }
    };
    (field.label(), kudelma_canvas::HoverText::new(field.label(), how, ""))
}

/// A list's name for a screen reader: its field and the step it edits,
/// counted from 1, so a reader hears which cell it edits ("Root, step 4").
pub(crate) fn list_name(field: ChordField, step: usize) -> String {
    format!("{}, step {}", field.label(), step + 1)
}

/// The list `field` for step `step` of chord lane `lane` of `pattern`, in a
/// lane of `steps` steps, over a scale of `scale_notes` notes.
pub(crate) fn list_state(
    field: ChordField,
    pattern: &Pattern,
    lane: usize,
    step: usize,
    steps: usize,
    scale_notes: usize,
) -> ListState {
    let cell = pattern.chord(lane, step);
    // An empty cell with no entry before it: Continue would name a chord
    // that is not there.
    let no_chord = cell.is_none() && pattern.chord_entry_at(lane, step, steps).is_none();
    match field {
        ChordField::Root => {
            let mut list = root_list(pattern, cell, scale_notes);
            if no_chord {
                list.text = NO_CHORD.to_owned();
            }
            list
        }
        ChordField::Shape | ChordField::Inversion => {
            let inert = match cell {
                None if no_chord => Some(WHY_NO_CHORD),
                None => Some(WHY_CONTINUE),
                Some(ChordEntry::Rest) => Some(WHY_REST),
                Some(ChordEntry::Chord(_)) => None,
            };
            let chord = cell.and_then(ChordEntry::chord);
            let mut list = match field {
                ChordField::Shape => shape_list(pattern, chord),
                _ => inversion_list(chord),
            };
            if let Some(reason) = inert {
                list.text = NOT_USED.to_owned();
                list.inert = Some(reason);
            }
            list
        }
    }
}

/// A list of `choices` and their `writes` with `current` chosen, showing
/// that choice.
fn chosen(choices: Vec<String>, writes: Vec<Write>, current: usize) -> ListState {
    let text = choices.get(current).cloned().unwrap_or_default();
    ListState {
        choices,
        writes,
        current,
        text,
        inert: None,
    }
}

/// Adds the choice `text`, which writes `write`, at the end, and makes it
/// the current one: what a cell holds that the list does not offer.
fn with_own(mut list: ListState, text: String, write: Write) -> ListState {
    list.choices.push(text.clone());
    list.writes.push(write);
    list.current = list.choices.len() - 1;
    list.text = text;
    list
}

/// The Root list: Continue, Rest, the twelve names, and a scale step for
/// each of the scale's notes. A spelling the list does not offer shows as
/// written on its pitch's choice; a scale step past the count, and a name
/// this build does not know, get a choice of their own at the end.
fn root_list(pattern: &Pattern, cell: Option<ChordEntry>, scale_notes: usize) -> ListState {
    let choices = chord_words::root_choices(scale_notes);
    let degrees = choices.len() - 2 - ROOT_NAMES.len();
    let writes: Vec<Write> = [Write::Continue, Write::Rest]
        .into_iter()
        .chain(
            ROOT_NAMES
                .iter()
                .filter_map(|name| NoteName::parse(name))
                .map(|name| Write::Root(ChordRoot::Name(name))),
        )
        .chain((1..=degrees).map(|degree| Write::Root(ChordRoot::Degree(degree as u8))))
        .collect();
    let Some(ChordEntry::Chord(chord)) = cell else {
        let current = usize::from(cell.is_some());
        return chosen(choices, writes, current);
    };
    match chord.root {
        ChordRoot::Name(name) => {
            let mut list = chosen(choices, writes, 2 + usize::from(name.class()));
            list.text = name.to_string();
            list
        }
        ChordRoot::Degree(degree) if usize::from(degree) <= degrees => {
            chosen(choices, writes, 2 + ROOT_NAMES.len() + usize::from(degree) - 1)
        }
        ChordRoot::Degree(degree) => {
            let text = chord_words::capitalised(&chord_words::root_word(chord.root, Form::Written).unwrap_or_default());
            with_own(chosen(choices, writes, 0), text, Write::Root(ChordRoot::Degree(degree)))
        }
        ChordRoot::Unknown(number) => {
            with_own(chosen(choices, writes, 0), pattern.name(number).to_owned(), Write::Keep)
        }
    }
}

/// The Shape list: every shape this build knows. A shape it does not know
/// shows as written, as a choice of its own at the end.
fn shape_list(pattern: &Pattern, chord: Option<Chord>) -> ListState {
    let choices: Vec<String> = chord_words::shape_choices().collect();
    let writes = chord_words::SHAPES
        .iter()
        .map(|&(shape, _)| Write::Shape(shape))
        .collect();
    let shape = chord.map_or(ChordShape::Major, |chord| chord.shape);
    match chord_words::SHAPES.iter().position(|&(known, _)| known == shape) {
        Some(current) => chosen(choices, writes, current),
        None => {
            let text = match shape {
                ChordShape::Unknown(number) => pattern.name(number).to_owned(),
                _ => String::new(),
            };
            with_own(chosen(choices, writes, 0), text, Write::Keep)
        }
    }
}

/// The Inversion list: Auto, then each inversion the shape has.
/// One the shape does not reach, as a shape this build does not know may
/// hold, gets a choice of its own at the end.
fn inversion_list(chord: Option<Chord>) -> ListState {
    let shape = chord.map_or(ChordShape::Major, |chord| chord.shape);
    let choices = chord_words::inversion_choices(shape);
    let writes: Vec<Write> = std::iter::once(Write::Inversion(None))
        .chain((0..choices.len() - 1).map(|inversion| Write::Inversion(Some(inversion as u8))))
        .collect();
    let inversion = chord.and_then(|chord| chord.inversion);
    match writes.iter().position(|&write| write == Write::Inversion(inversion)) {
        Some(current) => chosen(choices, writes, current),
        None => {
            let text = chord_words::capitalised(&chord_words::inversion_word(inversion));
            with_own(chosen(choices, writes, 0), text, Write::Inversion(inversion))
        }
    }
}

/// What `write` makes of step `step` of chord lane `lane` of `pattern`, in a
/// lane of `steps` steps: the cell's new entry, or `None` when it changes
/// nothing. A root picked on a cell with no chord takes the shape and the
/// inversion of the chord before the cell, by the rule the module plays
/// ([`Pattern::chord_entry_at`]), never what the cell held before: so
/// stepping Continue, Rest, then a root keeps the chord the cell
/// continued. With no chord before it, the shape is major and the
/// inversion the module's setting.
pub(crate) fn picked(
    write: Write,
    pattern: &Pattern,
    lane: usize,
    step: usize,
    steps: usize,
) -> Option<Option<ChordEntry>> {
    let cell = pattern.chord(lane, step);
    let next = match write {
        Write::Keep => return None,
        Write::Continue => None,
        Write::Rest => Some(ChordEntry::Rest),
        Write::Root(root) => Some(ChordEntry::Chord(match cell {
            Some(ChordEntry::Chord(chord)) => Chord { root, ..chord },
            _ => {
                let steps = steps.clamp(1, Pattern::MAX_STEPS);
                let before = pattern.chord_entry_at(lane, (step % steps + steps - 1) % steps, steps);
                let (shape, inversion) = match before {
                    Some(ChordEntry::Chord(chord)) => (chord.shape, chord.inversion),
                    _ => (ChordShape::Major, None),
                };
                Chord {
                    root,
                    shape,
                    inversion,
                    octave_spread: None,
                }
            }
        })),
        Write::Shape(shape) => Some(ChordEntry::Chord(cell?.chord()?.with_shape(shape))),
        Write::Inversion(inversion) => Some(ChordEntry::Chord(Chord {
            inversion,
            ..cell?.chord()?
        })),
    };
    (next != cell).then_some(next)
}

/// How many notes the scale has that Chord module `chord` counts its scale
/// steps in, as the module counts them: its own scale while its `scale`
/// setting is Own, else the patch's active scale, each fitted to the
/// patch's tuning. The patch's tables are built here, on the control
/// thread, as the engine builds them; the active scale is the one
/// `active` names, a reading of the Scale and Tuning module's `active`
/// display ([`active_scale`]), and 0, the display before the engine has
/// run, reads as scale 1. The caller passes the reading rather than this
/// reading the display again, since the engine moves it at any time and
/// a kept count must match the reading it is kept beside. A patch with
/// no Scale and Tuning module plays 12 equal steps, all of them in.
pub(crate) fn scale_notes(controller: &Controller, chord: ModuleId, active: f32) -> usize {
    let graph = controller.graph();
    let tables = graph.scale_tables();
    let active = if graph.scale_module().is_some() { active } else { 0.0 };
    let count = tables.tuning.count();
    let Some(node) = graph.node(chord) else {
        return count;
    };
    let d = node.descriptor;
    let own = param_on(node, CHORD_SCALE).is_some_and(|value| value >= 0.5);
    let own_bits = (own && CHORD_OWN_SCALE.is_of(d)).then(|| match data_on(node, CHORD_OWN_SCALE) {
        Some(SlotData::Pattern(pattern)) => own_bits(pattern),
        // A slot at its default has every class in.
        _ => u64::MAX,
    });
    let scale = match own_bits {
        Some(bits) => kudelma_core::scale::Scale::new(
            param_on(node, CHORD_ROOT).unwrap_or(0.0).round().clamp(0.0, 63.0) as u8,
            bits,
        ),
        None => {
            // The display counts from 1; 0 before the engine runs.
            *tables.view((active.round().max(1.0) as usize) - 1).scale
        }
    };
    scale.fit(count).notes(count)
}

/// The Scale module `id`'s active scale, as its `active` display shows it,
/// counted from 1: 0 before the engine runs.
pub(crate) fn active_scale(controller: &Controller, id: ModuleId) -> f32 {
    let Some(node) = controller.graph().node(id) else {
        return 0.0;
    };
    let active = display!(pitch::SCALE, "active");
    (active.is_of(node.descriptor))
        .then(|| controller.display(id, active.index()))
        .flatten()
        .unwrap_or(0.0)
}

/// What a Chord module's scale count is worked out from ([`scale_notes`]):
/// the patch's Scale module with its parameters, data, and active scale,
/// and the Chord's `scale` and `root` settings and its own scale. Kept
/// with the count, so the count, which builds the scale's tables, is
/// worked out again only when one of them changes, never on a sync where
/// nothing did.
#[derive(Debug, Clone, PartialEq, Default)]
struct ScaleInputs {
    /// The patch's Scale module.
    patch: Option<PatchScale>,
    /// The Chord's `scale` and `root` settings.
    chord: [Option<f32>; 2],
    /// The Chord's own scale's data.
    own: Option<SlotData>,
}

/// The patch's Scale module as a [`ScaleInputs`] keeps it.
#[derive(Debug, Clone, PartialEq)]
struct PatchScale {
    /// Its module ID.
    id: ModuleId,
    /// Its parameters.
    params: Vec<f32>,
    /// Its data, slot by slot.
    data: Vec<Option<SlotData>>,
    /// Its active scale, as [`active_scale`] reads it.
    active: f32,
}

impl ScaleInputs {
    /// The inputs as they are now. Allocates: called only when
    /// [`Self::matches`] is false.
    fn read(controller: &Controller, chord: ModuleId) -> Self {
        let graph = controller.graph();
        let patch = graph.scale_module().and_then(|id| {
            let node = graph.node(id)?;
            let data = (0..node.descriptor.data.len())
                .map(|index| node.data(index).cloned())
                .collect();
            Some(PatchScale {
                id,
                params: node.params.clone(),
                data,
                active: active_scale(controller, id),
            })
        });
        let node = graph.node(chord);
        let param = |key: ParamKey| node.and_then(|node| param_on(node, key));
        let own = node.and_then(|node| data_on(node, CHORD_OWN_SCALE)).cloned();
        Self {
            patch,
            chord: [param(CHORD_SCALE), param(CHORD_ROOT)],
            own,
        }
    }

    /// True when the inputs are still these, checked without allocating.
    fn matches(&self, controller: &Controller, chord: ModuleId) -> bool {
        let graph = controller.graph();
        let patch_same = match (
            &self.patch,
            graph.scale_module().and_then(|id| Some((id, graph.node(id)?))),
        ) {
            (None, None) => true,
            (Some(kept), Some((now, node))) => {
                kept.id == now
                    && kept.params == node.params
                    && kept.data.len() == node.descriptor.data.len()
                    && (kept.data.iter().enumerate()).all(|(index, data)| data.as_ref() == node.data(index))
                    && kept.active.to_bits() == active_scale(controller, now).to_bits()
            }
            _ => false,
        };
        let node = graph.node(chord);
        let param = |key: ParamKey| node.and_then(|node| param_on(node, key));
        let own = node.and_then(|node| data_on(node, CHORD_OWN_SCALE));
        patch_same && self.chord == [param(CHORD_SCALE), param(CHORD_ROOT)] && self.own.as_ref() == own
    }
}

/// The patch's tuning and its active scale, as the Scale module's `active`
/// display shows it. A patch with no Scale module plays 12 equal steps, all
/// of them in. Builds the scale's tables.
pub(crate) fn patch_scale(controller: &Controller) -> (kudelma_core::scale::Tuning, kudelma_core::scale::Scale) {
    let graph = controller.graph();
    let tables = graph.scale_tables();
    let active = graph.scale_module().map_or(0.0, |id| active_scale(controller, id));
    // It counts from 1, and reads 0 before the engine runs.
    let index = (active.round() as usize).saturating_sub(1);
    (tables.tuning, *tables.view(index).scale)
}

/// The classes an own-scale pattern holds: a cell that is on puts its class
/// in, as the module reads it.
pub(crate) fn own_bits(pattern: &Pattern) -> u64 {
    (0..64).fold(0u64, |bits, class| {
        bits | (u64::from(pattern.step(0, class).on) << class)
    })
}

/// One chord list as the app last published it.
#[derive(Debug, Clone)]
struct Published {
    /// What it offers, and for which cell.
    state: ListState,
    /// The field it edits.
    field: ChordField,
    /// The cell it edits: its lane and step.
    cell: (usize, usize),
    /// Moves whenever its choices change ([`AppList::generation`]).
    generation: u64,
    /// The pattern and the step count the state was worked out from, kept
    /// so a sync where neither changed works nothing out again.
    pattern: Arc<Pattern>,
    /// The lane's drawn steps when the state was worked out.
    steps: usize,
    /// The scale count the state was worked out with.
    notes: usize,
}

impl Published {
    /// The list's state as the scene draws it. Its generation moves only
    /// in [`App::fill_chord_lists`], when its choices, its cell, or whether
    /// it is in use change, so a pick made before is dropped.
    fn app_list(&self) -> AppList {
        AppList {
            reset: None,
            generation: self.generation,
            inert: self.state.inert,
        }
    }

    /// The list's current choice and text, as the panel values hold them.
    fn widget_value(&self) -> WidgetValue {
        WidgetValue {
            position: self.state.current as f32,
            text: self.state.text.clone(),
            ..WidgetValue::default()
        }
    }
}

/// The open patch's chord lists, as the app last published them, by the
/// tile that draws them and their widget index. View state: not saved, not
/// undone, and gone after New and Open.
#[derive(Debug, Default)]
pub(crate) struct ChordLists {
    published: HashMap<(u32, usize), Published>,
    /// Each Chord module's scale count, with what it was worked out from.
    scales: HashMap<ModuleId, (ScaleInputs, usize)>,
    /// The last generation given to any list.
    generation: u64,
    /// The list and step the arrows last stepped, so arrows on another list
    /// or another cell start a step of their own.
    arrowed: Option<(u32, usize, usize)>,
    /// True from an arrow that joined a waiting edit until its pick: the
    /// pick says its choice, as every closed-list arrow does.
    arrow_joined: bool,
}

impl ChordLists {
    /// The screen reader's name of the chord list `widget` on `tile`:
    /// "Root, step 4". `None` for a widget that is not one.
    pub(crate) fn name(&self, tile: u32, widget: usize) -> Option<String> {
        self.published
            .get(&(tile, widget))
            .map(|list| list_name(list.field, list.cell.1))
    }
}

/// A chord list on a module's panel: its tile and widget, the module, its
/// field, its grid's widget, and its grid's slot.
struct Found {
    tile: u32,
    widget: usize,
    module: ModuleId,
    field: ChordField,
    grid: usize,
    slot: usize,
}

impl App {
    /// Every chord list of the patch.
    fn chord_lists_found(&self) -> Vec<Found> {
        let hierarchy = &self.session.hierarchy;
        let mut found = Vec::new();
        for (id, node) in self.session.controller.graph().nodes() {
            let d = node.descriptor;
            for (widget, w) in d.panel.widgets.iter().enumerate() {
                let Some((slot_name, field)) = w.picks_chord() else {
                    continue;
                };
                let grid = d.panel.widgets.iter().position(|w| w.data_slot() == Some(slot_name));
                let slot = d.data_index(slot_name);
                if let (Some(grid), Some(slot)) = (grid, slot) {
                    found.push(Found {
                        tile: crate::surface::drawn_tile(hierarchy, id.0),
                        widget,
                        module: id,
                        field,
                        grid,
                        slot,
                    });
                }
            }
        }
        found
    }

    /// The pattern a chord grid shows and the steps its lane `lane` draws:
    /// the newest pattern, or the slot's own, and the base value of that
    /// lane's length parameter.
    fn chord_grid(&self, module: ModuleId, grid: usize, slot: usize, lane: usize) -> Option<(Arc<Pattern>, usize)> {
        let node = self.session.controller.graph().node(module)?;
        let d = node.descriptor;
        let DataKind::Pattern(spec) = d.data[slot].kind else {
            return None;
        };
        let pattern = match (self.session.grid.newest(module, slot), node.data(slot)) {
            (Some(newest), _) => newest.clone(),
            (None, Some(SlotData::Pattern(pattern))) => pattern.clone(),
            _ => EMPTY.with(Arc::clone),
        };
        let length = match d.panel.widgets.get(grid)?.kind {
            kudelma_core::WidgetKind::Grid { spec: grid } => grid.lanes.get(lane).and_then(|lane| lane.length),
            _ => None,
        };
        let steps = length
            .and_then(|name| d.param_index(name))
            .and_then(|index| node.params.get(index))
            .map_or(spec.steps, |&value| (value.round().max(1.0) as usize).min(spec.steps));
        Some((pattern, steps))
    }

    /// The cell a chord grid's lists edit, before it meets its lane's
    /// length: the grid's current cell, or step 1 of lane 1 for a grid
    /// never entered.
    fn chord_cell(&self, tile: u32, grid: usize) -> (usize, usize) {
        self.session
            .grid_cells
            .get(tile, grid)
            .map_or((0, 0), |cell| (cell.lane, cell.step))
    }

    /// Works out every chord list from its grid's current cell, the
    /// pattern, and the scale, and publishes what changed: the choices and
    /// state to the scene, which draws them, and the current choice to the
    /// panel values. A list whose choices, cell, or use change gets a new
    /// generation, so a pick made in it before the change is dropped.
    pub(crate) fn fill_chord_lists(&mut self) {
        let mut seen = Vec::new();
        // Each module's scale count, worked out once a sync for its three
        // lists.
        let mut counts: Vec<(ModuleId, usize)> = Vec::new();
        for found in self.chord_lists_found() {
            let (lane, step) = self.chord_cell(found.tile, found.grid);
            let Some((pattern, steps)) = self.chord_grid(found.module, found.grid, found.slot, lane) else {
                continue;
            };
            // The last drawn step when the lane is now shorter than the cell.
            let cell = (lane, step.min(steps.saturating_sub(1)));
            let notes = match counts.iter().find(|(module, _)| *module == found.module) {
                Some(&(_, notes)) => notes,
                None => {
                    let notes = self.chord_scale_notes(found.module);
                    counts.push((found.module, notes));
                    notes
                }
            };
            let key = (found.tile, found.widget);
            seen.push(key);
            // Nothing the list is worked out from changed: its choices are
            // not built again, and it is put back on the scene and in the
            // values only where a new scene or a reset lost it. Each check
            // compares and allocates nothing.
            let kept = self.session.chord_lists.published.get(&key).filter(|before| {
                before.field == found.field
                    && before.cell == cell
                    && before.steps == steps
                    && before.notes == notes
                    && (Arc::ptr_eq(&before.pattern, &pattern) || before.pattern == pattern)
            });
            if let Some(kept) = kept {
                // Only the canvas draws a chord list: the Panel pane shows
                // exposed parameters, displays, and outputs, never a list.
                self.session
                    .scene
                    .set_app_list(found.tile, found.widget, &kept.state.choices, kept.app_list());
                let shown = self.session.values.get(found.tile, found.widget);
                if shown
                    .is_none_or(|value| value.position != kept.state.current as f32 || value.text != kept.state.text)
                {
                    let value = kept.widget_value();
                    self.session.values.set(found.tile, found.widget, value);
                }
                continue;
            }
            let state = list_state(found.field, &pattern, cell.0, cell.1, steps, notes);
            let lists = &mut self.session.chord_lists;
            let before = lists.published.get(&key);
            let generation = match before {
                // A list changes when what it offers, the cell it edits, or
                // whether it is in use changes (ruling 13).
                Some(before)
                    if before.state.choices == state.choices
                        && before.cell == cell
                        && before.state.inert == state.inert =>
                {
                    before.generation
                }
                _ => {
                    lists.generation += 1;
                    lists.generation
                }
            };
            let published = Published {
                state,
                field: found.field,
                cell,
                generation,
                pattern,
                steps,
                notes,
            };
            self.session
                .scene
                .set_app_list(found.tile, found.widget, &published.state.choices, published.app_list());
            self.session
                .values
                .set(found.tile, found.widget, published.widget_value());
            self.session.chord_lists.published.insert(key, published);
        }
        let lists = &mut self.session.chord_lists;
        lists.published.retain(|key, _| seen.contains(key));
        let graph = self.session.controller.graph();
        lists.scales.retain(|module, _| graph.node(*module).is_some());
    }

    /// The scale count Chord module `module` counts its scale steps in
    /// ([`scale_notes`]), worked out again only when what it is worked out
    /// from changed ([`ScaleInputs`]). The count is worked out from the
    /// inputs as they were read, the engine's `active` display included,
    /// so the count and its key always come from one reading, however
    /// the active scale moves.
    fn chord_scale_notes(&mut self, module: ModuleId) -> usize {
        let controller = &self.session.controller;
        if let Some((inputs, notes)) = self.session.chord_lists.scales.get(&module)
            && inputs.matches(controller, module)
        {
            return *notes;
        }
        let inputs = ScaleInputs::read(controller, module);
        let active = inputs.patch.as_ref().map_or(0.0, |patch| patch.active);
        let notes = scale_notes(controller, module, active);
        self.session.chord_lists.scales.insert(module, (inputs, notes));
        notes
    }

    /// Applies a pick of `choice` on the chord list `widget` on `tile`, from
    /// a pick in its list, an arrow on it closed, or a screen reader. A
    /// pick from a list that changed since `generation`, as an undo or a
    /// new scale can change it while it is open, is dropped. A pick that
    /// changes the cell is one undo step; arrows on one list and one cell
    /// join one step.
    pub(crate) fn pick_chord(&mut self, tile: u32, widget: usize, choice: usize, generation: u64) {
        let Some(list) = self.session.chord_lists.published.get(&(tile, widget)).cloned() else {
            return;
        };
        if list.generation != generation {
            return;
        }
        let Some(&write) = list.state.writes.get(choice) else {
            return;
        };
        // Arrows that move to another list or cell start a step of their
        // own (p2-modules.md, The chord picker, Keys).
        let arrowing = self.session.edits.arrow_group() != ArrowGroup::Closed;
        let joined = std::mem::take(&mut self.session.chord_lists.arrow_joined);
        let target = (tile, widget, list.cell.1);
        if arrowing {
            let now = self.clock.now();
            if self.session.chord_lists.arrowed.is_some_and(|last| last != target) {
                self.arrow_event(ArrowEvent::End);
                self.arrow_event(ArrowEvent::Step(now));
            }
            self.session.chord_lists.arrowed = Some(target);
        }
        let module = ModuleId(crate::surface::part_tile(&self.session.hierarchy, tile));
        let Some(found) = self
            .chord_lists_found()
            .into_iter()
            .find(|found| (found.tile, found.widget) == (tile, widget))
        else {
            return;
        };
        let (lane, step) = list.cell;
        let edit = |pattern: &Pattern, steps| picked(write, pattern, lane, step, steps);
        let Some((before, after)) = self.chord_edit(tile, found.grid, lane, step, edit) else {
            // A pick of what the cell holds changes nothing.
            return;
        };
        self.reveal_chord_cell(tile, found.grid, step);
        let said = match (
            write,
            before.and_then(ChordEntry::chord),
            after.and_then(ChordEntry::chord),
        ) {
            // A Continue pick clears the cell, and says so as Delete does.
            (Write::Continue, ..) => Some(format!(
                "Cleared, {}",
                self.chord_cell_words(module, found.grid, found.slot, lane, step)
            )),
            (Write::Shape(_), Some(before), Some(after)) => chord_words::lowered(&before, &after),
            _ => None,
        };
        let said = said.or_else(|| (arrowing || joined).then(|| spoken_choice(write)));
        if let Some(said) = said {
            self.alerts.announce(said);
        }
        self.fill_chord_lists();
    }

    /// Delete on a chord cell of a grid with chord lists: the cell clears,
    /// as Continue does, in one undo step, and says what it plays now:
    /// "Cleared, continues A minor".
    pub(crate) fn clear_chord_cell(&mut self, tile: u32, grid: usize, lane: usize, step: usize) {
        let module = ModuleId(crate::surface::part_tile(&self.session.hierarchy, tile));
        let Some(slot) = self.chord_grid_slot(module, grid) else {
            return;
        };
        // An empty cell has nothing to clear, and says nothing.
        let clear = |pattern: &Pattern, steps| picked(Write::Continue, pattern, lane, step, steps);
        if self.chord_edit(tile, grid, lane, step, clear).is_none() {
            return;
        }
        let words = self.chord_cell_words(module, grid, slot, lane, step);
        self.alerts.announce(format!("Cleared, {words}"));
        self.fill_chord_lists();
    }

    /// The slot of the chord grid `grid` of `module`, when chord lists
    /// edit it.
    pub(crate) fn chord_grid_slot(&self, module: ModuleId, grid: usize) -> Option<usize> {
        let d = self.session.controller.graph().node(module)?.descriptor;
        let name = d.panel.widgets.get(grid)?.data_slot()?;
        d.panel
            .widgets
            .iter()
            .any(|w| w.picks_chord().is_some_and(|(slot, _)| slot == name))
            .then(|| d.data_index(name))
            .flatten()
    }

    /// What step `step` of lane `lane` of a chord grid says now, spoken.
    fn chord_cell_words(&self, module: ModuleId, grid: usize, slot: usize, lane: usize, step: usize) -> String {
        self.chord_grid(module, grid, slot, lane)
            .map(|(pattern, steps)| chord_words::cell_words(&pattern, lane, step, steps, Form::Spoken))
            .unwrap_or_default()
    }

    /// Scrolls the chord grid `grid` on `tile` so step `step` shows, as a
    /// pick on a cell scrolled out of view does.
    fn reveal_chord_cell(&mut self, tile: u32, grid: usize, step: usize) {
        let module = ModuleId(crate::surface::part_tile(&self.session.hierarchy, tile));
        let across = self.session.controller.graph().node(module).and_then(|node| {
            match node.descriptor.panel.widgets.get(grid)?.kind {
                kudelma_core::WidgetKind::Grid { spec } => Some(usize::from(spec.across)),
                _ => None,
            }
        });
        let Some(across) = across else {
            return;
        };
        let first = self.session.data_widgets.views().first(tile, grid);
        if step < first {
            self.scroll_grid(tile, grid, step);
        } else if step >= first + across {
            self.scroll_grid(tile, grid, step + 1 - across);
        }
    }

    /// True while a pattern of data slot `slot` of `module` waits for room
    /// in the engine's queue, in a held step that an edit of the same slot
    /// joins (`chord_edit`).
    fn waits_in_held_step(&self, module: ModuleId, slot: usize) -> bool {
        matches!(self.session.edits.click_group(), ClickGroup::Held { .. })
            && self
                .session
                .grid
                .unsent
                .as_ref()
                .is_some_and(|unsent| (unsent.module, unsent.slot) == (module, slot) && unsent.refused.is_some())
    }

    /// True when an arrow on chord list `widget` on `tile` would join a
    /// waiting pattern of the grid it edits, and then noted for its pick.
    /// Such an arrow starts no step of the arrows: starting one would
    /// settle the grid first, and so give up the waiting edit, a Delete,
    /// that the pick then joins (undo.md, A busy engine).
    pub(crate) fn chord_arrow_joins_waiting(&mut self, tile: u32, widget: usize) -> bool {
        let module = ModuleId(crate::surface::part_tile(&self.session.hierarchy, tile));
        let Some(node) = self.session.controller.graph().node(module) else {
            return false;
        };
        let d = node.descriptor;
        let slot = (d.panel.widgets.get(widget))
            .and_then(|w| w.picks_chord())
            .and_then(|(name, _)| d.data_index(name));
        let joins = slot.is_some_and(|slot| self.waits_in_held_step(module, slot));
        self.session.chord_lists.arrow_joined = joins;
        joins
    }

    /// Sets step `step` of chord lane `lane` of the grid `grid` on `tile`
    /// to what `entry` works out from the lane, as one undo step: the pick
    /// of a chord list and Delete on a chord cell come here. `entry` takes
    /// the newest pattern and the drawn steps, and gives the cell's new
    /// entry, or `None` when nothing would change. In order (ruling 1): an
    /// edit that changes nothing stops here, with nothing settled; else it
    /// closes an open slider drag or authors edit, settles what a press left, works the entry out again from the
    /// newest pattern, which takes a waiting one before the slot's own,
    /// and sends it through the grid's own send. Gives the cell's entry
    /// before and after, or `None` when nothing changed.
    ///
    /// While the engine is busy and a pattern of this same slot waits in a
    /// held step, the edit builds on that pattern and joins its step, so
    /// nothing is lost: undo then takes both back (undo.md, A busy engine).
    /// An edit inside an open step, as the arrows' step, joins it.
    pub(crate) fn chord_edit(
        &mut self,
        tile: u32,
        grid: usize,
        lane: usize,
        step: usize,
        entry: impl Fn(&Pattern, usize) -> Option<Option<ChordEntry>>,
    ) -> Option<(Option<ChordEntry>, Option<ChordEntry>)> {
        let module = ModuleId(crate::surface::part_tile(&self.session.hierarchy, tile));
        let slot = self.chord_grid_slot(module, grid)?;
        // A pick of what the cell holds changes nothing, and settles
        // nothing, so a waiting edit keeps its step.
        let (pattern, steps) = self.chord_grid(module, grid, slot, lane)?;
        entry(&pattern, steps)?;
        // An inspector slider's drag or an authors edit still open is a
        // step of its own: it closes first, as it does before any other
        // edit (`view_event`). The arrows' step never holds one, since
        // opening it closes them.
        if self.session.edits.slider_gesture_open() {
            self.end_gesture();
        }
        self.close_part_authors_edit();
        let joins_waiting = self.waits_in_held_step(module, slot);
        // A step of its own, unless it joins the waiting pattern's step or
        // the open step of the arrows. A press's step that holds another
        // slot's pattern, or a double-click window, is settled first.
        let press = !joins_waiting
            && (!self.session.edits.gesture_open() || self.session.edits.click_group() != ClickGroup::Closed);
        if press {
            let cell = GridCell {
                tile,
                widget: grid,
                lane,
                step,
            };
            self.click_event(ClickEvent::Press { cell, again: false });
        }
        // The entry is worked out after the settle, from the pattern the
        // edit builds on.
        let mut changed = None;
        if let Some((pattern, steps)) = self.chord_grid(module, grid, slot, lane)
            && let Some(after) = entry(&pattern, steps)
            && let Some(next) = pattern.with_chord(lane, step, after)
        {
            changed = Some((pattern.chord(lane, step), after));
            let refused = self
                .session
                .grid
                .unsent
                .as_ref()
                .filter(|unsent| (unsent.module, unsent.slot) == (module, slot))
                .and_then(|unsent| unsent.refused);
            self.set_unsent(Some(Unsent {
                refused,
                ..Unsent::edit(module, slot, Arc::new(next))
            }));
            self.send_grid();
        }
        if press {
            let waiting = self.session.grid.waiting();
            self.click_event(ClickEvent::Release { hold: None, waiting });
        }
        self.refresh_engine_busy();
        changed
    }
}

/// What an arrow on a closed chord list says of the choice it moved to, in
/// spoken words: "A", "B flat", "suspended 4", "first inversion", "rest".
fn spoken_choice(write: Write) -> String {
    match write {
        Write::Continue => "continue".to_owned(),
        Write::Rest => chord_words::REST.spoken.to_owned(),
        Write::Root(root) => chord_words::root_word(root, Form::Spoken).unwrap_or_default(),
        Write::Shape(shape) => chord_words::shape_word(shape, Form::Spoken)
            .unwrap_or(chord_words::UNKNOWN)
            .to_owned(),
        Write::Inversion(inversion) => chord_words::inversion_word(inversion).into_owned(),
        Write::Keep => String::new(),
    }
}
