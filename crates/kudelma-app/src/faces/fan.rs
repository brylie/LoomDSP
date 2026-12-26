//! A voice fan's places and words, from its module's own function
//! (module-faces.md, The voice fan).

use kudelma_canvas::number_line::place;
use kudelma_canvas::{End, FAN_LEVEL, FacePicture, FaceValue, FanPicture, HandlePlace, Lift};
use kudelma_core::{Controller, FaceDraw, FaceSpec, FanDraw, ModuleDescriptor, ModuleId, Node};

/// The most voices a cable carries.
const MOST: usize = kudelma_canvas::MAX_VOICE_CELLS;

/// How many voices module `id` spreads: those it runs as.
pub(crate) fn count(controller: &Controller, id: ModuleId) -> usize {
    (super::voices(controller, id) as usize).clamp(1, MOST)
}

/// The amount's control as its knob maps it now, and the amount in `params`.
fn amount(draw: &FanDraw, node: &Node, params: &[f32]) -> Option<(kudelma_core::ParamSpec, f32)> {
    let index = node.descriptor.param_index(draw.amount)?;
    Some((node.control_spec(index)?, *params.get(index)?))
}

/// The most of a side that the amount takes, so the axis has room past it.
const FULLEST: f32 = 0.8;

/// The least side, as a share of the chosen range's larger end.
const LEAST: f32 = 0.05;

/// The smallest 1, 2, 5 step that is `least` or more. What rounding adds to a
/// step does not count.
fn step_at_least(least: f32) -> f32 {
    let decade = 10_f64.powf(f64::from(least).log10().floor());
    [1.0, 2.0, 5.0, 10.0]
        .into_iter()
        .map(|step| (step * decade) as f32)
        .find(|step| *step >= least * (1.0 - 1e-5))
        .unwrap_or(least)
}

/// How far the axis goes to each side of 0 for the amount `by`, on a control
/// whose larger end is `most`: the smallest 1, 2, 5 step that holds the amount
/// with room to spare, and the amount with its wander, from a twentieth of the
/// range up to all of it (module-faces.md, The voice fan).
fn side_for(by: f32, wander: f32, most: f32) -> f32 {
    let by = by.abs();
    step_at_least((by / FULLEST).max(by * (1.0 + wander)).max(most * LEAST)).min(most)
}

/// The larger end of a control.
fn larger_end(spec: &kudelma_core::ParamSpec) -> f32 {
    spec.min.abs().max(spec.max.abs())
}

/// How far the axis goes to each side for the settings of `node`, on a cable
/// of `voices` voices. An assignment never changes it.
pub(crate) fn side(draw: &FanDraw, node: &Node, voices: usize) -> Option<f32> {
    let (spec, by) = amount(draw, node, &node.params)?;
    Some(side_for(by, (draw.fan)(&node.params, voices).wander, larger_end(&spec)))
}

/// The face's whole line as it is now, with the amount that plays under an
/// assignment (module-faces.md, Reading a face's whole state).
pub(crate) fn line_now(controller: &Controller, id: ModuleId, face: &FaceSpec, draw: &FanDraw) -> Option<String> {
    let node = controller.graph().node(id)?;
    let mut line = value(node.descriptor, face, node, count(controller, id), None).parts;
    let live = super::notes::live_params(controller, id, node);
    line.extend(live.and_then(|live| live_words(draw, node, &live)));
    Some(line.join(" "))
}

