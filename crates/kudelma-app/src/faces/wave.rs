//! A waveform face's picture and words, from its module's parameters, its
//! phase display value, and each voice's pitch (module-faces.md, The
//! Waveform face).

pub(crate) mod stack;

use super::FaceReadings;
use super::contour::VOICE_READS;
use kudelma_canvas::{ContourLive, FaceCurve, FacePicture, FaceValue, HandlePlace, HandleStop, WaveMark, WavePicture};
use kudelma_core::{
    DrawnCycle, FaceDraw, FaceSpec, MAX_VOICE_VALUES, ModuleDescriptor, ModuleId, Node, Pattern, SlotData, WaveCycle,
    WaveformDraw,
};
use std::sync::Arc;

/// Points across one cycle: enough that a skewed edge reads as a slope at
/// the largest face, and few enough that a face builds quickly.
pub(crate) const POINTS: usize = 192;

/// What the spoken line adds while the face shows a captured cycle.
pub(crate) const FOLLOWING: &str = "Following the Phase input.";

/// What the spoken line of a drawn wave adds while it is louder than the
/// axis, so it is drawn smaller.
pub(crate) const TO_FIT: &str = "Drawn smaller to fit.";

/// The most notes the face writes; past them it says "+N".
pub(crate) const MOST_NOTES: usize = 4;

/// A value's height on the face's axis, from 0 at its bottom to 1 at its top.
fn height(draw: &WaveformDraw, value: f32) -> f32 {
    let [low, high] = draw.range;
    (value - low) / (high - low)
}

/// The pattern a drawn wave is made from: `newest`, a stroke the engine does
/// not have yet, or the slot's own, or its default. `None` for a wave the
/// parameters make alone.
pub(crate) fn drawing(draw: &WaveformDraw, node: &Node, newest: Option<&Arc<Pattern>>) -> Option<Arc<Pattern>> {
    let WaveCycle::Drawn(DrawnCycle { slot, .. }) = draw.wave else {
        return None;
    };
    if let Some(pattern) = newest {
        return Some(Arc::clone(pattern));
    }
    let index = node.descriptor.data_index(slot)?;
    let as_pattern = |data: &SlotData| match data {
        SlotData::Pattern(pattern) => Some(Arc::clone(pattern)),
        _ => None,
    };
    node.data(index)
        .and_then(as_pattern)
        .or_else(|| as_pattern(&SlotData::played_default(&node.descriptor.data[index])))
}

/// One cycle at `params` and the module's `data`, as heights on the axis,
/// left to right, of `drawing` when the wave is drawn, and whether that
/// wave is drawn smaller to fit its axis (module-faces.md, The Additive's
/// picture). Empty when the module cannot say its cycle, as Wavetable before
/// its table is built: no line, rather than one that says 0.
pub(crate) fn points(
    draw: &WaveformDraw,
    params: &[f32],
    data: &[SlotData],
    drawing: Option<&Pattern>,
) -> (Vec<[f32; 2]>, bool) {
    let mut to_fit = false;
    let points: Vec<[f32; 2]> = match (draw.wave, drawing) {
        (WaveCycle::Params(wave), _) => return (heights(draw, |at| wave(params, data, at)), false),
        (WaveCycle::Drawn(drawn), Some(pattern)) => {
            let cycle = (drawn.cycle)(params, pattern, drawn.steps);
            let share = share_that_fits(draw, &cycle);
            to_fit = share < 1.0;
            let at = |(i, value): (usize, f32)| {
                let y = height(draw, value * share);
                // A peak drawn to the edge stays inside it when rounded.
                [
                    i as f32 / drawn.steps as f32,
                    if to_fit { y.clamp(0.0, 1.0) } else { y },
                ]
            };
            cycle.into_iter().enumerate().map(at).collect()
        }
        (WaveCycle::Drawn(_), None) => Vec::new(),
    };
    if points.iter().all(|[_, y]| y.is_finite()) {
        (points, to_fit)
    } else {
        (Vec::new(), false)
    }
}

