//! The modulation matrix as a panel of `kudelma-ui`'s Panels layer (plan 3.2,
//! row 4e, commit 3), in the right column's content slot (`chrome.rs`).
//!
//! By its keys it is a grid, the WAI-ARIA data grid pattern: the card list's
//! scroll container takes the grid keys first (ui-layer.md, section 6, rule
//! 6, step 2b) and hands them to the app, which moves the focus from cell
//! to cell (`matrix.rs`, `matrix_grid_key`). Tab meets the grid as one
//! stop, the chosen cell (`matrix_next_stop`). Every cell is focusable, as
//! the pattern's other cells have `tabindex="-1"`: a press or a screen
//! reader's Focus can reach any of them, and the focus that lands there
//! chooses that cell (`matrix_focus_moved`). Each cell is the widget it
//! edits: On a check box, Source, Target, and Polarity the runtime's
//! selects in a cell (`Select::in_cell`), which open on Enter and F2, and
//! Depth a value box, as the inspector card's, which a field takes the
//! place of, under the same UI ID, while it is typed in.
//!
//! To a screen reader it is a list (Brylie's decision of 2026-11-11, kept
//! on 2026-11-27): the card list is a List and each card a ListItem, since
//! AccessKit's macOS adapter reports no rows for a grid.
//!
//! Each part keeps the UI ID it had (`access.rs`): the scroll container is
//! keyed `assignment`, each card by its assignment, and each cell by its
//! column, so a cell is `matrix/assignment/<id>/<column>`.

use super::{Column, Event, GridKey, SortPick, SourcePick, TargetPick, access, row_sources, sources, targets};
use crate::modulation::{self, PolarityChoice};
use crate::style::SunkField;
use crate::style::{self, Role as ButtonRole};
use crate::{App, Message};
use kudelma_core::AssignmentId;
use kudelma_ui::access::{Access, Action, Role, Value};
use kudelma_ui::paint::Relief;
use kudelma_ui::{
    Align, Element, FieldEvent, Layer, Length, NumberBox, Padding, Select, SelectStyle, SlidePhase, View,
};
use kudelma_ui_core::{Color, IdKey, Key, KeyEvent, UiId};
use std::collections::BTreeMap;
use std::sync::Arc;

/// The keys the card list takes before the cell inside it: the grid's
/// moves, Enter and F2 to edit a cell, Space, which toggles On and does
/// nothing elsewhere, so it never pages the list, Delete to remove a row,
/// and Escape to let the grid go (the WAI-ARIA data grid pattern).
const GRID_KEYS: [Key; 13] = [
    Key::Up,
    Key::Down,
    Key::Left,
    Key::Right,
    Key::Home,
    Key::End,
    Key::PageUp,
    Key::PageDown,
    Key::Enter,
    Key::F2,
    Key::Space,
    Key::Delete,
    Key::Escape,
];

/// The key each of the matrix's other parts takes first: Escape closes the
/// Add form, or gives the keys back to the canvas.
const ESCAPE: [Key; 1] = [Key::Escape];

/// The UI ID of the matrix's panel.
pub(crate) fn matrix_id() -> UiId {
    access::panel()
}

/// The UI ID of the card list, the grid's scroll container.
pub(crate) fn list_id() -> UiId {
    access::part("assignment")
}

/// The UI ID of a row's Depth field: the Depth cell itself, since the
/// field takes the value box's place while it is typed in.
pub(crate) fn depth_field(id: AssignmentId) -> UiId {
    access::cell(id, Column::Depth)
}

/// What the panel is drawn from, so the runtime builds it again only when
/// this changes.
#[derive(Debug, Clone, PartialEq)]
struct Panel {
    /// The filter's text.
    filter: String,
    /// Whether Selected module only is on.
    selected_only: bool,
    /// The sort, and whether it is reversed.
    sort: Option<(Column, bool)>,
    /// The Add form, while it is open.
    add: Option<AddForm>,
    /// One card per row shown, in the order shown.
    cards: Vec<Card>,
    /// Every source's label Add offers: the Add form's Source select, and
    /// every card's, which differs from it only by the card's own source
    /// ([`OwnSource`]). One list, shared, so a model with hundreds of cards
    /// builds and compares it once.
    sources: Arc<[String]>,
    /// Every target's label, for the Target selects and the Add form,
    /// shared by every card in the same way.
    targets: Arc<[String]>,
    /// The chosen row.
    selected: Option<u32>,
    /// The Depth field's draft, while it is open: its row and its text.
    edit: Option<(u32, String)>,
    /// The colours and looks it is painted in.
    looks: Looks,
}

