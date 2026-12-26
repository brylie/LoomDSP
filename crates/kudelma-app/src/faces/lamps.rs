//! What a lamp column draws and says, from its module's count parameter
//! and the display values of the ports in use and of a fade
//! (module-faces.md, The lamp column).

use super::FaceReadings;
use kudelma_canvas::{FacePicture, FaceValue, KEY_NAMES, LampPicture, LampsLive, MAX_LAMPS};
use kudelma_core::{
    FaceDraw, FaceSpec, Graph, LampCells, LampLit, LampWords, LampsDraw, ModuleDescriptor, ModuleId, Node, SignalType,
};

/// The first read index of a lamp column's gate lights: gate `k` (from 0)
/// of a column lit by a gate mask is read `GATE_READS + k`, each a light
/// of its own that takes only its gate's latch (telemetry.md, Gate values,
/// rule 5). Far past any face's own reads, and past a contour's voices.
pub(crate) const GATE_READS: usize = 2000;

/// For a lamp column lit by a gate mask: the mask's display index and how
/// many cells read it, one gate light each.
pub(crate) fn gate_reads(face: &FaceSpec, d: &ModuleDescriptor) -> Option<(usize, usize)> {
    let draw = draw_of(face)?;
    let LampLit::Mask(name) = draw.lit else {
        return None;
    };
    let display = d.display_index(name)?;
    (d.displays[display].kind == kudelma_core::DisplayKind::Gate).then(|| (display, rows(d, &draw)))
}

/// The lamp column's drawing, if `face` is one.
fn draw_of(face: &FaceSpec) -> Option<LampsDraw> {
    match face.draws {
        FaceDraw::Lamps(draw) => Some(draw),
        _ => None,
    }
}

/// How many ports the column spans: its count parameter's top, or a key
/// column's twelve, at most [`MAX_LAMPS`].
pub(crate) fn rows(d: &ModuleDescriptor, draw: &LampsDraw) -> usize {
    match draw.cells {
        LampCells::Count(count) => d.param_index(count).map_or(0, |i| d.params[i].max as usize),
        LampCells::Keys => LampCells::KEYS,
        LampCells::Ports(cells) => usize::from(cells),
        LampCells::Voices(cells) => cells,
    }
    .min(MAX_LAMPS)
}

/// How many ports are in use now, by the count parameter, within the
/// column: every cell of a column with no count.
fn in_use(d: &ModuleDescriptor, draw: &LampsDraw, params: &[f32]) -> usize {
    let Some(count) = draw.cells.count() else {
        return rows(d, draw);
    };
    let value = d.param_index(count).and_then(|i| params.get(i)).copied().unwrap_or(0.0);
    // `max` first, so NaN gives 0.
    (value.round().max(0.0) as usize).min(rows(d, draw))
}

