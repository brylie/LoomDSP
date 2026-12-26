//! Filling a face's value from its module's state: each face kind's
//! fill, which the panel values' update calls for every shown face
//! (module-faces.md, A face as a panel widget).

use super::*;

/// Each parameter's modulation reaches, by module and parameter, as
/// `crate::modulation::reaches` gives them.
type Reaches = BTreeMap<(ModuleId, usize), Vec<crate::modulation::Reach>>;

/// Sets one face's picture, description, and bands. The picture is built
/// again only when its parameters, patched outputs, or rate changed. Each
/// band runs from the knob to what the module uses: `reading`, its display
/// value, or for a face that reads none, the modulated parameter; with
/// reduced motion, the last second's range from `reduced` (module-faces.md,
/// The band). `held` is the mark a drag holds the face's handle on. The
/// description and the bands are live values (rule 2),
/// and so is the picture when a tempo ramp from `ramped_from` alone moved
/// it.
pub(super) fn fill_face(
    values: &mut PanelValues,
    controller: &Controller,
    hierarchy: &Hierarchy,
    (id, node, index, face): (ModuleId, &kudelma_core::Node, usize, &kudelma_core::FaceSpec),
    (reading, tempo, ramped_from): (Option<f32>, kudelma_core::Tempo, Option<kudelma_core::Tempo>),
    (reduced, held): (Option<&FaceRanges>, Option<f32>),
) {
    let d = node.descriptor;
    let sample_rate = controller.config().sample_rate;
    let tables = crate::faces::scale_in_force(controller, face);
    let context = crate::faces::context(controller, &tables);
    let patched = crate::faces::cabled(controller.graph(), id, d);
    // The mark a drag holds a handle on (module-faces.md, A handle on a
    // distance), and whether it holds the lifts.
    let held = held.filter(|_| face.stand().is_some());
    let lifts = face.stand().is_some() && values.holds_sides(id.0, index);
    let key = crate::faces::face_key(d, face, node, &context, tempo, &patched);
    let key = crate::faces::stand::key(key, held, lifts);
    let kept = values.get(id.0, index).and_then(|v| v.face.as_ref());
    // The ramp alone moved it when the kept picture is the one at the tempo
    // before the ramp.
    let ramped = ramped_from.is_some_and(|from| {
        kept.is_some_and(|kept| {
            kept.key != key && kept.key == crate::faces::face_key(d, face, node, &context, from, &patched)
        })
    });
    let face_value = match kept {
        Some(kept) if kept.key == key => kept.clone(),
        _ => {
            let mut value = crate::faces::value(d, face, node, context, tempo, &patched);
            if held.is_some() {
                crate::faces::stand::place(&mut value, d, face, &node.params, &context, held);
            }
            value.key = key;
            value
        }
    };
    let slot = hierarchy.slot_of_part(id);
    // Its description: the settings, what moves each frequency, and the
    // closing sentence (module-faces.md, rule 2).
    let mut description: Vec<String> = face_value.parts.iter().skip(1).cloned().collect();
    if let kudelma_core::FaceDraw::Taps { sweep: Some(sweep), .. } = face.draws {
        description.push(super::panel_text(controller, (id, node), sweep.words, None));
    }
    let mut bands = Vec::new();
    for handle in face.placed_handles() {
        let Some(along) = d.param_index(handle.along) else {
            continue;
        };
        let used = match reduced.and_then(|ranges| ranges.get(&(id.0, index, along))) {
            Some(range) => Some(*range),
            None => if face.reads.is_empty() {
                crate::faces::modulated_hz(controller, id, node, along)
            } else {
                reading
            }
            .map(|hz| [hz, hz]),
        };
        // A taps face's time moves with the shown time handle's parameter,
        // Note's in Notes mode (module-faces.md, The band shows modulation).
        let source = crate::faces::taps::band_source(d, face, &node.params, along);
        let sources = crate::faces::BandSources::of(controller.graph(), id, node, source);
        let Some((anchor, axis, spec)) = crate::faces::band_terms(face, node, along, sample_rate, tempo) else {
            continue;
        };
        description.extend(crate::faces::band_sentence(sources, &spec, anchor, used, axis));
        // With full motion a response curve draws the values in use as its
        // live curve, so it has no band (module-faces.md, The live curve).
        let curve = matches!(face.draws, kudelma_core::FaceDraw::ResponseCurve { .. });
        let band = if curve && reduced.is_none() {
            None
        } else {
            crate::faces::band(sources, anchor, used, axis)
        };
        bands.push((handle.along, band));
    }
    // A measured face's words come with its spectrum, so they are set only
    // before the first (module-faces.md, Spectrum's face).
    let measured = face.measured_output().is_some();
    if measured {
        description.push("Silent.".to_string());
    }
    description.push(crate::faces::PRESS_S.to_string());
    // The picture is steady; the words move with the readings, so they are
    // a live value (module-faces.md, rule 2).
    let value = WidgetValue {
        face: Some(face_value),
        ..WidgetValue::default()
    };
    let text = description.join(" ");
    // So do a state space's, with its path (module-faces.md, The shape form).
    let traced = measured || face.state_space().is_some();
    if !traced || values.face_text(id.0, index).is_none() {
        if let Some(slot) = slot {
            values.set_face_text(slot.0, index, text.clone());
        }
        values.set_face_text(id.0, index, text);
    }
    for (along, band) in bands {
        if let Some(slot) = slot {
            values.set_band(slot.0, index, along, band);
        }
        values.set_band(id.0, index, along, band);
    }
    // A picture a tempo ramp moved is a live value, as its words are, so
    // a screen reader gets it at most every 250 ms; any other change is
    // steady.
    let set = if ramped {
        PanelValues::set_live
    } else {
        PanelValues::set
    };
    if let Some(slot) = slot {
        set(values, slot.0, index, value.clone());
    }
    set(values, id.0, index, value);
}

/// A chain face's picture and words from its module's read-out
/// (module-faces.md, The chain form).
pub(super) fn fill_chain(
    values: &mut PanelValues,
    controller: &Controller,
    hierarchy: &Hierarchy,
    (id, node, index, face): (ModuleId, &kudelma_core::Node, usize, &kudelma_core::FaceSpec),
) {
    let state = crate::faces::chain::state_now(controller, id, face);
    let voices = crate::faces::voices(controller, id);
    let name = crate::faces::name(node.descriptor, face, &node.params);
    let face_value = crate::faces::chain::value(name, crate::faces::chain::words(&state, voices));
    let text = face_value.parts.iter().skip(1).cloned().collect::<Vec<_>>().join(" ");
    let value = WidgetValue {
        face: Some(face_value),
        ..WidgetValue::default()
    };
    let slot = hierarchy.slot_of_part(id);
    for tile in slot.map(|s| s.0).into_iter().chain([id.0]) {
        values.set_face_text(tile, index, text.clone());
        values.set(tile, index, value.clone());
    }
}

/// A chord keyboard's picture and words from its module's read-out, at the
/// width and place its tile showed before (module-faces.md, The chord
/// keyboard).
pub(super) fn fill_chord_keys(
    values: &mut PanelValues,
    controller: &Controller,
    hierarchy: &Hierarchy,
    (id, node, index, face): (ModuleId, &kudelma_core::Node, usize, &kudelma_core::FaceSpec),
) {
    let shown = values.get(id.0, index).and_then(|value| value.face.as_ref());
    let face_value =
        crate::faces::chord_keys::now_value(controller, (id, node, face), crate::faces::chord_keys::shown(shown));
    let text = face_value.parts.iter().skip(1).cloned().collect::<Vec<_>>().join(" ");
    let value = WidgetValue {
        face: Some(face_value),
        ..WidgetValue::default()
    };
    let slot = hierarchy.slot_of_part(id);
    for tile in slot.map(|s| s.0).into_iter().chain([id.0]) {
        values.set_face_text(tile, index, text.clone());
        values.set(tile, index, value.clone());
    }
}

