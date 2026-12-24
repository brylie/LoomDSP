//! A wavetable slot in the inspector: the words of its row, the Table list,
//! and the Frame length list, and what a choice in each does
//! (`docs/design/wavetables.md`, Frame length and In the inspector).

use crate::App;
use kudelma_core::{BufferSpec, Builtin, ModuleId, SlotData, wavetable_frames, wavetable_length_choices};
use kudelma_host_desktop::audio_file::{Count, Loaded, Sound, count_text, memory_text};
use kudelma_host_desktop::audio_folder::Tables;
use kudelma_patch::data::name;
use serde::Serialize;
use std::sync::Arc;

/// The Table list's last choice, while a file is loaded. It is this label,
/// not the file's name.
pub(crate) const FROM_FILE: &str = "From file";

/// The Frame length list's choice for a frame that is the whole file.
pub(crate) const ONE_CYCLE: &str = "One cycle";

/// The lists of a wavetable slot's row.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TableRow {
    /// The Table list: the built-in tables in [`Builtin::ALL`]'s order, then
    /// [`FROM_FILE`] while a file is loaded.
    pub choices: Vec<&'static str>,
    /// The choice the slot holds.
    pub selected: usize,
    /// The Frame length list, while a file is loaded.
    pub lengths: Option<LengthRow>,
}

/// The Frame length list of a loaded table.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LengthRow {
    /// Each choice as the list shows it: `One cycle`, then `256 samples` and
    /// longer.
    pub choices: Vec<String>,
    /// The frame length of each choice, in samples. One cycle is the file's
    /// whole length.
    pub lengths: Vec<u32>,
    /// The choice the table plays in.
    pub selected: usize,
}

/// `1 frame` or `64 frames`.
pub(crate) fn frames_text(frames: usize) -> String {
    match frames {
        1 => "1 frame".to_string(),
        frames => format!("{} frames", count_text(frames as u64)),
    }
}

/// A frame length as the Frame length list shows it, for a file of
/// `samples` samples.
pub(crate) fn length_text(length: u32, samples: usize) -> String {
    if length as usize == samples {
        ONE_CYCLE.to_string()
    } else {
        format!("{} samples", count_text(u64::from(length)))
    }
}

/// What the status bar says once `file` is loaded into the wavetable slot
/// `label`: its frames and their length, what was changed on the way in, a
/// hint to change the length, and the samples at its end that are not a
/// whole frame (`docs/design/wavetables.md`, Words).
pub(crate) fn loaded_words(file: &str, label: &str, loaded: &Loaded, limits: &BufferSpec) -> String {
    let samples = loaded.buffer.source().frames();
    let length = length_of(&loaded.buffer, limits);
    let frames = wavetable_frames(samples, length);
    let mut parts = vec![if length as usize == samples {
        format!("{ONE_CYCLE}: 1 frame of {}", count_text(u64::from(length)))
    } else {
        format!("{} of {}", frames_text(frames), count_text(u64::from(length)))
    }];
    parts.extend(loaded.changes.texts());
    if loaded.changes.to_24_bits {
        parts.push("kept as 24 bits".to_string());
    }
    let mut text = format!(
        "Loaded {file} into {}: {}. Change Frame length if it sounds wrong.",
        name::quoted(label),
        parts.join(", ")
    );
    // Only an end shorter than a frame: a table longer than its frames can
    // hold plays its first ones, which the cut says.
    let unplayed = samples - frames * length as usize;
    if unplayed > 0 && unplayed < length as usize {
        text.push_str(&format!(
            " The last {} samples are not played.",
            count_text(unplayed as u64)
        ));
    }
    text
}

/// The bytes of the levels of `buffer` in a slot with `limits`.
pub(crate) fn levels_bytes(buffer: &kudelma_core::Buffer, limits: &BufferSpec) -> u64 {
    let levels = kudelma_core::wavetable_level_samples(buffer.source().frames(), length_of(buffer, limits));
    levels as u64 * std::mem::size_of::<f32>() as u64
}

/// The frame length that `buffer` plays in, in a slot with `limits`.
fn length_of(buffer: &kudelma_core::Buffer, limits: &BufferSpec) -> u32 {
    buffer
        .frame_length()
        .or(limits.frame_length)
        .unwrap_or(kudelma_core::WAVETABLE_FRAME)
}

/// The built-in table that `data` holds, or that an empty slot plays.
fn builtin_of(data: &SlotData, spec: &kudelma_core::DataSlotSpec) -> Option<Builtin> {
    match data {
        SlotData::Builtin(table) => Some(*table),
        SlotData::Empty => match spec.default {
            kudelma_core::DataDefault::Builtin(table) => Some(table),
            _ => Some(Builtin::Basic),
        },
        _ => None,
    }
}

