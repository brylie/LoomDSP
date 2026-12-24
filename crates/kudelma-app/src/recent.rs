//! The recent patches, the last folder used in a dialog, and files dropped on
//! the window (`docs/design/files.md`, Recent files, the last folder, and
//! dropping a file).
//!
//! The list belongs to the machine, not to one patch, so it lives in the
//! [`Rig`](crate::settings::Rig) and outlives each engine. A failed read or
//! write never stops an open or a save: it is only a convenience.

use crate::files;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// The file beside `preferences.ron`.
pub const FILE_NAME: &str = "recent.ron";
/// How many patches the list holds.
const MAX_FILES: usize = 10;
/// The width of the list, in logical pixels.
pub(crate) const LIST_WIDTH: f32 = crate::style::PANELS.recent_width;

/// What `recent.ron` holds.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Saved {
    /// Newest first.
    files: Vec<PathBuf>,
    /// The last folder used in a dialog.
    last_folder: Option<PathBuf>,
}

/// The recent patches and the last folder, and the file that keeps them.
#[derive(Debug, Clone, Default)]
pub struct RecentList {
    /// `None` when no settings folder was found, and in tests that do not
    /// name a file: nothing is read or written.
    path: Option<PathBuf>,
    saved: Saved,
    /// The player's home folder, which the submenu shows as "~". `None`
    /// in a list that keeps nothing, so a test sees whole paths unless it
    /// sets one.
    home: Option<PathBuf>,
}

impl RecentList {
    /// A list that keeps nothing between runs.
    pub fn in_memory() -> Self {
        Self::default()
    }

    /// Reads the list beside the preferences file at `preferences`. A file
    /// that does not read gives an empty list and a note for the status bar.
    pub fn open(preferences: Option<&Path>) -> (Self, Option<String>) {
        let path = preferences.map(|file| file.with_file_name(FILE_NAME));
        let text = path.as_deref().and_then(|file| std::fs::read_to_string(file).ok());
        let (saved, note) = match text.map(|text| ron::from_str::<Saved>(&text)) {
            None => (Saved::default(), None),
            Some(Ok(saved)) => (saved, None),
            Some(Err(e)) => (
                Saved::default(),
                Some(format!(
                    "Could not read the recent patches: {e}. The list starts empty."
                )),
            ),
        };
        (
            Self {
                path,
                saved,
                home: home_folder(),
            },
            note,
        )
    }

    /// The home folder the submenu shows as "~", if there is one.
    pub fn home(&self) -> Option<&Path> {
        self.home.as_deref()
    }

    /// Shows `home` as "~" in the submenu, as a test's fixed folder.
    #[cfg(test)]
    pub fn set_home(&mut self, home: Option<PathBuf>) {
        self.home = home;
    }

    /// The patches, newest first.
    pub fn files(&self) -> &[PathBuf] {
        &self.saved.files
    }

    /// The last folder used in a dialog, if it is still there.
    pub fn last_folder(&self) -> Option<&Path> {
        self.saved.last_folder.as_deref().filter(|dir| dir.is_dir())
    }

    /// Puts `path` at the top of the list, once, and keeps the newest ones.
    pub fn remember(&mut self, path: &Path) -> Result<(), String> {
        self.saved.files.retain(|file| file != path);
        self.saved.files.insert(0, path.to_path_buf());
        self.saved.files.truncate(MAX_FILES);
        self.write()
    }

    /// Takes `path` off the list.
    pub fn forget(&mut self, path: &Path) -> Result<(), String> {
        self.saved.files.retain(|file| file != path);
        self.write()
    }

    /// Empties the list of patches, keeping the last folder: Clear recent
    /// (files.md, Recent files).
    pub fn clear(&mut self) -> Result<(), String> {
        self.saved.files.clear();
        self.write()
    }

    /// Notes the folder of `path`, picked in a dialog.
    pub fn used_folder_of(&mut self, path: &Path) -> Result<(), String> {
        self.saved.last_folder = path.parent().map(Path::to_path_buf);
        self.write()
    }

    /// Writes the file through a temporary file and a rename.
    fn write(&self) -> Result<(), String> {
        let Some(path) = &self.path else {
            return Ok(());
        };
        let text = ron::ser::to_string_pretty(&self.saved, ron::ser::PrettyConfig::new()).map_err(|e| e.to_string())?;
        if let Some(dir) = path.parent().filter(|dir| !dir.as_os_str().is_empty()) {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        crate::recovery::write_atomic(path, &text).map_err(|e| e.to_string())
    }
}

/// One row of the open list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Row {
    /// Where the file is.
    pub path: PathBuf,
    /// Its file name, which the row shows.
    pub name: String,
    /// Its folder as the row shows it: "~" for the home folder.
    pub folder: String,
    /// The file was not there when the list opened: the row is dimmed.
    pub missing: bool,
}