/// The Add form's two picks.
#[derive(Debug, Clone, PartialEq)]
struct AddForm {
    /// The source picked, if any.
    source: Option<usize>,
    /// The target picked, if any.
    target: Option<usize>,
}

/// One assignment's card.
#[derive(Debug, Clone, PartialEq)]
struct Card {
    /// The fields that determine the card's elements. Its range words
    /// change independently, under this assignment's key.
    id: u32,
    on: bool,
    name: String,
    target_detail: Option<String>,
    depth: f32,
    has_range: bool,
    /// How the Source select's options differ from the panel's sources,
    /// when they do ([`row_sources`]).
    own_source: Option<OwnSource>,
    /// The row's own source among the Source select's options.
    source: Option<usize>,
    /// The row's own target among the panel's targets.
    target: Option<usize>,
    /// The polarity the source supplies, which determines the select's options.
    source_polarity: kudelma_core::Polarity,
    /// The row's polarity among them.
    polarity: Option<usize>,
}

/// A card's own source where the panel's sources do not name it as the
/// card does: the label it shows there, or a source Add cannot offer,
/// put in its place ([`row_sources`]).
#[derive(Debug, Clone, PartialEq)]
struct OwnSource {
    /// Its place among the Source select's options.
    at: usize,
    /// The label the card shows for it.
    label: String,
    /// True when it is added at `at`, false when it renames the source
    /// there.
    inserted: bool,
}

impl Card {
    /// The Source select's options: the panel's sources, with the card's
    /// own source in its place. Shared with the panel when it changes
    /// nothing.
    fn sources(&self, shared: &Arc<[String]>) -> Arc<[String]> {
        let Some(own) = &self.own_source else {
            return shared.clone();
        };
        let mut options = shared.to_vec();
        if own.inserted {
            options.insert(own.at, own.label.clone());
        } else {
            own.label.clone_into(&mut options[own.at]);
        }
        options.into()
    }
}

/// The colours the matrix is painted in, from the style tokens.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Looks {
    text: Color,
    quiet: Color,
    field: style::FieldLook,
    select: SelectStyle,
    cell: SelectStyle,
    card_fill: Color,
    /// The border of a depth draft that does not parse.
    danger: Color,
}

impl App {
    /// Whether the runtime draws the matrix now: its tab is open and no
    /// jump list covers it.
    pub(crate) fn matrix_ours(&self) -> bool {
        self.sidebar_open && self.right_tab == super::Tab::Matrix && !self.session.outline.has_jump()
    }

    /// Whether the matrix's panel owns the input: it is drawn, and nothing
    /// is open over the canvas.
    pub(crate) fn matrix_owns(&self) -> bool {
        self.matrix_ours() && self.input_owner() == crate::input_owner::InputOwner::Canvas
    }

    /// Adds the matrix's panel to the runtime's view, while it shows.
    pub(crate) fn matrix_panel(&self, view: &mut View) {
        if !self.matrix_ours() {
            return;
        }
        let (panel, ranges) = self.matrix_panel_model();
        view.panel_with_texts(matrix_id(), Layer::Panels, panel, build, ranges);
    }

