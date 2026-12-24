//! `kudelma-ui` panels a test adds to the window, to check routing and drawing
//! between the app's own panels and a test's. Empty outside tests, so the
//! app shows no extra panel.

use crate::Message;
use kudelma_ui_core::UiId;

/// A test's panels: what they show and what a click on one means.
pub(crate) struct TestPanels {
    /// Adds the panels to the view.
    pub(crate) view: fn(&mut kudelma_ui::View),
    /// The message for a click on one of their elements.
    pub(crate) clicked: fn(&UiId) -> Option<Message>,
    /// The element a message moves the focus to, by a focus effect after
    /// the app's own, as one of the app's panels would ask.
    pub(crate) focuses: fn(&Message) -> Option<UiId>,
    /// The message for an event on one of their text fields, as a view's
    /// own mapping gives it (`runtime_fields.rs`).
    pub(crate) fields: fn(&UiId, &kudelma_ui::FieldEvent) -> Option<Message>,
}
