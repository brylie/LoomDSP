//! Importing a Scala file into a tuning slot, and clearing it
//! (`docs/design/scale-and-tuning.md`, Import; `docs/design/module-data.md`,
//! Tunings). The Scala and Tuning module's `tuning` slot is the only one
//! today: an import sets it and picks Imported, in one undo step.

use crate::App;
use kudelma_core::{DataKind, ImportedTuning, ModuleId, SlotData, param, text::is_hidden};
use kudelma_host_desktop::scala_file::{ScalaReadError, read_scala};
use kudelma_modules::pitch;
use kudelma_patch::data::name;
use kudelma_theory::scala::{PitchError, ScalaError, ScalaFile, ScalaReason};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// What a player does with a tuning slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Message {
    /// **Import Scala file**: asks which file.
    Import {
        /// The module.
        module: u32,
        /// Its tuning slot.
        index: usize,
    },
    /// **Clear**: empties the slot.
    Clear {
        /// The module.
        module: u32,
        /// Its tuning slot.
        index: usize,
    },
}

/// What a slot's tuning choice plays with nothing imported, in the status
/// line: picking Imported before any import.
pub(crate) const NONE_YET: &str =
    "No tuning imported yet. Playing 12 equal. Use Import Scala file, near the end of the inspector.";

/// What follows every refusal.
const UNCHANGED: &str = "The tuning is unchanged.";

impl App {
    /// Handles a message about a tuning slot.
    pub(crate) fn tuning_message(&mut self, message: Message) {
        match message {
            Message::Import { module, index } => self.choose_tuning(ModuleId(module), index),
            Message::Clear { module, index } => self.clear_tuning(ModuleId(module), index),
        }
    }

    /// Whether `index` of `module` is a tuning slot.
    fn is_tuning_slot(&self, module: ModuleId, index: usize) -> bool {
        let node = self.session.controller.graph().node(module);
        node.and_then(|node| node.descriptor.data.get(index))
            .is_some_and(|spec| spec.kind == DataKind::Tuning)
    }

    /// **Import Scala file**: asks which file. A script cannot answer a file
    /// dialog, so the control channel is told so.
    fn choose_tuning(&mut self, module: ModuleId, index: usize) {
        if !self.is_tuning_slot(module, index) {
            return;
        }
        if !self.control.is_empty() {
            self.alerts
                .warn("Import Scala file opens a file dialog, which a script cannot answer.".to_string());
            return;
        }
        let folder = self.dialog_folder();
        let waiting = crate::dialogs::Waiting::ImportTuning { module, index };
        self.ask_file(waiting, crate::files::scala_request(folder.as_deref()));
    }

    /// The answer to the Import Scala file dialog: reads the file and, when
    /// it makes a tuning, puts it in the slot and picks Imported, as one undo
    /// step. A refusal changes nothing, says why, and puts the focus back on
    /// the button.
    pub(crate) fn tuning_chosen(&mut self, module: ModuleId, index: usize, path: PathBuf) {
        if !self.is_tuning_slot(module, index) {
            return;
        }
        let imported = read_scala(&path)
            .map_err(|error| refusal(&path, &error))
            .and_then(|file| {
                let name = name_of(&file, &path);
                let pitches: Vec<&str> = file.pitches().iter().map(|pitch| pitch.token()).collect();
                // A file that reads makes a tuning, as a patch's own text does.
                ImportedTuning::new(&name, &pitches).map_err(|_| not_scala(&path))
            });
        let imported = match imported {
            Ok(imported) => imported,
            Err(text) => {
                self.alerts.warn(text);
                let button = crate::inspector::ids::import_tuning(
                    &crate::inspector::ids::panel(module.0),
                    self.slot_name(module, index),
                );
                self.effect(kudelma_ui::Effects::focus(button));
                return;
            }
        };
        let said = format!(
            "Imported {}: {}.",
            name::quoted(imported.name()),
            notes(imported.tuning().count())
        );
        let value = SlotData::Tuning(Arc::new(imported));
        let copies = self.session.hierarchy.copies_of(module).to_vec();
        let changes = std::iter::once(module)
            .chain(copies.iter().map(|&(id, _)| id))
            .map(|id| (id, index, value.clone()))
            .collect();
        let choice = self.imported_choice(module);
        let mut sent = Ok(());
        self.edit(|app| {
            sent = app.session.controller.set_data_all(changes);
            if let (Ok(()), Some((param, imported))) = (&sent, choice) {
                app.set_param(module.0, param, imported);
            }
        });
        match sent {
            Ok(()) => self.alerts.announce(said),
            Err(error) => self.alerts.warn(error.to_string()),
        }
    }