/// How much of its size a drawn `cycle` keeps so that its highest and its
/// lowest point stay on the axis: 1 when they do already.
fn share_that_fits(draw: &WaveformDraw, cycle: &[f32]) -> f32 {
    let [low, high] = draw.range;
    cycle.iter().fold(1.0, |share: f32, &value| {
        let edge = if value > 0.0 { high } else { low };
        if value / edge > 1.0 {
            share.min(edge / value)
        } else {
            share
        }
    })
}

/// The heights of `wave`, left to right, up to the place where it stops:
/// its first value that is not a number.
fn heights(draw: &WaveformDraw, wave: impl Fn(f32) -> f32) -> Vec<[f32; 2]> {
    (0..=POINTS)
        .map(|i| {
            let x = i as f32 / POINTS as f32;
            // The last point is the cycle's end, read just before the wrap.
            let at = if i == POINTS { 1.0 - 1e-6 } else { x };
            [x, height(draw, wave(at))]
        })
        .take_while(|[_, y]| y.is_finite())
        .collect()
}

/// A captured cycle, which runs from phase 0, moved to the face's places,
/// which start at the phase `start`: a ramp's jump at both edges.
pub(crate) fn in_view(captured: &[[f32; 2]], start: f32) -> Vec<[f32; 2]> {
    let mut points: Vec<[f32; 2]> = captured
        .iter()
        .map(|&[x, y]| {
            // Not `rem_euclid`: the cycle's end, at 1, stays at the right.
            let x = x - start;
            [if x < 0.0 { x + 1.0 } else { x }, y]
        })
        .collect();
    points.sort_by(|a, b| a[0].total_cmp(&b[0]));
    points
}

/// `node`'s cycle at the `live` parameter values: what the face draws dashed
/// while a parameter is modulated. Empty when it lies on the set cycle,
/// within a thousandth of the face (module-faces.md, Waveform). Where the cycle
/// is the same at both, as the Subharmonic's, it is what goes in at the live
/// values, if that differs.
pub(crate) fn live_points(draw: WaveformDraw, node: &Node, live: &[f32], drawing: Option<&Pattern>) -> Vec<[f32; 2]> {
    let data = node.all_data();
    // Two lines that stop at different places differ, however far they agree.
    let differs = |a: &[[f32; 2]], b: &[[f32; 2]]| {
        a.len() != b.len() || a.iter().zip(b).any(|(p, q)| (p[1] - q[1]).abs() >= 1e-3)
    };
    let (set, _) = points(&draw, &node.params, data, drawing);
    let (now, _) = points(&draw, live, data, drawing);
    if differs(&set, &now) {
        return now;
    }
    let under = |params: &[f32]| draw.under.map(|under| heights(&draw, |at| under(params, at)));
    let (set, now) = (under(&node.params), under(live));
    now.filter(|now| set.is_some_and(|set| differs(&set, now)))
        .unwrap_or_default()
}