/// A rows face's rows from its module's read-out, and the step that plays,
/// which is live (module-faces.md, The rows form).
pub(super) fn fill_rows(
    values: &mut PanelValues,
    controller: &Controller,
    hierarchy: &Hierarchy,
    (id, node, index, face): (ModuleId, &kudelma_core::Node, usize, &kudelma_core::FaceSpec),
    (draw, readings): (&kudelma_core::RowsDraw, &crate::faces::FaceReadings),
) {
    let state = crate::faces::rows::state_now(controller, id, draw);
    let face_value = crate::faces::rows::value(node.descriptor, face, node, &state);
    let live = crate::faces::rows::live(id, index, face, readings);
    let mut description: Vec<String> = face_value.parts.iter().skip(1).cloned().collect();
    description.push(crate::faces::rows::live_words(&live));
    if crate::faces::voices(controller, id) > 1 {
        description.push(crate::faces::VOICE_ONE.to_string());
    }
    description.push(crate::faces::PRESS_S.to_string());
    let text = description.join(" ");
    let value = WidgetValue {
        face: Some(face_value),
        ..WidgetValue::default()
    };
    let slot = hierarchy.slot_of_part(id);
    for tile in slot.map(|s| s.0).into_iter().chain([id.0]) {
        values.set_face_text(tile, index, text.clone());
        values.set(tile, index, value.clone());
        values.set_bar_live(tile, index, live);
    }
}

/// The voice cells' picture, words, and live marks, from their module's
/// read-out (module-faces.md, The voice cells). The light thread says when
/// to read it, and the voices are kept with their rings; before it has, as
/// in a picture drawn with no window, they are read here.
pub(super) fn fill_voices(
    values: &mut PanelValues,
    controller: &Controller,
    hierarchy: &Hierarchy,
    (id, node, index, face): (ModuleId, &kudelma_core::Node, usize, &kudelma_core::FaceSpec),
    readings: &crate::faces::FaceReadings,
) {
    use crate::faces::voice_cells;
    if let kudelma_core::FaceDraw::Parts(_) = face.draws {
        crate::faces::parts::fill(values, controller, hierarchy, (id, node, index, face), readings);
        return;
    }
    let shown = readings
        .voices
        .get(&id.0)
        .copied()
        .unwrap_or_else(|| voice_cells::Shown::first(voice_cells::read_now(controller, id, face)));
    let name = crate::faces::name(node.descriptor, face, &node.params);
    let text = [&voice_cells::live_words(&shown.cells), crate::faces::PRESS_S].join(" ");
    let value = WidgetValue {
        face: Some(voice_cells::value(name, shown.cells.count)),
        ..WidgetValue::default()
    };
    let live = voice_cells::live(&shown);
    let slot = hierarchy.slot_of_part(id);
    for tile in slot.map(|s| s.0).into_iter().chain([id.0]) {
        values.set_face_text(tile, index, text.clone());
        values.set(tile, index, value.clone());
        values.set_voices_live(tile, index, live.clone());
    }
}

/// How deep a plucked string's bend holds while it sounds with motion
/// reduced: half its deepest (module-faces.md, The body form, Reduced motion).
const HELD_BEND: f32 = 0.5;

