//! The licence chooser as a panel of `kudelma-ui`'s Overlays layer
//! (patch-metadata.md, Licence chooser, Keys; plan 3.2, row 3c): a scrim
//! over the window holding a box with the title, one scrolling body with
//! the two questions, **Another licence…**'s field while it is chosen,
//! and what the answers give,
//! then the three buttons, which stay in view. It is drawn from the
//! chooser's model, which the snapshot reads too, and its nodes are the
//! runtime's: the tree puts them in a dialog named by the title, with no
//! description (`a11y.rs`, `ours_overlay`).
//!
//! Each question is a select whose options carry their explanations as
//! lines (visual-system.md, Select lists), with the chosen answer's line
//! under it. The first question's last answer, **Another licence…**,
//! under a rule, leaves the guided path: its field shows under the
//! select, labelled **Licence (SPDX)**, and takes the focus as it is
//! chosen (designer, 2026-12-19).

use super::{DISCLAIMER, Given, Message, Model, Pick, UNANSWERED, UNSTATED};
use crate::App;
use crate::input_owner::InputOwner;
use crate::style::SunkField;
use crate::style::{self, Role as ButtonRole};
use kudelma_ui::access::{Access, Action, Role, States};
use kudelma_ui::{Align, Element, Layer, Length, Select, View};
use kudelma_ui_core::{Color, UiId};

/// The UI ID of the licence chooser's panel.
pub(crate) fn licence_id() -> UiId {
    UiId::panel("licence")
}

/// The UI ID of the scrolling body. Every part between the title and the
/// buttons is keyed under it, since a scroll container keeps its offset
/// by its UI ID: `licence/body/changes/yes`, `licence/body/other-text`.
pub(crate) fn body_id() -> UiId {
    licence_id().with("body")
}

/// The UI ID of a question's select: `changes` or `commercial`.
pub(crate) fn question_id(key: &str) -> UiId {
    body_id().with(key)
}

/// The UI ID of the **Licence (SPDX)** field, which **Another licence…**
/// shows.
pub(crate) fn other_text_id() -> UiId {
    body_id().with("other-text")
}

/// The UI ID of one of the buttons: `clear`, `cancel`, or `use`.
pub(crate) fn button_id(key: &str) -> UiId {
    licence_id().with(key)
}

/// Everything the chooser's panel shows, so the runtime builds it again
/// only when this changes.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Panel {
    /// What the chooser shows.
    model: Model,
    /// The colours it is painted in.
    looks: Looks,
}

/// The colours the chooser is painted in, from the style tokens.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Looks {
    scrim: Color,
    fill: Color,
    text: Color,
    quiet: Color,
    radius: f32,
    field: style::FieldLook,
    select: kudelma_ui::SelectStyle,
    /// What is wrong with typed text.
    error: Color,
}

impl App {
    /// Adds the chooser's panel to the runtime's view, while it is open.
    /// Help and a question can open over it, and cover it then: it is
    /// still drawn, under them, but only the top overlay is reported and
    /// acts (`a11y/tree.rs`, `Frame::ours`).
    pub(crate) fn chooser_panel(&self, view: &mut View) {
        let Some(chooser) = &self.overlays.chooser else {
            return;
        };
        let dialog = crate::style::DIALOG;
        let looks = Looks {
            scrim: style::SCRIM,
            fill: dialog.fill,
            text: dialog.text,
            quiet: crate::style::QUIET,
            radius: dialog.radius,
            field: crate::style::FIELD,
            select: crate::style::select(),
            error: crate::style::ERROR_TEXT,
        };
        let panel = Panel {
            model: chooser.model(),
            looks,
        };
        view.panel_with(licence_id(), Layer::Overlays, panel, build);
    }

    /// True while the chooser owns the input: open, with no help or
    /// question over it.
    fn chooser_owns(&self) -> bool {
        self.input_owner() == InputOwner::Chooser
    }