    /// **Clear**: empties the slot, in one undo step. The choice stays, so
    /// Imported then plays 12 equal, as before any import, and the focus
    /// goes to Import Scala file, as Clear is gone.
    fn clear_tuning(&mut self, module: ModuleId, index: usize) {
        if !self.is_tuning_slot(module, index) {
            return;
        }
        let Some(name) = self.imported(module, index).map(|tuning| tuning.name().to_string()) else {
            return;
        };
        if let Err(error) = self.set_module_data(module, index, SlotData::Empty) {
            self.alerts.warn(error.to_string());
            return;
        }
        self.alerts
            .announce(format!("Cleared {}. Imported plays 12 equal.", name::quoted(&name)));
        let button = crate::inspector::ids::import_tuning(
            &crate::inspector::ids::panel(module.0),
            self.slot_name(module, index),
        );
        self.effect(kudelma_ui::Effects::focus(button));
    }

    /// The name of data slot `index` of `module`, which its UI ID is made
    /// from.
    fn slot_name(&self, module: ModuleId, index: usize) -> &'static str {
        let node = self.session.controller.graph().node(module);
        node.and_then(|node| node.descriptor.data.get(index))
            .map_or("", |spec| spec.name)
    }

    /// The `tuning` parameter of `module` and the value of its Imported
    /// choice, when `module` is the Scale and Tuning module.
    fn imported_choice(&self, module: ModuleId) -> Option<(usize, f32)> {
        let node = self.session.controller.graph().node(module)?;
        let tuning = param!(pitch::SCALE, "tuning");
        tuning
            .is_of(node.descriptor)
            .then(|| tuning.index())
            .map(|param| (param, pitch::IMPORTED as f32))
    }

    /// The tuning data slot `index` of `module` holds, if any.
    pub(crate) fn imported(&self, module: ModuleId, index: usize) -> Option<&Arc<ImportedTuning>> {
        self.session.controller.graph().node(module)?.data(index)?.tuning()
    }

    /// The tuning `module`'s first tuning slot holds, if any: the one the
    /// Scale and Tuning module plays when Imported is picked.
    pub(crate) fn module_tuning(&self, module: ModuleId) -> Option<&Arc<ImportedTuning>> {
        let node = self.session.controller.graph().node(module)?;
        let index = node
            .descriptor
            .data
            .iter()
            .position(|spec| spec.kind == DataKind::Tuning)?;
        self.imported(module, index)
    }

    /// The name of every module's imported tuning, which its Tuning select
    /// says: the canvas's nodes change with them.
    pub(crate) fn imported_names(&self) -> Vec<(ModuleId, &str)> {
        let graph = self.session.controller.graph();
        graph
            .nodes()
            .filter(|(_, node)| node.descriptor.id == kudelma_core::SCALE_MODULE)
            .filter_map(|(id, _)| self.module_tuning(id).map(|tuning| (id, tuning.name())))
            .collect()
    }

    /// Whether `module`'s parameter `index` now picks Imported with nothing
    /// imported: then the status line says what plays.
    pub(crate) fn plays_no_import(&self, module: ModuleId, index: usize) -> bool {
        let Some((param, imported)) = self.imported_choice(module) else {
            return false;
        };
        let node = self.session.controller.graph().node(module);
        let picked = node.is_some_and(|node| node.params.get(index).is_some_and(|value| value.round() == imported));
        param == index && picked && self.module_tuning(module).is_none()
    }

    /// What the tuning select of `module` says to a screen reader while it
    /// picks Imported: `Imported, none yet`, or `Imported: Werckmeister III`.
    pub(crate) fn imported_words(&self, module: ModuleId, index: usize) -> Option<String> {
        let (param, imported) = self.imported_choice(module)?;
        let node = self.session.controller.graph().node(module)?;
        let picked = node.params.get(index).is_some_and(|value| value.round() == imported);
        (param == index && picked).then(|| match self.module_tuning(module) {
            Some(tuning) => format!("Imported: {}", tuning.name()),
            None => "Imported, none yet".to_string(),
        })
    }
}

