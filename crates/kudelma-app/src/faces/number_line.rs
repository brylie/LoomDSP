//! The number line face in the app (module-faces.md, the number line;
//! G22 to G26): its rulers, ticks, and handles from the descriptor and the
//! node, on change; and its dots, arrows, counts, and words from the
//! readings, live.
//!
//! **The axis** (G23; navigator, #947 plan, questions 1 and 13) is the
//! input port's nominal range, widened to include 0 and to the chosen range
//! of a handle parameter that has a range switch. A value or a handle past
//! it sits at the end with an arrow. Convert's rulers and Phase Wrap and
//! Fold's axis are behaviour constants of their faces (questions 2 and 3).
//!
//! **The walk starts at the offset.** Adding is walking, and order does not
//! change a sum, so Add's walk starts at its offset, the orange handle, and
//! walks A, then B, to the output. So the handle sits at the offset's own
//! value, set by the knob, and moves only when the knob does.

#![expect(
    clippy::disallowed_methods,
    reason = "edge: reads names from a descriptor's own panel, face, and data specs (ADR-0080)"
)]

use kudelma_canvas::{
    End, FaceValue, HandlePlace, Levels, Lift, LineMark, LinePicture, MarkKind, RulerView, Tick, ZoneEnds, number_line,
};
use kudelma_core::{FaceSpec, LineForm, ModuleDescriptor, Node, ParamKey, PortSpec, Ruler, RulerUnit, param};
use kudelma_modules::{level, math, phase};
use kudelma_style::SignalRole;

/// How many times the image of a ruler is halved to find an output value's
/// place on it: far below a pixel on any face.
const IMAGE_STEPS: usize = 32;

/// The most a Divide count reaches, after which it shows a "+": the
/// module's own cap (module-faces.md, How the counts are kept).
pub(crate) const COUNT_CAP: f32 = math::COUNT_CAP as f32;

/// The values a number line reads now: each input it draws, in the form's
/// order, and its output. `None` where nothing has arrived yet.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct LineInputs {
    /// Each input's value, in [`LineForm::inputs`] order.
    pub inputs: Vec<Option<f32>>,
    /// The output's value.
    pub output: Option<f32>,
    /// Divide's guard and clip counts since its last reset, each with
    /// whether the module's own count has stopped at the cap.
    pub counts: Option<[(f32, bool); 2]>,
}

/// What a number line of module `id` reads now: each input it draws from
/// the probe on the output its cable comes from, or its fixed normal with
/// no cable (ADR-0043); its output from its own probe; and Divide's counts
/// since its reset (module-faces.md, Where a face's live values come
/// from).
pub(crate) fn inputs_now(
    controller: &kudelma_core::Controller,
    id: kudelma_core::ModuleId,
    form: &LineForm,
    readings: &super::FaceReadings,
) -> LineInputs {
    let graph = controller.graph();
    let Some(node) = graph.node(id) else {
        return LineInputs::default();
    };
    let d = node.descriptor;
    LineInputs {
        inputs: form
            .inputs()
            .into_iter()
            .map(|name| {
                let port = d.input_index(name)?;
                match graph.source_of(kudelma_core::InputRef { module: id, port }) {
                    Some(from) => readings.lasts.get(&from).copied(),
                    None => match d.inputs[port].default {
                        kudelma_core::PortDefault::Value(value) => Some(value),
                        _ => None,
                    },
                }
            })
            .collect(),
        output: d.outputs.iter().position(|p| p.name == form.output()).and_then(|port| {
            readings
                .lasts
                .get(&kudelma_core::OutputRef { module: id, port })
                .copied()
        }),
        counts: readings.counts.get(&id.0).copied(),
    }
}

/// A port of the module by name: an input first, then an output.
fn port<'d>(d: &'d ModuleDescriptor, name: &str) -> Option<&'d PortSpec> {
    d.inputs.iter().chain(d.outputs).find(|p| p.name == name)
}

/// The unit a port's ruler reads in.
fn unit_of(port: &PortSpec) -> RulerUnit {
    match port.signal {
        kudelma_core::SignalType::Pitch => RulerUnit::Pitch,
        _ => RulerUnit::Value,
    }
}

