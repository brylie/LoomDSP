//! A patch and the engine that plays it.

#![expect(
    clippy::disallowed_methods,
    reason = "edge: the page names the parameters of a patch file (ADR-0080)"
)]

mod example;

use example::Example;
use kudelma_core::{EngineConfig, EngineParts, ModuleId, ParamSpec};
use kudelma_patch::{ModulePath, Patch};

/// Frames in one block of the browser's audio thread.
pub const BLOCK: usize = 128;

/// One parameter that the page can turn.
#[derive(Debug, Clone, Copy)]
struct Control {
    module: ModuleId,
    param: usize,
    spec: ParamSpec,
}

/// A patch that plays, and the controls the page has asked for.
pub struct Player {
    parts: EngineParts,
    example: Option<Example>,
    hierarchy: kudelma_patch::Hierarchy,
    controls: Vec<Control>,
    /// The left channel's block, then the right channel's.
    block: [f32; 2 * BLOCK],
}

impl Player {
    /// Reads the patch in `text` and prepares it to play at `rate` frames per
    /// second. It plays through the same output safety as the desktop app.
    ///
    /// # Errors
    ///
    /// Says why the patch cannot play.
    pub fn open(text: &str, rate: f32) -> Result<Self, String> {
        Self::prepare(text, rate, false)
    }

    /// Only a guide can ask for automatic input. Library playback is unchanged.
    pub(crate) fn prepare(text: &str, rate: f32, example: bool) -> Result<Self, String> {
        let config = EngineConfig::with_sample_rate(rate);
        let patch = Patch::from_ron(text).map_err(|error| error.to_string())?;
        let mut prepared = patch
            .prepare(kudelma_modules::registry(), config, None)
            .map_err(|error| error.to_string())?;
        let example = example.then(|| Example::new(&mut prepared)).transpose()?;
        let mut parts = prepared.parts;
        parts.controller.build_levels_now().map_err(|error| error.to_string())?;
        Ok(Self {
            parts,
            example,
            hierarchy: prepared.hierarchy,
            controls: Vec::new(),
            block: [0.0; 2 * BLOCK],
        })
    }

    /// Finds parameter `param` of the module the patch file calls `module`, at
    /// its top level. Returns the number the page turns it by.
    pub fn control(&mut self, module: u32, param: &str) -> Option<usize> {
        let module = self.hierarchy.id_at(&ModulePath::root(), module)?;
        let controller = &self.parts.controller;
        let param = controller.param_index(module, param).ok()?;
        let node = controller.graph().node(module)?;
        if self.example.is_some() && !node.descriptor.is_shown(param, &node.params) {
            return None;
        }
        let spec = node.control_spec(param)?;
        self.controls.push(Control { module, param, spec });
        Some(self.controls.len() - 1)
    }

    /// Where control `index` stands, from 0 to 1.
    pub fn position(&self, index: usize) -> Option<f32> {
        let control = self.controls.get(index)?;
        let node = self.parts.controller.graph().node(control.module)?;
        Some(control.spec.normalize(*node.params.get(control.param)?))
    }

    /// The value of control `index` in words, as the app writes it.
    pub fn value_text(&self, index: usize) -> Option<String> {
        let control = self.controls.get(index)?;
        let node = self.parts.controller.graph().node(control.module)?;
        let value = *node.params.get(control.param)?;
        let spec = &control.spec;
        if let Some(choice) = spec.choice_name(value) {
            return Some(choice.to_owned());
        }
        if spec.unit == "s" && !spec.reads_as_percent() {
            let span = f64::from(spec.max) - f64::from(spec.min);
            let step = matches!(spec.options.mapping, kudelma_core::ParamMapping::Linear).then_some(span / 100.0);
            return Some(kudelma_core::seconds_text(f64::from(value), step));
        }
        Some(spec.value_text(value))
    }

    /// Turns control `index` to `position`, from 0 to 1. An unknown control
    /// changes nothing.
    pub fn turn(&mut self, index: usize, position: f32) {
        let Some(control) = self.controls.get(index).filter(|_| position.is_finite()) else {
            return;
        };
        let value = three_digits(control.spec.denormalize(position));
        let controller = &mut self.parts.controller;
        controller.collect_garbage();
        // A full queue drops this step of a drag, and the next one replaces it.
        let _ = controller.set_param(control.module, control.param, value);
    }

    /// Plays the next [`BLOCK`] frames: the left channel, then the right.
    pub fn run(&mut self) -> &[f32; 2 * BLOCK] {
        if let Some(example) = &mut self.example {
            example.play(&mut self.parts);
        }
        let (left, right) = self.block.split_at_mut(BLOCK);
        self.parts.engine.process(left, right);
        &self.block
    }
}

/// `value` to three significant digits, so a slider's value reads "79.6 Hz".
fn three_digits(value: f32) -> f32 {
    if value == 0.0 || !value.is_finite() {
        return value;
    }
    let scale = 10f64.powi(2 - f64::from(value).abs().log10().floor() as i32);
    ((f64::from(value) * scale).round() / scale) as f32
}

#[cfg(test)]
mod tests;
