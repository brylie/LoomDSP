//! What a readout says to a screen reader (panel-widgets.md, Readout).

use crate::snapshot::Widget;

/// The words of the readout `widget` named `name`. Its text is its value, and
/// it has no label of its own: an adapter gives a label node's label in place
/// of its value (`accesskit_macos` 0.27.2, `label_is_exposed_in_value`), so
/// the words say both, as "Cents: 12.5 cents" (rule 17). Its status line
/// follows, so both are heard: "Name: drums. No Send with this name". Lines in
/// a well are heard as one text.
pub(super) fn words(widget: &Widget, name: &str) -> String {
    let text = widget.text.replace('\n', ". ");
    if widget.status.is_empty() {
        format!("{name}: {text}")
    } else {
        format!("{name}: {text}. {}", widget.status)
    }
}
