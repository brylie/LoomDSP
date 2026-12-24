//! `kudelma-app --module`: one module alone in a new patch, for a developer who
//! checks how it looks (`docs/design/visual-system.md`, One module at a
//! time). The patch holds the module, a Transport, and with `--drive` the
//! test signals ([`sources`]). It is only a starting patch: the window is the
//! app's own, and a still image is `--screenshot`'s.

use crate::{App, Args};
use kudelma_canvas::{DEFAULT_ZOOM, Opening, Scene};
use kudelma_core::{DataDefault, ModuleDescriptor, Registry};
use kudelma_modules::transport::TRANSPORT;
use kudelma_modules::{midi, test_modules};
use kudelma_patch::{ModulePath, Patch, PatchBuffer, PatchData, PatchModule};
use kudelma_ui_core::Point;
use std::sync::Arc;

pub(crate) mod sources;

/// The ID that means every module, for `--module-sheet`.
pub(crate) const ALL: &str = "all";
/// The module's number in the patch, so a command has a fixed address.
pub(crate) const MODULE: u32 = 1;
/// The Transport's number in the patch.
const TRANSPORT_ID: u32 = 2;
/// The largest zoom the view opens at.
const CLOSEST: f32 = 2.0;
/// How many of the browser's matches an unknown ID names.
const MATCHES: usize = 5;

/// The command-line options for one module.
///
/// No implicit group: `screenshot::Options` already uses the name.
#[derive(clap::Args, Debug, Clone, Default)]
#[group(skip)]
pub struct Options {
    /// For developers: open a new patch with this module, by its ID, such
    /// as core.filter.multimode, instead of a patch file. It is module 1. It keeps
    /// no recovery copies.
    #[arg(long, value_name = "ID", conflicts_with_all = ["patch", "generate", "recovery_dir", "bench_autosave_copy"])]
    pub module: Option<String>,
    /// With --module: cable a test signal into each of the module's inputs,
    /// so its face, lights, and meters move.
    #[arg(long, requires = "module")]
    pub drive: bool,
}

impl Options {
    /// Says why `--module` cannot open, if it cannot. Only a sheet takes
    /// every module.
    pub fn check(&self, args: &Args) -> Result<(), String> {
        if self.module.as_deref() == Some(ALL) {
            return if args.module_sheet.module_sheet.is_some() {
                Ok(())
            } else {
                Err(format!("--module {ALL} needs --module-sheet and a folder"))
            };
        }
        let descriptor = self.descriptor(args.test_modules)?;
        let plays_a_note = descriptor.is_some_and(|descriptor| descriptor.id == midi::NOTE_IN.id);
        if plays_a_note && self.drive && args.hold_note {
            return Err("--drive already plays MIDI Note: leave out --hold-note".to_owned());
        }
        Ok(())
    }

    /// The module `--module` names, or `None` without the flag.
    pub(crate) fn descriptor(&self, test_modules: bool) -> Result<Option<&'static ModuleDescriptor>, String> {
        self.module.as_deref().map(|id| find(id, test_modules)).transpose()
    }

    /// The patch `--module` opens, or `None` without the flag.
    pub(crate) fn patch(&self, test_modules: bool) -> Result<Option<Patch>, String> {
        Ok(self.descriptor(test_modules)?.map(|descriptor| {
            if self.drive {
                driven(descriptor)
            } else {
                hollow(descriptor)
            }
        }))
    }

    /// The view `--module` opens with: the whole tile, as close as it fits.
    /// `None` without the flag.
    pub(crate) fn opening(&self, scene: &Scene) -> Option<Opening> {
        self.module.as_ref()?;
        fit(scene)
    }
}

/// The middle of the module's tile.
pub(crate) fn centre(scene: &Scene) -> Option<Point> {
    Some(scene.module(MODULE)?.bounds().center())
}

/// The view of the module's tile, as close as it fits.
pub(crate) fn fit(scene: &Scene) -> Option<Opening> {
    Some(Opening::Fit {
        tile: scene.module(MODULE)?.bounds(),
        least: DEFAULT_ZOOM,
        most: CLOSEST,
    })
}

/// The opening view for the canvas at `level`. The module's tile is at the
/// root, so inside a sub-patch the canvas frames as usual.
pub(crate) fn opening_at(opening: Option<Opening>, level: &ModulePath) -> Option<Opening> {
    opening.filter(|opening| !matches!(opening, Opening::Fit { .. }) || level.is_root())
}