    /// What the matrix's panel is built from: its rows, the options of
    /// their selects, and the colours of the style tokens.
    fn matrix_panel_model(&self) -> (Panel, BTreeMap<IdKey, String>) {
        let looks = Looks {
            text: crate::style::TEXT,
            quiet: crate::style::QUIET,
            field: crate::style::FIELD,
            select: crate::style::select(),
            cell: crate::style::select(),
            card_fill: crate::style::CARD_FILL,
            danger: crate::style::ERROR_TEXT,
        };
        let graph = self.session.controller.graph();
        let model = self.matrix_model();
        let base = sources(graph, &self.session.hierarchy, &self.session.level);
        let all_targets = targets(graph, &self.session.hierarchy, &self.session.level);
        let mut ranges = BTreeMap::new();
        let cards = model
            .rows
            .into_iter()
            .filter_map(|row| {
                let a = graph.assignment(AssignmentId(row.id))?;
                // Where the row's source sits among `row_sources`, worked
                // out without copying the list for each card.
                let (at, own_source) = match base.binary_search_by_key(&a.source, |pick| pick.output) {
                    Ok(at) if base[at].label == row.source => (at, None),
                    Ok(at) => (
                        at,
                        Some(OwnSource {
                            at,
                            label: row.source.clone(),
                            inserted: false,
                        }),
                    ),
                    Err(at) => (
                        at,
                        Some(OwnSource {
                            at,
                            label: row.source.clone(),
                            inserted: true,
                        }),
                    ),
                };
                let own = row.source_polarity;
                let polarities = PolarityChoice::options(own);
                let now = PolarityChoice::of(a.polarity, own);
                let has_range = row.range.is_some();
                // The depth box's description: its depth with the unit, then
                // the range line, since its value is a bare number for
                // VoiceOver to step (ui-layer.md, section 7, rule 4).
                let said = modulation::depth_text(row.depth);
                let said = match &row.range {
                    Some(range) => format!("{said}, {range}"),
                    None => said,
                };
                ranges.insert(depth_said(row.id), said);
                if let Some(range) = row.range {
                    ranges.insert(IdKey::from(row.id), range);
                }
                Some(Card {
                    id: row.id,
                    on: row.on,
                    name: format!("Modulation from {} to {}", row.source, row.target),
                    target_detail: row.target_detail,
                    depth: row.depth,
                    has_range,
                    source: Some(at),
                    own_source,
                    target: all_targets
                        .binary_search_by_key(&(a.target, a.param), |t| (t.module, t.param))
                        .ok(),
                    polarity: polarities.iter().position(|choice| *choice == now),
                    source_polarity: own,
                })
            })
            .collect();
        let add = model.add.as_ref().map(|add| AddForm {
            source: add.source.as_ref().and_then(|s| base.iter().position(|o| o == s)),
            target: add
                .target
                .as_ref()
                .and_then(|t| all_targets.iter().position(|o| o == t)),
        });
        let panel = Panel {
            filter: model.filter.clone(),
            selected_only: model.selected_only,
            sort: model.sort,
            add,
            cards,
            sources: base.into_iter().map(|pick| pick.label).collect(),
            targets: all_targets.into_iter().map(|t| t.label).collect(),
            selected: model.selected,
            edit: model.edit.as_ref().map(|edit| (edit.id.0, edit.depth.clone())),
            looks,
        };
        (panel, ranges)
    }

    /// The matrix's stops as Tab meets them, while its panel owns the
    /// input: the filter, Selected module only, Add, Sort by, the reverse
    /// button while sorted, the Add form's parts while it is open, then the
    /// grid as one stop, its entry cell ([`Self::matrix_entry`]).
    pub(crate) fn matrix_stops(&self) -> Vec<UiId> {
        if !self.matrix_owns() {
            return Vec::new();
        }
        let state = &self.session.matrix;
        let mut stops = vec![
            access::part("filter"),
            access::part("selected-only"),
            access::part("add"),
            access::part("sort"),
        ];
        if state.sort.is_some() {
            stops.push(access::part("reverse"));
        }
        if state.add.is_some() {
            stops.extend(["new/source", "new/target", "new/create", "new/cancel"].map(access::part));
        }
        stops.extend(self.matrix_entry());
        stops
    }

    /// Every cell of the rows shown, while the panel owns
    /// the input: each stands for the grid's one stop, and a screen
    /// reader's Focus can reach any of them.
    pub(crate) fn matrix_cells(&self) -> Vec<UiId> {
        if !self.matrix_owns() {
            return Vec::new();
        }
        self.matrix_model()
            .rows
            .iter()
            .flat_map(|row| {
                let id = AssignmentId(row.id);
                Column::ALL.into_iter().map(move |column| access::cell(id, column))
            })
            .collect()
    }

    /// Where Tab goes from `from` in the matrix, or the one before when
    /// `back` (ui-layer.md, section 6, rule 3): the next stop, with the grid
    /// as one stop, so any cell stands for it; past the
    /// last, the bar's first stop, or the top run's first; before the
    /// first, the tab list. `None` when `from` is no part of the matrix.
    pub(crate) fn matrix_next_stop(&self, from: &UiId, back: bool) -> Option<kudelma_ui::TabStep<Message>> {
        if !self.matrix_owns() || !from.is_under(&matrix_id()) {
            return None;
        }
        let stops = self.matrix_stops();
        let at = if from.is_under(&list_id()) {
            stops.len().checked_sub(1)?
        } else {
            stops.iter().position(|stop| stop == from)?
        };
        let to = if back { at.checked_sub(1) } else { Some(at + 1) };
        let past = || {
            let (top, bar) = (self.top_stops(), self.bar_stops());
            if back {
                self.tabs_stops().first().or(top.last()).or(bar.last()).cloned()
            } else {
                bar.first().or(top.first()).cloned()
            }
        };
        let stop = to.and_then(|to| stops.get(to)).cloned().or_else(past);
        Some(stop.map_or(kudelma_ui::TabStep::Leave, kudelma_ui::TabStep::To))
    }

