//! The patch each case of a sheet opens: the module set up as the case says,
//! with an LFO on what it modulates, quieter where it asks.

use super::*;

/// The module with a case's values, tempo, and assignment.
pub(super) fn with_case(module: &'static ModuleDescriptor, case: &cases::Case) -> Result<Patch, String> {
    let unknown = |what: &str| format!("{}: case \"{}\": {what}", module.id, case.label);
    let mut values = Vec::new();
    for &(name, set) in case.values {
        let index = module
            .param_index(name)
            .ok_or_else(|| unknown(&format!("no parameter {name}")))?;
        let spec = &module.params[index];
        let value = match set {
            cases::Set::Number(value) if (spec.min..=spec.max).contains(&value) => value,
            cases::Set::Number(value) => return Err(unknown(&format!("{name} {value} is out of range"))),
            cases::Set::Choice(word) => choices(spec)
                .find(|&value| param::format(spec, value) == word)
                .ok_or_else(|| unknown(&format!("{name} has no choice {word}")))?,
        };
        values.push((index, value));
    }
    let mut patch = if case.driven {
        let mut patch = module_view::driven(module);
        let own = patch
            .modules
            .iter_mut()
            .find(|m| m.id == module_view::MODULE)
            .ok_or_else(|| unknown("no module in its driven patch"))?;
        for &(index, value) in &values {
            let spec = &module.params[index];
            own.params.insert(spec.name.to_owned(), spec.saved(value));
        }
        if let Some(db) = case.level_db {
            quieter(&mut patch, module, db).ok_or_else(|| unknown("no audio input to play quieter"))?;
        }
        patch
    } else {
        with_values(module, &values)
    };
    if let Some(tempo) = case.tempo {
        let transport = patch
            .modules
            .iter_mut()
            .find(|m| m.kind == transport::TRANSPORT.kind())
            .ok_or_else(|| unknown("no Transport to set the tempo on"))?;
        transport
            .params
            .insert(crate::TRANSPORT_TEMPO.name().to_owned(), tempo.into());
    }
    if let Some(target) = case.assigned {
        module
            .param_index(target)
            .ok_or_else(|| unknown(&format!("no parameter {target}")))?;
        with_lfo(module, &mut patch, [target]);
    }
    // Companions sit far off, in no cell, with ids no other module of the
    // patch takes.
    for (at, companion) in (100..).zip(case.companions) {
        let id = if companion.first { 0 } else { at };
        let mut module = kudelma_patch::PatchModule::new(id, companion.module.kind());
        module.position = Some((
            module_view::sources::FAR,
            f32::from(u16::try_from(at).unwrap_or(0)) * 200.0,
        ));
        patch.modules.push(module);
    }
    if let Some((input, value)) = case.held {
        module
            .inputs
            .iter()
            .find(|port| port.name == input)
            .ok_or_else(|| unknown(&format!("no input {input}")))?;
        module_view::sources::hold(&mut patch, input, value);
    }
    if let Some((input, peaks)) = case.playing {
        module
            .input_index(input)
            .ok_or_else(|| unknown(&format!("no input {input}")))?;
        module_view::sources::play(&mut patch, input, peaks);
    }
    if let Some(input) = case.swept {
        module
            .inputs
            .iter()
            .find(|port| port.name == input)
            .ok_or_else(|| unknown(&format!("no input {input}")))?;
        with_lfo(module, &mut patch, []);
        patch.cables.push(PatchCable {
            from: (sources::FIRST, output!(LFO, "out").name().to_owned()),
            to: (MODULE, input.to_owned()),
        });
    }
    if let Some(voices) = case.voices {
        extras::voices(&mut patch, module, voices);
    }
    if case.in_major {
        extras::c_major(&mut patch);
    }
    if let Some(shape) = case.chord {
        extras::chord(&mut patch, shape);
    }
    Ok(patch)
}

/// Where a face's handle is, in world coordinates, as it is drawn at the
/// Full step; `None` when the widget is no face or the handle is not on it.
pub(super) fn handle_point(app: &App, widget: usize, handle: usize) -> Option<Point> {
    let module = app.session.scene.module(MODULE)?;
    let face = module.panel.widgets.get(widget)?.face()?;
    let bounds = module.widget_bounds(widget)?;
    let place = *app
        .session
        .values
        .get(MODULE, widget)?
        .face
        .as_ref()?
        .handles
        .get(handle)?;
    Some(FaceLayout::new(bounds, face).handle_centre(place))
}

