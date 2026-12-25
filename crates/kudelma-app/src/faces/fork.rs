//! What a fork draws and says: the rows its path joins, the odds from its
//! module's share parameter, each way's light, and the last choice
//! (module-faces.md, The fork form).

use super::FaceReadings;
use kudelma_canvas::{FacePicture, FaceValue, ForkPicture, LampsLive};
use kudelma_core::{FaceDraw, FaceSpec, ForkDraw, ModuleDescriptor, ModuleId, Node};

/// The fork's drawing, if `face` is one.
fn draw_of(face: &FaceSpec) -> Option<ForkDraw> {
    match face.draws {
        FaceDraw::Fork(draw) => Some(draw),
        _ => None,
    }
}

/// The input the path leaves and the outputs it reaches, by index. The
/// registry checks that each exists.
pub(crate) fn ports(d: &ModuleDescriptor, draw: &ForkDraw) -> (usize, [usize; 2]) {
    let input = |name: &str| d.inputs.iter().position(|port| port.name == name).unwrap_or(0);
    let output = |name: &str| d.outputs.iter().position(|port| port.name == name).unwrap_or(0);
    (input(draw.from), draw.ways.map(output))
}

/// The rows the path joins, counted from the highest of its ports: it
/// leaves the input's row, runs straight on to the first way, and curves
/// to the second's.
fn picture(d: &ModuleDescriptor, draw: &ForkDraw) -> ForkPicture {
    let (from, [first, second]) = ports(d, draw);
    let top = from.min(first).min(second);
    let bottom = from.max(first).max(second);
    ForkPicture {
        rows: bottom - top + 1,
        straight: from - top,
        turn: second - top,
    }
}

/// The odds, as the knob says them on hover: "70% A".
fn odds(d: &ModuleDescriptor, draw: &ForkDraw, params: &[f32]) -> String {
    let Some(index) = d.param_index(draw.odds) else {
        return String::new();
    };
    let value = params.get(index).copied().unwrap_or(d.params[index].default);
    crate::param::words(&d.params[index], value)
}

/// The still picture and its words: the path, and the face's name and odds,
/// as "Chance fork, Follow mode. 70% A.".
pub(crate) fn value(d: &ModuleDescriptor, face: &FaceSpec, node: &Node) -> FaceValue {
    use std::hash::{Hash, Hasher};
    let Some(draw) = draw_of(face) else {
        return FaceValue::default();
    };
    let picture = picture(d, &draw);
    let parts = vec![
        format!("{}.", super::name(d, face, &node.params)),
        format!("{}.", odds(d, &draw, &node.params)),
    ];
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    parts.hash(&mut hasher);
    picture.hash(&mut hasher);
    FaceValue {
        line: parts.join(" "),
        key: hasher.finish(),
        parts,
        picture: FacePicture::Fork(picture),
        ..FaceValue::default()
    }
}

/// Display value `name`, as the face read it, if it read it.
fn read(id: ModuleId, widget: usize, face: &FaceSpec, name: &str, readings: &FaceReadings) -> Option<f32> {
    let index = face.reads.iter().position(|read| *read == name)?;
    let value = readings.reads.get(&(id.0, widget, index)).copied()?;
    value.is_finite().then_some(value)
}

/// How lit each way is now, from its gate's light: at full while the gate
/// is high, then fading or holding as a gate lamp does. `now` is the last
/// choice, 0 for the first way, and `None` before any.
pub(crate) fn live(id: ModuleId, widget: usize, face: &FaceSpec, readings: &FaceReadings) -> LampsLive {
    let mut live = LampsLive::default();
    let Some(draw) = draw_of(face) else {
        return live;
    };
    for (fill, name) in live.fills.iter_mut().zip(draw.lit) {
        *fill = read(id, widget, face, name, readings).unwrap_or(0.0).clamp(0.0, 1.0);
    }
    let choice = read(id, widget, face, draw.choice, readings).unwrap_or(0.0).round();
    live.now = (choice == 1.0 || choice == 2.0).then(|| choice as usize - 1);
    live
}

/// The spoken line's live part: "Last choice: B.", or before any choice
/// "No choice yet.".
pub(crate) fn live_words(d: &ModuleDescriptor, face: &FaceSpec, live: &LampsLive) -> String {
    let way = draw_of(face).zip(live.now).and_then(|(draw, now)| {
        let name = draw.ways.get(now)?;
        d.outputs.iter().find(|port| port.name == *name).map(|port| port.label)
    });
    match way {
        Some(label) => format!("Last choice: {label}."),
        None => "No choice yet.".to_string(),
    }
}

#[cfg(test)]
mod tests;