    /// The message for a click on one of the matrix's parts, by the
    /// pointer, a key, or a screen reader: a card chooses its row, On
    /// toggles, × removes, and the buttons do what they say.
    pub(crate) fn matrix_click(&self, id: &UiId) -> Option<Message> {
        if !self.matrix_owns() || !id.is_under(&matrix_id()) {
            return None;
        }
        let state = &self.session.matrix;
        let event = if *id == access::part("selected-only") {
            Event::SelectedOnly(!state.selected_only)
        } else if *id == access::part("add") {
            Event::AddOpen
        } else if *id == access::part("reverse") {
            Event::ReverseSort
        } else if *id == access::part("new/create") {
            Event::AddApply
        } else if *id == access::part("new/cancel") {
            Event::Cancel
        } else {
            let graph = self.session.controller.graph();
            let (assignment, a) = graph
                .assignments()
                .find(|(assignment, _)| id.is_under(&access::row(*assignment)) || *id == access::row(*assignment))?;
            if *id == access::cell(assignment, Column::On) {
                Event::Enabled(assignment, !a.enabled)
            } else if *id == access::remove(assignment) {
                Event::Remove(assignment)
            } else if *id == access::row(assignment) {
                Event::Select(assignment, state.cell)
            } else {
                // A cell whose press is a click: a select or a slider that
                // took the press opens or drags instead, and focuses it.
                let column = Column::ALL.into_iter().find(|c| *id == access::cell(assignment, *c))?;
                Event::Select(assignment, column)
            }
        };
        Some(Message::Matrix(event))
    }

    /// The message for one of the keys the matrix takes first: the grid's
    /// keys on a cell, Escape on its other parts. In the Depth field,
    /// Escape, which closes it, and the steps: Up and Down by 1%, Page Up
    /// and Page Down by 10%. Every other key is the field's, so Delete,
    /// Left, and Right edit the text and never remove or leave the row.
    pub(crate) fn matrix_panel_key(&self, id: &UiId, key: &KeyEvent) -> Option<Message> {
        if !self.matrix_owns() || !id.is_under(&matrix_id()) {
            return None;
        }
        let KeyEvent::Pressed { key, modifiers, .. } = key else {
            return None;
        };
        // The Depth cell is the box and, while it is typed in, the field:
        // only an open draft makes it a field.
        let in_field = self
            .session
            .matrix
            .edit
            .as_ref()
            .is_some_and(|edit| self.focus.as_ref() == Some(&depth_field(edit.id)));
        let plain = *modifiers == kudelma_ui_core::Modifiers::NONE;
        if *key == Key::Escape {
            if !plain {
                return None;
            }
            let open = in_field || self.session.matrix.edit.is_some() || self.session.matrix.add.is_some();
            return Some(Message::Matrix(if open { Event::Cancel } else { Event::Leave }));
        }
        // In the open Depth field, the arrows up and down and the Page
        // keys step the depth, as on any value box; Left, Right, Home, and
        // End move the caret. Ctrl or Cmd with Up and Down takes the big
        // step too, as on the number box, for keyboards with no Page keys.
        if in_field {
            let big = modifiers.shortcut() && !modifiers.shift && !modifiers.alt;
            let step = match key {
                Key::Up if big => 10.0,
                Key::Down if big => -10.0,
                _ if !plain => return None,
                Key::Up => 1.0,
                Key::Down => -1.0,
                Key::PageUp => 10.0,
                Key::PageDown => -10.0,
                _ => return None,
            };
            let edit = self.session.matrix.edit.as_ref()?;
            return Some(Message::Matrix(Event::DepthStep(edit.id, step)));
        }
        if *id != list_id() {
            return None;
        }
        // Ctrl+Home and Ctrl+End, Cmd on macOS: the platform's shortcut.
        let shortcut = modifiers.shortcut() && !modifiers.shift && !modifiers.alt;
        let grid = match key {
            Key::Home if shortcut => GridKey::FirstRow,
            Key::End if shortcut => GridKey::LastRow,
            _ if !plain => return None,
            Key::Up => GridKey::Up,
            Key::Down => GridKey::Down,
            Key::Left => GridKey::Left,
            Key::Right => GridKey::Right,
            Key::Home => GridKey::Home,
            Key::End => GridKey::End,
            Key::PageUp => GridKey::PageUp,
            Key::PageDown => GridKey::PageDown,
            Key::Enter | Key::F2 => GridKey::Edit,
            Key::Space => GridKey::Space,
            Key::Delete => GridKey::Delete,
            _ => return None,
        };
        Some(Message::Matrix(Event::Grid(grid)))
    }

