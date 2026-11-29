//! Tests for the live value table.

use super::*;

/// Setting a text moves the version only when the text changed.
#[test]
fn a_text_moves_the_version_only_when_it_changes() {
    let mut live = LiveValues::default();
    let id = UiId::panel("stats").with("load");
    assert!(live.set_text(id.clone(), "load 3%".into()));
    let version = live.version();
    assert!(!live.set_text(id.clone(), "load 3%".into()), "the same text");
    assert_eq!(live.version(), version);
    assert!(live.set_text(id.clone(), "load 4%".into()));
    assert_eq!(live.text(&id), Some("load 4%"));
    assert!(live.version() > version);
}
