//! Tests of the words a failed start shows.

use super::{NOT_STARTED, STOPPED, body, wide};

/// The box gives the reason first, then where to report it.
#[test]
fn the_box_says_why_and_where_to_report_it() {
    let text = body("no graphics adapter was found");
    assert!(text.starts_with("no graphics adapter was found\n"), "{text}");
    assert!(
        text.contains("https://github.com/") && text.contains("/issues"),
        "{text}"
    );
}

/// Windows reads the text up to the first zero, so only the end has one.
#[test]
fn text_for_windows_ends_at_its_only_zero() {
    for text in [NOT_STARTED, STOPPED, "a\0b", "güiro 🎵"] {
        let units = wide(text);
        assert_eq!(units.iter().position(|&unit| unit == 0), Some(units.len() - 1));
        assert_eq!(
            String::from_utf16_lossy(&units[..units.len() - 1]),
            text.replace('\0', "")
        );
    }
}
