use super::*;

/// Builds a descriptor's panel at its declared parameter defaults.
fn panel_view(d: &ModuleDescriptor) -> PanelView {
    super::panel_view(d, &d.params.iter().map(|param| param.default).collect::<Vec<_>>())
}

/// Every combination of the values of the parameters that some `shown_when`
/// names, each with the other parameters at their defaults: 6 × 2 for the
/// Delay, its mode and its time mode.
fn mode_values(d: &ModuleDescriptor) -> Vec<Vec<f32>> {
    let named = d
        .params
        .iter()
        .filter_map(|p| p.options.shown_when)
        .chain(d.panel.widgets.iter().filter_map(|w| w.shown_when))
        .filter_map(|when| d.param_index(when.param));
    let mut modes: Vec<usize> = named.collect();
    modes.sort_unstable();
    modes.dedup();
    let mut all = vec![d.params.iter().map(|p| p.default).collect::<Vec<f32>>()];
    for mode in modes {
        let (min, max) = (d.params[mode].min, d.params[mode].max);
        all = all
            .into_iter()
            .flat_map(|values| {
                (0..=(max - min).round() as u32).map(move |step| {
                    let mut values = values.clone();
                    values[mode] = min + step as f32;
                    values
                })
            })
            .collect();
    }
    all
}

/// For every combination of mode values, no two widgets the panel shows
/// overlap: a shared place holds one widget at a time (panels.md, A shared
/// place), and closing up never pushes one onto another.
#[test]
fn no_two_shown_widgets_overlap_for_any_mode_values() {
    let mut problems = Vec::new();
    let mut combinations = 0;
    for d in loom_modules::registry().iter() {
        for values in mode_values(d) {
            combinations += 1;
            let panel = panel_for(d, &values);
            let shown: Vec<&WidgetView> = panel.widgets.iter().filter(|w| !w.hidden).collect();
            for (i, a) in shown.iter().enumerate() {
                let (aw, ah) = a.size();
                for b in &shown[..i] {
                    let (bw, bh) = b.size();
                    let apart = a.x >= b.x + bw || b.x >= a.x + aw || a.y >= b.y + bh || b.y >= a.y + ah;
                    if !apart {
                        problems.push(format!("{} at {values:?}: {} overlaps {}", d.id, a.label, b.label));
                    }
                }
                if a.x + aw > panel.width || a.y + ah > panel.height {
                    problems.push(format!("{} at {values:?}: {} is outside", d.id, a.label));
                }
            }
        }
    }
    assert!(problems.is_empty(), "{problems:#?}");
    assert!(combinations > loom_modules::registry().iter().count(), "{combinations}");
}

/// Stereo cable widths appear on both ports and clear after disconnection.
#[test]
fn stereo_cable_hover_follows_the_compile_report() {
    let mut parts = loom_core::create_engine(loom_modules::registry(), loom_core::EngineConfig::default());
    let c = &mut parts.controller;
    let join = c.add_module("loom.mix.join").unwrap();
    let out = c.add_module("loom.io.audio-out").unwrap();
    c.connect_named(join, "out", out, "in").unwrap();
    c.commit().unwrap();
    let scene = build_flat(c, &BTreeMap::new(), &BTreeMap::new());
    assert_eq!(scene.cables()[0].width, loom_canvas::CableWidth::Stereo);
    assert!(
        scene.module(join.0).unwrap().outputs[0]
            .hover
            .description
            .contains("Stereo")
    );
    assert!(
        scene.module(out.0).unwrap().inputs[0]
            .hover
            .description
            .contains("Stereo")
    );
    let input = c.input_ref(out, "in").unwrap();
    c.disconnect(input).unwrap();
    c.commit().unwrap();
    let scene = build_flat(c, &BTreeMap::new(), &BTreeMap::new());
    assert!(
        !scene.module(out.0).unwrap().inputs[0]
            .hover
            .description
            .contains("Stereo")
    );
}

/// A voice bundle uses its compiled stroke and the inspector names its exact width.
#[test]
fn bundle_cable_and_inspector_use_compiled_voice_width() {
    let mut ui = crate::ui_test::Ui::open("polysynth.ron");
    let graph = ui.app().session.controller.graph();
    let (note, _) = graph
        .nodes()
        .find(|(_, node)| node.descriptor.id == "loom.io.midi-note")
        .unwrap();
    assert!(
        ui.app()
            .session
            .scene
            .cables()
            .iter()
            .any(|wire| wire.from.0 == note.0 && wire.width == loom_canvas::CableWidth::Bundle)
    );
    ui.send(crate::Message::Canvas(loom_canvas::CanvasEvent::Select(vec![note.0])));
    let crate::inspector::Inspector::Module(model) = ui.app().inspector_model() else {
        panic!("note inspector")
    };
    assert!(
        model
            .ports
            .iter()
            .any(|port| port.direction == "Output" && port.details.ends_with("8 voices"))
    );
}

/// A parameter for test descriptors.
const fn param(name: &'static str, min: f32, max: f32, default: f32, unit: &'static str) -> loom_core::ParamSpec {
    loom_core::ParamSpec {
        name,
        label: name,
        description: "A test parameter.",
        min,
        max,
        default,
        unit,
        options: loom_core::ParamOptions::DEFAULT,
    }
}

const CUTOFF: ParamSpec = param("cutoff", 20.0, 20_000.0, 1_000.0, "Hz").logarithmic();

/// A modulated knob carries the engine's live value while an
/// assignment is on, and none when every assignment is off.
#[test]
fn modulated_knobs_carry_the_live_value() {
    let mut parts = loom_core::create_engine(loom_modules::registry(), loom_core::EngineConfig::default());
    let controller = &mut parts.controller;
    let source = controller.add_module("loom.math.constant").unwrap();
    controller.set_param_named(source, "value", 0.5).unwrap();
    let filter = controller.add_module("loom.filter.multimode").unwrap();
    let id = controller
        .add_assignment_named(source, "out", filter, "cutoff", 0.2)
        .unwrap();
    let cutoff = controller.graph().node(filter).unwrap().descriptor;
    let knob = cutoff.panel.widgets.iter().position(|w| w.binds("cutoff")).unwrap();
    controller.commit().unwrap();
    let (mut left, mut right) = ([0.0; 64], [0.0; 64]);
    parts.engine.process(&mut left, &mut right);

    let mut values = PanelValues::new();
    update_panel_values(&mut values, &parts.controller, &Hierarchy::flat(), &BTreeMap::new());
    let live = values.get(filter.0, knob).unwrap().live.expect("a live value");
    assert_eq!(Some(live), parts.controller.modulated(filter, 0));
    // The resonance knob is not modulated.
    let other = 1 - knob;
    assert_eq!(values.get(filter.0, other).unwrap().live, None);

    parts.controller.set_assignment_enabled(id, false).unwrap();
    update_panel_values(&mut values, &parts.controller, &Hierarchy::flat(), &BTreeMap::new());
    assert_eq!(values.get(filter.0, knob).unwrap().live, None);
}

/// The frame refresh changes only the live dot, and only when it moved,
/// so a still value keeps the panel generation.
#[test]
fn the_frame_refresh_touches_only_live_dots() {
    let mut parts = loom_core::create_engine(loom_modules::registry(), loom_core::EngineConfig::default());
    let controller = &mut parts.controller;
    let source = controller.add_module("loom.math.constant").unwrap();
    let filter = controller.add_module("loom.filter.multimode").unwrap();
    controller
        .add_assignment_named(source, "out", filter, "cutoff", 0.2)
        .unwrap();
    let d = controller.graph().node(filter).unwrap().descriptor;
    let knob = d.panel.widgets.iter().position(|w| w.binds("cutoff")).unwrap();
    controller.commit().unwrap();

    let mut values = PanelValues::new();
    update_panel_values(&mut values, &parts.controller, &Hierarchy::flat(), &BTreeMap::new());
    assert_eq!(values.get(filter.0, knob).unwrap().live, None, "not swapped in yet");
    let (mut left, mut right) = ([0.0; 64], [0.0; 64]);
    parts.engine.process(&mut left, &mut right);
    let before = values.get(filter.0, knob).unwrap().clone();
    update_live_values(
        &mut values,
        &parts.controller,
        &Hierarchy::flat(),
        LiveScope::All,
        &mut LiveSource::Now,
    );
    let after = values.get(filter.0, knob).unwrap().clone();
    assert!(after.live.is_some());
    assert_eq!(WidgetValue { live: None, ..after }, before, "only the dot changed");
    let generation = values.generation();
    update_live_values(
        &mut values,
        &parts.controller,
        &Hierarchy::flat(),
        LiveScope::All,
        &mut LiveSource::Now,
    );
    assert_eq!(values.generation(), generation, "a still value changes nothing");
}

/// Dragging an assignment that is off shows only its arc, but the knob
/// keeps its live dot while another assignment is on.
#[test]
fn dragging_an_off_assignment_keeps_the_live_dot() {
    let mut parts = loom_core::create_engine(loom_modules::registry(), loom_core::EngineConfig::default());
    let controller = &mut parts.controller;
    let source = controller.add_module("loom.math.constant").unwrap();
    let filter = controller.add_module("loom.filter.multimode").unwrap();
    controller
        .add_assignment_named(source, "out", filter, "cutoff", 0.2)
        .unwrap();
    let off = controller
        .add_assignment_named(filter, "low_pass", filter, "cutoff", 0.1)
        .unwrap();
    controller.set_assignment_enabled(off, false).unwrap();
    let d = controller.graph().node(filter).unwrap().descriptor;
    let knob = d.panel.widgets.iter().position(|w| w.binds("cutoff")).unwrap();
    controller.commit().unwrap();
    let (mut left, mut right) = ([0.0; 64], [0.0; 64]);
    parts.engine.process(&mut left, &mut right);

    let mut values = PanelValues::new();
    update_panel_values_dragging(
        &mut values,
        &parts.controller,
        &Hierarchy::flat(),
        &BTreeMap::new(),
        &TextValues::new(),
        &ClipHolds::default(),
        Some(off),
        None,
        &crate::faces::FaceReadings::default(),
        &mut LiveSource::Now,
    );
    let value = values.get(filter.0, knob).unwrap();
    assert!(value.live.is_some());
    assert_eq!(
        value.modulation,
        loom_canvas::ModulationMark::Ring,
        "only the off one's arc"
    );
}

#[test]
fn halfway_up_the_cutoff_knob_is_632_hz() {
    let value = control_value(WidgetKind::Knob, &CUTOFF, 0.5, &[]);
    assert!((value - 632.46).abs() < 0.1, "{value}");
    let back = control_position(WidgetKind::Knob, &CUTOFF, value);
    assert!((back - 0.5).abs() < 1e-4);
}

/// A button shows its latch in toggle mode and its hold in momentary
/// mode, so a latched `on` does not show as a hold (clock.md, Button
/// details).
#[test]
fn a_button_shows_the_parameter_its_mode_chooses() {
    use loom_core::{EngineConfig, create_engine};

    let parts = create_engine(loom_modules::registry(), EngineConfig::default());
    let mut controller = parts.controller;
    let id = controller.add_module("loom.control.button").unwrap();
    controller.set_param_named(id, "on", 1.0).unwrap();
    let flat = loom_patch::Hierarchy::flat();
    let index = crate::surface::control_target(
        controller.graph(),
        &flat,
        id.0,
        crate::surface::WidgetIndex(0),
        loom_canvas::ControlPart::Main,
    )
    .unwrap()
    .index;
    assert_eq!(controller.graph().node(id).unwrap().descriptor.params[index].name, "on");
    controller.set_param_named(id, "mode", 1.0).unwrap();
    let target = crate::surface::control_target(
        controller.graph(),
        &flat,
        id.0,
        crate::surface::WidgetIndex(0),
        loom_canvas::ControlPart::Main,
    )
    .unwrap();
    let (index, spec) = (target.index, target.spec);
    assert_eq!(spec.name, "hold");
    let node = controller.graph().node(id).unwrap();
    // The latch is kept, and the hold is released.
    assert_eq!(node.params[node.descriptor.param_index("on").unwrap()], 1.0);
    assert_eq!(node.params[index], 0.0);
}

/// The tile of a built-in module at its default settings, at the origin.
fn tile_of(d: &'static loom_core::ModuleDescriptor, values: &[f32]) -> ModuleView {
    ModuleView {
        size: None,
        unknown: false,
        voices: 1,
        id: 0,
        title: d.name.to_string(),
        hover: loom_canvas::HoverText::default(),
        icon: Some(d.family.icon()),
        position: Point::ORIGIN,
        inputs: d
            .inputs
            .iter()
            .map(|spec| port_view(spec, loom_core::Width::MONO))
            .collect(),
        outputs: d
            .outputs
            .iter()
            .map(|spec| port_view(spec, loom_core::Width::MONO))
            .collect(),
        panel: panel_for(d, values),
    }
}

/// Every built-in module's parameter values at their defaults, and again at
/// eight voices where it has a voice count, which changes its choices.
fn default_and_eight_voices(d: &loom_core::ModuleDescriptor) -> Vec<Vec<f32>> {
    let defaults: Vec<f32> = d.params.iter().map(|p| p.default).collect();
    match d.param_index("voices") {
        Some(voices) => {
            let mut eight = defaults.clone();
            eight[voices] = 8.0;
            vec![defaults, eight]
        }
        None => vec![defaults],
    }
}

