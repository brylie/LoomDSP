use super::*;
use crate::Patch;

/// A patch file whose front panel is `panel`, as RON text.
fn file(panel: &str) -> String {
    format!("Patch(version: 1, metadata: Metadata(name: \"P\"), panel: Some({panel}))")
}

/// The panel of a patch file.
fn read(panel: &str) -> DesignedPanel {
    Patch::from_ron(&file(panel)).unwrap().panel.unwrap()
}

/// The saved format of the specification: every field, read and written back
/// as the same value.
#[test]
fn every_field_reads_and_writes() {
    let panel = read(
        r#"Panel(
            size: (12, 10),
            widgets: [
                Widget(kind: Knob, at: (0, 1), bind: "cutoff"),
                Widget(kind: HorizontalFader, at: (3, 1), bind: "resonance", caption: Some("Res"), slot: Some(3)),
                Widget(kind: Scope, at: (0, 4), bind: "scope", size: Some((12, 6))),
            ],
            labels: [Label(at: (6, 1), text: "Voice")],
            frames: [Frame(at: (0, 0), size: (9, 4), title: Some("Filter"))],
        )"#,
    );
    assert_eq!(panel.size, (12, 10));
    assert_eq!(panel.widgets[0].kind, PanelKind::Knob);
    assert_eq!(panel.widgets[1].kind, PanelKind::HorizontalFader);
    assert_eq!(panel.widgets[1].caption.as_deref(), Some("Res"));
    assert_eq!(panel.widgets[1].slot, Some(3));
    assert_eq!(panel.widgets[2].size, Some((12, 6)));
    assert_eq!(panel.labels[0].text, "Voice");
    assert_eq!(panel.frames[0].title.as_deref(), Some("Filter"));

    let mut patch = Patch::new("P");
    patch.panel = Some(panel.clone());
    let text = patch.to_ron().unwrap();
    assert!(text.contains("panel: Some(Panel("), "{text}");
    assert!(text.contains("Widget("), "{text}");
    assert!(text.contains("kind: HorizontalFader"), "{text}");
    assert_eq!(Patch::from_ron(&text).unwrap().panel, Some(panel));
}

/// What is not set is not written.
#[test]
fn unset_fields_are_left_out() {
    let mut patch = Patch::new("P");
    assert!(!patch.to_ron().unwrap().contains("panel"));
    patch.panel = Some(read(
        "Panel(size: (3, 3), widgets: [Widget(kind: Knob, bind: \"cutoff\")])",
    ));
    let text = patch.to_ron().unwrap();
    for absent in ["labels", "frames", "caption", "slot:", "size: Some"] {
        assert!(!text.contains(absent), "{absent} in {text}");
    }
}

/// Every kind is written by its own name and read back.
#[test]
fn every_kind_round_trips() {
    for &(name, kind) in PanelKind::NAMES {
        let panel = read(&format!("Panel(widgets: [Widget(kind: {name}, bind: \"a\")])"));
        assert_eq!(panel.widgets[0].kind, kind);
        assert_eq!(kind.name(), name);
        assert!(
            ron::to_string(&panel).unwrap().contains(&format!("kind:{name},")),
            "{name}"
        );
    }
}

/// A kind from a newer build, a number no panel can use, and a panel with no
/// field are all read, so the patch opens.
#[test]
fn odd_panels_are_read() {
    let panel = read("Panel(size: (300, -4), widgets: [Widget(kind: Theremin, at: (99999, -1), bind: \"a\")])");
    assert_eq!(panel.widgets[0].kind, PanelKind::Unknown);
    assert_eq!(panel.widgets[0].at, (99999, -1));
    assert_eq!(panel.size, (300, -4));
    assert_eq!(read("Panel()"), DesignedPanel::default());
}

/// A renamed item keeps its widget, and one that is gone loses it.
#[test]
fn a_panel_follows_a_rename_and_a_drop() {
    let mut panel = read("Panel(widgets: [Widget(kind: Knob, bind: \"a\"), Widget(kind: Knob, bind: \"b\")])");
    panel.rename("a", "c");
    panel.drop_item("b");
    assert_eq!(panel.widgets.len(), 1);
    assert!(panel.widget("c").is_some());
}

/// A label takes one row, and half a unit for each letter.
#[test]
fn a_label_is_as_wide_as_its_text() {
    let label = |text: &str| PanelLabel {
        at: (0, 0),
        text: text.to_string(),
        key: MarkKey::NONE,
    };
    assert_eq!(label("").size(), (1, 1));
    assert_eq!(label("Voice").size(), (3, 1));
    assert_eq!(label(&"x".repeat(1000)).size(), (64, 1));
}
