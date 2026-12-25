use super::*;

/// The window asks for the ID that names the Linux menu entry, starts the
/// watchers on its first turn, and builds the tree early only when asked.
#[test]
fn the_window_starts_with_the_id_of_the_menu_entry() {
    let start = options(false);
    assert_eq!(start.app_id, Some("io.github.brylie.kudelma"));
    assert_eq!(start.size, WINDOW);
    assert!(matches!(start.first[..], [Message::StartWatching]));
    assert!(!start.reader);
    assert!(options(true).reader);
}