/// Every option of the radio buttons and the segmented control that a panel
/// can show draws whole on its tile. `test.panel` holds one of each: no
/// built-in module does (#394; panels.md, Panel layout, principle 6).
#[test]
fn no_radio_or_segmented_option_is_cut() {
    let d = &loom_modules::test_modules::PANEL;
    let values: Vec<f32> = d.params.iter().map(|p| p.default).collect();
    let mut checked = 0;
    loom_canvas::for_each_tile_text(&tile_of(d, &values), &loom_style::DARK, |item| {
        if matches!(item.kind, loom_canvas::TextKind::Option(..)) {
            checked += 1;
            assert!(!item.content.ends_with('…'), "{} is cut", item.content);
        }
    });
    assert_eq!(checked, 6, "three options each");
}

/// Every built-in select list's choices fit its closed box, so the current
/// choice is never cut (panels.md, Panel layout, principle 8). The room and
/// the size are the ones the tile draws the choice with. Each select is
/// checked in every combination of mode values that shows it, so one shown
/// only in another mode, such as the Delay's Interval, is checked too.
#[test]
fn every_select_choice_fits_its_box() {
    let mut checked = 0;
    let mut interval = false;
    for (d, values) in loom_modules::registry()
        .iter()
        .flat_map(|d| mode_values(d).into_iter().map(move |values| (d, values)))
    {
        let tile = tile_of(d, &values);
        for (index, w) in d.panel.widgets.iter().enumerate() {
            if w.kind != WidgetKind::Select || tile.panel.widgets[index].hidden {
                continue;
            }
            let param = &d.params[d.param_index(w.bind()).unwrap()];
            let mut drawn = None;
            loom_canvas::for_each_tile_text(&tile, &loom_style::DARK, |item| {
                if item.kind == loom_canvas::TextKind::Value(index) {
                    drawn = Some((item.width, item.size));
                }
            });
            let (room, size) = drawn.unwrap_or_else(|| panic!("{}.{}: no value text", d.id, w.bind()));
            interval |= (d.id, w.bind()) == ("loom.fx.delay", "interval");
            for choice in param.options.choices {
                checked += 1;
                let shown = loom_canvas::fit_label(choice, room, size);
                assert_eq!(shown, *choice, "{}: `{choice}` is cut in its select box", d.id);
            }
        }
    }
    assert!(checked > 60, "{checked} choices");
    assert!(interval, "the Delay's Interval was checked in Shimmer");
}

/// How far a line's letters reach above the middle of the line, below it
/// with letters such as p, and below it without, as a share of the text
/// size. Measured from drawn text on macOS ("Equal power" at 400%), rounded
/// outward.
const LETTERS: (f32, f32, f32) = (0.33, 0.57, 0.42);

/// The keyboard focus ring of a list, a number, or a knob covers no letter
/// of the control's own words, and none of a list or a number near it, on
/// every built-in panel, at one voice and at eight, at 100% and at 200%
/// (panels.md, Acceptance criteria: panel layout). The ring may cover a
/// box's outline. It covers no letter of another control's caption. The text
/// in a list's or a number's box
/// stays inside the box's edge.
#[test]
fn no_focus_ring_covers_a_letter() {
    let style = &loom_style::DARK;
    let mut rings = 0;
    let mut boxed_values = 0;
    for d in loom_modules::registry().iter() {
        for values in default_and_eight_voices(d) {
            let tile = tile_of(d, &values);
            let mut letters = Vec::new();
            loom_canvas::for_each_tile_text(&tile, style, |item| {
                let of = match item.kind {
                    loom_canvas::TextKind::Value(of) | loom_canvas::TextKind::Caption(of) => of,
                    _ => return,
                };
                let line = item.bounds();
                // A list's choice can be any of its names.
                let width = match &tile.panel.widgets[of].kind {
                    loom_canvas::WidgetViewKind::Select { .. } | loom_canvas::WidgetViewKind::Number { .. }
                        if matches!(item.kind, loom_canvas::TextKind::Value(_)) =>
                    {
                        item.width
                    }
                    _ => line.width,
                };
                let x = match item.align {
                    loom_ui::paint::Align::Left => item.anchor.x,
                    loom_ui::paint::Align::Center => item.anchor.x - width * 0.5,
                    loom_ui::paint::Align::Right => item.anchor.x - width,
                };
                let top = item.anchor.y - LETTERS.0 * item.size;
                // A value can be any text; a caption is the one it shows.
                let low = matches!(item.kind, loom_canvas::TextKind::Value(_))
                    || item.content.contains(['g', 'j', 'p', 'q', 'y', 'Q']);
                let height = (LETTERS.0 + if low { LETTERS.1 } else { LETTERS.2 }) * item.size;
                letters.push((
                    of,
                    matches!(item.kind, loom_canvas::TextKind::Value(_)),
                    item.content.to_string(),
                    loom_ui_core::Rect::new(Point::new(x, top), loom_ui_core::Size::new(width, height)),
                ));
            });
            for (of, value, text, letter) in &letters {
                let kind = &tile.panel.widgets[*of].kind;
                if !value
                    || !matches!(
                        kind,
                        loom_canvas::WidgetViewKind::Select { .. } | loom_canvas::WidgetViewKind::Number { .. }
                    )
                {
                    continue;
                }
                let (ring, _) = loom_canvas::focus_ring(kind, tile.widget_bounds(*of).unwrap(), style);
                let controls = &style.canvas.controls;
                let inside = ring.expand(-(controls.focus_box.gap + controls.body_edge));
                boxed_values += 1;
                assert!(
                    letter.x >= inside.x
                        && letter.y >= inside.y
                        && letter.x + letter.width <= inside.x + inside.width
                        && letter.y + letter.height <= inside.y + inside.height,
                    "{}: `{text}` {letter:?} reaches the edge of its box, which leaves {inside:?}",
                    d.id
                );
            }
            for (index, widget) in tile.panel.widgets.iter().enumerate() {
                use loom_canvas::WidgetViewKind as K;
                if widget.hidden || !matches!(widget.kind, K::Select { .. } | K::Number { .. } | K::Knob { .. }) {
                    continue;
                }
                let Some(cell) = tile.widget_bounds(index) else {
                    continue;
                };
                let (ring, radius) = loom_canvas::focus_ring(&widget.kind, cell, style);
                rings += 1;
                for zoom in [1.0, 2.0] {
                    let width = style.chrome.focus.width / zoom;
                    for (_, _, text, letter) in &letters {
                        assert!(
                            !band_meets(ring, radius, width, *letter),
                            "{} at {zoom}x: the ring of `{}` {ring:?} covers `{text}` {letter:?}",
                            d.id,
                            widget.label
                        );
                    }
                }
            }
        }
    }
    assert!(rings > 100, "{rings} rings");
    assert!(boxed_values > 40, "{boxed_values} values in boxes");
}

/// True when the band a ring draws, `width` inward from a rounded rectangle,
/// meets `letters`, read at points a quarter of a unit apart.
fn band_meets(ring: loom_ui_core::Rect, radius: f32, width: f32, letters: loom_ui_core::Rect) -> bool {
    let outside = |x: f32, y: f32| {
        let dx = (x - ring.center_x()).abs() - (ring.width * 0.5 - radius);
        let dy = (y - ring.center_y()).abs() - (ring.height * 0.5 - radius);
        dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - radius
    };
    let steps = |length: f32| (length * 4.0).ceil() as usize;
    (0..=steps(letters.height)).any(|row| {
        let y = (letters.y + row as f32 * 0.25).min(letters.y + letters.height);
        (0..=steps(letters.width)).any(|column| {
            let x = (letters.x + column as f32 * 0.25).min(letters.x + letters.width);
            let d = outside(x, y);
            d < 0.0 && d > -width
        })
    })
}

/// The ring of a list and of a number stays inside its own cell, so it
/// covers no neighbour and not the edge of a selected tile, whose white edge
/// is 2 px inside the tile (ui-layer.md, section 6, rule 15).
#[test]
fn a_box_ring_stays_in_its_cell_and_off_the_tiles_edge() {
    use loom_canvas::WidgetViewKind as K;
    let style = &loom_style::DARK;
    for d in loom_modules::registry().iter() {
        for values in default_and_eight_voices(d) {
            let tile = tile_of(d, &values);
            for (index, widget) in tile.panel.widgets.iter().enumerate() {
                if widget.hidden || !matches!(widget.kind, K::Select { .. } | K::Number { .. }) {
                    continue;
                }
                let Some(cell) = tile.widget_bounds(index) else {
                    continue;
                };
                let (ring, _) = loom_canvas::focus_ring(&widget.kind, cell, style);
                let inside = |outer: loom_ui_core::Rect| {
                    ring.x >= outer.x
                        && ring.y >= outer.y
                        && ring.x + ring.width <= outer.x + outer.width
                        && ring.y + ring.height <= outer.y + outer.height
                };
                assert!(inside(cell), "{} {}: {ring:?} in {cell:?}", d.id, widget.label);
                assert!(
                    inside(tile.bounds().expand(-2.0)),
                    "{} {}: {ring:?} off the tile's edge",
                    d.id,
                    widget.label
                );
            }
        }
    }
}

/// The controls whose longest values are cut in their caption's place while
/// they have the focus: a Clock note length's dotted and triplet names, which
/// Gate Shaper's two note knobs, Note Repeat's note knob, and Repeater's note
/// knob share. The value field and the inspector show them whole. An octave is
/// a whole number, so its value fits.
const VALUES_CUT: [(&str, &str); 5] = [
    ("loom.clock.clock", "note"),
    ("loom.gate.repeater", "note"),
    ("loom.gate.shaper", "delay_note"),
    ("loom.gate.shaper", "note"),
    ("loom.note.repeat", "note"),
];

/// Every built-in module's parameter values at their defaults, and again at
/// each choice of every parameter that decides what its panel shows
/// (ADR-0030), so that each control is shown in one of them.
fn default_and_every_mode(d: &loom_core::ModuleDescriptor) -> Vec<Vec<f32>> {
    let defaults: Vec<f32> = d.params.iter().map(|p| p.default).collect();
    let of_params = d.params.iter().filter_map(|p| p.options.shown_when);
    let of_widgets = d.panel.widgets.iter().filter_map(|w| w.shown_when);
    let mut modes: Vec<usize> = of_params
        .chain(of_widgets)
        .map(|when| d.param_index(when.param).expect("a parameter"))
        .collect();
    modes.sort_unstable();
    modes.dedup();
    let mut all = vec![defaults.clone()];
    for mode in modes {
        let spec = &d.params[mode];
        for choice in spec.min as u32..=spec.max as u32 {
            let mut values = defaults.clone();
            values[mode] = choice as f32;
            all.push(values);
        }
    }
    all
}

/// A focused control shows its value in its caption's place, and every
/// value it can have shows whole there and meets no other caption, in every
/// mode of every built-in panel, but those [`VALUES_CUT`] names: no level is
/// cut (panels.md, Panel layout, principle 8).
#[test]
fn a_focused_value_shows_whole() {
    let mut cut = std::collections::BTreeSet::new();
    let mut checked = 0;
    let mut shown = std::collections::BTreeSet::new();
    for d in loom_modules::ALL {
        for values in default_and_every_mode(d) {
            let tile = tile_of(d, &values);
            let captions = captions_of(&tile);
            for caption in &captions {
                let widget = &tile.panel.widgets[caption.widget];
                if !widget.is_control() || !widget.value_replaces_caption() {
                    continue;
                }
                let Some(param) = d.control_param(&d.panel.widgets[caption.widget], &values) else {
                    continue;
                };
                shown.insert((d.id, d.params[param].name));
                // A value that reads in dB by a choice is tried in every
                // choice's span, as the widest text is measured.
                let spec = d.spec_at(param, &values).expect("a control's parameter");
                for spec in spec.each_db_span() {
                    checked += check_values(d, &tile, caption.widget, &spec, &captions, &mut cut);
                }
            }
        }
    }
    assert!(checked > 10_000, "{checked} values");
    // A control hidden at the defaults, and a level.
    assert!(shown.contains(&("loom.fx.dynamics", "range")), "{shown:?}");
    assert_eq!(cut, VALUES_CUT.into_iter().collect(), "controls whose values are cut");
}

/// One caption of a tile: its widget and where its line stands.
struct Caption {
    /// The widget it names.
    widget: usize,
    /// Its line.
    line: loom_ui_core::Rect,
}

/// Every caption of a tile.
fn captions_of(tile: &ModuleView) -> Vec<Caption> {
    let mut captions = Vec::new();
    loom_canvas::for_each_tile_text(tile, &loom_style::DARK, |item| {
        if let loom_canvas::TextKind::Caption(widget) = item.kind {
            captions.push(Caption {
                widget,
                line: item.bounds(),
            });
        }
    });
    captions
}

