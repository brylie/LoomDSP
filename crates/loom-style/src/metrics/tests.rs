//! The chrome's worked-out sizes.

use crate::DARK;

/// The gutter is the thumb and an inset on each side, and a content's
/// right padding gives it up, never going below none.
#[test]
fn the_scroll_gutter_is_the_thumb_and_its_insets() {
    let scroll = DARK.chrome.scroll;
    assert_eq!(DARK.scroll_gutter(), scroll.width + 2.0 * scroll.inset);
    assert_eq!(DARK.scroll_right(20.0), 20.0 - DARK.scroll_gutter());
    assert_eq!(DARK.scroll_right(1.0), 0.0);
}