/// A body face's picture, and from its module's display values its words and its
/// swing, which are live (module-faces.md, The body form). With motion
/// `reduced`, a plucked string's bend holds one middle depth while it sounds.
pub(super) fn fill_body(
    values: &mut PanelValues,
    (controller, hierarchy, reduced): (&Controller, &Hierarchy, bool),
    (id, node, index, face): (ModuleId, &kudelma_core::Node, usize, &kudelma_core::FaceSpec),
    readings: &crate::faces::FaceReadings,
    (reaches, source): (&Reaches, &mut LiveSource<'_>),
) {
    let now = crate::faces::body::now(id, index, node.descriptor, face, readings);
    let fed = |input: &str| crate::faces::is_fed(controller.graph(), id, node.descriptor, input);
    let face_value = crate::faces::body::value_fed(node.descriptor, face, node, &fed);
    let plucked = matches!(&face_value.picture, kudelma_canvas::FacePicture::Body(body)
        if body.shape == kudelma_canvas::BodyShape::String);
    let corner = crate::faces::body::corner(face, node, now);
    let mut description: Vec<String> = face_value.parts.iter().skip(1).cloned().collect();
    description.extend(crate::faces::body::live_words(
        &corner,
        crate::faces::voices(controller, id),
    ));
    description.push(crate::faces::PRESS_S.to_string());
    let text = description.join(" ");
    let value = WidgetValue {
        face: Some(face_value),
        ..WidgetValue::default()
    };
    // Rest is 0 already, so anything else sounds.
    let swing = if reduced && plucked && now.swing > 0.0 {
        HELD_BEND
    } else {
        now.swing
    };
    let (played, size) = played_body(controller, (id, node, face), reaches, source);
    let live = kudelma_canvas::BodyLive {
        swing,
        rattle: now.rattle,
        moves: now.moves,
        corner,
        played,
        size,
    };
    let slot = hierarchy.slot_of_part(id);
    for tile in slot.map(|s| s.0).into_iter().chain([id.0]) {
        values.set_face_text(tile, index, text.clone());
        values.set(tile, index, value.clone());
        values.set_body_live(tile, index, live.clone());
    }
}

/// At the values a body plays now, while an enabled assignment moves them
/// away from the knobs': a bell's slowest pair's rate (module-faces.md, The
/// bells form, The beat), and a shaken shell's size (The body form, A shaken
/// shell). Both `None` with nothing modulated.
fn played_body(
    controller: &Controller,
    (id, node, face): (ModuleId, &kudelma_core::Node, &kudelma_core::FaceSpec),
    reaches: &Reaches,
    source: &mut LiveSource<'_>,
) -> (Option<f32>, Option<u8>) {
    let moved =
        (0..node.params.len()).filter(|&p| reaches.get(&(id, p)).is_some_and(|all| all.iter().any(|r| r.enabled)));
    let Some(live) = super::live_shape::live_params(controller, (id, node), moved, source) else {
        return (None, None);
    };
    (
        crate::faces::body::played_rate(face, node, &live),
        crate::faces::body::played_size(face, node, &live),
    )
}

/// Sets one contour face's picture, description, and live dot: the
/// picture under the axis a drag holds, the dot where voice 1 is, and the
/// stage it is in, which the description says while the voice plays
/// (module-faces.md, The contour form).
pub(super) fn fill_contour(
    values: &mut PanelValues,
    controller: &Controller,
    hierarchy: &Hierarchy,
    (id, node, index, face): (ModuleId, &kudelma_core::Node, usize, &kudelma_core::FaceSpec),
    readings: &crate::faces::FaceReadings,
) {
    let held = readings.held_axes.get(&(id.0, index)).copied();
    // A few hundred points: cheap to lay out again, and the panel values
    // keep the picture when its key has not changed.
    let face_value = crate::faces::contour::value(node.descriptor, face, node, held);
    let (live, stages) = crate::faces::contour::live(id, index, face, node, readings, held);
    let mut description: Vec<String> = face_value.parts.iter().skip(1).cloned().collect();
    description.extend(crate::faces::contour::live_words(&stages));
    // Only a face that shows voice 1 alone says so.
    if !live.every_voice && crate::faces::voices(controller, id) > 1 {
        description.push(crate::faces::VOICE_ONE.to_string());
    }
    description.push(crate::faces::PRESS_S.to_string());
    let text = description.join(" ");
    let value = WidgetValue {
        face: Some(face_value),
        ..WidgetValue::default()
    };
    let slot = hierarchy.slot_of_part(id);
    for tile in slot.map(|s| s.0).into_iter().chain([id.0]) {
        values.set_face_text(tile, index, text.clone());
        values.set(tile, index, value.clone());
        values.set_contour_live(tile, index, live);
    }
}

/// Sets a slice face's handles, words, and moving picture from `state`,
/// what its module published, on the axis a drag holds or its own
/// (module-faces.md, The slice form).
pub(crate) fn fill_slice(
    values: &mut PanelValues,
    (controller, hierarchy): (&Controller, &Hierarchy),
    (id, node, index, face): (ModuleId, &kudelma_core::Node, usize, &kudelma_core::FaceSpec),
    state: &kudelma_core::SliceState,
    held: Option<f32>,
    reduced: bool,
) {
    let kudelma_core::FaceDraw::Slice(draw) = face.draws else {
        return;
    };
    let tempo = tempo_now(controller);
    let axis = held.unwrap_or_else(|| crate::faces::slice::axis(&draw, state, &node.params, tempo));
    let face_value = crate::faces::slice::value(node.descriptor, face, node, tempo, axis);
    let live = crate::faces::slice::live(state, (draw.seconds)(&node.params, tempo), axis, reduced);
    let mut description: Vec<String> = face_value.parts.iter().skip(1).cloned().collect();
    description.push(crate::faces::slice::live_words(state));
    description.push(crate::faces::PRESS_S.to_string());
    let text = description.join(" ");
    let value = WidgetValue {
        face: Some(face_value),
        ..WidgetValue::default()
    };
    let slot = hierarchy.slot_of_part(id);
    for tile in slot.map(|s| s.0).into_iter().chain([id.0]) {
        values.set_face_text(tile, index, text.clone());
        values.set(tile, index, value.clone());
        values.set_slice_live(tile, index, live.clone());
    }
}

/// Sets a stems face's handle, words, and tones from `shown`, what its
/// module published (module-faces.md, The response curve's stems form).
pub(crate) fn fill_stems(
    values: &mut PanelValues,
    (controller, hierarchy): (&Controller, &Hierarchy),
    (id, node, index, face): (ModuleId, &kudelma_core::Node, usize, &kudelma_core::FaceSpec),
    shown: &crate::faces::stems::StemsShown,
) {
    use crate::faces::stems;
    let rate = controller.config().sample_rate;
    let face_value = stems::value(node.descriptor, face, node);
    let live = stems::live(node.descriptor, face, node, &shown.state, rate);
    let mut description: Vec<String> = face_value.parts.iter().skip(1).cloned().collect();
    description.push(stems::live_words(face, node, &shown.said, rate));
    description.push(crate::faces::PRESS_S.to_string());
    let text = description.join(" ");
    let value = WidgetValue {
        face: Some(face_value),
        ..WidgetValue::default()
    };
    let slot = hierarchy.slot_of_part(id);
    for tile in slot.map(|s| s.0).into_iter().chain([id.0]) {
        values.set_face_text(tile, index, text.clone());
        values.set(tile, index, value.clone());
        values.set_stems_live(tile, index, live.clone());
    }
}

/// Sets a bar face's picture, description, and where the transport is
/// (module-faces.md, The bar form). The cells are built again only when
/// the time signature changes; where the transport is, is a live value.
pub(super) fn fill_bar(
    values: &mut PanelValues,
    hierarchy: &Hierarchy,
    (id, node, index, face): (ModuleId, &kudelma_core::Node, usize, &kudelma_core::FaceSpec),
    readings: &crate::faces::FaceReadings,
) {
    let face_value = crate::faces::bar::value(node.descriptor, face, node);
    let live = crate::faces::bar::live(id, index, face, node, readings);
    let beats = match &face_value.picture {
        kudelma_canvas::FacePicture::Bar(picture) => picture.beats(),
        _ => 0,
    };
    let mut description: Vec<String> = face_value.parts.iter().skip(1).cloned().collect();
    description.push(crate::faces::bar::live_words(face, &live, beats));
    description.push(crate::faces::PRESS_S.to_string());
    let text = description.join(" ");
    let value = WidgetValue {
        face: Some(face_value),
        ..WidgetValue::default()
    };
    let slot = hierarchy.slot_of_part(id);
    for tile in slot.map(|s| s.0).into_iter().chain([id.0]) {
        values.set_face_text(tile, index, text.clone());
        values.set(tile, index, value.clone());
        values.set_bar_live(tile, index, live);
    }
}

/// Sets a lamp column's picture, description, and how lit each cell is
/// (module-faces.md, The lamp column). The cells are built again only when
/// the count changes; which is lit is a live value.
pub(super) fn fill_lamps(
    values: &mut PanelValues,
    controller: &Controller,
    hierarchy: &Hierarchy,
    (id, node, index, face): (ModuleId, &kudelma_core::Node, usize, &kudelma_core::FaceSpec),
    readings: &crate::faces::FaceReadings,
) {
    let patched = crate::faces::cabled(controller.graph(), id, node.descriptor);
    let face_value = crate::faces::lamps::value(node.descriptor, face, node, &patched);
    let live = crate::faces::lamps::live(id, index, face, node, readings);
    let mut description: Vec<String> = face_value.parts.iter().skip(1).cloned().collect();
    description.push(crate::faces::lamps::live_words(node.descriptor, face, &live));
    let every =
        matches!(face.draws, kudelma_core::FaceDraw::Lamps(draw) if draw.words == kudelma_core::LampWords::Voices);
    if !every && crate::faces::voices(controller, id) > 1 {
        description.push(crate::faces::VOICE_ONE.to_string());
    }
    description.push(crate::faces::PRESS_S.to_string());
    let text = description.join(" ");
    let value = WidgetValue {
        face: Some(face_value),
        ..WidgetValue::default()
    };
    let slot = hierarchy.slot_of_part(id);
    for tile in slot.map(|s| s.0).into_iter().chain([id.0]) {
        values.set_face_text(tile, index, text.clone());
        values.set(tile, index, value.clone());
        values.set_lamps_live(tile, index, live);
    }
}

/// Sets a lamp column's or a fork's picture, description, and lit lamps: a
/// fork lights its ways as a lamp column lights its lamps, from the same
/// live store (module-faces.md, The fork form).
fn fill_lit(
    values: &mut PanelValues,
    controller: &Controller,
    hierarchy: &Hierarchy,
    from: (ModuleId, &kudelma_core::Node, usize, &kudelma_core::FaceSpec),
    readings: &crate::faces::FaceReadings,
) {
    if from.3.kind == kudelma_core::FaceKind::Fork {
        fill_fork(values, controller, hierarchy, from, readings);
    } else {
        fill_lamps(values, controller, hierarchy, from, readings);
    }
}

/// Sets a fork's picture, its description, and how lit each way is
/// (module-faces.md, The fork form). The path is built again only when
/// the odds or the mode change; the lit way is a live value.
pub(super) fn fill_fork(
    values: &mut PanelValues,
    controller: &Controller,
    hierarchy: &Hierarchy,
    (id, node, index, face): (ModuleId, &kudelma_core::Node, usize, &kudelma_core::FaceSpec),
    readings: &crate::faces::FaceReadings,
) {
    let face_value = crate::faces::fork::value(node.descriptor, face, node);
    let live = crate::faces::fork::live(id, index, face, readings);
    let mut description: Vec<String> = face_value.parts.iter().skip(1).cloned().collect();
    description.push(crate::faces::fork::now_words(
        controller,
        (id, node.descriptor, face),
        &live,
    ));
    description.push(crate::faces::PRESS_S.to_string());
    let text = description.join(" ");
    let value = WidgetValue {
        face: Some(face_value),
        ..WidgetValue::default()
    };
    let slot = hierarchy.slot_of_part(id);
    for tile in slot.map(|s| s.0).into_iter().chain([id.0]) {
        values.set_face_text(tile, index, text.clone());
        values.set(tile, index, value.clone());
        values.set_lamps_live(tile, index, live);
    }
}

/// Sets a waveform face's picture, description, and its dot
/// (module-faces.md, The Waveform face). The cycle is built again only
/// when a setting or the notes change; the dot is a live value.
pub(super) fn fill_wave(
    values: &mut PanelValues,
    controller: &Controller,
    hierarchy: &Hierarchy,
    (id, node, index, face): (ModuleId, &kudelma_core::Node, usize, &kudelma_core::FaceSpec),
    readings: &crate::faces::FaceReadings,
) {
    let notes = crate::faces::wave::words(controller, (id, node, index, face), readings);
    let captured = readings.captures.get(&(id.0, index)).map(Vec::as_slice);
    let place = crate::faces::wave::place(controller, (id, node, index, face), readings);
    let mut face_value = crate::faces::wave::value(
        node.descriptor,
        face,
        node,
        (&notes, &place),
        captured,
        readings.newest_of(id, face, node.descriptor),
    );
    crate::faces::wave::stack::put_waves(controller, (id, node, face), &mut face_value);
    let live = crate::faces::wave::live(id, index, face, node, readings, captured);
    let mut description: Vec<String> = face_value.parts.iter().skip(1).cloned().collect();
    if captured.is_some() {
        description.push(crate::faces::wave::FOLLOWING.to_string());
    }
    if let kudelma_core::FaceDraw::Waveform(draw) = face.draws {
        description.extend(draw.note.map(str::to_string));
    }
    // Words that come from a display value come from voice 1's.
    let one_voice =
        matches!(face.draws, kudelma_core::FaceDraw::Waveform(draw) if draw.words_left) && !face.reads.is_empty();
    let still = face_value.parts.len() < 3 && notes.is_empty();
    if crate::faces::voices(controller, id) > 1 && (one_voice || still) {
        description.push(crate::faces::VOICE_ONE.to_string());
    }
    description.push(crate::faces::PRESS_S.to_string());
    let text = description.join(" ");
    let value = WidgetValue {
        face: Some(face_value),
        ..WidgetValue::default()
    };
    let slot = hierarchy.slot_of_part(id);
    for tile in slot.map(|s| s.0).into_iter().chain([id.0]) {
        values.set_face_text(tile, index, text.clone());
        values.set(tile, index, value.clone());
        values.set_contour_live(tile, index, live);
    }
}

/// Fills every wave made from a pattern, with its dashed curve, as a stroke
/// changes that pattern.
pub(crate) fn update_drawn_waves(
    values: &mut PanelValues,
    controller: &Controller,
    hierarchy: &Hierarchy,
    readings: &crate::faces::FaceReadings,
    source: &mut LiveSource<'_>,
) {
    let graph = controller.graph();
    for (id, node) in graph.nodes() {
        for (index, w) in node.descriptor.panel.widgets.iter().enumerate() {
            let Some(face) = w.face_spec() else {
                continue;
            };
            let kudelma_core::FaceDraw::Waveform(draw) = face.draws else {
                continue;
            };
            if !matches!(draw.wave, kudelma_core::WaveCycle::Drawn(_)) {
                continue;
            }
            fill_wave(values, controller, hierarchy, (id, node, index, face), readings);
            let moved = (graph.assignments())
                .filter(|(_, a)| a.enabled && a.target == id)
                .map(|(_, a)| a.param);
            let newest = readings.newest_of(id, face, node.descriptor);
            let drawing = crate::faces::wave::drawing(&draw, node, newest);
            let live = live_shape::live_params(controller, (id, node), moved, source)
                .map(|live| crate::faces::wave::live_points(draw, node, &live, drawing.as_deref()))
                .unwrap_or_default();
            set_contour_live_shape(values, hierarchy, (id, index), live, false);
        }
    }
}

/// Sets a split picture and its description. Its line at the modulated
/// value is a live value, set apart, so the one shown is kept
/// (module-faces.md, The split picture).
fn fill_splits(
    values: &mut PanelValues,
    hierarchy: &Hierarchy,
    (id, node, index, face): (ModuleId, &kudelma_core::Node, usize, &kudelma_core::FaceSpec),
) {
    let kudelma_core::FaceDraw::Splits(draw) = face.draws else {
        return;
    };
    let mut face_value = crate::faces::splits::value(node.descriptor, face, &draw, node);
    let shown = values.get(id.0, index).and_then(|v| v.face.as_ref());
    if let (Some(kudelma_canvas::FacePicture::Splits(old)), kudelma_canvas::FacePicture::Splits(new)) =
        (shown.map(|f| &f.picture), &mut face_value.picture)
    {
        new.live.clone_from(&old.live);
    }
    let mut description: Vec<&str> = face_value.parts.iter().skip(1).map(String::as_str).collect();
    description.push(crate::faces::PRESS_S);
    let text = description.join(" ");
    let value = WidgetValue {
        face: Some(face_value),
        ..WidgetValue::default()
    };
    let slot = hierarchy.slot_of_part(id);
    for tile in slot.map(|s| s.0).into_iter().chain([id.0]) {
        values.set_face_text(tile, index, text.clone());
        values.set(tile, index, value.clone());
    }
}

/// Sets a transfer face's picture, its words, and where its input lands:
/// the picture is the static curve, and the dot and the words' last
/// sentence are live values (module-faces.md, The level form).
pub(super) fn fill_transfer(
    values: &mut PanelValues,
    hierarchy: &Hierarchy,
    (id, node, index, face): (ModuleId, &kudelma_core::Node, usize, &kudelma_core::FaceSpec),
    readings: &crate::faces::FaceReadings,
) {
    let mut face_value = crate::faces::transfer::value(node.descriptor, face, node);
    // The modulated curve is a live value, set apart: keep the one shown,
    // so a refresh moves no steady value for it.
    if let (Some(kudelma_canvas::FacePicture::Transfer(old)), kudelma_canvas::FacePicture::Transfer(new)) = (
        values
            .get(id.0, index)
            .and_then(|v| v.face.as_ref())
            .map(|f| &f.picture),
        &mut face_value.picture,
    ) {
        new.live.clone_from(&old.live);
    }
    let now = crate::faces::transfer::now(id, index, face, readings);
    let live = crate::faces::transfer::live(face, node, now);
    let mut description: Vec<String> = face_value.parts.iter().skip(1).cloned().collect();
    description.push(crate::faces::transfer::live_words(face, now));
    let text = description.join(" ");
    let value = WidgetValue {
        face: Some(face_value),
        ..WidgetValue::default()
    };
    let slot = hierarchy.slot_of_part(id);
    for tile in slot.map(|s| s.0).into_iter().chain([id.0]) {
        values.set_face_text(tile, index, text.clone());
        values.set(tile, index, value.clone());
        values.set_transfer_live(tile, index, live);
    }
}

/// Sets one number line's picture, description, and live marks: its
/// picture again only when its parameters or chosen ranges changed; each
/// input it draws from the probe on the output its cable comes from, or
/// its fixed normal with no cable (ADR-0043); its output from its own
/// probe; Divide's counts since its reset (module-faces.md, Where a face's
/// live values come from). The marks and the words are live values.
pub(super) fn fill_line(
    values: &mut PanelValues,
    controller: &Controller,
    hierarchy: &Hierarchy,
    (id, node, index, face): (ModuleId, &kudelma_core::Node, usize, &kudelma_core::FaceSpec),
    form: &kudelma_core::LineForm,
    readings: &crate::faces::FaceReadings,
) {
    let d = node.descriptor;
    let graph = controller.graph();
    let sample_rate = controller.config().sample_rate;
    let patched = crate::faces::cabled(graph, id, d);
    let key = crate::faces::value_key(d, node, sample_rate, &patched);
    let face_value = match values.get(id.0, index).and_then(|v| v.face.as_ref()) {
        Some(kept) if kept.key == key => kept.clone(),
        _ => crate::faces::value(d, face, node, sample_rate, tempo_now(controller), &patched),
    };
    let now = crate::faces::number_line::inputs_now(controller, id, form, readings);
    let words = crate::faces::number_line::live_words(d, form, node, &now);
    let live = kudelma_canvas::LineLive {
        marks: crate::faces::number_line::marks(d, form, node, &now),
        notes: crate::faces::number_line::notes(form, &now),
        words: words.clone(),
    };
    let mut description: Vec<String> = face_value.parts.iter().skip(1).cloned().collect();
    description.extend(words);
    if crate::faces::voices(controller, id) > 1 {
        description.push(crate::faces::VOICE_ONE.to_string());
    }
    description.push(crate::faces::PRESS_S.to_string());
    let text = description.join(" ");
    let value = WidgetValue {
        face: Some(face_value),
        ..WidgetValue::default()
    };
    let slot = hierarchy.slot_of_part(id);
    for tile in slot.map(|s| s.0).into_iter().chain([id.0]) {
        values.set_face_text(tile, index, text.clone());
        values.set_line_live(tile, index, live.clone());
        values.set(tile, index, value.clone());
    }
}

/// Sets one pitch line's picture, description, and live marks (module-faces.md,
/// The pitch line). Its axis starts from the octave it stood on, and moves as
/// a live value, since the pitch that arrives moves it.
fn fill_pitch_line(
    values: &mut PanelValues,
    controller: &Controller,
    hierarchy: &Hierarchy,
    (id, node, index, face): (ModuleId, &kudelma_core::Node, usize, &kudelma_core::FaceSpec),
    draw: &kudelma_core::PitchLineDraw,
    now: &crate::faces::number_line::LineInputs,
) {
    let kept = values
        .get(id.0, index)
        .and_then(|value| match &value.face.as_ref()?.picture {
            kudelma_canvas::FacePicture::NumberLine(picture) => picture.octave,
            _ => None,
        });
    let moved = crate::faces::notes::live_params(controller, id, node);
    let params = moved.as_deref().unwrap_or(&node.params);
    let scale = crate::faces::pitch_line::scale_now(controller);
    let (picture, live) = crate::faces::pitch_line::shown(draw, node, params, &scale, now, kept);
    let slid = kept.is_some() && kept != picture.octave;
    let mut description = live.words.clone();
    if crate::faces::voices(controller, id) > 1 {
        description.push(crate::faces::VOICE_ONE.to_string());
    }
    description.push(crate::faces::PRESS_S.to_string());
    let text = description.join(" ");
    let value = WidgetValue {
        face: Some(crate::faces::pitch_line::value(
            node.descriptor,
            face,
            &node.params,
            picture,
        )),
        ..WidgetValue::default()
    };
    let slot = hierarchy.slot_of_part(id);
    for tile in slot.map(|s| s.0).into_iter().chain([id.0]) {
        values.set_face_text(tile, index, text.clone());
        values.set_line_live(tile, index, live.clone());
        if slid {
            values.set_live(tile, index, value.clone());
        } else {
            values.set(tile, index, value.clone());
        }
    }
}

/// Sets one phase ring's picture, description, and live phases, as
/// [`fill_line`] does for a number line (module-faces.md, Which phase ring
/// is which).
pub(super) fn fill_ring(
    values: &mut PanelValues,
    controller: &Controller,
    hierarchy: &Hierarchy,
    (id, node, index, face): (ModuleId, &kudelma_core::Node, usize, &kudelma_core::FaceSpec),
    form: &kudelma_core::RingForm,
    readings: &crate::faces::FaceReadings,
) {
    let d = node.descriptor;
    let graph = controller.graph();
    let sample_rate = controller.config().sample_rate;
    let patched = crate::faces::cabled(graph, id, d);
    let cabled = crate::faces::phase_ring::phase_cabled(graph, id, form);
    let key = crate::faces::phase_ring::key(crate::faces::value_key(d, node, sample_rate, &patched), cabled);
    let face_value = match values.get(id.0, index).and_then(|v| v.face.as_ref()) {
        Some(kept) if kept.key == key => kept.clone(),
        _ => crate::faces::phase_ring::value(d, face, form, node, key, cabled),
    };
    let now = match readings.held_rings.get(&(id.0, index)) {
        Some(held) => held.clone(),
        None => crate::faces::phase_ring::inputs_now(controller, id, index, form, readings),
    };
    let (mut live, handles) = crate::faces::phase_ring::live(form, node, &now);
    let words = crate::faces::phase_ring::live_words(form, node, &now);
    live.words = words.clone();
    let mut description: Vec<String> = face_value.parts.iter().skip(1).cloned().collect();
    description.extend(words);
    if crate::faces::voices(controller, id) > 1 {
        description.push(crate::faces::VOICE_ONE.to_string());
    }
    description.push(crate::faces::PRESS_S.to_string());
    let text = description.join(" ");
    let value = WidgetValue {
        face: Some(face_value),
        ..WidgetValue::default()
    };
    let slot = hierarchy.slot_of_part(id);
    for tile in slot.map(|s| s.0).into_iter().chain([id.0]) {
        values.set_face_text(tile, index, text.clone());
        values.set(tile, index, value.clone());
        values.set_ring_live(tile, index, live.clone(), handles.clone());
    }
}

/// Sets a split face's picture and its words, from the parameters and
/// whether a cable takes its own sine's place (module-faces.md, The split
/// face).
pub(super) fn fill_split(
    values: &mut PanelValues,
    controller: &Controller,
    hierarchy: &Hierarchy,
    (id, node, index, face): (ModuleId, &Node, usize, &kudelma_core::FaceSpec),
    readings: &crate::faces::FaceReadings,
) {
    let d = node.descriptor;
    let cabled = crate::faces::split::cabled(controller.graph(), id, d, face);
    let held = readings.held_axes.get(&(id.0, index)).copied();
    let mut face_value = crate::faces::split::value(d, face, node, cabled, held);
    // The modulated sum is a live value, set apart, as a transfer face's
    // curve is: keep the one shown.
    if let (Some(kudelma_canvas::FacePicture::Split(old)), kudelma_canvas::FacePicture::Split(new)) = (
        values
            .get(id.0, index)
            .and_then(|v| v.face.as_ref())
            .map(|f| &f.picture),
        &mut face_value.picture,
    ) {
        new.live.clone_from(&old.live);
    }
    let text = face_value.parts[1..].join(" ");
    let value = WidgetValue {
        face: Some(face_value),
        ..WidgetValue::default()
    };
    let slot = hierarchy.slot_of_part(id);
    for tile in slot.map(|s| s.0).into_iter().chain([id.0]) {
        values.set_face_text(tile, index, text.clone());
        values.set(tile, index, value.clone());
    }
}

/// Sets a sweep face's picture, its words, and its dot, a live value, where
/// the module's own pitch output says it is (module-faces.md, The sweep
/// face).
fn fill_sweep(
    values: &mut PanelValues,
    controller: &Controller,
    hierarchy: &Hierarchy,
    (id, node, index, face): (ModuleId, &Node, usize, &kudelma_core::FaceSpec),
    (draw, readings): (kudelma_core::SweepDraw, &crate::faces::FaceReadings),
) {
    use crate::faces::sweep;
    let d = node.descriptor;
    let follows = sweep::follows(controller.graph(), id, d, draw);
    let mut face_value = sweep::value(d, face, node, follows);
    // The modulated path is a live value, set apart: keep the one shown.
    let shown = values
        .get(id.0, index)
        .and_then(|v| v.face.as_ref())
        .map(|f| &f.picture);
    if let (Some(kudelma_canvas::FacePicture::Sweep(old)), kudelma_canvas::FacePicture::Sweep(new)) =
        (shown, &mut face_value.picture)
    {
        new.live.clone_from(&old.live);
    }
    let live = sweep::live(controller, (id, node), draw, sweep::now(id, d, draw, readings));
    let text = format!("{} {}", face_value.parts[1..].join(" "), crate::faces::PRESS_S);
    let value = WidgetValue {
        face: Some(face_value),
        ..WidgetValue::default()
    };
    let slot = hierarchy.slot_of_part(id);
    for tile in slot.map(|s| s.0).into_iter().chain([id.0]) {
        values.set_face_text(tile, index, text.clone());
        values.set(tile, index, value.clone());
        values.set_contour_live(tile, index, live);
    }
}

/// Sets a note picture's bars and its description at `tempo`, in the scale
/// the patch plays now, under the time axis a drag `held`, with what the
/// module reports of itself in `playing`. `ramped` sets it
/// as a live value, since a tempo ramp alone moved it (module-faces.md, The
/// note picture).
pub(super) fn fill_notes(
    values: &mut PanelValues,
    controller: &Controller,
    hierarchy: &Hierarchy,
    (id, node, index, face): (ModuleId, &kudelma_core::Node, usize, &kudelma_core::FaceSpec),
    tempo: kudelma_core::Tempo,
    (held, ramped, playing): (Option<f32>, bool, crate::faces::notes::Playing),
) {
    // While the module holds notes the picture follows what it plays, so it
    // is a live value.
    let as_live = ramped || playing.holds();
    let around = crate::faces::notes::Around::now(controller, tempo).with(playing);
    let mut face_value = crate::faces::notes::value(node.descriptor, face, node, &around, held);
    // The live line is a live value, set apart: keep the one shown, so a
    // refresh moves no steady value for it.
    if let (Some(kudelma_canvas::FacePicture::Notes(old)), kudelma_canvas::FacePicture::Notes(new)) = (
        values
            .get(id.0, index)
            .and_then(|v| v.face.as_ref())
            .map(|f| &f.picture),
        &mut face_value.picture,
    ) {
        new.live.clone_from(&old.live);
    }
    let parts = face_value.parts.clone();
    let value = WidgetValue {
        face: Some(face_value),
        ..WidgetValue::default()
    };
    let slot = hierarchy.slot_of_part(id);
    for tile in slot.map(|s| s.0).into_iter().chain([id.0]) {
        if as_live {
            values.set_live(tile, index, value.clone());
        } else {
            values.set(tile, index, value.clone());
        }
    }
    let live = crate::faces::notes::live_params(controller, id, node);
    note_words(values, hierarchy, (id, node, index, face), &parts, live.as_deref());
}

/// Sets a voice fan's picture and its description, for as many voices as its
/// cable has now, on the axis that a drag `held` (module-faces.md, The voice
/// fan).
fn fill_fan(
    values: &mut PanelValues,
    controller: &Controller,
    hierarchy: &Hierarchy,
    (id, node, index, face): (ModuleId, &kudelma_core::Node, usize, &kudelma_core::FaceSpec),
    held: Option<f32>,
) {
    let voices = crate::faces::fan::count(controller, id);
    let mut face_value = crate::faces::fan::value(node.descriptor, face, node, voices, held);
    // The live line is a live value, set apart: keep the one shown.
    if let (Some(kudelma_canvas::FacePicture::Fan(old)), kudelma_canvas::FacePicture::Fan(new)) = (
        values
            .get(id.0, index)
            .and_then(|v| v.face.as_ref())
            .map(|f| &f.picture),
        &mut face_value.picture,
    ) {
        new.live.clone_from(&old.live);
    }
    let parts = face_value.parts.clone();
    let value = WidgetValue {
        face: Some(face_value),
        ..WidgetValue::default()
    };
    let slot = hierarchy.slot_of_part(id);
    for tile in slot.map(|s| s.0).into_iter().chain([id.0]) {
        values.set(tile, index, value.clone());
    }
    let live = crate::faces::notes::live_params(controller, id, node);
    note_words(values, hierarchy, (id, node, index, face), &parts, live.as_deref());
}

/// Sets a note picture's or a voice fan's description: its sentences in `parts`, the first of
/// which is its name, and what the handle's setting is now at the `live`
/// parameters. The words are a live value.
fn note_words(
    values: &mut PanelValues,
    hierarchy: &Hierarchy,
    (id, node, index, face): (ModuleId, &kudelma_core::Node, usize, &kudelma_core::FaceSpec),
    parts: &[String],
    live: Option<&[f32]>,
) {
    let mut description: Vec<String> = parts.iter().skip(1).cloned().collect();
    description.extend(live.and_then(|live| match face.draws {
        kudelma_core::FaceDraw::Fan(draw) => crate::faces::fan::live_words(&draw, node, live),
        _ => crate::faces::notes::live_words(face, node, live),
    }));
    description.push(crate::faces::PRESS_S.to_string());
    let text = description.join(" ");
    let slot = hierarchy.slot_of_part(id);
    for tile in slot.map(|s| s.0).into_iter().chain([id.0]) {
        values.set_face_text(tile, index, text.clone());
    }
}

/// Brings a note picture's or a voice fan's description to the parameters `live`, for a live
/// frame on which an assignment moved one. Other faces are left alone.
pub(super) fn live_note_words(
    values: &mut PanelValues,
    hierarchy: &Hierarchy,
    (id, node, index, face): (ModuleId, &kudelma_core::Node, usize, &kudelma_core::FaceSpec),
    live: &[f32],
) {
    if !matches!(
        face.draws,
        kudelma_core::FaceDraw::Notes(_) | kudelma_core::FaceDraw::Fan(_)
    ) {
        return;
    }
    let kept = values.get(id.0, index).and_then(|v| v.face.as_ref());
    if let Some(parts) = kept.map(|kept| kept.parts.clone()) {
        note_words(values, hierarchy, (id, node, index, face), &parts, Some(live));
    }
}

/// A waveform face's cycle at the `live` parameter values: its table's wave
/// there, for a face that draws a table's waves, else the cycle the
/// parameters give, of `drawing` for a wave drawn by hand. Empty when it lies
/// on the set one.
fn wave_points(
    controller: &Controller,
    (id, node): (ModuleId, &Node),
    (draw, drawing): (kudelma_core::WaveformDraw, Option<&kudelma_core::Pattern>),
    live: &[f32],
) -> Vec<[f32; 2]> {
    match draw.stack {
        Some(stack) => crate::faces::wave::stack::live_points(controller, (id, node), &stack, live),
        None => crate::faces::wave::live_points(draw, node, live, drawing),
    }
}

/// The modulated curve of a face drawn with a dashed one, at the live
/// parameters `live`: a contour's, a transfer face's, a waveform's, a taps
/// face's tail, a split face's sum, a slopes face's playing line, a sweep's
/// path, and a split picture's line; and where a note picture's or a voice
/// fan's handle would stand, a fan's on the axis that goes `side` to each
/// side ([`fan_side`]). `None` for every other face. A wave drawn by hand
/// follows `newest`, a stroke the engine does not have yet.
pub(super) fn modulated(
    face: &kudelma_core::FaceSpec,
    (id, node): (ModuleId, &Node),
    (controller, newest): (&Controller, crate::data_widgets::Newest<'_>),
    live: &[f32],
    side: Option<f32>,
) -> Option<Vec<[f32; 2]>> {
    let set = &node.params;
    Some(match face.draws {
        kudelma_core::FaceDraw::Contour(draw) => crate::faces::contour::live_points(draw, set, live),
        kudelma_core::FaceDraw::Transfer(draw) => crate::faces::transfer::live_points(draw, set, live),
        kudelma_core::FaceDraw::Waveform(draw) => {
            let drawing =
                crate::faces::wave::drawing(&draw, node, crate::data_widgets::drawn_of(newest, id, &draw, node));
            wave_points(controller, (id, node), (draw, drawing.as_deref()), live)
        }
        kudelma_core::FaceDraw::Notes(draw) => {
            let around = crate::faces::notes::Around::now(controller, tempo_now(controller));
            crate::faces::notes::live_points(&draw, node, live, &around)
        }
        kudelma_core::FaceDraw::Fan(draw) => crate::faces::fan::live_points(&draw, node, live, side?),
        kudelma_core::FaceDraw::Splits(_) => crate::faces::splits::live_points(node.descriptor, face, set, live),
        kudelma_core::FaceDraw::Split(draw) => crate::faces::split::live_points(node.descriptor, draw, set, live),
        kudelma_core::FaceDraw::Slopes(draw) => crate::faces::slopes::live_points(node.descriptor, draw, set, live),
        kudelma_core::FaceDraw::Sweep(draw) => crate::faces::sweep::live_points(draw, set, live),
        kudelma_core::FaceDraw::Taps { .. } => {
            let rate = controller.config().sample_rate;
            crate::faces::taps::live_points(face, (set, live), (tempo_now(controller), rate))
        }
        kudelma_core::FaceDraw::StateSpace(draw) => return crate::faces::state_space::live_points(draw, set, live),
        _ => return None,
    })
}

/// How far the axis of the voice fan shown as face `index` of module `id`
/// goes to each side now, or `None` for another face.
pub(super) fn fan_side(values: &PanelValues, id: ModuleId, index: usize) -> Option<f32> {
    match &values.get(id.0, index)?.face.as_ref()?.picture {
        kudelma_canvas::FacePicture::Fan(picture) => Some(picture.side),
        _ => None,
    }
}

/// Sets the dashed curve of face `index` of module `id`, a contour's, a
/// transfer face's, or a waveform's: its shape as it moves now: `points`
/// turns the live parameters into the curve's points. No modulation leaves
/// no dashed curve. `as_live` sets it as a live value, as a frame's refresh
/// does (module-faces.md, The contour form, The level form, The Waveform
/// face).
pub(super) fn dashed_curve(
    values: &mut PanelValues,
    hierarchy: &Hierarchy,
    (id, node, index): (ModuleId, &Node, usize),
    (controller, reaches, source): (&Controller, &Reaches, &mut LiveSource<'_>),
    points: impl Fn(&[f32]) -> Vec<[f32; 2]>,
    as_live: bool,
) {
    let moved =
        (0..node.params.len()).filter(|&p| reaches.get(&(id, p)).is_some_and(|all| all.iter().any(|r| r.enabled)));
    let live = live_shape::live_params(controller, (id, node), moved, source)
        .map(|live| points(&live))
        .unwrap_or_default();
    set_contour_live_shape(values, hierarchy, (id, index), live, as_live);
}

/// Hands a taps face with a running edge, as the Reverb's, or a sweep, as
/// the Modulated Delay's, the place of its edge or its copies now, a live value the overlay draws, on its tile and on the slot that
/// holds it (reverb.md, The running edge). Other faces are left alone.
pub(super) fn set_running_edge(
    values: &mut PanelValues,
    hierarchy: &Hierarchy,
    (id, _, index, face): (ModuleId, &Node, usize, &kudelma_core::FaceSpec),
    readings: &crate::faces::FaceReadings,
) {
    let kudelma_core::FaceDraw::Taps { edge, sweep, .. } = face.draws else {
        return;
    };
    if edge.is_none() && sweep.is_none() {
        return;
    }
    let live = crate::faces::taps::live(id, index, face, readings);
    let slot = hierarchy.slot_of_part(id);
    for tile in slot.map(|s| s.0).into_iter().chain([id.0]) {
        values.set_taps_live(tile, index, live);
    }
}

/// Fills a notes face from what was read for it: the axis a drag holds, the
/// tempo, and the notes held for it, or else the notes the module plays now.
fn fill_notes_read(
    values: &mut PanelValues,
    controller: &Controller,
    hierarchy: &Hierarchy,
    (id, node, index, face): (ModuleId, &Node, usize, &'static kudelma_core::FaceSpec),
    readings: &crate::faces::FaceReadings,
) {
    let held = readings.held_axes.get(&(id.0, index)).copied();
    let tempo = readings.tempo.unwrap_or_else(|| tempo_now(controller));
    let ramped = readings.ramped_from.is_some();
    let playing = readings
        .held_notes
        .get(&(id.0, index))
        .cloned()
        .unwrap_or_else(|| crate::faces::notes::Playing::now(controller, id, face, !readings.reduced));
    let from = (id, node, index, face);
    fill_notes(values, controller, hierarchy, from, tempo, (held, ramped, playing));
}

/// Fills a slice or a stems face from the state its module published, as the
/// last step of the live frames holds it, or as it is now before the first
/// one (telemetry.md, Module read-outs).
fn fill_read_out(
    values: &mut PanelValues,
    (controller, hierarchy): (&Controller, &Hierarchy),
    (id, node, index, face): (ModuleId, &Node, usize, &kudelma_core::FaceSpec),
    readings: &crate::faces::FaceReadings,
) {
    use crate::faces::{slice, stems};
    let key = (id.0, index);
    let (graph, from) = ((controller, hierarchy), (id, node, index, face));
    if matches!(face.draws, kudelma_core::FaceDraw::Slice(_)) {
        let state = readings.slices.get(&key).copied();
        let state = state.unwrap_or_else(|| slice::state_now(controller, id));
        let held = readings.held_axes.get(&key).copied();
        fill_slice(values, graph, from, &state, held, readings.reduced);
    } else {
        let shown = readings.stems.get(&key).copied().unwrap_or_else(|| {
            let state = stems::state_now(controller, id);
            stems::StemsShown { state, said: state }
        });
        fill_stems(values, graph, from, &shown);
    }
}

/// Whether a face of the general fill draws its curve at the modulated
/// values too, dashed over the set one.
fn dashes_modulated(draws: &kudelma_core::FaceDraw) -> bool {
    use kudelma_core::FaceDraw;
    match draws {
        FaceDraw::StateSpace(draw) => draw.rule.is_some(),
        FaceDraw::Taps { .. } | FaceDraw::Slopes(_) => true,
        _ => false,
    }
}

/// Fills face `index` of module `id`, whatever its kind: the kinds with a
/// fill of their own take it, a contour, a transfer face, or a waveform
/// with its dashed modulated curve, and every other face the general fill
/// from its stored reading, then a running edge and a taps face's dashed
/// tail where it has them (module-faces.md, A face as a panel widget).
pub(super) fn fill_any_face(
    values: &mut PanelValues,
    (controller, hierarchy): (&Controller, &Hierarchy),
    shown: &ShownValues,
    (id, node, index, face): (ModuleId, &Node, usize, &'static kudelma_core::FaceSpec),
    (reduced, readings): (Option<&FaceRanges>, &crate::faces::FaceReadings),
    (reaches, source): (&Reaches, &mut LiveSource<'_>),
) {
    match face.draws {
        kudelma_core::FaceDraw::NumberLine {
            form: form @ kudelma_core::LineForm::Pitch(draw),
        } => {
            let now = crate::faces::number_line::inputs_now(controller, id, &form, readings);
            fill_pitch_line(values, controller, hierarchy, (id, node, index, face), &draw, &now);
            return;
        }
        kudelma_core::FaceDraw::NumberLine { form } => {
            fill_line(values, controller, hierarchy, (id, node, index, face), &form, readings);
            return;
        }
        kudelma_core::FaceDraw::PhaseRing { form } => {
            fill_ring(values, controller, hierarchy, (id, node, index, face), &form, readings);
            return;
        }
        kudelma_core::FaceDraw::Chain { .. } => {
            fill_chain(values, controller, hierarchy, (id, node, index, face));
            return;
        }
        kudelma_core::FaceDraw::Voices(_) | kudelma_core::FaceDraw::Parts(_) => {
            fill_voices(values, controller, hierarchy, (id, node, index, face), readings);
            return;
        }
        kudelma_core::FaceDraw::ChordKeys { .. } => {
            fill_chord_keys(values, controller, hierarchy, (id, node, index, face));
            return;
        }
        kudelma_core::FaceDraw::Body { .. } => {
            fill_body(
                values,
                (controller, hierarchy, reduced.is_some()),
                (id, node, index, face),
                readings,
                (reaches, &mut *source),
            );
            return;
        }
        kudelma_core::FaceDraw::Rows(draw) => {
            let from = (id, node, index, face);
            fill_rows(values, controller, hierarchy, from, (&draw, readings));
            return;
        }
        kudelma_core::FaceDraw::Slice(_) | kudelma_core::FaceDraw::Stems(_) => {
            fill_read_out(values, (controller, hierarchy), (id, node, index, face), readings);
            return;
        }
        kudelma_core::FaceDraw::Bar(_) => {
            fill_bar(values, hierarchy, (id, node, index, face), readings);
            return;
        }
        kudelma_core::FaceDraw::Lamps(_) | kudelma_core::FaceDraw::Fork(_) => {
            fill_lit(values, controller, hierarchy, (id, node, index, face), readings);
            return;
        }
        kudelma_core::FaceDraw::Transfer(draw) => {
            fill_transfer(values, hierarchy, (id, node, index, face), readings);
            let modulated = |live: &[f32]| crate::faces::transfer::live_points(draw, &node.params, live);
            let modulation = (controller, reaches, &mut *source);
            dashed_curve(values, hierarchy, (id, node, index), modulation, modulated, true);
            return;
        }
        kudelma_core::FaceDraw::Waveform(draw) => {
            fill_wave(values, controller, hierarchy, (id, node, index, face), readings);
            let newest = readings.newest_of(id, face, node.descriptor);
            let drawing = crate::faces::wave::drawing(&draw, node, newest);
            let modulated = |live: &[f32]| wave_points(controller, (id, node), (draw, drawing.as_deref()), live);
            let modulation = (controller, reaches, &mut *source);
            dashed_curve(values, hierarchy, (id, node, index), modulation, modulated, false);
            return;
        }
        kudelma_core::FaceDraw::Splits(_) => {
            fill_splits(values, hierarchy, (id, node, index, face));
            let points = |live: &[f32]| modulated(face, (id, node), (controller, None), live, None).unwrap_or_default();
            let modulation = (controller, reaches, &mut *source);
            dashed_curve(values, hierarchy, (id, node, index), modulation, points, false);
            return;
        }
        kudelma_core::FaceDraw::Sweep(draw) => {
            fill_sweep(values, controller, hierarchy, (id, node, index, face), (draw, readings));
            let modulated = |live: &[f32]| crate::faces::sweep::live_points(draw, &node.params, live);
            let modulation = (controller, reaches, &mut *source);
            dashed_curve(values, hierarchy, (id, node, index), modulation, modulated, true);
            return;
        }
        kudelma_core::FaceDraw::Split(draw) => {
            fill_split(values, controller, hierarchy, (id, node, index, face), readings);
            let modulated = |live: &[f32]| crate::faces::split::live_points(node.descriptor, draw, &node.params, live);
            let modulation = (controller, reaches, &mut *source);
            dashed_curve(values, hierarchy, (id, node, index), modulation, modulated, true);
            return;
        }
        kudelma_core::FaceDraw::Contour(draw) => {
            fill_contour(values, controller, hierarchy, (id, node, index, face), readings);
            let modulated = |live: &[f32]| crate::faces::contour::live_points(draw, &node.params, live);
            let modulation = (controller, reaches, &mut *source);
            dashed_curve(values, hierarchy, (id, node, index), modulation, modulated, false);
            return;
        }
        kudelma_core::FaceDraw::Notes(_) => {
            fill_notes_read(values, controller, hierarchy, (id, node, index, face), readings);
            let points = |live: &[f32]| modulated(face, (id, node), (controller, None), live, None).unwrap_or_default();
            let modulation = (controller, reaches, &mut *source);
            dashed_curve(values, hierarchy, (id, node, index), modulation, points, false);
            return;
        }
        kudelma_core::FaceDraw::Fan(_) => {
            let held = readings.held_axes.get(&(id.0, index)).copied();
            fill_fan(values, controller, hierarchy, (id, node, index, face), held);
            let side = fan_side(values, id, index);
            let points = |live: &[f32]| modulated(face, (id, node), (controller, None), live, side).unwrap_or_default();
            let modulation = (controller, reaches, &mut *source);
            dashed_curve(values, hierarchy, (id, node, index), modulation, points, false);
            return;
        }
        kudelma_core::FaceDraw::ResponseCurve { .. }
        | kudelma_core::FaceDraw::Measured { .. }
        | kudelma_core::FaceDraw::Taps { .. }
        | kudelma_core::FaceDraw::Slopes(_)
        | kudelma_core::FaceDraw::TimeTrace(_)
        | kudelma_core::FaceDraw::StateSpace(_) => {}
    }
    let reading = shown.get(&(id.0, index)).map(|(stored, _, _)| *stored);
    let tempo = readings.tempo.unwrap_or_else(|| tempo_now(controller));
    let spec = face;
    let face = (id, node, index, face);
    let read = (reading, tempo, readings.ramped_from);
    let motion = (reduced, readings.held_axes.get(&(id.0, index)).copied());
    fill_face(values, controller, hierarchy, face, read, motion);
    set_running_edge(values, hierarchy, face, readings);
    // A taps face's tail, or a map's rule, at the modulated values, dashed
    // over the set one, and a slopes face's line for the choice that plays.
    if dashes_modulated(&spec.draws) {
        // A wave drawn by hand has returned above, so there is no stroke here.
        let modulated = |live: &[f32]| modulated(spec, (id, node), (controller, None), live, None).unwrap_or_default();
        let modulation = (controller, reaches, source);
        dashed_curve(values, hierarchy, (id, node, index), modulation, modulated, false);
    }
}