/// Checks each value the control can have in its caption's place, and gives
/// how many show whole. A value that is cut goes in `cut`.
fn check_values(
    d: &'static loom_core::ModuleDescriptor,
    tile: &ModuleView,
    index: usize,
    spec: &loom_core::ParamSpec,
    captions: &[Caption],
    cut: &mut std::collections::BTreeSet<(&'static str, &'static str)>,
) -> usize {
    let style = &loom_style::DARK;
    let mut whole = 0;
    loom_canvas::for_each_tile_text(tile, style, |item| {
        if item.kind != loom_canvas::TextKind::Caption(index) {
            return;
        }
        let own = item.bounds();
        for step in 0..=200u8 {
            let value = spec.clamp(spec.denormalize(f32::from(step) / 200.0));
            let ranged = spec
                .load_range(None, value)
                .map_or(*spec, |(range, _)| spec.in_range(range));
            let text = crate::param::format(&ranged, value);
            if item.fit_value(tile, style, &text) != text {
                cut.insert((d.id, spec.name));
                continue;
            }
            let x = item.replacement_anchor(tile, style, &text).x;
            let half = loom_canvas::text_width(&text, item.size) * 0.5;
            assert!(x - half >= 2.5 && x + half <= tile.width() - 2.5, "{}: {text}", d.id);
            assert!((x - item.anchor.x).abs() <= 4.0, "{}: {text} moves far", d.id);
            let beside =
                |c: &&Caption| c.widget != index && c.line.y < own.y + own.height && own.y < c.line.y + c.line.height;
            for other in captions.iter().filter(beside) {
                assert!(
                    x + half <= other.line.x || other.line.x + other.line.width <= x - half,
                    "{} {}: {text} meets a caption",
                    d.id,
                    spec.name
                );
            }
            whole += 1;
        }
    });
    whole
}

/// A modulation dot stands clear of the tile's edge and of every caption,
/// on every control of every built-in panel (panels.md, Panel layout).
#[test]
fn a_modulation_dot_is_clear_of_the_edge_and_the_captions() {
    let style = &loom_style::DARK;
    let controls = &style.canvas.controls;
    let reach = controls.modulation_dot;
    let edge = style.canvas.tile.edge;
    let mut dots = 0;
    let mut faults = Vec::new();
    for d in loom_modules::ALL {
        let values: Vec<f32> = d.params.iter().map(|p| p.default).collect();
        let tile = tile_of(d, &values);
        let mut letters = Vec::new();
        loom_canvas::for_each_tile_text(&tile, style, |item| {
            if matches!(item.kind, loom_canvas::TextKind::Caption(_)) {
                let line = item.bounds();
                let top = item.anchor.y - LETTERS.0 * item.size;
                let size = loom_ui_core::Size::new(line.width, (LETTERS.0 + LETTERS.2) * item.size);
                letters.push((
                    item.content.to_string(),
                    loom_ui_core::Rect::new(Point::new(line.x, top), size),
                ));
            }
        });
        for (index, widget) in tile.panel.widgets.iter().enumerate() {
            if widget.hidden || !widget.is_control() || matches!(widget.kind, WidgetViewKind::Face(_)) {
                continue;
            }
            let cell = tile.widget_bounds(index).unwrap();
            let dot = loom_canvas::modulation_dot_centre(&widget.kind, cell, style);
            dots += 1;
            let right = tile.bounds().x + tile.width() - edge;
            if dot.x + reach + edge > right + 0.01 {
                faults.push(format!("{} {}: at the edge", d.id, widget.label));
            }
            for (text, line) in &letters {
                let near = Point::new(
                    dot.x.clamp(line.x, line.x + line.width),
                    dot.y.clamp(line.y, line.y + line.height),
                );
                if (near.x - dot.x).hypot(near.y - dot.y) < reach {
                    faults.push(format!("{} {}: on `{text}`", d.id, widget.label));
                }
            }
        }
    }
    assert!(dots > 100, "{dots} dots");
    assert!(faults.is_empty(), "{faults:#?}");
}

/// The caption of a number, a readout, and a select list stands over the
/// middle of its box when it is no wider than its cell, on every built-in
/// panel (panels.md, Panel layout, principle 7).
#[test]
fn the_caption_of_a_box_stands_over_it() {
    let mut boxes = 0;
    for d in loom_modules::ALL {
        for values in default_and_every_mode(d) {
            let tile = tile_of(d, &values);
            loom_canvas::for_each_tile_text(&tile, &loom_style::DARK, |item| {
                let loom_canvas::TextKind::Caption(index) = item.kind else {
                    return;
                };
                let widget = &tile.panel.widgets[index];
                let boxed = matches!(
                    widget.kind,
                    WidgetViewKind::Number { .. } | WidgetViewKind::Readout { .. } | WidgetViewKind::Select { .. }
                );
                let cell = tile.widget_bounds(index).unwrap();
                if !boxed || loom_canvas::text_width(&widget.label, item.size) > cell.width {
                    return;
                }
                boxes += 1;
                let off = (item.anchor.x - cell.center_x()).abs();
                assert!(off < 0.01, "{} {}: {off} off", d.id, widget.label);
            });
        }
    }
    assert!(boxes > 50, "{boxes} boxes");
}

/// The rows that are not centred, each with its reason: they keep the columns
/// of the row over them, or centring would make two captions touch. Module
/// and row.
const ROWS_OFF_CENTRE: [(&str, u8); 6] = [
    ("loom.io.audio-in", 2),  // Gain under the list, Mute under the light.
    ("loom.io.midi-note", 2), // Voices under Mode, beside the light.
    // The knobs and the gate light end at the level meter, which stands the
    // panel's full height on the right.
    ("loom.mod.envelope-follower", 2),
    ("loom.note.strum", 2),   // Voices and Seed under the lists, beside the knob.
    ("loom.voice.assign", 2), // Voices under Mode, beside the light.
    ("loom.voice.assign", 4), // Unison under Voices.
];

/// The row a widget belongs to: its own grid row, except that a number one
/// grid row below a row of knobs joins that row. It stands lower so its
/// caption is level with their dials and its box with their captions, and
/// the two grid rows read as one (panels.md, Panel layout, principle 7). A
/// number there cannot sit under a knob, which is 3 rows high, so it is
/// beside them.
fn row_of(panel: &loom_core::Panel, widget: &loom_core::Widget) -> u8 {
    let beside_knobs = widget.kind == WidgetKind::Number
        && panel
            .widgets
            .iter()
            .any(|w| w.kind == WidgetKind::Knob && w.y + 1 == widget.y);
    if beside_knobs { widget.y - 1 } else { widget.y }
}

/// Every row of controls is centred in its panel, as near as the grid
/// allows: the room at its two ends differs by one unit at most. A number
/// one grid row below knobs is part of their row ([`row_of`]).
/// [`ROWS_OFF_CENTRE`] names the others (panels.md, principle 7). It reads
/// the panel as declared, with every control shown: a row with a hidden
/// control is centred again as the tile is laid out, which principle 5's
/// tests check.
#[test]
fn every_row_is_centred() {
    let mut off = Vec::new();
    for d in loom_modules::ALL {
        for widget in d.panel.widgets {
            let y = row_of(&d.panel, widget);
            let row: Vec<_> = d.panel.widgets.iter().filter(|w| row_of(&d.panel, w) == y).collect();
            let left = row.iter().map(|w| w.x).min().unwrap();
            let right = row.iter().map(|w| w.x + d.widget_size(w).0).max().unwrap();
            let room = d.panel.width - right;
            if left.abs_diff(room) > 1 {
                off.push((d.id, y));
            }
        }
    }
    off.sort_unstable();
    off.dedup();
    assert_eq!(off, ROWS_OFF_CENTRE, "rows that are not centred");
}

/// The Mixer's faders stand over their mutes (panels.md, A given size).
#[test]
fn the_mixers_faders_stand_over_their_mutes() {
    let d = &loom_modules::mix::MIXER;
    let values: Vec<f32> = d.params.iter().map(|p| p.default).collect();
    let tile = tile_of(d, &values);
    for strip in 0..4 {
        let (fader, mute) = (
            tile.widget_bounds(strip).unwrap(),
            tile.widget_bounds(strip + 4).unwrap(),
        );
        assert_eq!(fader.center_x(), mute.center_x());
        let kind = &tile.panel.widgets[strip].kind;
        let (ring, _) = loom_canvas::focus_ring(kind, fader, &loom_style::DARK);
        assert_eq!(ring.center_x(), fader.center_x());
        assert!(ring.x > 2.0 && ring.x + ring.width < tile.width() - 2.0, "{ring:?}");
    }
}

/// A tile's header names its family's icon, not a colour, and its hover
/// text names the family first and the type ID as the name (ADR-0029,
/// ADR-0052; the header's fill is the same for every family, which the
/// canvas's `every_header_is_neutral` checks).
#[test]
fn headers_show_their_family() {
    let mut parts = loom_core::create_engine(loom_modules::registry(), loom_core::EngineConfig::default());
    let cases = [
        ("loom.osc.sine", loom_core::Family::Sources),
        ("loom.mod.lfo", loom_core::Family::Modulation),
        ("loom.clock.divide", loom_core::Family::TimeAndRhythm),
        ("loom.route.one-sample-delay", loom_core::Family::LevelAndRouting),
    ];
    for (kind, _) in cases {
        parts.controller.add_module(kind).unwrap();
    }
    let scene = build_flat(&parts.controller, &BTreeMap::new(), &BTreeMap::new());
    for (tile, (kind, family)) in scene.modules().iter().zip(cases) {
        assert_eq!(tile.icon, Some(family.icon()), "{kind}");
        assert!(
            tile.hover.description.starts_with(&format!("{}. ", family.label())),
            "{kind}"
        );
        assert_eq!(tile.hover.name.as_deref(), Some(kind));
    }
}

/// Envelope's read-only shape preview describes its Out, a Modulation
/// output, so its line takes the Modulation role (panel-widgets.md,
/// Read-only shape preview).
#[test]
fn envelopes_preview_takes_its_outputs_role() {
    let mut parts = loom_core::create_engine(loom_modules::registry(), loom_core::EngineConfig::default());
    parts.controller.add_module("loom.mod.envelope").unwrap();
    let scene = build_flat(&parts.controller, &BTreeMap::new(), &BTreeMap::new());
    let tile = scene.modules().first().expect("the envelope's tile");
    let signal = tile
        .panel
        .widgets
        .iter()
        .find_map(|widget| match widget.kind {
            WidgetViewKind::Shape { signal, .. } => Some(signal),
            _ => None,
        })
        .expect("the envelope's shape preview");
    assert_eq!(signal, Some(loom_style::SignalRole::Modulation));
}

/// A tile with no family shows no icon: an empty slot, which holds no
/// part, and a module this build does not know, whose descriptor is
/// missing (visual-system.md, Family icons).
#[test]
fn an_empty_slot_and_an_unknown_module_have_no_icon() {
    let mut app = crate::ui_test::open_app("polysynth.ron");
    let missing = ModuleId(100);
    app.session
        .controller
        .add_unknown_with_id(
            missing,
            loom_core::UnknownModule {
                kind: "future.effect@1".into(),
                params: BTreeMap::new(),
                ranges: BTreeMap::new(),
                data: Default::default(),
                inputs: vec!["in".into()],
                outputs: vec!["out".into()],
                parameters: Vec::new(),
            },
        )
        .unwrap();
    app.commit();
    let unknown = app.session.scene.module(missing.0).expect("the unknown module's tile");
    assert_eq!(unknown.icon, None, "an unknown module");

    let text = "Patch(version: 1, metadata: Metadata(name: \"Slot\"), modules: [\
        PatchModule(id: 1, kind: \"loom.osc.sine@1\"), \
        PatchModule(id: 2, kind: \"loom.struct.slot@1\", slot: Some(Slot(role: \"loom.role.effect@1\"))), \
        PatchModule(id: 3, kind: \"loom.io.audio-out@1\")], \
        cables: [PatchCable(from: (1, \"out\"), to: (2, \"in\")), PatchCable(from: (2, \"out\"), to: (3, \"in\"))])";
    let patch = loom_patch::Patch::from_ron(text).unwrap();
    let loaded = crate::Loaded::read(
        loom_core::EngineConfig::default(),
        false,
        crate::Source::Recovered(Box::new(patch)),
        &loom_patch::NoLibrary,
    )
    .unwrap();
    let scene = build(
        &loaded.controller,
        &loaded.hierarchy,
        &loom_patch::ModulePath::root(),
        &loaded.positions,
        &loaded.sizes,
    );
    let slot = scene.module(2).expect("the slot's tile");
    assert_eq!(slot.icon, None, "an empty slot");
    assert_eq!(
        scene.module(1).and_then(|tile| tile.icon),
        Some(loom_core::Family::Sources.icon())
    );
}

/// Inside a sub-patch, its Patch In and Patch Out tiles show the plug,
/// the Interface family's icon, and a sub-patch inside it shows the
/// sub-patch's (visual-system.md, Family icons; the #944 plan's answers 2
/// and 4).
#[test]
fn patch_in_and_out_show_the_plug() {
    let mut app = crate::ui_test::open_app("nested-subtractive.ron");
    app.show_level(&loom_patch::ModulePath::top(2));
    let scene = &app.session.scene;
    let plug = Some(loom_core::Family::Interface.icon());
    let mut seen = (0, 0, 0);
    for tile in scene.modules() {
        let kind = tile.hover.name.as_deref().unwrap_or_default();
        if kind.starts_with("loom.struct.input") {
            assert_eq!(tile.icon, plug, "{}", tile.title);
            seen.0 += 1;
        } else if kind.starts_with("loom.struct.output") {
            assert_eq!(tile.icon, plug, "{}", tile.title);
            seen.1 += 1;
        } else if kind == loom_patch::SUBPATCH_KIND {
            assert_eq!(tile.icon, Some(SUB_PATCH_ICON), "{}", tile.title);
            seen.2 += 1;
        }
    }
    assert_eq!(
        seen,
        (2, 2, 1),
        "Voice's two inputs, two outputs, and the Filter sub-patch"
    );
}