impl App {
    /// The words of wavetable slot `index` of `module`, for what it holds
    /// in memory: `Basic, 4 frames`, `64 frames of 2,048, mono`, or
    /// `Building 64 frames` while its levels wait. `None` for any other
    /// slot, and for a file that is not in memory, whose words are those of
    /// any audio slot.
    pub(crate) fn table_words(&self, module: ModuleId, index: usize, data: &SlotData) -> Option<String> {
        let node = self.session.controller.graph().node(module)?;
        let spec = node.descriptor.data.get(index)?;
        let limits = spec.buffer().filter(|limits| limits.wavetable)?;
        if let Some(table) = builtin_of(data, spec) {
            if let Some(unknown) = self.unknown_table(module, index) {
                return Some(format!(
                    "Unknown table {}: plays {}",
                    name::quoted(&unknown),
                    table.name()
                ));
            }
            return Some(format!("{}, {}", table.name(), frames_text(table.frames())));
        }
        let SlotData::Buffer(buffer) = data else {
            return None;
        };
        let samples = buffer.source().frames();
        let length = length_of(buffer, limits);
        let frames = frames_text(wavetable_frames(samples, length));
        if self.build_failure(module, index).is_some() {
            return Some(format!("Could not build {frames}"));
        }
        if self.session.controller.levels_wait(module, index) {
            return Some(format!("Building {frames}"));
        }
        let channels = if buffer.channels() == 1 { "mono" } else { "stereo" };
        Some(format!("{frames} of {}, {channels}", count_text(u64::from(length))))
    }

    /// The lists of wavetable slot `index` of `module`, or `None` for any
    /// other slot.
    pub(crate) fn table_row(&self, module: ModuleId, index: usize, data: &SlotData) -> Option<TableRow> {
        let node = self.session.controller.graph().node(module)?;
        let spec = node.descriptor.data.get(index)?;
        let limits = spec.buffer().filter(|limits| limits.wavetable)?;
        let mut choices: Vec<&'static str> = Builtin::ALL.iter().map(|table| table.name()).collect();
        if let Some(table) = builtin_of(data, spec) {
            let selected = Builtin::ALL.iter().position(|&t| t == table).unwrap_or(0);
            return Some(TableRow {
                choices,
                selected,
                lengths: None,
            });
        }
        // A file: From file, and its Frame length list while it is in memory.
        choices.push(FROM_FILE);
        let selected = choices.len() - 1;
        let lengths = match data {
            SlotData::Buffer(buffer) => {
                let samples = buffer.source().frames();
                let lengths = wavetable_length_choices(samples);
                let current = length_of(buffer, limits);
                Some(LengthRow {
                    choices: lengths.iter().map(|&length| length_text(length, samples)).collect(),
                    selected: lengths.iter().position(|&length| length == current).unwrap_or(0),
                    lengths,
                })
            }
            _ => None,
        };
        Some(TableRow {
            choices,
            selected,
            lengths,
        })
    }

    /// The name of the built-in table that wavetable slot `index` of
    /// `module` names and this version does not know, kept as text.
    pub(crate) fn unknown_table(&self, module: ModuleId, index: usize) -> Option<String> {
        let node = self.session.controller.graph().node(module)?;
        let spec = node.descriptor.data.get(index)?;
        kudelma_patch::data::unknown_table(node.raw_data.get(spec.name)?)
    }

    /// What to say of each wavetable slot of the patch that names a table
    /// this version does not know, once it opens:
    /// `Wavetable "Table": this version does not know the table "wobble". It
    /// plays Basic, and saving keeps the name.`
    pub(crate) fn unknown_table_notes(&self) -> Vec<String> {
        let graph = self.session.controller.graph();
        let mut notes = Vec::new();
        for (id, node) in graph.nodes() {
            for (index, spec) in node.descriptor.data.iter().enumerate() {
                let Some(unknown) = self.unknown_table(id, index) else {
                    continue;
                };
                let Some(data) = node.data(index) else { continue };
                let plays = builtin_of(data, spec).unwrap_or(Builtin::Basic);
                notes.push(format!(
                    "{} {}: this version does not know the table {}. It plays {}, and saving keeps the name.",
                    self.module_name(id),
                    name::quoted(spec.label),
                    name::quoted(&unknown),
                    plays.name()
                ));
            }
        }
        notes
    }

    /// A choice in the Table list of slot `index` of `module`: a built-in
    /// table replaces what the slot holds, with no question, as one undo
    /// step, **change table of Wavetable**. Choosing From file, or the table
    /// it holds, changes nothing, unless the slot names a table this version
    /// does not know: the choice then replaces that name, so the warning
    /// goes.
    pub(crate) fn choose_table(&mut self, module: ModuleId, index: usize, choice: usize) {
        let Some(&table) = Builtin::ALL.get(choice) else {
            return;
        };
        let Some(node) = self.session.controller.graph().node(module) else {
            return;
        };
        let Some(data) = node.data(index) else {
            return;
        };
        let Some(spec) = node.descriptor.data.get(index) else {
            return;
        };
        let name_kept = self.unknown_table(module, index).is_some();
        if builtin_of(data, spec) == Some(table) && !name_kept {
            return;
        }
        let slot_name = spec.name;
        if let Some(why) = self.table_refusal(module, index, &SlotData::Builtin(table)) {
            self.alerts.warn(format!("Cannot change table: {why}"));
            return;
        }
        let name = self.module_name(module);
        self.session.step_name = Some(format!("change table of {name}"));
        let set = match name_kept {
            true => self.set_forgetting_raw(module, index, slot_name, SlotData::Builtin(table)),
            false => self.set_module_data(module, index, SlotData::Builtin(table)),
        };
        match set {
            Ok(()) => self.wait_for_build(module, index, None),
            Err(error) => {
                self.session.step_name = None;
                self.alerts.warn(error.to_string());
            }
        }
    }