    /// The message for a click on a part of the chooser, from the pointer,
    /// a key that chooses an option, Enter or Space on a button, or a screen
    /// reader. `None` for any other part, and while it is covered.
    pub(crate) fn chooser_click(&self, id: &UiId) -> Option<crate::Message> {
        if !self.chooser_owns() {
            return None;
        }
        let model = self.overlays.chooser.as_ref()?.model();
        let message = if *id == button_id("clear") {
            Some(Message::Clear)
        } else if *id == button_id("cancel") {
            Some(Message::Cancel)
        } else if *id == button_id("use") {
            model.ready.then_some(Message::Use)
        } else {
            None
        };
        message.map(crate::Message::Licence)
    }

    /// The message for answer `index` chosen in one of the questions'
    /// selects, from the list, a step, or a screen reader. `None` for any
    /// other select, and while the chooser is covered.
    pub(crate) fn chooser_chose(&self, id: &UiId, index: usize) -> Option<crate::Message> {
        if !id.is_under(&licence_id()) || !self.chooser_owns() {
            return None;
        }
        let model = self.overlays.chooser.as_ref()?.model();
        let picks = if *id == question_id("changes") {
            model.changes
        } else if *id == question_id("commercial") {
            model.commercial?
        } else {
            return None;
        };
        Some(crate::Message::Licence(picks.get(index)?.message.clone()))
    }

    /// Every focus stop of the chooser, while it owns the input: each
    /// question's select, the **Licence (SPDX)** field while **Another
    /// licence…** is chosen, and the buttons, **Use this licence** only while
    /// it is turned on. A screen reader's Focus can reach any of them; Tab
    /// meets each question once ([`Self::chooser_tab`]).
    pub(crate) fn chooser_stops(&self) -> Vec<UiId> {
        let Some(model) = self.overlays.chooser.as_ref().map(super::Chooser::model) else {
            return Vec::new();
        };
        if !self.chooser_owns() {
            return Vec::new();
        }
        let mut stops = vec![question_id("changes")];
        if model.commercial.is_some() {
            stops.push(question_id("commercial"));
        }
        if model.other {
            stops.push(other_text_id());
        }
        stops.extend([button_id("clear"), button_id("cancel")]);
        if model.ready {
            stops.push(button_id("use"));
        }
        stops
    }

    /// Where Tab goes from the chooser's stop `from`, or `None` when `from`
    /// is not one of them. `next` is the runtime's next stop in reading
    /// order, which already meets each question once: Tab stays inside and
    /// wraps at both ends, from the last stop to the first question and
    /// back (the WAI-ARIA modal dialog pattern; patch-metadata.md, Keys).
    pub(crate) fn chooser_tab(&self, from: &UiId, next: Option<&UiId>, back: bool) -> Option<UiId> {
        if !from.is_under(&licence_id()) || !self.chooser_owns() {
            return None;
        }
        if let Some(next) = next.filter(|next| next.is_under(&licence_id())) {
            return Some(next.clone());
        }
        let chooser = self.overlays.chooser.as_ref()?;
        Some(if back {
            last_stop(&chooser.model())
        } else {
            chooser.first_stop()
        })
    }
}

impl super::Chooser {
    /// Where the focus goes when the chooser opens: the first question's
    /// select, the first focusable element, as the WAI-ARIA modal dialog
    /// pattern says (patch-metadata.md, Keys).
    pub(crate) fn first_stop(&self) -> UiId {
        question_id("changes")
    }
}

/// The last stop: **Use this licence** while it is on, Cancel while not.
fn last_stop(model: &Model) -> UiId {
    button_id(if model.ready { "use" } else { "cancel" })
}

/// The scrim, opaque, with the box centred in it. The box shrinks to what
/// it holds, up to [`style::CHOOSER_HEIGHT`] and the window's height, and
/// the body scrolls inside it.
fn build(panel: &Panel) -> Element {
    build_contents(panel).panel_node(
        Access::new(Role::Dialog, panel.model.title).states(kudelma_ui::access::States {
            modal: true,
            ..kudelma_ui::access::States::default()
        }),
    )
}

