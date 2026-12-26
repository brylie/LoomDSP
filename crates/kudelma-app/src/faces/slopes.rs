//! The slopes face in the app (module-faces.md, The slopes face): a line for
//! each choice of a list, from low frequencies to high.

use super::{VOICE_ONE, voices};
use kudelma_canvas::{FaceCurve, FacePicture, FaceValue, SlopesPicture};
use kudelma_core::{Controller, FaceDraw, FaceSpec, ModuleDescriptor, ModuleId, Node, Slope, SlopesDraw};

/// The words at the axis's two ends. It has no numbers, since the picture
/// compares slopes and no level.
const ENDS: [&str; 2] = ["Low", "High"];

/// `slope`'s line on the face's axes: every line starts at the top on the
/// left, and the steepest one ends at the bottom on the right. An octave has
/// one width, so a fall in dB per octave is a straight line.
fn line(draw: SlopesDraw, slope: Slope) -> Vec<[f32; 2]> {
    let steepest = draw
        .slopes
        .iter()
        .map(|s| -s.db_per_octave)
        .fold(f32::EPSILON, f32::max);
    vec![[0.0, 1.0], [1.0, 1.0 + slope.db_per_octave / steepest]]
}

/// The face's hover text, "Choose the colour in the list.": its lines take
/// no click.
pub(super) fn hover_how(d: &ModuleDescriptor, draw: SlopesDraw) -> String {
    d.param_index(draw.choice).map_or_else(String::new, |i| {
        format!("Choose the {} in the list.", d.params[i].label.to_lowercase())
    })
}

/// Which choice the parameters `params` pick, by its place in the list, and
/// its name.
fn choice(d: &ModuleDescriptor, draw: SlopesDraw, params: &[f32]) -> Option<(usize, &'static str)> {
    let index = d.param_index(draw.choice)?;
    let spec = &d.params[index];
    let name = spec.choice_name(params[index])?;
    let place = spec.options.choices.iter().position(|&choice| choice == name)?;
    Some((place, name))
}

/// The line of the choice the module plays now, at the parameters `live`.
/// Empty while it is the one the list says, at `set`.
pub(crate) fn live_points(d: &ModuleDescriptor, draw: SlopesDraw, set: &[f32], live: &[f32]) -> Vec<[f32; 2]> {
    match choice(d, draw, live) {
        Some(playing) if Some(playing) != choice(d, draw, set) => line(draw, draw.slopes[playing.0]),
        _ => Vec::new(),
    }
}

/// "Now Brown.", while the module plays another choice than the list says:
/// `position` is the live position of the list's parameter, from 0 to 1.
pub(crate) fn live_words(d: &ModuleDescriptor, draw: SlopesDraw, node: &Node, position: Option<f32>) -> Option<String> {
    let index = d.param_index(draw.choice)?;
    let mut live = node.params.clone();
    live[index] = node.spec(index)?.denormalize(position?);
    let playing = choice(d, draw, &live)?;
    (Some(playing) != choice(d, draw, &node.params)).then(|| format!("Now {}.", playing.1))
}

/// The face's whole line: its words, then "Now Brown." and whose voice that
/// is, while a modulation plays another choice.
pub(super) fn whole_line(
    controller: &Controller,
    (id, node): (ModuleId, &Node),
    face: &FaceSpec,
    draw: SlopesDraw,
) -> String {
    let d = node.descriptor;
    let mut words = vec![value(d, face, node).line];
    let position = d.param_index(draw.choice).and_then(|i| controller.modulated(id, i));
    if let Some(now) = live_words(d, draw, node, position) {
        words.push(now);
        if voices(controller, id) > 1 {
            words.push(VOICE_ONE.to_string());
        }
    }
    words.join(" ")
}

/// The still picture and its words: the choice, then what it sounds like,
/// "Colour Pink, softer highs."
pub(crate) fn value(d: &ModuleDescriptor, face: &FaceSpec, node: &Node) -> FaceValue {
    use std::hash::{Hash, Hasher};
    let FaceDraw::Slopes(draw) = face.draws else {
        return FaceValue::default();
    };
    let Some((chosen, name)) = choice(d, draw, &node.params) else {
        return FaceValue::default();
    };
    let label = d.param_index(draw.choice).map_or("", |i| d.params[i].label);
    let words = draw.slopes[chosen].words;
    let parts = vec![
        format!("{}.", super::name(d, face, &node.params)),
        format!("{label} {name}, {words}."),
    ];
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    parts.hash(&mut hasher);
    let others = draw.slopes.iter().enumerate().filter(|&(at, _)| at != chosen);
    FaceValue {
        line: parts.join(" "),
        key: hasher.finish(),
        parts,
        curves: vec![FaceCurve {
            name: String::new(),
            output: 0,
            points: line(draw, draw.slopes[chosen]),
            columns: Vec::new(),
        }],
        picture: FacePicture::Slopes(SlopesPicture {
            others: others.map(|(_, &slope)| line(draw, slope)).collect(),
            ends: ENDS.map(String::from),
            words: words.to_string(),
            live: Vec::new(),
        }),
        ..FaceValue::default()
    }
}

#[cfg(test)]
mod tests;
