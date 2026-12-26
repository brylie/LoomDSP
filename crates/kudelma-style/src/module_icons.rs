//! The modules' own icons: one SVG file each in `icons/`, named by the
//! module's ID, gathered by the build script (ADR-0088; visual-system.md,
//! Module icons). A module whose choice changes what it does in a patch has
//! one more for each choice (ADR-0110).

#[cfg(test)]
mod form;
#[cfg(test)]
mod tests;

use crate::Icon;

include!(concat!(env!("OUT_DIR"), "/module_icons.rs"));

/// The icon of the module with this ID, such as `core.osc.oscillator`, on the
/// same grid as the family icons. `None` for a module with no drawing.
pub fn module_icon(id: &str) -> Option<Icon> {
    let at = MODULE_ICONS.binary_search_by(|(name, _)| (*name).cmp(id)).ok()?;
    Some(MODULE_ICONS[at].1)
}

/// The ID of every module with an icon, in order.
pub fn module_icon_ids() -> impl Iterator<Item = &'static str> {
    MODULE_ICONS.iter().map(|(id, _)| *id)
}

/// The name of the parameter whose choice picks this module's icon, such as
/// `shape` for the Oscillator. `None` for a module with one icon.
pub fn icon_param(id: &str) -> Option<&'static str> {
    choice_icons()
        .find(|(module, ..)| *module == id)
        .map(|(_, param, ..)| param)
}

/// The icon of the module with this ID while its [`icon_param`] is at
/// `choice`, by the name the player reads, such as "Saw".
pub fn choice_icon(id: &str, choice: &str) -> Option<Icon> {
    let named = |file: &str| {
        let letters = choice
            .chars()
            .map(|c| if c == ' ' { '-' } else { c.to_ascii_lowercase() });
        letters.eq(file.chars())
    };
    choice_icons()
        .find(|(module, _, file, _)| *module == id && named(file))
        .map(|(.., icon)| icon)
}

/// Every icon of a choice, in order: the module's ID, the parameter's name,
/// the choice as its file spells it, and the icon.
pub fn choice_icons() -> impl Iterator<Item = (&'static str, &'static str, &'static str, Icon)> {
    CHOICE_ICONS.iter().copied()
}