    /// The message for option `index` chosen in one of the matrix's
    /// selects: Sort by, a row's source, target, or polarity, or the Add
    /// form's picks. Each index means the option the select was built
    /// with, from the same lists.
    pub(crate) fn matrix_chose(&self, id: &UiId, index: usize) -> Option<Message> {
        if !self.matrix_owns() || !id.is_under(&matrix_id()) {
            return None;
        }
        let graph = self.session.controller.graph();
        let (hierarchy, level) = (&self.session.hierarchy, &self.session.level);
        let event = if *id == access::part("sort") {
            Event::SortBy(SortPick::all().get(index)?.0)
        } else if *id == access::part("new/source") {
            Event::AddSource(sources(graph, hierarchy, level).get(index)?.clone())
        } else if *id == access::part("new/target") {
            Event::AddTarget(targets(graph, hierarchy, level).get(index)?.clone())
        } else {
            let (assignment, a) = graph
                .assignments()
                .find(|(assignment, _)| id.is_under(&access::row(*assignment)))?;
            if *id == access::cell(assignment, Column::Source) {
                let model = self.matrix_model();
                let row = model.rows.iter().find(|row| row.id == assignment.0)?;
                let picks: Vec<SourcePick> = row_sources(&sources(graph, hierarchy, level), a.source, &row.source);
                Event::Source(assignment, picks.get(index)?.clone())
            } else if *id == access::cell(assignment, Column::Target) {
                let picks: Vec<TargetPick> = targets(graph, hierarchy, level);
                Event::Target(assignment, picks.get(index)?.clone())
            } else if *id == access::cell(assignment, Column::Polarity) {
                let own = modulation::source_polarity(graph, a.source);
                Event::Polarity(assignment, *PolarityChoice::options(own).get(index)?)
            } else {
                return None;
            }
        };
        Some(Message::Matrix(event))
    }

    /// The message for a drag on a row's depth box in `phase`: a
    /// move sets the depth on the percent grid, and the end closes the undo
    /// step, as the inspector's card does.
    pub(crate) fn matrix_slid(&self, id: &UiId, position: f32, phase: SlidePhase) -> Option<Message> {
        if !self.matrix_owns() || !id.is_under(&list_id()) {
            return None;
        }
        let (assignment, _) = self
            .session
            .controller
            .graph()
            .assignments()
            .find(|(assignment, _)| *id == access::cell(*assignment, Column::Depth))?;
        match phase {
            SlidePhase::Start => None,
            // On the percent grid, as the inspector's card steps it.
            SlidePhase::Move => Some(Message::Inspector(crate::inspector::Message::DepthSlid {
                id: assignment,
                depth: position.mul_add(2.0, -1.0).clamp(-1.0, 1.0),
            })),
            SlidePhase::End => Some(Message::Matrix(Event::DepthReleased)),
        }
    }

    /// A row's depth box asking to be typed in: from a still click, or a
    /// character typed on it, which starts the text.
    pub(crate) fn matrix_typing(&self, id: &UiId, start: Option<&str>) -> Option<Message> {
        if !self.matrix_owns() || !id.is_under(&list_id()) {
            return None;
        }
        let (assignment, _) = self
            .session
            .controller
            .graph()
            .assignments()
            .find(|(assignment, _)| *id == access::cell(*assignment, Column::Depth))?;
        Some(Message::Matrix(Event::DepthOpen(assignment, start.map(str::to_string))))
    }

    /// What a screen reader's SetValue on a row's depth box sets: the
    /// depth in percent, joining the screen reader's undo group, as a step
    /// does. `None` for any other part.
    pub(crate) fn matrix_depth_item(&self, id: &UiId) -> Option<crate::panel_actions::Item> {
        use crate::panel_actions::{Item, SetNumber};
        let (assignment, _) = self
            .session
            .controller
            .graph()
            .assignments()
            .find(|(assignment, _)| *id == access::cell(*assignment, Column::Depth))?;
        Some(Item {
            set_number: Some(SetNumber::Depth(assignment)),
            groups: true,
            ..Item::new(id.clone())
        })
    }

