//! The taps face in the app (module-faces.md, The taps face): its still
//! picture, its handles, its readouts, and its words, from the module's own
//! functions in its `FaceDraw::Taps`.
//!
//! The module gives its time, its stems, and its words; this file places
//! them on the face's fixed logarithmic axis and names the axis's ends and
//! decades. It runs on the control thread when the face's key changes.

use super::value_words;
use loom_canvas::{Decade, EchoPicture, EchoStem, End, FacePicture, FaceValue, HandlePlace, log_position};
use loom_core::{FaceDraw, FaceSpec, ModuleDescriptor, Node, PanelRead, TapsPicture, Tempo};

/// The decades a taps axis may tick, in seconds, with their labels
/// (module-faces.md, Decade ticks).
const DECADES: [(f32, &str); 4] = [(0.001, "1 ms"), (0.01, "10 ms"), (0.1, "100 ms"), (1.0, "1 s")];

/// The least step along the axis, as a share of its length, between two
/// stems the face keeps (see [`thinned`]).
const THIN: f32 = 0.001;

/// What a taps face shows now: its stems from the module's own function,
/// each handle's place, its readouts, and its words in sentences.
pub(crate) fn value(
    d: &ModuleDescriptor,
    face: &FaceSpec,
    node: &Node,
    sample_rate: f32,
    tempo: Tempo,
    key: u64,
) -> FaceValue {
    let FaceDraw::Taps {
        stems,
        line,
        axis,
        choice_place,
        beats,
        ..
    } = face.draws
    else {
        return FaceValue::default();
    };
    let params = &node.params;
    let picture = stems(params, tempo, f64::from(sample_rate));
    let echoes = EchoPicture {
        ends: [end_label(axis[0]), end_label(axis[1])],
        decades: DECADES
            .iter()
            .filter(|(seconds, _)| axis[0] < *seconds && *seconds < axis[1])
            .map(|&(seconds, label)| Decade {
                at: log_position(seconds, axis),
                label: label.to_string(),
            })
            .collect(),
        stems: thinned(&picture, axis),
        beats: if beats { beat_places(tempo, axis) } else { Vec::new() },
        hollow: picture.hollow,
        // A stem at time 0, the All-Pass's first output, is never thinned:
        // it is the first kept.
        first_echo: usize::from(picture.stems.first().is_some_and(|stem| stem.time <= 0.0)),
        past: picture
            .handles
            .iter()
            .map(|&[seconds, _]| {
                if seconds < axis[0] {
                    Some(End::Low)
                } else if seconds > axis[1] {
                    Some(End::High)
                } else {
                    None
                }
            })
            .collect(),
    };
    let handles = face
        .handles
        .iter()
        .enumerate()
        .map(|(index, handle)| {
            let [seconds, level] = picture.handles.get(index).copied().unwrap_or_default();
            HandlePlace {
                x: log_position(seconds, axis),
                y: level,
                shown: shown(d, handle.along, params),
            }
        })
        .collect();
    // Each shown handle's readout in its knob's words, or for a choice its
    // name and the time it gives; a held time adds where it is held
    // (module-faces.md, The handles; delay-effect.md, When the face is
    // built).
    let time_words = loom_core::seconds_text(picture.time, None);
    let at = if picture.held {
        format!("held at {time_words}")
    } else {
        time_words
    };
    let readouts = face
        .handles
        .iter()
        .filter(|handle| shown(d, handle.along, params))
        .filter_map(|handle| d.param_index(handle.along))
        .filter_map(|i| {
            let spec = node.spec(i)?;
            let words = value_words(&spec, params[i]);
            // A choice always says its time; a time says it only when held.
            let with_time = !spec.options.choices.is_empty() || (spec.unit == "s" && picture.held);
            let words = if with_time { format!("{words}, {at}") } else { words };
            Some((spec.label.to_string(), words))
        })
        .collect();
    // The words read the display values from the picture: `time_now` is
    // T and `held` whether T is held, the same reading as the stems.
    let mut displays = [0.0; loom_core::MAX_DISPLAYS];
    for (value, display) in displays.iter_mut().zip(d.displays) {
        *value = match display.name {
            "time_now" => picture.time as f32,
            "held" => f32::from(u8::from(picture.held)),
            _ => 0.0,
        };
    }
    let parts = sentences(&line(&PanelRead {
        displays: &displays[..d.displays.len().min(displays.len())],
        params,
        tempo: tempo.bpm,
        quarters_per_bar: tempo.quarters_per_bar,
        // A taps face's line speaks of its taps, never of a cable.
        inputs_cabled: 0,
    }));
    FaceValue {
        curves: Vec::new(),
        handles,
        line: parts.join(" "),
        readouts,
        key,
        parts,
        picture: FacePicture::Taps(echoes),
        choices: face
            .handles
            .iter()
            .map(|handle| choice_places(d, handle.along, params, tempo, choice_place, axis))
            .collect(),
        // A level handle's height is a repeat's level, which its value
        // alone does not say (module-faces.md, The taps face, The handles).
        handle_meanings: face
            .handles
            .iter()
            .enumerate()
            .map(|(index, handle)| match (handle.level, picture.hollow == Some(index)) {
                (true, true) => "the level the next pass comes back at",
                (true, false) => "the height of the second repeat",
                (false, _) => "",
            })
            .collect(),
    }
}