/// Remap's four range ends: the input band's two ends, then the output
/// band's (module-faces.md, G26).
const REMAP_ENDS: [ParamKey; 4] = [
    param!(level::REMAP, "in_low"),
    param!(level::REMAP, "in_high"),
    param!(level::REMAP, "out_low"),
    param!(level::REMAP, "out_high"),
];

/// Depth and Offset's depth and offset, in the order the face says them.
const SCALE_SETTINGS: [ParamKey; 2] = [param!(level::SCALE, "depth"), param!(level::SCALE, "offset")];

/// The value of parameter `key` of `node`, or 0 if `node` is of another
/// module type.
fn param_value(node: &Node, key: ParamKey) -> f32 {
    if key.is_of(node.descriptor) {
        node.params[key.index()]
    } else {
        0.0
    }
}

/// `range` widened to include `other`.
fn widen([low, high]: [f32; 2], [a, b]: [f32; 2]) -> [f32; 2] {
    [low.min(a.min(b)), high.max(a.max(b))]
}

/// The chosen range of parameter `param` of `node`, if it has a range
/// switch (control-ranges.md).
fn chosen_range(node: &Node, param: ParamKey) -> Option<[f32; 2]> {
    let d = node.descriptor;
    let index = param.is_of(d).then(|| param.index())?;
    let spec = &d.params[index];
    if spec.options.ranges.is_empty() {
        return None;
    }
    let range = node.range(index).or(spec.options.default_range)?;
    Some([range.min, range.max])
}

/// A port's ruler: its nominal range, widened to include 0 and the chosen
/// ranges of `params` (G23).
fn port_ruler(node: &Node, name: &str, params: &[ParamKey]) -> Ruler {
    let d = node.descriptor;
    let Some(spec) = port(d, name) else {
        return Ruler {
            range: [-1.0, 1.0],
            unit: RulerUnit::Value,
        };
    };
    let (low, high) = spec.range_at(d, &node.params);
    let mut range = widen([low, high], [0.0, 0.0]);
    for &param in params {
        if let Some(chosen) = chosen_range(node, param) {
            range = widen(range, chosen);
        }
    }
    Ruler {
        range,
        unit: unit_of(spec),
    }
}

/// The rulers a form draws, top to bottom, with Convert's output ruler as
/// its input ruler's image under the mode's map.
pub(crate) fn rulers(form: &LineForm, node: &Node) -> Vec<Ruler> {
    let params = &node.params;
    match *form {
        LineForm::Walk { a, .. } => vec![port_ruler(node, a, &[])],
        LineForm::Quotient { a, .. } => vec![port_ruler(node, a, &[])],
        LineForm::Constant { output, .. } => {
            let value = node.descriptor.param_keys().next();
            vec![port_ruler(node, output, value.as_slice())]
        }
        // Both rulers share one scale (G26), widened to the offset's
        // chosen range; the depth stretches the line, so it does not widen
        // them (module-faces.md, the axis).
        LineForm::Scale { input, .. } => {
            let ruler = port_ruler(node, input, &[param!(level::SCALE, "offset")]);
            vec![ruler, ruler]
        }
        LineForm::Remap { input, .. } => {
            // Both rulers share one scale, wide enough for the chosen range
            // of each end, so it holds still while an end is dragged.
            let ruler = port_ruler(node, input, &REMAP_ENDS);
            vec![ruler, ruler]
        }
        LineForm::Convert { rulers, map, .. } => {
            let (input, unit) = rulers(params);
            let ends = [map(params, input.range[0]), map(params, input.range[1])];
            vec![input, Ruler { range: ends, unit }]
        }
        LineForm::Wrap { axis, .. } => vec![Ruler {
            range: axis,
            unit: RulerUnit::Value,
        }],
        // Its axis follows the input (`faces::pitch_line`): round middle C
        // here.
        LineForm::Pitch(_) => vec![Ruler {
            range: [-0.1, 0.1],
            unit: RulerUnit::Pitch,
        }],
    }
}

