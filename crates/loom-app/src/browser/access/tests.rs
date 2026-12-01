use super::*;
use loom_ui_core::UiId;

/// A row called `name` with `mark`.
fn row(name: &str, mark: &'static str) -> BrowserRow {
    BrowserRow {
        id: UiId::panel("browser"),
        name: name.to_string(),
        mark,
        icon: None,
        library: false,
        description: String::new(),
        key: String::new(),
    }
}

/// A row is named by its name and its mark, and a name that ends with its
/// mark is read once.
#[test]
fn a_row_is_named_by_its_name_and_mark_once() {
    assert_eq!(label(&row("Pad", "Sub-patch")), "Pad, Sub-patch");
    assert_eq!(label(&row("Filter slot", "Slot")), "Filter slot");
}

/// A row whose icon stands for a word its mark does not say reads that
/// word too: a built-in sub-patch is a sub-patch, built in. A module's
/// family word, which is its mark, is read once.
#[test]
fn a_rows_icon_word_is_read_once() {
    let builtin = BrowserRow {
        icon: Some(crate::scene::SUB_PATCH_ICON),
        ..row("Synth voice", crate::browser::BUILTIN_MARK)
    };
    assert_eq!(label(&builtin), "Synth voice, Sub-patch, Built in");
    let library = BrowserRow {
        icon: Some(crate::scene::SUB_PATCH_ICON),
        ..row("Pad", crate::browser::LIBRARY_MARK)
    };
    assert_eq!(label(&library), "Pad, Sub-patch");
    let family = loom_core::Family::ALL[0];
    let module = BrowserRow {
        icon: Some(family.icon()),
        ..row("Saw", family.label())
    };
    assert_eq!(label(&module), format!("Saw, {}", family.label()));
}
