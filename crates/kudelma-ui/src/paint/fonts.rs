//! The fonts Kudelma bundles (ADR-0098; ui-layer.md, section 8, rule 6).
//!
//! The interface is set in Inter, compiled into the program, so a text
//! measures the same on macOS, Windows, Linux, and the web. It goes first
//! in the `system-ui` generic family, with the system's own interface
//! families after it: a letter Inter lacks, such as one of a script it
//! does not cover, falls back to the system's fonts as before.
//!
//! The file is shipped unmodified, under the SIL Open Font License 1.1,
//! with its licence beside it in `crates/kudelma-ui/fonts/inter/`.

use fontique::{Blob, Collection, GenericFamily};
use std::sync::Arc;

/// The name of the interface's family, as its font file names it. The
/// style's `type_scale.family` token names the same family.
pub const INTERFACE_FAMILY: &str = "Inter Variable";

/// Inter 4.1's variable font: one file with every weight from 100 to 900.
static INTER: &[u8] = include_bytes!("../../fonts/inter/InterVariable.ttf");

/// Registers the bundled fonts in `collection` and puts the interface
/// family first in its `system-ui` generic family.
pub(crate) fn register(collection: &mut Collection) {
    let families: Vec<_> = collection
        .register_fonts(Blob::new(Arc::new(INTER)), None)
        .into_iter()
        .map(|(family, _)| family)
        .collect();
    collection.set_generic_families(GenericFamily::SystemUi, families.into_iter());
}

#[cfg(test)]
mod tests;