    /// A choice in the Frame length list of slot `index` of `module`: the
    /// same audio, in frames of `length`, as one undo step, **change frame
    /// length of Wavetable**. Its levels are built again from the original.
    pub(crate) fn choose_frame_length(&mut self, module: ModuleId, index: usize, length: u32) {
        let Some(node) = self.session.controller.graph().node(module) else {
            return;
        };
        let Some(SlotData::Buffer(buffer)) = node.data(index) else {
            return;
        };
        let Some(limits) = node.descriptor.data.get(index).and_then(|spec| spec.buffer()) else {
            return;
        };
        if !limits.wavetable || length_of(buffer, limits) == length {
            return;
        }
        if !wavetable_length_choices(buffer.source().frames()).contains(&length) {
            return;
        }
        let value = SlotData::Buffer(Arc::new(buffer.with_frame_length(Some(length))));
        if let Some(why) = self.table_refusal(module, index, &value) {
            self.alerts.warn(format!("Cannot change frame length: {why}"));
            return;
        }
        let name = self.module_name(module);
        self.session.step_name = Some(format!("change frame length of {name}"));
        match self.set_module_data(module, index, value) {
            Ok(()) => self.wait_for_build(module, index, None),
            Err(error) => {
                self.session.step_name = None;
                self.alerts.warn(error.to_string());
            }
        }
    }

    /// Why wavetable slot `index` of `module` has no room to hold `value`, if
    /// it has none: its levels would take the patch past a limit. The slot's
    /// own place is counted as it would be, and a built-in table that some
    /// place plays already adds nothing (`docs/design/wavetables.md`, rules
    /// 27 and 28).
    fn table_refusal(&self, module: ModuleId, index: usize, value: &SlotData) -> Option<String> {
        let session = &self.session;
        let controller = &session.controller;
        let spec = controller.graph().node(module)?.descriptor.data.get(index)?;
        let limits = spec.buffer()?;
        let place = session.hierarchy.data_place(module, spec.name)?;
        let rate = controller.config().sample_rate;
        let store = &session.audio.store;
        let mut places = store.places(self.current_patch(), controller.registry(), rate);
        let now = Count::of(places.clone(), &store.limits);
        places.retain(|other| other.place != place);
        let (needs, levels) = match value {
            SlotData::Buffer(buffer) => {
                let length = length_of(buffer, limits);
                places.push(store.place_of(&place, buffer, limits, spec.saved, rate));
                (
                    "its levels need",
                    kudelma_core::wavetable_level_samples(buffer.source().frames(), length),
                )
            }
            SlotData::Builtin(table) => {
                if !places.iter().any(|other| other.sound == Sound::Builtin(*table)) {
                    let mut tables = Tables::default();
                    tables.add(*table);
                    places.extend(tables.places());
                }
                (
                    "its built-in wavetable needs",
                    kudelma_core::builtin_level_samples(*table),
                )
            }
            _ => return None,
        };
        let then = Count::of(places, &store.limits);
        let limit = then.amounts.past_more(&now.amounts, &store.limits)?;
        let bytes = levels as u64 * std::mem::size_of::<f32>() as u64;
        Some(format!("{needs} about {}, and {limit}", memory_text(bytes)))
    }

    /// [`App::set_module_data`], and in the same step lets go of the text
    /// that slot `name` of `module` and its copies keep.
    fn set_forgetting_raw(
        &mut self,
        module: ModuleId,
        index: usize,
        name: &str,
        value: SlotData,
    ) -> Result<(), kudelma_core::KudelmaError> {
        let copies = self.session.hierarchy.copies_of(module);
        let ids: Vec<ModuleId> = std::iter::once(module)
            .chain(copies.iter().map(|&(id, _)| id))
            .collect();
        let changes = ids.iter().map(|&id| (id, index, value.clone())).collect();
        let mut sent = Ok(());
        self.edit(|app| {
            let controller = &mut app.session.controller;
            for &id in &ids {
                let Some(node) = controller.graph().node(id) else {
                    continue;
                };
                let mut raw = node.raw_data.clone();
                if raw.remove(name).is_some()
                    && let Err(error) = controller.set_raw_data(id, raw)
                {
                    sent = Err(error);
                    return;
                }
            }
            sent = controller.set_data_all(changes);
        });
        sent
    }
}
