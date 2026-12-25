//! Module faces in the app (module-faces.md): what the canvas draws for a
//! face, worked out from the descriptor's [`FaceSpec`], the node's
//! parameters, and the patch.
//!
//! Everything here runs on the control thread when a parameter, a cable, or
//! a reading changes, never on the audio thread and never per frame: the
//! curves are sampled from the module's own magnitude function, as a shape
//! preview's sampler is.
//!
//! Explainer: `docs/learn/reading-a-module-face.md`.

#![expect(
    clippy::disallowed_methods,
    reason = "edge: reads names from a descriptor's own panel, face, and data specs (ADR-0080)"
)]

pub(crate) mod band;
pub(crate) mod bar;
pub(crate) mod body;
pub(crate) mod chain;
pub(crate) mod contour;
pub(crate) mod lamps;
pub(crate) mod notes;
pub(crate) mod number_line;
pub(crate) mod phase_ring;
pub(crate) mod pitch_line;
mod ring;
pub(crate) mod state_space;
pub(crate) mod taps;
mod teeth;
pub(crate) mod time_trace;
pub(crate) mod transfer;
pub(crate) mod wave;
pub(crate) use band::{BandSources, band, band_sentence, band_terms, modulated_hz};
pub(crate) use ring::BandRing;

use kudelma_canvas::{
    AXIS_HIGH_HZ, AXIS_LOW_HZ, AxisView, FaceCurve, FaceValue, FaceView, HandlePlace, HandleView, LegendSlot, axis_hz,
    axis_position,
};
use kudelma_core::{FaceDraw, FaceSpec, Graph, ModuleDescriptor, ModuleId, Node, WidgetKind, display, param};
use kudelma_modules::{display, math};

/// Points sampled across a response curve's axis: smooth at the largest
/// face's width on screen, and few enough to sample on every change.
pub(crate) const CURVE_POINTS: usize = 97;

/// The status note while the frame budget has any face stepped down
/// (module-faces.md, rule 5).
pub(crate) const SIMPLIFIED_NOTE: &str = "Some faces are simplified to keep the frame rate.";

/// The sentence a face's description ends with (module-faces.md, rule 2).
pub(crate) const PRESS_S: &str = "Press S to hear the whole state.";

/// Divide's face's hover text: both ways to reset its counts
/// (module-faces.md, Divide near zero).
pub(crate) const RESET_COUNTS_HOW: &str = "Double-click, or Reset counts in the inspector, to reset the counts.";

/// The face's view for the scene: its size, its handles with their knob
/// twins, whether it has a row of readouts, and its stable name.
pub(crate) fn view(d: &ModuleDescriptor, face: &FaceSpec, width: u8, height: u8, values: &[f32]) -> FaceView {
    let mut alternates = taps::alternates(d, face);
    alternates.extend(notes::alternates(d, face, values));
    let handles = face
        .handles
        .iter()
        .enumerate()
        .map(|(index, handle)| HandleView {
            alternate: alternates.iter().find(|(from, _)| *from == index).map(|&(_, to)| to),
            upright: handle.level,
            axes: handle
                .params()
                .filter_map(|param| {
                    let spec = d.params.iter().find(|p| p.name == param)?;
                    let twin = d.panel.widgets.iter().position(|w| w.is_twin_of(param))?;
                    Some(AxisView {
                        label: spec.label.to_string(),
                        param: param.to_string(),
                        twin,
                        second: d.panel.widgets[twin].is_second_piece(param),
                        widest: widest_value(spec),
                    })
                })
                .collect(),
        })
        .collect();
    let (archetype, readout_rows) = match face.draws {
        // A number line has no readout row (navigator, #947 plan, question
        // 4); Divide's counts take one row under it.
        FaceDraw::NumberLine { form } => (
            kudelma_canvas::Archetype::NumberLine,
            u8::from(matches!(form, kudelma_core::LineForm::Quotient { .. })),
        ),
        // A ring that can follow a phase has room for both rings. How many
        // phases fire together takes a row under the ring.
        FaceDraw::PhaseRing { form } => {
            use kudelma_canvas::RingRoom;
            use kudelma_core::RingForm;
            let room = match form {
                RingForm::Two { .. } | RingForm::One { follows: Some(_), .. } => RingRoom::Two,
                _ => RingRoom::One,
            };
            let caption = matches!(form, RingForm::Runners { .. });
            (kudelma_canvas::Archetype::PhaseRing(room), u8::from(caption))
        }
        FaceDraw::Taps { signed, band, .. } => (
            kudelma_canvas::Archetype::Taps { signed, band },
            readout_rows(d, face, width),
        ),
        // One row: the readout sentence (module-faces.md, The chain form).
        FaceDraw::Chain { .. } => (kudelma_canvas::Archetype::Chain, 1),
        // One row: where it is struck, on a body that shows a handle for it now
        // (module-faces.md, The body form).
        FaceDraw::Body { .. } => {
            let shows = |param| d.param_index(param).is_some_and(|index| d.is_shown(index, values));
            let struck = face.handles.iter().flat_map(|handle| handle.params()).any(shows);
            (kudelma_canvas::Archetype::Body, u8::from(struck))
        }
        FaceDraw::ResponseCurve { .. } | FaceDraw::Measured { .. } => {
            (kudelma_canvas::Archetype::ResponseCurve, readout_rows(d, face, width))
        }
        // No readouts: the strip of boxes under it shows every value
        // (module-faces.md, The contour form).
        FaceDraw::Contour(draw) => (kudelma_canvas::Archetype::Contour { band: draw.band }, 0),
        // Its words stand under the row (module-faces.md, The bar form).
        FaceDraw::Bar(_) => (kudelma_canvas::Archetype::Bar, 0),
        // Its area is its ports' rows (module-faces.md, The lamp column).
        FaceDraw::Lamps(draw) => (
            kudelma_canvas::Archetype::Lamps {
                outputs: draw.outputs,
                first: u8::try_from(draw.first).unwrap_or(u8::MAX),
                rows: u8::try_from(lamps::rows(d, &draw)).unwrap_or(u8::MAX),
                keys: draw.cells == kudelma_core::LampCells::Keys,
                names: draw.names,
            },
            0,
        ),
        // No readouts: its words stand beside the plot (module-faces.md,
        // rule G8 on a transfer face), and the level form's axis ends
        // under it.
        FaceDraw::Transfer(draw) => (
            kudelma_canvas::Archetype::Transfer {
                band: draw.band,
                ends: draw.form.level().is_some(),
            },
            0,
        ),
        // One row for the voices' notes, on a face that writes them
        // (module-faces.md, The Waveform face).
        FaceDraw::Waveform(draw) => (kudelma_canvas::Archetype::Waveform, u8::from(draw.notes.is_some())),
        // One row: what the picture shows, and how long it is
        // (module-faces.md, The note picture).
        FaceDraw::Notes(_) => (kudelma_canvas::Archetype::Notes, 1),
        // No readouts: the knobs under it show every value
        // (module-faces.md, The time trace).
        FaceDraw::TimeTrace(d) => (kudelma_canvas::Archetype::TimeTrace { lane: d.has_lane() }, 0),
        // No readouts: the controls under it show every value
        // (module-faces.md, The shape form).
        FaceDraw::StateSpace(draw) => (
            kudelma_canvas::Archetype::StateSpace {
                signal: crate::scene::declared_signal(d, draw.view_at(values).x),
            },
            0,
        ),
    };
    let readout_widths = match face.draws {
        FaceDraw::Taps { .. } => readout_widths(&taps_readouts(d, face)),
        _ => Vec::new(),
    };
    FaceView {
        archetype,
        width,
        height,
        handles,
        readout_rows,
        readout_widths,
        legend: legend(d, face),
        measured: face.is_measured(),
        name: name(d, face, values),
    }
}