/// A filled slot shows its part's family icon: inside the effect chain,
/// each slot holds an effect and shows that module's family's icon (the
/// #944 plan's answer 4; visual-system.md, Family icons).
#[test]
fn a_filled_slot_shows_its_parts_icon() {
    let mut app = crate::ui_test::open_app("effect-chain.ron");
    app.show_level(&loom_patch::ModulePath::top(5));
    let registry = app.session.controller.registry();
    let mut seen = 0;
    for (title, part) in [
        ("Effect 1", "loom.filter.eq"),
        ("Effect 2", "loom.fx.dynamics"),
        ("Effect 3", "loom.fx.delay-line"),
    ] {
        let tile = app
            .session
            .scene
            .modules()
            .iter()
            .find(|tile| tile.title == title)
            .unwrap_or_else(|| panic!("{title}'s tile"));
        let family = registry.resolve(part).expect("the part's descriptor").family;
        assert_eq!(tile.icon, Some(family.icon()), "{title}");
        seen += 1;
    }
    assert_eq!(seen, 3);
}

/// No built-in tile cuts a port label or caption, and no two pieces of
/// text on a tile overlap or touch, now that labels may grow into empty space
/// beside them (#455). Resonance, Band-pass, High-pass, Hysteresis,
/// Controller, Smoothing, and Semitones were cut before.
#[test]
fn no_built_in_tile_text_is_cut_or_overlaps() {
    let registry = loom_modules::registry();
    let mut problems = Vec::new();
    for (d, values) in registry
        .iter()
        .flat_map(|d| mode_values(d).into_iter().map(move |values| (d, values)))
    {
        let module = ModuleView {
            size: None,
            unknown: false,
            voices: 1,
            id: 0,
            title: d.name.to_string(),
            hover: loom_canvas::HoverText::default(),
            icon: Some(d.family.icon()),
            position: Point::ORIGIN,
            inputs: d
                .inputs
                .iter()
                .map(|spec| port_view(spec, loom_core::Width::MONO))
                .collect(),
            outputs: d
                .outputs
                .iter()
                .map(|spec| port_view(spec, loom_core::Width::MONO))
                .collect(),
            panel: panel_for(d, &values),
        };
        let mut boxes: Vec<(String, loom_ui_core::Rect)> = Vec::new();
        loom_canvas::for_each_tile_text(&module, &loom_style::DARK, |item| {
            if item.content.ends_with('…') {
                problems.push(format!("{} at {values:?}: {} is cut", d.id, item.content));
            }
            let text = item.bounds();
            // At least one unit apart side by side, so two labels never
            // read as one.
            let spaced = loom_ui_core::Rect {
                x: text.x - 1.0,
                width: text.width + 2.0,
                ..text
            };
            for (other, b) in &boxes {
                if spaced
                    .intersection(*b)
                    .is_some_and(|i| i.width > 0.01 && i.height > 0.01)
                {
                    problems.push(format!("{} at {values:?}: {} touches {other}", d.id, item.content));
                }
            }
            boxes.push((item.content.to_string(), text));
        });
        loom_canvas::for_each_tile_text(&module, &loom_style::DARK, |mut item| {
            let loom_canvas::TextKind::Caption(index) = item.kind else {
                return;
            };
            let widget = &module.panel.widgets[index];
            if !widget.value_replaces_caption() {
                return;
            }
            let caption = item.bounds();
            // An unusually long value exercises the full available width
            // regardless of the parameter's default or a user-defined range.
            item.content = item.fit_value(&module, &loom_style::DARK, "100000000000.0 kHz");
            let value = item.bounds();
            for (name, bounds) in boxes.iter().filter(|(_, bounds)| *bounds != caption) {
                if value
                    .intersection(*bounds)
                    .is_some_and(|i| i.width > 0.01 && i.height > 0.01)
                {
                    problems.push(format!(
                        "{} at {values:?}: the value for {} overlaps {name}",
                        d.id, widget.label
                    ));
                }
            }
        });
    }
    assert!(problems.is_empty(), "{problems:#?}");
}

#[test]
fn toggles_and_radio_buttons_use_whole_values() {
    let on = param("on", 0.0, 1.0, 0.0, "").integer();
    assert_eq!(control_value(WidgetKind::Toggle, &on, 1.0, &[]), 1.0);
    assert_eq!(control_position(WidgetKind::Toggle, &on, 1.0), 1.0);
    let slope = param("slope", 1.0, 4.0, 1.0, "").integer();
    let radio = WidgetKind::Radio;
    assert_eq!(control_value(radio, &slope, 2.0, &[]), 3.0);
    assert_eq!(control_position(radio, &slope, 3.0), 2.0);
    assert_eq!(control_value(radio, &slope, 9.0, &[]), 4.0);
}

#[test]
fn tiles_show_labels_not_names() {
    // panels.md, Labels and hover text: Clock Divide's `division` knob
    // says "Division", and its hover text gives no name, which reads the
    // same (ADR-0076: a key comes from its label).
    let divide = &loom_modules::logic::DIVIDE;
    let knob = &panel_view(divide).widgets[0];
    assert_eq!(knob.label, "Division");
    assert_eq!(knob.hover.description, "How many clocks make one firing.");
    assert_eq!(knob.hover.name, None, "`division` reads the same as \"Division\"");
    let reset = port_view(&divide.inputs[1], loom_core::Width::MONO);
    assert_eq!(reset.label, "Reset");
    assert_eq!(reset.hover.name, None, "`reset` reads the same as \"Reset\"");
    assert!(reset.hover.description.contains("Usually 0 to 1."));
}

/// port-and-parameter-text.md, Display values: a light's caption is its
/// display value's label, and its hover text the description. A meter
/// takes both from the output it shows.
#[test]
fn meters_and_lights_show_labels_and_descriptions() {
    let meter_module = &loom_modules::display::METER;
    let meter = &panel_view(meter_module).widgets[0];
    // The meter has no caption: "Out" read as a port (panels.md, Panel
    // layout). Its hover text still names the output.
    assert_eq!(meter.label, "");
    assert_eq!(meter.hover.description, meter_module.outputs[0].description);
    let light = panel_view(&loom_modules::env::ENVELOPE)
        .widgets
        .into_iter()
        .find(|widget| widget.kind == WidgetViewKind::Light && widget.label == "Level")
        .unwrap();
    assert_eq!(light.kind, WidgetViewKind::Light);
    assert_eq!(light.label, "Level");
    assert_eq!(
        light.hover,
        HoverText::new("Level", loom_modules::env::ENVELOPE.displays[0].description, "level")
    );
    assert_eq!(light.hover.name, None, "`level` reads the same as \"Level\"");
    let gate = &panel_view(&loom_modules::midi::NOTE_IN)
        .widgets
        .last()
        .cloned()
        .unwrap();
    assert_eq!(gate.label, "Gate");
    assert_eq!(gate.hover.description, "Lit while a key is held.");
    let fired = &panel_view(&loom_modules::logic::DIVIDE).widgets[2];
    assert_eq!(fired.label, "Fired");
}

/// The value line of a light's or meter's hover text. A light whose value
/// has names says the name; any other level light says its value.
#[test]
fn lights_and_meters_say_their_value() {
    let envelope = &loom_modules::env::ENVELOPE;
    let level = envelope
        .panel
        .widgets
        .iter()
        .find(|widget| widget.binds("level"))
        .unwrap();
    assert_eq!(display_text(envelope, level, 0.5, None), "Level: 0.50");
    let divide = &loom_modules::logic::DIVIDE;
    assert_eq!(display_text(divide, &divide.panel.widgets[2], 0.4, None), "Fired: lit");
    assert_eq!(display_text(divide, &divide.panel.widgets[2], 0.0, None), "Fired: dark");
    let meter = &loom_modules::display::METER;
    assert_eq!(display_text(meter, &meter.panel.widgets[0], 0.8, None), "Out: -12.0 dB");
    assert_eq!(
        display_text(meter, &meter.panel.widgets[0], 0.0, None),
        "Out: below -60 dB"
    );
    assert_eq!(
        display_text(meter, &meter.panel.widgets[0], 0.0, Some((0.8, 0.9))),
        "Out: L below -60 dB, R -12.0 dB"
    );
    assert_eq!(
        display_text(meter, &meter.panel.widgets[0], 0.8, Some((0.0, 0.0))),
        "Out: L -12.0 dB, R below -60 dB"
    );
    // A control has no value line here: its text is the parameter value.
    assert_eq!(display_text(divide, &divide.panel.widgets[0], 0.5, None), "");
    // A light whose value has names says the name (panels.md, Lights).
    let chord = &loom_modules::note::CHORD;
    let gate = chord.panel.widgets.iter().find(|widget| widget.binds("gate")).unwrap();
    let words: Vec<String> = [-2.0, -1.0, 0.0, 1.0]
        .into_iter()
        .map(|value| display_text(chord, gate, value, None))
        .collect();
    assert_eq!(
        words,
        ["Gate: Lane is empty", "Gate: Waiting for play", "Gate: Off", "Gate: On"]
    );
}

/// A choice widget reads its names from the parameter (panels.md,
/// Choice names), so it shows the same words as the inspector.
#[test]
fn choice_widgets_show_the_parameter_choice_names() {
    let lfo = &loom_modules::lfo::LFO;
    let view = panel_view(lfo);
    let WidgetViewKind::Select { options, .. } = &view.widgets[1].kind else {
        panic!("the sync mode is a select list");
    };
    let shape = &lfo.params[lfo.param_index("sync").unwrap()];
    assert_eq!(
        options,
        &shape.options.choices.iter().map(|o| o.to_string()).collect::<Vec<_>>()
    );
}

#[test]
fn every_built_in_panel_reaches_the_canvas() {
    for d in loom_modules::ALL {
        let view = panel_view(d);
        assert_eq!(view.widgets.len(), d.panel.widgets.len(), "{}", d.id);
        for (w, v) in d.panel.widgets.iter().zip(&view.widgets) {
            // Sizes must agree, or hit-testing would miss the drawing.
            assert_eq!(d.widget_size(w), v.size(), "{}.{}", d.id, w.bind());
        }
    }
}

/// A parameter edit changes the result samples in panel values without
/// changing the module's panel declaration or rebuilding the scene.
#[test]
fn envelope_preview_follows_parameter_edits() {
    let mut parts = loom_core::create_engine(loom_modules::registry(), loom_core::EngineConfig::default());
    let envelope = parts.controller.add_module("loom.mod.envelope").unwrap();
    let mut values = PanelValues::new();
    update_panel_values(&mut values, &parts.controller, &Hierarchy::flat(), &BTreeMap::new());
    let before = values.get(envelope.0, 0).unwrap().shape.clone();
    let panel = panel_view(&loom_modules::env::ENVELOPE);
    assert_eq!(panel.widgets[0].label, "Shape");
    assert!(!panel.widgets[0].is_control());
    let mode = loom_modules::env::ENVELOPE
        .panel
        .widgets
        .iter()
        .position(|w| w.bind() == "mode")
        .expect("Mode");
    assert!(matches!(panel.widgets[mode].kind, WidgetViewKind::Select { .. }));
    let still_generation = values.generation();
    update_panel_values(&mut values, &parts.controller, &Hierarchy::flat(), &BTreeMap::new());
    assert_eq!(
        values.generation(),
        still_generation,
        "an unchanged preview needs no redraw"
    );
    parts.controller.set_param_named(envelope, "attack", 1.0).unwrap();
    update_panel_values(&mut values, &parts.controller, &Hierarchy::flat(), &BTreeMap::new());
    assert_ne!(values.get(envelope.0, 0).unwrap().shape, before);
    assert_eq!(panel, panel_view(&loom_modules::env::ENVELOPE));
}

/// The EQ's curve is drawn for the engine's sample rate: the same knobs make a
/// different sound at a different rate, so they draw a different curve.
#[test]
fn the_eq_curve_uses_the_engines_sample_rate() {
    let curve = |sample_rate: f32| {
        let config = loom_core::EngineConfig::with_sample_rate(sample_rate);
        let mut parts = loom_core::create_engine(loom_modules::registry(), config);
        let eq = parts.controller.add_module("loom.filter.eq").unwrap();
        parts.controller.set_param_named(eq, "mid_freq", 16_000.0).unwrap();
        parts.controller.set_param_named(eq, "mid_gain", 12.0).unwrap();
        let mut values = PanelValues::new();
        update_panel_values(&mut values, &parts.controller, &Hierarchy::flat(), &BTreeMap::new());
        values.get(eq.0, 0).unwrap().face.as_ref().unwrap().curves[0]
            .points
            .clone()
    };
    let (low, high) = (curve(44_100.0), curve(96_000.0));
    // At 20 kHz, the right edge of the curve, the bell measures 1.6 dB at
    // 44.1 kHz and 8.7 dB at 96 kHz. The curve spans 48 dB.
    let last = low.len() - 1;
    let difference = (high[last][1] - low[last][1]) * 48.0;
    assert!((difference - 7.1).abs() < 0.5, "{difference} dB apart at 20 kHz");
}

