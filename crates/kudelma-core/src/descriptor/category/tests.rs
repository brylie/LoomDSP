use super::{CATEGORIES, category_by_slug};
use crate::Family;

/// No two categories share a name or a slug, so help and IDs are unambiguous.
#[test]
fn names_and_slugs_are_unique() {
    for (i, a) in CATEGORIES.iter().enumerate() {
        for b in &CATEGORIES[i + 1..] {
            assert_ne!(a.name, b.name);
            assert_ne!(a.slug, b.slug);
        }
    }
}

/// A slug is lowercase ASCII letters only, so it reads as one word in an ID.
#[test]
fn slugs_are_one_lowercase_word() {
    for c in CATEGORIES {
        assert!(
            !c.slug.is_empty() && c.slug.bytes().all(|b| b.is_ascii_lowercase()),
            "{}",
            c.slug
        );
    }
}

/// Every family holds at least one category, and the table runs in family order.
#[test]
fn categories_follow_the_families() {
    let order: Vec<usize> = CATEGORIES
        .iter()
        .map(|c| Family::ALL.iter().position(|f| *f == c.family).unwrap())
        .collect();
    assert!(order.windows(2).all(|w| w[0] <= w[1]));
    for family in Family::ALL {
        assert!(CATEGORIES.iter().any(|c| c.family == family), "{family:?}");
    }
}

/// A slug finds its category, and an unknown one finds none.
#[test]
fn a_slug_finds_its_category() {
    assert_eq!(category_by_slug("filter").map(|c| c.name), Some("Filter"));
    assert_eq!(category_by_slug("dyn"), None);
}

/// The specification's table of categories, the copy players and module
/// authors read, matches `CATEGORIES` row for row: name, slug, and family
/// (port-and-parameter-text.md, Module IDs and categories; ADR-0075).
#[test]
fn the_specification_table_matches() {
    let spec = include_str!("../../../../../docs/design/port-and-parameter-text.md");
    let section = spec
        .split("## Module IDs and categories")
        .nth(1)
        .expect("the section")
        .split("\n## ")
        .next()
        .expect("its text");
    let rows: Vec<(String, String, String)> = section
        .lines()
        .filter(|line| line.starts_with("| ") && line.contains("| `"))
        .map(|line| {
            let cells: Vec<&str> = line.split('|').map(str::trim).collect();
            (
                cells[1].to_string(),
                cells[2].trim_matches('`').to_string(),
                cells[3].to_string(),
            )
        })
        .collect();
    let want: Vec<(String, String, String)> = CATEGORIES
        .iter()
        .map(|c| (c.name.to_string(), c.slug.to_string(), c.family.label().to_string()))
        .collect();
    assert_eq!(rows, want);
}
