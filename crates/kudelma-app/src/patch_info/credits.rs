//! **Credit to** in patch info: one card per credit, with its Name, Work,
//! and Link, and Remove. Spec: `docs/design/patch-metadata.md`, Credit to.
//!
//! One credit at a time has a draft: the one the focus is in. A field
//! commits on Enter, and when the focus leaves it. A cleared Name and a
//! refused Link cannot commit: they stay in the draft, with a warning, while
//! the focus is anywhere in the credit, and go when it leaves. A new credit
//! is only a draft until it has a name, so the patch never holds a credit
//! that names nobody.

use super::Message;
use crate::App;
use crate::drafts::Refused;
use crate::inspector::ids;
use kudelma_patch::metadata::{Credit, link_is_valid, tidy_link};
use kudelma_ui_core::UiId;
use serde::Serialize;

/// Why a credit's Name cannot be empty.
const NEEDS_NAME: &str = "A credit needs a name.";
/// Why a credit's Link is refused.
const LINK_START: &str = "A link starts with https:// or http://.";

/// The three text fields of a credit, in the order they are drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    /// Who the idea came from.
    Name,
    /// The work of theirs it came from.
    Work,
    /// A link to that work.
    Link,
}

impl Field {
    /// Every field, in the order they are drawn.
    pub(crate) const ALL: [Self; 3] = [Self::Name, Self::Work, Self::Link];

    /// The field's key in its UI ID.
    pub(crate) fn key(self) -> &'static str {
        match self {
            Self::Name => "name",
            Self::Work => "work",
            Self::Link => "link",
        }
    }

    /// The field's label.
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Name => "Name",
            Self::Work => "Work",
            Self::Link => "Link",
        }
    }

    /// This field's text in `credit`.
    fn of(self, credit: &mut Credit) -> &mut String {
        match self {
            Self::Name => &mut credit.name,
            Self::Work => &mut credit.work,
            Self::Link => &mut credit.url,
        }
    }
}

/// The credits' cards: `inspector/patch/credit`.
fn cards_id() -> UiId {
    ids::part(&ids::patch(), "credit")
}

/// The card of the credit `key`: `inspector/patch/credit/<key>`.
pub(crate) fn card_id(key: u32) -> UiId {
    cards_id().with(key)
}

/// A text field of the credit `key`: `inspector/patch/credit/<key>/name`.
pub(crate) fn field_id(key: u32, field: Field) -> UiId {
    card_id(key).with(field.key())
}

/// The Remove button of the credit `key`.
pub(crate) fn remove_id(key: u32) -> UiId {
    card_id(key).with("remove")
}

/// The **Add credit** button.
pub(crate) fn add_id() -> UiId {
    ids::part(&ids::patch(), "add_credit")
}

/// What patch info keeps of the credits between messages.
pub(crate) struct State {
    /// A key for each stored credit, in their order. A credit has no
    /// identity in the file, so its card gets one here, and keeps its UI ID
    /// when a credit before it goes or its name changes.
    keys: Vec<u32>,
    /// The key the next new credit gets.
    next: u32,
    /// The credit being typed in.
    draft: Option<Draft>,
}

/// A credit as typed.
struct Draft {
    /// The credit's key.
    key: u32,
    /// Whether it is not in the patch yet.
    new: bool,
    /// Its fields, as typed.
    text: Credit,
    /// Whether the empty Name was refused.
    no_name: bool,
    /// Whether the Link was refused.
    bad_link: bool,
}

impl State {
    /// The cards of a patch with `count` credits, none being typed in.
    pub(crate) fn new(count: usize) -> Self {
        let next = u32::try_from(count).unwrap_or(u32::MAX);
        Self {
            keys: (0..next).collect(),
            next,
            draft: None,
        }
    }
}

/// One credit's card.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Row {
    /// The card's key.
    pub key: u32,
    /// Its heading, as "Credit 1".
    pub heading: String,
    /// Its name for a screen reader, as "Credit 1, Ada Example".
    pub spoken: String,
    /// What Remove is called, as "Remove credit to Ada Example".
    pub remove: String,
    /// The Name, Work, and Link fields, as typed.
    pub fields: [String; 3],
    /// Why each field's text is refused.
    pub errors: [Option<&'static str>; 3],
    /// The credit as it is shown everywhere, once it has a name.
    pub sentence: Option<String>,
}