/// What the licence chooser holds, inside its node.
fn build_contents(panel: &Panel) -> Element {
    let model = &panel.model;
    let looks = panel.looks;
    let error = match &model.given {
        Given::Error(error) => Some(error.as_str()),
        _ => None,
    };
    let mut first = question(
        "changes",
        "Allow others to change it and share the result?",
        &model.changes,
        Some(super::ANOTHER),
        looks,
    );
    // Another licence…'s field takes the place of its line under the
    // select, since its note says the same.
    if model.other {
        first = Element::column([first, another(model, error, looks)])
            .spacing(style::SPACE_SMALL)
            .width(Length::FILL);
    }
    let mut body = vec![first];
    if let Some(picks) = &model.commercial {
        body.push(question("commercial", "Allow commercial use?", picks, None, looks));
    }
    body.push(rule(looks));
    body.push(result(&model.given, looks));
    let content = Element::column(body).spacing(style::SPACE_GROUP).width(Length::FILL);
    let scroll = Element::scroll(content, style::scroll())
        .key("body")
        .height(Length::FILL)
        .min_height(0.0)
        .width(Length::FILL)
        .access(Access::new(Role::ScrollView, model.title));
    let buttons = Element::row([
        button("clear", model.clear, ButtonRole::Secondary, true),
        Element::space(Length::FILL, Length::Shrink),
        button("cancel", "Cancel", ButtonRole::Secondary, true),
        button("use", "Use this licence", ButtonRole::Primary, model.ready),
    ])
    .spacing(style::BUTTON_SPACING)
    .align_y(Align::Center)
    .width(Length::FILL);
    let dialog = Element::column([
        Element::text(model.title, style::TITLE_TEXT).colour(looks.text),
        scroll,
        buttons,
    ])
    .spacing(style::SPACE_GROUP)
    .padding(style::DIALOG_PADDING)
    .width(Length::Fixed(style::CHOOSER_WIDTH))
    .max_height(style::CHOOSER_HEIGHT)
    .min_height(0.0)
    .background(looks.fill)
    .radius(looks.radius);
    Element::column([dialog])
        .width(Length::FILL)
        .height(Length::FILL)
        .padding(style::DIALOG_MARGIN)
        .align_x(Align::Center)
        .align_y(Align::Center)
        .background(looks.scrim)
        .opaque()
}

/// A question: its heading, then its answers as one select named by it
/// (visual-system.md, Select lists), each answer's explanation its line in
/// the open list, and the chosen answer's line under the select. With no
/// answer yet, the select says so in the quiet colour: the chooser never
/// answers for the player (patch-metadata.md, Licence chooser).
fn question(
    key: &'static str,
    heading: &'static str,
    picks: &[Pick],
    separator: Option<usize>,
    looks: Looks,
) -> Element {
    let chosen = picks.iter().position(|pick| pick.chosen);
    let mut select = Select::new(
        heading,
        picks.iter().map(|pick| pick.label.to_string()).collect(),
        chosen,
        looks.select,
    )
    .notes(
        picks.iter().map(|pick| pick.note.to_string()).collect(),
        style::BODY_TEXT,
        looks.quiet,
    )
    .prompt("Choose an answer", looks.quiet);
    if let Some(at) = separator {
        select = select.separator_before(at);
    }
    let mut parts = vec![
        Element::text(heading, style::HEADING_TEXT).colour(looks.text).wrap(),
        Element::select(select).width(Length::FILL).key(key),
    ];
    // Heard as the select's description, so it has no node of its own.
    if let Some(pick) = chosen.filter(|at| Some(*at) != separator).and_then(|at| picks.get(at)) {
        parts.push(
            Element::text(pick.note, style::BODY_TEXT)
                .colour(looks.quiet)
                .wrap()
                .width(Length::FILL)
                .key(format!("{key}-line")),
        );
    }
    Element::column(parts).spacing(style::SPACE_SMALL).width(Length::FILL)
}