/// The face's layout at its own size on its panel, for a picture that must
/// know where its parts lie. `None` where the panel has no such face.
fn own_layout(d: &ModuleDescriptor, face: &FaceSpec, params: &[f32]) -> Option<kudelma_canvas::FaceLayout> {
    let widget = d
        .panel
        .widgets
        .iter()
        .find(|w| w.face_spec().is_some_and(|spec| std::ptr::eq(spec, face)))?;
    let (width, height) = d.widget_size(widget);
    let grid = kudelma_style::DARK.canvas.tile.grid;
    let rect = kudelma_ui_core::Rect::new(
        kudelma_ui_core::Point::new(0.0, 0.0),
        kudelma_ui_core::Size::new(f32::from(width) * grid, f32::from(height) * grid),
    );
    Some(kudelma_canvas::FaceLayout::new(
        rect,
        &view(d, face, width, height, params),
    ))
}

/// The stops of a handle on whole-number parameter `param`: one for each of
/// `places`, for the values from the parameter's least up, with the twin's
/// position there (module-faces.md, A whole number's handle).
fn stops(
    node: &Node,
    param: &str,
    places: impl IntoIterator<Item = kudelma_canvas::HandlePlace>,
) -> Vec<kudelma_canvas::HandleStop> {
    let Some(spec) = node.descriptor.param_index(param).and_then(|i| node.control_spec(i)) else {
        return Vec::new();
    };
    places
        .into_iter()
        .enumerate()
        .map(|(step, place)| kudelma_canvas::HandleStop {
            place,
            position: spec.normalize(spec.min + step as f32),
        })
        .collect()
}

/// The face's legend: a slot for each output it can draw the response of,
/// in output order, and none where there is one (module-faces.md, H3).
pub(crate) fn legend(d: &ModuleDescriptor, face: &FaceSpec) -> Vec<LegendSlot> {
    let FaceDraw::ResponseCurve { responses, .. } = face.draws else {
        return Vec::new();
    };
    if responses.len() < 2 {
        return Vec::new();
    }
    d.outputs
        .iter()
        .enumerate()
        .filter(|(_, port)| responses.contains(&port.name))
        .map(|(output, port)| LegendSlot {
            output,
            name: port.label.to_string(),
        })
        .collect()
}

/// The widest a parameter's value text gets, in the face's format: its
/// text at its minimum, its maximum, and its default, the longest, in every
/// choice's span when it reads in dB by a choice.
fn widest_value(spec: &kudelma_core::ParamSpec) -> String {
    // A value that reads in dB by a choice is measured in every choice's span.
    spec.each_db_span()
        .flat_map(|spec| [spec.min, spec.max, spec.default].map(|value| value_words(&spec, value)))
        .max_by(|a, b| kudelma_canvas::text_width(a, LABEL_SIZE).total_cmp(&kudelma_canvas::text_width(b, LABEL_SIZE)))
        .unwrap_or_default()
}

/// The text size of a face's readouts: the canvas's label size.
const LABEL_SIZE: f32 = kudelma_style::DARK.canvas.text.label;

/// The readout lines a face shows at once at their widest: every handle
/// parameter, or one handle's on a face with more than two handles, which
/// shows only the picked one's (G8). A taps face counts the handles it
/// shows together, as its row does ([`taps_readouts`]).
pub(crate) fn widest_readouts(d: &ModuleDescriptor, face: &FaceSpec) -> Vec<String> {
    if matches!(face.draws, FaceDraw::Taps { .. }) {
        return taps_readouts(d, face);
    }
    let words = |handle: &kudelma_core::Handle| -> Vec<String> {
        let line = |param: &'static str| {
            let spec = d.params.iter().find(|spec| spec.name == param)?;
            Some(format!("{} {}", spec.label, widest_value(spec)))
        };
        // Two parameters that take each other's place never show together,
        // so only the wider counts.
        let second = [handle.across, handle.instead].into_iter().flatten().filter_map(line);
        let second = second.max_by(|a, b| {
            kudelma_canvas::text_width(a, LABEL_SIZE).total_cmp(&kudelma_canvas::text_width(b, LABEL_SIZE))
        });
        line(handle.along).into_iter().chain(second).collect()
    };
    if face.handles.len() > 2 {
        face.handles
            .iter()
            .map(words)
            .max_by(|a, b| {
                let width = |w: &Vec<String>| kudelma_canvas::text_width(&w.join("   "), LABEL_SIZE);
                width(a).total_cmp(&width(b))
            })
            .unwrap_or_default()
    } else {
        face.handles.iter().flat_map(words).collect()
    }
}

/// A taps face's readout lines at their widest in a narrow row, which
/// shows each value's short form: a time that can be held, and a choice,
/// keep ", held" (module-faces.md, The taps face, Readouts). Of the
/// handles that take each other's place, as the Delay's Time and Note,
/// only the widest counts, since they never show together; with more than
/// two shown at once, only the widest handle's, as [`widest_readouts`]
/// counts.
fn taps_readouts(d: &ModuleDescriptor, face: &FaceSpec) -> Vec<String> {
    let alternates = taps::alternates(d, face);
    let line = |handle: &kudelma_core::Handle| -> Option<String> {
        let spec = d.params.iter().find(|spec| spec.name == handle.along)?;
        let words = if spec.options.choices.is_empty() {
            widest_value(spec)
        } else {
            spec.options
                .choices
                .iter()
                .max_by(|a, b| {
                    kudelma_canvas::text_width(a, LABEL_SIZE).total_cmp(&kudelma_canvas::text_width(b, LABEL_SIZE))
                })
                .map(|name| (*name).to_string())
                .unwrap_or_default()
        };
        let held = if spec.unit == "s" || !spec.options.choices.is_empty() {
            ", held"
        } else {
            ""
        };
        Some(format!("{} {words}{held}", spec.label))
    };
    let width = |line: &String| kudelma_canvas::text_width(line, LABEL_SIZE);
    // Each handle, or of a pair that take each other's place, the wider.
    let lines: Vec<String> = (0..face.handles.len())
        .filter(|&index| !alternates.iter().any(|&(from, to)| from == index && to < index))
        .filter_map(|index| {
            let mine = line(&face.handles[index]);
            let other = alternates
                .iter()
                .find(|&&(from, _)| from == index)
                .and_then(|&(_, to)| line(&face.handles[to]));
            match (mine, other) {
                (Some(a), Some(b)) => Some(if width(&b) > width(&a) { b } else { a }),
                (a, b) => a.or(b),
            }
        })
        .collect();
    if lines.len() > 2 {
        lines
            .into_iter()
            .max_by(|a, b| width(a).total_cmp(&width(b)))
            .into_iter()
            .collect()
    } else {
        lines
    }
}

/// How many rows of readouts a face takes: none with no handle, one where
/// every readout it shows at once fits on one row at 11 px, and else one
/// per handle parameter, so no readout on a built-in face is cut (G8;
/// navigator, 2026-12-02).
pub(crate) fn readout_rows(d: &ModuleDescriptor, face: &FaceSpec, width: u8) -> u8 {
    let room = f32::from(width) * kudelma_canvas::GRID - 2.0 * kudelma_style::DARK.faces.well.padding;
    kudelma_canvas::rows_for(&readout_widths(&widest_readouts(d, face)), room)
}

/// Each readout line's width at the label size, as the canvas counts rows
/// by ([`kudelma_canvas::rows_for`]).
fn readout_widths(lines: &[String]) -> Vec<f32> {
    lines
        .iter()
        .map(|line| kudelma_canvas::text_width(line, LABEL_SIZE))
        .collect()
}

/// A face's stable name: its module, its kind of face, and its mode, such
/// as "Ladder response curve, 24 dB slope" (module-faces.md, rule 2). Its
/// values never enter it, so a value that moves never renames the node.
pub(crate) fn name(d: &ModuleDescriptor, face: &FaceSpec, values: &[f32]) -> String {
    // A lamp column drawn as keys is a key column (module-faces.md, The
    // lamp column, Keys).
    let kind = match face.draws {
        FaceDraw::Lamps(draw) if draw.cells == kudelma_core::LampCells::Keys => "key column",
        _ => face.kind.words(),
    };
    let base = format!("{} {kind}", d.name);
    let mode = face.mode.and_then(|mode| {
        let index = d.param_index(mode)?;
        let spec = &d.params[index];
        let choice = spec.choice_name(values.get(index).copied().unwrap_or(spec.default))?;
        Some(format!("{choice} {}", spec.label.to_lowercase()))
    });
    match mode {
        Some(mode) => format!("{base}, {mode}"),
        None => base,
    }
}