    /// The message for an event on one of the matrix's fields: the filter,
    /// which filters as it is typed in, and a row's Depth field, whose
    /// Enter applies what is typed.
    pub(crate) fn matrix_field(&self, id: &UiId, event: &FieldEvent) -> Option<Message> {
        if *id == access::part("filter") {
            return match event {
                FieldEvent::Edited(text) => Some(Message::Matrix(Event::Filter(text.clone()))),
                _ => None,
            };
        }
        if !id.is_under(&list_id()) {
            return None;
        }
        let (assignment, _) = self
            .session
            .controller
            .graph()
            .assignments()
            .find(|(assignment, _)| *id == depth_field(*assignment))?;
        match event {
            FieldEvent::Edited(text) => Some(Message::Matrix(Event::DepthText(assignment, text.clone()))),
            FieldEvent::Committed(_) => Some(Message::Matrix(Event::Apply)),
            _ => None,
        }
    }
}

/// The panel: the filter, Selected module only and Add, Sort by, the Add
/// form while it is open, then the cards in their scroll container.
fn build(panel: &Panel) -> Element {
    let looks = panel.looks;
    let mut parts = vec![
        Element::field(panel.filter.clone(), style::CONTROL_TEXT, style::CARET_MARGIN)
            .placeholder("Filter modules or parameters", looks.quiet)
            .padding(style::FIELD_PADDING)
            .sunk_field()
            .width(Length::FILL)
            .key("filter")
            .takes_first(ESCAPE)
            .access(Access::new(Role::TextInput, "Filter modules or parameters")),
        Element::row([
            // A setting chosen and left: a switch, never a check box
            // outside a menu (designer, 2026-12-19).
            crate::switch::switch(
                style::SWITCH_LOOK,
                "Selected module only",
                "Selected module only",
                panel.selected_only,
            )
            .key("selected-only")
            .takes_first(ESCAPE),
            Element::space(Length::FILL, Length::Shrink),
            button("add", "Add", "Add modulation", ButtonRole::Secondary),
        ])
        .align_y(Align::Center)
        .width(Length::FILL),
        sort_row(panel),
    ];
    if let Some(add) = &panel.add {
        parts.push(add_form(add, panel, looks));
    }
    if panel.cards.is_empty() {
        let words = "No modulation assignments";
        parts.push(
            Element::text(words, style::BODY_TEXT)
                .colour(looks.quiet)
                .key("empty")
                .access(Access::label(words)),
        );
        parts.push(Element::space(Length::FILL, Length::FILL));
    } else {
        let count = panel.cards.len();
        let cards = panel
            .cards
            .iter()
            .enumerate()
            .map(|(at, card)| one_card(panel, card, at, count));
        parts.push(
            Element::scroll(
                Element::column(cards).spacing(style::SPACE_GAP).width(Length::FILL),
                style::scroll(),
            )
            .key("assignment")
            .takes_first(GRID_KEYS)
            .access(Access::new(Role::List, "Modulation assignments").size_of_set(count))
            .width(Length::FILL)
            .height(Length::FILL)
            .min_height(0.0),
        );
    }
    Element::column(parts)
        .spacing(style::SIDEBAR_ROW_GAP)
        .padding(style::SIDEBAR_MARGIN)
        .width(Length::FILL)
        .height(Length::FILL)
        .panel_node(Access::new(Role::Group, "Modulation matrix"))
}

/// Sort by and its select, and the reverse button while sorted.
fn sort_row(panel: &Panel) -> Element {
    let looks = panel.looks;
    let options = SortPick::all();
    let now = SortPick(panel.sort.map(|(column, _)| column));
    let chosen = options.iter().position(|o| *o == now);
    let names = options.iter().map(ToString::to_string).collect();
    let mut line = vec![
        Element::text("Sort by", style::BODY_TEXT).colour(looks.quiet),
        Element::select(Select::new("Sort by", names, chosen, looks.select))
            .width(Length::Shrink)
            .key("sort")
            .takes_first(ESCAPE),
    ];
    if let Some((_, reverse)) = panel.sort {
        let now = if reverse { "Now descending" } else { "Now ascending" };
        line.push(
            Element::text(if reverse { "↓" } else { "↑" }, style::CONTROL_TEXT)
                .padding(Padding::symmetric(0.0, style::SPACE_GAP))
                .looks(ButtonRole::Plain.looks())
                .hover_text("Reverse the order")
                .key("reverse")
                .focusable()
                .takes_first(ESCAPE)
                .access(
                    Access::new(Role::Button, "Reverse the order")
                        .description(now)
                        .action(Action::Click),
                ),
        );
    }
    Element::row(line).spacing(style::SPACE_GAP).align_y(Align::Center)
}

