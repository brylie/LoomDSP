//! What loaded differently from the file.
//!
//! [`crate::Patch::load_into`] still loads a patch with these, and returns
//! them so the app and the command line can tell the user. Callers match on
//! the variant, never on the text, so the wording can change freely.

use crate::DataIssue;
use crate::PanelRepair;
use crate::data::name::{quoted, shown, visible};
use kudelma_core::ParamRange;
use std::collections::BTreeSet;
use std::fmt;

/// How serious a [`LoadWarning`] is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoadLevel {
    /// Part of the patch will not play as it was made
    /// (`docs/design/unknown-modules.md`). `kudelma render` says `warning:`.
    Warning,
    /// The patch plays as made, but something was adjusted. `kudelma render`
    /// says `note:`.
    Note,
}

/// How many of a panel's repairs, or of the values that moved, a note lists
/// before it counts the rest.
/// What the status line says of panels an edit outgrew has the same limit.
pub(crate) const LISTED_REPAIRS: usize = 3;

/// Why a saved control range was not kept (control-ranges.md, rule 7).
#[derive(Debug, Clone, PartialEq)]
pub enum RangeReason {
    /// The parameter offers the range, but it does not hold the saved value.
    DoesNotHold {
        /// The saved value, clamped to the parameter.
        value: f32,
    },
    /// The parameter does not offer the range.
    NotOffered,
}