/// What the state space face at `widget` of a module draws, if it is one.
fn state_space_at(d: &ModuleDescriptor, widget: usize) -> Option<kudelma_core::StateDraw> {
    d.panel.widgets.get(widget)?.face_spec()?.state_space()
}

/// The responses a face draws, by index in its responses: each patched
/// output's, or the first when none is patched; or every response the mode
/// has, for a face that draws them all (module-faces.md, Multimode Filter's responses).
fn drawn(face: &FaceSpec, params: &[f32], sample_rate: f32, patched: &dyn Fn(&str) -> bool) -> Vec<usize> {
    let FaceDraw::ResponseCurve {
        responses,
        magnitude,
        every_response,
        ..
    } = face.draws
    else {
        return Vec::new();
    };
    let there = |index: &usize| !magnitude(params, *index, 1_000.0, sample_rate).is_nan();
    if every_response {
        return (0..responses.len()).filter(there).collect();
    }
    let chosen: Vec<usize> = (0..responses.len())
        .filter(|&i| patched(responses[i]))
        .filter(there)
        .collect();
    if chosen.is_empty() { vec![0] } else { chosen }
}

/// A face's [`value_key`], with the tempo and the quarter notes in a bar for
/// a taps face with beat ticks, the Delay's, whose time and ticks follow
/// them (module-faces.md, The taps face, Drawing). Other faces have no
/// tempo, so a tempo change leaves their key.
pub(crate) fn face_key(
    d: &ModuleDescriptor,
    face: &FaceSpec,
    node: &Node,
    sample_rate: f32,
    tempo: kudelma_core::Tempo,
    patched: &dyn Fn(&str) -> bool,
) -> u64 {
    use std::hash::{Hash, Hasher};
    let key = value_key(d, node, sample_rate, patched);
    if !matches!(face.draws, FaceDraw::Taps { beats: true, .. }) {
        return key;
    }
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    key.hash(&mut hasher);
    tempo.bpm.to_bits().hash(&mut hasher);
    tempo.quarters_per_bar.to_bits().hash(&mut hasher);
    hasher.finish()
}

/// The key a face's picture is cached on: its module's parameters, which
/// of its outputs are patched, and the sample rate. Equal keys give equal
/// pictures, so the curves are sampled again only when one changes.
pub(crate) fn value_key(d: &ModuleDescriptor, node: &Node, sample_rate: f32, patched: &dyn Fn(&str) -> bool) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    for (index, param) in node.params.iter().enumerate() {
        param.to_bits().hash(&mut hasher);
        // A chosen range sets a number line's axis (G23).
        node.range(index)
            .map(|r| (r.min.to_bits(), r.max.to_bits()))
            .hash(&mut hasher);
    }
    for output in d.outputs {
        patched(output.name).hash(&mut hasher);
    }
    sample_rate.to_bits().hash(&mut hasher);
    hasher.finish()
}

/// What a face shows now: its curves, its handles' places, and its spoken
/// line in sentences. `patched` says whether an output has a cable, and
/// `tempo` is the transport's now, which a taps face's time may follow. It
/// runs when its key changes ([`value_key`]), on the control thread.
pub(crate) fn value(
    d: &ModuleDescriptor,
    face: &FaceSpec,
    node: &Node,
    sample_rate: f32,
    tempo: kudelma_core::Tempo,
    patched: &dyn Fn(&str) -> bool,
) -> FaceValue {
    match face.draws {
        // With no controller here, it follows a patch with no Scale module
        // and has no pitch; the panel's live fill reads both.
        FaceDraw::NumberLine {
            form: kudelma_core::LineForm::Pitch(draw),
        } => {
            let (scale, now) = (pitch_line::plain_scale(), number_line::LineInputs::default());
            let (picture, _) = pitch_line::shown(&draw, node, &node.params, &scale, &now, None);
            return pitch_line::value(d, face, &node.params, picture);
        }
        FaceDraw::NumberLine { form } => {
            return number_line::value(d, face, &form, node, value_key(d, node, sample_rate, patched));
        }
        FaceDraw::PhaseRing { form } => {
            // With no cable in its phase input: `fill_ring` asks for one
            // with its cable, and only the picture differs.
            let key = phase_ring::key(value_key(d, node, sample_rate, patched), false);
            return phase_ring::value(d, face, &form, node, key, false);
        }
        FaceDraw::Taps { .. } => {
            return taps::value(
                d,
                face,
                node,
                sample_rate,
                tempo,
                face_key(d, face, node, sample_rate, tempo, patched),
            );
        }
        // What it draws lives in the read-out, which the panel's live fill
        // reads (`scene::fill_chain`); with no controller here it is the
        // empty chain.
        FaceDraw::Chain { .. } => {
            return chain::value(
                name(d, face, &node.params),
                chain::words(&kudelma_core::ChainState::default(), 1),
            );
        }
        FaceDraw::Body { .. } => return body::value(d, face, node),
        FaceDraw::Contour(_) => return contour::value(d, face, node, None),
        FaceDraw::Bar(_) => return bar::value(d, face, node),
        FaceDraw::Lamps(_) => return lamps::value(d, face, node),
        FaceDraw::Transfer(_) => return transfer::value(d, face, node),
        FaceDraw::Waveform(_) => return wave::value(d, face, node, "", None),
        FaceDraw::TimeTrace(_) => return time_trace::value(d, face, node),
        // With no controller here, it follows a patch with no Scale module;
        // the panel's live fill reads the patch (`scene::fill_notes`).
        FaceDraw::Notes(_) => return notes::value(d, face, node, &notes::Around::plain(tempo, sample_rate), None),
        FaceDraw::StateSpace(draw) => {
            return state_space::value(d, face, &draw, node, value_key(d, node, sample_rate, patched));
        }
        FaceDraw::ResponseCurve { .. } | FaceDraw::Measured { .. } => {}
    }
    let params = &node.params;
    let mut curves = Vec::new();
    if let FaceDraw::ResponseCurve {
        responses,
        magnitude,
        range_db,
        ..
    } = face.draws
    {
        let places = curve_places(d, face, params, sample_rate);
        let turns = curve_turns(face, params, sample_rate);
        for index in drawn(face, params, sample_rate, patched) {
            let level = |x: f32| height(magnitude(params, index, place_hz(x), sample_rate), range_db);
            let (points, columns) = match &turns {
                Some(turns) => teeth::teeth(turns, level),
                None => (places.iter().map(|&x| [x, level(x)]).collect(), Vec::new()),
            };
            // A module with one output needs no name on its one curve.
            let name = if d.outputs.len() > 1 {
                d.outputs
                    .iter()
                    .find(|p| p.name == responses[index])
                    .map_or(responses[index], |p| p.label)
                    .to_string()
            } else {
                String::new()
            };
            let output = d.outputs.iter().position(|p| p.name == responses[index]).unwrap_or(0);
            curves.push(FaceCurve {
                name,
                output,
                points,
                columns,
            });
        }
    }
    let handles = face
        .handles
        .iter()
        .map(|handle| {
            let shown = handle
                .params()
                .filter_map(|p| d.param_index(p))
                .any(|i| d.is_shown(i, params));
            let x = d.param_index(handle.along).map_or(0.0, |i| axis_position(params[i]));
            // The second axis's parameter, or the one that takes its place
            // where the mode hides it.
            let second = [handle.across, handle.instead];
            let mut second = second.into_iter().flatten().filter_map(|p| d.param_index(p));
            let first = second.clone().next();
            let y = match second.find(|&i| d.is_shown(i, params)).or(first) {
                // The across parameter through its twin's own mapping.
                Some(i) => node.control_spec(i).map_or(0.0, |spec| {
                    crate::scene::control_position(WidgetKind::Knob, &spec, params[i])
                }),
                // On the curves drawn, at the handle's frequency: where a
                // crossover's two bands cross at its split, the higher.
                None => curves
                    .iter()
                    .map(|curve| height_at(&curve.points, x))
                    .reduce(f32::max)
                    .unwrap_or(0.5),
            };
            HandlePlace {
                x,
                y,
                shown,
                lifted: None,
            }
        })
        .collect();
    let parts = spoken(d, face, node, &curves);
    // Each handle axis's readout, in the face's fixed formats, in the
    // order of the face's axes.
    let readouts = face
        .handle_params()
        .filter_map(|p| d.param_index(p))
        .filter_map(|i| {
            let spec = node.spec(i)?;
            // An axis the mode hides keeps its place in the list, with no
            // words, so it is not drawn.
            Some(if d.is_shown(i, params) {
                (spec.label.to_string(), value_words(&spec, node.params[i]))
            } else {
                (String::new(), String::new())
            })
        })
        .collect();
    FaceValue {
        readouts,
        key: value_key(d, node, sample_rate, patched),
        curves,
        handles,
        line: parts.join(" "),
        parts,
        picture: kudelma_canvas::FacePicture::Response,
        choices: Vec::new(),
        stops: Vec::new(),
        handle_meanings: Vec::new(),
        falls: Vec::new(),
        yields: Vec::new(),
        ticks: peak_ticks(face, params, sample_rate),
    }
}

