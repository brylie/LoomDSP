//! The assignment chooser: one **Add modulation…** button for the tile, at
//! the end of its parameter list, and the chooser it opens under it, with a
//! parameter list and a source list (visual-system.md, The inspector, the
//! assignment chooser; modulation.md).
//!
//! The chooser is a disclosure, not a modal dialog: the button shows and
//! hides it and says whether it is open ([WAI-ARIA APG, Disclosure][d]),
//! and Tab moves on past it as past any part of the inspector. Each of its
//! two lists is a single-select listbox with one focus stop and an active
//! descendant ([WAI-ARIA APG, Listbox][l]): Up and Down move the choice and
//! stop at the ends, Home and End go to the first and the last, and in the
//! source list Enter or Space picks the highlighted source. A greyed source
//! can be highlighted, is said as unavailable, and cannot be picked, as the
//! APG's disabled options are. Escape closes the chooser from anywhere in
//! it, with no change.
//!
//! [d]: https://www.w3.org/WAI/ARIA/apg/patterns/disclosure/
//! [l]: https://www.w3.org/WAI/ARIA/apg/patterns/listbox/

use super::{ParamMode, ParamRow, SourceRow, ids};
use crate::App;
use crate::gestures::{Chooser, Edited, RowMarks};
use crate::panel_actions::Item;
use loom_core::ModuleId;
use loom_ui_core::{Key, UiId};
use serde::Serialize;

/// One parameter the chooser offers: a row of the inspector that takes a
/// new assignment.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ParamOption {
    /// The label the row shows: the parameter's, or its surface name.
    pub label: String,
    /// The row's name, the last key of its UI ID, which keys the option.
    pub key: String,
    /// The module whose parameter it is: the tile's, or the inner module
    /// an exposed or a slot's row stands for.
    #[serde(skip)]
    pub module: u32,
    /// The parameter's index on that module.
    #[serde(skip)]
    pub index: usize,
    /// The row's UI ID, to find its new card after a pick.
    #[serde(skip)]
    pub row: UiId,
    /// How many assignments it has now.
    pub assignments: usize,
}

impl ParamOption {
    /// What the option says: the label, and the number of assignments it
    /// has when it has any ("Cutoff, 2 assignments").
    pub fn text(&self) -> String {
        match self.assignments {
            0 => self.label.clone(),
            1 => format!("{}, 1 assignment", self.label),
            n => format!("{}, {n} assignments", self.label),
        }
    }
}

/// The chooser while it is open: the chosen parameter and its sources.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct OpenChooser {
    /// The chosen parameter, by its place in the parameter list.
    pub param: usize,
    /// Every output at this patch level, greyed when it already drives the
    /// chosen parameter.
    pub sources: Vec<SourceRow>,
    /// The highlighted source, by its place in the source list.
    pub highlight: usize,
    /// Said above the greyed sources when none can be picked: "Every output
    /// here already modulates Cutoff."
    pub empty: Option<String>,
}

/// The tile's **Add modulation…** button and its chooser.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AddModulation {
    /// The tile whose inspector it is in.
    pub tile: u32,
    /// The parameters that take a new assignment, in the inspector's order.
    pub params: Vec<ParamOption>,
    /// The chooser, while it is open.
    pub open: Option<OpenChooser>,
}

/// The button's UI ID in `tile`'s inspector.
pub(crate) fn button_id(tile: u32) -> UiId {
    ids::panel(tile).with("modulation").with("add")
}

/// The parameter list's UI ID.
pub(crate) fn param_list_id(tile: u32) -> UiId {
    ids::panel(tile).with("modulation").with("param")
}

/// The source list's UI ID.
pub(crate) fn source_list_id(tile: u32) -> UiId {
    ids::panel(tile).with("modulation").with("source")
}

/// The UI ID of the parameter option keyed `key`.
pub(crate) fn param_option_id(tile: u32, key: &str) -> UiId {
    param_list_id(tile).with(key.to_string())
}

/// The UI ID of the source option for `source`.
pub(crate) fn source_option_id(tile: u32, source: loom_core::OutputRef) -> UiId {
    source_list_id(tile).with(source.module.0).with(source.port as u32)
}

/// The keys each list takes before anything else: its moves, its pick, and
/// Escape, which closes the chooser.
pub(crate) const LIST_KEYS: [Key; 7] = [
    Key::Up,
    Key::Down,
    Key::Home,
    Key::End,
    Key::Enter,
    Key::Space,
    Key::Escape,
];