/// `12 notes`, or `1 note`.
pub(crate) fn notes(count: usize) -> String {
    if count == 1 {
        "1 note".to_string()
    } else {
        format!("{count} notes")
    }
}

/// The name of the tuning in `file`: its description, or the file's name
/// without `.scl` when the description is empty.
fn name_of(file: &ScalaFile, path: &Path) -> String {
    let description = file.description();
    if description.chars().all(|c| c.is_whitespace() || is_hidden(c)) {
        let stem = path.file_stem().unwrap_or_default().to_string_lossy();
        stem.into_owned()
    } else {
        description.to_string()
    }
}

/// The status line's words for a file that is not a Scala file.
fn not_scala(path: &Path) -> String {
    format!(
        "{} does not look like a Scala file. Pick a .scl file. {UNCHANGED}",
        name::quoted(&file_name(path))
    )
}

/// The file's own name, with no folder.
fn file_name(path: &Path) -> String {
    path.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

/// The status line's words for a file that was not imported.
pub(crate) fn refusal(path: &Path, error: &ScalaReadError) -> String {
    let file = name::quoted(&file_name(path));
    match error {
        ScalaReadError::NotScala => not_scala(path),
        ScalaReadError::Unreadable(_) => format!("Could not read {file}. {UNCHANGED}"),
        ScalaReadError::Refused(error) => format!("Could not import {file}. {} {UNCHANGED}", line_words(error)),
    }
}

/// One refusal in words, with its line: `Line 7: "abc" is not a pitch. …`.
pub(crate) fn line_words(error: &ScalaError) -> String {
    let what = match &error.reason {
        ScalaReason::NotText => return "The file is not text.".to_string(),
        ScalaReason::NoCount => "expected a number of notes, such as 12.".to_string(),
        ScalaReason::NoNotes => "the file says 0 notes. A tuning needs at least 1.".to_string(),
        ScalaReason::TooManyNotes(count) => {
            format!("the file says {} notes. Kudelma holds at most 64.", name::shown(count))
        }
        ScalaReason::Pitch(token, problem) => {
            let token = name::quoted(token);
            match problem {
                PitchError::NotAPitch => {
                    format!("{token} is not a pitch. Write cents with a point (701.955) or a ratio (3/2).")
                }
                PitchError::ZeroDenominator => format!("{token} divides by zero."),
                PitchError::ZeroNumerator => format!("{token} is not a pitch above zero."),
                PitchError::NumberTooLarge => format!("{token} has a number too large to read."),
                PitchError::AboveLimit => format!("{token} is higher than 64 octaves, the most Kudelma holds."),
            }
        }
        ScalaReason::NotAboveUnison => {
            "this pitch is not above 1/1. Kudelma needs pitches in rising order, above 1/1.".to_string()
        }
        ScalaReason::NotRising => {
            "this pitch is not above the one before. Kudelma needs pitches in rising order.".to_string()
        }
        ScalaReason::PeriodNotHighest => {
            "the last pitch is the period, and it must be higher than every other pitch.".to_string()
        }
        ScalaReason::PeriodTooSmall => {
            "the period is under 1 cent. Kudelma needs a period of at least 1 cent.".to_string()
        }
        ScalaReason::TooFewPitches { count, found } => match found {
            0 => format!("the file says {}, but no pitches follow.", notes(*count)),
            1 => format!("the file says {}, but only 1 pitch follows.", notes(*count)),
            found => format!("the file says {}, but only {found} pitches follow.", notes(*count)),
        },
        ScalaReason::ExtraPitch { count } => {
            format!("the file says {}, so this extra pitch is not expected.", notes(*count))
        }
    };
    match error.line {
        Some(line) => format!("Line {line}: {what}"),
        None => capitalised(&what),
    }
}

/// `text` with its first letter in capitals.
fn capitalised(text: &str) -> String {
    let mut chars = text.chars();
    chars
        .next()
        .map_or_else(String::new, |first| first.to_uppercase().chain(chars).collect())
}

#[cfg(test)]
mod tests;