/// A level's height on a face whose axis is `range_db`, from 0 at its floor
/// to 1 at its top. A level past the axis keeps its height, so its line is
/// cut where it crosses the edge, at its own slope, as far as one graph past
/// the edge: that keeps an infinite level finite, and its slope is less
/// steep. A NaN is one graph below the floor, so a response that is all NaN
/// draws no line. One NaN among levels would draw a slope down to the floor
/// on both sides; no response has one, for `drawn` leaves out a response
/// with no level.
fn height(db: f32, range_db: [f32; 2]) -> f32 {
    if db.is_nan() {
        return -1.0;
    }
    ((db - range_db[0]) / (range_db[1] - range_db[0])).clamp(-1.0, 2.0)
}

/// Where a curve's points are across the axis, left to right: evenly
/// spaced, and one at each shown handle, so that a peak narrower than the
/// spacing reaches its handle (module-faces.md, The curve's points).
fn curve_places(d: &ModuleDescriptor, face: &FaceSpec, params: &[f32], sample_rate: f32) -> Vec<f32> {
    let last = (CURVE_POINTS - 1) as f32;
    let handles = face.handles.iter().filter_map(|handle| d.param_index(handle.along));
    let handles = handles.filter(|&i| d.is_shown(i, params));
    // The top of each narrow peak the module names, so it is drawn to its
    // full height.
    let peaks = match face.draws {
        FaceDraw::ResponseCurve { peaks: Some(peaks), .. } => peaks(params, sample_rate),
        _ => Vec::new(),
    };
    let mut places: Vec<f32> = (0..CURVE_POINTS)
        .map(|i| i as f32 / last)
        .chain(handles.map(|i| axis_position(params[i])))
        .chain(peaks.into_iter().map(axis_position).filter(|x| (0.0..=1.0).contains(x)))
        .collect();
    places.sort_by(f32::total_cmp);
    places.dedup();
    places
}

/// The frequency at a place across the axis, also past its right end, which
/// `axis_hz` holds at 20 kHz.
fn place_hz(x: f32) -> f32 {
    if x > 1.0 {
        AXIS_HIGH_HZ * (AXIS_HIGH_HZ / AXIS_LOW_HZ).powf(x - 1.0)
    } else {
        axis_hz(x)
    }
}

/// Where a curve with many teeth turns, as places along the axis, left to
/// right, the ones past its right end past 1; `None` for a curve without them
/// (module-faces.md, A curve with many teeth).
fn curve_turns(face: &FaceSpec, params: &[f32], sample_rate: f32) -> Option<Vec<f32>> {
    let FaceDraw::ResponseCurve { turns: Some(turns), .. } = face.draws else {
        return None;
    };
    // Not `axis_position`, which holds a place past the axis at its end.
    let place = |hz: f32| (hz / AXIS_LOW_HZ).ln() / (AXIS_HIGH_HZ / AXIS_LOW_HZ).ln();
    let places = turns(params, sample_rate).into_iter().map(place);
    Some(places.filter(|&x| x >= 0.0).collect())
}

/// Where a face's peaks are along the axis, for their ticks: each place the
/// module's `peaks` names that lies on the axis (module-faces.md, The
/// curve's points).
fn peak_ticks(face: &FaceSpec, params: &[f32], sample_rate: f32) -> Vec<f32> {
    let FaceDraw::ResponseCurve { peaks: Some(peaks), .. } = face.draws else {
        return Vec::new();
    };
    let places = peaks(params, sample_rate).into_iter().map(axis_position);
    places.filter(|x| (0.0..=1.0).contains(x)).collect()
}

/// A curve's height at `x` on the axis, between its points, and on the
/// graph: past an edge, the edge.
fn height_at(points: &[[f32; 2]], x: f32) -> f32 {
    let after = points.partition_point(|point| point[0] < x);
    let height = match (after.checked_sub(1).map(|i| points[i]), points.get(after)) {
        (Some([x0, y0]), Some(&[x1, y1])) => y0 + (y1 - y0) * (x - x0) / (x1 - x0),
        (Some([_, y]), None) | (None, Some(&[_, y])) => y,
        (None, None) => 0.5,
    };
    height.clamp(0.0, 1.0)
}

/// The spoken line in sentences: the name, then the responses drawn, then
/// the settings in the knobs' words (module-faces.md, rule 2; G8).
fn spoken(d: &ModuleDescriptor, face: &FaceSpec, node: &Node, curves: &[FaceCurve]) -> Vec<String> {
    // A face with words of its own speaks them, as a taps face does.
    if let FaceDraw::ResponseCurve { line: Some(line), .. } = face.draws {
        return taps::sentences(&line(&kudelma_core::PanelRead {
            data: &[],
            displays: &[],
            params: &node.params,
            tempo: 120.0,
            quarters_per_bar: 4.0,
            // Its words speak of its settings, never of a cable.
            inputs_cabled: 0,
            link: None,
        }));
    }
    let mut parts = vec![format!("{}.", name(d, face, &node.params))];
    if d.outputs.len() > 1 && !curves.is_empty() {
        let names: Vec<String> = curves.iter().map(|c| c.name.to_lowercase()).collect();
        parts.push(format!("{}.", sentence_case(&join_and(&names))));
    }
    let settings = settings(d, face, node);
    if !settings.is_empty() {
        parts.push(format!("{}.", settings.join(", ")));
    }
    parts
}

/// Each shown handle parameter in its knob's words: "Cutoff 1.2 kHz",
/// "resonance 0.40" (G8: a face uses the same words as the knob).
pub(crate) fn settings(d: &ModuleDescriptor, face: &FaceSpec, node: &Node) -> Vec<String> {
    face.handle_params()
        .filter_map(|param| d.param_index(param))
        .filter(|&i| d.is_shown(i, &node.params))
        .enumerate()
        .filter_map(|(n, i)| {
            let spec = node.spec(i)?;
            let label = if n == 0 {
                spec.label.to_string()
            } else {
                spec.label.to_lowercase()
            };
            Some(format!("{label} {}", value_words(&spec, node.params[i])))
        })
        .collect()
}

/// "a", "a and b", "a, b, and c".
fn join_and(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [a, b] => format!("{a} and {b}"),
        [rest @ .., last] => format!("{}, and {last}", rest.join(", ")),
    }
}

/// `text` with its first letter capital.
fn sentence_case(text: &str) -> String {
    let mut chars = text.chars();
    chars
        .next()
        .map_or_else(String::new, |first| first.to_uppercase().chain(chars).collect())
}

/// True when an output of module `id` named `output` has a cable.
pub(crate) fn is_patched(graph: &Graph, id: ModuleId, d: &ModuleDescriptor, output: &str) -> bool {
    let Some(port) = d.outputs.iter().position(|p| p.name == output) else {
        return false;
    };
    graph.cables().any(|(from, _)| from.module == id && from.port == port)
}