impl App {
    /// The stored credit with `key`, and its place in the list.
    fn stored_credit(&self, key: u32) -> Option<(usize, &Credit)> {
        let at = self.session.patch_info.credits.keys.iter().position(|k| *k == key)?;
        Some((at, self.session.document.info().credit_to.get(at)?))
    }

    /// The credits' cards: the stored ones, with the text being typed, then
    /// the new one while it is only a draft.
    pub(crate) fn credit_rows(&self) -> Vec<Row> {
        let State { keys, draft, .. } = &self.session.patch_info.credits;
        let stored = keys.iter().copied().zip(&self.session.document.info().credit_to);
        let none = Credit::default();
        let new = draft.iter().filter(|d| d.new).map(|d| (d.key, &none));
        stored
            .chain(new)
            .enumerate()
            .map(|(at, (key, stored))| {
                let number = at + 1;
                let draft = draft.as_ref().filter(|d| d.key == key);
                let text = draft.map_or(stored, |d| &d.text);
                let name = stored.name.trim();
                // A file can hold a credit with no name, or another kind of
                // link: it is kept, and says what is wrong with it.
                let no_name = draft.is_some_and(|d| d.no_name)
                    || (draft.is_none_or(|d| !d.new) && name.is_empty() && text.name.trim().is_empty());
                let bad_link = draft.is_some_and(|d| d.bad_link)
                    || (text.url == stored.url && !text.url.is_empty() && !link_is_valid(&text.url));
                let (spoken, remove) = if name.is_empty() {
                    (
                        format!("Credit {number}, no name yet"),
                        format!("Remove credit {number}"),
                    )
                } else {
                    (format!("Credit {number}, {name}"), format!("Remove credit to {name}"))
                };
                Row {
                    key,
                    heading: format!("Credit {number}"),
                    spoken,
                    remove,
                    fields: [text.name.clone(), text.work.clone(), text.url.clone()],
                    errors: [no_name.then_some(NEEDS_NAME), None, bad_link.then_some(LINK_START)],
                    sentence: (!name.is_empty()).then(|| stored.sentence()),
                }
            })
            .collect()
    }

    /// The credits of the patch's parts, as their sentences, in the order
    /// first found: no repeats, and none that the patch has itself
    /// (patch-metadata.md, Credit for parts).
    pub(crate) fn part_credit_sentences(&self) -> Vec<String> {
        let own = &self.session.document.info().credit_to;
        let mut found: Vec<&Credit> = Vec::new();
        for credit in self.session.hierarchy.part_credits() {
            let named = !credit.name.trim().is_empty();
            if named && !own.iter().chain(found.iter().copied()).any(|c| c.same_as(credit)) {
                found.push(credit);
            }
        }
        found.into_iter().map(Credit::sentence).collect()
    }

    /// The message for an event on a field of a credit.
    pub(crate) fn credit_message(&self, id: &UiId, event: &kudelma_ui::FieldEvent) -> Option<crate::Message> {
        if !id.is_under(&cards_id()) {
            return None;
        }
        let State { keys, draft, .. } = &self.session.patch_info.credits;
        let mut keys = keys.iter().copied().chain(draft.iter().map(|d| d.key));
        let (key, field) = keys.find_map(|key| {
            let field = Field::ALL.into_iter().find(|field| *id == field_id(key, *field))?;
            Some((key, field))
        })?;
        match event {
            kudelma_ui::FieldEvent::Edited(text) => Some(Message::CreditText(key, field, text.clone())),
            kudelma_ui::FieldEvent::Committed(_) => Some(Message::CreditSubmit(key)),
            _ => None,
        }
        .map(crate::Message::PatchInfo)
    }

