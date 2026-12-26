//! The table of hidden search words agrees with the registry
//! (`docs/design/module-browser.md`, Search words).

use crate::search_words::{WORDS, search_words};
use std::collections::BTreeSet;

/// Every module the browser can offer has one row, so a new module's author
/// decides on its words, even if on none. A row cannot name a module that is
/// gone, since it names the descriptor, but the module must be registered.
#[test]
fn every_module_has_a_row_and_every_row_a_module() {
    let internal = |id: &str| crate::INTERNAL.iter().any(|d| d.id == id);
    let modules: BTreeSet<&str> = crate::registry()
        .iter()
        .map(|d| d.id)
        .filter(|id| !internal(id))
        .collect();
    let rows: BTreeSet<&str> = WORDS.iter().map(|(module, _)| module.id).collect();
    let missing: Vec<_> = modules.difference(&rows).collect();
    let gone: Vec<_> = rows.difference(&modules).collect();
    assert!(missing.is_empty(), "add a row to search_words.rs for {missing:?}");
    assert!(
        gone.is_empty(),
        "search_words.rs names modules that are not offered: {gone:?}"
    );
    assert_eq!(rows.len(), WORDS.len(), "a module has two rows");
}

/// The lookup finds each row by its module's ID, and nothing for an ID that
/// is not there.
#[test]
fn each_row_is_found_by_its_id() {
    for &(module, words) in WORDS {
        assert_eq!(search_words(module.id), words, "{}", module.id);
    }
    assert!(search_words("none").is_empty());
}

/// A word is lowercase, trimmed, and not a repeat of the module's name,
/// which the search reads already.
#[test]
fn a_word_adds_to_the_name() {
    let registry = crate::registry();
    for d in registry.iter() {
        for word in search_words(d.id) {
            assert_eq!(*word, word.trim().to_lowercase(), "{}", d.id);
            assert!(
                !d.name.to_lowercase().contains(word),
                "{}: {word:?} is in its name",
                d.id
            );
        }
    }
}