/// Envelope in AD mode hides Sustain and Release, and in AR Hold, Decay,
/// Sustain, and Loop: the tile keeps its size, and the knobs left close
/// up, centred in their row (ADR-0030). In ADSR mode all of them show
/// where they were declared.
#[test]
fn a_mode_hides_the_controls_it_does_not_use() {
    let d = &loom_modules::env::ENVELOPE;
    let mut values: Vec<f32> = d.params.iter().map(|p| p.default).collect();
    let adsr = panel_for(d, &values);
    assert!(adsr.widgets.iter().all(|w| !w.hidden));
    // The row the knobs are declared on.
    let row = adsr.widgets.iter().find(|w| w.label == "Attack").unwrap().y;
    let knob_row = |panel: &PanelView| -> (Vec<String>, Vec<u8>) {
        let shown: Vec<_> = panel.widgets.iter().filter(|w| w.y == row && !w.hidden).collect();
        (
            shown.iter().map(|w| w.label.clone()).collect(),
            shown.iter().map(|w| w.x).collect(),
        )
    };
    let hidden = |panel: &PanelView| -> Vec<String> {
        panel
            .widgets
            .iter()
            .filter(|w| w.hidden)
            .map(|w| w.label.clone())
            .collect()
    };

    values[d.param_index("mode").unwrap()] = 1.0;
    let ad = panel_for(d, &values);
    assert_eq!((ad.width, ad.height), (adsr.width, adsr.height), "same size");
    // Fifteen units of knobs, centred in the row's twenty-one.
    assert_eq!(
        knob_row(&ad),
        (
            ["Delay", "Attack", "Hold", "Decay", "Curve"].map(String::from).to_vec(),
            vec![3, 6, 9, 12, 15]
        )
    );
    assert_eq!(hidden(&ad), ["Sustain", "Release"]);

    values[d.param_index("mode").unwrap()] = 2.0;
    let ar = panel_for(d, &values);
    assert_eq!((ar.width, ar.height), (adsr.width, adsr.height), "same size");
    assert_eq!(
        knob_row(&ar).0,
        ["Delay", "Attack", "Release", "Curve"].map(String::from).to_vec()
    );
    assert_eq!(hidden(&ar), ["Loop", "Hold", "Decay", "Sustain"]);
    // With Loop hidden, Mode is centred alone in its row: six units in the
    // twenty-one. Its caption stays clear of Shape's, which the text test
    // checks.
    let mode = ar.widgets.iter().find(|w| w.label == "Mode").unwrap();
    assert_eq!(mode.x, 7);
}

/// Rows that only hidden widgets used are removed, so the panel gets
/// shorter, and widgets below them move up; the width never changes.
#[test]
fn hiding_a_whole_row_shortens_the_panel() {
    let knob = |x, y, label: &str| WidgetView {
        kind: WidgetViewKind::Knob { steps: 0 },
        x,
        y,
        label: label.into(),
        hover: HoverText::default(),
        hidden: false,
        exposed: false,
        inert: false,
        given_size: None,
        takes_modulation: true,
    };
    let mut panel = PanelView {
        width: 6,
        height: 9,
        widgets: vec![knob(0, 0, "A"), knob(0, 3, "B"), knob(3, 3, "C"), knob(0, 6, "D")],
        ..PanelView::default()
    };
    close_up(&mut panel, &[false, true, true, false]);
    assert_eq!((panel.width, panel.height), (6, 6));
    assert_eq!((panel.widgets[3].x, panel.widgets[3].y), (0, 3), "D moved up");
}

/// A row that loses a widget keeps the spacing it had between its widgets,
/// so a long caption keeps the room beside it; touching widgets stay
/// touching.
#[test]
fn a_row_closes_up_keeping_its_spacing() {
    let knob = |x, y| WidgetView {
        kind: WidgetViewKind::Knob { steps: 0 },
        x,
        y,
        label: "Feedback".into(),
        hover: HoverText::default(),
        hidden: false,
        exposed: false,
        inert: false,
        given_size: None,
        takes_modulation: true,
    };
    // A row of four knobs 1 unit apart, and one of three touching.
    let mut panel = PanelView {
        width: 16,
        height: 6,
        widgets: vec![
            knob(1, 0),
            knob(5, 0),
            knob(9, 0),
            knob(13, 0),
            knob(0, 3),
            knob(3, 3),
            knob(6, 3),
        ],
        ..PanelView::default()
    };
    close_up(&mut panel, &[false, false, true, false, false, true, false]);
    let x = |i: usize| panel.widgets[i].x;
    assert_eq!((x(1) - x(0), x(3) - x(1)), (4, 4), "1 unit kept between the knobs");
    assert_eq!(x(6) - x(4), 3, "touching knobs stay touching");
}

/// A number one grid row below knobs closes up with them as one row, so a
/// hidden knob leaves no hole beside the number (panels.md, principle 7):
/// the Filter Bank's Bands when Spacing hides.
#[test]
fn a_number_beside_knobs_closes_up_with_them() {
    let widget = |kind, x, y| WidgetView {
        kind,
        x,
        y,
        label: String::new(),
        hover: HoverText::default(),
        hidden: false,
        exposed: false,
        inert: false,
        given_size: None,
        takes_modulation: true,
    };
    let knob = |x| widget(WidgetViewKind::Knob { steps: 0 }, x, 2);
    let number = widget(
        WidgetViewKind::Number {
            steps: 15,
            key_step: 0.0,
        },
        13,
        3,
    );
    let mut panel = PanelView {
        width: 19,
        height: 5,
        widgets: vec![knob(1), knob(5), knob(9), number],
        ..PanelView::default()
    };
    close_up(&mut panel, &[false, true, false, false]);
    let x = |i: usize| panel.widgets[i].x;
    assert_eq!((x(2) - x(0), x(3) - x(2)), (4, 4), "the row keeps its 1 unit gaps");
    assert_eq!(x(0), 19 - (x(3) + 5), "the joined row is centred");
}

/// Two widgets that share a place leave no gap between them, so they do not
/// close a spaced row up to touching: the row keeps the 1 unit it had
/// (panels.md, A shared place).
#[test]
fn a_shared_place_keeps_the_rows_spacing() {
    let knob = |x, label: &str| WidgetView {
        kind: WidgetViewKind::Knob { steps: 0 },
        x,
        y: 0,
        label: label.into(),
        hover: HoverText::default(),
        hidden: false,
        exposed: false,
        inert: false,
        given_size: None,
        takes_modulation: true,
    };
    // Change and Interval share the place at 5.
    let mut panel = PanelView {
        width: 13,
        height: 3,
        widgets: vec![knob(1, "Time"), knob(5, "Change"), knob(5, "Interval"), knob(9, "Mix")],
        ..PanelView::default()
    };
    close_up(&mut panel, &[false, true, false, false]);
    let x = |i: usize| panel.widgets[i].x;
    assert_eq!((x(2) - x(0), x(3) - x(2)), (4, 4), "1 unit kept between the knobs");
}

/// The inspector keeps a hidden parameter and says which choice does
/// not use it (ADR-0030).
#[test]
fn the_inspector_marks_a_hidden_parameter() {
    let mut app = crate::tests::app();
    let env = app.session.controller.add_module("loom.mod.envelope").unwrap();
    app.session.controller.set_param_named(env, "mode", 1.0).unwrap();
    let _ = app.send(crate::Message::Inspector(crate::inspector::Message::SelectModule(
        env.0,
    )));
    let crate::inspector::Inspector::Module(rows) = app.inspector_model() else {
        panic!("the envelope's rows");
    };
    let note = |label: &str| rows.params.iter().find(|p| p.label == label).unwrap().unused.clone();
    assert_eq!(note("Sustain").as_deref(), Some("Not used in AD"));
    assert_eq!(note("Attack"), None);
}

/// The Shaper's inspector keeps Harmonic, hidden in every curve but
/// Harmonic, and names the curve that does not use it (shapers.md,
/// Parameters).
#[test]
fn the_shaper_s_inspector_says_why_harmonic_is_hidden() {
    let mut app = crate::tests::app();
    let shaper = app.session.controller.add_module("loom.distort.shaper").unwrap();
    app.session.controller.set_param_named(shaper, "curve", 3.0).unwrap();
    let _ = app.send(crate::Message::Inspector(crate::inspector::Message::SelectModule(
        shaper.0,
    )));
    let crate::inspector::Inspector::Module(rows) = app.inspector_model() else {
        panic!("the Shaper's rows");
    };
    let note = |label: &str| rows.params.iter().find(|p| p.label == label).unwrap().unused.clone();
    assert_eq!(note("Harmonic").as_deref(), Some("Not used in Fold"));
    assert_eq!(note("Drive"), None);
}

/// `examples/dev/all-modules.ron` holds every built-in module once, and
/// lays out with no tile over another, so panel changes can be checked
/// side by side (panels.md, Panel layout).
#[test]
fn the_all_modules_patch_has_every_module_without_overlap() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/dev/all-modules.ron");
    let app = crate::App::new(crate::Args {
        patch: Some(path),
        ..crate::tests::app_args()
    });
    let graph = app.session.controller.graph();
    let mut kinds: Vec<&str> = graph.nodes().map(|(_, node)| node.descriptor.id).collect();
    kinds.sort_unstable();
    let mut registry: Vec<&str> = loom_modules::registry().browsable().map(|d| d.id).collect();
    registry.sort_unstable();
    assert_eq!(kinds, registry, "every built-in module, once");
    let tiles: Vec<_> = app
        .session
        .scene
        .modules()
        .iter()
        .map(|m| (m.title.clone(), m.bounds()))
        .collect();
    for (i, (a, ra)) in tiles.iter().enumerate() {
        for (b, rb) in &tiles[i + 1..] {
            assert!(ra.intersection(*rb).is_none(), "{a} overlaps {b}");
        }
    }
}

/// A meter on a display value draws from its range's zero, takes the display
/// value's text, and shows its place in the range, not the number as stored
/// (panel-widgets.md, Meter on a display value).
#[test]
fn a_meter_shows_a_display_value_from_its_zero() {
    use loom_modules::dynamics::DYNAMICS;
    let index = DYNAMICS
        .panel
        .widgets
        .iter()
        .position(|w| w.binds("reduction"))
        .unwrap();
    let view = panel_view(&DYNAMICS);
    let meter = &view.widgets[index];
    assert_eq!(
        meter.kind,
        WidgetViewKind::Meter {
            zero: 1.0,
            clips: false
        }
    );
    assert_eq!(meter.label, "Reduction");
    assert_eq!(
        meter.hover,
        HoverText::new("Reduction", DYNAMICS.displays[0].description, "reduction")
    );
    let range = DYNAMICS.displays[0].range;
    assert_eq!(range.position(-18.0), 0.5);
    assert_eq!(range.value(0.5), -18.0);
    assert_eq!(
        display_text(&DYNAMICS, &DYNAMICS.panel.widgets[index], -18.0, None),
        "Reduction: -18.0 dB"
    );
}

/// A Level Meter's panel closes up without its history, and holds it at
/// `view` 1 (panel-widgets.md, Level history).
#[test]
fn the_level_meter_closes_up_its_history() {
    let d = &loom_modules::display::METER;
    let meter = panel_for(d, &[0.0, 1.0]);
    assert_eq!((meter.width, meter.height), (3, 6));
    assert!(!meter.widgets[0].hidden);
    assert_eq!(meter.widgets[0].x, 0);
    assert!(meter.widgets[1].hidden);
    let both = panel_for(d, &[1.0, 1.0]);
    assert_eq!((both.width, both.height), (12, 6));
    assert!(!both.widgets[1].hidden);
    assert_eq!(both.widgets[1].x, 3);
}

/// The Shaper's Curve row closes up and centres in every curve but
/// Harmonic, where Harmonic sits between Curve and Match, and the tile keeps
/// its size (shapers.md, Shaper panel).
#[test]
fn the_shaper_closes_up_without_harmonic() {
    let d = &loom_modules::distort::shaper::SHAPER;
    let place = |panel: &PanelView, name: &str| {
        let i = d
            .panel
            .widgets
            .iter()
            .position(|w| w.bind() == name && w.is_control())
            .unwrap();
        let w = &panel.widgets[i];
        (w.hidden, w.x, w.y)
    };
    let mut values: Vec<f32> = d.params.iter().map(|p| p.default).collect();
    let curve = d.param_index("curve").unwrap();
    for c in 0..6 {
        values[curve] = c as f32;
        let panel = panel_for(d, &values);
        assert_eq!((panel.width, panel.height), (14, 14));
        assert!(place(&panel, "harmonic").0, "curve {c}");
        assert_eq!(place(&panel, "curve"), (false, 2, 6), "curve {c}");
        assert_eq!(place(&panel, "match"), (false, 8, 6), "curve {c}");
        assert_eq!(place(&panel, "mix"), (false, 3, 11), "curve {c}");
        assert_eq!(place(&panel, "output"), (false, 7, 11), "curve {c}");
    }
    values[curve] = 6.0;
    let panel = panel_for(d, &values);
    assert_eq!((panel.width, panel.height), (14, 14));
    assert_eq!(place(&panel, "curve"), (false, 0, 6));
    assert_eq!(place(&panel, "harmonic"), (false, 6, 6));
    assert_eq!(place(&panel, "match"), (false, 11, 6));
    assert_eq!(place(&panel, "mix"), (false, 3, 11));
    assert_eq!(place(&panel, "output"), (false, 7, 11));
}

/// A new meter gets the size of its default view, not of the whole panel.
#[test]
fn a_new_tile_uses_the_default_panel() {
    assert_eq!(default_panel_size(&loom_modules::display::METER), (3, 6));
    assert_eq!(default_panel_size(&loom_modules::display::SCOPE), (9, 8));
}