    /// Text typed in `field` of the credit `key`, or set by a screen reader.
    pub(crate) fn credit_text(&mut self, key: u32, field: Field, text: String) {
        let focused = self.focus.as_ref().is_some_and(|f| f.is_under(&card_id(key)));
        let mine = |draft: &Draft| draft.key == key;
        let other = self.session.patch_info.credits.draft.take_if(|draft| !mine(draft));
        let opened = self.session.patch_info.credits.draft.is_none();
        if opened {
            let Some((_, stored)) = self.stored_credit(key) else {
                self.session.patch_info.credits.draft = other;
                return;
            };
            self.session.patch_info.credits.draft = Some(Draft {
                key,
                new: false,
                text: stored.clone(),
                no_name: false,
                bad_link: false,
            });
        }
        if let Some(draft) = &mut self.session.patch_info.credits.draft {
            *field.of(&mut draft.text) = text;
            match field {
                Field::Name => draft.no_name = false,
                Field::Link => draft.bad_link = false,
                Field::Work => {}
            }
        }
        // A field without focus, as a screen reader's SetValue can reach it,
        // commits at once: no focus will leave it. The credit the focus is
        // in keeps its draft.
        if !focused {
            if opened {
                self.leave_credit();
            } else {
                self.commit_credit();
            }
        }
        if other.is_some() {
            self.session.patch_info.credits.draft = other;
        }
    }

    /// Enter in a field of the credit `key`.
    pub(crate) fn credit_submit(&mut self, key: u32) {
        if self
            .session
            .patch_info
            .credits
            .draft
            .as_ref()
            .is_some_and(|d| d.key == key)
        {
            self.commit_credit();
        }
    }

    /// Puts what is typed in the patch, field by field. An empty Name and a
    /// Link of another kind stay in the draft, refused; text left as the
    /// file has it is kept, whatever it is.
    fn commit_credit(&mut self) {
        let Some(mut draft) = self.session.patch_info.credits.draft.take() else {
            return;
        };
        let place = self.stored_credit(draft.key).map(|(at, credit)| (at, credit.clone()));
        let stored = place
            .as_ref()
            .map_or_else(Credit::default, |(_, credit)| credit.clone());
        let mut next = stored.clone();
        let typed = draft.text.name.trim();
        draft.no_name = typed.is_empty() && (draft.new || !stored.name.trim().is_empty());
        if !typed.is_empty() && draft.text.name != stored.name {
            typed.clone_into(&mut next.name);
        }
        if draft.text.work != stored.work {
            draft.text.work.trim().clone_into(&mut next.work);
        }
        draft.bad_link = false;
        if draft.text.url != stored.url {
            match tidy_link(&draft.text.url) {
                Some(link) => next.url = link,
                None => draft.bad_link = true,
            }
        }
        // The fields that passed show what they hold now.
        if !draft.no_name {
            draft.text.name.clone_from(&next.name);
        }
        draft.text.work.clone_from(&next.work);
        if !draft.bad_link {
            draft.text.url.clone_from(&next.url);
        }
        match place {
            Some((at, _)) if next != stored => {
                self.session.document.edit_info(|info| info.credit_to[at] = next);
            }
            None if !draft.no_name => {
                self.session.document.edit_info(|info| info.credit_to.push(next));
                self.session.patch_info.credits.keys.push(draft.key);
                draft.new = false;
            }
            _ => {}
        }
        if draft.no_name || draft.bad_link {
            self.session.patch_info.credits.draft = Some(draft);
        }
    }

    /// Ends the draft as the focus leaves its credit: what can commit does,
    /// a refused field goes back to what the patch has, and a new credit
    /// with no name goes. The status line says so, except for one that was
    /// left empty.
    fn leave_credit(&mut self) {
        self.commit_credit();
        let Some(draft) = self.session.patch_info.credits.draft.take() else {
            return;
        };
        if draft.new {
            if draft.has_text() {
                self.alerts.warn("Credit not added: it needs a name");
            }
            return;
        }
        let name = "The credit's name was not changed: a credit needs a name";
        let link = "The credit's link was not changed: a link starts with https:// or http://";
        match (draft.no_name, draft.bad_link) {
            (true, true) => self.alerts.warn(format!("{name}. {link}")),
            (true, false) => self.alerts.warn(name),
            _ => self.alerts.warn(link),
        }
    }

    /// The focus moves to `focus`: a field it leaves commits, and the draft
    /// ends when it leaves the credit. An overlay or a question that takes
    /// the focus is not leaving, as for the Tags field.
    pub(crate) fn credit_focus_moved(&mut self, focus: Option<&UiId>) {
        let Some(draft) = &self.session.patch_info.credits.draft else {
            return;
        };
        if self.focus_went_into_an_overlay() {
            return;
        }
        let card = card_id(draft.key);
        let inside = |id: Option<&UiId>| id.is_some_and(|id| id.is_under(&card));
        if !inside(focus) {
            self.leave_credit();
        } else if inside(self.focus.as_ref()) && self.focus.as_ref() != focus {
            self.commit_credit();
        }
    }

