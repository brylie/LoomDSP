//! The UI IDs of the overlays, as a screen reader is told them. Each
//! overlay's panel gives its own nodes, and the runtime reports the one
//! that owns the input; what it covers, the window and any overlay under
//! it, stays hidden (`docs/design/ui-layer.md`, section 7, rules 24 and
//! 27).

use kudelma_ui_core::UiId;

/// The UI ID of the open question.
pub(crate) fn question_id() -> UiId {
    UiId::panel("question")
}

/// The UI ID of one of the question's answers, by the name the control
/// channel uses for it.
pub(crate) fn answer_id(name: &str) -> UiId {
    question_id().with(name)
}

/// The UI ID of the open help page.
pub(crate) fn help_id() -> UiId {
    UiId::panel("help")
}
