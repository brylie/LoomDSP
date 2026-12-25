//! A body face's picture and words, from its module's display values
//! (module-faces.md, The body form).

use super::FaceReadings;
use kudelma_canvas::{BodyPicture, FacePicture, FaceValue};
use kudelma_core::{FaceDraw, FaceSpec, ModuleDescriptor, ModuleId, Node};

/// What a body face reads now.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct BodyNow {
    /// How far it swings, from 0 to 1.
    pub swing: f32,
    /// How long its note rings, in seconds; 0 before the module has run.
    pub rings: f32,
    /// How far the wires under a skin are thrown, from 0 to 1.
    pub rattle: f32,
    /// Where the hand or the stick is, from 0 at the left to 1 at the right. `None`
    /// before the module has run, and on one that no hand moves.
    pub moves: Option<f32>,
}

/// What module `id`'s body face, its widget `widget`, reads now.
pub(crate) fn now(
    id: ModuleId,
    widget: usize,
    d: &ModuleDescriptor,
    face: &FaceSpec,
    readings: &FaceReadings,
) -> BodyNow {
    let FaceDraw::Body {
        swing,
        rings,
        rattle,
        moves,
        ..
    } = face.draws
    else {
        return BodyNow::default();
    };
    // What falls to rest is last sent somewhere under half a step, so that is rest.
    let moving = |value: f32| if crate::lights::level(value) == 0 { 0.0 } else { value };
    let read = |name: &str| {
        let index = face.reads.iter().position(|read| *read == name)?;
        d.display_index(name)?;
        let value = readings.reads.get(&(id.0, widget, index)).copied()?;
        value.is_finite().then_some(value)
    };
    BodyNow {
        swing: read(swing).map_or(0.0, moving),
        rings: read(rings).unwrap_or(0.0),
        rattle: rattle.and_then(read).map_or(0.0, moving),
        moves: moves.and_then(read),
    }
}

/// The shape the canvas draws for `shape`.
fn shape(shape: kudelma_core::BodyShape) -> kudelma_canvas::BodyShape {
    match shape {
        kudelma_core::BodyShape::Bar => kudelma_canvas::BodyShape::Bar,
        kudelma_core::BodyShape::Tube => kudelma_canvas::BodyShape::Tube,
        kudelma_core::BodyShape::Bowl => kudelma_canvas::BodyShape::Bowl,
        kudelma_core::BodyShape::Tine => kudelma_canvas::BodyShape::Tine,
        kudelma_core::BodyShape::String => kudelma_canvas::BodyShape::String,
        kudelma_core::BodyShape::Skin { wires } => kudelma_canvas::BodyShape::Skin { wires },
        kudelma_core::BodyShape::Shell { beads, size } => kudelma_canvas::BodyShape::Shell { beads, size },
        kudelma_core::BodyShape::Bowed { bows, weight, turns } => {
            kudelma_canvas::BodyShape::Bowed { bows, weight, turns }
        }
        kudelma_core::BodyShape::Plates { gap } => kudelma_canvas::BodyShape::Plates { gap },
        kudelma_core::BodyShape::Section {
            rows,
            chosen,
            bows,
            weight,
            turns,
        } => kudelma_canvas::BodyShape::Section {
            rows,
            chosen,
            bows,
            weight,
            turns,
        },
    }
}

/// The words at the face's corner for what it reads `now`, or none before the module
/// has run. They follow a note's pitch, so they are a live value and not in the
/// picture.
pub(crate) fn corner(face: &FaceSpec, node: &Node, now: BodyNow) -> String {
    let FaceDraw::Body { words, .. } = face.draws else {
        return String::new();
    };
    match words(&node.params) {
        kudelma_core::BodyWords::Time(word) if now.rings > 0.0 => {
            let time = kudelma_core::seconds_text(f64::from(now.rings), None);
            format!("{word} {time}")
        }
        kudelma_core::BodyWords::Time(_) | kudelma_core::BodyWords::Nothing => String::new(),
        kudelma_core::BodyWords::Says(word) => word.to_string(),
        kudelma_core::BodyWords::Counts(count, what) => format!("{count} {what}"),
    }
}

