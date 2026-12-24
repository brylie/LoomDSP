//! What the inspector shows of the items selected in the pane, and the text
//! that is typed there (panels.md, Edit, The inspector in Edit).

use super::choices::ChoiceRow;
use super::{Message, Stop};
use crate::App;
use crate::inspector::Inspector;
use crate::matrix::Tab;
use crate::outline::count;
use kudelma_patch::arrange::{Change, PanelPart, caption_for};
use kudelma_patch::data::name::shown;
use kudelma_patch::{Hierarchy, clean_name};
use kudelma_ui::{Effects, FieldEvent};
use kudelma_ui_core::UiId;
use serde::Serialize;

/// The step that a label's new text is.
const EDIT_LABEL: &str = "edit label";
/// The step that a frame's new title is.
const RENAME_FRAME: &str = "rename frame";
/// What the Name row says of a name, as hover text.
const NAME_HINT: &str =
    "A name is what other levels and files call this control. It also shows as the caption while the caption is empty.";

/// A row of an item in the inspector.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Row {
    /// What a label says.
    Text,
    /// What a frame is called.
    Title,
    /// What a widget is called on this panel.
    Caption,
    /// The kind of widget.
    ShowAs,
    /// The low end of a widget's narrower range.
    Low,
    /// The high end of it.
    High,
    /// The controller slot of a widget of the front panel.
    Slot,
    /// What a widget is exposed as.
    Name,
}

impl Row {
    /// What it is called.
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Text => "Text",
            Self::Title => "Title",
            Self::Caption => "Caption",
            Self::ShowAs => "Show as",
            Self::Low => "Low",
            Self::High => "High",
            Self::Slot => "Controller slot",
            Self::Name => "Name",
        }
    }

    /// The first row of `part`.
    pub(super) fn first(part: &PanelPart) -> Self {
        match part {
            PanelPart::Widget(_) => Self::Caption,
            PanelPart::Label(_) => Self::Text,
            PanelPart::Frame(_) => Self::Title,
        }
    }

    /// Its key in a UI ID.
    pub(crate) fn key(self) -> &'static str {
        match self {
            Self::Text | Self::Title => "text",
            Self::Caption => "caption",
            Self::ShowAs => "show_as",
            Self::Low => "low",
            Self::High => "high",
            Self::Slot => "slot",
            Self::Name => "name",
        }
    }
}

/// What happened to the field of a row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Field {
    /// Its text changed.
    Edited(String),
    /// Enter.
    Committed,
    /// Escape.
    Dropped,
    /// A screen reader set the text of this row of `part`. It goes to
    /// `part`, though the selection moved before it arrived.
    Set {
        /// The item whose field the screen reader acted on.
        part: PanelPart,
        /// The text it set.
        text: String,
    },
}

/// What is typed, and in which row.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Typed {
    /// The text of a row with a draft of its own.
    One(Row, String),
    /// The texts of Low and High. An end that is not typed in is `None`:
    /// it shows, and is taken as, what the item has when the range is taken.
    Ends {
        /// Low's.
        low: Option<String>,
        /// High's.
        high: Option<String>,
    },
}

impl Typed {
    /// The text of the one row.
    fn one(&self) -> String {
        match self {
            Self::One(_, text) => text.clone(),
            Self::Ends { .. } => String::new(),
        }
    }

    /// The text of `row`, when it is this that is typed.
    fn of(&self, row: Row) -> Option<&str> {
        match (self, row) {
            (Self::One(of, text), _) => (*of == row).then_some(text),
            (Self::Ends { low, .. }, Row::Low) => low.as_deref(),
            (Self::Ends { high, .. }, Row::High) => high.as_deref(),
            (Self::Ends { .. }, _) => None,
        }
    }

    /// True when `row` is in this draft, typed in or not, as Low and High
    /// share one.
    fn holds(&self, row: Row) -> bool {
        match self {
            Self::One(of, _) => *of == row,
            Self::Ends { .. } => matches!(row, Row::Low | Row::High),
        }
    }
}

/// A text that is refused.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Refusal {
    /// The rows to put right, the first one first.
    rows: &'static [Row],
    /// Why, as the row says it.
    reason: String,
    /// What the line says when the row is left.
    left: String,
}