/// A value's place on a ruler, from 0 to 1, by its unit: Hertz by the
/// logarithm of the frequency, everything else evenly.
pub(crate) fn place(ruler: &Ruler, value: f32) -> (f32, Option<End>) {
    match ruler.unit {
        RulerUnit::Hertz => {
            let [low, high] = ruler.range;
            if value <= 0.0 || low <= 0.0 {
                return (0.0, Some(End::Low));
            }
            number_line::place(value.ln(), [low.ln(), high.ln()])
        }
        _ => number_line::place(value, ruler.range),
    }
}

/// An output value's place on Convert's output ruler: the place on the
/// input ruler of the input that `map` takes to it, found by halving, so
/// the output ruler is the input ruler's image (G26).
fn image_place(form: &LineForm, params: &[f32], input: &Ruler, value: f32) -> (f32, Option<End>) {
    let LineForm::Convert { map, .. } = *form else {
        return (0.0, None);
    };
    let [low, high] = input.range;
    let (at_low, at_high) = (map(params, low), map(params, high));
    if !value.is_finite() {
        return (0.0, None);
    }
    let rising = at_high >= at_low;
    if (value - at_low) * (at_high - at_low) < 0.0 {
        return (0.0, Some(End::Low));
    }
    if (value - at_high) * (at_high - at_low) > 0.0 {
        return (1.0, Some(End::High));
    }
    // Halve in the input ruler's own places, so a log ruler halves evenly.
    let (mut a, mut b) = (0.0_f32, 1.0_f32);
    for _ in 0..IMAGE_STEPS {
        let middle = (a + b) * 0.5;
        let mapped = map(params, value_at(input, middle));
        if (mapped < value) == rising {
            a = middle;
        } else {
            b = middle;
        }
    }
    ((a + b) * 0.5, None)
}

/// The value at place `at` on a ruler: the inverse of [`place`].
fn value_at(ruler: &Ruler, at: f32) -> f32 {
    let [low, high] = ruler.range;
    match ruler.unit {
        RulerUnit::Hertz => (low.ln() + at * (high.ln() - low.ln())).exp(),
        _ => low + at * (high - low),
    }
}

/// A plain number as a tick says it: no trailing zeros, at most two
/// decimals, and the true minus sign below 0.
fn tick_number(value: f32) -> String {
    let text = format!("{value:.2}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text == "-0" {
        "0".to_string()
    } else {
        kudelma_core::minus_signs(text)
    }
}

/// A value as its ruler's tick label says it.
fn tick_label(unit: RulerUnit, value: f32) -> String {
    match unit {
        RulerUnit::Value => tick_number(value),
        RulerUnit::Decibels => format!("{} dB", tick_number(value)),
        RulerUnit::Pitch => kudelma_core::DisplayRange {
            min: -1.0,
            max: 1.0,
            unit: "",
            format: kudelma_core::DisplayFormat::Note,
        }
        .text(value),
        RulerUnit::Hertz => crate::param::hz_text(value),
    }
}

/// The values a ruler is ticked at, in its unit: its ends and 0 for a plain
/// value; each octave, labelled at the ends and middle C, for pitch; each
/// 12 dB for decibels; each decade for Hertz. Each with whether it is
/// labelled.
fn tick_values(ruler: &Ruler) -> Vec<(f32, bool)> {
    let [a, b] = ruler.range;
    let (low, high) = (a.min(b), a.max(b));
    let inside = |v: f32| v >= low - f32::EPSILON && v <= high + f32::EPSILON;
    let mut ticks = Vec::new();
    match ruler.unit {
        RulerUnit::Value => {
            ticks.push((low, true));
            if low < 0.0 && high > 0.0 {
                ticks.push((0.0, true));
            }
            ticks.push((high, true));
        }
        RulerUnit::Pitch => {
            // 0.1 is an octave (ADR-0007).
            let mut octave = (low * 10.0).ceil();
            while octave / 10.0 <= high {
                let value = octave / 10.0;
                ticks.push((value, value == 0.0 || !inside(value - 0.1) || !inside(value + 0.1)));
                octave += 1.0;
            }
        }
        RulerUnit::Decibels => {
            let mut db = (low / 12.0).ceil() * 12.0;
            while db <= high {
                ticks.push((db, db == low || db + 12.0 > high));
                db += 12.0;
            }
            if ticks.first().is_none_or(|(v, _)| *v > low) {
                ticks.insert(0, (low, true));
            }
        }
        RulerUnit::Hertz => {
            let mut decade = 10.0_f32.powf(low.max(f32::MIN_POSITIVE).log10().ceil());
            while decade <= high {
                ticks.push((decade, true));
                decade *= 10.0;
            }
        }
    }
    ticks
}