/// What the spoken line adds to the face's value: its `corner` words, and which voice
/// it is when the module runs `voices` voices.
pub(crate) fn live_words(corner: &str, voices: u32) -> Vec<String> {
    let mut words = Vec::new();
    if !corner.is_empty() {
        words.push(format!("{corner}."));
    }
    if voices > 1 {
        words.push(super::VOICE_ONE.to_string());
    }
    words
}

/// The face's value: its picture, its handle, its readout, and the still part of its
/// spoken line in sentences. The swing, the rattle, and the hand are neither spoken
/// nor in the picture: they never hold still, so the overlay draws them.
pub(crate) fn value(d: &ModuleDescriptor, face: &FaceSpec, node: &Node) -> FaceValue {
    value_fed(d, face, node, &|_| false)
}

/// [`value`], where `fed` says whether a cable reaches an input by its name.
/// A cable in an input of a handle's own name replaces its knob, so the
/// handle hides and its readout is empty, while its row stays, so the body
/// does not move (module-faces.md, The body form, Two plates).
pub(crate) fn value_fed(d: &ModuleDescriptor, face: &FaceSpec, node: &Node, fed: &dyn Fn(&str) -> bool) -> FaceValue {
    use std::hash::{Hash, Hasher};
    let FaceDraw::Body {
        shape: of,
        place,
        glow,
        hardness,
        tones,
        ..
    } = face.draws
    else {
        return FaceValue::default();
    };
    if let Some(tones) = tones {
        return bells(d, face, node, of, tones);
    }
    let params = &node.params;
    let mut parts = vec![format!("{}.", super::name(d, face, params))];
    let shape = shape(of(params));
    let mut handles = Vec::new();
    let mut readouts = Vec::new();
    let mut tracks = Vec::new();
    let mut falls = Vec::new();
    for handle in face.handles {
        let Some(index) = d.param_index(handle.along) else {
            continue;
        };
        let spec = &d.params[index];
        let replaced = fed(handle.along);
        let shown = d.is_shown(index, params) && !replaced;
        handles.push(kudelma_canvas::body_handle_place(shape, place(params), shown));
        let plates = matches!(shape, kudelma_canvas::BodyShape::Plates { .. });
        if let Some(upright) = track_way(shape) {
            tracks.push(place_track(spec, (index, params), (of, place), upright));
        }
        let mut words = super::value_words(spec, params[index]);
        // Up is open, so the top plate rises as Pedal falls.
        if plates {
            falls.push(true);
            words.push_str(plates_end(spec, params[index]));
        }
        if shown {
            parts.push(format!("{} {words}.", spec.label));
        }
        if replaced {
            readouts.push((String::new(), String::new()));
        } else {
            readouts.push((spec.label.to_string(), words));
        }
    }
    let picture = BodyPicture {
        shape,
        place: place(params),
        glow: glow
            .and_then(|name| d.param_index(name))
            .map_or(0.0, |index| d.params[index].normalize(params[index])),
        bells: None,
        // The ring stands round the handle, so it shows with it.
        hardness: hardness
            .and_then(|name| d.param_index(name))
            .filter(|_| handles.iter().any(|handle| handle.shown))
            .map(|index| d.params[index].normalize(params[index])),
    };
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    parts.hash(&mut hasher);
    format!("{picture:?}").hash(&mut hasher);
    FaceValue {
        line: parts.join(" "),
        key: hasher.finish(),
        parts,
        handles,
        readouts,
        tracks,
        falls,
        picture: FacePicture::Body(picture),
        ..FaceValue::default()
    }
}

/// Whether a handle on `shape` stays under the pointer, and if so whether its
/// track runs up the plot. A skin's dot, a shell's edge, and a section's
/// Position run across; a hi-hat's top plate runs up and down
/// (module-faces.md, The body form).
fn track_way(shape: kudelma_canvas::BodyShape) -> Option<bool> {
    use kudelma_canvas::BodyShape;
    match shape {
        BodyShape::Plates { .. } => Some(true),
        BodyShape::Skin { .. } | BodyShape::Shell { .. } | BodyShape::Section { .. } => Some(false),
        _ => None,
    }
}

/// What a hi-hat's Pedal readout adds at its ends: fully up, and fully down.
const PLATES_ENDS: [&str; 2] = ["  Open", "  Closed"];