/// The text being typed in a row of an item.
#[derive(Debug, Clone)]
pub(crate) struct Draft {
    /// The item.
    pub(super) part: PanelPart,
    /// What is typed.
    typed: Typed,
    /// Why Enter, or a save, refused it, and in which rows.
    refused: Option<(&'static [Row], String)>,
}

/// What the inspector shows of one item of the panel.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ItemRows {
    /// Its heading: "Panel item: Filter (frame)".
    pub heading: String,
    /// The item, which a screen reader's text names.
    #[serde(skip)]
    pub part: PanelPart,
    /// Its rows, in order.
    pub rows: Vec<ItemRow>,
    /// The key of the item's rows in a UI ID. It never changes with the
    /// item's name or its place.
    #[serde(skip)]
    pub key: String,
}

/// A row of an item.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum ItemRow {
    /// A row that a text is typed in.
    Field(FieldRow),
    /// A row with a list to pick from.
    Choice(ChoiceRow),
}

impl ItemRow {
    /// Which row it is.
    pub(crate) fn row(&self) -> Row {
        match self {
            Self::Field(field) => field.row,
            Self::Choice(choice) => choice.row,
        }
    }
}

/// A row that a text is typed in.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FieldRow {
    /// Which row it is.
    pub row: Row,
    /// What it is called: "Text", "Title", or "Low".
    pub label: &'static str,
    /// What it holds, as typed.
    pub text: String,
    /// What an empty field stands for.
    pub hint: String,
    /// What a screen reader hears of it, where it has more to say.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub about: Option<String>,
    /// Its hover text.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hover: Option<&'static str>,
    /// Why its text is refused, while the reason shows.
    pub error: Option<String>,
}

impl ItemRows {
    /// The UI ID of the field or the list of `row`.
    pub(crate) fn row_id(&self, row: Row) -> UiId {
        row_id(&self.key, row)
    }

    /// The row whose field or list is `id`.
    pub(crate) fn row_at(&self, id: &UiId) -> Option<Row> {
        let mut rows = self.rows.iter().map(ItemRow::row);
        rows.find(|row| self.row_id(*row) == *id)
    }

    /// The rows that a text is typed in.
    pub(crate) fn fields(&self) -> impl Iterator<Item = &FieldRow> {
        fields(&self.rows)
    }
}

/// The rows of `rows` that a text is typed in.
fn fields(rows: &[ItemRow]) -> impl Iterator<Item = &FieldRow> {
    rows.iter().filter_map(|row| match row {
        ItemRow::Field(field) => Some(field),
        ItemRow::Choice(_) => None,
    })
}

/// The UI ID of the field or the list of `row`, in the rows called `key`.
fn row_id(key: &str, row: Row) -> UiId {
    crate::inspector::panel::inspector_id().with(key).with(row.key())
}

impl super::Edit {
    /// The key of the rows of `part` in a UI ID. A widget's is a number it
    /// keeps when it is renamed, so a rename leaves the focus in its rows.
    pub(super) fn rows_key(&self, part: &PanelPart) -> Option<String> {
        Some(match part {
            PanelPart::Widget(_) => format!("exposed-{}", self.item(part)?.row),
            PanelPart::Label(key) => format!("label-{}", key.number()),
            PanelPart::Frame(key) => format!("frame-{}", key.number()),
        })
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
        let mut rows = self.rows_of(part);
        if let Some(draft) = edit.draft.as_ref().filter(|draft| draft.part == *part) {
            for row in &mut rows {
                let ItemRow::Field(field) = row else { continue };
                if !draft.typed.holds(field.row) {
                    continue;
                }
                // An end not typed in shows what the item has now.
                if let Some(text) = draft.typed.of(field.row) {
                    field.text = text.to_string();
                }
                let refused = draft.refused.as_ref().filter(|(rows, _)| rows.contains(&field.row));
                field.error = refused.map(|(_, reason)| reason.clone());
            }
        }
        Some(Inspector::PanelItem(ItemRows {
            heading,
            part: part.clone(),
            rows,
            key: edit.rows_key(part)?,
        }))
    }

    /// The rows of `part`, with what it has.
    fn rows_of(&self, part: &PanelPart) -> Vec<ItemRow> {
        let field = |row: Row, text: &str| FieldRow {
            row,
            label: row.label(),
            text: text.to_string(),
            hint: String::new(),
            about: None,
            hover: None,
            error: None,
        };
        let edit = &self.session.pane.edit;
        let text = edit.item(part).map_or("", |item| item.name.as_str());
        let name = match part {
            PanelPart::Widget(name) => name,
            PanelPart::Label(_) => return vec![ItemRow::Field(field(Row::Text, text))],
            PanelPart::Frame(_) => return vec![ItemRow::Field(field(Row::Title, text))],
        };
        let mut rows = vec![ItemRow::Field(FieldRow {
            hint: name.clone(),
            ..field(Row::Caption, &self.caption_of(name))
        })];
        rows.extend(self.kind_row(part).map(ItemRow::Choice));
        if let Some(range) = self.widget_range(name) {
            let about = range.about(name);
            let ends = [
                (Row::Low, &range.low, &range.low_hint),
                (Row::High, &range.high, &range.high_hint),
            ];
            rows.extend(ends.map(|(row, text, hint)| {
                ItemRow::Field(FieldRow {
                    hint: hint.clone(),
                    about: Some(about.clone()),
                    ..field(row, text)
                })
            }));
        }
        rows.extend(self.slot_row(part).map(ItemRow::Choice));
        if !self.is_member_control(name) {
            rows.push(ItemRow::Field(FieldRow {
                hover: Some(NAME_HINT),
                ..field(Row::Name, name)
            }));
        }
        rows
    }

