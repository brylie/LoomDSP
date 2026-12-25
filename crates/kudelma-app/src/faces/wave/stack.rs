//! A table's waves on a waveform face, read from the table the module plays
//! now with the reader the sound uses (module-faces.md, A table's waves).

use super::POINTS;
use kudelma_canvas::{FacePicture, FaceValue, StackPicture, stack};
use kudelma_core::{Controller, FaceDraw, FaceSpec, ModuleId, Node, SlotData, WaveStack};
use kudelma_dsp::wavetable::reader::{Reader, TableView};

/// The most faint waves the face draws: a table with more shows this many,
/// evenly spread, the first and the last always among them. More would run
/// together.
pub(crate) const MOST_WAVES: usize = 8;

/// The wave of `table` at `position`, as the module plays it at a low note,
/// on the plot at that place. A reader just reset has a phase step of 0, so
/// it reads the table as stored.
fn wave(table: &TableView<'_>, position: f32) -> Vec<[f32; 2]> {
    let mut reader = Reader::new(1.0);
    (0..=POINTS)
        .map(|i| {
            let x = i as f32 / POINTS as f32;
            reader.reset();
            // The last point is the cycle's end, read just before the wrap.
            let level = reader.tick(table, x.min(1.0 - 1e-6), position);
            stack::point(position, x, if level.is_finite() { level } else { 0.0 })
        })
        .collect()
}

/// The places in a table of `frames` waves whose faint waves the face draws,
/// from 0 for the first to 1 for the last.
fn places(frames: usize) -> Vec<f32> {
    let last = frames.saturating_sub(1);
    let shown = frames.min(MOST_WAVES);
    (0..shown)
        .map(|k| {
            if last == 0 {
                return 0.0;
            }
            // The nearest whole wave to an even share, so each is one the
            // table holds.
            let frame = (k * last + (shown - 1) / 2) / (shown - 1);
            frame as f32 / last as f32
        })
        .collect()
}

/// The parameter that places the stack's wave, at `params`, from 0 to 1.
fn position(node: &Node, stack: &WaveStack, params: &[f32]) -> f32 {
    let index = node.descriptor.param_index(stack.position);
    let at = index.and_then(|index| params.get(index)).copied().unwrap_or(0.0);
    if at.is_finite() { at.clamp(0.0, 1.0) } else { 0.0 }
}

/// The table the stack of `node` plays now, or `None` while it plays none.
fn playing<'a>(
    controller: &'a Controller,
    (id, node): (ModuleId, &Node),
    stack: &WaveStack,
) -> Option<(&'a SlotData, TableView<'a>)> {
    let index = node.descriptor.data.iter().position(|slot| slot.name == stack.table)?;
    let table = controller.playing_table(id, index)?;
    Some((table.table(), table.view()?))
}

/// The number of the wave at `position` in a table of `frames`, counted from
/// 1: "2.5" halfway between the second and the third. It has one decimal,
/// and none where that is 0 (wavetables.md, Accessibility).
fn wave_number(position: f32, frames: usize) -> String {
    let number = format!("{:.1}", position * frames.saturating_sub(1) as f32 + 1.0);
    number.strip_suffix(".0").map_or(number.clone(), str::to_string)
}

/// Puts the table's waves into `value`, for a face that draws them, and the
/// table's name and wave into its words; every other face stays as it is.
/// The face's one curve becomes the wave Position sets, and its handle
/// stands level with it, going up as Position rises. While the module
/// plays no table yet, only the handle and its rail show.
pub(crate) fn put_waves(
    controller: &Controller,
    (id, node, face): (ModuleId, &Node, &FaceSpec),
    value: &mut FaceValue,
) {
    use std::hash::{Hash, Hasher};
    let FaceDraw::Waveform(draw) = face.draws else {
        return;
    };
    let (Some(spec), FacePicture::Wave(picture)) = (draw.stack, &mut value.picture) else {
        return;
    };
    let at = position(node, &spec, &node.params);
    value.handles = vec![stack::handle(at)];
    // The guide belongs to a wave's top, and the handle here sets none.
    picture.top = None;
    let mut shown = StackPicture::default();
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    value.key.hash(&mut hasher);
    at.to_bits().hash(&mut hasher);
    if let Some((data, table)) = playing(controller, (id, node), &spec) {
        let (frames, number) = (table.frames(), wave_number(at, table.frames()));
        shown.name = match data {
            SlotData::Builtin(table) => table.name().to_string(),
            _ => "From file".to_string(),
        };
        shown.words = format!("Wave {number} of {frames}");
        shown.waves = places(frames).into_iter().map(|place| wave(&table, place)).collect();
        if let Some(curve) = value.curves.first_mut() {
            curve.points = wave(&table, at);
        }
        value.parts.push(format!("{}, wave {number} of {frames}.", shown.name));
        value.line = value.parts.join(" ");
        table.id().hash(&mut hasher);
    }
    value.key = hasher.finish();
    picture.stack = Some(shown);
}

/// The wave at the `live` parameter values, which the face draws dashed
/// while Position is modulated. Empty where it lies on the set one, and
/// while the module plays no table.
pub(crate) fn live_points(
    controller: &Controller,
    (id, node): (ModuleId, &Node),
    stack: &WaveStack,
    live: &[f32],
) -> Vec<[f32; 2]> {
    let (set, now) = (position(node, stack, &node.params), position(node, stack, live));
    if (set - now).abs() < 1e-3 {
        return Vec::new();
    }
    playing(controller, (id, node), stack).map_or_else(Vec::new, |(_, table)| wave(&table, now))
}

#[cfg(test)]
mod tests;