/// The Add form: its source and target picks, Create, and Cancel
/// (`matrix/new/…`).
fn add_form(add: &AddForm, panel: &Panel, looks: Looks) -> Element {
    let pick = |label: &'static str, name: &'static str, key: &'static str, options: Arc<[String]>, at| {
        Element::row([
            Element::text(label, style::BODY_TEXT).colour(looks.quiet),
            Element::select(Select::shared(name, options, at, looks.select))
                .width(Length::FILL)
                .key(key)
                .takes_first(ESCAPE),
        ])
        .spacing(style::SPACE_GAP)
        .align_y(Align::Center)
        .width(Length::FILL)
    };
    Element::column([
        pick("Source", "Source output", "source", panel.sources.clone(), add.source),
        pick(
            "Target",
            "Target parameter",
            "target",
            panel.targets.clone(),
            add.target,
        ),
        Element::row([
            // Secondary: the window's one Primary is Add module, and the
            // form is part of the window (visual-system.md, Button roles).
            button("create", "Create", "Create", ButtonRole::Secondary),
            button("cancel", "Cancel", "Cancel", ButtonRole::Secondary),
        ])
        .spacing(style::SPACE_GAP),
    ])
    .spacing(style::SPACE_GAP)
    .width(Length::FILL)
    .key("new")
    .access(Access::new(Role::Group, "New modulation"))
}

/// One assignment's card, keyed by its assignment, at place `at` of
/// `count`: On, the source, and ×; an arrow and the target; the polarity;
/// the depth's value box and its bar; and the span it adds.
fn one_card(panel: &Panel, card: &Card, at: usize, count: usize) -> Element {
    let looks = panel.looks;
    let chosen = panel.selected == Some(card.id);
    let cell = |name: &'static str, options: Arc<[String]>, at: Option<usize>| {
        // A sunk box, as a tile draws one: a part to fill in.
        Element::select(Select::shared(name, options, at, looks.cell).in_cell())
            .min_height(style::SIDEBAR_ROW)
            .align_y(Align::Center)
    };
    // Source and Target take the room left and may narrow below their
    // label, which they cut: a long name, or a letter a wider fallback
    // font sets, never pushes Polarity or × past the column.
    let narrowing = |element: Element| element.width(Length::FILL).min_width(0.0).clip();
    let mut target = narrowing(cell("Target", panel.targets.clone(), card.target)).key("target");
    if let Some(detail) = &card.target_detail {
        target = target.hover_text(detail.clone());
    }
    let draft = match &panel.edit {
        Some((id, draft)) if *id == card.id => Some(draft.clone()),
        _ => None,
    };
    let depth = Access::new(Role::Slider, "Depth")
        .value(Value::Number {
            value: f64::from((card.depth * 100.0).round()),
            min: -100.0,
            max: 100.0,
            step: Some(1.0),
        })
        .action(Action::Increment)
        .action(Action::Decrement)
        .action(Action::SetValue);
    let mut lines = vec![
        Element::row([
            // The track alone: the source beside it says what it turns on
            // (designer, 2026-12-19).
            // Clear of the source select by the focus ring's width more,
            // so the ring round the switch never touches the select's box
            // (designer, 2026-12-19).
            Element::row([crate::switch::switch(style::SWITCH_LOOK, "Modulation on", "", card.on).key("on")]).padding(
                Padding {
                    right: style::FOCUS_RING_CLEAR,
                    ..Padding::default()
                },
            ),
            narrowing(cell("Source", card.sources(&panel.sources), card.source)).key("source"),
            crate::sidebar::remove_button("remove", card.name.replacen("Modulation from ", "Remove ", 1)),
        ])
        .spacing(style::SPACE_SMALL)
        .align_y(Align::Center)
        .width(Length::FILL),
        Element::row([Element::text("→", style::BODY_TEXT).colour(looks.quiet), target])
            .spacing(style::SPACE_SMALL)
            .padding(Padding::symmetric(0.0, style::SPACE_SMALL))
            .align_y(Align::Center)
            .width(Length::FILL),
        // Polarity has a line of its own: at 14 px its longest choice
        // does not fit beside the target in the sidebar's width.
        Element::row([narrowing(cell(
            "Polarity",
            PolarityChoice::options(card.source_polarity)
                .iter()
                .map(ToString::to_string)
                .collect(),
            card.polarity,
        ))
        .key("polarity")])
        .padding(Padding::symmetric(0.0, style::SPACE_SMALL))
        .width(Length::FILL),
        // The depth's line: its value box with its bar under it, at the
        // card's left under Polarity. No word: the card shows no titles
        // (#456), and a screen reader names the box Depth. While it is
        // typed in, the field takes the box's place under the same UI ID,
        // the Depth cell.
        Element::row([crate::sidebar::under_bar(
            depth_box(card, draft, depth, looks),
            crate::sidebar::reach_bar(0.5, (card.depth + 1.0) / 2.0),
        )])
        .padding(Padding::symmetric(0.0, style::SPACE_SMALL))
        .width(Length::FILL),
    ];
    if card.has_range {
        lines.push(
            Element::bound_text(card.id, style::BODY_TEXT)
                .colour(looks.quiet)
                .padding(Padding::symmetric(0.0, style::SPACE_SMALL)),
        );
    }
    // The lines sit far enough apart that no part's focus ring reaches
    // the part above or below it (visual-system.md, Selection and focus).
    // No outline: the card's fill groups its parts, and the chosen card
    // takes the Outline's line at its left, in the text colour, never
    // orange (visual-system.md, The sidebar).
    let body = Element::column(lines)
        .spacing(style::SIDEBAR_ROW_GAP)
        .padding(style::SPACE_GAP)
        .width(Length::FILL);
    crate::sidebar::chosen_line(body, chosen, looks.text)
        .background(looks.card_fill)
        .radius(style::CARD_RADIUS)
        .key(card.id)
        .access(
            Access::new(Role::ListItem, card.name.clone())
                .position_in_set(at)
                .size_of_set(count),
        )
}