    /// The caption of the widget of the item `name`. Empty where it has none,
    /// or one that is its name.
    fn caption_of(&self, name: &str) -> String {
        let session = &self.session;
        let panel = session.hierarchy.panel_at(&session.level);
        let caption = panel.and_then(|panel| panel.widget(name)?.caption.clone());
        caption.filter(|caption| caption != name).unwrap_or_default()
    }

    /// True for the Member control of a select, which has no range and whose
    /// name is the mode's.
    fn is_member_control(&self, name: &str) -> bool {
        let session = &self.session;
        let mut items = session.hierarchy.surface_items(&session.level).iter();
        !session.level.is_root() && items.any(|item| item.name == name && Hierarchy::is_member_entry(item))
    }

    /// The one item whose rows the inspector shows.
    pub(super) fn field_part(&self) -> Option<PanelPart> {
        let mut selected = self.session.pane.edit.selected.iter();
        match (selected.next(), selected.next()) {
            (Some(part), None) => Some(part.clone()),
            _ => None,
        }
    }

    /// The rows of the one item selected.
    pub(super) fn item_rows(&self) -> Option<ItemRows> {
        match self.pane_inspector() {
            Some(Inspector::PanelItem(rows)) => Some(rows),
            _ => None,
        }
    }

    /// The message for an event on the field `id`, when it is one of the
    /// item's.
    pub(crate) fn item_field(&self, id: &UiId, event: &FieldEvent) -> Option<crate::Message> {
        let row = self.item_rows()?.row_at(id)?;
        let field = match event {
            FieldEvent::Edited(text) => Field::Edited(text.clone()),
            FieldEvent::Committed(_) => Field::Committed,
            _ => return None,
        };
        Some(crate::Message::PanelEdit(Message::Field(row, field)))
    }

    /// The message for Escape on one of the item's fields or lists.
    pub(crate) fn item_field_escape(&self, id: &UiId) -> Option<crate::Message> {
        let row = self.item_rows()?.row_at(id)?;
        Some(crate::Message::PanelEdit(Message::Field(row, Field::Dropped)))
    }

    /// Carries out what happened to the field of `row`.
    pub(super) fn edit_field(&mut self, row: Row, field: Field) {
        match field {
            Field::Edited(text) => self.type_in(row, text),
            Field::Set { part, text } => self.set_field(&part, row, text),
            Field::Dropped => {
                self.session.pane.edit.draft = None;
                self.focus_edit(self.field_part().map(Stop::Item));
            }
            Field::Committed => {
                if self.commit_field(true) {
                    // The item as it is called now.
                    self.focus_edit(self.field_part().map(Stop::Item));
                }
            }
        }
    }

    /// Takes `text` in the field of `row` of `part`, as a screen reader set
    /// it. Where `part` is no longer the one selected, the player has not
    /// left the field they are in, so what is typed there is set aside, not
    /// taken, and comes back as it was, a refused text with its reason.
    /// `part` is selected only while its text is taken. A refused text then
    /// goes, and the line says why. A new name carries to the selection put
    /// back. For a `part` that is gone, nothing happens.
    fn set_field(&mut self, part: &PanelPart, row: Row, text: String) {
        if self.session.pane.edit.item(part).is_none() {
            return;
        }
        if self.field_part().as_ref() == Some(part) {
            self.type_in(row, text);
            self.commit_field(true);
            return;
        }
        let aside = self.session.pane.edit.draft.take();
        let selected = std::mem::take(&mut self.session.pane.edit.selected);
        self.session.pane.edit.selected = [part.clone()].into_iter().collect();
        self.type_in(row, text);
        self.commit_field(false);
        self.session.pane.edit.draft = aside;
        let now = std::mem::replace(&mut self.session.pane.edit.selected, selected);
        // The rename moved only the selection it saw, the one item.
        if let (PanelPart::Widget(from), Some(PanelPart::Widget(to))) = (part, now.first())
            && from != to
        {
            self.session.pane.edit.follow_rename(from, to);
        }
    }