/// A change to the chooser.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Message {
    /// The button: open the chooser, or close it with no change (it reads
    /// Cancel while open).
    Toggle { tile: u32 },
    /// Choose the parameter at `param` in the parameter list.
    Param { tile: u32, param: usize },
    /// Highlight the source at `source` in the source list.
    Source { tile: u32, source: usize },
    /// Pick the source at `source`: make the assignment, if it can be
    /// picked.
    Pick { tile: u32, source: usize },
    /// Close the chooser with no change: Escape, from anywhere in it.
    Close { tile: u32 },
}

/// Where Up, Down, Home, or End moves a choice at `at` in a list of `len`:
/// one step, stopping at the ends, or to the first or the last. `None` for
/// another key.
fn moved(key: &Key, at: usize, len: usize) -> Option<usize> {
    let last = len.checked_sub(1)?;
    Some(match key {
        Key::Up => at.saturating_sub(1),
        Key::Down => (at + 1).min(last),
        Key::Home => 0,
        Key::End => last,
        _ => return None,
    })
}

/// The parameter the chooser opens on, by its place in `params`: the row
/// last edited since the tile was selected, or else the row that last had
/// the keyboard focus, or else the first (visual-system.md, The inspector,
/// the assignment chooser).
fn opening_param(marks: &RowMarks, params: &[ParamOption]) -> usize {
    let edited = marks.edited.as_ref().and_then(|edit| {
        params.iter().position(|p| match edit {
            Edited::Param((module, index)) => p.module == *module && p.index == *index,
            Edited::Row(row) => row.is_under(&p.row),
        })
    });
    let focused = || {
        marks
            .focused
            .as_ref()
            .and_then(|row| params.iter().position(|p| row.is_under(&p.row)))
    };
    edited.or_else(focused).unwrap_or(0)
}

/// The first source in `sources` that can be picked, or the first.
fn first_pickable(sources: &[SourceRow]) -> usize {
    sources.iter().position(|s| s.enabled).unwrap_or(0)
}

/// The chooser's parts for the inspector's actions: the button, which
/// opens and closes it, and while it is open each parameter, which a click
/// chooses, and each source, which a click picks unless it is greyed.
pub(crate) fn items(add: &AddModulation) -> Vec<Item> {
    use crate::Message as AppMessage;
    use crate::modulation::Message as Modulation;
    let tile = add.tile;
    let message = |message: Message| AppMessage::Modulation(Modulation::Chooser(message));
    let mut items = vec![Item::button(button_id(tile), Some(message(Message::Toggle { tile })))];
    let Some(open) = &add.open else {
        return items;
    };
    let params = add
        .params
        .iter()
        .enumerate()
        .map(|(param, option)| {
            Item::button(
                param_option_id(tile, &option.key),
                Some(message(Message::Param { tile, param })),
            )
        })
        .collect();
    items.push(Item::group(param_list_id(tile), params));
    let sources = open
        .sources
        .iter()
        .enumerate()
        .map(|(source, row)| {
            Item::button(
                source_option_id(tile, row.source),
                row.enabled.then(|| message(Message::Pick { tile, source })),
            )
        })
        .collect();
    items.push(Item::group(source_list_id(tile), sources));
    items
}

impl App {
    /// The tile's button and chooser, from its rows, each with the module
    /// whose parameter it edits and the label it shows. `None` when no row
    /// takes a new assignment.
    pub(crate) fn add_modulation<'r>(
        &self,
        names: &crate::modulation::Names<'_>,
        tile: u32,
        rows: impl IntoIterator<Item = (u32, String, &'r ParamRow)>,
    ) -> Option<AddModulation> {
        let graph = self.session.controller.graph();
        let params: Vec<ParamOption> = rows
            .into_iter()
            .filter(|(_, _, row)| row.accepts_drop && matches!(row.mode, ParamMode::Edit { .. }))
            // A second guard on what the chooser lists, in case the drop
            // rule ever lets a graph-shaping row take an assignment.
            .filter(|(_, _, row)| !row.spec.options.shapes_graph)
            .map(|(module, label, row)| ParamOption {
                label,
                key: row.ui.keys().last().map(ToString::to_string).unwrap_or_default(),
                module,
                index: row.index,
                row: row.ui.clone(),
                assignments: crate::modulation::on_param(graph, ModuleId(module), row.index).len(),
            })
            .collect();
        if params.is_empty() {
            return None;
        }
        let open = self
            .session
            .gestures
            .chooser()
            .filter(|chooser| chooser.tile == tile)
            .map(|chooser| {
                let param = chooser.param.min(params.len() - 1);
                let option = &params[param];
                let sources = self.sources(names, tile, option.module, option.index);
                let empty = (!sources.is_empty() && sources.iter().all(|s| !s.enabled))
                    .then(|| format!("Every output here already modulates {}.", option.label));
                OpenChooser {
                    param,
                    highlight: chooser.source.min(sources.len().saturating_sub(1)),
                    sources,
                    empty,
                }
            });
        Some(AddModulation { tile, params, open })
    }