/// A card's depth (the Depth cell): a signed percent in a sunk value box,
/// as the inspector card's, which a drag up or down, a double-click (to
/// 0), typing, and a screen reader change. The grid keeps its arrows:
/// Enter, F2, or a typed character opens it for typing, and while `draft`
/// is open its field takes the box's place.
fn depth_box(card: &Card, draft: Option<String>, access: Access, looks: Looks) -> Element {
    let well = |element: Element| {
        element
            .padding(Padding::symmetric(0.0, style::SPACE_SMALL))
            .background(style::WELL)
            .relief(Relief::sunk(style::WELL_SHADE))
            .radius(looks.field.radius)
            .width(Length::Fixed(style::PANELS.value_field))
            .min_height(style::SIDEBAR_ROW)
            .key("depth")
    };
    if let Some(text) = draft {
        let line = style::BODY_TEXT.size * style::BODY_TEXT.line_height;
        let above = ((style::SIDEBAR_ROW - line) / 2.0).max(0.0);
        let valid = super::parse_depth(&text).is_some();
        let mut field = well(
            Element::field(text, style::BODY_TEXT, style::CARET_MARGIN)
                .placeholder(modulation::depth_text(card.depth), looks.quiet),
        )
        .padding(Padding::symmetric(above, style::SPACE_SMALL))
        .access(Access::new(Role::TextInput, "Depth"));
        if !valid {
            field = field.border(style::INVALID_BORDER, looks.danger);
        }
        return field;
    }
    let number = NumberBox::new((card.depth + 1.0) / 2.0, style::PANELS.value_throw)
        .default(0.5)
        .key_step(0.005)
        .page_step(0.05)
        .fine_key_step(0.0005);
    well(Element::number_box(number, modulation::depth_text(card.depth), style::BODY_TEXT).align_x(Align::Start))
        .access(access)
        .described_by_text(depth_said(card.id))
}

/// The text entry that describes card `id`'s depth box: its depth with
/// the unit, then the range line when there is one.
fn depth_said(id: u32) -> IdKey {
    IdKey::from(format!("depth-said-{id}"))
}

/// A button in `role`, keyed `key`, showing `label`, named `name`.
fn button(key: &'static str, label: &'static str, name: &'static str, role: ButtonRole) -> Element {
    Element::text(label, style::CONTROL_TEXT)
        .padding(style::BUTTON_PADDING)
        .radius(role.tokens().radius)
        .looks(role.looks())
        .key(key)
        .focusable()
        .takes_first(ESCAPE)
        .access(Access::new(Role::Button, name).action(Action::Click))
}

#[cfg(test)]
pub(crate) mod tests;