    /// Escape in a credit: the focused field's text goes, and the focus is
    /// about to leave the credit.
    pub(crate) fn escape_credit(&mut self) {
        let Some(key) = self.session.patch_info.credits.draft.as_ref().map(|d| d.key) else {
            return;
        };
        let mut stored = self.stored_credit(key).map_or_else(Credit::default, |(_, c)| c.clone());
        let field = Field::ALL
            .into_iter()
            .find(|field| self.focus.as_ref() == Some(&field_id(key, *field)));
        if let (Some(field), Some(draft)) = (field, &mut self.session.patch_info.credits.draft) {
            *field.of(&mut draft.text) = std::mem::take(field.of(&mut stored));
        }
        self.leave_credit();
    }

    /// **Add credit:** a new card at the end, with the focus in its Name. It
    /// is in the patch once it has a name.
    pub(crate) fn add_credit(&mut self) {
        let waiting = self.session.patch_info.credits.draft.as_ref();
        let key = if let Some(draft) = waiting.filter(|draft| draft.new) {
            // A screen reader's Click can come while the new card still has
            // the focus: that card is the one to fill in.
            draft.key
        } else {
            self.leave_credit();
            let credits = &mut self.session.patch_info.credits;
            let key = credits.next;
            credits.next += 1;
            credits.draft = Some(Draft {
                key,
                new: true,
                text: Credit::default(),
                no_name: false,
                bad_link: false,
            });
            key
        };
        self.effect(kudelma_ui::Effects::focus_as_input(field_id(key, Field::Name)));
    }

    /// **Remove:** takes the credit out of the patch. The focus goes to the
    /// Name of the next credit, or else of the one before, or else to Add
    /// credit. Not to the next Remove: a removal is not undoable, so a
    /// second Enter must remove nothing.
    pub(crate) fn remove_credit(&mut self, key: u32) {
        let rows = self.credit_rows();
        let Some(at) = rows.iter().position(|row| row.key == key) else {
            return;
        };
        self.session.patch_info.credits.draft.take_if(|draft| draft.key == key);
        let mut name = None;
        if let Some((at, credit)) = self.stored_credit(key) {
            name = Some(credit.name.trim().to_owned()).filter(|name| !name.is_empty());
            self.session.document.edit_info(|info| {
                info.credit_to.remove(at);
            });
            self.session.patch_info.credits.keys.remove(at);
        }
        self.alerts.say(match name {
            Some(name) => format!("Removed the credit to {name}"),
            None => format!("Removed credit {}", at + 1),
        });
        let beside = rows.get(at + 1).or_else(|| rows.get(at.checked_sub(1)?));
        let to = beside.map_or_else(add_id, |row| field_id(row.key, Field::Name));
        self.effect(kudelma_ui::Effects::focus_as_input(to));
    }

    /// Whether a credit holds text typed but not in the patch. A new card
    /// with nothing typed is not a draft, since leaving it loses nothing.
    pub(crate) fn has_credit_draft(&self) -> bool {
        let draft = self.session.patch_info.credits.draft.as_ref();
        draft.is_some_and(|draft| match self.stored_credit(draft.key) {
            Some((_, stored)) => draft.text != *stored,
            None => draft.has_text(),
        })
    }

    /// Commits the credit being typed before a save. A refused field stops
    /// the save (files.md, Text still being typed).
    pub(crate) fn commit_credit_draft(&mut self) -> Result<(), Refused> {
        if !self.has_credit_draft() {
            return Ok(());
        }
        self.commit_credit();
        let Some(draft) = &self.session.patch_info.credits.draft else {
            return Ok(());
        };
        let (field, reason) = if draft.no_name {
            (Field::Name, NEEDS_NAME)
        } else {
            (Field::Link, LINK_START)
        };
        Err(Refused {
            field: Some(field_id(draft.key, field)),
            label: field.label().to_string(),
            reason: reason.to_string(),
        })
    }
}

impl Draft {
    /// Whether anything is typed in it.
    fn has_text(&self) -> bool {
        let Credit { name, work, url } = &self.text;
        [name, work, url].iter().any(|text| !text.trim().is_empty())
    }
}

#[cfg(test)]
mod tests;
