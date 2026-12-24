//! Lists of test exceptions joined from one part per module set, so a new
//! module adds its entries in its own set's file (CONTRIBUTING.md, Lists
//! Git can merge).
//!
//! ```
//! const PHASE: &[(&str, &str)] = &[("core.phase.wrap", "mode")];
//! const VOICE: &[(&str, &str)] = &[("core.voice.merge", "mode")];
//! const PARTS: &[&[(&str, &str)]] = &[PHASE, VOICE];
//! const ALL: &[(&str, &str)] = &kudelma_test::lists::join::<_, { kudelma_test::lists::count(PARTS) }>(PARTS);
//! assert_eq!(ALL, [("core.phase.wrap", "mode"), ("core.voice.merge", "mode")]);
//! ```

/// The number of entries in all of `parts`.
pub const fn count<T>(parts: &[&[T]]) -> usize {
    let (mut n, mut i) = (0, 0);
    while i < parts.len() {
        n += parts[i].len();
        i += 1;
    }
    n
}

/// The entries of all of `parts`, one part after another. `N` is their
/// [`count`], and must be more than 0: an empty list is written as `&[]`.
pub const fn join<T: Copy, const N: usize>(parts: &[&[T]]) -> [T; N] {
    assert!(count(parts) == N, "N is not the count of the parts");
    // Any entry fills the array first; every place is written below.
    let mut first = 0;
    while parts[first].is_empty() {
        first += 1;
    }
    let mut out = [parts[first][0]; N];
    let (mut n, mut i) = (0, 0);
    while i < parts.len() {
        let mut j = 0;
        while j < parts[i].len() {
            out[n] = parts[i][j];
            n += 1;
            j += 1;
        }
        i += 1;
    }
    out
}

#[cfg(test)]
mod tests;
