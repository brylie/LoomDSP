use super::*;

/// Each variant prints the text the app and the CLI showed before the
/// warnings were typed (#621), so nothing the user reads changes.
#[test]
fn each_warning_keeps_its_text() {
    let unknown = |kinds: &[&str]| LoadWarning::UnknownModules {
        kinds: kinds.iter().map(|k| k.to_string()).collect(),
    };
    assert_eq!(
        // Kept as text (ADR-0080): a module that does not exist, on purpose.
        // ast-grep-ignore: module-id-literal
        unknown(&["core.fx.shimmer@1"]).to_string(),
        "1 module is not in this version: `core.fx.shimmer@1`. They make no sound. Their settings are kept when you save. A newer Kudelma may have them, or they were renamed."
    );
    assert_eq!(
        unknown(&["a@1", "b@1", "a@1", "c@1", "d@1", "e@1"]).to_string(),
        "6 modules of 5 kinds are not in this version: `a@1`, `b@1`, `c@1` and 2 more. They make no sound. Their settings are kept when you save. A newer Kudelma may have them, or they were renamed."
    );
    assert_eq!(
        LoadWarning::TransportAdded { module: 9 }.to_string(),
        "the patch had no Transport, so one was added as module 9 (120 BPM, 4/4, running)"
    );
    assert_eq!(
        LoadWarning::RangeIgnored {
            module: 3,
            param: "gain".into()
        }
        .to_string(),
        "module 3: parameter `gain` offers no ranges, so its saved range is ignored"
    );
    let saved = ParamRange::new(-1.0, 1.0);
    let loaded = ParamRange::new(-5.0, 5.0);
    let not_kept = |reason| LoadWarning::RangeNotKept {
        module: 4,
        param: "offset".into(),
        saved,
        reason,
        loaded,
    };
    assert_eq!(
        not_kept(RangeReason::DoesNotHold { value: 3.0 }).to_string(),
        format!(
            "module 4: parameter `offset` was saved with range {saved}, which does not hold its value 3; it loads with {loaded}"
        )
    );
    assert_eq!(
        not_kept(RangeReason::NotOffered).to_string(),
        format!(
            "module 4: parameter `offset` was saved with range {saved}, which it does not offer; it loads with {loaded}"
        )
    );
    assert_eq!(
        LoadWarning::SharedRangeNotKept {
            module: 1,
            param: "low".into(),
            partner: "high".into(),
            loaded
        }
        .to_string(),
        format!(
            "module 1: parameters `low` and `high` share a range, and the saved ranges do not hold both values; they load with {loaded}"
        )
    );
}

/// Only unknown modules are a warning; the rest are notes.
#[test]
fn only_unknown_modules_are_a_warning() {
    assert_eq!(
        LoadWarning::UnknownModules {
            kinds: vec!["a@1".into()]
        }
        .level(),
        LoadLevel::Warning
    );
    assert_eq!(LoadWarning::TransportAdded { module: 1 }.level(), LoadLevel::Note);
    assert_eq!(
        LoadWarning::RangeIgnored {
            module: 1,
            param: "p".into()
        }
        .level(),
        LoadLevel::Note
    );
}

/// What a message about a linked item names has no hidden character. The same
/// text goes to the window, a screen reader, the control channel, and stderr.
#[test]
fn linked_items_are_named_with_no_hidden_character() {
    let (name, path) = ("Sam\u{202e}pler".to_string(), "Sam\u{1b}pler\u{200b}.ron".to_string());
    let notes = [
        LoadWarning::LibraryRefreshed {
            names: vec![name.clone()],
        },
        LoadWarning::LibraryMissing {
            name: name.clone(),
            path: path.clone(),
        },
        LoadWarning::LibraryUnreadable {
            name,
            path,
            reason: "its \u{feff}audio\u{2028}".to_string(),
        },
    ];
    let said: Vec<String> = notes.iter().map(ToString::to_string).collect();
    assert_eq!(
        said,
        [
            "Updated from the library: Sampler.",
            "Sampler: the library file \"Sampler.ron\" is missing, so its stored copy is used.",
            "Sampler: the library file \"Sampler.ron\" does not load (its audio), so its stored copy is used.",
        ]
    );
}

