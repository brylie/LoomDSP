//! Saved groups (`docs/design/sub-patches.md`, Saved groups). Save selection
//! to library writes what Copy would put on the clipboard as a library file
//! marked `group`, and the module browser pastes such a file back loose, as
//! Paste does. The rules for what goes with the modules are the clipboard's
//! alone (`clipboard.rs`).

use crate::dialogs::Waiting;
use crate::saving::{Target, Written};
use crate::{App, browser, clipboard, files};
use kudelma_canvas::BrowserPlacement;
use kudelma_patch::data::name;
use kudelma_patch::{LoadWarning, Patch};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// The tile menu item's words.
pub(crate) const SAVE_SELECTION: &str = "Save selection to library";

/// The name the file dialog starts from for a group of several tiles.
const GROUP_NAME: &str = "Group";

/// Why a selection of only patch-wide or port tiles saves nothing.
pub(crate) const NOTHING_TO_SAVE: &str = "Nothing to save: the Transport and port tiles are not saved in a group.";

impl App {
    /// Save selection to library: asks where, starting in the library
    /// folder, and writes the selection there as Copy would put it on the
    /// clipboard. Not an edit: the open patch does not change.
    pub(crate) fn save_selection_to_library(&mut self) {
        let Some((file, name, lost_audio)) = self.selection_file() else {
            return;
        };
        if !self.control.is_empty() {
            self.alerts.warn(format!(
                "{SAVE_SELECTION} opens a file dialog, which a script cannot answer. Use save_selection."
            ));
            return;
        }
        let folder = self.library_folder();
        let taken = |path: &Path| self.saves.writes(path);
        let start = folder.as_deref().map(|root| files::free_path(root, &name, taken));
        // The answer comes on a later turn (`dialogs.rs`).
        let waiting = Waiting::SaveToLibrary {
            file: Box::new(file),
            name,
            lost_audio,
        };
        self.ask_file(waiting, files::save_request(start.as_deref()));
    }

    /// Why a saved group may not go to `path`: a file is there already that
    /// is not a group. A sub-patch file may be linked from other patches,
    /// and a group in its place would take their tiles' ports. `None` when
    /// there is no file, or the file is an older group, which the replace
    /// question covers. A patch file in the library folder is named a
    /// sub-patch; any other file only is not a group.
    pub(crate) fn not_a_group(&self, path: &Path) -> Option<String> {
        if !path.exists() {
            return None;
        }
        let file = path
            .file_name()
            .map_or_else(String::new, |file| file.to_string_lossy().into_owned());
        let text = std::fs::read_to_string(path).ok();
        let read = text.and_then(|text| Patch::from_ron(&text).ok());
        if read.as_ref().is_some_and(|patch| patch.group) {
            return None;
        }
        let root = self.rig.store.saved().library_folder();
        let in_library = root
            .and_then(|root| crate::patch_file::FolderLibrary { root }.path_of(path))
            .is_some();
        Some(if read.is_some() && in_library {
            format!("{file} is a sub-patch in your library. Choose another name.")
        } else {
            format!("{file} already exists and is not a saved group. Choose another name.")
        })
    }

    /// The tile menu's Save selection to library on `tile`: the selection
    /// when the tile is in it, and the tile alone when it is not. The
    /// selection stays as it was, as Copy leaves it.
    pub(crate) fn save_from_menu(&mut self, tile: u32) {
        let tiles = self.save_set(tile);
        let kept = std::mem::replace(&mut self.session.selection, tiles);
        self.save_selection_to_library();
        self.session.selection = kept;
    }

    /// What the tile menu of `tile` saves: the selection when the tile is
    /// in it, and the tile alone when it is not.
    pub(crate) fn save_set(&self, tile: u32) -> BTreeSet<u32> {
        if self.session.selection.contains(&tile) {
            self.session.selection.clone()
        } else {
            BTreeSet::from([tile])
        }
    }

    /// Whether a group of `tiles` would hold anything: one of them is not a
    /// patch-wide module or a port tile.
    pub(crate) fn saves_any(&self, tiles: &BTreeSet<u32>) -> bool {
        let graph = self.session.controller.graph();
        let registry = self.session.controller.registry();
        let level = &self.session.level;
        let hierarchy = &self.session.hierarchy;
        tiles
            .iter()
            .any(|&id| clipboard::Group::takes(graph, registry, hierarchy, level, id))
    }

    /// The control channel's `save_selection`: writes the selection as a
    /// saved group at `path`, with no dialog, named by the file.
    pub(crate) fn save_selection_to(&mut self, path: PathBuf) -> Written {
        let Some((mut file, mut name, lost_audio)) = self.selection_file() else {
            return Written::Not;
        };
        name_by_file(&mut file, &mut name, &path);
        self.library_written(file, name, lost_audio, Target::known(path))
    }

    /// The selection as a saved group's file, with the name a dialog starts
    /// from: the tile's for one, "Group" for several, and what lost audio
    /// that was not in memory, as Copy leaves it out. `None`, with the
    /// reason in the status bar, when nothing selected can be saved, as for
    /// Copy.
    fn selection_file(&mut self) -> Option<(Patch, String, Option<String>)> {
        self.finish_edits();
        if !self.session.selection.is_empty() && !self.saves_any(&self.session.selection) {
            self.alerts.warn(NOTHING_TO_SAVE);
            return None;
        }
        let group = self.selected_group("save", false)?;
        let name = group.one_name().unwrap_or_else(|| GROUP_NAME.to_string());
        let mut file = group.to_patch();
        file.group = true;
        file.metadata.name.clone_from(&name);
        Some((file, name, group.lost_audio()))
    }

    /// Inserts the saved group `file`, the library item `shown`, at the level
    /// the canvas shows: its modules go in loose, as a paste of them, with
    /// the browser's placement (sub-patches.md, Saved groups). `notes` are
    /// what reading the file said. A group is always a copy.
    pub(crate) fn insert_group(
        &mut self,
        file: Patch,
        shown: &str,
        notes: &[LoadWarning],
        placement: BrowserPlacement,
    ) {
        if let Some(why) = self.insert_refusal(&file, None) {
            self.alerts.warn(format!("Cannot insert {}: {why}", name::shown(shown)));
            return;
        }
        let name = if file.metadata.name.is_empty() {
            shown.to_string()
        } else {
            file.metadata.name.clone()
        };
        let registry = self.session.controller.registry();
        let group = match clipboard::Group::from_library(file, &name, notes, registry) {
            Ok(group) => group,
            Err(why) => {
                self.alerts.warn(format!("Cannot insert {}: {why}", name::shown(&name)));
                return;
            }
        };
        let (origin, free_in) = match placement {
            BrowserPlacement::Pointer(point) => (browser::snap(point), None),
            BrowserPlacement::Toolbar(view) => (browser::snap(view.center()), Some(view)),
        };
        self.add_group_in(&group, (origin.x, origin.y), "insert", "Inserted", free_in);
    }
}

/// Names a saved group by the file it goes to: the file's stem, so
/// "Bass voice.ron" holds the group "Bass voice". A sub-patch keeps its own
/// name.
pub(crate) fn name_by_file(file: &mut Patch, name: &mut String, path: &Path) {
    if !file.group {
        return;
    }
    if let Some(stem) = path.file_stem().and_then(|stem| stem.to_str()) {
        stem.clone_into(name);
        file.metadata.name = stem.to_string();
    }
}

#[cfg(test)]
mod tests;
