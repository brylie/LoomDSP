//! Preparing a patch before its engine is attached to an audio stream.

use crate::{FlatIds, Hierarchy, Library, LoadWarning, Patch, PatchError};
use loom_core::{EngineConfig, EngineParts, Registry, create_engine};
use std::sync::Arc;

/// A playable patch and the editor hierarchy that identifies its modules.
pub struct PreparedPatch {
    /// The definitions that actually loaded, including any accepted library updates.
    pub patch: Patch,
    /// Both halves of the engine. The initial graph is installed at frame zero.
    pub parts: EngineParts,
    /// The saved levels and their correspondence to the running graph.
    pub hierarchy: Hierarchy,
    /// Library and load diagnostics for the result.
    pub notes: Vec<LoadWarning>,
}

impl Patch {
    /// Prepares the stored patch, refreshing linked definitions when given a library.
    /// If the refreshed patch cannot be installed, the embedded copy gets a fresh
    /// engine. Passing no library uses exactly the embedded definitions.
    ///
    /// # Errors
    ///
    /// Returns the stored patch's validation or capacity error if it cannot play.
    pub fn prepare(
        mut self,
        registry: Arc<Registry>,
        config: EngineConfig,
        library: Option<&dyn Library>,
    ) -> Result<PreparedPatch, PatchError> {
        let repaired = self.settle_panels(&registry);
        let mut prepared = self.refresh_and_install(registry, config, library)?;
        prepared.notes.splice(0..0, repaired);
        Ok(prepared)
    }

    /// [`Patch::prepare`] once the saved panels are settled.
    fn refresh_and_install(
        self,
        registry: Arc<Registry>,
        config: EngineConfig,
        library: Option<&dyn Library>,
    ) -> Result<PreparedPatch, PatchError> {
        let Some(library) = library.filter(|_| self.has_links()) else {
            return self.install(&registry, config);
        };
        let mut refreshed = self.clone();
        let mut notes = refreshed.refresh_linked(library, &registry);
        // A refreshed surface can change what the panels around it show.
        notes.extend(refreshed.settle_panels(&registry));
        let mut prepared = if refreshed != self {
            match refreshed.install(&registry, config) {
                Ok(prepared) => prepared,
                Err(error) => {
                    // An unsuccessful refresh can still report an inaccessible file
                    // or a link loop. Removed ports and changed values did not take effect.
                    notes.retain(|note| {
                        matches!(
                            note,
                            LoadWarning::LibraryMissing { .. }
                                | LoadWarning::LibraryUnreadable { .. }
                                | LoadWarning::LibraryLoop { .. }
                        )
                    });
                    notes.push(LoadWarning::LibraryNotUsed {
                        reason: error.to_string(),
                    });
                    self.install(&registry, config)?
                }
            }
        } else {
            self.install(&registry, config)?
        };
        notes.append(&mut prepared.notes);
        prepared.notes = notes;
        Ok(prepared)
    }

    /// Validates a candidate and installs it in its own engine without advancing audio.
    fn install(mut self, registry: &Arc<Registry>, config: EngineConfig) -> Result<PreparedPatch, PatchError> {
        let cuts = self.fit_data(registry);
        let mut ids = FlatIds::new();
        let flat = self.flatten(registry, &mut ids)?;
        let mut parts = create_engine(registry.clone(), config);
        let mut notes = flat.stage(&mut parts.controller, &mut ids)?;
        notes.extend(LoadWarning::data(cuts, true));
        parts.commit_initial()?;
        let hierarchy = Hierarchy::from_flat(&self, parts.controller.graph(), ids, registry, &flat)?;
        Ok(PreparedPatch {
            patch: self,
            hierarchy,
            parts,
            notes,
        })
    }
}

#[cfg(test)]
mod tests;