/// **Another licence…**'s field, under the first question while that
/// answer is chosen: its visible label, the field, and its note, then, for
/// text that is no licence, what is wrong, in words. The field is named by
/// the label and described by the error, or else by the note.
fn another(model: &Model, error: Option<&str>, looks: Looks) -> Element {
    let note = model.changes[super::ANOTHER].note;
    let access = Access::new(Role::TextInput, "Licence (SPDX)").description(error.unwrap_or(note));
    let field = Element::field(model.other_text.clone(), style::CONTROL_TEXT, style::CARET_MARGIN)
        .padding(style::FIELD_PADDING)
        .sunk_field()
        .width(Length::FILL)
        .key("other-text")
        .access(access);
    // Each line is heard as the field's description, so none has a node.
    let mut parts = vec![
        Element::text("Licence (SPDX)", style::BODY_TEXT).colour(looks.text),
        field,
        Element::text(note, style::BODY_TEXT)
            .colour(looks.quiet)
            .wrap()
            .width(Length::FILL),
    ];
    if let Some(error) = error {
        parts.push(
            Element::text(error, style::BODY_TEXT)
                .colour(looks.error)
                .wrap()
                .width(Length::FILL)
                .key("other-error"),
        );
    }
    Element::column(parts).spacing(style::SPACE_SMALL).width(Length::FILL)
}

/// What the answers give: the licence and what it means, the error in the
/// Other text, or the line that asks for answers, then the disclaimer.
/// Each line is read as text.
fn result(given: &Given, looks: Looks) -> Element {
    let line = |key: &'static str, text: String, style, colour| {
        Element::text(text.clone(), style)
            .colour(colour)
            .wrap()
            .key(key)
            .access(Access::label(text))
    };
    let mut lines = Vec::new();
    match given {
        Given::Licence { short, summary, url } => {
            lines.push(line("short", short.clone(), style::HEADING_TEXT, looks.text));
            lines.push(line("summary", summary.clone(), style::BODY_TEXT, looks.text));
            if let Some(url) = url {
                lines.push(line("url", url.clone(), style::SMALL_TEXT, looks.quiet));
            }
        }
        // Said under the field, where it was typed.
        Given::Error(_) | Given::Unlisted => {}
        Given::Unstated => lines.push(line("open", UNSTATED.to_string(), style::BODY_TEXT, looks.quiet)),
        Given::Open => lines.push(line("open", UNANSWERED.to_string(), style::BODY_TEXT, looks.quiet)),
    }
    lines.push(line(
        "disclaimer",
        DISCLAIMER.to_string(),
        style::SMALL_TEXT,
        looks.quiet,
    ));
    Element::column(lines)
        .spacing(style::SPACE_TIGHT)
        .key("result")
        .width(Length::FILL)
}

/// A thin rule across the body, between its parts.
fn rule(looks: Looks) -> Element {
    Element::space(Length::FILL, Length::Fixed(style::RULE)).background(looks.quiet)
}

/// A button keyed `key` in `role`, a focus stop while `on`; turned off,
/// it says so and offers nothing (ui-layer.md, section 6, rule 2).
fn button(key: &'static str, label: &'static str, role: ButtonRole, on: bool) -> Element {
    let access = Access::new(Role::Button, label);
    let access = if on {
        access.action(Action::Click)
    } else {
        access.states(States {
            disabled: true,
            ..States::default()
        })
    };
    Element::text(label, style::CONTROL_TEXT)
        .padding(style::BUTTON_PADDING)
        .radius(role.tokens().radius)
        .looks(role.looks())
        .key(key)
        .focusable()
        .access(access)
}

#[cfg(test)]
mod tests;
