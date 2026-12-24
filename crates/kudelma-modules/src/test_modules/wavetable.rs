//! `test.wavetable`: a module with one wavetable slot, for tests of tables,
//! their levels, and their count (`docs/design/wavetables.md`). It is apart
//! from `test.data`, as a patch with any wavetable slot counts Basic (rule
//! 27), and the tests of other data count without it.

use super::*;
use kudelma_core::{data_index, input_index, output_index};

/// Reads its wavetable.
///
/// | Slot | Holds |
/// |---|---|
/// | `wavetable` | a wavetable of frames of 2,048, Basic by default |
///
/// `table` is the table at phase `position` and at position `position`, at
/// level 0, or silence while the slot plays nothing.
pub static WAVETABLE: ModuleDescriptor = ModuleDescriptor {
    id: "test.wavetable",
    version: 1,
    name: "Test Wavetable",
    category: "Test",
    family: kudelma_core::Family::Sources,
    description: "Reads its wavetable slot, for tests.",
    inputs: &[PortSpec {
        name: "position",
        label: "Position",
        description: "The phase and the position to read, from 0 to 1.",
        signal: SignalType::Modulation,
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Span(0.0, 1.0),
        channels: Channels::PerChannel,
    }],
    outputs: &[PortSpec {
        name: "table",
        label: "Table",
        description: "The wavetable at the position, as phase and as frame.",
        signal: SignalType::Audio,
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }],
    params: &[],
    role: ModuleRole::Dsp(|_| Box::new(TableReader)),
    panel: Panel::EMPTY,
    displays: &[],
    data: &[DataSlotSpec {
        name: "wavetable",
        label: "wavetable",
        description: "A wavetable for a test.",
        kind: DataKind::Buffer(BufferSpec {
            channels: 1,
            max_seconds: 1.0,
            frame_length: Some(2_048),
            wavetable: true,
            files: true,
        }),
        saved: true,
        default: DataDefault::Builtin(kudelma_core::Builtin::Basic),
        shown_when: None,
    }],
    roles: &[],
};

/// The module behind [`WAVETABLE`]. It has no state, so every copy is alike.
#[derive(Debug, Clone)]
struct TableReader;

impl TableReader {
    const POSITION_IN: usize = input_index!(WAVETABLE, "position");
    const TABLE_OUT: usize = output_index!(WAVETABLE, "table");
    const WAVETABLE: usize = data_index!(WAVETABLE, "wavetable");
}

impl Module for TableReader {
    fn process(&mut self, ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        for frame in 0..io.frames() {
            let position = io.input(Self::POSITION_IN)[frame].clamp(0.0, 1.0);
            // A fresh reader reads a held phase at level 0, exactly.
            let table = io.wavetable(Self::WAVETABLE).map_or(0.0, |table| {
                kudelma_dsp::wavetable::reader::Reader::new(ctx.sample_rate).tick(&table, position, position)
            });
            io.output(Self::TABLE_OUT)[frame] = table;
        }
    }
}
