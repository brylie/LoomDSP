//! A contour face's picture and words, from its module's parameters and
//! its `place` display value (module-faces.md, The contour form).

use super::FaceReadings;
use kudelma_canvas::{ContourLive, ContourPicture, FaceCurve, FacePicture, FaceValue, HandlePlace};
use kudelma_core::{ContourPart, FaceDraw, FaceSpec, MAX_VOICE_VALUES, ModuleDescriptor, ModuleId, Node};

/// The first read index of a contour face's voice lights: voice `n` (from
/// 0) is read `VOICE_READS + n`, and the count is read
/// `VOICE_READS + MAX_VOICE_VALUES` (telemetry.md, Voice values). Far past
/// any face's own reads.
pub(crate) const VOICE_READS: usize = 1000;

/// The display a contour face reads from each voice: its `place`, when the
/// module publishes it for each voice.
pub(crate) fn voice_reads(face: &FaceSpec, d: &ModuleDescriptor) -> Option<usize> {
    let name = match face.draws {
        FaceDraw::Contour(draw) => draw.place,
        // A waveform face reads each voice's pitch, for its notes.
        FaceDraw::Waveform(draw) => draw.notes?,
        _ => return None,
    };
    let index = d.display_index(name)?;
    (d.displays[index].kind == kudelma_core::DisplayKind::Voices).then_some(index)
}

/// Points across each bent stage: enough that a bend reads as a curve at
/// the largest face, and few enough that a face builds quickly.
const POINTS_PER_STAGE: usize = 24;

/// The contour at the `live` parameter values, laid on the axis of the set
/// ones, `set`, so the two lines share their time scale: what the face draws
/// dashed while a parameter is modulated. Empty when it lies on the set
/// shape (module-faces.md, The contour form, A modulated parameter).
pub(crate) fn live_points(draw: kudelma_core::ContourDraw, set: &[f32], live: &[f32]) -> Vec<[f32; 2]> {
    let (solid, moved) = ((draw.contour)(set), (draw.contour)(live));
    let axis = solid.axis(solid.seconds());
    let (mut a, mut b) = (Vec::new(), Vec::new());
    solid.points(&axis, POINTS_PER_STAGE, &mut a);
    moved.points(&axis, POINTS_PER_STAGE, &mut b);
    // A difference under a thousandth of the face is not seen.
    let same = a.len() == b.len()
        && a.iter()
            .zip(&b)
            .all(|(p, q)| (p[0] - q[0]).abs() < 1e-3 && (p[1] - q[1]).abs() < 1e-3);
    if same { Vec::new() } else { b }
}

/// The face's value: its picture, its handles at the shape's corners, and
/// the still part of its spoken line, the settings the mode shows in shape
/// order. `held` is the axis's span while a handle drag is held, so the
/// axis does not move under the pointer; `None` lays the axis out afresh
/// (module-faces.md, The contour form, The axis holds still during a drag).
pub(crate) fn value(d: &ModuleDescriptor, face: &FaceSpec, node: &Node, held: Option<f32>) -> FaceValue {
    use std::hash::{Hash, Hasher};
    let FaceDraw::Contour(draw) = face.draws else {
        return FaceValue::default();
    };
    let params = &node.params;
    let contour = (draw.contour)(params);
    let axis = contour.axis(held.unwrap_or_else(|| contour.seconds()));
    let mut parts = vec![format!("{}.", super::name(d, face, params))];
    let mut said = Vec::new();
    let mut handles = Vec::new();
    // A stage of no length lies on its neighbour's corner, so it gives way
    // to the stage that has length (module-faces.md, Handles that meet).
    let mut yields = Vec::new();
    for (place, (handle, &part)) in face.handles.iter().zip(draw.parts).enumerate() {
        let Some(index) = d.param_index(handle.along) else {
            handles.push(HandlePlace::default());
            continue;
        };
        let spec = &d.params[index];
        let shown = d.is_shown(index, params);
        let [x, y] = contour.handle(&axis, part).unwrap_or([0.0, 0.0]);
        handles.push(HandlePlace {
            x,
            y,
            shown,
            lifted: None,
        });
        if part != ContourPart::Sustain && params[index] <= 0.0 {
            yields.push(place);
        }
        // The delay and the hold are said only when they take time, so the
        // usual line stays the four stages a player knows.
        let quiet = matches!(part, ContourPart::Delay | ContourPart::Hold) && params[index] <= 0.0;
        if shown && !quiet {
            said.push(format!(
                "{} {}",
                spec.label.to_lowercase(),
                super::value_words(spec, params[index])
            ));
        }
    }
    if let Some(first) = said.first_mut() {
        // The first word of the sentence takes its capital again.
        let mut letters = first.chars();
        if let Some(c) = letters.next() {
            *first = c.to_uppercase().chain(letters).collect();
        }
        parts.push(format!("{}.", said.join(", ")));
    }
    let mut points = Vec::new();
    contour.points(&axis, POINTS_PER_STAGE, &mut points);
    // The level handle, which moves only up and down, is a bar.
    let bar = face.handles.iter().position(|handle| handle.level);
    if let Some(layout) = layout(d, face, params) {
        kudelma_canvas::stand_apart(&mut handles, bar, &layout);
    }
    let picture = ContourPicture {
        signal: signal(d),
        bar,
        live: Vec::new(),
    };
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    parts.hash(&mut hasher);
    for [x, y] in &points {
        x.to_bits().hash(&mut hasher);
        y.to_bits().hash(&mut hasher);
    }
    for place in &handles {
        place.x.to_bits().hash(&mut hasher);
        place.y.to_bits().hash(&mut hasher);
        place.shown.hash(&mut hasher);
        place.lifted.hash(&mut hasher);
    }
    FaceValue {
        line: parts.join(" "),
        key: hasher.finish(),
        parts,
        handles,
        yields,
        curves: vec![FaceCurve {
            name: String::new(),
            output: 0,
            points,
            columns: Vec::new(),
        }],
        picture: FacePicture::Contour(picture),
        ..FaceValue::default()
    }
}

