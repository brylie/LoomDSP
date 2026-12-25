//! What a transfer face in its level form draws, from its module's static
//! curve and its `level` and `reduction` display values (module-faces.md,
//! The level form).

use super::FaceReadings;
use kudelma_canvas::{FaceCurve, FacePicture, FaceValue, HandlePlace, TransferLive, TransferPicture};
use kudelma_core::{FaceDraw, FaceSpec, ModuleDescriptor, ModuleId, Node};

/// The points the curve is drawn with: one each dB on the usual 60 dB
/// axis, enough for a soft knee to read as round.
const CURVE_POINTS: usize = 61;

/// A level in dB as a place on an axis from `range[0]` to `range[1]`,
/// from 0 to 1, and past them where the level is.
fn place(db: f32, range: [f32; 2]) -> f32 {
    (db - range[0]) / (range[1] - range[0])
}

/// The curve at `params`: one point each step of the input axis, as
/// places on the face.
pub(crate) fn curve_points(draw: kudelma_core::TransferDraw, params: &[f32]) -> Vec<[f32; 2]> {
    let range = draw.range_db;
    let last = (CURVE_POINTS - 1) as f32;
    (0..CURVE_POINTS)
        .map(|i| {
            let input = range[0] + (range[1] - range[0]) * i as f32 / last;
            [place(input, range), place((draw.curve)(params, input), range)]
        })
        .collect()
}

/// The curve at the values the module plays, `live`, to draw dashed over
/// the curve at the knobs', `set`; empty where the two are too close to
/// tell apart, under a thousandth of the face (module-faces.md, The level
/// form).
pub(crate) fn live_points(draw: kudelma_core::TransferDraw, set: &[f32], live: &[f32]) -> Vec<[f32; 2]> {
    let (solid, moved) = (curve_points(draw, set), curve_points(draw, live));
    let same = solid
        .iter()
        .zip(&moved)
        .all(|(p, q)| (p[1] - q[1]).abs() < 1e-3 || (p[1].is_nan() && q[1].is_nan()));
    if same { Vec::new() } else { moved }
}