/// The still picture of a number line and its handles' places, from the
/// descriptor and the node: built when a parameter or a chosen range
/// changes, never per frame.
pub(crate) fn picture(
    d: &ModuleDescriptor,
    face: &FaceSpec,
    form: &LineForm,
    node: &Node,
) -> (LinePicture, Vec<HandlePlace>) {
    let params = &node.params;
    let rulers = rulers(form, node);
    let count = rulers.len();
    let one_scale = matches!(form, LineForm::Scale { .. } | LineForm::Remap { .. });
    let views: Vec<RulerView> = rulers
        .iter()
        .enumerate()
        .map(|(index, ruler)| RulerView {
            ticks: tick_values(ruler)
                .into_iter()
                .map(|(value, labelled)| Tick {
                    at: if index == 1 && matches!(form, LineForm::Convert { .. }) {
                        image_place(form, params, &rulers[0], value).0
                    } else {
                        place(ruler, value).0
                    },
                    // Scale's two rulers share one scale (G26), as Remap's do,
                    // so only the output ruler, the lower one, labels its ticks.
                    label: if labelled && !(index == 0 && one_scale) {
                        tick_label(ruler.unit, value)
                    } else {
                        String::new()
                    },
                })
                .collect(),
        })
        .collect();
    let first = rulers[0];
    // The offset's own arrow, 0 to the offset, the handle at its head,
    // along Scale's output ruler.
    let offset: Option<(u8, f32, &Ruler)> = match *form {
        LineForm::Scale { .. } => {
            let offset = param!(level::SCALE, "offset");
            offset.is_of(d).then(|| (1, params[offset.index()], &rulers[1]))
        }
        _ => None,
    };
    let offset = offset.map(|(ruler, value, on)| (ruler, [place(on, 0.0).0, place(on, value).0]));
    let mut views = views;
    // Phase Wrap and Fold labels its zone's 1 (#947 fixes, item 22).
    if let LineForm::Wrap { .. } = form
        && let Some(first) = views.first_mut()
    {
        first.ticks.push(Tick {
            at: place(&rulers[0], 1.0).0,
            label: "1".to_string(),
        });
    }
    let picture = LinePicture {
        offset,
        rulers: views,
        zone: matches!(form, LineForm::Wrap { .. }).then(|| [place(&first, 0.0).0, place(&first, 1.0).0]),
        ends: matches!(form, LineForm::Wrap { .. }).then(|| {
            let mode = param!(phase::WRAP, "mode");
            if mode.is_of(d) && params[mode.index()] >= 0.5 {
                ZoneEnds::TurnBack
            } else {
                ZoneEnds::Jump
            }
        }),
        zero: matches!(form, LineForm::Quotient { .. }).then(|| place(&first, 0.0).0),
        dot_is_handle: matches!(form, LineForm::Constant { .. }),
        // Remap's taller face has room for the lower ruler's labels at the
        // plain heights.
        levels: match form {
            LineForm::Scale { .. } => Levels::Shared,
            LineForm::Remap { .. } => Levels::Bands,
            _ => Levels::Two,
        },
        octave: None,
        bands: match form {
            LineForm::Remap { .. } => (REMAP_ENDS.chunks(2).zip(&rulers))
                .map(|(ends, ruler)| [0, 1].map(|end| place(ruler, param_value(node, ends[end])).0))
                .collect(),
            _ => Vec::new(),
        },
        names: match form {
            LineForm::Remap { .. } => vec!["In", "Out"],
            _ => Vec::new(),
        },
    };
    let handles = face
        .handles
        .iter()
        .map(|handle| {
            let value = d.param_index(handle.along).map_or(0.0, |i| params[i]);
            let (ruler, at) = match *form {
                LineForm::Constant { value: of, .. } => (0, place(&first, of(params, 0.0)).0),
                LineForm::Scale { .. } => (1, place(&rulers[1], value).0),
                // The input's two ends are on the ruler above.
                LineForm::Remap { .. } => {
                    let end = REMAP_ENDS.iter().position(|key| key.name() == handle.along);
                    let ruler = usize::from(end.is_some_and(|end| end >= 2));
                    (ruler, place(&rulers[ruler], value).0)
                }
                _ => (0, place(&first, value).0),
            };
            let shown = d.param_index(handle.along).is_some_and(|i| d.is_shown(i, params));
            HandlePlace {
                shown,
                // A constant's handle is the output's dot, so nothing can
                // hide it, and it stays on the line.
                lifted: (!picture.dot_is_handle).then_some(Lift::Below),
                ..number_line::handle_place(at, ruler, count, picture.levels)
            }
        })
        .collect();
    (picture, handles)
}

