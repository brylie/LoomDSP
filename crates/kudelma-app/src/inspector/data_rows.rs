//! The inspector's rows for a module's data slots: audio, text, and tunings
//! (module-data.md).

use super::{BufferRow, TextRow, TuningRow, row_plays, with_left_channel};
use crate::App;
use kudelma_core::ModuleId;

impl App {
    /// The audio slots of a module. A slot that is never saved is the
    /// module's own, and has no row, and a slot that its module's mode does
    /// not use is hidden (ADR-0030), as the LFO's table is on shapes 0 to 4.
    pub(super) fn buffer_rows(&self, node: &kudelma_core::Node, id: ModuleId) -> Vec<BufferRow> {
        let slots = node.descriptor.data.iter().enumerate();
        let rate = self.session.controller.config().sample_rate;
        slots
            .filter(|(_, spec)| spec.saved)
            .filter(|&(index, _)| node.descriptor.is_slot_shown(index, &node.params))
            .filter_map(|(index, spec)| {
                let data = node.data(index)?;
                let limits = spec.buffer()?;
                let (text, loading) = self.session.audio.row(id, index, data, limits, rate);
                let text = with_left_channel(text, node.descriptor, data, row_plays(loading, data, limits, rate));
                // A table's own words, once nothing is loading into it.
                let text = match loading {
                    false => self.table_words(id, index, data).unwrap_or(text),
                    true => text,
                };
                Some(BufferRow {
                    index,
                    name: spec.name,
                    label: spec.label,
                    description: spec.description,
                    text,
                    loading,
                    table: self.table_row(id, index, data),
                })
            })
            .collect()
    }

    /// The text slots of module `id`, with the draft being typed.
    pub(super) fn text_rows(&self, id: u32, node: &kudelma_core::Node) -> Vec<TextRow> {
        let slots = node.descriptor.data.iter().enumerate();
        slots
            .filter_map(|(index, spec)| {
                let kudelma_core::DataKind::Text(_) = spec.kind else {
                    return None;
                };
                let saved = node.data(index).and_then(kudelma_core::SlotData::text);
                let draft = self.session.gestures.text_draft(id, index);
                // At its default the slot holds nothing, and shows the text
                // its descriptor declares.
                let declared = match spec.default {
                    kudelma_core::DataDefault::Text(text) => text,
                    _ => "",
                };
                let text = draft.or(saved).unwrap_or(declared).to_string();
                Some(TextRow {
                    index,
                    name: spec.name,
                    label: spec.label,
                    description: spec.description,
                    text,
                })
            })
            .collect()
    }

    /// The tuning slots of a module.
    pub(super) fn tuning_rows(&self, node: &kudelma_core::Node) -> Vec<TuningRow> {
        /// The most characters of a tuning's name the row shows.
        const SHOWN: usize = 32;
        let slots = node.descriptor.data.iter().enumerate();
        slots
            .filter(|(_, spec)| spec.saved && spec.kind == kudelma_core::DataKind::Tuning)
            .map(|(index, spec)| {
                let tuning = node.data(index).and_then(kudelma_core::SlotData::tuning);
                let words = |name: &str| match tuning {
                    None => "None".to_string(),
                    Some(tuning) => {
                        let notes = crate::tuning_import::notes(tuning.tuning().count());
                        match tuning.period_word() {
                            // A period in cents says its unit; a ratio stays
                            // as written.
                            Some(period) => {
                                let unit = if period.contains('.') { " cents" } else { "" };
                                let period = kudelma_patch::data::name::shown(period);
                                format!("{name}, {notes}, period {period}{unit}")
                            }
                            None => format!("{name}, {notes}"),
                        }
                    }
                };
                let whole = tuning.map_or(String::new(), |tuning| tuning.name().to_string());
                let mut cut: String = whole.chars().take(SHOWN).collect();
                if whole.chars().count() > SHOWN {
                    cut.push('…');
                }
                TuningRow {
                    index,
                    name: spec.name,
                    label: spec.label,
                    description: spec.description,
                    text: words(&cut),
                    whole: words(&whole),
                    holds: tuning.is_some(),
                }
            })
            .collect()
    }
}
