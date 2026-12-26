//! The number line on the pitch axis (module-faces.md, The pitch line): its
//! ticks at the notes of the scale, and the marks of what the module does to
//! the pitch that arrives. The module works out which notes and marks there
//! are; this file places them.

use super::number_line::{LineInputs, place};
use kudelma_canvas::{FaceValue, LineLive, LineMark, LinePicture, MarkKind, RulerView, Tick};
use kudelma_core::scale::{Scale, Tuning};
use kudelma_core::{
    Controller, FaceSpec, ModuleDescriptor, Node, PitchJoin, PitchLine, PitchLineDraw, PitchLineInput, Ruler, RulerUnit,
};
use kudelma_style::SignalRole;

/// Octaves of an axis on each side of the C in its middle.
const REACH: f32 = 1.0;

/// The furthest C from middle C, in octaves, that an axis is centred on:
/// past every note name a player reads.
const FURTHEST: f32 = 10.0;

/// How close to a C a tick is that takes the C's place, as a share of the
/// axis: well below a pixel.
const SAME_PLACE: f32 = 1e-4;

/// The patch's tuning and its active scale.
pub(crate) type PatchScale = (Tuning, Scale);

/// The scale of a patch with no Scale and Tuning module.
pub(crate) fn plain_scale() -> PatchScale {
    let tables = kudelma_core::ScaleTables::DEFAULT;
    (tables.tuning, *tables.view(0).scale)
}

/// The scale `controller`'s patch plays now.
pub(crate) fn scale_now(controller: &Controller) -> PatchScale {
    crate::chord_lists::patch_scale(controller)
}

/// The octave of the C in the middle of the axis, counted from middle C's:
/// the one `kept` from before while `pitch` is inside its axis, and else the
/// one nearest to `pitch`. So a slow glide never slides the axis.
fn octave(kept: Option<i32>, pitch: Option<f32>) -> i32 {
    let Some(at) = pitch.filter(|pitch| pitch.is_finite()).map(|pitch| pitch * 10.0) else {
        return kept.unwrap_or(0);
    };
    kept.filter(|&kept| (at - kept as f32).abs() <= REACH)
        .unwrap_or_else(|| at.clamp(-FURTHEST, FURTHEST).round() as i32)
}

/// A pitch line as it is now: its still picture and its live marks and
/// words. `params` are the module's settings now, and `kept` the octave the
/// axis stood on before.
pub(crate) fn shown(
    draw: &PitchLineDraw,
    node: &Node,
    params: &[f32],
    (tuning, patch_scale): &PatchScale,
    now: &LineInputs,
    kept: Option<i32>,
) -> (LinePicture, LineLive) {
    let input = now.inputs.first().copied().flatten();
    let middle = octave(kept, input);
    let ruler = Ruler {
        range: [-REACH, REACH].map(|reach| (middle as f32 + reach) / 10.0),
        unit: RulerUnit::Pitch,
    };
    let line = (draw.line)(&PitchLineInput {
        params,
        tuning,
        patch_scale: *patch_scale,
        own_scale: super::notes::own_scale(draw.own_scale, node),
        range: ruler.range,
        input,
        output: now.output,
    });
    let picture = LinePicture {
        rulers: vec![RulerView {
            ticks: ticks(&ruler, middle, &line),
        }],
        octave: Some(middle),
        ..LinePicture::default()
    };
    let live = LineLive {
        marks: marks(&ruler, &line, input, now.output),
        notes: Vec::new(),
        words: line.words,
    };
    (picture, live)
}

/// The ruler's ticks: each C with its name, and each note of the scale. A C
/// that the scale lacks keeps its tick, since its name needs one.
fn ticks(ruler: &Ruler, middle: i32, line: &PitchLine) -> Vec<Tick> {
    let mut ticks: Vec<Tick> = (middle - 1..=middle + 1)
        .map(|octave| {
            let pitch = octave as f32 / 10.0;
            Tick {
                at: place(ruler, pitch).0,
                label: kudelma_core::note_text(pitch),
            }
        })
        .collect();
    for &note in &line.notes {
        let at = place(ruler, note).0;
        if ticks[..3].iter().all(|c| (c.at - at).abs() > SAME_PLACE) {
            ticks.push(Tick {
                at,
                label: String::new(),
            });
        }
    }
    ticks.sort_by(|a, b| a.at.total_cmp(&b.at));
    ticks
}

/// The live marks, each at its place on `ruler`.
fn marks(ruler: &Ruler, line: &PitchLine, input: Option<f32>, output: Option<f32>) -> Vec<LineMark> {
    let finite = |pitch: Option<f32>| pitch.filter(|pitch| pitch.is_finite());
    let mark = |kind: MarkKind, pitch: f32| {
        let (at, past) = place(ruler, pitch);
        LineMark {
            ruler: 0,
            kind,
            at,
            past,
            role: SignalRole::Pitch,
            second: false,
            main: false,
        }
    };
    let (input, output) = (finite(input), finite(output));
    let mut marks = Vec::new();
    // A threshold past the axis has no place on it.
    marks.extend(
        line.threshold
            .map(|pitch| mark(MarkKind::Threshold, pitch))
            .filter(|mark| mark.past.is_none()),
    );
    if let Some(from) = input {
        let at = place(ruler, from).0;
        match (line.join, output) {
            // A pitch that does not move has no walk to draw.
            (PitchJoin::Walk, Some(to)) if (to - from).abs() <= f32::EPSILON => {}
            (PitchJoin::Walk, Some(to)) => marks.push(mark(MarkKind::Arrow { from: at }, to)),
            (PitchJoin::Drop, Some(to)) => marks.push(mark(MarkKind::Drop { from: at }, to)),
            _ => {}
        }
        // Hollow, so the input and the output differ by form.
        marks.push(match line.join {
            PitchJoin::Walk => LineMark {
                second: true,
                ..mark(MarkKind::Dot, from)
            },
            PitchJoin::Drop | PitchJoin::Wait => mark(MarkKind::Raised, from),
        });
    }
    if let Some(to) = output {
        // Under the result, so its dot always reads as filled. One past an
        // end is left out: held there, it would stand at a wrong pitch.
        marks.extend(
            line.pair
                .into_iter()
                .flatten()
                .map(|pitch| mark(MarkKind::Small, pitch))
                .filter(|mark| mark.past.is_none()),
        );
        marks.push(LineMark {
            main: true,
            ..mark(MarkKind::Dot, to)
        });
    }
    marks
}

/// A pitch line's value for the canvas, showing `picture`. Its settings are
/// the controls under it, so its still words are its name.
pub(crate) fn value(d: &ModuleDescriptor, face: &FaceSpec, params: &[f32], picture: LinePicture) -> FaceValue {
    let name = format!("{}.", super::name(d, face, params));
    FaceValue {
        line: name.clone(),
        parts: vec![name],
        picture: kudelma_canvas::FacePicture::NumberLine(picture),
        ..FaceValue::default()
    }
}

#[cfg(test)]
mod tests;