    /// The button and chooser of the tile the inspector shows now, if it
    /// has one.
    pub(crate) fn shown_add_modulation(&self) -> Option<AddModulation> {
        match self.inspector_model() {
            super::Inspector::Module(rows) => rows.add,
            super::Inspector::SubPatch(rows) => rows.add,
            super::Inspector::Slot(rows) => rows.add,
            _ => None,
        }
    }

    /// Carries out a change to the chooser. Each focus it moves follows the
    /// latest input, so a pointer press shows no ring and a key does
    /// (ui-layer.md, section 6, rule 3).
    pub(crate) fn chooser_message(&mut self, message: Message) {
        let focus = |id: UiId| loom_ui::Effects::focus_as_input(id);
        match message {
            Message::Toggle { tile } => {
                if self.session.gestures.chooser().is_some_and(|c| c.tile == tile) {
                    self.session.gestures.close_chooser();
                    self.effect(focus(button_id(tile)));
                    return;
                }
                let Some(add) = self.shown_add_modulation().filter(|add| add.tile == tile) else {
                    return;
                };
                let param = opening_param(self.session.gestures.rows(), &add.params);
                self.session.gestures.set_chooser(Chooser { tile, param, source: 0 });
                self.reset_source_highlight();
                self.effect(focus(param_list_id(tile)));
                self.show_chosen(tile, false);
            }
            Message::Param { tile, param } => {
                if let Some(chooser) = self.session.gestures.chooser().filter(|c| c.tile == tile) {
                    self.session.gestures.set_chooser(Chooser { param, ..chooser });
                    self.reset_source_highlight();
                    self.show_chosen(tile, false);
                }
            }
            Message::Source { tile, source } => {
                if let Some(chooser) = self.session.gestures.chooser().filter(|c| c.tile == tile) {
                    self.session.gestures.set_chooser(Chooser { source, ..chooser });
                    self.show_chosen(tile, true);
                }
            }
            Message::Pick { tile, source } => self.pick_source(tile, source),
            Message::Close { tile } => {
                if self.session.gestures.chooser().is_some_and(|c| c.tile == tile) {
                    self.session.gestures.close_chooser();
                    self.effect(focus(button_id(tile)));
                }
            }
        }
    }

    /// Scrolls the inspector so the chosen parameter, or with `source` the
    /// highlighted source, is on screen: the runtime does not scroll to a
    /// list's active descendant, since that option never takes the focus
    /// (WAI-ARIA APG, Listbox: the active option is kept in view).
    fn show_chosen(&mut self, tile: u32, source: bool) {
        let Some(add) = self.shown_add_modulation().filter(|add| add.tile == tile) else {
            return;
        };
        let Some(open) = &add.open else { return };
        let id = if source {
            open.sources
                .get(open.highlight)
                .map(|row| source_option_id(tile, row.source))
        } else {
            add.params
                .get(open.param)
                .map(|option| param_option_id(tile, &option.key))
        };
        if let Some(id) = id {
            self.effect(loom_ui::Effects::scroll_into_view(id));
        }
    }

    /// Puts the source list's highlight on its first source that can be
    /// picked, as the chosen parameter changes.
    fn reset_source_highlight(&mut self) {
        let Some(chooser) = self.session.gestures.chooser() else {
            return;
        };
        let source = self
            .shown_add_modulation()
            .and_then(|add| add.open)
            .map_or(0, |open| first_pickable(&open.sources));
        self.session.gestures.set_chooser(Chooser { source, ..chooser });
    }