/// A place in face `widget`'s picture on none of its handles: the corner of its
/// area that is furthest from the nearest one.
pub(super) fn clear_point(app: &App, widget: usize) -> Option<Point> {
    let module = app.session.scene.module(MODULE)?;
    let face = module.panel.widgets.get(widget)?.face()?;
    let layout = FaceLayout::new(module.widget_bounds(widget)?, face);
    let value = app.session.values.get(MODULE, widget)?.face.as_ref()?;
    let inside = layout.area.expand(-crate::canvas::canvas_style().faces.handle.gap);
    let corners = [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)]
        .map(|(x, y)| Point::new(inside.x + inside.width * x, inside.y + inside.height * y));
    let away = |corner: &Point| {
        let handles = value.handles.iter().filter(|place| place.shown);
        handles
            .map(|&place| layout.handle_centre(place).distance(*corner))
            .fold(f32::MAX, f32::min)
    };
    corners.into_iter().max_by(|a, b| away(a).total_cmp(&away(b)))
}

/// The module with an LFO on every parameter whose control takes modulation
/// ([`kudelma_core::control_takes_modulation`]). `None` when no control does.
pub(super) fn modulated(module: &'static ModuleDescriptor) -> Option<Patch> {
    let targets: BTreeSet<&'static str> = module
        .params
        .iter()
        .filter(|spec| {
            module
                .panel
                .widgets
                .iter()
                .any(|widget| widget.binds(spec.name) && kudelma_core::control_takes_modulation(&widget.kind, spec))
        })
        .map(|spec| spec.name)
        .collect();
    if targets.is_empty() {
        return None;
    }
    let mut patch = module_view::hollow(module);
    with_lfo(module, &mut patch, targets);
    Some(patch)
}

/// Puts an Amplifier at `db` between a driven patch's source and the first
/// audio input of `module`, so its sound comes in below full scale. `None`
/// when no cable reaches that input.
fn quieter(patch: &mut Patch, module: &ModuleDescriptor, db: f32) -> Option<()> {
    let input = module
        .inputs
        .iter()
        .find(|port| port.signal == kudelma_core::SignalType::Audio)?;
    let cable = patch
        .cables
        .iter_mut()
        .find(|cable| cable.to == (module_view::MODULE, input.name.to_owned()))?;
    let id = patch.modules.iter().map(|m| m.id).max().unwrap_or(0) + 1;
    let from = std::mem::replace(&mut cable.from, (id, "out".to_owned()));
    let amp = &kudelma_modules::level::AMP;
    let mut amplifier = kudelma_patch::PatchModule::new(id, amp.kind());
    let gain = &amp.params[kudelma_core::param_index!(kudelma_modules::level::AMP, "gain")];
    amplifier
        .params
        .insert(gain.name.to_owned(), gain.saved(kudelma_dsp::decibels::db_to_gain(db)));
    amplifier.position = Some((module_view::sources::FAR, -200.0));
    patch.modules.push(amplifier);
    patch.cables.push(kudelma_patch::PatchCable {
        from,
        to: (id, "in".to_owned()),
    });
    Some(())
}

/// Adds an LFO far from `module`, assigned to each of these parameters of
/// it at the depth a dropped cable gives it, so a list's reaches its next
/// choice.
fn with_lfo<'a>(module: &ModuleDescriptor, patch: &mut Patch, targets: impl IntoIterator<Item = &'a str>) {
    // A driven patch has its sources from `FIRST` on, so the LFO then
    // takes the next free id.
    let ids = || patch.modules.iter().map(|m| m.id);
    let source = if ids().any(|id| id == sources::FIRST) {
        ids().max().unwrap_or(sources::FIRST) + 1
    } else {
        sources::FIRST
    };
    let mut lfo = PatchModule::new(source, LFO.kind());
    lfo.position = Some((-sources::FAR, sources::APART));
    patch.modules.push(lfo);
    patch.modulation.extend(targets.into_iter().map(|target| {
        PatchModulation {
            source: (source, output!(LFO, "out").name().to_owned()),
            target: (MODULE, target.to_owned()),
            depth: module
                .params
                .iter()
                .find(|spec| spec.name == target)
                .map_or(crate::modulation::DEFAULT_DEPTH, crate::modulation::default_depth),
            polarity: None,
            enabled: true,
        }
    }));
}
