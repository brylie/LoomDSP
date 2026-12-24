//! The outputs of one render of the module test harness, and the display
//! values it published.

use kudelma_core::{ModuleDescriptor, OutputKey, testing};

/// The outputs of one render.
pub struct Render {
    pub(crate) descriptor: &'static ModuleDescriptor,
    pub(crate) sample_rate: f32,
    pub(crate) outputs: Vec<Vec<f32>>,
    pub(crate) layout: testing::BundleLayout,
    /// The highest value each display published over the render, taken
    /// after each block as the engine takes them, then the last.
    displays: [Vec<f32>; 2],
}

impl Render {
    /// A render of `descriptor`'s module: its `outputs` laid out as
    /// `layout`, and the `displays` it published, highest then last.
    pub(crate) fn new(
        descriptor: &'static ModuleDescriptor,
        sample_rate: f32,
        outputs: Vec<Vec<f32>>,
        layout: testing::BundleLayout,
        displays: [Vec<f32>; 2],
    ) -> Self {
        Self {
            descriptor,
            sample_rate,
            outputs,
            layout,
            displays,
        }
    }

    /// The highest value display `key` published after any block of the
    /// render: for a trigger, 1.0 if it fired; for a gate mask, every gate
    /// that was high at any frame. Panics if the key is of another module
    /// type.
    #[track_caller]
    pub fn display_seen(&self, key: kudelma_core::DisplayKey) -> f32 {
        assert!(
            key.is_of(self.descriptor),
            "{}: the display key belongs to `{}`, not to the module rendered",
            self.descriptor.id,
            key.descriptor().id
        );
        assert!(
            self.descriptor.displays[key.index()].kind.latches(),
            "{}: `{}` is not a trigger or a gate, so its highest value depends on the block size",
            self.descriptor.id,
            key.name()
        );
        self.displays[0][key.index()]
    }

    /// The value display `key` published after the render's last block:
    /// for a trigger, 1.0 if it fired; for a gate mask, the gates high at
    /// any frame of that block.
    /// Panics as [`Render::display_seen`] does.
    #[track_caller]
    pub fn display_last(&self, key: kudelma_core::DisplayKey) -> f32 {
        self.display_seen(key);
        self.displays[1][key.index()]
    }

    /// Output `key`. Panics if the key is of another module type.
    #[track_caller]
    pub fn output(&self, key: OutputKey) -> &[f32] {
        &self.outputs[self.own(key)]
    }

    /// One zero-based voice and side of output bundle `key`.
    #[track_caller]
    pub fn voice_output(&self, key: OutputKey, voice: usize, side: usize) -> &[f32] {
        &self.outputs[self.layout.index(self.own(key), voice, side)]
    }

    /// The index of output `key`, after checking that it is of the module
    /// that was rendered (ADR-0080).
    #[track_caller]
    fn own(&self, key: OutputKey) -> usize {
        assert!(
            key.is_of(self.descriptor),
            "{}: the output key belongs to `{}`, not to the module rendered",
            self.descriptor.id,
            key.descriptor().id
        );
        key.index()
    }

    /// Primary outputs in descriptor order, followed by extra voices/sides
    /// grouped by port. Use `voice_output` to address a particular channel.
    pub fn outputs(&self) -> &[Vec<f32>] {
        &self.outputs
    }

    /// Length in frames.
    pub fn frames(&self) -> usize {
        self.outputs.first().map_or(0, Vec::len)
    }

    /// Sample rate in Hz.
    pub fn sample_rate(&self) -> f32 {
        self.sample_rate
    }

    #[track_caller]
    pub(crate) fn assert_finite(&self, block: usize) {
        for (port, output) in self.outputs.iter().enumerate() {
            if let Some(frame) = output.iter().position(|value| !value.is_finite()) {
                panic!(
                    "{}: output `{}` is {} at frame {frame} (block size {block})",
                    self.descriptor.id,
                    self.descriptor
                        .outputs
                        .get(port)
                        .map_or("bundle channel", |port| port.name),
                    output[frame]
                );
            }
        }
    }
}

/// Joins display value `value` into `highest`, what a render keeps of every
/// block: for a gate mask, every gate high in either, by its bits, as the
/// larger of masks 1 and 2 would lose gate 0; for any other kind, the
/// larger value.
pub(crate) fn join_seen(kind: kudelma_core::DisplayKind, highest: f32, value: f32) -> f32 {
    if kind == kudelma_core::DisplayKind::Gate {
        // Both are whole numbers from 0 to 65535 (the display table's rule),
        // so the casts are exact.
        ((highest as u32) | (value as u32)) as f32
    } else {
        highest.max(value)
    }
}
