//! What a screen reader meets in a panel that is arranged: a list box of its
//! items, and its grip (ui-layer.md, section 7, rules 15 and 33).
//!
//! No control of the panel has a node, so no action of a screen reader
//! changes a value.

use super::{Message, Stop, items_id, size_id};
use crate::App;
use crate::canvas::View;
use kudelma_canvas::CanvasView;
use kudelma_patch::arrange::PanelPart;
use kudelma_ui::access::{Access, Action, Role, States};
use kudelma_ui::{AccessRequest, CustomNodes, Effects};
use kudelma_ui_core::{IdKey, UiId};

/// What the list box says of its keys.
const KEYS: &str = "Arrow keys move an item. Space selects it. Alt-arrow resizes.";

/// The path of the part `id` under the pane's element.
fn inside(id: &UiId) -> Vec<IdKey> {
    id.keys()[View::Pane.id().keys().len()..].to_vec()
}

/// Adds the nodes of the panel that is arranged to `nodes`, placed by `view`.
pub(crate) fn edit_nodes(app: &App, view: &CanvasView, nodes: &mut CustomNodes) {
    let pane = &app.session.pane;
    let (edit, Some(tile)) = (&pane.edit, pane.tile()) else {
        return;
    };
    let zoom = app.pane_zoom();
    let list = Access::new(Role::ListBox, "Panel items")
        .description(KEYS)
        .selects_many()
        .size_of_set(edit.items.len());
    let area = pane.scene.panel_area().unwrap_or_default();
    nodes.add(inside(&items_id(tile.id)), list, view.rect_to_window(area));
    for (at, item) in edit.items.iter().enumerate() {
        let mut option = Access::new(Role::ListBoxOption, item.said())
            .selects_many()
            .states(States {
                selected: edit.selected.contains(&item.part),
                ..States::default()
            })
            .position_in_set(at)
            .action(Action::Click)
            .action(Action::ShowContextMenu);
        if let Some(frame) = &item.within {
            option = option.description(if frame.is_empty() {
                "in a frame with no title".to_string()
            } else {
                format!("in {frame}")
            });
        }
        let bounds = view.rect_to_window(edit.whole(item));
        nodes.add(inside(&item.id), option, bounds).focusable();
    }
    if let Some(grip) = kudelma_canvas::panel_grip(&pane.scene, zoom) {
        let (width, height) = edit.size;
        let button = Access::new(Role::Button, super::GRIP)
            .description(format!("{width} by {height}. Alt-arrow resizes."))
            .action(Action::Click)
            .opens_menu();
        let bounds = view.rect_to_window(grip);
        nodes.add(inside(&size_id(tile.id)), button, bounds).focusable();
    }
}

impl App {
    /// True when `id` is a part of the pane while its panel is arranged, of
    /// which only the items and the grip act.
    pub(crate) fn is_edited_part(&self, id: &UiId) -> bool {
        self.panel_edited() && id.is_under(&View::Pane.id()) && *id != View::Pane.id()
    }

    /// A screen reader's Focus on the part `id` of a panel that is arranged.
    /// It goes into the pane as a press on it does, so the outline, the jump
    /// list, and an inspector action let go of the focus.
    pub(crate) fn edit_access_focus(&mut self, id: &UiId) {
        if let Some(stop) = self.session.pane.edit_stop_of(id) {
            self.end_held_arrow();
            self.pane_event(kudelma_canvas::CanvasEvent::PointerDown);
            self.focus_edit(Some(stop));
        }
    }

    /// The message for a screen reader's request on the part `id` of a panel
    /// that is arranged.
    pub(crate) fn edit_access_message(&self, id: &UiId, request: &AccessRequest) -> Option<crate::Message> {
        let stop = self.session.pane.edit_stop_of(id)?;
        let message = match (request.action, stop) {
            (Action::Click, Stop::Item(part)) => Message::Select(part),
            (Action::ShowContextMenu, stop) | (Action::Click, stop @ Stop::Size) => Message::OpenMenu(stop),
            _ => return None,
        };
        Some(crate::Message::PanelEdit(message))
    }

    /// Selects `part` alone and gives it the focus, for a screen reader's
    /// Click, as a click of the pointer does, and says once that it arms
    /// nothing in MIDI learn.
    pub(super) fn select_for_reader(&mut self, part: PanelPart) {
        self.end_held_arrow();
        self.say_no_learn();
        self.select_alone(part);
        if !self.view_has_focus(View::Pane) {
            self.effect(Effects::focus(super::controls_id()));
        }
    }
}