/// The rows of a fixed column beside inputs whose input has no cable: the
/// module ignores such an input, so its row has no slot
/// (module-faces.md, The lamp column).
fn bare(d: &ModuleDescriptor, draw: &LampsDraw, patched: &dyn Fn(super::Port<'_>) -> bool) -> u16 {
    if draw.outputs || !matches!(draw.cells, LampCells::Ports(_)) {
        return 0;
    }
    let ports = d.inputs.iter().skip(draw.first).take(rows(d, draw));
    ports
        .enumerate()
        .filter(|(_, port)| !patched(super::Port::In(port.name)))
        .fold(0, |bare, (row, _)| bare | 1 << row)
}

/// The count parameter of module `id`'s lamp column and how many of the
/// column's ports it puts in use, as it is set. The number is `None` while an
/// assignment that is on moves the count: a port past the set one may be in
/// use then, so nothing marks it as unused. `None` for a module with no
/// counted column.
pub(crate) fn set_count(graph: &Graph, id: ModuleId) -> Option<(usize, Option<usize>)> {
    let (draw, node) = column(graph, id)?;
    let count = node.descriptor.param_index(draw.cells.count()?)?;
    let moved = graph
        .assignments()
        .any(|(_, a)| a.enabled && (a.target, a.param) == (id, count));
    let now = (!moved).then(|| in_use(node.descriptor, &draw, &node.params));
    Some((count, now))
}

/// What a port that a count can leave out says about its use.
pub(crate) struct PortUse {
    /// True while the module does not use the port as it is set, so its jack
    /// and its label are dim.
    pub unused: bool,
    /// The words, with no full stop at the end.
    pub words: String,
}

/// Whether module `id` uses a port, for a port past its set count, such as
/// "Not in use: Steps is 3. Stays low". `None` for a port that needs no
/// words. While an assignment moves the count, a port that a lower count
/// leaves out says when it is in use, "In use while Count is 5 or more",
/// which holds wherever the count is. One wording for the hover text, the
/// screen reader, and the inspector (module-faces.md, Past the count).
pub(crate) fn port_use(graph: &Graph, id: ModuleId, output: bool, port: usize) -> Option<PortUse> {
    let (count, now) = set_count(graph, id)?;
    let (draw, node) = column(graph, id)?;
    let d = node.descriptor;
    let number = port.checked_sub(draw.first)? + 1;
    if draw.outputs != output || number > rows(d, &draw) {
        return None;
    }
    let spec = &d.params[count];
    let Some(now) = now else {
        let or_more = if number < rows(d, &draw) { " or more" } else { "" };
        return (number > spec.min as usize).then(|| PortUse {
            unused: false,
            words: format!("In use while {} is {number}{or_more}", spec.label),
        });
    };
    // A gate output past the count is low, so a cable from it plays nothing.
    let low = output && d.outputs[port].signal == SignalType::Gate;
    let sends = if low { ". Stays low" } else { "" };
    (number > now).then(|| PortUse {
        unused: true,
        words: format!("Not in use: {} is {now}{sends}", spec.label),
    })
}

/// The lamp column of module `id`, and the module.
fn column(graph: &Graph, id: ModuleId) -> Option<(LampsDraw, &Node)> {
    let node = graph.node(id).filter(|node| node.unknown.is_none())?;
    let faces = node.descriptor.panel.widgets.iter().filter_map(|w| w.face_spec());
    let draw = faces.filter_map(draw_of).next()?;
    Some((draw, node))
}

/// The still picture and its words: a cell for each port in use, and the
/// face's name and count, as "Step Select lamp column. 4 steps.", or for a
/// column with no count, its name alone.
pub(crate) fn value(
    d: &ModuleDescriptor,
    face: &FaceSpec,
    node: &Node,
    patched: &dyn Fn(super::Port<'_>) -> bool,
) -> FaceValue {
    use std::hash::{Hash, Hasher};
    let Some(draw) = draw_of(face) else {
        return FaceValue::default();
    };
    let keys = draw.cells == LampCells::Keys;
    let picture = LampPicture {
        rows: rows(d, &draw),
        cells: in_use(d, &draw, &node.params),
        keys,
        bare: bare(d, &draw, patched),
        voices: matches!(draw.cells, LampCells::Voices(_)),
    };
    let mut parts = vec![format!("{}.", super::name(d, face, &node.params))];
    if !keys && !picture.voices {
        parts.push(format!("{} {}.", picture.cells, draw.noun));
    }
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    parts.hash(&mut hasher);
    picture.hash(&mut hasher);
    FaceValue {
        line: parts.join(" "),
        key: hasher.finish(),
        parts,
        picture: FacePicture::Lamps(picture),
        ..FaceValue::default()
    }
}

/// Display value `name`, as the face read it, if it read it.
fn read(id: ModuleId, widget: usize, face: &FaceSpec, name: &str, readings: &FaceReadings) -> Option<f32> {
    let index = face.reads.iter().position(|read| *read == name)?;
    let value = readings.reads.get(&(id.0, widget, index)).copied()?;
    value.is_finite().then_some(value)
}

/// A port counted from 1 as a cell's index, if it names one of the
/// column's rows.
fn cell(port: f32, cells: usize) -> Option<usize> {
    let port = port.round();
    (port >= 1.0 && port <= cells as f32).then(|| port as usize - 1)
}

/// What the column shows now: the port in use lit whole, or, during a
/// fade, lit by how far the fade has gone and the port it fades from by
/// the rest; or, lit by a mask, every cell whose bit is set. With motion
/// reduced the readings already step every 250 ms, and a cell holds as a
/// readout does (lights.rs). A port past the set count lights too, as when
/// modulation raises the count: the column reads every row, so it never
/// hides a port in use (module-faces.md, Past the count).
pub(crate) fn live(id: ModuleId, widget: usize, face: &FaceSpec, node: &Node, readings: &FaceReadings) -> LampsLive {
    let mut live = LampsLive::default();
    let Some(draw) = draw_of(face) else {
        return live;
    };
    let cells = rows(node.descriptor, &draw);
    let port = match draw.lit {
        LampLit::Port(name) => name,
        // Each gate is its own light, at its brightness: full while high,
        // then fading or holding as a gate lamp does (lights.rs).
        LampLit::Mask(_) if gate_reads(face, node.descriptor).is_some() => {
            for (gate, fill) in live.fills.iter_mut().enumerate().take(cells) {
                let lit = readings.reads.get(&(id.0, widget, GATE_READS + gate)).copied();
                *fill = lit.filter(|lit| lit.is_finite()).unwrap_or(0.0).clamp(0.0, 1.0);
            }
            return live;
        }
        LampLit::Mask(name) => {
            if let Some(mask) = read(id, widget, face, name, readings) {
                lit_by_mask(&mut live, mask, cells);
            }
            return live;
        }
        LampLit::Voices { first, count } => {
            let whole = |name| read(id, widget, face, name, readings).map(|value| value.round().max(0.0) as usize);
            if let (Some(first), Some(count)) = (whole(first), whole(count)) {
                lit_by_voices(&mut live, first, count, cells);
            }
            return live;
        }
    };
    let Some(lit) = read(id, widget, face, port, readings).and_then(|port| cell(port, cells)) else {
        return live;
    };
    let fade = draw.fade.and_then(|(from, mix)| {
        let from = read(id, widget, face, from, readings).and_then(|port| cell(port, cells))?;
        let mix = read(id, widget, face, mix, readings)?.clamp(0.0, 1.0);
        (from != lit && mix < 1.0).then_some((from, mix))
    });
    live.now = Some(lit);
    match fade {
        Some((from, mix)) => {
            live.fills[lit] = mix;
            live.fills[from] = 1.0 - mix;
        }
        None => live.fills[lit] = 1.0,
    }
    live
}

/// Lights each of the column's `cells` rows whose bit is set in `mask`, bit
/// k - 1 for cell k. A mask that is not a whole number from 0 lights none.
fn lit_by_mask(live: &mut LampsLive, mask: f32, cells: usize) {
    if mask < 0.0 || mask.fract() != 0.0 || mask > u32::MAX as f32 {
        return;
    }
    let mask = mask as u32;
    for (i, fill) in live.fills.iter_mut().enumerate().take(cells) {
        if mask & (1 << i) != 0 {
            *fill = 1.0;
        }
    }
}

/// Lights each of the column's `cells` rows whose port carries a voice, with
/// the voice's number: voice `first` on the first port of a cable of `count`
/// voices, by the function the module itself sends with.
fn lit_by_voices(live: &mut LampsLive, first: usize, count: usize, cells: usize) {
    live.voices = u8::try_from(count).unwrap_or(u8::MAX);
    for (output, (fill, number)) in live.fills.iter_mut().zip(&mut live.numbers).enumerate().take(cells) {
        if let Some(voice) = kudelma_modules::voice::split_voice(first, count, output) {
            *fill = 1.0;
            *number = u8::try_from(voice).unwrap_or(u8::MAX);
        }
    }
}

/// The name of the port at cell `index`, as its label: "Gate 3".
fn port_name(d: &ModuleDescriptor, draw: &LampsDraw, index: usize) -> &'static str {
    let ports = if draw.outputs { d.outputs } else { d.inputs };
    ports.get(draw.first + index).map_or("", |port| port.label)
}

/// The spoken line's live part: "Gate 3 high.", "A and B high.", "Fading from In 1 to
/// In 2.", "State 2.", "Code 5: bits 1 and 3 high.", "Held: C, E, G.",
/// or with none lit, the module's own words, as "Off: Enable is low."
/// (module-faces.md, The lamp column).
pub(crate) fn live_words(d: &ModuleDescriptor, face: &FaceSpec, live: &LampsLive) -> String {
    let Some(draw) = draw_of(face) else {
        return String::new();
    };
    match draw.words {
        LampWords::Code => return code_words(live),
        LampWords::Notes => return note_words(live),
        LampWords::Port(verb) if matches!(draw.lit, LampLit::Mask(_)) => return mask_words(d, &draw, live, verb),
        LampWords::Voices => return voice_words(live),
        LampWords::Port(_) | LampWords::Numbered(_) => {}
    }
    let Some(now) = live.now else {
        return draw.off.unwrap_or("").to_string();
    };
    match (live.lit().find(|&cell| cell != now), draw.words) {
        (Some(from), _) => format!(
            "Fading from {} to {}.",
            port_name(d, &draw, from),
            port_name(d, &draw, now)
        ),
        (None, LampWords::Numbered(word)) => format!("{word} {}.", now + 1),
        (None, LampWords::Port(verb)) => format!("{} {verb}.", port_name(d, &draw, now)),
        (None, LampWords::Code) => code_words(live),
        (None, LampWords::Notes) => note_words(live),
        (None, LampWords::Voices) => voice_words(live),
    }
}

/// The words for a column lit by a mask of ports: each port whose cell is
/// at full, in order, as "A and B high.", or the module's own words with
/// none. A gate's cell that fades after it falls is not named: the words
/// follow the gate, not the fade (module-faces.md, A lamp beside one jack).
fn mask_words(d: &ModuleDescriptor, draw: &LampsDraw, live: &LampsLive, verb: &str) -> String {
    let names: Vec<&str> = (live.fills.iter().enumerate())
        .filter(|&(_, &fill)| fill >= 1.0)
        .map(|(cell, _)| port_name(d, draw, cell))
        .collect();
    match names.as_slice() {
        [] => draw.off.unwrap_or("").to_string(),
        [one] => format!("{one} {verb}."),
        [rest @ .., last] => format!("{} and {last} {verb}.", rest.join(", ")),
    }
}

/// The lit keys' names, commas between them so a screen reader pauses:
/// "Held: C, E, G.", or "Nothing held." No number: the module's Count
/// readout says how many notes, one a voice, so C3 and C4 are 2 notes on
/// one key.
fn note_words(live: &LampsLive) -> String {
    let names: Vec<&str> = live.lit().filter_map(|key| KEY_NAMES.get(key).copied()).collect();
    if names.is_empty() {
        "Nothing held.".to_string()
    } else {
        format!("Held: {}.", names.join(", "))
    }
}

/// How many voices come in, and which outputs carry which: "4 voices in.
/// Outputs 1 and 2 carry voices 3 and 4.", "1 voice in. Output 1 carries voice
/// 1.", or "4 voices in. No output carries a voice." Empty before the first
/// reading.
fn voice_words(live: &LampsLive) -> String {
    if live.voices == 0 {
        return String::new();
    }
    let voices = if live.voices == 1 { "voice" } else { "voices" };
    let carried = live.numbers.iter().filter(|number| **number > 0).count();
    let first = usize::from(live.numbers[0]);
    let said = match carried {
        0 => "No output carries a voice.".to_string(),
        1 => format!("Output 1 carries voice {first}."),
        _ => format!(
            "Outputs {} carry voices {}.",
            kudelma_modules::voice::run_words(1, carried),
            kudelma_modules::voice::run_words(first, carried)
        ),
    };
    format!("{} {voices} in. {said}", live.voices)
}

/// The lit cells as a code and a list: "Code 5: bits 1 and 3 high.",
/// "Code 4: bit 3 high.", or "Code 0: no bits high."
fn code_words(live: &LampsLive) -> String {
    let lit: Vec<usize> = live.lit().collect();
    let code: u32 = lit.iter().map(|&cell| 1 << cell).sum();
    let numbers: Vec<String> = lit.iter().map(|cell| (cell + 1).to_string()).collect();
    match numbers.as_slice() {
        [] => format!("Code {code}: no bits high."),
        [one] => format!("Code {code}: bit {one} high."),
        [rest @ .., last] => format!("Code {code}: bits {} and {last} high.", rest.join(", ")),
    }
}

#[cfg(test)]
mod tests;