    /// Keeps what is typed in `row`. What is typed in another row is taken
    /// first.
    fn type_in(&mut self, row: Row, text: String) {
        let Some(rows) = self.item_rows() else { return };
        let field = |row: Row| rows.fields().find(|field| field.row == row);
        if field(row).is_none() {
            return;
        }
        let draft = self.session.pane.edit.draft.as_ref();
        if draft.is_some_and(|draft| !draft.typed.holds(row)) {
            self.commit_field(false);
        }
        // The other end keeps what is typed in it. One not typed in is read
        // when the range is taken, so a change in between is not undone.
        let draft = self.session.pane.edit.draft.as_ref();
        let other = |row: Row| draft.and_then(|draft| draft.typed.of(row)).map(str::to_string);
        let typed = match row {
            Row::Low => Typed::Ends {
                low: Some(text),
                high: other(Row::High),
            },
            Row::High => Typed::Ends {
                low: other(Row::Low),
                high: Some(text),
            },
            _ => Typed::One(row, text),
        };
        let part = self.field_part();
        self.session.pane.edit.draft = part.map(|part| Draft {
            part,
            typed,
            refused: None,
        });
    }

    /// Takes the text that is being typed. False when it is refused: then a
    /// widget's text stays with its reason where `keep` is set, as on Enter,
    /// and otherwise it goes, and the line says why.
    pub(super) fn commit_field(&mut self, keep: bool) -> bool {
        let Some(draft) = self.session.pane.edit.draft.take() else {
            return true;
        };
        // What is gone has nothing to take.
        if self.session.pane.edit.item(&draft.part).is_none() || !self.is_typed(&draft) {
            return true;
        }
        let Err(refusal) = self.take_text(&draft) else {
            return true;
        };
        if keep && matches!(draft.part, PanelPart::Widget(_)) {
            self.session.pane.edit.draft = Some(Draft {
                refused: Some((refusal.rows, refusal.reason)),
                ..draft
            });
        } else {
            self.alerts.warn(refusal.left);
        }
        false
    }

    /// True when `draft` is not what its item has already.
    fn is_typed(&self, draft: &Draft) -> bool {
        fields(&self.rows_of(&draft.part)).any(|field| {
            let has = field.text.as_str();
            draft
                .typed
                .of(field.row)
                .is_some_and(|text| match (field.row, &draft.part) {
                    // A name from a file can have spaces at its ends.
                    (Row::Name, _) => text != has,
                    // A caption is stored as `caption_for` cleans it.
                    (Row::Caption, PanelPart::Widget(name)) => caption_for(name, text).unwrap_or_default() != has,
                    _ => text.trim() != has,
                })
        })
    }

    /// Makes `draft` a step of Undo.
    fn take_text(&mut self, draft: &Draft) -> Result<(), Refusal> {
        let name = match &draft.part {
            PanelPart::Widget(name) => name,
            PanelPart::Label(key) => return self.take_mark(Change::Text(*key, draft.typed.one())),
            PanelPart::Frame(key) => return self.take_mark(Change::Title(*key, draft.typed.one())),
        };
        match &draft.typed {
            Typed::Ends { low, high } => self.take_range(name, low.as_deref(), high.as_deref()).map_err(|error| {
                let left = format!("{} {}", error.sentence(), self.range_stays(name));
                let reason = error.to_string();
                Refusal {
                    rows: error.rows(),
                    reason,
                    left,
                }
            }),
            Typed::One(Row::Name, text) => self.rename_widget(name, text).map_err(|refusal| Refusal {
                rows: &[Row::Name],
                reason: refusal.to_string(),
                left: refusal.to_string(),
            }),
            Typed::One(_, text) => {
                let step = format!("change caption of {}", shown(name));
                let change = Change::Caption(name.clone(), text.clone());
                self.change_panel(step, &[], &change, |_, _| String::new());
                Ok(())
            }
        }
    }

    /// Gives a label its text, or a frame its title.
    fn take_mark(&mut self, change: Change) -> Result<(), Refusal> {
        let step = match &change {
            Change::Title(..) => RENAME_FRAME,
            _ => EDIT_LABEL,
        };
        let gone = matches!(&change, Change::Title(_, title) if clean_name(title).is_empty());
        let said = if gone { "Title removed" } else { "" };
        let made = self.try_change_panel(step.to_string(), &[], &change, |_, _| said.to_string());
        made.map(drop).map_err(|refusal| Refusal {
            rows: &[Row::Text],
            reason: refusal.to_string(),
            left: refusal.to_string(),
        })
    }