/// A signal's role, for a mark's colour.
fn role_of(d: &ModuleDescriptor, name: &str) -> SignalRole {
    port(d, name).map_or(SignalRole::Modulation, |p| crate::scene::signal_role(p.signal))
}

/// The live marks of a number line from what it reads now: its arrows,
/// dots, and links, each placed on its ruler, with an arrow at the end
/// for a value past it (G23, G24).
pub(crate) fn marks(d: &ModuleDescriptor, form: &LineForm, node: &Node, now: &LineInputs) -> Vec<LineMark> {
    let params = &node.params;
    let rulers = rulers(form, node);
    let first = rulers[0];
    // A value that is not a number draws no mark (#947 fixes, item 19).
    let input = |i: usize| now.inputs.get(i).copied().flatten().filter(|v| v.is_finite());
    let mark = |ruler: u8, kind: MarkKind, value: f32, role: SignalRole, second: bool, main: bool| {
        let (at, past) = place(&rulers[usize::from(ruler)], value);
        LineMark {
            ruler,
            kind,
            at,
            past,
            role,
            second,
            main,
        }
    };
    let mut marks = Vec::new();
    let out_role = role_of(d, form.output());
    match *form {
        LineForm::Walk { a, b, negate_b, .. } => {
            if let (Some(va), Some(vb)) = (input(0), input(1)) {
                let after_a = va;
                let after_b = if negate_b { after_a - vb } else { after_a + vb };
                let from = |value: f32| place(&first, value).0;
                marks.push(mark(
                    0,
                    MarkKind::Arrow { from: from(0.0) },
                    after_a,
                    role_of(d, a),
                    false,
                    false,
                ));
                marks.push(mark(
                    0,
                    MarkKind::Arrow { from: from(after_a) },
                    after_b,
                    role_of(d, b),
                    true,
                    false,
                ));
            }
        }
        LineForm::Quotient { a, b, .. } => {
            if let Some(va) = input(0) {
                marks.push(mark(0, MarkKind::Dot, va, role_of(d, a), false, false));
            }
            if let Some(vb) = input(1) {
                marks.push(mark(0, MarkKind::Dot, vb, role_of(d, b), true, false));
            }
        }
        LineForm::Wrap { input: name, .. } => {
            if let Some(v) = input(0) {
                marks.push(mark(0, MarkKind::Dot, v, role_of(d, name), false, false));
            }
        }
        LineForm::Scale { input: name, .. }
        | LineForm::Remap { input: name, .. }
        | LineForm::Convert { input: name, .. } => {
            if let Some(v) = input(0) {
                marks.push(mark(0, MarkKind::Dot, v, role_of(d, name), false, false));
            }
        }
        // `faces::pitch_line` draws and says these.
        LineForm::Constant { .. } | LineForm::Pitch(_) => {}
    }
    if let Some(out) = now.output.filter(|v| v.is_finite()) {
        let on = if rulers.len() > 1 { 1 } else { 0 };
        let mut dot = mark(on, MarkKind::Dot, out, out_role, false, true);
        if let LineForm::Convert { .. } = form {
            let (at, past) = image_place(form, params, &first, out);
            dot.at = at;
            dot.past = past;
        }
        if on == 1
            && let Some(v) = input(0)
        {
            let from = place(&first, v).0;
            marks.push(LineMark {
                kind: MarkKind::Link { from },
                main: false,
                ..dot
            });
        }
        marks.push(dot);
    }
    marks
}