/// The face's value for a cable of `voices` voices: its picture, its handle,
/// and its words. A drag may have `held` its axis.
pub(crate) fn value(d: &ModuleDescriptor, face: &FaceSpec, node: &Node, voices: usize, held: Option<f32>) -> FaceValue {
    use std::hash::{Hash, Hasher};
    let FaceDraw::Fan(draw) = face.draws else {
        return FaceValue::default();
    };
    let Some((spec, by)) = amount(&draw, node, &node.params) else {
        return FaceValue::default();
    };
    let fan = (draw.fan)(&node.params, voices);
    let side = held.unwrap_or_else(|| side_for(by, fan.wander, larger_end(&spec)));
    let range = [-side, side];
    let at = |offset: f32| place(offset * by, range).0;
    // The fan holds every line, also one that goes on past the amount.
    let ends = |offset: &f32| [offset - fan.wander, offset + fan.wander];
    let [low, high] = fan.offsets.iter().flat_map(ends).fold(fan.reach, |[low, high], end| {
        if fan.wander > 0.0 {
            [low.min(end), high.max(end)]
        } else {
            [low, high]
        }
    });
    let (amount_at, past): (f32, Option<End>) = place(by, range);
    let said = crate::param::format(&spec, by);
    // The text of a percent parameter is its knob's: whole points.
    let share = format!("{}%", (fan.wander * 100.0).round());
    let readout = if voices > 1 {
        format!("{voices} voices, {said}")
    } else {
        "One voice: no offset".to_string()
    };
    let wanders = fan.wander > 0.0;
    let picture = FanPicture {
        side,
        zero: at(0.0),
        reach: [at(low), at(high)],
        amount: amount_at,
        past,
        wander: fan
            .offsets
            .iter()
            .filter(|_| wanders)
            .map(|offset| ends(offset).map(at))
            .collect(),
        dots: fan.offsets.iter().map(|&offset| at(offset)).collect(),
        live: Vec::new(),
        readout,
        // As the amount is written, so the two have the same decimals.
        span: format!("±{}", crate::param::range_end(&spec, side)),
    };
    let mut parts = vec![format!("{}.", super::name(d, face, &node.params))];
    if voices > 1 {
        parts.push(format!("{voices} voices, {} {said}.", spec.label.to_lowercase()));
    } else {
        parts.push("One voice, no offset.".to_string());
    }
    if let Some(seed) = fan.seed.filter(|_| voices > 1) {
        parts.push(format!("Seed {seed}."));
    }
    if wanders {
        parts.push(format!("Each wanders by {share}."));
    }
    let handles = vec![HandlePlace {
        x: amount_at,
        y: FAN_LEVEL,
        shown: true,
        lifted: Some(Lift::Above),
    }];
    // The key is the picture itself: it changes when what is drawn or said
    // does, and at no other time.
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    format!("{picture:?}{parts:?}").hash(&mut hasher);
    FaceValue {
        line: parts.join(" "),
        key: hasher.finish(),
        parts,
        handles,
        travel: vec![Some(range.map(|end| spec.normalize(end)))],
        picture: FacePicture::Fan(picture),
        ..FaceValue::default()
    }
}

/// Where the amount is at the settings `live`, as one point on an axis that
/// goes `side` to each side, with the end it is past: -1, 1, or 0 for none.
/// Empty when it is where it is set.
pub(crate) fn live_points(draw: &FanDraw, node: &Node, live: &[f32], side: f32) -> Vec<[f32; 2]> {
    match (amount(draw, node, &node.params), amount(draw, node, live)) {
        (Some((_, set)), Some((_, now))) if set != now => {
            let (at, past) = place(now, [-side, side]);
            let past = match past {
                Some(End::Low) => -1.0,
                Some(End::High) => 1.0,
                None => 0.0,
            };
            vec![[at, past]]
        }
        _ => Vec::new(),
    }
}

/// What the spoken line adds while an assignment moves the amount: "Amount is
/// +0.0021 now.", where that reads another way than what is set.
pub(crate) fn live_words(draw: &FanDraw, node: &Node, live: &[f32]) -> Option<String> {
    let (spec, set) = amount(draw, node, &node.params)?;
    let (_, now) = amount(draw, node, live)?;
    let words = |value: f32| crate::param::format(&spec, value);
    let now = words(now);
    (words(set) != now).then(|| format!("{} is {now} now.", spec.label))
}

#[cfg(test)]
mod tests;
