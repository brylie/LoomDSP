//! What a step grid's value cell says to a screen reader: a percentage, or
//! on the bars layout its decibels and the level it sounds at
//! (panel-widgets.md, Step grid, The bars layout).

use crate::a11y::tree::GridCells;
use kudelma_ui::access::Value;

/// What a value cell says it holds: `value` as a percentage, or a bar's
/// decibels and the level it sounds at.
pub(super) fn words(cells: &GridCells, step: usize, value: f32) -> String {
    if cells.data.is_bars() {
        kudelma_canvas::bar_says(&cells.data, cells.sounding.as_deref(), step)
    } else {
        kudelma_canvas::cell_value_text(value)
    }
}

/// The slider value of the cell `step`, which holds `value`, and the keys
/// that change it once grabbed. A bar is a slider in decibels, one a step.
pub(super) fn slider_value(cells: &GridCells, step: usize, value: f32) -> (Value, &'static str) {
    let (value, min, max, by, hint) = match cells.data.gains.get(step) {
        Some(&gain) => (
            kudelma_canvas::bar_decibels(gain),
            -f64::from(kudelma_canvas::BARS_DB),
            0.0,
            1.0,
            kudelma_canvas::BARS_GRAB_HINT,
        ),
        None => (value, 0.0, 1.0, 0.01, kudelma_canvas::GRAB_HINT),
    };
    let number = Value::Number {
        value: crate::param::decimal(value),
        min,
        max,
        step: Some(by),
    };
    (number, hint)
}