/// The face's value: its picture, its handles, and the still part of its
/// spoken line, the settings it names in order. The words are the voices'
/// notes as the face writes them and where a slow cycle is now ([`place`]),
/// each empty for none, and `captured` the cycle the engine sent, in place
/// of the one the parameters draw. The place moves by itself, so it is not
/// in the still part. `newest` is the pattern a stroke draws now, before
/// the engine has it.
pub(crate) fn value(
    d: &ModuleDescriptor,
    face: &FaceSpec,
    node: &Node,
    (notes, place): (&str, &str),
    captured: Option<&[[f32; 2]]>,
    newest: Option<&Arc<Pattern>>,
) -> FaceValue {
    use std::hash::{Hash, Hasher};
    let FaceDraw::Waveform(draw) = face.draws else {
        return FaceValue::default();
    };
    let params = &node.params;
    let mut parts = vec![format!("{}.", super::name(d, face, params))];
    let said: Vec<String> = draw
        .said
        .iter()
        .filter_map(|name| {
            let index = d.param_index(name)?;
            d.is_shown(index, params).then(|| {
                let spec = &d.params[index];
                format!(
                    "{} {}",
                    spec.label.to_lowercase(),
                    super::value_words(spec, params[index])
                )
            })
        })
        .collect();
    if let Some((first, rest)) = said.split_first() {
        let mut letters = first.chars();
        let first: String = letters
            .next()
            .map(|c| c.to_uppercase().chain(letters).collect())
            .unwrap_or_default();
        let all: Vec<&str> = std::iter::once(first.as_str())
            .chain(rest.iter().map(String::as_str))
            .collect();
        parts.push(format!("{}.", all.join(", ")));
    }
    if !notes.is_empty() {
        parts.push(format!("{notes}."));
    }
    let (points, to_fit) = captured.map_or_else(
        || points(&draw, params, node.all_data(), drawing(&draw, node, newest).as_deref()),
        |cycle| (in_view(cycle, (draw.start)(params)), false),
    );
    if to_fit {
        parts.push(TO_FIT.to_string());
    }
    let mut handles = Vec::new();
    let mut marks = Vec::new();
    let mut top = None;
    for (n, handle) in face.handles.iter().enumerate() {
        let shown = d
            .param_index(handle.along)
            .is_some_and(|index| d.is_shown(index, params));
        let [x, value] = (draw.handle)(params, n);
        let y = height(&draw, value);
        handles.push(HandlePlace {
            x,
            y,
            shown,
            lifted: None,
        });
        if handle.level {
            marks.push(WaveMark::Level);
            // The last level handle stands on the wave's top: a faint guide
            // runs across to it.
            top = shown.then_some(y);
        } else if handle.across.is_some() {
            marks.push(WaveMark::Both);
        } else {
            marks.push(WaveMark::Sideways);
        }
    }
    let picture = WavePicture {
        signal: signal(d, &draw),
        zero: height(&draw, 0.0),
        marks,
        top,
        under: draw
            .under
            .map(|under| heights(&draw, |at| under(params, at)))
            .unwrap_or_default(),
        words_left: draw.words_left,
        notes: notes.to_string(),
        place: place.to_string(),
        live: Vec::new(),
        stack: None,
    };
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    parts.hash(&mut hasher);
    (notes, place).hash(&mut hasher);
    for [x, y] in points.iter().chain(&picture.under) {
        x.to_bits().hash(&mut hasher);
        y.to_bits().hash(&mut hasher);
    }
    for place in &handles {
        place.x.to_bits().hash(&mut hasher);
        place.y.to_bits().hash(&mut hasher);
        place.shown.hash(&mut hasher);
    }
    FaceValue {
        line: parts.join(" "),
        key: hasher.finish(),
        parts,
        handles,
        curves: vec![FaceCurve {
            name: String::new(),
            output: 0,
            points,
            columns: Vec::new(),
        }],
        picture: FacePicture::Wave(picture),
        stops: (0..face.handles.len())
            .map(|n| whole_stops(d, face, &draw, node, n))
            .collect(),
        ..FaceValue::default()
    }
}

/// The stops of handle `n` on a whole number, one for each of its values;
/// empty for a handle on any other number (module-faces.md, A whole number's
/// handle).
fn whole_stops(d: &ModuleDescriptor, face: &FaceSpec, draw: &WaveformDraw, node: &Node, n: usize) -> Vec<HandleStop> {
    let name = face.handles[n].along;
    let whole = d.param_index(name).map(|index| (index, &d.params[index]));
    let Some((index, spec)) = whole.filter(|(_, spec)| spec.options.integer) else {
        return Vec::new();
    };
    let mut set = node.params.clone();
    let places = (spec.min as i32..=spec.max as i32).map(|value| {
        set[index] = value as f32;
        let [x, y] = (draw.handle)(&set, n);
        HandlePlace {
            x,
            y: height(draw, y),
            shown: true,
            lifted: None,
        }
    });
    super::stops(node, name, places)
}

