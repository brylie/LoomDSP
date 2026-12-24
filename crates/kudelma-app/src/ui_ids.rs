//! UI IDs made unique as a list's rows are built (ui-layer.md, section 4).

use kudelma_ui_core::UiId;

/// Makes the UI IDs of a list's rows unique as they are built. A row's ID
/// comes from what it shows, such as a file's path, and two rows could in
/// rare cases show the same text: two file names that differ only in bytes
/// that are not UTF-8 read back as the same lossy text. A second row with an
/// ID already taken gets ` 2` added to its last key, a third ` 3`, in list
/// order, so no two nodes share an ID.
#[derive(Debug, Default)]
pub(crate) struct UniqueIds {
    /// The IDs given so far.
    taken: std::collections::HashSet<UiId>,
}

impl UniqueIds {
    /// `id`, or `id` with a number added to its last key when it is taken.
    pub(crate) fn take(&mut self, id: UiId) -> UiId {
        if self.taken.insert(id.clone()) {
            return id;
        }
        let keys = id.keys();
        let (last, outer) = keys.split_last().expect("an ID has a key");
        let base = match last {
            kudelma_ui_core::IdKey::Name(name) => name.to_string(),
            kudelma_ui_core::IdKey::Number(number) => number.to_string(),
        };
        (2..)
            .map(|n| {
                let key = format!("{base} {n}");
                match outer.split_first() {
                    Some((first, rest)) => rest
                        .iter()
                        .cloned()
                        .fold(UiId::panel(first.clone()), UiId::with)
                        .with(key.as_str()),
                    None => UiId::panel(key.as_str()),
                }
            })
            .find(|candidate| self.taken.insert(candidate.clone()))
            .expect("a free number")
    }
}

#[cfg(test)]
mod tests;