/// One thing that loaded differently from the file.
#[derive(Debug, Clone, PartialEq)]
pub enum LoadWarning {
    /// Modules whose kind this build does not have load as silent
    /// placeholders (`docs/design/unknown-modules.md`).
    UnknownModules {
        /// The kind of each unknown module, in file order. A kind used by
        /// two modules is listed twice.
        kinds: Vec<String>,
    },
    /// The patch had no Transport, so one was added (`docs/design/clock.md`).
    TransportAdded {
        /// The new Transport's module ID.
        module: u32,
    },
    /// Data in the file that is not kept, so a save loses it
    /// (`docs/design/module-data.md`).
    DataNotKept {
        /// The module's ID in the patch.
        module: u32,
        /// The data slot's name.
        slot: String,
        /// Why it is not kept.
        reason: crate::Refusal,
    },
    /// Data that a module did not get as the file has it, cuts first.
    Data {
        /// What each slot did not get.
        issues: Vec<DataIssue>,
        /// Whether saving the patch loses what was cut.
        lost: bool,
    },
    /// The patch would make a file too large to open again, so it cannot be saved
    /// as it is (`docs/design/files.md`).
    TooLargeToSave,
    /// A saved range on a parameter that offers no ranges is ignored.
    RangeIgnored {
        /// The module's ID in the patch.
        module: u32,
        /// The parameter's name.
        param: String,
    },
    /// A saved range was not kept; the parameter loads with another.
    RangeNotKept {
        /// The module's ID in the patch.
        module: u32,
        /// The parameter's name.
        param: String,
        /// The range in the file.
        saved: ParamRange,
        /// Why it was not kept.
        reason: RangeReason,
        /// The range the parameter loads with.
        loaded: ParamRange,
    },
    /// Two parameters share one range, and the saved ranges do not hold
    /// both values (control-ranges.md, Ranges on a range widget). Said once
    /// for the pair.
    SharedRangeNotKept {
        /// The module's ID in the patch.
        module: u32,
        /// The first parameter of the pair.
        param: String,
        /// The second parameter of the pair.
        partner: String,
        /// The range both load with.
        loaded: ParamRange,
    },
    /// Something inside a sub-patch definition loaded differently. The
    /// inner module IDs are the definition's own.
    InSubPatch {
        /// The definition's name.
        name: String,
        /// What loaded differently inside it.
        warning: Box<LoadWarning>,
    },
    /// Linked sub-patches whose library file differed from their stored
    /// copy, so the copy was replaced (`docs/design/sub-patches.md`, Linked
    /// library items).
    LibraryRefreshed {
        /// The refreshed sub-patches' names, in table order.
        names: Vec<String>,
    },
    /// A linked sub-patch's library file is missing, so its stored copy
    /// is used (sub-patches.md, rule 5: a patch always opens).
    LibraryMissing {
        /// The sub-patch's name.
        name: String,
        /// The library path the definition names.
        path: String,
    },
    /// A linked sub-patch's library file does not load, so its stored copy
    /// is used.
    LibraryUnreadable {
        /// The sub-patch's name.
        name: String,
        /// The library path the definition names.
        path: String,
        /// Why the file does not load.
        reason: String,
    },
    /// Linked library items that were not read, as the patch links too many, or they
    /// are too large. Their stored copies are used.
    LibraryNotRead {
        /// The name of the first one.
        name: String,
        /// How many more there are.
        more: usize,
    },
    /// A linked sub-patch's library file has more audio than the patch has room
    /// for, so its stored copy is used.
    LibraryTooMuchAudio {
        /// The sub-patch's name.
        name: String,
    },
    /// A refreshed library file no longer has a port or an exposed
    /// parameter the patch used, so what named it was removed
    /// (sub-patches.md, Linked library items).
    LinkDropped {
        /// The sub-patch's name.
        name: String,
        /// The port or exposed name the file no longer has.
        item: String,
        /// What was removed: `cable`, `assignment`, `MIDI mapping`, or
        /// `exposed parameter`.
        what: &'static str,
    },
    /// A chain of library links came back to a file already on it, so the
    /// linked sub-patch kept its stored copy (sub-patches.md, Patch file;
    /// rule 5).
    LibraryLoop {
        /// The sub-patch's name.
        name: String,
        /// The sub-patches along the loop, first to last.
        path: Vec<String>,
    },
    /// The refreshed library files could not be used together, so every
    /// linked sub-patch kept its stored copy (sub-patches.md, rule 5).
    LibraryNotUsed {
        /// Why the refreshed patch does not load.
        reason: String,
    },
    /// A patch-wide module (the Transport, or the Scale and Tuning module)
    /// in a file inserted or refreshed as a sub-patch was left out, and its
    /// cables became ports on the tile (sub-patches.md, rule 8).
    PatchWideLeftOut {
        /// The sub-patch's name.
        name: String,
        /// What was left out, as the player knows it: `Transport`.
        module: String,
        /// What its cables carried, for the advice: `clock` or `pitch`.
        /// `None` when it had no cables, so no port was made.
        ports: Option<&'static str>,
    },
    /// A saved panel did not match what its surface exposes, so it was put
    /// right (`docs/design/panels.md`, Saved format). The file keeps its own
    /// until the patch is saved.
    PanelRepaired {
        /// The sub-patch's name, or `None` for the front panel.
        name: Option<String>,
        /// What was put right.
        repairs: Vec<PanelRepair>,
    },
    /// The values behind some items on the front panel were outside their
    /// parameters' own ranges, so each was moved to the nearest end
    /// (panels.md, Values on the front panel).
    ValuesMoved(Vec<MovedValue>),
}

/// A value behind an item on the front panel that was moved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MovedValue {
    /// The item's name.
    pub name: String,
    /// The saved value, with its unit.
    pub saved: String,
    /// The value the patch plays, with its unit.
    pub loaded: String,
    /// True when the saved value was above the range, false below it.
    pub above: bool,
}

impl fmt::Display for MovedValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let side = if self.above { "above" } else { "below" };
        let Self {
            name, saved, loaded, ..
        } = self;
        let name = shown(name);
        write!(f, "{name} was {saved}, {side} its range, set to {loaded}.")
    }
}

impl LoadWarning {
    /// True for something put right that the next save writes, so the patch
    /// has changed since the file.
    pub fn is_repair(&self) -> bool {
        matches!(self, Self::PanelRepaired { .. } | Self::ValuesMoved(_))
    }

