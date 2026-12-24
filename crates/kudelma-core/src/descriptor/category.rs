//! The module categories (ADR-0075): one job each, inside one family.

use super::Family;

/// One job a player looks for, such as Filter or Clock. It belongs to exactly
/// one family, and its slug is the prefix of a built-in module's ID:
/// `core.<slug>.<name>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Category {
    /// The name help and search show, in sentence case.
    pub name: &'static str,
    /// The ID prefix: lowercase letters, never changed once released.
    pub slug: &'static str,
    /// The family the category belongs to (ADR-0029).
    pub family: Family,
}

/// Every category, in family order. A category is here once the module
/// catalogue holds three entries for its job, built or not, so the first
/// module of a job finds its prefix waiting. The registry test in
/// `kudelma-modules` checks every built-in descriptor against this table, and
/// `scripts/tests/test_rename_modules.py` checks it against the rename
/// mapping.
pub const CATEGORIES: &[Category] = &[
    Category {
        name: "Oscillator",
        slug: "osc",
        family: Family::Sources,
    },
    Category {
        name: "Sample",
        slug: "sample",
        family: Family::Sources,
    },
    Category {
        name: "Acoustic",
        slug: "acoustic",
        family: Family::Sources,
    },
    Category {
        name: "Filter",
        slug: "filter",
        family: Family::FiltersAndEffects,
    },
    Category {
        name: "Effect",
        slug: "fx",
        family: Family::FiltersAndEffects,
    },
    Category {
        name: "Distortion",
        slug: "distort",
        family: Family::FiltersAndEffects,
    },
    Category {
        name: "Spectral",
        slug: "spectral",
        family: Family::FiltersAndEffects,
    },
    Category {
        name: "Modulation source",
        slug: "mod",
        family: Family::Modulation,
    },
    Category {
        name: "Physics",
        slug: "phys",
        family: Family::Modulation,
    },
    Category {
        name: "Life",
        slug: "life",
        family: Family::Modulation,
    },
    Category {
        name: "Field",
        slug: "field",
        family: Family::Modulation,
    },
    Category {
        name: "Geometry",
        slug: "geo",
        family: Family::Modulation,
    },
    Category {
        name: "Pattern",
        slug: "pattern",
        family: Family::Modulation,
    },
    Category {
        name: "Clock",
        slug: "clock",
        family: Family::TimeAndRhythm,
    },
    Category {
        name: "Gate",
        slug: "gate",
        family: Family::TimeAndRhythm,
    },
    Category {
        name: "Phase",
        slug: "phase",
        family: Family::TimeAndRhythm,
    },
    Category {
        name: "Sequencer",
        slug: "seq",
        family: Family::TimeAndRhythm,
    },
    Category {
        name: "Pitch",
        slug: "pitch",
        family: Family::NotesAndPitch,
    },
    Category {
        name: "Note",
        slug: "note",
        family: Family::NotesAndPitch,
    },
    Category {
        name: "Logic",
        slug: "logic",
        family: Family::LogicAndMath,
    },
    Category {
        name: "Math",
        slug: "math",
        family: Family::LogicAndMath,
    },
    Category {
        name: "Level",
        slug: "level",
        family: Family::LevelAndRouting,
    },
    Category {
        name: "Mix",
        slug: "mix",
        family: Family::LevelAndRouting,
    },
    Category {
        name: "Route",
        slug: "route",
        family: Family::LevelAndRouting,
    },
    Category {
        name: "Voice",
        slug: "voice",
        family: Family::LevelAndRouting,
    },
    Category {
        name: "I/O",
        slug: "io",
        family: Family::Interface,
    },
    Category {
        name: "Display",
        slug: "display",
        family: Family::Interface,
    },
    Category {
        name: "Control",
        slug: "control",
        family: Family::Interface,
    },
    Category {
        name: "Structure",
        slug: "struct",
        family: Family::Interface,
    },
];

/// The category whose slug is `slug`, if there is one.
pub fn category_by_slug(slug: &str) -> Option<&'static Category> {
    CATEGORIES.iter().find(|c| c.slug == slug)
}

#[cfg(test)]
mod tests;