/// Changing `view` changes the scene's layout key, and the tile's width and
/// its ports follow; going back restores them.
#[test]
fn changing_the_view_widens_the_tile_and_moves_its_output() {
    let mut parts = loom_core::create_engine(loom_modules::registry(), loom_core::EngineConfig::default());
    let c = &mut parts.controller;
    let meter = c.add_module("loom.display.meter").unwrap();
    c.commit().unwrap();
    let plain = build_flat(c, &BTreeMap::new(), &BTreeMap::new());
    let key = mode_key(c);
    let narrow = plain.module(meter.0).unwrap().width();
    let port = plain.module(meter.0).unwrap().output_position(0);
    let view = c.graph().node(meter).unwrap().descriptor.param_index("view").unwrap();
    c.set_param(meter, view, 1.0).unwrap();
    assert_ne!(mode_key(c), key, "the scene must be rebuilt");
    let wide = build_flat(c, &BTreeMap::new(), &BTreeMap::new());
    assert!(wide.module(meter.0).unwrap().width() > narrow);
    assert!(wide.module(meter.0).unwrap().output_position(0).x > port.x);
    c.set_param(meter, view, 0.0).unwrap();
    let back = build_flat(c, &BTreeMap::new(), &BTreeMap::new());
    assert_eq!(back.module(meter.0).unwrap().width(), narrow);
}

/// A plain Level Meter still grows wider, because its hidden history closed
/// up and lies past the panel's edge (panels.md, Resizable tiles).
#[test]
fn a_plain_meter_still_grows_wider() {
    let mut parts = loom_core::create_engine(loom_modules::registry(), loom_core::EngineConfig::default());
    let c = &mut parts.controller;
    let meter = c.add_module("loom.display.meter").unwrap();
    c.commit().unwrap();
    let sizes = BTreeMap::from([(meter.0, (30, 20))]);
    let scene = build_flat(c, &BTreeMap::new(), &sizes);
    let module = scene.module(meter.0).unwrap();
    let rect = module.widget_bounds(0).unwrap();
    assert!(rect.width > 3.0 * loom_canvas::GRID, "wider");
    assert!(rect.height > 6.0 * loom_canvas::GRID, "taller");
}

/// With its history showing, the meter stays narrow and the history takes the
/// extra room, so a resize reaches the new widget.
#[test]
fn a_resized_history_takes_the_room() {
    let mut parts = loom_core::create_engine(loom_modules::registry(), loom_core::EngineConfig::default());
    let c = &mut parts.controller;
    let meter = c.add_module("loom.display.meter").unwrap();
    let view = c.graph().node(meter).unwrap().descriptor.param_index("view").unwrap();
    c.set_param(meter, view, 1.0).unwrap();
    c.commit().unwrap();
    let sizes = BTreeMap::from([(meter.0, (40, 20))]);
    let scene = build_flat(c, &BTreeMap::new(), &sizes);
    let module = scene.module(meter.0).unwrap();
    assert_eq!(module.widget_bounds(0).unwrap().width, 3.0 * loom_canvas::GRID);
    let history = module.widget_bounds(1).unwrap();
    assert!(history.width > 9.0 * loom_canvas::GRID);
    assert!(history.height > 6.0 * loom_canvas::GRID);
}

/// A level history wants a probe only while it shows.
#[test]
fn a_hidden_history_wants_no_probe() {
    let mut parts = loom_core::create_engine(loom_modules::registry(), loom_core::EngineConfig::default());
    let c = &mut parts.controller;
    let meter = c.add_module("loom.display.meter").unwrap();
    c.commit().unwrap();
    assert!(history_outputs(c, &[meter.0]).is_empty());
    let d = c.graph().node(meter).unwrap().descriptor;
    let (view, window) = (d.param_index("view").unwrap(), d.param_index("window").unwrap());
    c.set_param(meter, view, 1.0).unwrap();
    let shown = history_outputs(c, &[meter.0]);
    assert_eq!(shown.len(), 1);
    assert_eq!(shown[0].window, 5.0, "the default window");
    c.set_param(meter, window, 2.0).unwrap();
    assert_eq!(history_outputs(c, &[meter.0])[0].window, 30.0);
}

/// An XY scope's settings come from its parameters, and it reads as "XY scope
/// of" its two inputs (panel-widgets.md, XY scope).
#[test]
fn an_xy_scope_reads_its_parameters_and_says_its_inputs() {
    let mut parts = loom_core::create_engine(loom_modules::registry(), loom_core::EngineConfig::default());
    let c = &mut parts.controller;
    let xy = c.add_module("loom.display.xy").unwrap();
    c.commit().unwrap();
    let shown = xy_outputs(c, &[xy.0]);
    assert_eq!(shown.len(), 1);
    assert_eq!((shown[0].range, shown[0].rotate), (1.0, false));
    assert!((shown[0].time - 0.02).abs() < 1e-6);
    assert_eq!(shown[0].y_input, Some(c.input_ref(xy, "y").unwrap()));
    c.set_param_named(xy, "range", 2.0).unwrap();
    c.set_param_named(xy, "rotate", 1.0).unwrap();
    let shown = xy_outputs(c, &[xy.0]);
    assert_eq!((shown[0].range, shown[0].rotate), (10.0, true));
    let mut values = PanelValues::new();
    update_panel_values(&mut values, c, &Hierarchy::flat(), &BTreeMap::new());
    assert_eq!(values.get(xy.0, 0).unwrap().text, "XY scope of X and Y");
}

/// A display drawn in a frame has no caption, even with no `captioned("")`,
/// because the frame fills the widget. Its hover text keeps the label.
#[test]
fn framed_displays_have_no_caption() {
    let d = &loom_modules::test_modules::PANEL;
    let panel = panel_view(d);
    for (widget, view) in d.panel.widgets.iter().zip(&panel.widgets) {
        if matches!(
            widget.kind,
            WidgetKind::Scope | WidgetKind::LevelHistory | WidgetKind::Spectrum | WidgetKind::XyScope { .. }
        ) {
            assert_eq!(view.label, "", "{:?}", widget.kind);
            assert!(!view.hover.description.is_empty(), "{:?}", widget.kind);
        }
    }
}

/// A meter's number is the one its text says, with the range the meter
/// draws. Text with no single number in it gives none: a stereo meter says
/// two, and a level under the floor is words (ui-layer.md, section 7).
#[test]
fn a_meters_number_is_the_one_its_text_says() {
    let meter = &loom_modules::display::METER;
    let out = &meter.panel.widgets[0];
    let reading = meter_reading(meter, out, 0.8, None).expect("one level is one number");
    assert!((reading.value - -12.0).abs() < 1e-4);
    assert_eq!((reading.min, reading.max), (-60.0, 0.0));
    assert_eq!(display_text(meter, out, 0.8, None), "Out: -12.0 dB");
    assert_eq!(meter_reading(meter, out, 0.0, None), None, "below the floor is words");
    assert_eq!(meter_reading(meter, out, 0.8, Some((0.8, 0.9))), None, "two levels");

    // A meter on a display value: the value as stored, in the range the
    // display declares, even past its end.
    let dynamics = &loom_modules::dynamics::DYNAMICS;
    let reduction = dynamics
        .panel
        .widgets
        .iter()
        .find(|widget| dynamics.meter_display(widget).is_some())
        .unwrap();
    let reading = meter_reading(dynamics, reduction, -40.0, None).unwrap();
    // Past the end of the range the bounds reach out to the value, so the
    // number is never outside its own bounds.
    assert_eq!((reading.value, reading.min, reading.max), (-40.0, -40.0, 0.0));
    let inside = meter_reading(dynamics, reduction, -12.04, None).unwrap();
    assert_eq!((inside.min, inside.max), (-36.0, 0.0));
    // The number is the one the text writes, digit for digit.
    assert_eq!(display_text(dynamics, reduction, -12.04, None), "Reduction: -12.0 dB");
    assert_eq!(inside.value, -12.0);
    assert_eq!(meter_reading(dynamics, reduction, 3.26, None).unwrap().value, 3.3);
    assert_eq!(meter_reading(dynamics, reduction, 3.26, None).unwrap().max, 3.3);
    let level = meter_reading(meter, out, 0.7993, None).unwrap();
    assert_eq!(
        display_text(meter, out, 0.7993, None),
        format!("Out: {:.1} dB", level.value)
    );
    assert_eq!(level.value, format!("{:.1}", level.value).parse::<f32>().unwrap());
    assert_eq!(display_text(dynamics, reduction, -40.0, None), "Reduction: -40.0 dB");

    // Nothing else has one.
    let divide = &loom_modules::logic::DIVIDE;
    assert_eq!(meter_reading(divide, &divide.panel.widgets[2], 0.4, None), None);
}

/// Each slot in a long chain gets a tile and the scene follows its ends
/// within a linear budget (sub-patches.md, Empty slots).
#[test]
fn a_long_chain_of_empty_slots_builds_its_scene_with_one_walk() {
    const SLOTS: usize = 10_000;
    let mut modules = String::from(
        "PatchModule(id: 1, kind: \"loom.osc.sine@1\"), PatchModule(id: 2, kind: \"loom.io.audio-out@1\"),",
    );
    let mut cables = String::new();
    let mut from = 1;
    for n in 0..SLOTS {
        let id = 10 + n;
        modules.push_str(&format!(
            "PatchModule(id: {id}, kind: \"loom.struct.slot@1\", slot: Some(Slot(role: \"loom.role.effect@1\"))),"
        ));
        cables.push_str(&format!("PatchCable(from: ({from}, \"out\"), to: ({id}, \"in\")),"));
        from = id;
    }
    cables.push_str(&format!("PatchCable(from: ({from}, \"out\"), to: (2, \"in\")),"));
    let text =
        format!("Patch(version: 1, metadata: Metadata(name: \"Chain\"), modules: [{modules}], cables: [{cables}])");
    check_slot_scene(&text, SLOTS, SLOTS + 1, 2);
}

/// Builds the actual scene and gives each slot one visit per end, with
/// room for the two ordinary ends at the head and tail of a chain.
fn check_slot_scene(text: &str, slots: usize, cables: usize, other_modules: usize) {
    let patch = loom_patch::Patch::from_ron(text).unwrap();
    let loaded = crate::Loaded::read(
        loom_core::EngineConfig::default(),
        false,
        crate::Source::Recovered(Box::new(patch)),
        &loom_patch::NoLibrary,
    )
    .unwrap();
    let (scene, follows) = loom_patch::hierarchy::behind::test_support::with_follow_budget(2 * slots + 2, || {
        build(
            &loaded.controller,
            &loaded.hierarchy,
            &loom_patch::ModulePath::root(),
            &loaded.positions,
            &loaded.sizes,
        )
    });
    assert_eq!(
        scene.modules().len(),
        slots + other_modules + 1,
        "every tile and the Transport are drawn"
    );
    assert_eq!(scene.cables().len(), cables, "every cable is drawn");
    assert!(follows >= slots, "the scene follows the slots");
}

/// A 10,000-slot ring and a loop of 20 diamonds keep the answer that
/// nothing lies behind their ends. The scene reuses it for every cable.
#[test]
fn loops_of_empty_slots_build_their_scene_with_one_walk() {
    let slot = |id: u32| {
        format!("PatchModule(id: {id}, kind: \"loom.struct.slot@1\", slot: Some(Slot(role: \"loom.role.effect@1\"))),")
    };
    let cable = |from: u32, to: u32| format!("PatchCable(from: ({from}, \"out\"), to: ({to}, \"in\")),");
    let ring: Vec<u32> = (10..10_010).collect();
    let mut ring_text = (String::new(), String::new());
    for (n, id) in ring.iter().enumerate() {
        ring_text.0.push_str(&slot(*id));
        ring_text.1.push_str(&cable(*id, ring[(n + 1) % ring.len()]));
    }
    let mut diamonds = (String::new(), String::new());
    let levels = 20;
    let s = |k: u32| 10 + 3 * (k % levels);
    for k in 0..levels {
        let (a, b, c) = (s(k), s(k) + 1, s(k) + 2);
        for id in [a, b, c] {
            diamonds.0.push_str(&slot(id));
        }
        for (from, to) in [(a, b), (a, c), (b, s(k + 1)), (c, s(k + 1))] {
            diamonds.1.push_str(&cable(from, to));
        }
    }
    for ((modules, links), slots, cables) in [
        (ring_text, ring.len(), ring.len()),
        // A scene input has one source, so only one return from each
        // diamond is drawn.
        (diamonds, 3 * levels as usize, 3 * levels as usize),
    ] {
        let text =
            format!("Patch(version: 1, metadata: Metadata(name: \"Loop\"), modules: [{modules}], cables: [{links}])");
        check_slot_scene(&text, slots, cables, 0);
    }
}

/// Count changes rebuild the offered choices without renumbering stored mode values.
#[test]
fn note_mode_choices_follow_voice_count() {
    let descriptor = &loom_modules::midi::NOTE_IN;
    let mut values: Vec<_> = descriptor.params.iter().map(|p| p.default).collect();
    let voices = descriptor.param_index("voices").unwrap();
    let choices = |values: &[f32]| {
        let panel = panel_for(descriptor, values);
        let WidgetViewKind::Select { options, .. } = &panel.widgets[0].kind else {
            panic!("mode is a select list");
        };
        options.clone()
    };
    assert_eq!(choices(&values), ["Legato", "Retrigger"]);
    values[voices] = 8.0;
    assert_eq!(choices(&values), ["Oldest", "Quietest"]);
    let mode = descriptor.param_index("mode").unwrap();
    assert_eq!(
        descriptor.params[mode].options.choices,
        &["Oldest", "Quietest", "Legato", "Retrigger"]
    );
}

