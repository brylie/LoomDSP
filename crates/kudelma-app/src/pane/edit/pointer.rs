//! What the pointer does on a panel that is arranged (panels.md, Selecting;
//! Moving and resizing).

use super::{NO_LEARN, Stop};
use crate::App;
use crate::canvas::View;
use kudelma_canvas::EditEvent;
use kudelma_patch::arrange::PanelPart;
use kudelma_ui::Effects;
use kudelma_ui_core::UiId;

impl App {
    /// Carries out what the pointer did on the panel.
    pub(crate) fn edit_event(&mut self, event: EditEvent) {
        if !self.panel_edited() {
            return;
        }
        match event {
            EditEvent::Click { item, add } => self.edit_click(item.as_ref(), add),
            EditEvent::Around(ids) => {
                let mut parts: Vec<PanelPart> = ids.iter().filter_map(|id| self.part_of(id)).collect();
                self.session.pane.edit.focus = parts.first().cloned().map(Stop::Item);
                self.session.pane.edit.selected = parts.drain(..).collect();
                self.say_selected();
            }
            EditEvent::DragStart(grab) => self.start_drag(&grab),
            EditEvent::DragTo(x, y) => self.drag_to((x, y)),
            EditEvent::DragEnd => self.end_drag(),
            EditEvent::DragCancel => self.cancel_drag(),
            EditEvent::PanelGrip(at) => {
                self.session.pane.edit.focus = Some(Stop::Size);
                self.open_edit_menu(Stop::Size, Some(at), false);
            }
            EditEvent::Menu { item, at } => {
                if let Some(part) = item.and_then(|id| self.part_of(&id)) {
                    self.session.pane.edit.focus = Some(Stop::Item(part.clone()));
                    self.open_edit_menu(Stop::Item(part), Some(at), false);
                }
            }
            EditEvent::WouldChange => self.say_no_values(),
        }
        // What the pointer focuses, the keys are on.
        if !self.view_has_focus(View::Pane) && self.overlays.pane_menu().is_none() {
            self.effect(Effects::focus_as_input(super::controls_id()));
        }
    }

    /// The item that the canvas names `id`.
    fn part_of(&self, id: &UiId) -> Option<PanelPart> {
        match self.session.pane.edit_stop_of(id)? {
            Stop::Item(part) => Some(part),
            Stop::Size => None,
        }
    }

    /// Says once, while MIDI learn is on, that a click in Edit arms nothing.
    pub(super) fn say_no_learn(&mut self) {
        if self.session.learn.is_on() && !std::mem::replace(&mut self.session.pane.edit.said_learn, true) {
            self.alerts.announce(NO_LEARN);
        }
    }

    /// A click on an item, or on an empty place.
    fn edit_click(&mut self, item: Option<&UiId>, add: bool) {
        self.say_no_learn();
        match item.and_then(|id| self.part_of(id)) {
            Some(part) if add => {
                self.session.pane.edit.focus = Some(Stop::Item(part.clone()));
                self.toggle_selected(&part);
            }
            Some(part) => self.select_alone(part),
            None => {
                self.session.pane.edit.focus = None;
                // Shift keeps what is selected, as it adds to it.
                if !add {
                    self.clear_selected();
                }
                self.hint_at_the_pane();
            }
        }
    }
}
