//! The slopes face in the app (module-faces.md, The slopes face): a line for
//! each choice of a list, from low frequencies to high.

use kudelma_canvas::{FaceCurve, FacePicture, FaceValue, SlopesPicture};
use kudelma_core::{FaceDraw, FaceSpec, ModuleDescriptor, Node, Slope, SlopesDraw};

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

/// The still picture and its words: the choice, then what it sounds like,
/// "Colour Pink, softer highs."
pub(crate) fn value(d: &ModuleDescriptor, face: &FaceSpec, node: &Node) -> FaceValue {
    use std::hash::{Hash, Hasher};
    let FaceDraw::Slopes(draw) = face.draws else {
        return FaceValue::default();
    };
    let Some(index) = d.param_index(draw.choice) else {
        return FaceValue::default();
    };
    let spec = &d.params[index];
    let name = spec.choice_name(node.params[index]).unwrap_or_default();
    let place = spec.options.choices.iter().position(|&choice| choice == name);
    let chosen = place.unwrap_or(0);
    let words = draw.slopes[chosen].words;
    let parts = vec![
        format!("{}.", super::name(d, face, &node.params)),
        format!("{} {name}, {words}.", spec.label),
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
        }],
        picture: FacePicture::Slopes(SlopesPicture {
            others: others.map(|(_, &slope)| line(draw, slope)).collect(),
            ends: ENDS.map(String::from),
            words: words.to_string(),
        }),
        ..FaceValue::default()
    }
}

#[cfg(test)]
mod tests;
