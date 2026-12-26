use super::*;

mod lists;
use lists::ROWS_OFF_CENTRE;

mod closing_up;
mod displays;
mod fork_layout;
mod labels_and_types;
mod layout;
mod live_values;
mod parts_layout;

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
        .flat_map(|when| when.conditions())
        .filter_map(|(param, _)| d.param_index(param));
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

/// A parameter for test descriptors.
const fn param(name: &'static str, min: f32, max: f32, default: f32, unit: &'static str) -> kudelma_core::ParamSpec {
    kudelma_core::ParamSpec {
        name,
        label: name,
        description: "A test parameter.",
        min,
        max,
        default,
        unit,
        options: kudelma_core::ParamOptions::DEFAULT,
    }
}

const CUTOFF: ParamSpec = param("cutoff", 20.0, 20_000.0, 1_000.0, "Hz").logarithmic();

/// The tile of a built-in module at its default settings, at the origin.
fn tile_of(d: &'static kudelma_core::ModuleDescriptor, values: &[f32]) -> ModuleView {
    ModuleView {
        size: None,
        unknown: false,
        voices: 1,
        id: 0,
        title: d.name.to_string(),
        hover: kudelma_canvas::HoverText::default(),
        choice_icon: None,
        icon: Some(d.family.icon()),
        position: Point::ORIGIN,
        inputs: d
            .inputs
            .iter()
            .map(|spec| port_view(spec.label, spec, d, &[], kudelma_core::Width::MONO))
            .collect(),
        outputs: d
            .outputs
            .iter()
            .map(|spec| port_view(spec.label, spec, d, &[], kudelma_core::Width::MONO))
            .collect(),
        panel: panel_for(d, values),
    }
}