/// Where widget `index` sat on a resized tile under the growth rule before
/// the far-edge rule (#637), kept here so the test below can show that no
/// built-in panel changed. The lowest trace display took the extra height,
/// every trace display took the extra width, a widget below the lowest one
/// moved down, and a meter grew as far as no widget stopped it, also when it
/// moved.
fn bounds_before_637(tile: &ModuleView, index: usize) -> Option<loom_ui_core::Rect> {
    use loom_canvas::{GRID, WidgetViewKind};
    use loom_ui_core::{Rect, Size};
    let widgets = &tile.panel.widgets;
    let widget = widgets.get(index).filter(|w| !w.hidden)?;
    let extra = tile.bounds().size() - tile.minimum_size();
    let lowest = (0..widgets.len())
        .filter(|&i| !widgets[i].hidden && widgets[i].kind.draws_a_trace())
        .max_by_key(|&i| widgets[i].y + widgets[i].size().1);
    let (w, h) = widget.size();
    let grow = if widget.kind.draws_a_trace() {
        Size::new(extra.width, if lowest == Some(index) { extra.height } else { 0.0 })
    } else if matches!(widget.kind, WidgetViewKind::Meter { .. }) {
        let (right, bottom) = (widget.x + w, widget.y + h);
        let others = || {
            widgets
                .iter()
                .filter(|o| !o.hidden || o.x < tile.panel.width)
                .map(|o| (o, o.size()))
        };
        let below = others().any(|(o, (ow, _))| o.y >= bottom && o.x < right && o.x + ow > widget.x);
        let beside = others().any(|(o, (_, oh))| o.x >= right && o.y < bottom && o.y + oh > widget.y);
        let past_corner = !below && others().any(|(o, _)| o.x >= right && o.y >= bottom);
        Size::new(
            if beside || past_corner { 0.0 } else { extra.width },
            if below { 0.0 } else { extra.height },
        )
    } else {
        Size::ZERO
    };
    let pushed = lowest.is_some_and(|d| widget.y >= widgets[d].y + widgets[d].size().1);
    let origin = tile.panel_origin();
    Some(Rect::new(
        Point::new(
            origin.x + f32::from(widget.x) * GRID,
            origin.y + f32::from(widget.y) * GRID + if pushed { extra.height } else { 0.0 },
        ),
        Size::new(f32::from(w) * GRID + grow.width, f32::from(h) * GRID + grow.height),
    ))
}

/// A scene with one tile of each kind in `kinds`, every one resized to
/// `size` grid units, or its minimum if that is larger. Returns the scene
/// and the module IDs, in order.
fn resized_tiles(kinds: &[&str], size: (u8, u8)) -> (Scene, Vec<u32>) {
    let mut parts = loom_core::create_engine(crate::registry(true), loom_core::EngineConfig::default());
    let c = &mut parts.controller;
    let ids: Vec<u32> = kinds.iter().map(|kind| c.add_module(kind).unwrap().0).collect();
    c.commit().unwrap();
    let sizes = ids.iter().map(|&id| (id, size)).collect();
    (build_flat(c, &BTreeMap::new(), &sizes), ids)
}

/// Every module in the registry, widened, made taller, or both, lays out
/// where the rule before the far-edge rule put it: none has two trace
/// displays, or a widget past a trace display's right edge, or a meter below
/// or beside one (panels.md, Resizable tiles).
#[test]
fn every_built_in_panel_lays_out_as_before_when_resized() {
    let kinds: Vec<&str> = loom_modules::registry().browsable().map(|d| d.id).collect();
    for size in [(64, 20), (20, 64), (64, 64)] {
        let (scene, ids) = resized_tiles(&kinds, size);
        for (kind, id) in kinds.iter().zip(ids) {
            let tile = scene.module(id).unwrap();
            for index in 0..tile.panel.widgets.len() {
                assert_eq!(
                    tile.widget_bounds(index),
                    bounds_before_637(tile, index),
                    "{kind} widget {index} at {size:?}"
                );
            }
        }
    }
}

/// `test.panel` widened takes the far-edge rule's new look: its far right
/// edge is 27, where the level history and the spectrum end, so only they
/// grow wider. The scope at (0, 8) and the XY scope keep their declared
/// width, so the scope no longer grows over the select, the fader, and the
/// spectrum. Its lowest edge is 18, where the XY scope ends, so only the XY
/// scope grows taller. No two widgets overlap (panels.md, Resizable tiles).
#[test]
fn the_test_panel_widened_grows_only_its_far_edge_displays() {
    use loom_canvas::{GRID, WidgetViewKind};
    let (scene, ids) = resized_tiles(&["test.panel"], (64, 64));
    let tile = scene.module(ids[0]).unwrap();
    let extra = tile.bounds().size() - tile.minimum_size();
    assert!(extra.width > 0.0 && extra.height > 0.0);
    // By its kind alone: which signal a scope shows does not matter here.
    let same = |a: &WidgetViewKind, b: &WidgetViewKind| std::mem::discriminant(a) == std::mem::discriminant(b);
    let find = |kind: WidgetViewKind| {
        let index = tile.panel.widgets.iter().position(|w| same(&w.kind, &kind)).unwrap();
        (tile.panel.widgets[index].size(), tile.widget_bounds(index).unwrap())
    };
    let declared = |(w, h): (u8, u8)| (f32::from(w) * GRID, f32::from(h) * GRID);
    for kind in [WidgetViewKind::LevelHistory, WidgetViewKind::Spectrum] {
        let (size, rect) = find(kind.clone());
        let (w, h) = declared(size);
        assert_eq!((rect.width, rect.height), (w + extra.width, h), "{kind:?} widens only");
    }
    let (size, scope) = find(WidgetViewKind::Scope {
        signal: loom_style::SignalRole::Audio,
    });
    assert_eq!((scope.width, scope.height), declared(size), "the scope keeps its size");
    let (size, xy) = find(WidgetViewKind::XyScope);
    let (w, h) = declared(size);
    assert_eq!(
        (xy.width, xy.height),
        (w, h + extra.height),
        "the XY scope grows taller only"
    );

    let rects: Vec<_> = (0..tile.panel.widgets.len())
        .filter_map(|i| tile.widget_bounds(i).map(|r| (i, r)))
        .collect();
    for (n, &(i, a)) in rects.iter().enumerate() {
        for &(j, b) in &rects[n + 1..] {
            assert!(a.intersection(b).is_none(), "widgets {i} and {j} overlap");
        }
    }
}

/// Each signal type maps to its role, and through the style definition to
/// the role table's colour, a different one for each type (visual-system.md,
/// Signal colours and shapes; ADR-0054). `SignalType::colour` is gone: the
/// colours live in the definition alone.
#[test]
fn each_signal_type_takes_its_role_colour() {
    use loom_style::{DARK, SignalRole};
    let expected = [
        (SignalType::Audio, SignalRole::Audio, DARK.roles.audio),
        (SignalType::Modulation, SignalRole::Modulation, DARK.roles.modulation),
        (SignalType::Pitch, SignalRole::Pitch, DARK.roles.pitch),
        (SignalType::Gate, SignalRole::Gate, DARK.roles.gate),
        (SignalType::Phase, SignalRole::Phase, DARK.roles.phase),
    ];
    for (signal, role, colour) in expected {
        assert_eq!(signal_role(signal), role, "{signal:?}");
        assert_eq!(DARK.signal(signal_role(signal)), colour, "{signal:?}");
    }
    let hex = |c: loom_ui_core::Color| {
        let byte = |v: f32| (v * 255.0).round() as u8;
        [byte(c.r), byte(c.g), byte(c.b)]
    };
    let colours: Vec<[u8; 3]> = expected.iter().map(|(_, _, c)| hex(*c)).collect();
    assert_eq!(
        colours,
        [
            [0x35, 0xE6, 0xF5],
            [0x83, 0x99, 0xFF],
            [0xEC, 0x85, 0x4D],
            [0xF6, 0xDE, 0x5F],
            [0x91, 0x54, 0xF2]
        ],
        "the role table's values"
    );
    for (i, a) in colours.iter().enumerate() {
        for b in &colours[i + 1..] {
            assert_ne!(a, b, "each type its own colour");
        }
    }
}

/// Each signal type takes rule 2's jack shape: Audio a circle, Modulation a
/// diamond, Pitch a pill, Gate a square, and Phase a ring with a hand
/// (visual-system.md, Signal colours and shapes).
#[test]
fn each_signal_type_takes_its_jack_shape() {
    for (signal, shape) in [
        (SignalType::Audio, PortShape::Circle),
        (SignalType::Modulation, PortShape::Diamond),
        (SignalType::Pitch, PortShape::Pill),
        (SignalType::Gate, PortShape::Square),
        (SignalType::Phase, PortShape::PhaseRing),
    ] {
        assert_eq!(signal_shape(signal), shape, "{signal:?}");
    }
}

/// Every port of an example patch's scene has the shape of its descriptor's
/// signal type, so a swapped mapping or a port built another way shows; a
/// port of an unknown module is drawn as a hollow circle in dim text, the
/// shape and colour of no type (visual-system.md, Jacks).
#[test]
fn every_port_draws_its_types_shape() {
    let mut app = crate::ui_test::open_app("polysynth.ron");
    let missing = ModuleId(100);
    app.session
        .controller
        .add_unknown_with_id(
            missing,
            loom_core::UnknownModule {
                kind: "future.effect@1".into(),
                params: BTreeMap::new(),
                ranges: BTreeMap::new(),
                data: Default::default(),
                inputs: vec!["in".into()],
                outputs: vec!["out".into()],
                parameters: Vec::new(),
            },
        )
        .unwrap();
    app.commit();
    let scene = &app.session.scene;
    let graph = app.session.controller.graph();
    let mut seen = BTreeSet::new();
    for module in scene.modules() {
        let Some(node) = graph.node(ModuleId(module.id)).filter(|_| !module.unknown) else {
            continue;
        };
        let sides = [
            (
                &module.inputs,
                node.descriptor.inputs.iter().map(|p| p.signal).collect::<Vec<_>>(),
            ),
            (
                &module.outputs,
                node.descriptor.outputs.iter().map(|p| p.signal).collect(),
            ),
        ];
        for (ports, signals) in sides {
            for (port, signal) in ports.iter().zip(signals) {
                assert_eq!(port.shape, signal_shape(signal), "module {} {}", module.id, port.label);
                seen.insert(format!("{:?}", port.shape));
            }
        }
    }
    assert_eq!(seen.len(), 5, "the patch shows every shape: {seen:?}");

    let style = loom_style::DARK;
    let unknown = scene.module(missing.0).expect("the unknown module's tile");
    assert!(unknown.unknown);
    let geometry = loom_canvas::scene_shapes(scene, &style);
    for output in [false, true] {
        let centre = scene
            .port_position(loom_canvas::PortRef {
                module: missing.0,
                output,
                index: 0,
            })
            .unwrap();
        let jack = geometry
            .iter()
            .find(|s| {
                let [x, y, w, h] = s.rect();
                (x + w * 0.5 - centre.x).abs() < 1e-3 && (y + h * 0.5 - centre.y).abs() < 1e-3
            })
            .expect("a jack at the port");
        assert_eq!(jack.border(), loom_ui::paint::packed(style.surfaces.text_dim));
        assert_eq!(jack.fill()[3], 0.0, "hollow");
        assert_eq!(jack.rect()[2], style.canvas.jack.circle, "a circle's size");
        assert_eq!(jack.radius(), style.canvas.jack.circle * 0.5, "round");
    }
}

/// One pointer target on a tile, as the target report lists it.
struct Target {
    /// The tile's title.
    tile: String,
    /// What it is: a port, a control, a piece of a control, a badge, the
    /// grip.
    what: String,
    /// Where a press takes it, in world units, which are pixels at 100%.
    hit: loom_ui_core::Rect,
}

/// Every pointer target on `m`, with the hit area a press finds.
fn targets_of(scene: &loom_canvas::Scene, m: &loom_canvas::ModuleView) -> Vec<Target> {
    use loom_canvas::WidgetViewKind as K;
    let style = &loom_style::DARK;
    let mut out = Vec::new();
    let mut add = |what: String, hit| {
        out.push(Target {
            tile: m.title.clone(),
            what,
            hit,
        })
    };
    for (i, port) in m.inputs.iter().enumerate() {
        add(format!("input {}", port.label), m.port_row(false, i));
    }
    for (i, port) in m.outputs.iter().enumerate() {
        add(format!("output {}", port.label), m.port_row(true, i));
        if let Some(badge) = scene.badge_target(m.id, i) {
            add(format!("badge of {}", port.label), badge);
        }
    }
    if let Some(grip) = loom_canvas::grip_target(m) {
        add("resize grip".into(), grip);
    }
    for (i, w) in m.panel.widgets.iter().enumerate() {
        let Some(rect) = m.widget_bounds(i).filter(|_| w.is_control()) else {
            continue;
        };
        match &w.kind {
            K::Range { vertical, .. } => {
                for (t, name) in [(0.25, "low"), (0.75, "high")] {
                    add(
                        format!("{} {name} handle", w.label),
                        loom_canvas::range_handle_target(rect, *vertical, t, style),
                    );
                }
            }
            K::Radio { options } => {
                for (o, option) in options.iter().enumerate() {
                    let hit = loom_canvas::option_bounds(&w.kind, rect, o, style).expect("an option");
                    add(format!("{} option {option}", w.label), hit);
                }
            }
            K::Segmented { options, .. } => {
                for (o, option) in options.iter().enumerate() {
                    add(
                        format!("{} segment {option}", w.label),
                        loom_canvas::segment_target(rect, o, options.len(), style),
                    );
                }
            }
            _ => add(format!("{} control", w.label), rect),
        }
    }
    out
}

