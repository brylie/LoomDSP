//! The built-in tables that an edit adds to a patch, counted before it
//! changes the patch (`docs/design/wavetables.md`, rules 27 and 28, and
//! [module data](../../../../docs/design/module-data.md), Adding past a limit).
//! A table counts once in a patch, so what an edit adds is each table that no
//! place plays yet.

use crate::App;
use kudelma_core::{Builtin, DataDefault, ModuleDescriptor, builtin_level_samples};
use kudelma_host_desktop::audio_file::{Amounts, Limit, Place, Sound, memory_text};
use kudelma_host_desktop::audio_folder::Tables;
use kudelma_patch::Patch;

/// The bytes of the levels of `table`.
fn table_bytes(table: Builtin) -> u64 {
    builtin_level_samples(table) as u64 * std::mem::size_of::<f32>() as u64
}

/// The built-in tables in `places`, each once.
fn tables_of(places: &[Place]) -> Vec<Builtin> {
    let mut tables = Vec::new();
    for place in places {
        if let Sound::Builtin(table) = place.sound
            && !tables.contains(&table)
        {
            tables.push(table);
        }
    }
    tables
}

impl App {
    /// The built-in tables that the patch plays now.
    fn played_tables(&self) -> Vec<Builtin> {
        let controller = &self.session.controller;
        let rate = controller.config().sample_rate;
        let places = self
            .session
            .audio
            .store
            .places(self.current_patch(), controller.registry(), rate);
        tables_of(&places)
    }

    /// Why the patch has no room for the audio of `places`, if it has none.
    /// A built-in table among them adds its levels only when no place plays
    /// it yet.
    pub(crate) fn places_past(&self, places: &[Place]) -> Option<String> {
        let files = places.iter().filter(|place| !matches!(place.sound, Sound::Builtin(_)));
        let files = files
            .map(|place| place.audio.amounts())
            .fold(Amounts::default(), Amounts::plus);
        self.past_with_tables(files, &tables_of(places))
    }

    /// Why the patch has no room for the library item or part `patch`, whose
    /// audio is `amounts`, if it has none. Those amounts count each table it
    /// plays, also one that the patch plays already, which adds nothing.
    pub(crate) fn item_past(&self, amounts: Amounts, patch: &Patch) -> Option<String> {
        let controller = &self.session.controller;
        let rate = controller.config().sample_rate;
        let places = self
            .session
            .audio
            .store
            .places(patch.clone(), controller.registry(), rate);
        let tables = tables_of(&places);
        let counted: u64 = tables.iter().map(|&table| table_bytes(table)).sum();
        let files = Amounts {
            originals: amounts.originals.saturating_sub(counted),
            ..amounts
        };
        self.past_with_tables(files, &tables)
    }

    /// Why the patch has no room to add a module of `descriptor`, if it has
    /// none: the built-in tables its wavetable slots play, Basic and their
    /// defaults, that no place plays yet.
    pub(crate) fn module_past(&self, descriptor: &ModuleDescriptor) -> Option<String> {
        let mut tables = Tables::default();
        for spec in descriptor.data {
            if spec.buffer().is_some_and(|limits| limits.wavetable) {
                tables.add(Builtin::Basic);
                if let DataDefault::Builtin(table) = spec.default {
                    tables.add(table);
                }
            }
        }
        let places: Vec<Place> = tables.places().collect();
        if places.is_empty() {
            return None;
        }
        self.past_with_tables(Amounts::default(), &tables_of(&places))
    }

    /// Why the patch has no room for audio `files` beside the built-in
    /// `tables`, if it has none. Past the memory limit with a table that no
    /// place plays yet, the words name its levels:
    /// `its built-in wavetable needs about 10 MB, and the patch's audio would
    /// need more than 1 GB of memory`.
    fn past_with_tables(&self, files: Amounts, tables: &[Builtin]) -> Option<String> {
        let played = self.played_tables();
        let new: Vec<Builtin> = tables.iter().copied().filter(|table| !played.contains(table)).collect();
        let levels: u64 = new.iter().map(|&table| table_bytes(table)).sum();
        let added = Amounts {
            originals: files.originals.saturating_add(levels),
            ..files
        };
        let limit = self.added_audio_past(added)?;
        Some(match (new.len(), limit) {
            (0, _) | (_, Limit::Files | Limit::Places | Limit::Rate(_)) => limit.to_string(),
            (1, Limit::Memory) => format!(
                "its built-in wavetable needs about {}, and {limit}",
                memory_text(levels)
            ),
            (_, Limit::Memory) => format!(
                "its built-in wavetables need about {}, and {limit}",
                memory_text(levels)
            ),
        })
    }
}