/// True when a cable reaches `d`'s input named `input` on module `id`.
pub(crate) fn is_fed(graph: &Graph, id: ModuleId, d: &ModuleDescriptor, input: &str) -> bool {
    let Some(port) = d.inputs.iter().position(|p| p.name == input) else {
        return false;
    };
    graph.cables().any(|(_, to)| to.module == id && to.port == port)
}
/// A parameter's value in a face's one fixed format for its unit (rule 8;
/// navigator, 2026-12-02): a frequency as [`hz_words`], a level in dB as
/// its knob shows it, a time in the one format for seconds, and any other
/// number with two decimals and its unit.
/// So every face says a value of one unit the same way, whatever the knob's
/// range. A negative number shows the minus sign, as the knob does
/// ([`crate::param::with_minus_signs`]), and a signed value shows its
/// plus at 0 and above, as the knob does ([`crate::param::with_sign`]).
pub(crate) fn value_words(spec: &kudelma_core::ParamSpec, value: f32) -> String {
    crate::param::with_sign(spec, crate::param::with_minus_signs(&words_of(spec, value)))
}

/// [`value_words`] before its hyphens become minus signs.
fn words_of(spec: &kudelma_core::ParamSpec, value: f32) -> String {
    // A named choice reads its name, "1/8 dotted", and a percent in whole
    // points, "40%", as the spoken line says it (delay-effect.md, When the
    // face is built).
    if !spec.options.choices.is_empty() {
        return crate::param::format(spec, value);
    }
    // A percent with words for its ends says them, "Off" and "Full", as
    // its knob does.
    if spec.options.percent {
        return spec.value_text(value);
    }
    match spec.unit {
        "Hz" => hz_words(value),
        "dB" | "s" => crate::param::format(spec, value),
        "" => format!("{value:.2}"),
        unit => format!("{value:.2} {unit}"),
    }
}

/// A frequency in the face's spoken words: "220 Hz", "1.2 kHz".
pub(crate) fn hz_words(hz: f32) -> String {
    crate::param::hz_text(hz)
}

/// A level in the face's spoken words: "minus 12 dB", "0 dB".
fn db_words(db: f32) -> String {
    let rounded = db.round();
    if rounded < 0.0 {
        format!("minus {} dB", -rounded)
    } else {
        format!("{rounded} dB")
    }
}

/// Spectrum's words after its name: the peak, "Peak at 220 Hz, minus 12
/// dB.", or "Silent." before its first analysis and while nothing is above
/// the floor; then the settings that change the drawing, each only while it
/// is on (module-faces.md, Spectrum's face).
pub(crate) fn spectrum_words(peak: Option<[f32; 2]>, tilt: bool, hold: bool) -> Vec<String> {
    let mut words = vec![match peak {
        Some([hz, db]) => format!("Peak at {}, {}.", hz_words(hz), db_words(db)),
        None => "Silent.".to_string(),
    }];
    if tilt {
        words.push("Tilt 4.5 dB per octave.".to_string());
    }
    if hold {
        words.push("Hold on.".to_string());
    }
    words
}

/// Whether the choice parameter `key` of `node` is on.
fn is_on(node: &Node, key: kudelma_core::ParamKey) -> bool {
    key.is_of(node.descriptor) && node.params[key.index()] >= 0.5
}

/// The words a face adds while more than one voice reaches its module: it
/// shows voice 1 only (module-faces.md, One voice).
pub(crate) const VOICE_ONE: &str = "Voice 1.";

/// How many voices module `id` runs as, as compiled: its widest port, in
/// or out, as the tile's POLY counts them (visual-system.md, Module
/// anatomy).
pub(crate) fn voices(controller: &kudelma_core::Controller, id: ModuleId) -> u32 {
    let graph = controller.graph();
    let report = controller.last_report();
    let Some(node) = graph.node(id) else {
        return 1;
    };
    let d = node.descriptor;
    (0..d.inputs.len())
        .map(|port| {
            graph
                .source_of(kudelma_core::InputRef { module: id, port })
                .map_or(kudelma_core::Width::MONO, |source| report.width(source))
        })
        .chain((0..d.outputs.len()).map(|port| report.width(kudelma_core::OutputRef { module: id, port })))
        .map(|width| width.voices)
        .max()
        .map_or(1, |voices| u32::try_from(voices).unwrap_or(u32::MAX))
}

/// What the status line says when a Divide's counts are reset.
pub(crate) const COUNTS_RESET: &str = "Counts reset";

/// A Divide's counts as read at its last reset, and the engine generation
/// they were read from (module-faces.md, How the counts are kept).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct CountReset {
    /// The engine they were read from: a new engine starts its counts at 0,
    /// so a reset from another is dropped.
    pub(crate) generation: u64,
    /// The guard and clip counts at the reset.
    pub(crate) counts: [f32; 2],
}

/// What the number lines read now, for a refresh of the panel values: each
/// probed output's last sample, and each Divide's counts since its reset,
/// by module.
#[derive(Debug, Clone, Default)]
pub(crate) struct FaceReadings {
    /// Each probed output's newest last sample (module-faces.md, The
    /// probe's reading).
    pub(crate) lasts: std::collections::BTreeMap<kudelma_core::OutputRef, f32>,
    /// Each Divide's two counts since its last reset, with whether its own
    /// count has stopped at the cap.
    pub(crate) counts: std::collections::BTreeMap<u32, [(f32, bool); 2]>,
    /// The transport's bar phase, from its probe, for every unpatched
    /// phase input (module-faces.md, A probe on the transport's phases).
    pub(crate) bar: Option<f32>,
    /// Each face's display values, by (module, widget, read), as the light
    /// thread holds them: Euclidean Rhythm's step.
    pub(crate) reads: std::collections::BTreeMap<crate::lights::Light, f32>,
    /// While motion is reduced, what each phase ring shows, held between
    /// its steps, by (module, widget).
    pub(crate) held_rings: std::collections::BTreeMap<(u32, usize), phase_ring::RingInputs>,
    /// The starts of each ring of runners' phases, by (module, widget), as
    /// [`phase_ring::RunnerFires`] keeps them.
    pub(crate) fired_runners: std::collections::BTreeMap<(u32, usize), phase_ring::Fired>,
    /// The tempo the taps faces draw at, as [`FaceTempo`] steps it; `None`
    /// reads it now.
    pub(crate) tempo: Option<kudelma_core::Tempo>,
    /// The tempo before, when that tempo moved by a live step, a ramp, not
    /// an edit: a face the ramp alone moved is then a live value, so a
    /// screen reader gets its words at most every 250 ms (module-faces.md,
    /// rule 2).
    pub(crate) ramped_from: Option<kudelma_core::Tempo>,
    /// The span each contour face's axis is held at during a drag, by
    /// (module, widget) (module-faces.md, The contour form).
    pub(crate) held_axes: std::collections::BTreeMap<(u32, usize), f32>,
    /// Each waveform face's last whole captured cycle, as heights on its
    /// axis, by (module, widget), while it captures (module-faces.md, The
    /// Waveform face, Captured).
    pub(crate) captures: std::collections::BTreeMap<(u32, usize), Vec<[f32; 2]>>,
    /// True while motion is reduced: a bar face then fills its beat whole
    /// (module-faces.md, The bar form).
    pub(crate) reduced: bool,
}

/// The tempo the taps faces draw at. An edit of the Transport's tempo or
/// time signature shows at once; a live change, an assignment's ramp or the
/// MIDI clock's, moves it at most every 100 ms, or every 250 ms with motion
/// reduced, counted from the last time it moved, so a ramp does not rebuild
/// the still picture on every change (module-faces.md, The taps face,
/// Drawing and Reduced motion).
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct FaceTempo {
    /// The tempo the faces draw at now.
    now: Option<kudelma_core::Tempo>,
    /// The settings' tempo at the last step, to tell an edit.
    edited: Option<kudelma_core::Tempo>,
    /// When it last moved. Not [`crate::motion::Gate`]'s fixed boundaries:
    /// a step served late and the boundary after it would be closer than
    /// the cap.
    moved: Option<std::time::Instant>,
    /// The tempo before, when the last step moved it by a live change.
    ramped_from: Option<kudelma_core::Tempo>,
    /// True after an edit whose reading has not come yet: with an
    /// assignment on the tempo, the live reading is the engine's, which
    /// carries the edit only after its next block. The first live change
    /// within a period of the edit is the edit, so it applies at once.
    pending: bool,
}