/// What a hi-hat's Pedal readout adds at `value`: its end's name, or nothing
/// between them (module-faces.md, The body form, Two plates). A value just
/// inside an end that reads as the end, "Pedal 100%", names it too.
fn plates_end(spec: &kudelma_core::ParamSpec, value: f32) -> &'static str {
    let shown = super::value_words(spec, value);
    if value >= spec.max || shown == super::value_words(spec, spec.max) {
        PLATES_ENDS[1]
    } else if value <= spec.min || shown == super::value_words(spec, spec.min) {
        PLATES_ENDS[0]
    } else {
        ""
    }
}

/// A body module's function from its parameters to what the face draws.
type ShapeOf = fn(&[f32]) -> kudelma_core::BodyShape;

/// A body module's function from its parameters to where its handle stands.
type PlaceOf = fn(&[f32]) -> f32;

/// The knob position of parameter `index`, `spec`, that stands a handle at
/// each of [`TRACK`] places along its axis, from 0 to 1, by the module's
/// shape `of` and `place` at the other `params`: so a drag keeps the dot
/// under the pointer. A place past the last one a position reaches, beyond the
/// middle, holds the knob at its end, so a quick drag there still reaches
/// 100%; one before the first holds it at the other end. An `upright`
/// track is read up the plot, on the handle's height. The place moves one
/// way only as the position grows, so the places sorted give one sweep;
/// a hi-hat's plate falls as Pedal rises.
fn place_track(
    spec: &kudelma_core::ParamSpec,
    (index, params): (usize, &[f32]),
    (of, place): (ShapeOf, PlaceOf),
    upright: bool,
) -> Vec<f32> {
    let mut at = params.to_vec();
    let mut samples: Vec<(f32, f32)> = (0..=TRACK)
        .map(|step| {
            let position = step as f32 / TRACK as f32;
            at[index] = spec.denormalize(position);
            let handle = kudelma_canvas::body_handle_place(shape(of(&at)), place(&at), true);
            (if upright { handle.y } else { handle.x }, position)
        })
        .collect();
    samples.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut low = 0;
    (0..=TRACK)
        .map(|step| {
            let x = step as f32 / TRACK as f32;
            while low + 1 < samples.len() && samples[low + 1].0 < x {
                low += 1;
            }
            let [(a, from), (b, to)] = [samples[low], samples[(low + 1).min(TRACK)]];
            if x <= samples[0].0 {
                samples[0].1
            } else if x >= samples[TRACK].0 {
                samples[TRACK].1
            } else if b == a {
                from
            } else {
                from + (to - from) * (x - a) / (b - a)
            }
        })
        .collect()
}

/// On a shaken shell, the size it plays at `live`, the parameters it plays
/// now, in percent of the largest, while that differs from the set one;
/// `None` on any other body, and where the two are one, so the overlay draws
/// the set size (module-faces.md, The body form, A shaken shell).
pub(crate) fn played_size(face: &FaceSpec, node: &Node, live: &[f32]) -> Option<u8> {
    let FaceDraw::Body { shape: of, .. } = face.draws else {
        return None;
    };
    let (kudelma_core::BodyShape::Shell { size: set, .. }, kudelma_core::BodyShape::Shell { size: now, .. }) =
        (of(&node.params), of(live))
    else {
        return None;
    };
    (now != set).then_some(now)
}

/// On a bell, how many times a second its slowest pair beats at the Beats of
/// `live`, the parameters it plays now, while that differs from the set rate
/// by more than a thousandth; `None` on any other body, and where the two are
/// one, so no dashed line shows (module-faces.md, The bells form, The beat).
pub(crate) fn played_rate(face: &FaceSpec, node: &Node, live: &[f32]) -> Option<f32> {
    let FaceDraw::Body { tones: Some(tones), .. } = face.draws else {
        return None;
    };
    let beats = node.descriptor.param_index(tones.beats)?;
    let slowest = |params: &[f32]| (tones.tones)(params).iter().find_map(|tone| tone.beat).unwrap_or(0.0);
    // The knobs' values with only Beats as it plays, so a moving Instrument
    // draws no played line.
    let mut moved = node.params.clone();
    moved[beats] = *live.get(beats)?;
    let (set, played) = (slowest(&node.params), slowest(&moved));
    ((played - set).abs() > 1e-3 * set.max(1.0)).then_some(played)
}

