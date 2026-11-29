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

/// Keeping only some values drops the rest and moves the version; keeping
/// all of them changes nothing.
#[test]
fn a_sweep_drops_the_gone_and_moves_the_version() {
    let mut live = LiveValues::default();
    let (load, gone) = (UiId::panel("stats").with("load"), UiId::panel("canvas").with(4_u64));
    live.set_text(load.clone(), "load 3%".into());
    live.set_text(gone.clone(), "-6 dB".into());
    let version = live.version();
    live.retain(|_| true);
    assert_eq!(live.version(), version, "nothing dropped");
    live.retain(|id| *id == load);
    assert_eq!(live.text(&gone), None);
    assert_eq!(live.text(&load), Some("load 3%"));
    assert!(live.version() > version);
}
