//! The lists of a widget in the inspector: what it is shown as, and its
//! controller slot (panels.md, Edit, The inspector in Edit).

#![expect(
    clippy::disallowed_methods,
    reason = "edge: reads names saved in a patch, a clipboard, or an undo step (ADR-0080)"
)]

use super::Message;
use super::inspect::Row;
use super::menu::kind_words;
use crate::App;
use kudelma_patch::arrange::{Change, PanelPart};
use kudelma_patch::data::name::shown;
use kudelma_ui_core::UiId;
use serde::Serialize;

/// How many controller slots there are.
const SLOTS: i64 = 16;

/// A row with a list to pick from.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ChoiceRow {
    /// Which row it is.
    pub row: Row,
    /// What it is called: "Show as".
    pub label: &'static str,
    /// What there is to pick.
    pub options: Vec<String>,
    /// Which of them it is.
    pub chosen: Option<usize>,
}

impl ChoiceRow {
    /// The choices that a screen reader's next and previous go to.
    pub(crate) fn beside(&self) -> (Option<usize>, Option<usize>) {
        let Some(chosen) = self.chosen else {
            return (None, None);
        };
        let next = Some(chosen + 1).filter(|next| *next < self.options.len());
        (next, chosen.checked_sub(1))
    }
}

impl App {
    /// The row of what the widget `part` is shown as, where there is more
    /// than one choice.
    pub(super) fn kind_row(&self, part: &PanelPart) -> Option<ChoiceRow> {
        let item = self.session.pane.edit.item(part)?;
        let options = item.kinds.iter().map(|kind| kind_words(*kind).0.to_string());
        (!item.kinds.is_empty()).then(|| ChoiceRow {
            row: Row::ShowAs,
            label: Row::ShowAs.label(),
            options: options.collect(),
            chosen: item.kinds.iter().position(|kind| Some(*kind) == item.kind),
        })
    }

    /// The row of the controller slots. Each slot that another widget is
    /// fixed to names it.
    pub(super) fn slot_row(&self, part: &PanelPart) -> Option<ChoiceRow> {
        let PanelPart::Widget(name) = part else { return None };
        if !self.has_slot(name) {
            return None;
        }
        let edit = &self.session.pane.edit;
        let slot = |slot: i64| {
            let mut others = edit.items.iter().filter(|item| item.part != *part);
            match others.find(|item| item.slot == Some(slot)) {
                Some(other) => format!("{slot} ({})", shown(&other.name)),
                None => slot.to_string(),
            }
        };
        let now = edit.item(part)?.slot;
        Some(ChoiceRow {
            row: Row::Slot,
            label: Row::Slot.label(),
            options: std::iter::once("Auto".to_string())
                .chain((1..=SLOTS).map(slot))
                .collect(),
            chosen: usize::try_from(now.unwrap_or_default()).ok(),
        })
    }

    /// True when the widget of the item `name` can be fixed to a controller
    /// slot: it is on the front panel, and MIDI can be learned to what it
    /// controls.
    pub(super) fn has_slot(&self, name: &str) -> bool {
        let session = &self.session;
        let level = &session.level;
        let spec = || {
            let mut items = session.hierarchy.surface_items(level).iter();
            let item = items.find(|item| item.name == name)?;
            let (module, param) = session.hierarchy.resolve_exposed(level, item)?;
            let node = session.controller.graph().node(module)?;
            node.descriptor.params.get(node.descriptor.param_index(&param)?)
        };
        level.is_root() && spec().is_some_and(crate::controls::can_learn)
    }

    /// The message for a choice in the list `id`, when it is one of the
    /// item's.
    pub(crate) fn item_chose(&self, id: &UiId, index: usize) -> Option<crate::Message> {
        let row = self.item_rows()?.row_at(id)?;
        Some(crate::Message::PanelEdit(Message::Chose(row, index)))
    }

    /// Takes the choice `index` in the list of `row`, after what is typed in
    /// another row.
    pub(super) fn edit_chose(&mut self, row: Row, index: usize) {
        self.commit_field(false);
        // As it is called now.
        let Some(part @ PanelPart::Widget(name)) = &self.field_part() else {
            return;
        };
        match row {
            Row::ShowAs => {
                let item = self.session.pane.edit.item(part);
                if let Some(kind) = item.and_then(|item| item.kinds.get(index)).copied() {
                    self.show_as(part, name, kind);
                }
            }
            Row::Slot if self.has_slot(name) => self.fix_to_slot(part, name, index),
            _ => {}
        }
    }

    /// Fixes the widget `part` to the slot `index`, or with 0 to none.
    fn fix_to_slot(&mut self, part: &PanelPart, name: &str, index: usize) {
        let Ok(index) = u8::try_from(index) else { return };
        let slot = Some(index).filter(|slot| *slot != 0);
        let edit = &self.session.pane.edit;
        let mut others = edit.items.iter().filter(|item| item.part != *part);
        let was = slot.and_then(|slot| others.find(|item| item.slot == Some(i64::from(slot))));
        let called = self.parts_called(std::slice::from_ref(part));
        let said = was.map_or(String::new(), |was| {
            format!("Slot {index} moved from {} to {called}.", shown(&was.name))
        });
        let step = format!("change controller slot of {called}");
        self.change_panel(step, &[], &Change::Slot(name.to_string(), slot), |_, _| said);
    }
}
