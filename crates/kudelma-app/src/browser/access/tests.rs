use super::*;
use kudelma_ui_core::UiId;

/// A row called `name` with `mark`.
fn row(name: &str, mark: &'static str) -> BrowserRow {
    BrowserRow {
        id: UiId::panel("browser"),
        name: name.to_string(),
        mark,
        icon: None,
        library: false,
        group: None,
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
    let family = kudelma_core::Family::ALL[0];
    let module = BrowserRow {
        icon: Some(family.icon()),
        ..row("Saw", family.label())
    };
    assert_eq!(label(&module), format!("Saw, {}", family.label()));
}

/// Under a heading, a row leaves out the word its heading says, which
/// names its group: a module is `SVF` in `Filters and effects`, and a
/// built-in is a sub-patch in `Built in` (module-browser.md, Headings).
#[test]
fn a_row_under_a_heading_leaves_out_what_it_says() {
    let family = kudelma_core::Family::FiltersAndEffects;
    let module = BrowserRow {
        icon: Some(family.icon()),
        group: Some(family.label()),
        ..row("Multimode Filter", "")
    };
    assert_eq!(label(&module), "Multimode Filter");
    let builtin = BrowserRow {
        icon: Some(crate::scene::SUB_PATCH_ICON),
        group: Some(crate::browser::BUILTIN_MARK),
        ..row("Synth voice", "")
    };
    assert_eq!(label(&builtin), "Synth voice, Sub-patch");
    let library = BrowserRow {
        icon: Some(crate::scene::SUB_PATCH_ICON),
        group: Some(crate::browser::LIBRARY_HEADING),
        ..row("Pad", crate::browser::LIBRARY_MARK)
    };
    assert_eq!(label(&library), "Pad, Sub-patch");
}