/// The still picture and its words: the curve across the axis, each
/// handle's place on it, and the name, the mode, and the handles' values.
pub(crate) fn value(d: &ModuleDescriptor, face: &FaceSpec, node: &Node) -> FaceValue {
    use std::hash::{Hash, Hasher};
    let FaceDraw::Transfer(draw) = face.draws else {
        return FaceValue::default();
    };
    let params = &node.params;
    let range = draw.range_db;
    let points = curve_points(draw, params);
    let mut parts = vec![format!("{}.", super::name(d, face, params))];
    let mut said = Vec::new();
    let mut handles = Vec::new();
    let mut falling = Vec::new();
    for (index, handle) in face.handles.iter().enumerate() {
        let [input, output] = (draw.places)(params, index);
        let param = d.param_index(handle.along);
        let shown = param.is_some_and(|p| d.is_shown(p, params));
        falling.push(handle.level && param.is_some_and(|p| falls(draw, &d.params[p], params, p, index)));
        handles.push(HandlePlace {
            x: place(input, range),
            y: place(output, range),
            shown,
            lifted: false,
        });
        if let Some(p) = param.filter(|_| shown) {
            let spec = &d.params[p];
            said.push(format!(
                "{} {}",
                spec.label.to_lowercase(),
                super::value_words(spec, params[p])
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
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    parts.hash(&mut hasher);
    for [x, y] in &points {
        x.to_bits().hash(&mut hasher);
        y.to_bits().hash(&mut hasher);
    }
    if let [threshold, ratio] = &mut handles[..] {
        keep_apart(&points, (threshold, ratio), handle_room(d, face, params));
    }
    let gain = (draw.gain)(params);
    if gain {
        parts.push(GAIN_WORDS.to_string());
    }
    let picture = TransferPicture {
        live: Vec::new(),
        unity: !gain,
        ends: [format!("{} dB", signed(range[0])), format!("{} dB", signed(range[1]))],
        across: if gain {
            SIDECHAIN_AXIS.to_string()
        } else {
            String::new()
        },
    };
    for handle in &handles {
        handle.x.to_bits().hash(&mut hasher);
        handle.y.to_bits().hash(&mut hasher);
        handle.shown.hash(&mut hasher);
    }
    gain.hash(&mut hasher);
    falling.hash(&mut hasher);
    FaceValue {
        line: parts.join(" "),
        key: hasher.finish(),
        parts,
        handles,
        curves: vec![FaceCurve {
            name: String::new(),
            output: 0,
            points,
        }],
        picture: FacePicture::Transfer(picture),
        falls: falling,
        ..FaceValue::default()
    }
}

/// What the axis across reads on a face that draws the gain: the level
/// the ducker reads, from its sidechain (module-faces.md, Gain against the
/// key).
const SIDECHAIN_AXIS: &str = "Sidechain";

/// The words that say a face draws the gain, after its handles' values.
const GAIN_WORDS: &str = "Gain against the sidechain level.";

/// The least distance between two handles' centres, as a share of the
/// plot's side, at the face's own size on its panel: a handle's side and
/// `faces.handle.apart`. The plot is square, so one share serves both
/// axes. 0 where the panel has no such face.
fn handle_room(d: &ModuleDescriptor, face: &FaceSpec, params: &[f32]) -> f32 {
    let side = own_plot_width(d, face, params);
    let handle = kudelma_style::DARK.faces.handle;
    if side > 0.0 {
        (handle.size + handle.apart) / side
    } else {
        0.0
    }
}

/// The width of `face`'s plot at its own size on its module's panel, in
/// world units; 0 where the panel has no such face.
pub(super) fn own_plot_width(d: &ModuleDescriptor, face: &FaceSpec, params: &[f32]) -> f32 {
    let Some(widget) = d
        .panel
        .widgets
        .iter()
        .find(|w| w.face_spec().is_some_and(|spec| std::ptr::eq(spec, face)))
    else {
        return 0.0;
    };
    let (width, height) = d.widget_size(widget);
    let view = super::view(d, face, width, height, params);
    let grid = kudelma_style::DARK.canvas.tile.grid;
    let rect = kudelma_ui_core::Rect::new(
        kudelma_ui_core::Point::new(0.0, 0.0),
        kudelma_ui_core::Size::new(f32::from(width) * grid, f32::from(height) * grid),
    );
    kudelma_canvas::FaceLayout::new(rect, &view).plot.width
}

/// The point on `points`, walked from `from`'s place across, rightward or
/// leftward, where the distance from `fixed` first reaches `room`, by
/// steps of a tenth of a segment. `None` when the curve ends first.
fn along(points: &[[f32; 2]], fixed: [f32; 2], from: [f32; 2], room: f32, rightward: bool) -> Option<[f32; 2]> {
    let far = |p: [f32; 2]| (p[0] - fixed[0]).hypot(p[1] - fixed[1]) >= room;
    let mut path: Vec<[f32; 2]> = points.iter().copied().filter(|p| p[1].is_finite()).collect();
    if !rightward {
        path.reverse();
    }
    let ahead = |p: &[f32; 2]| if rightward { p[0] >= from[0] } else { p[0] <= from[0] };
    let start = path.iter().position(ahead)?;
    let mut last = from;
    for &next in &path[start..] {
        for step in 1..=10 {
            let t = step as f32 / 10.0;
            let p = [last[0] + (next[0] - last[0]) * t, last[1] + (next[1] - last[1]) * t];
            if far(p) {
                return Some(p);
            }
        }
        last = next;
    }
    None
}

/// Keeps a transfer face's two handles at least `room` apart, centre to
/// centre, while both show: Ratio slides along the curve away from
/// Threshold, and where the curve ends first, Ratio stays at its end and
/// Threshold slides the other way. Both stay inside the plot. Only the
/// marks move: a drag moves by the pointer's travel, so the values do not
/// (module-faces.md, The level form).
fn keep_apart(points: &[[f32; 2]], (threshold, ratio): (&mut HandlePlace, &mut HandlePlace), room: f32) {
    let at = |h: &HandlePlace| [h.x, h.y];
    let set = |h: &mut HandlePlace, p: [f32; 2]| {
        h.x = p[0].clamp(0.0, 1.0);
        h.y = p[1].clamp(0.0, 1.0);
    };
    if threshold.shown && ratio.shown {
        let (t, r) = (at(threshold), at(ratio));
        if (t[0] - r[0]).hypot(t[1] - r[1]) < room {
            let rightward = r[0] >= t[0];
            match along(points, t, r, room, rightward) {
                Some(p) => set(ratio, p),
                None => {
                    let end = if rightward { points.last() } else { points.first() };
                    let end = end.copied().filter(|p| p[1].is_finite()).unwrap_or(r);
                    set(ratio, end);
                    let moved = along(points, at(ratio), t, room, !rightward).unwrap_or(t);
                    set(threshold, moved);
                }
            }
        }
    }
    for h in [threshold, ratio] {
        let p = at(h);
        set(h, p);
    }
}

/// The input whose level a transfer face's dot shows while it is patched.
pub(crate) const SIDECHAIN: &str = "sidechain";

/// The words that say so, after the live words.
pub(crate) const SIDECHAIN_WORDS: &str = "Level from the sidechain.";

/// Whether a level handle goes down as its parameter rises now: its place
/// at a step above the value against its place at the value, the step
/// taken below at the top of the range. Which way the Dynamics' Ratio
/// handle moves depends on the mode and the make-up, so a drag takes it at
/// the press (module-faces.md, The level form).
fn falls(
    draw: kudelma_core::TransferDraw,
    spec: &kudelma_core::ParamSpec,
    params: &[f32],
    param: usize,
    handle: usize,
) -> bool {
    let step = (spec.max - spec.min) * 1e-3;
    let value = params[param];
    let (from, to) = if value + step <= spec.max {
        (value, value + step)
    } else {
        (value - step, value)
    };
    let mut moved = params.to_vec();
    moved[param] = from;
    let low = (draw.places)(&moved, handle)[1];
    moved[param] = to;
    let high = (draw.places)(&moved, handle)[1];
    high < low
}

/// Display value `name`, as the face read it, if it read it.
fn read(id: ModuleId, widget: usize, face: &FaceSpec, name: &str, readings: &FaceReadings) -> Option<f32> {
    let index = face.reads.iter().position(|read| *read == name)?;
    let value = readings.reads.get(&(id.0, widget, index)).copied()?;
    value.is_finite().then_some(value)
}

/// What the module does now: the input level and the gain it takes off, in
/// dB, if the face has read them.
pub(crate) fn now(id: ModuleId, widget: usize, face: &FaceSpec, readings: &FaceReadings) -> Option<[f32; 2]> {
    let FaceDraw::Transfer(draw) = face.draws else {
        return None;
    };
    let level = read(id, widget, face, draw.level, readings)?;
    let reduction = read(id, widget, face, draw.reduction, readings).unwrap_or(0.0);
    Some([level, reduction.min(0.0)])
}

/// Where the input lands, for the overlay: the level across, and up, the
/// level plus the gain taken off now plus the make-up, or on a face of the
/// gain, the gain taken off now. No dot while the
/// input is below the axis, as at rest.
pub(crate) fn live(face: &FaceSpec, node: &Node, now: Option<[f32; 2]>) -> TransferLive {
    let FaceDraw::Transfer(draw) = face.draws else {
        return TransferLive::default();
    };
    let range = draw.range_db;
    let gain = (draw.gain)(&node.params);
    let dot = now.filter(|[level, _]| *level >= range[0]).map(|[level, reduction]| {
        // On a face of the gain, the dot stands at the gain taken off now.
        let output = if gain {
            reduction
        } else {
            level + reduction + (draw.makeup)(&node.params)
        };
        [place(level, range).min(1.0), place(output, range).clamp(0.0, 1.0)]
    });
    TransferLive { dot }
}

/// A whole number of dB with a true minus sign, as the designer asks for
/// spoken and shown levels.
fn signed(db: f32) -> String {
    format!("{db:.0}").replace('-', "\u{2212}")
}

/// The spoken line's live part: "Input −12 dB, reduced by 3 dB." or,
/// with nothing coming in, "No input." (module-faces.md, The level form).
pub(crate) fn live_words(face: &FaceSpec, now: Option<[f32; 2]>) -> String {
    let FaceDraw::Transfer(draw) = face.draws else {
        return String::new();
    };
    match now.filter(|[level, _]| *level >= draw.range_db[0]) {
        None => "No input.".to_string(),
        Some([level, reduction]) if reduction > -0.5 => format!("Input {} dB.", signed(level)),
        Some([level, reduction]) => format!("Input {} dB, reduced by {:.0} dB.", signed(level), -reduction),
    }
}

#[cfg(test)]
mod tests;