/// Finds a module by its ID, with or without its version. The error says
/// why a module cannot open.
#[expect(
    clippy::disallowed_methods,
    reason = "edge: the module ID comes from the command line (ADR-0080)"
)]
pub(crate) fn find(id: &str, test_modules: bool) -> Result<&'static ModuleDescriptor, String> {
    // Every module the app knows, also the test modules, so an ID that needs
    // a flag can say so.
    let mut registry = Registry::new();
    kudelma_modules::register_all(&mut registry).expect("built-in modules are valid and unique");
    let built_in: Vec<_> = registry.browsable().collect();
    kudelma_modules::test_modules::register(&mut registry).expect("test modules are valid and unique");
    let bare = id.split_once('@').map_or(id, |(bare, _)| bare);
    if registry.get(bare).is_none() {
        let known: Vec<_> = if test_modules {
            registry.browsable().collect()
        } else {
            built_in
        };
        return Err(unknown(bare, &known));
    }
    let descriptor = registry.resolve(id).map_err(|e| e.to_string())?;
    if registry.is_internal(descriptor.id) {
        return Err(format!(
            "{} is an internal module: it never shows on the canvas",
            descriptor.id
        ));
    }
    if !test_modules && !built_in.iter().any(|d| d.id == descriptor.id) {
        return Err(format!("{} is a test module: add --test-modules", descriptor.id));
    }
    Ok(descriptor)
}

/// The message for an unknown ID: the module browser's matches for its last
/// part, or else the IDs in the same category.
fn unknown(id: &str, known: &[&'static ModuleDescriptor]) -> String {
    let (category, last) = id.rsplit_once('.').unwrap_or(("", id));
    let query = last.replace(['-', '_'], " ");
    let mut near: Vec<&str> = if query.trim().is_empty() {
        Vec::new()
    } else {
        let found = crate::browser::search(known, &query);
        found.iter().take(MATCHES).map(|d| d.id).collect()
    };
    if near.is_empty() {
        let in_category = |d: &&&'static ModuleDescriptor| d.id.rsplit_once('.').is_some_and(|(c, _)| c == category);
        near = known.iter().filter(in_category).map(|d| d.id).collect();
    }
    if near.is_empty() {
        return format!("no module \"{id}\": the module browser and `kudelma modules` list them all");
    }
    format!("no module \"{id}\". Near it: {}", near.join(", "))
}

impl App {
    /// With `--drive`: sends the module the MIDI message it reads, if it
    /// reads MIDI.
    pub(crate) fn play_module_view(&mut self, args: &Args) {
        if !args.module_view.drive {
            return;
        }
        if let Ok(Some(descriptor)) = args.module_view.descriptor(args.test_modules) {
            self.play_midi_to(descriptor);
        }
    }

    /// Sends a module the MIDI messages it reads, if it reads MIDI.
    pub(crate) fn play_midi_to(&self, descriptor: &ModuleDescriptor) {
        if let Some(midi) = &self.rig.midi.input {
            for event in sources::midi(descriptor) {
                kudelma_host_desktop::send_midi(midi, event);
            }
        }
    }
}

/// The module with no cables, and a Transport far from it.
pub(crate) fn hollow(descriptor: &'static ModuleDescriptor) -> Patch {
    let mut patch = Patch::new(descriptor.name);
    let mut module = PatchModule::new(MODULE, descriptor.kind());
    module.position = Some((0.0, 0.0));
    patch.modules.push(module);
    // Every patch has one Transport (clock.md).
    if descriptor.id != TRANSPORT.id {
        let mut transport = PatchModule::new(TRANSPORT_ID, TRANSPORT.kind());
        transport.position = Some((-sources::FAR, 0.0));
        patch.modules.push(transport);
    }
    patch
}

/// The module with the test signals cabled into it, and the shared test
/// audio in each audio slot that starts empty, so a reader of audio has
/// something to play (buffer-reader.md, rule 22).
pub(crate) fn driven(descriptor: &'static ModuleDescriptor) -> Patch {
    let mut patch = hollow(descriptor);
    sources::cable(&mut patch, descriptor);
    let module = patch
        .modules
        .iter_mut()
        .find(|module| module.id == MODULE)
        .expect("the hollow patch holds the module");
    for slot in descriptor.data {
        let Some(spec) = slot.buffer() else { continue };
        if spec.wavetable || slot.default != DataDefault::Empty {
            continue;
        }
        // At the engine's default rate: the app plays it at its own, as it
        // plays any loaded audio.
        let rate = kudelma_core::EngineConfig::default().sample_rate;
        // Mono: no module widens by its audio yet (buffer-reader.md, rule
        // 15), so a stereo buffer would play its left channel only.
        let audio = test_modules::test_buffer(rate, 1);
        let entry = PatchBuffer {
            audio: Some(Arc::new(audio)),
            saved: slot.saved,
            ..PatchBuffer::default()
        };
        module.data.insert(slot.name.to_owned(), PatchData::Buffer(entry));
    }
    patch
}

#[cfg(test)]
mod tests;