    /// The warning about `issues`, if there are any. `lost` when the next save
    /// loses what was cut, because no other file has it.
    pub fn data(issues: Vec<DataIssue>, lost: bool) -> Option<Self> {
        (!issues.is_empty()).then_some(Self::Data { issues, lost })
    }

    /// The warning about library items that were not read, if there are any: the path of
    /// each in the library, and its name.
    pub fn not_read(items: Vec<(String, String)>) -> Option<Self> {
        let paths: BTreeSet<&String> = items.iter().map(|(path, _)| path).collect();
        let more = paths.len().checked_sub(1)?;
        let name = items.into_iter().next()?.1;
        Some(Self::LibraryNotRead { name, more })
    }

    /// How serious it is.
    pub fn level(&self) -> LoadLevel {
        match self {
            Self::UnknownModules { .. } | Self::DataNotKept { .. } | Self::Data { .. } | Self::TooLargeToSave => {
                LoadLevel::Warning
            }
            Self::InSubPatch { warning, .. } => warning.level(),
            _ => LoadLevel::Note,
        }
    }
}

/// What the player reads. It names things from a file, so no character in it is
/// hidden.
impl fmt::Display for LoadWarning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&visible(&Text(self).to_string()))
    }
}

/// A warning as its names are written in the file.
struct Text<'a>(&'a LoadWarning);

