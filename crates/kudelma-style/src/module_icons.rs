//! The modules' own icons: one SVG file each in `icons/`, named by the
//! module's ID, gathered by the build script (ADR-0088; visual-system.md,
//! Module icons).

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
