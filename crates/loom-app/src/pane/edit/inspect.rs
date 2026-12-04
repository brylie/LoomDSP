//! What the inspector shows of the items selected in the pane (panels.md,
//! Edit, The inspector in Edit).

use super::{Message, Stop};
use crate::App;
use crate::inspector::Inspector;
use crate::matrix::Tab;
use crate::outline::count;
use loom_patch::arrange::{Change, PanelPart};
use loom_ui::{Effects, FieldEvent};
use loom_ui_core::UiId;
use serde::Serialize;

/// The step that a label's new text is.
const EDIT_LABEL: &str = "edit label";
/// The step that a frame's new title is.
const RENAME_FRAME: &str = "rename frame";

/// What happened to the field of a label's text, or of a frame's title.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Field {
    /// Its text changed.
    Edited(String),
    /// Enter.
    Committed,
    /// Escape.
    Dropped,
    /// A screen reader set its text.
    Set(String),
}

/// The text being typed in the field of a label or a frame.
#[derive(Debug, Clone)]
pub(crate) struct Draft {
    /// The item.
    pub(super) part: PanelPart,
    /// What is typed.
    text: String,
    /// Why a save refused it.
    error: Option<String>,
}

/// What the inspector shows of one item of the panel.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ItemRows {
    /// Its heading: "Panel item: Filter (frame)".
    pub heading: String,
    /// What a widget is exposed as: "Exposed as Cutoff".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<String>,
    /// Its one field, for a label and for a frame.
    pub field: Option<FieldRow>,
    /// The key of the item's rows in a UI ID, made from what holds it.
    #[serde(skip)]
    pub key: String,
}

/// The field of a label's text, or of a frame's title.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FieldRow {
    /// What it is called: "Text" or "Title".
    pub label: &'static str,
    /// What it holds, as typed.
    pub text: String,
    /// Why its text is refused, after a save that it stopped.
    pub error: Option<String>,
}

impl ItemRows {
    /// The UI ID of its field.
    pub(crate) fn field_id(&self) -> UiId {
        crate::inspector::panel::inspector_id()
            .with(self.key.as_str())
            .with("text")
    }
}

/// The key of `part`'s rows in a UI ID.
fn rows_key(part: &PanelPart) -> String {
    match part {
        PanelPart::Widget(name) => format!("exposed-{name}"),
        PanelPart::Label(key) => format!("label-{}", key.number()),
        PanelPart::Frame(key) => format!("frame-{}", key.number()),
    }
}

impl App {
    /// The inspector's content, while something is selected in the pane.
    pub(crate) fn pane_inspector(&self) -> Option<Inspector> {
        if !self.panel_edited() {
            return None;
        }
        let edit = &self.session.pane.edit;
        let mut selected = edit.selected.iter();
        let (Some(part), None) = (selected.next(), selected.next()) else {
            let many = edit.selected.len();
            return (many > 0).then(|| Inspector::PanelItems(format!("Panel: {} selected", count(many, "item"))));
        };
        let item = edit.item(part)?;
        let heading = if item.name.is_empty() {
            "Panel item: frame, no title".to_string()
        } else {
            format!("Panel item: {} ({})", item.name, item.word)
        };
        let label = match part {
            PanelPart::Widget(_) => None,
            PanelPart::Label(_) => Some("Text"),
            PanelPart::Frame(_) => Some("Title"),
        };
        let line = match part {
            PanelPart::Widget(name) => Some(format!("Exposed as {name}")),
            PanelPart::Label(_) | PanelPart::Frame(_) => None,
        };
        let draft = edit.draft.as_ref().filter(|draft| draft.part == *part);
        let field = label.map(|label| FieldRow {
            label,
            text: draft.map_or_else(|| item.name.clone(), |draft| draft.text.clone()),
            error: draft.and_then(|draft| draft.error.clone()),
        });
        Some(Inspector::PanelItem(ItemRows {
            heading,
            line,
            field,
            key: rows_key(part),
        }))
    }

    /// The one item whose field the inspector shows.
    fn field_part(&self) -> Option<PanelPart> {
        let mut selected = self.session.pane.edit.selected.iter();
        match (selected.next(), selected.next()) {
            (Some(part), None) => Some(part.clone()),
            _ => None,
        }
    }

    /// The message for an event on the field `id`, when it is the item's.
    pub(crate) fn item_field(&self, id: &UiId, event: &FieldEvent) -> Option<crate::Message> {
        let Some(Inspector::PanelItem(rows)) = self.pane_inspector() else {
            return None;
        };
        if *id != rows.field_id() {
            return None;
        }
        let field = match event {
            FieldEvent::Edited(text) => Field::Edited(text.clone()),
            FieldEvent::Committed(_) => Field::Committed,
            _ => return None,
        };
        Some(crate::Message::PanelEdit(Message::Field(field)))
    }

    /// The message for Escape on the item's field.
    pub(crate) fn item_field_escape(&self, id: &UiId) -> Option<crate::Message> {
        let Some(Inspector::PanelItem(rows)) = self.pane_inspector() else {
            return None;
        };
        (*id == rows.field_id()).then_some(crate::Message::PanelEdit(Message::Field(Field::Dropped)))
    }