/// A number as a face says it: "minus" for a negative, never "-0", with
/// `decimals` after the point (the spoken style of module-faces.md's
/// examples: "B minus 0.58").
pub(crate) fn said(value: f32, decimals: usize) -> String {
    let text = format!("{:.decimals$}", value.abs());
    let zero = !text.contains(|c: char| matches!(c, '1'..='9'));
    if value < 0.0 && !zero {
        format!("minus {text}")
    } else {
        text
    }
}

/// A phase as a face says it, with two decimals. A phase is below 1, so
/// one just under it reads "0.99", never "1.00", which is the next cycle.
/// So does exactly 1, which single precision can round one to.
pub(crate) fn said_phase(phase: f32) -> String {
    said(phase.min(0.99), 2)
}

/// A value in a ruler's unit, as a face says it.
fn said_in(unit: RulerUnit, value: f32) -> String {
    match unit {
        RulerUnit::Value => said(value, 2),
        RulerUnit::Pitch => said(value, 3),
        RulerUnit::Decibels => format!("{} dB", said(value, 1)),
        RulerUnit::Hertz => crate::param::hz_text(value),
    }
}

/// A parameter's value as a face says it: "minus 6.0 dB", "7", "0.30".
fn said_param(spec: &kudelma_core::ParamSpec, value: f32) -> String {
    match spec.unit {
        "dB" => format!("{} dB", said(value, 1)),
        "Hz" => crate::param::hz_text(value),
        "st" if value.fract() == 0.0 => said(value, 0),
        "" => said(value, 2),
        unit => format!("{} {unit}", said(value, 2)),
    }
}

/// A count as the face shows and says it: a whole number, with a "+" once
/// it has stopped at the cap (module-faces.md, How the counts are kept).
pub(crate) fn count_text(count: f32, capped: bool) -> String {
    let text = format!("{}", count.max(0.0) as u64);
    if capped { format!("{text}+") } else { text }
}

/// A count as a face says it (#947 fixes, item 18): "once", "N times"
/// with its thousands grouped, and "at least 9,999,999 times" once the
/// module's count has stopped at the cap.
pub(crate) fn said_count(count: f32, capped: bool) -> String {
    let grouped = |n: u64| {
        let digits = n.to_string();
        let mut out = String::new();
        for (i, c) in digits.chars().enumerate() {
            if i > 0 && (digits.len() - i).is_multiple_of(3) {
                out.push(',');
            }
            out.push(c);
        }
        out
    };
    if capped {
        return format!("at least {} times", grouped(COUNT_CAP as u64));
    }
    match count.max(0.0) as u64 {
        1 => "once".to_string(),
        n => format!("{} times", grouped(n)),
    }
}

/// The settings a number line says on focus, as sentences: Clamp's limits,
/// Depth and Offset's depth and offset, and Remap's four ends (module-faces.md, the
/// spoken lines).
pub(crate) fn settings(d: &ModuleDescriptor, form: &LineForm, node: &Node) -> Vec<String> {
    let words = |keys: &[ParamKey]| -> Vec<String> {
        keys.iter()
            .enumerate()
            .filter_map(|(n, key)| {
                let i = key.is_of(d).then(|| key.index())?;
                let spec = node.spec(i)?;
                let label = if n == 0 {
                    spec.label.to_string()
                } else {
                    spec.label.to_lowercase()
                };
                Some(format!("{label} {}", said_param(&spec, node.params[i])))
            })
            .collect()
    };
    let list = match form {
        LineForm::Scale { .. } => words(&SCALE_SETTINGS),
        LineForm::Remap { .. } => words(&REMAP_ENDS),
        _ => Vec::new(),
    };
    if list.is_empty() {
        Vec::new()
    } else {
        vec![format!("{}.", list.join(", "))]
    }
}

