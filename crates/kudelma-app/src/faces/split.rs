//! The split face in the app (module-faces.md, The split face): an example
//! tone on a linear frequency axis, and the difference and the sum it makes
//! with the module's own sine, from the module's own levels.

use kudelma_canvas::{FacePicture, FaceValue, HandlePlace, SplitPicture};
use kudelma_core::{FaceDraw, FaceSpec, Graph, ModuleDescriptor, ModuleId, Node, SplitDraw};

/// Below this many Hz the ear hears the own sine as tremolo, a level that
/// moves, and not as two new tones.
const TREMOLO_HZ: f32 = 20.0;

/// The words under the axis while Frequency sets the spacing.
const SPACING: &str = "\u{2190} Frequency sets the spacing \u{2192}";

/// The words under the axis while a cable plays in the modulator's place, so
/// a player sees why the handle no longer moves the stems apart.
const CABLE_SPACING: &str = "\u{2190} Modulator sets the spacing \u{2192}";

/// The sentence for a cable in the modulator's place.
const CABLED: &str = "Modulator from a cable.";

/// The sentence for a difference that passed 0 Hz.
const FOLDED: &str = "The difference is folded back past 0 Hz.";

/// Where the axis ends, in Hz, for `node`'s face: twice the tone, so that
/// the tone stands in the middle, or the sum where that is higher. It starts
/// at 0 Hz, so every distance on it is true, and it follows the knob, never
/// a modulated value, so modulation does not pump it.
pub(crate) fn axis_end(node: &Node, draw: SplitDraw) -> f32 {
    (draw.tone + frequency(node.descriptor, draw, &node.params)).max(2.0 * draw.tone)
}

/// How far the difference and the sum stand from the tone, in Hz.
fn frequency(d: &ModuleDescriptor, draw: SplitDraw, params: &[f32]) -> f32 {
    d.param_index(draw.spacing).map_or(0.0, |i| params[i])
}

/// The sum at the values the module plays, `live`, to draw dashed: its
/// stem's foot and its top, in Hz and by level. Empty where it stands with
/// the sum at the knobs' values, `set`.
pub(crate) fn live_points(d: &ModuleDescriptor, draw: SplitDraw, set: &[f32], live: &[f32]) -> Vec<[f32; 2]> {
    let sum = |params: &[f32]| [draw.tone + frequency(d, draw, params), (draw.levels)(params)[1]];
    let ([from, level], [hz, height]) = (sum(set), sum(live));
    if (hz - from).abs() < from * 1e-3 && (height - level).abs() < 1e-3 {
        return Vec::new();
    }
    vec![[hz, 0.0], [hz, height]]
}

/// True when a cable takes the place of the module's own sine.
pub(crate) fn cabled(graph: &Graph, id: ModuleId, d: &ModuleDescriptor, face: &FaceSpec) -> bool {
    matches!(face.draws, FaceDraw::Split(draw) if super::is_fed(graph, id, d, draw.replaced_by))
}

/// The still picture and its words. `cabled` is true with a cable in the
/// modulator's place: the side stems stay at Frequency's spacing, dashed,
/// and the handle moves up and down only. `held` is the axis's end while a
/// drag holds it, so the handle stays under the pointer.
pub(crate) fn value(d: &ModuleDescriptor, face: &FaceSpec, node: &Node, cabled: bool, held: Option<f32>) -> FaceValue {
    use std::hash::{Hash, Hasher};
    let FaceDraw::Split(draw) = face.draws else {
        return FaceValue::default();
    };
    let params = &node.params;
    let spacing = frequency(d, draw, params);
    let [kept, level] = (draw.levels)(params);
    let end = held.unwrap_or_else(|| axis_end(node, draw));
    let folded = spacing > draw.tone;
    let tone = draw.tone / end;
    // A side stem never comes closer to the tone's than the least gap.
    let least =
        kudelma_style::DARK.chrome.space.gap / super::transfer::own_plot_width(d, face, params).max(f32::EPSILON);
    let sum = ((draw.tone + spacing) / end).max(tone + least);
    let difference = (draw.tone - spacing).abs() / end;
    let difference = match (difference - tone).abs() < least {
        false => difference,
        true if difference <= tone => tone - least,
        true => tone + least,
    };
    let tremolo = spacing < TREMOLO_HZ && level > 0.0;
    let hz = super::words::hz_words(spacing);

    let mut parts = vec![format!("{}.", super::name(d, face, params))];
    let mut settings = super::settings(d, face, node);
    if cabled {
        // Frequency sets nothing while the cable plays.
        settings.remove(0);
        if let Some(first) = settings.first_mut() {
            *first = super::sentence_case(first);
        }
    }
    parts.push(format!("{}.", settings.join(", ")));
    let under = if cabled {
        parts.push(CABLED.to_string());
        CABLE_SPACING.to_string()
    } else if tremolo {
        parts.push(format!("Tremolo {hz}."));
        format!("Tremolo {hz}")
    } else {
        if folded && level > 0.0 {
            parts.push(FOLDED.to_string());
        }
        SPACING.to_string()
    };
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    parts.hash(&mut hasher);
    for number in [spacing, kept, level, end] {
        number.to_bits().hash(&mut hasher);
    }
    FaceValue {
        line: parts.join(" "),
        key: hasher.finish(),
        parts,
        handles: vec![HandlePlace {
            x: sum,
            y: level,
            shown: true,
            lifted: None,
        }],
        readouts: super::handle_readouts(d, face, node),
        still: if cabled { vec![0] } else { Vec::new() },
        picture: FacePicture::Split(SplitPicture {
            end,
            tone,
            kept,
            sides: [difference, sum],
            level,
            folded,
            unknown: cabled,
            names: [
                format!("In {}", super::words::hz_words(draw.tone)),
                "Difference".to_string(),
                "Sum".to_string(),
            ],
            under,
            live: Vec::new(),
        }),
        ..FaceValue::default()
    }
}

#[cfg(test)]
mod tests;