    /// Carries out what happened to the item's field.
    pub(super) fn edit_field(&mut self, field: Field) {
        let part = self.field_part();
        let typed = |part, text| Draft {
            part,
            text,
            error: None,
        };
        match field {
            Field::Edited(text) => self.session.pane.edit.draft = part.map(|part| typed(part, text)),
            Field::Set(text) => {
                self.session.pane.edit.draft = part.map(|part| typed(part, text));
                self.commit_field();
            }
            Field::Dropped => {
                self.session.pane.edit.draft = None;
                self.focus_edit(part.map(Stop::Item));
            }
            Field::Committed => {
                if self.commit_field() {
                    self.focus_edit(part.map(Stop::Item));
                }
            }
        }
    }

    /// Takes the text that is being typed. False when it is refused.
    fn commit_field(&mut self) -> bool {
        let Some(Draft { part, text, .. }) = self.session.pane.edit.draft.take() else {
            return true;
        };
        let had_title = self
            .session
            .pane
            .edit
            .item(&part)
            .is_some_and(|item| !item.name.is_empty());
        let (step, change) = match part {
            PanelPart::Widget(_) => return true,
            PanelPart::Label(key) => (EDIT_LABEL, Change::Text(key, text)),
            PanelPart::Frame(key) => (RENAME_FRAME, Change::Title(key, text)),
        };
        let gone = had_title && matches!(&change, Change::Title(_, title) if title.trim().is_empty());
        let said = if gone { "Title removed" } else { "" };
        self.change_panel(step.to_string(), &[], &change, |_, _| said.to_string())
            .is_some()
    }

    /// Takes a text that is still typed when its field is gone.
    pub(super) fn settle_field(&mut self) {
        let shown = self.field_part();
        let typed = self.session.pane.edit.draft.as_ref().map(|draft| &draft.part);
        if typed.is_some() && typed != shown.as_ref() {
            self.commit_field();
        }
    }

    /// Takes the text as the focus leaves its field. An overlay or a
    /// question that takes the focus is not leaving it (files.md, Text still
    /// being typed).
    pub(crate) fn item_field_focus_moved(&mut self, focus: Option<&UiId>) {
        if self.session.pane.edit.draft.is_some()
            && !self.focus_went_into_an_overlay()
            && focus != self.item_field_id().as_ref()
        {
            self.commit_field();
        }
    }

    /// The field of the one item selected, where the inspector shows it.
    pub(crate) fn item_field_id(&self) -> Option<UiId> {
        match self.pane_inspector() {
            Some(Inspector::PanelItem(rows)) if rows.field.is_some() && self.right_tab == Tab::Inspector => {
                Some(rows.field_id())
            }
            _ => None,
        }
    }

    /// Takes the text before a save, as Enter would. A label whose text is
    /// refused keeps it, and its field says why.
    pub(crate) fn commit_item_draft(&mut self) -> Result<(), crate::drafts::Refused> {
        let field = self.item_field_id();
        let Some(draft) = &mut self.session.pane.edit.draft else {
            return Ok(());
        };
        if matches!(draft.part, PanelPart::Label(_)) && draft.text.trim().is_empty() {
            let reason = "A label needs text.".to_string();
            draft.error = Some(reason.clone());
            return Err(crate::drafts::Refused {
                field,
                label: "Text".to_string(),
                reason,
            });
        }
        self.commit_field();
        Ok(())
    }

    /// Takes a text that is still typed, as Edit ends and before Undo and
    /// Redo. False when it is refused.
    pub(crate) fn end_field(&mut self) -> bool {
        self.commit_field()
    }

    /// The step that the text being typed becomes, when it is not the text
    /// its item has.
    pub(crate) fn item_draft_step(&self) -> Option<&'static str> {
        let edit = &self.session.pane.edit;
        let draft = edit.draft.as_ref()?;
        let same = edit.item(&draft.part).is_none_or(|item| item.name == draft.text.trim());
        match draft.part {
            _ if same => None,
            PanelPart::Widget(_) => None,
            PanelPart::Label(_) => Some(EDIT_LABEL),
            PanelPart::Frame(_) => Some(RENAME_FRAME),
        }
    }

    /// Enter on an item, Edit text…, and Rename…: its first field.
    pub(super) fn edit_text_of(&mut self, part: &PanelPart) {
        self.select_alone(part.clone());
        if matches!(part, PanelPart::Widget(_)) {
            let called = self.parts_called(std::slice::from_ref(part));
            self.alerts.announce(format!("Nothing to type for {called}"));
        } else {
            self.go_to_field(part);
        }
    }

    /// Gives the keys to the field of `part`, the one item selected, with its
    /// text selected, in the Inspector tab.
    pub(super) fn go_to_field(&mut self, part: &PanelPart) {
        self.right_tab = Tab::Inspector;
        self.session.outline.close_jump();
        self.session.outline.active = false;
        let field = crate::inspector::panel::inspector_id()
            .with(rows_key(part).as_str())
            .with("text");
        self.effect(Effects::focus_and_select_all(field));
    }
}