impl FaceTempo {
    /// The least time between two live moves, with full motion.
    pub(crate) const EVERY: std::time::Duration = crate::lights::READOUT_INTERVAL;

    /// Takes the settings' tempo `edited` and the tempo playing `live` at
    /// `now`, and gives the tempo the faces draw at: `live` at once after an
    /// edit, else `live` only once `every` has passed since it last moved.
    pub(crate) fn step(
        &mut self,
        (edited, live): (kudelma_core::Tempo, kudelma_core::Tempo),
        now: std::time::Instant,
        every: std::time::Duration,
    ) -> kudelma_core::Tempo {
        self.ramped_from = None;
        let waited = self.moved.is_none_or(|moved| now >= moved + every);
        // Past a period, a reading that never came is no longer awaited.
        self.pending &= !waited;
        if self.edited != Some(edited) || self.now.is_none() {
            // An edit applies now, and the next live move waits a period.
            // A reading that has not moved yet does not carry the edit.
            self.pending = self.now == Some(live);
            self.edited = Some(edited);
            self.now = Some(live);
            self.moved = Some(now);
        } else if self.now != Some(live) && (waited || self.pending) {
            if !std::mem::take(&mut self.pending) {
                self.ramped_from = self.now;
            }
            self.now = Some(live);
            self.moved = Some(now);
        }
        self.now.unwrap_or(live)
    }

    /// The tempo before, when the last step moved it by a live change, not
    /// an edit.
    pub(crate) fn ramped_from(&self) -> Option<kudelma_core::Tempo> {
        self.ramped_from
    }

    /// The tempo the faces draw at, once a step has set it.
    pub(crate) fn now(&self) -> Option<kudelma_core::Tempo> {
        self.now
    }
}

impl crate::App {
    /// What the number lines read now: each probed output's last sample,
    /// from the meter levels, and each Divide's counts since its reset.
    pub(crate) fn face_readings(&self) -> FaceReadings {
        let live = &self.session.engine.live;
        let lasts = self
            .session
            .meter_levels
            .iter()
            .filter_map(|(&probe, level)| Some((live.output_of(probe)?, level.last)))
            .collect();
        let counts = self
            .session
            .controller
            .graph()
            .nodes()
            .filter_map(|(id, _)| Some((id.0, self.divide_counts(id)?)))
            .collect();
        let bar = live
            .transport_probe(kudelma_core::ProbeTarget::BarPhase)
            .and_then(|probe| self.session.meter_levels.get(&probe))
            .map(|level| level.last);
        let reads = self
            .session
            .lights
            .iter()
            .filter(|((id, widget, _), _)| self.reads_displays(*id, *widget))
            .map(|(&light, &value)| (light, value))
            .collect();
        FaceReadings {
            lasts,
            counts,
            bar,
            reads,
            held_rings: Default::default(),
            fired_runners: Default::default(),
            tempo: None,
            ramped_from: None,
            held_axes: self.session.gestures.held_axes().clone(),
            captures: self.session.wave_captures.clone(),
            reduced: self.motion_reduced(),
        }
    }

    /// Holds the time axis of each contour face and note picture of tile
    /// `module` where it is now, for the rest of the drag, so a handle stays
    /// under the pointer (module-faces.md, The contour form, The note picture). The first edit of the drag
    /// holds it, before it moves anything.
    pub(crate) fn hold_time_axes(&mut self, module: ModuleId) {
        let Some(node) = self.session.controller.graph().node(module) else {
            return;
        };
        for (widget, w) in node.descriptor.panel.widgets.iter().enumerate() {
            let seconds = match w.face_spec().map(|face| face.draws) {
                Some(FaceDraw::Contour(draw)) => (draw.contour)(&node.params).seconds(),
                Some(FaceDraw::Notes(draw)) => {
                    let controller = &self.session.controller;
                    let around = notes::Around::now(controller, crate::scene::tempo_now(controller));
                    notes::seconds(&draw, node, &around)
                }
                _ => continue,
            };
            self.session.gestures.hold_axis((module.0, widget), seconds);
        }
    }

    /// Holds each upright handle on the faces of `tile` on the side it stands
    /// on now, for the rest of the drag (module-faces.md, The look of a
    /// handle). The first edit of the drag holds it, before it moves anything.
    pub(crate) fn hold_handle_sides(&mut self, tile: u32) {
        let Some(module) = self.session.scene.module(tile) else {
            return;
        };
        for (widget, view) in module.panel.widgets.iter().enumerate() {
            let shown = self.session.values.get(tile, widget).and_then(|v| v.face.as_ref());
            let (Some(face), Some(value), Some(bounds)) = (view.face(), shown, module.widget_bounds(widget)) else {
                continue;
            };
            if value
                .handles
                .iter()
                .any(|place| place.lifted == Some(kudelma_canvas::Lift::Upright))
            {
                let layout = kudelma_canvas::FaceLayout::new(bounds, face);
                let sides = value.handles.iter().map(|place| layout.handle_side(*place)).collect();
                self.session.values.hold_sides(tile, widget, sides);
            }
        }
    }

    /// The phase rings on screen: each one's module, widget, face, and form.
    fn visible_rings(&self) -> Vec<(ModuleId, usize, &'static FaceSpec, kudelma_core::RingForm)> {
        let graph = self.session.controller.graph();
        self.visible_owners()
            .into_iter()
            .filter_map(|id| Some((ModuleId(id), graph.node(ModuleId(id))?.descriptor)))
            .flat_map(|(id, d)| {
                d.panel.widgets.iter().enumerate().filter_map(move |(widget, w)| {
                    let face = w.face_spec()?;
                    match face.draws {
                        FaceDraw::PhaseRing { form } => Some((id, widget, face, form)),
                        _ => None,
                    }
                })
            })
            .collect()
    }

    /// Notes the starts of the phases of each ring of runners on screen at
    /// `now`, from the lamps in `reads`, and gives them
    /// ([`phase_ring::RunnerFires`]).
    pub(crate) fn note_runner_fires(
        &mut self,
        reads: &std::collections::BTreeMap<crate::lights::Light, f32>,
        reduced: bool,
        now: std::time::Instant,
    ) -> std::collections::BTreeMap<(u32, usize), phase_ring::Fired> {
        let rings = self.visible_rings();
        let runners = rings
            .iter()
            .filter(|(.., form)| matches!(form, kudelma_core::RingForm::Runners { .. }));
        let fires = &mut self.session.runner_fires;
        let mut noted = std::collections::BTreeMap::new();
        for (id, widget, face, form) in runners {
            let key = (id.0, *widget);
            let lamps = phase_ring::lamps(form, face, key, reads);
            noted.insert(key, fires.note(key, lamps, reduced, now));
        }
        fires.retain(&noted);
        noted
    }

    /// Steps the phase rings on screen while motion is reduced, at `now`,
    /// with `boundary` true at a 250 ms boundary, and gives what each
    /// shows (module-faces.md, Reduced motion).
    pub(crate) fn step_rings(
        &mut self,
        readings: &FaceReadings,
        boundary: bool,
        now: std::time::Instant,
    ) -> std::collections::BTreeMap<(u32, usize), phase_ring::RingInputs> {
        let live = &self.session.engine.live;
        let beat = live
            .transport_probe(kudelma_core::ProbeTarget::BeatPhase)
            .and_then(|probe| self.session.meter_levels.get(&probe))
            .map(|level| level.last);
        let controller = &self.session.controller;
        let rings = self.visible_rings();
        let tempo = crate::scene::played_tempo(controller);
        let signature = crate::scene::played_signature(controller);
        self.session
            .ring_steps
            .set_beat_length(phase_ring::beat_duration(tempo, signature));
        let beat = self.session.ring_steps.beat(beat, now);
        let mut held = std::collections::BTreeMap::new();
        for (id, widget, _, form) in &rings {
            let inputs = phase_ring::inputs_now(controller, *id, *widget, form, readings);
            let driven = phase_ring::is_driven(controller, *id, form);
            let shown = self
                .session
                .ring_steps
                .step((id.0, *widget), inputs, driven, beat, boundary, now);
            held.insert((id.0, *widget), shown);
        }
        self.session.ring_steps.retain(&held.keys().copied().collect());
        held
    }