/// Every built-in module's parameter values at their defaults, and again at
/// eight voices where it has a voice count, which changes its choices.
fn default_and_eight_voices(d: &kudelma_core::ModuleDescriptor) -> Vec<Vec<f32>> {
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

/// How far a line's letters reach above the middle of the line, below it
/// with letters such as p, and below it without, as a share of the text
/// size. Measured from drawn text on macOS ("Equal power" at 400%), rounded
/// outward.
const LETTERS: (f32, f32, f32) = (kudelma_style::text::ABOVE_MIDDLE, 0.57, 0.42);

/// True when the band a ring draws, `width` inward from a rounded rectangle,
/// meets `letters`, read at points a quarter of a unit apart.
fn band_meets(ring: kudelma_ui_core::Rect, radius: f32, width: f32, letters: kudelma_ui_core::Rect) -> bool {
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

/// Every built-in module's parameter values at their defaults, and again at
/// each choice of every parameter that decides what its panel shows
/// (ADR-0030), so that each control is shown in one of them.
fn default_and_every_mode(d: &kudelma_core::ModuleDescriptor) -> Vec<Vec<f32>> {
    let defaults: Vec<f32> = d.params.iter().map(|p| p.default).collect();
    let of_params = d.params.iter().filter_map(|p| p.options.shown_when);
    let of_widgets = d.panel.widgets.iter().filter_map(|w| w.shown_when);
    let mut modes: Vec<usize> = of_params
        .chain(of_widgets)
        .flat_map(|when| when.conditions())
        .map(|(param, _)| d.param_index(param).expect("a parameter"))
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

/// One caption of a tile: the widget it names.
struct Caption {
    /// The widget it names.
    widget: usize,
}

/// Every caption of a tile.
fn captions_of(tile: &ModuleView) -> Vec<Caption> {
    let mut captions = Vec::new();
    kudelma_canvas::for_each_tile_text(tile, &kudelma_style::DARK, |item| {
        if let kudelma_canvas::TextKind::Caption(widget) = item.kind {
            captions.push(Caption { widget });
        }
    });
    captions
}

/// Checks each value the control can have in its caption's place, and gives
/// how many show whole. A value that is cut goes in `cut`.
fn check_values(
    d: &'static kudelma_core::ModuleDescriptor,
    tile: &ModuleView,
    index: usize,
    spec: &kudelma_core::ParamSpec,
    cut: &mut std::collections::BTreeSet<(&'static str, &'static str)>,
) -> usize {
    let style = &kudelma_style::DARK;
    let mut whole = 0;
    let mut ports = Vec::new();
    kudelma_canvas::for_each_tile_text(tile, style, |item| {
        if matches!(item.kind, kudelma_canvas::TextKind::Port(_)) {
            ports.push((item.bounds(), ()));
        }
    });
    kudelma_canvas::for_each_tile_text(tile, style, |item| {
        if item.kind != kudelma_canvas::TextKind::Caption(index) {
            return;
        }
        for step in 0..=200u8 {
            let value = spec.clamp(spec.denormalize(f32::from(step) / 200.0));
            let ranged = spec
                .load_range(None, value)
                .map_or(*spec, |(range, _)| spec.in_range(range));
            let text = crate::param::format(&ranged, value);
            // A unit that does not fit is left out; a digit never is.
            let text = item.fit_value(tile, style, &text);
            // A cut keeps the digits, "Da… 100", so look for the mark.
            if text.contains('…') {
                cut.insert((d.id, spec.name));
                continue;
            }
            let x = item.replacement_anchor(tile, style, &text).x;
            let half = kudelma_canvas::text_width(&text, item.size) * 0.5;
            assert!(x - half >= 2.5 && x + half <= tile.width() - 2.5, "{}: {text}", d.id);
            assert!((x - item.anchor.x).abs() <= 4.0, "{}: {text} moves far", d.id);
            // Its plate may cover the captions beside it, but stays inside
            // the tile and meets no port label and no other control's focus
            // ring (designer, 2026-12-21).
            let plate = item.value_plate(tile, style, &text);
            let inside = tile.bounds().expand(-style.canvas.tile.edge);
            assert!(
                plate.x >= inside.x && plate.x + plate.width <= inside.x + inside.width,
                "{} {}: {text}'s plate {plate:?} leaves the tile",
                d.id,
                spec.name
            );
            for (port, _) in ports.iter() {
                assert!(
                    !plate.intersects(*port),
                    "{} {}: {text}'s plate covers a port label",
                    d.id,
                    spec.name
                );
            }
            for (other, widget) in tile.panel.widgets.iter().enumerate() {
                if other == index || widget.hidden || !widget.is_control() {
                    continue;
                }
                let Some(cell) = tile.widget_bounds(other) else {
                    continue;
                };
                // The plate's room past the text, that is: the text itself
                // keeps at least its own cell, as before the plate.
                let (ring, _) = kudelma_canvas::focus_ring(&widget.kind, cell, style);
                let pads = [
                    kudelma_ui_core::Rect {
                        width: x - half - plate.x,
                        ..plate
                    },
                    kudelma_ui_core::Rect {
                        x: x + half,
                        width: plate.x + plate.width - x - half,
                        ..plate
                    },
                ];
                assert!(
                    pads.iter().all(|pad| pad.width <= 0.01 || !pad.intersects(ring)),
                    "{} {}: {text}'s plate meets {}'s focus ring",
                    d.id,
                    spec.name,
                    widget.label
                );
            }
            whole += 1;
        }
    });
    whole
}

/// The row a widget belongs to: its own grid row, except that a number one
/// grid row below a row of knobs joins that row. It stands lower so its
/// caption is level with their dials and its box with their captions, and
/// the two grid rows read as one (panels.md, Panel layout, principle 7). A
/// number there cannot sit under a knob, which is 3 rows high, so it is
/// beside them.
fn row_of(panel: &kudelma_core::Panel, widget: &kudelma_core::Widget) -> u8 {
    let beside_knobs = matches!(widget.kind, WidgetKind::Number { .. })
        && panel
            .widgets
            .iter()
            .any(|w| w.kind == WidgetKind::Knob && w.y + 1 == widget.y);
    if beside_knobs { widget.y - 1 } else { widget.y }
}

/// Builds the actual scene and gives each slot one visit per end, with
/// room for the two ordinary ends at the head and tail of a chain.
fn check_slot_scene(text: &str, slots: usize, cables: usize, other_modules: usize) {
    let patch = kudelma_patch::Patch::from_ron(text).unwrap();
    let loaded = crate::Loaded::read(
        kudelma_core::EngineConfig::default(),
        false,
        crate::Source::Recovered(Box::new(patch)),
        &kudelma_patch::NoLibrary,
    )
    .unwrap();
    let (scene, follows) = kudelma_patch::hierarchy::behind::test_support::with_follow_budget(2 * slots + 2, || {
        build(
            &loaded.controller,
            &loaded.hierarchy,
            &kudelma_patch::ModulePath::root(),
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

/// Where widget `index` sat on a resized tile under the growth rule before
/// the far-edge rule (#637), kept here so the test below can show that no
/// built-in panel changed. The lowest trace display took the extra height,
/// every trace display took the extra width, a widget below the lowest one
/// moved down, and a meter grew as far as no widget stopped it, also when it
/// moved.
fn bounds_before_637(tile: &ModuleView, index: usize) -> Option<kudelma_ui_core::Rect> {
    use kudelma_canvas::{GRID, WidgetViewKind};
    use kudelma_ui_core::{Rect, Size};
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
    // A control right of the display moves with its edge, beside it or not.
    let moved = !widget.kind.draws_a_trace()
        && (0..widgets.len())
            .filter(|&i| !widgets[i].hidden && widgets[i].kind.draws_a_trace())
            .any(|i| widget.x >= widgets[i].x + widgets[i].size().0);
    let pushed = lowest.is_some_and(|d| widget.y >= widgets[d].y + widgets[d].size().1);
    let origin = tile.panel_origin();
    // A row half a unit right stands there under either rule (panels.md, Half a unit).
    let half = if tile.panel.half_right.contains(&widget.y) {
        GRID * 0.5
    } else {
        0.0
    };
    Some(Rect::new(
        Point::new(
            origin.x + f32::from(widget.x) * GRID + half + if moved { extra.width } else { 0.0 },
            origin.y + f32::from(widget.y) * GRID + if pushed { extra.height } else { 0.0 },
        ),
        Size::new(f32::from(w) * GRID + grow.width, f32::from(h) * GRID + grow.height),
    ))
}

/// A scene with one tile of each kind in `kinds`, every one resized to
/// `size` grid units, or its minimum if that is larger. Returns the scene
/// and the module IDs, in order.
fn resized_tiles(kinds: &[&'static kudelma_core::ModuleDescriptor], size: (u8, u8)) -> (Scene, Vec<u32>) {
    let mut parts = kudelma_core::create_engine(crate::registry(true), kudelma_core::EngineConfig::default());
    let c = &mut parts.controller;
    let ids: Vec<u32> = kinds.iter().map(|&kind| c.add_module(kind).unwrap().0).collect();
    c.commit().unwrap();
    let sizes = ids.iter().map(|&id| (id, size)).collect();
    (build_flat(c, &BTreeMap::new(), &sizes), ids)
}

/// One pointer target on a tile, as the target report lists it.
struct Target {
    /// The tile's title.
    tile: String,
    /// What it is: a port, a control, a piece of a control, a badge, the
    /// grip.
    what: String,
    /// Where a press takes it, in world units, which are pixels at 100%.
    hit: kudelma_ui_core::Rect,
}

/// Every pointer target on `m`, with the hit area a press finds.
fn targets_of(scene: &kudelma_canvas::Scene, m: &kudelma_canvas::ModuleView) -> Vec<Target> {
    use kudelma_canvas::WidgetViewKind as K;
    let style = &kudelma_style::DARK;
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
    if let Some(grip) = kudelma_canvas::grip_target(m) {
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
                        kudelma_canvas::range_handle_target(rect, *vertical, t, style),
                    );
                }
            }
            _ => add(format!("{} control", w.label), rect),
        }
    }
    out
}

/// A row is a row of knobs only while a knob in it shows: Drum's Instrument
/// list names itself below, level with Snares and Tension, on a snare drum,
/// and above, as in a row of boxes, on a tom, which hides them (panels.md,
/// rule 3).
#[test]
fn a_row_without_its_knobs_names_its_boxes_above() {
    let d = &kudelma_modules::acoustic::DRUM;
    let side = |instrument: f32| {
        let mut values: Vec<f32> = d.params.iter().map(|p| p.default).collect();
        values[d.param_index("instrument").expect("instrument")] = instrument;
        let panel = panel_for(d, &values);
        let list = panel
            .widgets
            .iter()
            .find(|w| w.label == "Instrument")
            .expect("the list");
        list.kind.name_side()
    };
    assert_eq!(
        side(3.0),
        kudelma_canvas::NameSide::Below,
        "a snare drum shows its knobs"
    );
    assert_eq!(side(1.0), kudelma_canvas::NameSide::Above, "a tom hides them");
}

/// A horizontal range in a row of dials names itself below, level with
/// their names: Random's Range beside Walk and Glide. A range in a row with
/// no dial keeps its name above, as Note Split's (panels.md, rule 3;
/// panel-widgets.md, Range).
#[test]
fn a_range_in_a_row_of_dials_names_itself_below() {
    let side = |d: &ModuleDescriptor, label: &str| {
        let panel = panel_view(d);
        let range = panel.widgets.iter().find(|w| w.label == label).expect(label);
        range.kind.name_side()
    };
    assert_eq!(
        side(&kudelma_modules::rand::RANDOM, "Range"),
        kudelma_canvas::NameSide::Below
    );
    assert_eq!(
        side(&kudelma_modules::note::FILTER, "Notes"),
        kudelma_canvas::NameSide::Above
    );
}
