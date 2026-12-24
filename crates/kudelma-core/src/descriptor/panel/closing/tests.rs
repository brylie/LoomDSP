use super::*;

/// A span, shown or hidden.
fn span(start: u8, len: u8, hidden: bool) -> PanelSpan {
    PanelSpan { start, len, hidden }
}

/// Only lines that a hidden widget covers alone go: a line it shares with a
/// shown widget stays, and so does a line nothing covers.
#[test]
fn only_lines_hidden_widgets_cover_alone_close() {
    let spans = [span(0, 3, false), span(2, 4, true), span(8, 2, true)];
    assert_eq!(closed_lines(12, &spans), [3, 4, 5, 8, 9]);
}

/// With nothing hidden, or nothing on the panel, no line closes.
#[test]
fn nothing_closes_with_nothing_hidden() {
    assert_eq!(closed_lines(12, &[span(0, 3, false)]), []);
    assert_eq!(closed_lines(12, &[]), []);
}

/// A widget that ends past the panel closes only the panel's own lines.
#[test]
fn lines_past_the_panel_do_not_count() {
    assert_eq!(closed_lines(4, &[span(2, u8::MAX, true)]), [2, 3]);
}