    /// True when a phase ring on screen is one the transport drives, so a
    /// probe on the beat phase steps it while motion is reduced.
    pub(crate) fn a_driven_ring_is_shown(&self) -> bool {
        let controller = &self.session.controller;
        self.visible_owners().into_iter().any(|id| {
            controller.graph().node(ModuleId(id)).is_some_and(|node| {
                node.descriptor
                    .panel
                    .widgets
                    .iter()
                    .any(|w| match w.face_spec().map(|f| f.draws) {
                        Some(FaceDraw::PhaseRing { form }) => phase_ring::is_driven(controller, ModuleId(id), &form),
                        _ => false,
                    })
            })
        })
    }

    /// True for a phase ring, a body, a contour, a bar, a transfer face, a
    /// waveform, or a taps face with a running edge at `widget` of module `id`: the
    /// faces whose moving parts come from display values.
    fn reads_displays(&self, id: u32, widget: usize) -> bool {
        self.session
            .controller
            .graph()
            .node(ModuleId(id))
            .and_then(|node| node.descriptor.panel.widgets.get(widget))
            .and_then(|w| w.face_spec())
            .is_some_and(|face| match face.draws {
                FaceDraw::PhaseRing { .. }
                | FaceDraw::Body { .. }
                | FaceDraw::Contour(_)
                | FaceDraw::Bar(_)
                | FaceDraw::Lamps(_)
                | FaceDraw::Transfer(_)
                | FaceDraw::Waveform(_) => true,
                FaceDraw::Taps { edge, .. } => edge.is_some(),
                FaceDraw::NumberLine { .. }
                | FaceDraw::ResponseCurve { .. }
                | FaceDraw::Measured { .. }
                | FaceDraw::Chain { .. }
                | FaceDraw::TimeTrace(_)
                | FaceDraw::Notes(_)
                | FaceDraw::StateSpace(_) => false,
            })
    }

    /// The Divide a face at `widget` of tile `module` shows the counts of:
    /// the module itself, or a slot's part, when its face is a quotient.
    pub(crate) fn counts_face(&self, module: u32, widget: usize) -> Option<ModuleId> {
        let id = self
            .session
            .hierarchy
            .slot(ModuleId(module))
            .and_then(|slot| slot.part)
            .map_or(ModuleId(module), ModuleId);
        let node = self.session.controller.graph().node(id)?;
        let face = node.descriptor.panel.widgets.get(widget)?.face_spec()?;
        matches!(
            face.draws,
            FaceDraw::NumberLine {
                form: kudelma_core::LineForm::Quotient { .. }
            }
        )
        .then_some(id)
    }

    /// A Divide's face widget and its two counts as the module last
    /// published them.
    fn raw_counts(&self, id: ModuleId) -> Option<(usize, [f32; 2])> {
        let node = self.session.controller.graph().node(id)?;
        let widget = node
            .descriptor
            .panel
            .widgets
            .iter()
            .position(|w| w.face_spec().is_some())?;
        self.counts_face(id.0, widget)?;
        // From the display table, not the lights on screen, so a reset off
        // screen keeps the module's counts (#947 fixes, item 11).
        let controller = &self.session.controller;
        let reader = controller.display_reader();
        let read = |key: kudelma_core::DisplayKey| {
            let index = key.is_of(node.descriptor).then(|| key.index())?;
            Some(reader.read(controller.display_source(id, index)?))
        };
        let (guards, clips) = (display!(math::DIV, "guards"), display!(math::DIV, "clips"));
        Some((widget, [read(guards).unwrap_or(0.0), read(clips).unwrap_or(0.0)]))
    }

    /// Drops each kept reset that a count has fallen below: the module's
    /// counts went back to 0, as after a Panic, which resets every module,
    /// so the kept value no longer says where the counting starts (#947
    /// fixes, item 10).
    pub(crate) fn drop_stale_count_resets(&mut self) {
        let stale: Vec<u32> = self
            .session
            .count_resets
            .iter()
            .filter(|(id, reset)| {
                self.raw_counts(ModuleId(**id))
                    .is_none_or(|(_, raw)| raw[0] < reset.counts[0] || raw[1] < reset.counts[1])
            })
            .map(|(&id, _)| id)
            .collect();
        for id in stale {
            self.session.count_resets.remove(&id);
        }
    }

    /// A Divide's counts since its last reset, each with whether the
    /// module's own count has stopped at the cap, so its "+" shows reset or
    /// not. A reset kept from another engine is dropped, and a count never
    /// shows below 0 (module-faces.md, How the counts are kept).
    pub(crate) fn divide_counts(&self, id: ModuleId) -> Option<[(f32, bool); 2]> {
        let (_, raw) = self.raw_counts(id)?;
        let base = self
            .session
            .count_resets
            .get(&id.0)
            .filter(|reset| reset.generation == self.generation)
            .map_or([0.0; 2], |reset| reset.counts);
        let one = |i: usize| ((raw[i] - base[i]).max(0.0), raw[i] >= number_line::COUNT_CAP);
        Some([one(0), one(1)])
    }

    /// Resets a Divide's counts: keeps what it has counted so far, and its
    /// face shows each count less that. Nothing goes to the engine, and it
    /// is no undo step (module-faces.md, Divide near zero).
    pub(crate) fn reset_counts(&mut self, module: u32) {
        let id = self
            .session
            .hierarchy
            .slot(ModuleId(module))
            .and_then(|slot| slot.part)
            .map_or(ModuleId(module), ModuleId);
        let Some((_, counts)) = self.raw_counts(id) else {
            return;
        };
        self.session.count_resets.insert(
            id.0,
            CountReset {
                generation: self.generation,
                counts,
            },
        );
        // A reset changes nothing a player sees until the next event, so
        // the status line says it happened (#947 fixes, item 12).
        self.alerts.say(COUNTS_RESET);
        self.refresh_values();
    }

    /// A moving face's newest picture: from the faces' own store, or, while
    /// motion is reduced, the snapshot in the traces.
    pub(crate) fn face_trace(&self, module: u32, widget: usize) -> Option<&kudelma_canvas::Trace> {
        self.session
            .face_traces
            .get(module, widget)
            .or_else(|| self.session.traces.get(module, widget))
    }

    /// True for a face that draws a moving picture from a probe: Spectrum's
    /// (module-faces.md, Spectrum's face).
    pub(crate) fn is_moving_face(&self, (module, widget): (u32, usize)) -> bool {
        self.session
            .scene
            .module(module)
            .and_then(|m| m.panel.widgets.get(widget))
            .and_then(|w| w.face())
            .is_some_and(|face| face.draws_a_trace())
    }

    /// The words of a face drawn from a trace, as it stands now: a time
    /// trace's lines' readings, a state space's point, or a spectrum's peak.
    pub(crate) fn measured_words(&self, module: u32, widget: usize, node: &Node) -> Vec<String> {
        let d = node.descriptor;
        if let Some(draw) = d.panel.widgets.get(widget).and_then(|w| w.face_spec()?.time_trace()) {
            let mut words = time_trace::lines_words(d, draw.lines);
            words.extend(self.trace_live_words(module, widget, node));
            return words;
        }
        if state_space_at(d, widget).is_some() {
            return self.trace_live_words(module, widget, node);
        }
        let peak = self.face_trace(module, widget).and_then(|trace| trace.peak);
        spectrum_words(
            peak,
            is_on(node, param!(display::SPECTRUM, "tilt")),
            is_on(node, param!(display::SPECTRUM, "peak_hold")),
        )
    }

    /// A time trace's or a state space's live words, from its trace now:
    /// each line's value or peak and each lane's state, or where the point is
    /// (module-faces.md, The time trace, The shape form).
    pub(crate) fn trace_live_words(&self, module: u32, widget: usize, node: &Node) -> Vec<String> {
        let d = node.descriptor;
        if let Some(draw) = state_space_at(d, widget) {
            return state_space::live_words(d, &draw, &node.params, self.face_trace(module, widget));
        }
        let Some(draw) = d.panel.widgets.get(widget).and_then(|w| w.face_spec()?.time_trace()) else {
            return Vec::new();
        };
        let now = self
            .face_trace(module, widget)
            .map(|trace| trace.now.as_slice())
            .unwrap_or_default();
        time_trace::live_words(d, draw.lines, now)
    }

