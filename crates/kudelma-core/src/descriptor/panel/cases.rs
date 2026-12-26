//! Rule squares: the widget and the check that keeps it valid
//! (panel-widgets.md, Rule squares).

use super::{Panel, ParamSpec, Widget, WidgetKind};

impl Widget {
    /// Rule squares (panel-widgets.md, Rule squares): one square for each bit
    /// of `param`, a whole number from 0 to 255. A number on the same panel
    /// binds `param` too, and is where a name finds it.
    pub const fn cases(x: u8, y: u8, param: &'static str) -> Self {
        let mut widget = Self::knob(x, y, param);
        widget.kind = WidgetKind::Cases;
        widget
    }
}

/// Checks rule squares on `panel` that bind `param`: its values are the 256
/// rules, and a number on the same panel holds it too, because the squares
/// give no name to find it by.
pub(super) fn check_cases(panel: &Panel, widget: &Widget, param: &ParamSpec) -> Result<(), &'static str> {
    if !(param.options.integer && param.min == 0.0 && param.max == 255.0) {
        return Err("rule squares need a whole-number parameter from 0 to 255");
    }
    let is_its_number = |w: &Widget| matches!(w.kind, WidgetKind::Number { .. }) && w.bind == widget.bind;
    if !panel.widgets.iter().any(is_its_number) {
        return Err("rule squares need a number for the same parameter");
    }
    Ok(())
}