/// Where the face's parts lie at the size its panel gives it, which says
/// which dots would touch.
fn layout(d: &ModuleDescriptor, face: &FaceSpec, params: &[f32]) -> Option<kudelma_canvas::FaceLayout> {
    use kudelma_ui_core::{Point, Rect, Size};
    let widget = d.panel.widgets.iter().find(|widget| widget.face_spec().is_some())?;
    let (width, height) = d.widget_size(widget);
    let side = |units: u8| f32::from(units) * kudelma_canvas::GRID;
    let area = Rect::new(Point::ORIGIN, Size::new(side(width), side(height)));
    let view = super::view(d, face, width, height, params);
    Some(kudelma_canvas::FaceLayout::new(area, &view))
}

/// The signal colour of the module's first output, which the line takes.
fn signal(d: &ModuleDescriptor) -> kudelma_style::SignalRole {
    d.outputs.first().map_or(kudelma_style::SignalRole::Modulation, |port| {
        crate::scene::signal_role(port.signal)
    })
}

/// What module `id`'s contour face, its widget `widget`, shows live: a dot
/// for each playing voice where its place puts it on the shape, under the
/// same axis as the picture (`held`), and each playing voice's stage, by
/// voice number. A module that publishes voice 1 only, or whose voice
/// values have not come yet, shows voice 1's dot (module-faces.md, One
/// voice).
pub(crate) fn live(
    id: ModuleId,
    widget: usize,
    face: &FaceSpec,
    node: &Node,
    readings: &FaceReadings,
    held: Option<f32>,
) -> (ContourLive, Vec<(usize, ContourPart)>) {
    let FaceDraw::Contour(draw) = face.draws else {
        return (ContourLive::default(), Vec::new());
    };
    let contour = (draw.contour)(&node.params);
    let axis = contour.axis(held.unwrap_or_else(|| contour.seconds()));
    let read = |index: usize| {
        readings
            .reads
            .get(&(id.0, widget, index))
            .copied()
            .filter(|value| value.is_finite())
    };
    let count = voice_reads(face, node.descriptor)
        .and_then(|_| read(VOICE_READS + MAX_VOICE_VALUES))
        .map_or(0, |count| count.max(0.0) as usize);
    let places: Vec<(usize, f32)> = if count > 0 {
        (0..count.min(MAX_VOICE_VALUES))
            .filter_map(|voice| Some((voice, read(VOICE_READS + voice)?)))
            .collect()
    } else {
        place(id, widget, face, node.descriptor, draw.place, readings)
            .map(|place| (0, place))
            .into_iter()
            .collect()
    };
    let mut live = ContourLive {
        every_voice: count > 0,
        ..ContourLive::default()
    };
    // The first eight playing voices take the dots, in voice order; an
    // idle voice takes none, and "+N" counts the playing voices past them.
    let mut playing = 0;
    let mut stages = Vec::new();
    for &(voice, place) in &places {
        let Some(dot) = contour.dot(&axis, place) else {
            continue;
        };
        if let Some(slot) = live.dots.get_mut(playing) {
            *slot = Some(dot);
        } else {
            live.more += 1;
        }
        playing += 1;
        if let Some(part) = ContourPart::from_number(place as u32) {
            stages.push((voice, part));
        }
    }
    (live, stages)
}

/// The `place` value the face reads now, if the module has sent one.
fn place(
    id: ModuleId,
    widget: usize,
    face: &FaceSpec,
    d: &ModuleDescriptor,
    name: &str,
    readings: &FaceReadings,
) -> Option<f32> {
    let index = face.reads.iter().position(|read| *read == name)?;
    d.display_index(name)?;
    let value = readings.reads.get(&(id.0, widget, index)).copied()?;
    value.is_finite().then_some(value)
}

/// What the spoken line adds while voices play, by voice number and stage:
/// "Voice 1: decay." for one, "3 voices: 1 decay, 2 sustain, 3 release."
/// for more (module-faces.md, One voice). A voice at idle is not said.
pub(crate) fn live_words(stages: &[(usize, ContourPart)]) -> Vec<String> {
    match stages {
        [] => Vec::new(),
        [(voice, part)] => vec![format!("Voice {}: {}.", voice + 1, part.word())],
        _ => {
            let each: Vec<String> = stages
                .iter()
                .map(|(voice, part)| format!("{} {}", voice + 1, part.word()))
                .collect();
            vec![format!("{} voices: {}.", stages.len(), each.join(", "))]
        }
    }
}

#[cfg(test)]
mod tests;
