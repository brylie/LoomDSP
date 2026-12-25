//! What a time trace face says, from its module's ports and parameters
//! (module-faces.md, The time trace). Its picture is its trace, which the
//! telemetry thread builds (`time_traces.rs`), so the still part is its
//! name and what its lines mean.

use super::number_line::said;
use kudelma_canvas::{FacePicture, FaceValue, LineNow};
use kudelma_core::{FaceSpec, ModuleDescriptor, Node, SignalType, TRACE_SECONDS, TraceFrom, TraceLine, TraceLook};

/// The face's words, as parts of its spoken line: its name and mode, what
/// its plot shows over the time it spans, as "In and Out over the last 2
/// seconds", and what its lane shows, as "Gate under them".
pub(crate) fn value(d: &ModuleDescriptor, face: &FaceSpec, node: &Node) -> FaceValue {
    use std::hash::{Hash, Hasher};
    let mut parts = vec![format!("{}.", super::name(d, face, &node.params))];
    if let Some(draw) = face.time_trace() {
        parts.extend(lines_words(d, draw.lines));
    }
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    parts.hash(&mut hasher);
    FaceValue {
        line: parts.join(" "),
        key: hasher.finish(),
        parts,
        picture: FacePicture::TimeTrace,
        ..FaceValue::default()
    }
}

/// What the lines show, by their ports' labels: the plot's lines over the
/// time the trace spans, then the lane's under them, each a sentence.
pub(crate) fn lines_words(d: &ModuleDescriptor, lines: &[TraceLine]) -> Vec<String> {
    let label = |from: TraceFrom| {
        let label = match from {
            TraceFrom::Input(name) => d.inputs.iter().find(|p| p.name == name).map(|p| p.label),
            TraceFrom::Output(name) => d.outputs.iter().find(|p| p.name == name).map(|p| p.label),
        };
        label.unwrap_or(from.port())
    };
    let join = |names: Vec<&str>| match names.as_slice() {
        [] => String::new(),
        [one] => (*one).to_string(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    };
    let (lane, plot): (Vec<&TraceLine>, Vec<&TraceLine>) = lines.iter().partition(|line| line.look == TraceLook::Lane);
    let mut words = Vec::new();
    if !plot.is_empty() {
        let names = join(plot.iter().map(|line| line_label(line, label(line.from))).collect());
        words.push(format!("{names} over the last {TRACE_SECONDS} seconds."));
    }
    if !lane.is_empty() {
        let names = join(lane.iter().map(|line| label(line.from)).collect());
        words.push(format!("{names} under them."));
    }
    words
}

/// What the lines read now, for the face's description and S
/// (module-faces.md, The time trace). Each line on the plot gives its newest
/// value, or, for audio, its peak in the window, since an audio value
/// changes too fast to mean anything. Each lane says whether its gate is
/// high and how many times it rose in the window, or that it did not. A line with no reading
/// yet says nothing.
///
/// A line in `adds` with a value adds a parameter to an input that has a
/// cable, so it also says what it adds, as "Level 0.80, B plus Threshold
/// 0.50" (module-faces.md, The time trace).
pub(crate) fn live_words(
    d: &ModuleDescriptor,
    lines: &[TraceLine],
    now: &[LineNow],
    adds: &[Option<f32>],
) -> Vec<String> {
    let port = |from: TraceFrom| match from {
        TraceFrom::Input(name) => d.inputs.iter().find(|p| p.name == name),
        TraceFrom::Output(name) => d.outputs.iter().find(|p| p.name == name),
    };
    let mut values = Vec::new();
    let mut lanes = Vec::new();
    for (i, (line, now)) in lines.iter().zip(now).enumerate() {
        let Some(port) = port(line.from) else {
            continue;
        };
        if line.look == TraceLook::Lane {
            let Some(value) = now.value else {
                continue;
            };
            let state = if value > kudelma_core::signal::GATE_HIGH {
                "high"
            } else {
                "low"
            };
            let rose = match now.rises {
                0 => "did not rise".to_string(),
                1 => "rose once".to_string(),
                n => format!("rose {n} times"),
            };
            lanes.push(format!(
                "{} {state}, {rose} in the last {TRACE_SECONDS} seconds.",
                port.label
            ));
        } else if port.signal == SignalType::Audio {
            if let Some(peak) = now.peak {
                values.push(format!("{} peak {}", port.label, said(peak, 2)));
            }
        } else if let Some(value) = now.value {
            values.push(format!("{} {}", line_label(line, port.label), said(value, 2)));
            let added = line.plus.zip(adds.get(i).copied().flatten());
            if let Some((name, offset)) = added {
                let label = d.params.iter().find(|p| p.name == name).map_or(name, |p| p.label);
                values.push(format!("{} plus {label} {}", port.label, said(offset, 2)));
            }
        }
    }
    let mut words = Vec::new();
    if !values.is_empty() {
        words.push(format!("{}.", values.join(", ")));
    }
    words.extend(lanes);
    words
}

/// For each line, the set value of the parameter it adds, when the input
/// it adds it to has a cable (`patched` says, by input index); `None` for
/// any other line. With no cable the line is the set value alone, which
/// its own reading already says.
pub(crate) fn added_by_cable(
    d: &ModuleDescriptor,
    lines: &[TraceLine],
    node: &Node,
    patched: impl Fn(usize) -> bool,
) -> Vec<Option<f32>> {
    lines
        .iter()
        .map(|line| {
            let name = line.plus?;
            let TraceFrom::Input(input) = line.from else {
                return None;
            };
            let port = d.inputs.iter().position(|p| p.name == input)?;
            let index = d.params.iter().position(|p| p.name == name)?;
            patched(port).then(|| node.params.get(index).copied()).flatten()
        })
        .collect()
}

/// The name a line goes by: its port's label, or "Level" for a line that
/// adds a parameter to its port, as Compare's B plus Threshold, since it
/// shows the level the module uses, not the port.
fn line_label<'a>(line: &TraceLine, port: &'a str) -> &'a str {
    if line.plus.is_some() { "Level" } else { port }
}

#[cfg(test)]
mod tests;