/// The target report (visual-system.md, Module anatomy, Pointer targets;
/// #495 Part 2): every pointer target of every built-in module, and of the
/// `test.` modules for the widgets no built-in uses, is at least 24 × 24 px
/// at 100% zoom: each port's row, control, piece of a control, badge, and
/// grip. The list of exceptions is empty. Each tile lays out in the
/// anatomy's order: header, port rows, panel. Run with `--nocapture` to
/// print the table.
#[test]
fn every_pointer_target_is_at_least_24_px() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut rows = Vec::new();
    for (patch, test_modules) in [
        ("examples/dev/all-modules.ron", false),
        ("examples/dev/test-widgets.ron", true),
    ] {
        let mut args = crate::tests::app_args();
        args.patch = Some(root.join(patch));
        args.test_modules = test_modules;
        let app = crate::App::new(args);
        let scene = &app.session.scene;
        for m in scene.modules() {
            rows.extend(targets_of(scene, m));
            // The anatomy's order, top to bottom: the header, the port
            // rows, then the panel (visual-system.md, Module anatomy).
            let top = m.position.y + loom_canvas::HEADER;
            let rows_end = top + m.rows() as f32 * loom_canvas::ROW;
            for i in 0..m.panel.widgets.len() {
                if let Some(rect) = m.widget_bounds(i) {
                    assert!(rect.y >= rows_end, "{}: widget {i} above the port rows", m.title);
                }
            }
            let ports = (0..m.inputs.len()).map(|i| m.port_row(false, i));
            for row in ports.chain((0..m.outputs.len()).map(|i| m.port_row(true, i))) {
                assert!(row.y >= top && row.y + row.height <= rows_end, "{}", m.title);
            }
        }
    }
    let small: Vec<String> = rows
        .iter()
        .filter(|t| t.hit.width < loom_canvas::TARGET || t.hit.height < loom_canvas::TARGET)
        .map(|t| format!("{}: {} is {} × {}", t.tile, t.what, t.hit.width, t.hit.height))
        .collect();
    println!("| Tile | Target | Width | Height |\n|---|---|---|---|");
    for t in &rows {
        println!("| {} | {} | {} | {} |", t.tile, t.what, t.hit.width, t.hit.height);
    }
    assert!(small.is_empty(), "targets under 24 px:\n{}", small.join("\n"));
}

/// No tracked patch has two tiles that overlap, at its top level or inside
/// any sub-patch, after the tiles grew: the example and test patches and
/// the built-in library (visual-system.md, Module anatomy, the criterion on overlapping tiles).
/// It covers the patches with saved positions and those the auto layout
/// places.
#[test]
fn no_tracked_patch_has_overlapping_tiles() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut files = Vec::new();
    for dir in ["examples/patches", "examples/dev", "crates/loom-app/library"] {
        for entry in std::fs::read_dir(root.join(dir)).expect("a patch folder") {
            let path = entry.expect("an entry").path();
            if path.extension().is_some_and(|e| e == "ron") {
                files.push(path);
            }
        }
    }
    files.sort();
    assert!(files.len() > 10, "{files:?}");
    let mut overlaps = Vec::new();
    for file in &files {
        let mut args = crate::tests::app_args();
        args.patch = Some(file.clone());
        args.test_modules = true;
        let mut app = crate::App::new(args);
        let mut levels = vec![loom_patch::ModulePath::root()];
        while let Some(level) = levels.pop() {
            if !level.is_root() {
                let _ = app.send(crate::Message::OpenLevel(level.clone()));
            }
            let tiles = app.session.scene.modules();
            for (i, a) in tiles.iter().enumerate() {
                for b in &tiles[i + 1..] {
                    if a.bounds()
                        .intersection(b.bounds())
                        .is_some_and(|r| r.width > 0.0 && r.height > 0.0)
                    {
                        overlaps.push(format!(
                            "{}, level {:?}: {} overlaps {}",
                            file.display(),
                            level.0,
                            a.title,
                            b.title
                        ));
                    }
                }
                if a.hover.name.as_deref() == Some(loom_patch::SUBPATCH_KIND) {
                    let lid = *app
                        .session
                        .hierarchy
                        .path_of(ModuleId(a.id))
                        .0
                        .last()
                        .expect("a local id");
                    levels.push(level.child(lid));
                }
            }
        }
    }
    assert!(overlaps.is_empty(), "{}", overlaps.join("\n"));
}

/// A cable is drawn as the signal its output carries, whatever its input
/// expects, and a scope's line takes the colour of the cable into it, or
/// with none its port's (panels.md, Drawing the scope trace).
#[test]
fn a_cable_and_a_scope_show_the_signal_of_the_output() {
    let mut parts = loom_core::create_engine(loom_modules::registry(), loom_core::EngineConfig::default());
    let c = &mut parts.controller;
    let envelope = c.add_module("loom.mod.envelope").unwrap();
    let scope = c.add_module("loom.display.scope").unwrap();
    let shown = |c: &Controller| {
        let scene = build_flat(c, &BTreeMap::new(), &BTreeMap::new());
        let widgets = &scene.module(scope.0).unwrap().panel.widgets;
        let signal = widgets.iter().find_map(|w| match w.kind {
            WidgetViewKind::Scope { signal } => Some(signal),
            _ => None,
        });
        (signal.unwrap(), scene.cables().first().map(|cable| cable.signal))
    };
    assert_eq!(shown(c), (SignalRole::Audio, None), "its port's");
    let (from, to) = (
        c.output_ref(envelope, "out").unwrap(),
        c.input_ref(scope, "in").unwrap(),
    );
    c.connect(from, to).unwrap();
    assert_eq!(shown(c), (SignalRole::Modulation, Some(SignalRole::Modulation)));
    c.disconnect(to).unwrap();
    assert_eq!(shown(c), (SignalRole::Audio, None));
}

/// A known value is not rounded to the key step: 120.37 BPM stays 120.37. A
/// place with no known value still lands on a tenth of the step.
#[test]
fn a_known_value_is_not_rounded_to_the_key_step() {
    let tempo = ParamSpec {
        name: "tempo",
        label: "Tempo",
        description: "A test parameter.",
        min: 20.0,
        max: 300.0,
        default: 120.0,
        unit: "BPM",
        options: loom_core::ParamOptions::DEFAULT,
    }
    .key_step(1.0);
    let knob = WidgetKind::Knob;
    let position = tempo.normalize(120.37);
    assert_eq!(control_value(knob, &tempo, position, &[120.37]), 120.37);
    assert_eq!(control_value(knob, &tempo, position, &[]), 120.4);
}

/// No meter, scope, or face of a built-in module has hover text with an empty
/// first line, also where it draws no caption.
#[test]
fn every_display_has_a_first_line_of_hover_text() {
    let registry = loom_modules::registry();
    let (mut untitled, mut faces) = (0, 0);
    for d in registry.browsable() {
        let defaults: Vec<f32> = d.params.iter().map(|param| param.default).collect();
        for (w, view) in d.panel.widgets.iter().zip(panel_for(d, &defaults).widgets) {
            if w.face_spec().is_some() {
                faces += 1;
                assert_eq!(view.hover_title(), d.name, "{}", d.id);
            } else if w.shows_output() {
                untitled += usize::from(view.label.is_empty());
                assert!(!view.hover_title().is_empty(), "{}: {}", d.id, w.bind());
            }
        }
    }
    assert!(
        untitled > 0 && faces > 0,
        "a display draws no caption: {untitled} {faces}"
    );
}

/// For every registered module and every test module, the inspector's rows
/// and the tile's controls take the same drops, each read from what the app
/// builds: a row with a control on the tile takes one exactly when one of
/// those controls does, and a row with none takes one when its parameter
/// does. So reverting either path, or a new widget kind or schedule edit,
/// makes a tile and the inspector disagree here (#431, modulation.md, Which
/// rows accept a drop).
#[test]
fn tiles_and_inspector_rows_take_the_same_drops() {
    let mut args = crate::tests::app_args();
    args.test_modules = true;
    let mut app = crate::App::new(args);
    let registry = loom_modules::registry();
    let mut checked = 0;
    let mut seen = 0;
    for d in registry.iter().chain(loom_modules::test_modules::ALL.iter().copied()) {
        let before = app.session.selection.clone();
        app.add_module(d, Point::new(0.0, 0.0));
        if app.session.selection == before {
            // Refused, as a second Transport is: select the patch's own.
            let (id, _) = app
                .session
                .controller
                .graph()
                .nodes()
                .find(|(_, node)| node.descriptor.id == d.id)
                .unwrap_or_else(|| panic!("{} was refused and the patch has none", d.id));
            app.session.selection = BTreeSet::from([id.0]);
        }
        let mut selected = app.session.selection.iter().copied();
        let (Some(id), None) = (selected.next(), selected.next()) else {
            panic!("{}: one module selected", d.id);
        };
        let crate::inspector::Inspector::Module(model) = app.inspector_model() else {
            continue;
        };
        let tile = &app.session.scene.module(id).unwrap().panel;
        assert_eq!(tile.widgets.len(), d.panel.widgets.len(), "{}", d.id);
        seen += 1;
        for row in &model.params {
            let spec = &d.params[row.index];
            let on_tile: Vec<bool> = tile
                .widgets
                .iter()
                .zip(d.panel.widgets)
                .filter(|(_, widget)| widget.binds(spec.name))
                .map(|(shown, _)| shown.accepts_modulation())
                .collect();
            let expected = if on_tile.is_empty() {
                spec.takes_modulation()
            } else {
                on_tile.contains(&true)
            };
            assert_eq!(row.accepts_drop, expected, "{}: {} ({on_tile:?})", d.id, spec.name);
            checked += 1;
        }
    }
    let modules = registry.iter().count() + loom_modules::test_modules::ALL.len();
    assert!(
        seen == modules && checked > 150,
        "every module's rows were checked: {checked} rows, {seen} of {modules} modules"
    );
}

/// A step grid of more than one lane draws as a grid with no caption: its
/// hover text is its slot's, titled, since it draws no label. A grid of one
/// lane has its lane's name as its caption (panel-widgets.md, Step grid).
#[test]
fn a_step_grid_is_drawn_with_its_slots_hover_text() {
    let d = &loom_modules::test_modules::SEQUENCE;
    let values: Vec<f32> = d.params.iter().map(|p| p.default).collect();
    let tile = tile_of(d, &values);
    let grid = &tile.panel.widgets[1];
    let WidgetViewKind::Grid(view) = &grid.kind else {
        panic!("a grid: {:?}", grid.kind)
    };
    assert_eq!(view.lanes.len(), 4);
    assert_eq!(grid.label, "");
    assert_eq!(grid.hover.title, "Steps");
    assert_eq!(grid.hover.description, "Data for a test.");
    assert!(!grid.is_control());
    // A grid of one lane has its lane's name as its caption.
    let scale = &tile.panel.widgets[2];
    assert!(matches!(scale.kind, WidgetViewKind::Grid(_)));
    assert_eq!(scale.label, "Scale");
}

/// A step grid has no panel value: its cells are the data views', so the
/// values table holds the length knob beside it and nothing for the grid.
#[test]
fn a_step_grid_has_no_panel_value() {
    let parts = loom_core::create_engine(crate::registry(true), loom_core::EngineConfig::default());
    let mut controller = parts.controller;
    let module = controller.add_module("test.sequence").unwrap();
    controller.commit().unwrap();
    let mut values = PanelValues::new();
    update_panel_values(&mut values, &controller, &Hierarchy::flat(), &BTreeMap::new());
    let widgets = loom_modules::test_modules::SEQUENCE.panel.widgets;
    let knob = widgets.iter().position(|w| w.binds("length")).unwrap();
    assert!(values.get(module.0, knob).is_some(), "the knob");
    for (index, widget) in widgets.iter().enumerate() {
        if widget.data_slot().is_some() {
            assert!(values.get(module.0, index).is_none(), "grid {index}");
        }
    }
}

/// The tempo and time signature the app shows and steps rings by are the
/// ones set on the Transport's tile, at once: the controller's own
/// settings never hear the tile (module audit A-09).
#[test]
fn the_played_transport_is_the_transport_tiles() {
    let mut parts = loom_core::create_engine(loom_modules::registry(), loom_core::EngineConfig::default());
    let c = &mut parts.controller;
    let transport = c.add_module("loom.clock.transport").unwrap();
    c.commit().unwrap();
    c.set_param_named(transport, "tempo", 90.0).unwrap();
    c.set_param_named(transport, "beats", 6.0).unwrap();
    // `beat_unit`'s choices are 1, 2, 4, 8, and 16.
    c.set_param_named(transport, "beat_unit", 3.0).unwrap();
    assert_eq!(played_tempo(c), 90.0);
    assert_eq!(played_signature(c), loom_core::TimeSignature::new(6, 8));
}