/// The live sentences of a number line: its equation, or its input and
/// output, and Divide's counts (module-faces.md, the spoken lines). A value
/// not read yet is left out with its sentence.
pub(crate) fn live_words(d: &ModuleDescriptor, form: &LineForm, node: &Node, now: &LineInputs) -> Vec<String> {
    let input = |i: usize| now.inputs.get(i).copied().flatten();
    let rulers = rulers(form, node);
    let v = |value: f32| said(value, 2);
    let mut words = Vec::new();
    match *form {
        LineForm::Walk { negate_b, .. } => {
            if let (Some(a), Some(b), Some(out)) = (input(0), input(1), now.output) {
                let joined = if negate_b { "minus" } else { "plus" };
                words.push(format!("A {} {joined} B {} equals {}.", v(a), v(b), v(out)));
            }
        }
        LineForm::Quotient { .. } => {
            if let (Some(a), Some(b), Some(out)) = (input(0), input(1), now.output) {
                words.push(format!("A {} over B {} equals {}.", v(a), v(b), v(out)));
            }
            if let Some([(guards, guards_cap), (clips, clips_cap)]) = now.counts {
                words.push(format!(
                    "Guarded {}, clipped {}.",
                    said_count(guards, guards_cap),
                    said_count(clips, clips_cap)
                ));
            }
        }
        LineForm::Scale { .. } | LineForm::Remap { .. } => {
            if let (Some(i), Some(out)) = (input(0), now.output) {
                words.push(format!("In {}, out {}.", v(i), v(out)));
            }
        }
        LineForm::Convert { .. } => {
            if let (Some(i), Some(out)) = (input(0), now.output) {
                words.push(format!(
                    "In {}, out {}.",
                    said_in(rulers[0].unit, i),
                    said_in(rulers[1].unit, out)
                ));
            }
        }
        LineForm::Wrap { .. } => {
            if let (Some(i), Some(out)) = (input(0), now.output) {
                words.push(format!("In {}, output phase {}.", v(i), said_phase(out)));
            }
        }
        LineForm::Pitch(_) => {}
        LineForm::Constant { .. } => {
            let Some(i) = d.params.first().map(|_| 0) else {
                return words;
            };
            let Some(spec) = node.spec(i) else {
                return words;
            };
            let value = format!("{} {}", spec.label, said_param(&spec, node.params[i]));
            // A value set in another unit also says the output.
            match now.output.filter(|_| !spec.unit.is_empty()) {
                Some(out) => words.push(format!("{value}, out {}.", said_in(rulers[0].unit, out))),
                None => words.push(format!("{value}.")),
            }
        }
    }
    words
}

/// Divide's notes under its line: its two counts, each with "+" at the cap.
/// Before the engine reports any, both read 0, since nothing has been
/// guarded or clipped yet, so the room under the line is never empty.
pub(crate) fn notes(form: &LineForm, now: &LineInputs) -> Vec<String> {
    let none = [(0.0, false); 2];
    match (form, now.counts) {
        (LineForm::Quotient { .. }, counts) => {
            let [(guards, guards_cap), (clips, clips_cap)] = counts.unwrap_or(none);
            vec![format!(
                "Guards {}   Clips {}",
                count_text(guards, guards_cap),
                count_text(clips, clips_cap)
            )]
        }
        _ => Vec::new(),
    }
}

/// A number line's value for the canvas: its picture, its handles, and its
/// spoken line's still sentences, the name and the settings.
pub(crate) fn value(d: &ModuleDescriptor, face: &FaceSpec, form: &LineForm, node: &Node, key: u64) -> FaceValue {
    let (picture, handles) = picture(d, face, form, node);
    let mut parts = vec![format!("{}.", super::name(d, face, &node.params))];
    parts.extend(settings(d, form, node));
    FaceValue {
        handles,
        line: parts.join(" "),
        parts,
        key,
        picture: kudelma_canvas::FacePicture::NumberLine(picture),
        ..FaceValue::default()
    }
}

#[cfg(test)]
mod tests;