/// The signal colour of the output the face draws: the captured output, or
/// the module's first.
fn signal(d: &ModuleDescriptor, draw: &WaveformDraw) -> kudelma_style::SignalRole {
    let port = draw
        .capture
        .and_then(|capture| d.outputs.iter().find(|port| port.name == capture.out))
        .or_else(|| d.outputs.first());
    port.map_or(kudelma_style::SignalRole::Modulation, |port| {
        crate::scene::signal_role(port.signal)
    })
}

/// Display value `name` as the face read it, if it read it.
fn read(id: ModuleId, widget: usize, face: &FaceSpec, name: &str, readings: &FaceReadings) -> Option<f32> {
    let index = face.reads.iter().position(|read| *read == name)?;
    let value = readings.reads.get(&(id.0, widget, index)).copied()?;
    value.is_finite().then_some(value)
}

/// What comes in and what goes out now, for a face that draws one over the
/// other: "Input 0.37, output 0.74." `None` for a cycle, or before a
/// reading. The whole line says it on request, for a player who does not see
/// the dot.
pub(crate) fn now_words(id: ModuleId, widget: usize, face: &FaceSpec, readings: &FaceReadings) -> Option<String> {
    let FaceDraw::Waveform(WaveformDraw {
        phase: Some(phase),
        out: Some(out),
        ..
    }) = face.draws
    else {
        return None;
    };
    let [phase, out] = [phase, out].map(|name| read(id, widget, face, name, readings));
    let said = super::number_line::said_phase;
    Some(format!("Input {}, output {}.", said(phase?), said(out?)))
}

/// Where the dot is now: on the drawn cycle at the phase the module reads,
/// or at `captured`'s place when the face captures its cycle. No dot for a
/// face without a phase, or before its first reading. With motion reduced
/// the reading itself steps every 250 ms, as a light's does.
pub(crate) fn live(
    id: ModuleId,
    widget: usize,
    face: &FaceSpec,
    node: &Node,
    readings: &FaceReadings,
    captured: Option<&[[f32; 2]]>,
) -> ContourLive {
    let FaceDraw::Waveform(draw) = face.draws else {
        return ContourLive::default();
    };
    let mut live = ContourLive {
        every_voice: true,
        ..ContourLive::default()
    };
    let Some(phase) = draw.phase.and_then(|name| read(id, widget, face, name, readings)) else {
        return live;
    };
    // The captured cycle runs from phase 0; the face from its start.
    let y = match captured {
        Some(points) if !points.is_empty() => {
            let x = phase.clamp(0.0, 1.0);
            let at = ((x * (points.len() - 1) as f32).round() as usize).min(points.len() - 1);
            points[at][1]
        }
        _ => {
            let x = (phase - (draw.start)(&node.params)).rem_euclid(1.0);
            match draw.wave {
                WaveCycle::Params(wave) => height(&draw, wave(&node.params, node.all_data(), x.min(1.0 - 1e-6))),
                // The registry refuses a drawn wave with a phase to ride.
                WaveCycle::Drawn(_) => f32::NAN,
            }
        }
    };
    let x = (phase.clamp(0.0, 1.0) - (draw.start)(&node.params)).rem_euclid(1.0);
    live.dots[0] = Some([x, y]);
    live
}

/// The words the face writes: its voices' notes, or with none, the
/// module's own words, as the LFO's wavetable name. The tile, its
/// description, and the S line all take them from here.
pub(crate) fn words(
    controller: &kudelma_core::Controller,
    (id, node, index, face): (ModuleId, &Node, usize, &FaceSpec),
    readings: &FaceReadings,
) -> String {
    let notes = notes(id, index, face, node.descriptor, readings);
    match face.draws {
        FaceDraw::Waveform(WaveformDraw { words: Some(words), .. }) if notes.is_empty() => {
            // The displays the face reads, as they last came.
            let mut displays = [0.0; kudelma_core::MAX_DISPLAYS];
            for name in face.reads {
                if let Some(slot) = node.descriptor.display_index(name)
                    && let Some(value) = read(id, index, face, name, readings)
                {
                    displays[slot] = value;
                }
            }
            crate::scene::panel_text(controller, (id, node), words, Some(&displays))
        }
        _ => notes,
    }
}