/// How many places a bell's or a skin's track has along its handle's axis:
/// enough that the handle stays under the pointer to within a pixel at the
/// largest face.
const TRACK: usize = 256;

/// The rate one hears from the slowest pair of `tones`, with one decimal:
/// "2.1".
fn rate_words(rate: f32) -> String {
    format!("{rate:.1}")
}

/// A bell's face value: its tones and its beat, the Beats handle on the beat
/// line with its track, and its words (module-faces.md, The bells form).
fn bells(
    d: &ModuleDescriptor,
    face: &FaceSpec,
    node: &Node,
    of: fn(&[f32]) -> kudelma_core::BodyShape,
    tones: kudelma_core::BodyTones,
) -> FaceValue {
    use std::hash::{Hash, Hasher};
    let params = &node.params;
    let mut parts = vec![format!("{}.", super::name(d, face, params))];
    let found = (tones.tones)(params);
    let slowest = |found: &[kudelma_core::BodyTone]| found.iter().find_map(|tone| tone.beat).unwrap_or(0.0);
    let rate = slowest(&found);
    let beats = d.param_index(tones.beats);
    // How many times faster than Beats the slowest pair beats: the same at any
    // Beats, so it is read at 1 Hz, which also serves when Beats is 0.
    let factor = beats.map_or(1.0, |index| {
        let mut at_one = params.clone();
        at_one[index] = 1.0;
        slowest(&(tones.tones)(&at_one))
    });
    let mut handles = Vec::new();
    let mut readouts = Vec::new();
    let mut tracks = Vec::new();
    if let Some(index) = beats {
        let spec = &d.params[index];
        let shown = d.is_shown(index, params);
        handles.push(kudelma_canvas::bells_handle_place(rate, shown));
        let mut words = super::value_words(spec, params[index]);
        // The knob and the rate one hears, linked, wherever either is said;
        // on a bell whose slowest pair beats at Beats they are one.
        if (factor - 1.0).abs() > 1e-3 {
            words = format!("{words}. The slowest pair beats {} times a second", rate_words(rate));
        }
        if shown {
            parts.push(format!("{} {words}.", spec.label));
        }
        readouts.push((spec.label.to_string(), words));
        tracks.push(
            (0..=TRACK)
                .map(|step| {
                    kudelma_canvas::bells_rate_at(step as f32 / TRACK as f32)
                        .filter(|_| factor > 0.0)
                        .map_or(f32::INFINITY, |heard| {
                            spec.normalize((heard / factor).clamp(spec.min, spec.max))
                        })
                })
                .collect(),
        );
    }
    let loudest = found
        .iter()
        .map(|tone| tone.level)
        .fold(0.0f32, f32::max)
        .max(f32::EPSILON);
    // The note stands where no tone is, as on the tubular bell.
    let tick = !found.iter().any(|tone| (tone.ratio - 1.0).abs() < 0.03);
    if tick {
        parts.push("The note stands where no tone is.".to_string());
    }
    let hardness = d
        .param_index(tones.hardness)
        .map_or(0.5, |index| d.params[index].normalize(params[index]));
    let picture = BodyPicture {
        shape: shape(of(params)),
        bells: Some(kudelma_canvas::BellsPicture {
            tube: of(params) == kudelma_core::BodyShape::Tube,
            hardness,
            tones: found
                .iter()
                .map(|tone| kudelma_canvas::BellTone {
                    ratio: tone.ratio,
                    level: tone.level / loudest,
                    beat: tone.beat,
                    upper: tone.upper,
                })
                .collect(),
            tick,
            beat: rate,
        }),
        ..BodyPicture::default()
    };
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    parts.hash(&mut hasher);
    format!("{picture:?}").hash(&mut hasher);
    FaceValue {
        line: parts.join(" "),
        key: hasher.finish(),
        parts,
        handles,
        readouts,
        tracks,
        picture: FacePicture::Body(picture),
        ..FaceValue::default()
    }
}

#[cfg(test)]
mod tests;
