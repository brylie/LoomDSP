//! What a screen reader is told of the module browser's rows. The browser
//! is the runtime's (plan 3.2, row 5): its nodes come from its panel
//! (`panel.rs`), a dialog named "Add module" holding its search field, the
//! list box of results, and the text under it (ui-layer.md, section 7,
//! rule 27).

use super::BrowserRow;

/// The name a screen reader gives a row: its name, the word its icon
/// stands for, and its mark, as the row shows them side by side, since a
/// sub-patch can share a module's name. The icon is decorative, so its
/// word is read: a built-in sub-patch is "Synth voice, Sub-patch, Built
/// in". A word the mark already says (a module's family, a library item's
/// "Sub-patch") is not read twice, nor a mark the name already ends with
/// (`Filter slot`). Under a heading, the word the heading says is left
/// out, since the row's group is named by it: `SVF` in the group `Filters
/// and effects` (module-browser.md, Headings).
pub(crate) fn label(row: &BrowserRow) -> String {
    let mut label = row.name.clone();
    let said = |word: &str| {
        word.eq_ignore_ascii_case(row.mark) || row.group.is_some_and(|group| word.eq_ignore_ascii_case(group))
    };
    let word = row.icon.and_then(crate::scene::family_word);
    if let Some(word) = word.filter(|word| !said(word)) {
        label.push_str(", ");
        label.push_str(word);
    }
    if !row.mark.is_empty() && !row.name.to_lowercase().ends_with(&row.mark.to_lowercase()) {
        label.push_str(", ");
        label.push_str(row.mark);
    }
    label
}

#[cfg(test)]
mod tests;