    /// Takes a text that is still typed when its field is gone.
    pub(super) fn settle_field(&mut self) {
        let shown = self.field_part();
        let typed = self.session.pane.edit.draft.as_ref().map(|draft| &draft.part);
        if typed.is_some() && typed != shown.as_ref() {
            self.commit_field(false);
        }
    }

    /// Takes the text as the focus leaves its field. An overlay or a
    /// question that takes the focus is not leaving it (files.md, Text still
    /// being typed), and Low and High are left together.
    pub(crate) fn item_field_focus_moved(&mut self, focus: Option<&UiId>) {
        if self.session.pane.edit.draft.is_some()
            && !self.focus_went_into_an_overlay()
            && !focus.is_some_and(|focus| self.draft_fields().contains(focus))
        {
            self.commit_field(false);
        }
    }

    /// The fields that what is typed is in, where the inspector shows them.
    fn draft_fields(&self) -> Vec<UiId> {
        let Some(rows) = self.item_rows().filter(|_| self.right_tab == Tab::Inspector) else {
            return Vec::new();
        };
        let edit = &self.session.pane.edit;
        let Some(draft) = edit
            .draft
            .as_ref()
            .filter(|draft| self.field_part().as_ref() == Some(&draft.part))
        else {
            return Vec::new();
        };
        let typed = rows.fields().filter(|field| draft.typed.holds(field.row));
        typed.map(|field| rows.row_id(field.row)).collect()
    }

    /// Takes the text before a save, as Enter would. One that is refused
    /// stays, and its field says why.
    pub(crate) fn commit_item_draft(&mut self) -> Result<(), crate::drafts::Refused> {
        let fields = self.draft_fields();
        let Some(draft) = &mut self.session.pane.edit.draft else {
            return Ok(());
        };
        let empty = |typed: &Typed| matches!(typed, Typed::One(Row::Text, text) if clean_name(text).is_empty());
        if empty(&draft.typed) {
            draft.refused = Some((&[Row::Text], "A label needs text.".to_string()));
        } else if self.commit_field(true) {
            return Ok(());
        }
        let refused = self
            .session
            .pane
            .edit
            .draft
            .as_ref()
            .and_then(|draft| draft.refused.clone());
        let (rows, reason) = refused.unwrap_or((&[Row::Text], String::new()));
        let row = rows[0];
        Err(crate::drafts::Refused {
            field: fields
                .iter()
                .find(|id| id.keys().last() == Some(&row.key().into()))
                .cloned(),
            label: row.label().to_string(),
            reason,
        })
    }

    /// Takes a text that is still typed, as Edit ends and before Undo and
    /// Redo. False when it is refused.
    pub(crate) fn end_field(&mut self) -> bool {
        self.commit_field(false)
    }

    /// The step that the text being typed becomes, when it is not the text
    /// its item has.
    pub(crate) fn item_draft_step(&self) -> Option<String> {
        let draft = self.session.pane.edit.draft.as_ref()?;
        if !self.is_typed(draft) {
            return None;
        }
        let PanelPart::Widget(name) = &draft.part else {
            let label = matches!(draft.part, PanelPart::Label(_));
            return Some(if label { EDIT_LABEL } else { RENAME_FRAME }.to_string());
        };
        let name = shown(name);
        Some(match &draft.typed {
            Typed::Ends { .. } => format!("change range of {name}"),
            Typed::One(Row::Name, _) => format!("rename {name}"),
            Typed::One(..) => format!("change caption of {name}"),
        })
    }

    /// Enter on an item: its first field.
    pub(super) fn edit_text_of(&mut self, part: &PanelPart) {
        self.select_alone(part.clone());
        self.go_to_field(part);
    }

    /// Gives the keys to the first field of `part`, the one item selected.
    pub(super) fn go_to_field(&mut self, part: &PanelPart) {
        self.go_to_row(part, Row::first(part));
    }

    /// Gives the keys to the `row` of `part`, the one item selected, with the
    /// text of a field selected, in the Inspector tab.
    pub(super) fn go_to_row(&mut self, part: &PanelPart, row: Row) {
        self.open_sidebar();
        self.right_tab = Tab::Inspector;
        self.session.outline.close_jump();
        self.session.outline.active = false;
        if let Some(key) = self.session.pane.edit.rows_key(part) {
            self.effect(Effects::focus_and_select_all(row_id(&key, row)));
        }
    }
}
