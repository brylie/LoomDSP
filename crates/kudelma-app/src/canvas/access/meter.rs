//! What a level meter says to a screen reader (panel-widgets.md;
//! module-faces.md, The meter in a port row).

use crate::a11y::tree::Detail;
use crate::clip::Hold;
use crate::snapshot::Widget;
use kudelma_ui::access::{Access, Action, Role, Value};

/// A panel's meter. It has the number its text says, never the stored level:
/// the tree does not work the mapping out a second time. Text with no single
/// number in it is said as words only (rule 21).
pub(super) fn panel(widget: &Widget, detail: &Detail, description: &mut Option<String>) -> Access {
    if widget.clip {
        let clipped = description
            .take()
            .map_or_else(|| "clipped".to_string(), |level| format!("{level}, clipped"));
        *description = Some(clipped);
    }
    let access = resettable(widget, detail);
    match detail.reading.filter(|reading| reading.value.is_finite()) {
        Some(reading) => access.value(Value::Number {
            value: f64::from(reading.value),
            min: f64::from(reading.min),
            max: f64::from(reading.max),
            step: None,
        }),
        None => access,
    }
}

/// The meter in a port row. It says the words of its hover text: what it
/// measures, then its peak. It has two bars and so no single number, and
/// says its words as every stereo meter does. A meter always says something,
/// so with no peak it says that.
pub(super) fn port_row(widget: &Widget, detail: &Detail, description: &mut Option<String>) -> Access {
    *description = Some(if widget.text.is_empty() {
        "No peak yet.".to_string()
    } else {
        widget.text.clone()
    });
    resettable(widget, detail)
}

/// A meter node, with a press that clears its light and its peak. With its
/// light off and no peak there is nothing to reset, so it has no press.
fn resettable(widget: &Widget, detail: &Detail) -> Access {
    let access = Access::new(Role::Meter, detail.name.clone());
    if detail.resets_clip && (widget.clip || widget.hold != Hold::NO_PEAK) {
        access.action(Action::Click)
    } else {
        access
    }
}