    /// A measured face's description: its words from the spectrum now,
    /// then, while motion is reduced, its snapshot's age and why, and the
    /// closing sentence (module-faces.md, Reduced motion, The age label says
    /// why). It changes only when the snapshot does, so at most once a
    /// second while motion is reduced.
    pub(crate) fn measured_text(&self, module: u32, widget: usize, node: &Node) -> String {
        let mut words = self.measured_words(module, widget, node);
        // A state space's point steps, so it is no snapshot with an age.
        if self.motion_reduced() && state_space_at(node.descriptor, widget).is_none() {
            words.push(format!("{}.", kudelma_canvas::Trace::SNAPSHOT_AGE));
            words.push(kudelma_canvas::Trace::REDUCED_MOTION.to_string());
        }
        words.push(PRESS_S.to_string());
        words.join(" ")
    }

    /// Sets every measured face's description on the scene's tiles from its
    /// spectrum now, so a change of the motion setting reaches it with no
    /// new spectrum. A slot's tile shows its part's face.
    pub(crate) fn refresh_measured_texts(&mut self) {
        let graph = self.session.controller.graph();
        let mut texts = Vec::new();
        for module in self.session.scene.modules() {
            for (widget, view) in module.panel.widgets.iter().enumerate() {
                if !view.face().is_some_and(|face| face.measured) {
                    continue;
                }
                let id = self
                    .session
                    .hierarchy
                    .slot(ModuleId(module.id))
                    .and_then(|slot| slot.part)
                    .map_or(ModuleId(module.id), ModuleId);
                if let Some(node) = graph.node(id) {
                    texts.push((module.id, widget, self.measured_text(module.id, widget, node)));
                }
            }
        }
        for (module, widget, text) in texts {
            self.session.values.set_face_text(module, widget, text);
        }
    }

    /// The face's whole line, with every live value as it is now: what S
    /// reads, and what the face's description holds before its closing
    /// sentence (module-faces.md, Reading a face's whole state).
    pub(crate) fn face_line(&self, module: u32, widget: usize) -> Option<String> {
        let controller = &self.session.controller;
        let graph = controller.graph();
        // A slot's tile draws its part's face under the slot's id.
        let id = self
            .session
            .hierarchy
            .slot(ModuleId(module))
            .and_then(|slot| slot.part)
            .map_or(ModuleId(module), ModuleId);
        let node = graph.node(id)?;
        let d = node.descriptor;
        let face = d.panel.widgets.get(widget)?.face_spec()?;
        let patched = |output: &str| is_patched(graph, id, d, output);
        let tempo = crate::scene::tempo_now(controller);
        let value = value(d, face, node, controller.config().sample_rate, tempo, &patched);
        let mut line = value.parts;
        match face.draws {
            FaceDraw::Notes(_) => {
                let around = notes::Around::now(controller, tempo);
                let mut line = notes::value(d, face, node, &around, None).parts;
                let live = notes::live_params(controller, id, node);
                line.extend(live.and_then(|live| notes::live_words(face, node, &live)));
                return Some(line.join(" "));
            }
            FaceDraw::NumberLine { form } => {
                let readings = self.face_readings();
                let now = number_line::inputs_now(controller, id, &form, &readings);
                match form {
                    kudelma_core::LineForm::Pitch(draw) => {
                        let live = notes::live_params(controller, id, node);
                        let params = live.as_deref().unwrap_or(&node.params);
                        let scale = pitch_line::scale_now(controller);
                        line.extend(pitch_line::shown(&draw, node, params, &scale, &now, None).1.words);
                    }
                    _ => line.extend(number_line::live_words(d, &form, node, &now)),
                }
                if voices(controller, id) > 1 {
                    line.push(VOICE_ONE.to_string());
                }
                return Some(line.join(" "));
            }
            FaceDraw::PhaseRing { form } => {
                let readings = self.face_readings();
                let now = phase_ring::inputs_now(controller, id, widget, &form, &readings);
                line.extend(phase_ring::live_words(&form, node, &now));
                if voices(controller, id) > 1 {
                    line.push(VOICE_ONE.to_string());
                }
                return Some(line.join(" "));
            }
            FaceDraw::Measured { .. } => {
                line.extend(self.measured_words(module, widget, node));
                return Some(line.join(" "));
            }
            FaceDraw::TimeTrace(_) | FaceDraw::StateSpace(_) => {
                line.extend(self.trace_live_words(module, widget, node));
                if voices(controller, id) > 1 {
                    line.push(VOICE_ONE.to_string());
                }
                return Some(line.join(" "));
            }
            FaceDraw::Chain { .. } => {
                let state = chain::state_now(controller, id, face);
                let value = chain::value(
                    name(d, face, &node.params),
                    chain::words(&state, voices(controller, id)),
                );
                return Some(value.line);
            }
            FaceDraw::Body { .. } => {
                let now = body::now(id, widget, d, face, &self.face_readings());
                line.extend(body::live_words(&body::corner(face, node, now), voices(controller, id)));
                return Some(line.join(" "));
            }
            FaceDraw::Contour(_) => {
                let (_, stages) = contour::live(id, widget, face, node, &self.face_readings(), None);
                line.extend(contour::live_words(&stages));
                return Some(line.join(" "));
            }
            FaceDraw::Waveform(_) => {
                let readings = self.face_readings();
                let words = wave::words(controller, (id, node, widget, face), &readings);
                let line = wave::value(d, face, node, &words, None).line;
                let now = wave::now_words(id, widget, face, &readings);
                return Some(line + now.map(|now| format!(" {now}")).as_deref().unwrap_or_default());
            }
            FaceDraw::Bar(_) => {
                let live = bar::live(id, widget, face, node, &self.face_readings());
                line.push(bar::live_words(face, &live, bar::beats(face, node)));
                return Some(line.join(" "));
            }
            FaceDraw::Lamps(_) => {
                let live = lamps::live(id, widget, face, node, &self.face_readings());
                line.push(lamps::live_words(d, face, &live));
                if voices(controller, id) > 1 {
                    line.push(VOICE_ONE.to_string());
                }
                return Some(line.join(" "));
            }
            FaceDraw::Transfer(_) => {
                line.push(transfer::live_words(
                    face,
                    transfer::now(id, widget, face, &self.face_readings()),
                ));
                // The level the dot shows comes from the sidechain while
                // one is patched, which is why it does not follow the input.
                if is_fed(graph, id, d, transfer::SIDECHAIN) {
                    line.push(transfer::SIDECHAIN_WORDS.to_string());
                }
                return Some(line.join(" "));
            }
            FaceDraw::ResponseCurve { .. } | FaceDraw::Taps { .. } => {}
        }
        let reading = self.session.lights.get(&(id.0, widget, 0)).copied();
        let rate = controller.config().sample_rate;
        for handle in face.handles {
            let Some(along) = d.param_index(handle.along) else {
                continue;
            };
            // What shows: with reduced motion, the last second's range.
            let used = self
                .session
                .face_ranges
                .get(&(id.0, widget, along))
                .copied()
                .or_else(|| {
                    let used = if face.reads.is_empty() {
                        modulated_hz(controller, id, node, along)
                    } else {
                        reading
                    };
                    used.map(|hz| [hz, hz])
                });
            let source = taps::band_source(d, face, &node.params, along);
            let sources = BandSources::of(graph, id, node, source);
            if let Some((anchor, axis, spec)) = band_terms(face, node, along, rate, tempo) {
                line.extend(band_sentence(sources, &spec, anchor, used, axis));
            }
        }
        Some(line.join(" "))
    }

    /// S on a focused face: its whole line, once, as a status a screen
    /// reader speaks (module-faces.md, Reading a face's whole state).
    pub(crate) fn read_face(&mut self, module: u32, widget: usize) {
        if let Some(line) = self.face_line(module, widget) {
            let now = self.clock.now();
            self.alerts.read_out(line, now);
        }
    }
}

#[cfg(test)]
mod tests;