/// What was not read is said once, however many definitions follow an item, and says
/// what is kept.
#[test]
fn items_that_were_not_read_are_counted() {
    let items = |names: &[&str]| {
        let items = names.iter().map(|name| (format!("{name}.ron"), name.to_string()));
        LoadWarning::not_read(items.collect()).map(|note| note.to_string())
    };
    let rest = "The patch links too many library items, or they are too large. Their stored copies are used.";
    assert_eq!(items(&[]), None);
    assert_eq!(items(&["Choir"]), Some(format!("Not read: \"Choir\". {rest}")));
    assert_eq!(
        items(&["Choir", "Bass", "Choir"]),
        Some(format!("Not read: \"Choir\" and 1 more library item. {rest}"))
    );
    assert_eq!(
        items(&["Choir", "A", "B", "C"]),
        Some(format!("Not read: \"Choir\" and 3 more library items. {rest}"))
    );
}

/// No name from a patch makes a message long: a file can have one of megabytes.
#[test]
fn long_names_are_cut() {
    use crate::panel::PanelRepair;
    let long = "x".repeat(100_000);
    let name = || long.clone();
    let moved = MovedValue {
        name: name(),
        saved: "2".to_string(),
        loaded: "1".to_string(),
        above: true,
    };
    let repairs = vec![
        PanelRepair::Nothing(name()),
        PanelRepair::Renamed(name(), name()),
        PanelRepair::Range(name()),
        PanelRepair::Gone(name()),
        PanelRepair::Twice(name()),
        PanelRepair::Added(name()),
        PanelRepair::Kind(name()),
        PanelRepair::Size(name(), (1, 1), (2, 2)),
        PanelRepair::Moved(name()),
        PanelRepair::Slot(name()),
        PanelRepair::Label(name()),
        PanelRepair::Frame(name()),
        PanelRepair::FrameSize(name(), (1, 1), (2, 2)),
        PanelRepair::FrameGone(name()),
        PanelRepair::NoRoom(name()),
    ];
    for repair in &repairs {
        assert!(repair.to_string().chars().count() < 300, "{repair}");
    }
    let warnings = [
        LoadWarning::UnknownModules { kinds: vec![name()] },
        LoadWarning::RangeIgnored {
            module: 1,
            param: name(),
        },
        LoadWarning::SharedRangeNotKept {
            module: 1,
            param: name(),
            partner: name(),
            loaded: ParamRange::new(-1.0, 1.0),
        },
        LoadWarning::InSubPatch {
            name: name(),
            warning: Box::new(LoadWarning::LibraryRefreshed { names: vec![name()] }),
        },
        LoadWarning::LinkDropped {
            name: name(),
            item: name(),
            what: "cable",
        },
        LoadWarning::LibraryLoop {
            name: name(),
            path: vec![name()],
        },
        LoadWarning::PatchWideLeftOut {
            name: name(),
            module: name(),
            ports: None,
        },
        LoadWarning::PanelRepaired {
            name: Some(name()),
            repairs: vec![PanelRepair::Added(name())],
        },
        LoadWarning::ValuesMoved(vec![moved]),
    ];
    for warning in &warnings {
        assert!(warning.to_string().chars().count() < 500, "{warning}");
    }
}

/// The unknown-module note counts modules and kinds apart, so five copies of
/// one missing module do not read as five different modules.
#[test]
fn unknown_modules_count_kinds_apart() {
    let unknown = |kinds: &[&str]| {
        LoadWarning::UnknownModules {
            kinds: kinds.iter().map(|k| k.to_string()).collect(),
        }
        .to_string()
    };
    assert!(unknown(&["x@1"; 5]).starts_with("5 modules of 1 kind are not in this version: `x@1`. They"));
    assert!(unknown(&["x@1", "y@1"]).starts_with("2 modules are not in this version: `x@1`, `y@1`. They"));
    assert!(unknown(&["x@1", "x@1", "y@1"]).starts_with("3 modules of 2 kinds are not in this version: `x@1`, `y@1`."));
    assert!(unknown(&["x@1"]).ends_with("A newer Kudelma may have them, or they were renamed."));
}
