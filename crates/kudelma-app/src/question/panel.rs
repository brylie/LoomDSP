//! The question as a panel of `kudelma-ui`'s Question layer (ui-layer.md,
//! section 6, rule 6, step 2; plan 3.2, row 3b): a scrim over the whole
//! window that takes every press, holding a box with the title, the
//! sentence, and one button per answer. Its highlight is the runtime's
//! focus on an answer. The tree puts its nodes in an alert dialog named by
//! the title (`a11y/tree.rs`), as it puts the toolbar's in a toolbar.

use super::{Message, Question};
use crate::App;
use crate::overlays::access::{answer_id, question_id};
use crate::style::{self, Role as ButtonRole};
use kudelma_ui::access::{Access, Action, Role};
use kudelma_ui::{Align, Element, Layer, Length, View};
use kudelma_ui_core::{Color, UiId};

/// Everything the question's panel shows, so the runtime builds it again
/// only when this changes.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Panel {
    /// The title: what is asked.
    title: String,
    /// The sentence under it.
    text: String,
    /// Each answer: its UI ID's key, its label, and its role.
    answers: Vec<(&'static str, &'static str, ButtonRole)>,
    /// The wash over the window behind the box.
    scrim: Color,
    /// The box's fill.
    fill: Color,
    /// The colour of text that sets none of its own.
    text_colour: Color,
}

impl App {
    /// Adds the question's panel to the runtime's view, while one is open.
    pub(crate) fn question_panel(&self, view: &mut View) {
        let Some(question) = &self.overlays.question else {
            return;
        };
        let model = question.model();
        let panel = Panel {
            title: model.title,
            text: model.text,
            answers: question
                .answers()
                .iter()
                .map(|answer| (answer.name(), question.label(*answer), answer.role()))
                .collect(),
            scrim: style::SCRIM,
            fill: style::DIALOG.fill,
            text_colour: style::DIALOG.text,
        };
        view.panel_with(question_id(), Layer::Question, panel, build);
    }

    /// The message for a click on one of the question's answers, from the
    /// pointer, Enter or Space, or a screen reader.
    pub(crate) fn question_click(&self, id: &UiId) -> Option<crate::Message> {
        let question = self.overlays.question.as_ref()?;
        question
            .answers()
            .iter()
            .find(|answer| answer_id(answer.name()) == *id)
            .map(|answer| crate::Message::Question(Message::Answer(*answer)))
    }

    /// The question's answers as focus stops, in order.
    pub(crate) fn question_stops(&self) -> Vec<UiId> {
        self.overlays
            .question
            .as_ref()
            .map(|question| {
                question
                    .answers()
                    .iter()
                    .map(|answer| answer_id(answer.name()))
                    .collect()
            })
            .unwrap_or_default()
    }
}

impl Question {
    /// Takes the highlight to the answer with UI ID `id`, when it is one
    /// of this question's: the runtime's focus moved there.
    pub(crate) fn follow_focus(&mut self, id: &UiId) {
        if let Some(at) = self.answers().iter().position(|answer| answer_id(answer.name()) == *id) {
            self.highlight = at;
        }
    }

    /// The UI ID of the highlighted answer, where the focus goes.
    pub(crate) fn highlighted_id(&self) -> UiId {
        answer_id(self.highlighted().name())
    }
}

/// The scrim, opaque, with the box centred in it.
fn build(panel: &Panel) -> Element {
    build_contents(panel).panel_node(Access::new(Role::AlertDialog, panel.title.clone()).states(
        kudelma_ui::access::States {
            modal: true,
            ..kudelma_ui::access::States::default()
        },
    ))
}

/// What the question holds, inside its node.
fn build_contents(panel: &Panel) -> Element {
    // The buttons at the bottom right. Don't Save stands apart at the left,
    // as on the platforms' own save questions, so Cancel and the action sit
    // together at the right.
    let mut row = Vec::new();
    for (name, label, role) in &panel.answers {
        if row.is_empty() && *role == ButtonRole::Danger && panel.answers.len() > 2 {
            row.push(answer(name, label, *role));
            row.push(Element::space(Length::FILL, Length::Shrink));
            continue;
        }
        if row.is_empty() {
            row.push(Element::space(Length::FILL, Length::Shrink));
        }
        row.push(answer(name, label, *role));
    }
    let body = Element::column([
        Element::text(panel.title.clone(), style::TITLE_TEXT).colour(panel.text_colour),
        Element::text(panel.text.clone(), style::BODY_TEXT)
            .colour(panel.text_colour)
            .wrap()
            .key("text")
            .access(Access::label(panel.text.clone())),
        Element::row(row)
            .spacing(style::BUTTON_SPACING)
            .align_y(Align::Center)
            .width(Length::FILL),
    ])
    .spacing(style::SPACE_GROUP)
    .padding(style::DIALOG_PADDING)
    .width(Length::Fixed(style::QUESTION_WIDTH))
    .background(panel.fill)
    .radius(style::DIALOG.radius);
    Element::column([body])
        .width(Length::FILL)
        .height(Length::FILL)
        .align_x(Align::Center)
        .align_y(Align::Center)
        .background(panel.scrim)
        .opaque()
}

/// One answer: a button in its role ([`super::Answer::role`]).
fn answer(name: &'static str, label: &'static str, role: ButtonRole) -> Element {
    Element::text(label, style::CONTROL_TEXT)
        .padding(style::BUTTON_PADDING)
        .radius(role.tokens().radius)
        .looks(role.looks())
        .key(name)
        .focusable()
        .access(Access::new(Role::Button, label).action(Action::Click))
}
