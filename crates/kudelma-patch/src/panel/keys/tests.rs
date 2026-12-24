use super::super::{PanelFrame, PanelLabel};
use super::*;

/// A panel with a label and two frames that say the same.
fn panel() -> DesignedPanel {
    let frame = |x| PanelFrame {
        at: (x, 0),
        size: (4, 4),
        title: Some("Group".to_string()),
        ..PanelFrame::default()
    };
    DesignedPanel {
        size: (20, 10),
        labels: vec![PanelLabel {
            text: "Hi".to_string(),
            ..PanelLabel::default()
        }],
        frames: vec![frame(6), frame(0)],
        ..DesignedPanel::default()
    }
}

/// Each label and frame gets a key of its own, and keeps it when the panel is
/// copied and sorted.
#[test]
fn a_key_stays_with_its_mark() {
    let mut panel = panel();
    assert!(panel.lacks_keys());
    panel.give_keys();
    assert!(!panel.lacks_keys());
    let (right, left) = (panel.frames[0].key, panel.frames[1].key);
    assert_ne!(right, left);
    assert_ne!(panel.labels[0].key, right);
    let mut sorted = panel.clone();
    sorted.settle(&[]);
    assert_eq!([sorted.frames[0].key, sorted.frames[1].key], [left, right]);
    let before = sorted.frames[0].key;
    sorted.give_keys();
    assert_eq!(sorted.frames[0].key, before, "a key is given once");
}

/// A key is not saved and not compared, and what is new in a patch has none.
#[test]
fn a_key_is_not_saved_and_not_compared() {
    let mut held = panel();
    held.give_keys();
    assert_eq!(held, panel());
    let text = ron::to_string(&held).unwrap();
    assert!(!text.contains("key"), "{text}");
    let read: DesignedPanel = ron::from_str(&text).unwrap();
    assert!(read.lacks_keys());
    assert!(held.unheld().lacks_keys());
    assert_eq!(held.unheld(), held);
}

/// No key is given twice, also in another patch.
#[test]
fn no_key_is_given_twice() {
    let given: Vec<u64> = (0..100).map(|_| MarkKey::next().number()).collect();
    assert!(given.windows(2).all(|pair| pair[0] < pair[1]));
    assert!(given[0] > 0, "0 is no key");
}
