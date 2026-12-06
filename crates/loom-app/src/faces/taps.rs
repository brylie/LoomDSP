//! The taps face in the app (module-faces.md, The taps face): its still
//! picture, its handles, its readouts, and its words, from the module's own
//! functions in its `FaceDraw::Taps`.
//!
//! The module gives its time, its stems, and its words; this file places
//! them on the face's fixed logarithmic axis and names the axis's ends and
//! decades. It runs on the control thread when the face's key changes.

use super::value_words;
use loom_canvas::{Decade, EchoPicture, EchoStem, FacePicture, FaceValue, HandlePlace, log_position};
use loom_core::{FaceDraw, FaceSpec, ModuleDescriptor, Node, PanelRead, Tempo};

/// The decades a taps axis may tick, in seconds, with their labels
/// (module-faces.md, Decade ticks).
const DECADES: [(f32, &str); 4] = [(0.001, "1 ms"), (0.01, "10 ms"), (0.1, "100 ms"), (1.0, "1 s")];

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
    let FaceDraw::Taps { stems, line, axis, .. } = face.draws else {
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
        stems: picture
            .stems
            .iter()
            .map(|stem| EchoStem {
                at: log_position(stem.time, axis),
                level: stem.level,
                faded: stem.faded,
                holds_handle: picture
                    .handles
                    .iter()
                    .any(|&[seconds, _]| same_time(seconds, stem.time)),
            })
            .collect(),
    };
    let handles = face
        .handles
        .iter()
        .enumerate()
        .map(|(index, handle)| {
            let shown = handle
                .params()
                .filter_map(|p| d.param_index(p))
                .any(|i| d.is_shown(i, params));
            let [seconds, level] = picture.handles.get(index).copied().unwrap_or_default();
            HandlePlace {
                x: log_position(seconds, axis),
                y: level,
                shown,
            }
        })
        .collect();
    // Each handle's readout in its knob's words; a held time adds where it
    // is held (module-faces.md, The handles).
    let held = picture.held.then(|| loom_core::seconds_text(picture.time, None));
    let readouts = face
        .handle_params()
        .filter_map(|p| d.param_index(p))
        .filter_map(|i| {
            let spec = node.spec(i)?;
            let words = value_words(&spec, params[i]);
            let words = match (&held, spec.unit) {
                (Some(at), "s") => format!("{words}, held at {at}"),
                _ => words,
            };
            Some((spec.label.to_string(), words))
        })
        .collect();
    let displays = [0.0; loom_core::MAX_DISPLAYS];
    let parts = sentences(&line(&PanelRead {
        displays: &displays[..d.displays.len().min(displays.len())],
        params,
        tempo: tempo.bpm,
        beats_per_bar: tempo.quarters_per_bar,
    }));
    FaceValue {
        curves: Vec::new(),
        handles,
        line: parts.join(" "),
        readouts,
        key,
        parts,
        picture: FacePicture::Taps(echoes),
    }
}

/// True when two times are one: a handle's knob value and the stem it sits
/// on, which went through samples and back, agree to a millionth.
fn same_time(a: f32, b: f32) -> bool {
    (a - b).abs() <= 1e-6 * a.abs().max(b.abs())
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

#[cfg(test)]
mod tests;