    /// Picks the source at `source` for the chosen parameter: makes the
    /// assignment as a drop does, closes the chooser, and puts the focus on
    /// the new assignment's depth slider, since the depth is what a player
    /// sets next. A greyed source does nothing.
    fn pick_source(&mut self, tile: u32, source: usize) {
        let Some(add) = self.shown_add_modulation().filter(|add| add.tile == tile) else {
            return;
        };
        let Some(open) = &add.open else { return };
        let Some(row) = open.sources.get(source).filter(|row| row.enabled) else {
            return;
        };
        let option = add.params[open.param].clone();
        let output = row.source;
        self.modulation_message(crate::modulation::Message::Assign {
            source: output,
            module: option.module,
            index: option.index,
        });
        let graph = self.session.controller.graph();
        let made = crate::modulation::on_param(graph, ModuleId(option.module), option.index)
            .into_iter()
            .find(|(_, a)| a.source == output)
            .map(|(id, _)| id);
        let to = match made {
            Some(id) => ids::part(&option.row, "assignment").with(id.0).with("depth"),
            None => button_id(tile),
        };
        self.session.gestures.note_edit(Edited::Row(option.row));
        self.effect(loom_ui::Effects::focus_as_input(to));
    }

    /// The chooser's message for a key on one of its parts, while it is
    /// open: a list's moves and pick, and Escape from anywhere in it.
    pub(crate) fn chooser_key(&self, id: &UiId, key: &Key) -> Option<crate::Message> {
        let chooser = self.session.gestures.chooser()?;
        let tile = chooser.tile;
        let inside = *id == button_id(tile) || *id == param_list_id(tile) || *id == source_list_id(tile);
        if !inside {
            return None;
        }
        let message = if *key == Key::Escape {
            Message::Close { tile }
        } else if *id == param_list_id(tile) {
            let add = self.shown_add_modulation()?;
            Message::Param {
                tile,
                param: moved(key, chooser.param, add.params.len())?,
            }
        } else if *id == source_list_id(tile) {
            let open = self.shown_add_modulation()?.open?;
            match key {
                Key::Enter | Key::Space => Message::Pick {
                    tile,
                    source: open.highlight,
                },
                _ => Message::Source {
                    tile,
                    source: moved(key, open.highlight, open.sources.len())?,
                },
            }
        } else {
            return None;
        };
        Some(crate::Message::Modulation(crate::modulation::Message::Chooser(message)))
    }

    /// Notes an edit of `module`'s parameter `index` as the row the chooser
    /// opens on, when that module is the selected tile or lies inside it:
    /// a sub-patch's inner module or a slot's part. An edit elsewhere, such
    /// as Space running the Transport, marks nothing. A hierarchy lookup,
    /// not the inspector's rows, since this runs on every step of a drag.
    pub(crate) fn note_param_edit(&mut self, module: u32, index: usize) {
        let Some(tile) = self.session.gestures.rows().tile else {
            return;
        };
        let hierarchy = &self.session.hierarchy;
        let inside = module == tile
            || hierarchy
                .path_of(ModuleId(module))
                .starts_with(&hierarchy.path_of(ModuleId(tile)))
            || hierarchy.part_of_slot(ModuleId(tile)) == Some(ModuleId(module));
        if inside {
            self.session.gestures.note_edit(Edited::Param((module, index)));
        }
    }

    /// Notes a part that took the keyboard focus or a press: a part under
    /// a row of the shown tile that takes an assignment marks that row,
    /// focused by a key or edited by a press. The button, the lists, and
    /// every other part mark nothing.
    pub(crate) fn note_row_part(&mut self, part: &UiId, by_key: bool) {
        let Some(add) = self.shown_add_modulation() else {
            return;
        };
        let Some(option) = add.params.into_iter().find(|p| part.is_under(&p.row)) else {
            return;
        };
        if by_key {
            self.session.gestures.note_focus(option.row);
        } else {
            self.session.gestures.note_edit(Edited::Row(option.row));
        }
    }

    /// Follows the selection after each update: the row marks start again
    /// on a newly selected tile, and a chooser whose tile the inspector no
    /// longer shows closes, as when the selection moved or learn mode
    /// turned on.
    pub(crate) fn follow_selection(&mut self) {
        let mut selected = self.session.selection.iter();
        let alone = match (selected.next(), selected.next()) {
            (Some(&tile), None) => Some(tile),
            _ => None,
        };
        self.session.gestures.follow_selection(alone);
        let Some(chooser) = self.session.gestures.chooser() else {
            return;
        };
        // A tile left with no row that takes an assignment has no button,
        // so its chooser closes too.
        if alone != Some(chooser.tile)
            || self.session.learn.is_on()
            || self.shown_add_modulation().is_none_or(|add| add.tile != chooser.tile)
        {
            self.session.gestures.close_chooser();
        }
    }
}

#[cfg(test)]
mod tests;
