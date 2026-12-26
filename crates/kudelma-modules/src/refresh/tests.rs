use super::*;

/// While something moves the version changes 60 times a second, once more
/// when it stops, and then no more.
#[test]
fn it_publishes_while_something_moves_and_once_after() {
    let mut refresh = Refresh::new(48_000.0);
    let start = refresh.version();
    for _ in 0..48_000 {
        refresh.tick(|| true);
    }
    assert_eq!(refresh.version() - start, 60);
    for _ in 0..48_000 {
        refresh.tick(|| false);
    }
    assert_eq!(refresh.version() - start, 61, "the rest is shown once");
}

/// A touch changes the version at once.
#[test]
fn a_touch_changes_it_at_once() {
    let mut refresh = Refresh::new(48_000.0);
    let before = refresh.version();
    refresh.touch();
    assert_ne!(refresh.version(), before);
}