/// The rows for `files`, each folder under `home` shown from "~". This
/// looks at the disk, so it runs when the list opens, not on every frame.
pub fn rows(files: &[PathBuf], home: Option<&Path>) -> Vec<Row> {
    files
        .iter()
        .map(|path| Row {
            path: path.clone(),
            name: patch_name(path),
            folder: path.parent().map(|dir| shown_folder(dir, home)).unwrap_or_default(),
            missing: !path.is_file(),
        })
        .collect()
}

/// A recent patch's name as its row shows it: its file name without
/// `.ron`, since every recent file is a patch (visual-system.md, Submenus).
pub fn patch_name(path: &Path) -> String {
    let path = if path.extension().is_some_and(|e| e == "ron") {
        path.with_extension("")
    } else {
        path.to_path_buf()
    };
    files::display_name(Some(&path))
}

/// `folder` as a row shows it: from "~" when it is the home folder or
/// inside it, whole otherwise.
pub fn shown_folder(folder: &Path, home: Option<&Path>) -> String {
    match home.and_then(|home| folder.strip_prefix(home).ok()) {
        Some(rest) if rest.as_os_str().is_empty() => "~".to_string(),
        Some(rest) => format!("~{}{}", std::path::MAIN_SEPARATOR, rest.display()),
        None => folder.display().to_string(),
    }
}

/// The player's home folder, which a row's folder starts from as "~".
pub fn home_folder() -> Option<PathBuf> {
    let name = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
    std::env::var_os(name)
        .map(PathBuf::from)
        .filter(|home| home.is_absolute())
}

/// The open Open recent submenu, beside File (visual-system.md, Submenus).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Submenu {
    /// Its rows, read when it opened.
    pub rows: Vec<Row>,
    /// The item its keys are on: a row, or Clear recent after them.
    pub highlight: Option<usize>,
    /// The keys opened it, so the pointer moving away does not close it
    /// (rule 6).
    pub by_keys: bool,
}

/// Where the pointer is, for the submenu's delays.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Hover {
    /// On no item of File or the submenu.
    #[default]
    Nowhere,
    /// On File's Open recent item.
    Item,
    /// On another item of File.
    Other,
    /// On an item of the submenu.
    Submenu,
}

/// A message for Open recent's submenu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Message {
    /// Open recent was chosen: open the submenu, opening File first when it
    /// is closed. From the keys the focus goes to its first item.
    Open {
        /// A key chose it, not the pointer.
        by_keys: bool,
    },
    /// A row was chosen.
    Pick(usize),
    /// Clear recent was chosen.
    Clear,
    /// Escape or Left in the submenu: it closes, and its item in File
    /// takes the focus back.
    Back,
    /// A click outside the submenu.
    Close,
    /// The pointer came onto an item of File or the submenu, or left one.
    Hovered(Hover),
    /// The pointer rested on Open recent for the open delay.
    OpenDue,
    /// The pointer was on another item of File for the close delay.
    CloseDue,
}

impl Message {
    /// True for a message that changes no patch: the submenu opening,
    /// closing, and following the pointer, and Clear recent. Only a row
    /// chosen opens one.
    pub(crate) fn keeps_patch(&self) -> bool {
        matches!(
            self,
            Self::Open { .. }
                | Self::Clear
                | Self::Back
                | Self::Close
                | Self::Hovered(_)
                | Self::OpenDue
                | Self::CloseDue
        )
    }
}

/// What a drop of `dropped` files comes to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Dropped {
    /// Open this patch. `several` says other files came with it.
    Open { path: PathBuf, several: bool },
    /// None of them is a patch.
    NoPatch,
}

/// The first patch among `dropped`, whatever comes before it.
pub fn dropped(files: &[PathBuf]) -> Dropped {
    let patch = files.iter().find(|path| {
        path.extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case(files::EXTENSION))
    });
    match patch {
        Some(path) => Dropped::Open {
            path: path.clone(),
            several: files.len() > 1,
        },
        None => Dropped::NoPatch,
    }
}

#[cfg(test)]
mod tests;