impl fmt::Display for Text<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        use LoadWarning as Warning;
        match self.0 {
            Warning::UnknownModules { kinds } => {
                let mut distinct: Vec<&String> = Vec::new();
                for kind in kinds {
                    if !distinct.contains(&kind) {
                        distinct.push(kind);
                    }
                }
                let names = distinct
                    .iter()
                    .take(3)
                    .map(|kind| format!("`{}`", shown(kind)))
                    .collect::<Vec<_>>()
                    .join(", ");
                let more = distinct.len().saturating_sub(3);
                let extra = if more > 0 {
                    format!(" and {more} more")
                } else {
                    String::new()
                };
                // Modules and kinds are counted apart: five copies of one
                // missing module read "5 modules of 1 kind".
                let count = match (kinds.len(), distinct.len()) {
                    (1, _) => "1 module is".to_string(),
                    (modules, k) if modules == k => format!("{modules} modules are"),
                    (modules, 1) => format!("{modules} modules of 1 kind are"),
                    (modules, k) => format!("{modules} modules of {k} kinds are"),
                };
                // No old-to-new lookup: before the first release a module
                // that was renamed is simply unknown (ADR-0075).
                write!(
                    f,
                    "{count} not in this version: {names}{extra}. They make no sound. Their settings are kept when you save. A newer Kudelma may have them, or they were renamed."
                )
            }
            Warning::TransportAdded { module } => write!(
                f,
                "the patch had no Transport, so one was added as module {module} (120 BPM, 4/4, running)"
            ),
            Warning::DataNotKept { module, slot, reason } => {
                let slot = shown(slot);
                write!(
                    f,
                    "module {module}: its data \"{slot}\" is not kept, because {reason}. Saving the patch loses it."
                )
            }
            Warning::Data { issues, lost } => {
                /// Most issues that are said one by one.
                const MOST: usize = 3;
                let said: Vec<String> = issues.iter().take(MOST).map(ToString::to_string).collect();
                f.write_str(&said.join("; "))?;
                if issues.len() > MOST {
                    write!(f, "; and {} more", issues.len() - MOST)?;
                }
                if *lost && issues.iter().any(DataIssue::is_cut) {
                    f.write_str(". Saving the patch loses what did not fit.")?;
                }
                Ok(())
            }
            Warning::TooLargeToSave => f.write_str(
                "the patch is too large to save, because its file would be larger than 64 MB. Make it smaller to save your changes.",
            ),
            Warning::RangeIgnored { module, param } => write!(
                f,
                "module {module}: parameter `{}` offers no ranges, so its saved range is ignored",
                shown(param)
            ),
            Warning::RangeNotKept {
                module,
                param,
                saved,
                reason,
                loaded,
            } => {
                let why = match reason {
                    RangeReason::DoesNotHold { value } => format!("does not hold its value {value}"),
                    RangeReason::NotOffered => "it does not offer".to_string(),
                };
                let param = shown(param);
                write!(
                    f,
                    "module {module}: parameter `{param}` was saved with range {saved}, which {why}; it loads with {loaded}"
                )
            }
            Warning::SharedRangeNotKept {
                module,
                param,
                partner,
                loaded,
            } => write!(
                f,
                "module {module}: parameters `{}` and `{}` share a range, and the saved ranges do not hold both values; they load with {loaded}",
                shown(param),
                shown(partner)
            ),
            Warning::InSubPatch { name, warning } => write!(f, "in sub-patch \"{}\": {warning}", shown(name)),
            Warning::LibraryRefreshed { names } => {
                let names: Vec<String> = names.iter().map(|name| shown(name)).collect();
                write!(f, "Updated from the library: {}.", names.join(", "))
            }
            Warning::LibraryMissing { name, path } => {
                let (name, path) = (shown(name), shown(path));
                write!(
                    f,
                    "{name}: the library file \"{path}\" is missing, so its stored copy is used."
                )
            }
            Warning::LibraryUnreadable { name, path, reason } => {
                let (name, path) = (shown(name), shown(path));
                write!(
                    f,
                    "{name}: the library file \"{path}\" does not load ({reason}), so its stored copy is used."
                )
            }
            Warning::LibraryNotRead { name, more } => {
                write!(f, "Not read: {}", quoted(name))?;
                match more {
                    0 => {}
                    1 => f.write_str(" and 1 more library item")?,
                    more => write!(f, " and {more} more library items")?,
                }
                f.write_str(". The patch links too many library items, or they are too large. Their stored copies are used.")
            }
            Warning::LibraryTooMuchAudio { name } => write!(
                f,
                "{} in the library now has too much audio for this patch, so the patch keeps its own copy.",
                quoted(name)
            ),
            Warning::LinkDropped { name, item, what } => {
                let (name, item) = (shown(name), shown(item));
                write!(
                    f,
                    "{name}: the library file no longer has \"{item}\"; its {what} was removed."
                )
            }
            Warning::LibraryLoop { name, path } => write!(
                f,
                "{}: the library links loop ({}), so its stored copy is used.",
                shown(name),
                path.iter().map(|name| shown(name)).collect::<Vec<_>>().join(" › ")
            ),
            Warning::LibraryNotUsed { reason } => write!(
                f,
                "The library's changes could not be used ({reason}), so the stored copies are used."
            ),
            Warning::PatchWideLeftOut {
                name,
                module,
                ports: Some(ports),
            } => {
                let (name, module) = (shown(name), shown(module));
                write!(f, "{name}: its {module} was left out; connect its {ports} ports.")
            }
            Warning::PatchWideLeftOut {
                name,
                module,
                ports: None,
            } => write!(f, "{}: its {} was left out.", shown(name), shown(module)),
            Warning::PanelRepaired { name, repairs } => {
                let listed = repairs
                    .iter()
                    .take(LISTED_REPAIRS)
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join("; ");
                let more = match repairs.len().saturating_sub(LISTED_REPAIRS) {
                    0 => String::new(),
                    more => format!("; and {more} more"),
                };
                match name {
                    Some(name) => write!(f, "{}: its panel was put right: {listed}{more}.", shown(name))?,
                    None => write!(f, "The front panel was put right: {listed}{more}.")?,
                }
                Ok(())
            }
            Warning::ValuesMoved(moved) => {
                let listed: Vec<String> = moved.iter().take(LISTED_REPAIRS).map(ToString::to_string).collect();
                write!(f, "{}", listed.join(" "))?;
                match moved.len().saturating_sub(LISTED_REPAIRS) {
                    0 => Ok(()),
                    1 => write!(f, " 1 more value was outside its range and was set to the nearest end."),
                    more => write!(
                        f,
                        " {more} more values were outside their ranges and were set to the nearest end."
                    ),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