/// The whole spoken line of the face now: its name and settings, its words,
/// the table it shows, where a slow cycle is, and what goes in and out.
pub(crate) fn line(
    controller: &kudelma_core::Controller,
    (id, node, widget, face): (ModuleId, &Node, usize, &FaceSpec),
    readings: &FaceReadings,
) -> String {
    let words = words(controller, (id, node, widget, face), readings);
    let mut value = value(
        node.descriptor,
        face,
        node,
        (&words, ""),
        None,
        readings.newest_of(id, face, node.descriptor),
    );
    stack::put_waves(controller, (id, node, face), &mut value);
    let mut line = vec![value.line];
    let place = place(controller, (id, node, widget, face), readings);
    if !place.is_empty() {
        line.push(format!("{place}."));
    }
    line.extend(now_words(id, widget, face, readings));
    line.join(" ")
}

/// Where a cycle too slow to see move is now, in the module's own words, as
/// the LFO's in Time: "1 h 12 min into 3 h". Empty for a face without them,
/// and before its first reading.
pub(crate) fn place(
    controller: &kudelma_core::Controller,
    (id, node, index, face): (ModuleId, &Node, usize, &FaceSpec),
    readings: &FaceReadings,
) -> String {
    let FaceDraw::Waveform(WaveformDraw {
        place: Some(words),
        phase: Some(name),
        ..
    }) = face.draws
    else {
        return String::new();
    };
    let Some((phase, display)) = read(id, index, face, name, readings).zip(node.descriptor.display_index(name)) else {
        return String::new();
    };
    let mut displays = [0.0; kudelma_core::MAX_DISPLAYS];
    displays[display] = phase;
    crate::scene::panel_text(controller, (id, node), words, Some(&displays))
}

/// The voices' notes the face writes: each voice's pitch from its voice
/// reads, rounded to the nearest semitone, in voice order, the first
/// [`MOST_NOTES`] by name and "+N" past them: "C4, E4, G4". Empty before
/// any reading.
pub(crate) fn notes(
    id: ModuleId,
    widget: usize,
    face: &FaceSpec,
    d: &ModuleDescriptor,
    readings: &FaceReadings,
) -> String {
    if super::contour::voice_reads(face, d).is_none() {
        return String::new();
    }
    let read = |index: usize| {
        readings
            .reads
            .get(&(id.0, widget, index))
            .copied()
            .filter(|value| value.is_finite())
    };
    let count = read(VOICE_READS + MAX_VOICE_VALUES).map_or(0, |count| count.max(0.0) as usize);
    let pitches: Vec<f32> = (0..count.min(MAX_VOICE_VALUES))
        .filter_map(|voice| read(VOICE_READS + voice))
        .collect();
    note_words(&pitches)
}

/// Pitches as note names, the first [`MOST_NOTES`] and "+N" past them.
pub(crate) fn note_words(pitches: &[f32]) -> String {
    let mut words: Vec<String> = pitches
        .iter()
        .take(MOST_NOTES)
        // A semitone is a twelfth of 0.1: rounded to it, the name has no cents.
        .map(|pitch| kudelma_core::note_text((pitch * 120.0).round() / 120.0))
        .collect();
    if pitches.len() > MOST_NOTES {
        let more = format!("+{}", pitches.len() - MOST_NOTES);
        if let Some(last) = words.last_mut() {
            last.push(' ');
            last.push_str(&more);
        }
    }
    words.join(", ")
}

#[cfg(test)]
mod tests;