/// The true place of each choice of the handle on `along`, if it is a
/// choice the face places: the note's own length, before any hold, along
/// the axis and not clamped to it. Empty for any other handle.
fn choice_places(
    d: &ModuleDescriptor,
    along: &str,
    params: &[f32],
    tempo: Tempo,
    place: Option<loom_core::ChoicePlace>,
    [low, high]: [f32; 2],
) -> Vec<f32> {
    let (Some(place), Some(spec)) = (place, d.param_index(along).and_then(|i| d.params.get(i))) else {
        return Vec::new();
    };
    let span = f64::from(high / low).ln();
    (0..spec.options.choices.len())
        .map(|index| ((place(params, tempo, index) / f64::from(low)).ln() / span) as f32)
        .collect()
}

/// The beat ticks' places along the axis, shortest first: each power of two
/// of the beat from 1/16 to a whole note, in quarter notes, and 1 bar, at
/// the tempo; those inside the axis, a bar that is a whole note once
/// (module-faces.md, The taps face, Beat ticks).
fn beat_places(tempo: Tempo, axis: [f32; 2]) -> Vec<f32> {
    let mut quarters = vec![0.25, 0.5, 1.0, 2.0, 4.0, tempo.quarters_per_bar];
    quarters.sort_by(f64::total_cmp);
    quarters.dedup();
    quarters
        .into_iter()
        .map(|q| (q * 60.0 / tempo.bpm) as f32)
        .filter(|&seconds| axis[0] <= seconds && seconds <= axis[1])
        .map(|seconds| log_position(seconds, axis))
        .collect()
}

/// True when the handle on `along` shows: its parameter shows in this
/// mode.
fn shown(d: &ModuleDescriptor, along: &str, params: &[f32]) -> bool {
    d.param_index(along).is_some_and(|i| d.is_shown(i, params))
}

/// The stems placed on the axis, each closer than a thousandth of the axis
/// to the one kept before it left out, unless it holds a handle or is the
/// last: no face can tell them apart, and a short time at full feedback
/// would give thousands. The spoken count is the module's, not this.
fn thinned(picture: &TapsPicture, axis: [f32; 2]) -> Vec<EchoStem> {
    let mut kept: Vec<EchoStem> = Vec::new();
    let count = picture.stems.len();
    for (i, stem) in picture.stems.iter().enumerate() {
        let echo = EchoStem {
            at: log_position(stem.time, axis),
            level: stem.level,
            faded: stem.faded,
            holds_handle: picture.handle_stems.contains(&Some(i)),
        };
        let close = kept.last().is_some_and(|last| echo.at - last.at < THIN);
        if !close || echo.holds_handle || i + 1 == count {
            kept.push(echo);
        }
    }
    kept
}

/// An axis end's label: a fixed string with no trailing zeros, "0.1 ms",
/// "200 ms", "2 s", not a knob's text (module-faces.md, End labels).
pub(crate) fn end_label(seconds: f32) -> String {
    let tenths = |value: f32| (value * 10.0).round() / 10.0;
    if seconds < 1.0 {
        format!("{} ms", tenths(seconds * 1_000.0))
    } else {
        format!("{} s", tenths(seconds))
    }
}

/// A module's words as the sentences of a face's spoken line, each with its
/// full stop: "Delay Line. 200 ms." gives "Delay Line." and "200 ms.". The
/// first, the name, is never dropped (module-faces.md, A face on a tile).
pub(crate) fn sentences(text: &str) -> Vec<String> {
    let mut parts: Vec<String> = text
        .split(". ")
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .map(|part| {
            if part.ends_with('.') {
                part.to_string()
            } else {
                format!("{part}.")
            }
        })
        .collect();
    if parts.is_empty() {
        parts.push(String::new());
    }
    parts
}

/// The index of a taps face's time parameter: its first handle in seconds.
/// Its band runs from the time the module moves to (module-faces.md, The
/// band shows modulation).
pub(crate) fn time_param(d: &ModuleDescriptor, face: &FaceSpec) -> Option<usize> {
    face.handles
        .iter()
        .filter_map(|handle| d.param_index(handle.along))
        .find(|&i| d.params[i].unit == "s")
}

/// The parameter whose cable and assignments move a taps face's time
/// handle `along`: the shown one of the time handle and its alternate, so
/// Note's in Notes mode. Its band and sentence still take the time's
/// anchor, axis, and words (module-faces.md, The band shows modulation).
/// Any other handle is its own source.
pub(crate) fn band_source(d: &ModuleDescriptor, face: &FaceSpec, params: &[f32], along: usize) -> usize {
    if time_param(d, face) != Some(along) || d.is_shown(along, params) {
        return along;
    }
    let index = |handle: usize| face.handles.get(handle).and_then(|h| d.param_index(h.along));
    alternates(d, face)
        .into_iter()
        .filter(|&(from, _)| index(from) == Some(along))
        .filter_map(|(_, to)| index(to))
        .find(|&to| d.is_shown(to, params))
        .unwrap_or(along)
}

/// The handles that take each other's place on a taps face that places a
/// choice: its time handle and its choice handle, which never show
/// together, as pairs (from, to) of handle indices in both directions. The
/// focus moves from one to the other when a mode swaps them
/// (module-faces.md, The taps face, In Notes mode the Note handle takes its
/// place). Empty for any other face.
pub(crate) fn alternates(d: &ModuleDescriptor, face: &FaceSpec) -> Vec<(usize, usize)> {
    let FaceDraw::Taps {
        choice_place: Some(_), ..
    } = face.draws
    else {
        return Vec::new();
    };
    let param = |handle: &loom_core::Handle| d.param_index(handle.along).and_then(|i| d.params.get(i));
    let time = face
        .handles
        .iter()
        .position(|h| param(h).is_some_and(|p| p.unit == "s"));
    let choice = face
        .handles
        .iter()
        .position(|h| param(h).is_some_and(|p| !p.options.choices.is_empty()));
    match (time, choice) {
        (Some(time), Some(choice)) => vec![(time, choice), (choice, time)],
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests;
