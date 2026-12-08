use super::*;
use crate::scene::{ModuleView, PanelView, WidgetView};
use loom_ui::paint::packed;

fn scene() -> Scene {
    scene_with(vec![
        (WidgetViewKind::Knob { steps: 0 }, 0),
        (WidgetViewKind::Toggle, 3),
        (
            WidgetViewKind::Radio {
                options: vec!["a".into(), "b".into(), "c".into()],
            },
            6,
        ),
    ])
}

/// One module whose panel holds `widgets`, each at its grid column.
fn scene_with(widgets: Vec<(WidgetViewKind, u8)>) -> Scene {
    scene_of(widgets, false)
}

/// [`scene_with`], with every widget inert when `inert`: a control with
/// nothing behind it, as on an empty slot.
fn scene_of(widgets: Vec<(WidgetViewKind, u8)>, inert: bool) -> Scene {
    let widget = |(kind, x)| WidgetView {
        takes_modulation: crate::scene::tests::takes_modulation(&kind),
        kind,
        x,
        y: 0,
        label: String::new(),
        hover: crate::scene::HoverText::default(),
        hidden: false,
        exposed: false,
        inert,
        given_size: None,
    };
    Scene::new(
        vec![ModuleView {
            size: None,
            unknown: false,
            voices: 1,
            id: 1,
            title: String::new(),
            hover: crate::scene::HoverText::default(),
            icon: None,
            position: Point::ORIGIN,
            inputs: Vec::new(),
            outputs: Vec::new(),
            panel: PanelView {
                width: 9,
                height: 4,
                widgets: widgets.into_iter().map(widget).collect(),
                ..PanelView::default()
            },
        }],
        Vec::new(),
    )
}

/// A control with nothing behind it, such as a surface control bound to
/// an empty slot, shows no value: a knob keeps its track and body but no
/// value arc or pointer, and a fader keeps its track but no fill or
/// handle (sub-patches.md, Empty slots).
#[test]
fn a_dimmed_knob_and_fader_show_no_value() {
    let scene = scene_with(vec![
        (WidgetViewKind::Knob { steps: 0 }, 0),
        (
            WidgetViewKind::Fader {
                vertical: true,
                steps: 0,
            },
            3,
        ),
    ]);
    let style = loom_style::DARK;
    let build = |dimmed: bool| {
        let mut values = PanelValues::new();
        for index in 0..2 {
            values.set(
                1,
                index,
                WidgetValue {
                    position: 0.7,
                    dimmed,
                    ..WidgetValue::default()
                },
            );
        }
        ControlGeometry::build(&scene, &values, crate::Steps::default(), &style)
    };
    let value = packed(style.roles.value);
    let shown = build(false);
    assert!(
        shown.arcs.iter().any(|a| a.colour() == value),
        "a live knob shows its value arc"
    );
    assert!(
        shown.shapes.iter().any(|s| s.fill() == value),
        "a live fader shows its fill"
    );

    let dimmed = build(true);
    assert_eq!(dimmed.arcs.len(), 1, "only the knob's track");
    assert!(dimmed.arcs.iter().all(|a| a.colour() != value));
    assert!(
        dimmed.shapes.iter().all(|s| s.fill() != value),
        "no fader fill and no knob pointer"
    );
    // The pointer, the fill, and the handle go; a veil goes over each.
    let veil = packed(Color {
        a: 0.6,
        ..style.surfaces.tile
    });
    assert_eq!(dimmed.shapes.iter().filter(|s| s.fill() == veil).count(), 2);
    assert_eq!(shown.shapes.len() - 3 + 2, dimmed.shapes.len());
}

/// The mark of an exposed widget is drawn over the widget, so a display that
/// fills its cell does not cover it (panels.md, Seeing the link).
#[test]
fn the_exposed_mark_is_over_its_widget() {
    let style = loom_style::DARK;
    for kind in [
        WidgetViewKind::Knob { steps: 0 },
        WidgetViewKind::Light,
        WidgetViewKind::Readout { width: 3 },
        WidgetViewKind::Scope {
            signal: loom_style::SignalRole::Audio,
        },
    ] {
        let mut scene = scene_with(vec![(kind.clone(), 0)]);
        let plain = ControlGeometry::build(&scene, &PanelValues::new(), crate::Steps::default(), &style);
        let mut modules = scene.modules().to_vec();
        modules[0].panel.widgets[0].exposed = true;
        scene = Scene::new(modules, Vec::new());
        let marked = ControlGeometry::build(&scene, &PanelValues::new(), crate::Steps::default(), &style);
        assert_eq!(marked.shapes.len(), plain.shapes.len() + 1, "{kind:?}");
        let last = marked.shapes.last().expect("the mark");
        assert_eq!(last.fill(), packed(style.surfaces.text_dim), "{kind:?}");
    }
    // A scope's mark sits on the canvas's fill.
    let contrast = loom_style::measure::contrast_ratio(style.surfaces.text_dim, style.surfaces.canvas);
    assert!(contrast >= 3.0, "{contrast}");
}

#[test]
fn values_change_only_the_control_geometry() {
    let scene = scene();
    let style = loom_style::DARK;
    let mut values = PanelValues::new();
    let before = ControlGeometry::build(&scene, &values, crate::Steps::default(), &style);
    let scene_generation = scene.generation();

    values.set(
        1,
        0,
        WidgetValue {
            position: 0.5,
            text: "0.5".into(),
            ..WidgetValue::default()
        },
    );
    let after = ControlGeometry::build(&scene, &values, crate::Steps::default(), &style);
    // The scene, and so the tile, port, and cable buffers, did not change.
    assert_eq!(scene.generation(), scene_generation);
    assert_ne!(after.key, before.key);
    // The knob's value arc grew from its start cap to half its sweep.
    assert_eq!(after.arcs.len(), before.arcs.len());
    assert!(
        (before.arcs[1].sweep() - loom_style::DARK.canvas.knob.sweep * loom_style::DARK.canvas.knob.start_cap).abs()
            < 1e-6
    );
    assert!((after.arcs[1].sweep() - loom_style::DARK.canvas.knob.sweep * 0.5).abs() < 1e-6);
}

/// A knob at its minimum still draws an orange start cap, so it reads as
/// live; at its maximum it draws the whole arc (visual-system.md,
/// Knobs).
#[test]
fn a_knob_at_its_minimum_shows_a_start_cap() {
    let scene = scene();
    let style = loom_style::DARK;
    let value_arc = |position: f32| {
        let mut values = PanelValues::new();
        values.set(
            1,
            0,
            WidgetValue {
                position,
                ..WidgetValue::default()
            },
        );
        ControlGeometry::build(&scene, &values, crate::Steps::default(), &style).arcs[1]
    };
    let low = value_arc(0.0);
    assert_eq!(low.colour(), packed(style.roles.value), "in the value colour");
    assert!(low.sweep() > 0.0, "a start cap at 0");
    assert!(
        (value_arc(1.0).sweep() - loom_style::DARK.canvas.knob.sweep).abs() < 1e-6,
        "the whole arc at 1"
    );
}

fn modulated(position: f32, modulation: ModulationMark) -> WidgetValue {
    WidgetValue {
        position,
        modulation,
        ..WidgetValue::default()
    }
}

/// The modulation mark on widget `index`, if it is drawn.
fn dot(geometry: &ControlGeometry, scene: &Scene, index: usize) -> Option<Shape> {
    let module = &scene.modules()[0];
    let kind = &module.panel.widgets[index].kind;
    let c = modulation_dot_centre(kind, module.widget_bounds(index).unwrap(), &loom_style::DARK);
    let want = [
        c.x - loom_style::DARK.canvas.controls.modulation_dot,
        c.y - loom_style::DARK.canvas.controls.modulation_dot,
        2.0 * loom_style::DARK.canvas.controls.modulation_dot,
        2.0 * loom_style::DARK.canvas.controls.modulation_dot,
    ];
    geometry.shapes.iter().find(|s| s.rect() == want).copied()
}

#[test]
fn a_knob_range_draws_one_arc_and_no_dot() {
    let scene = scene();
    let style = loom_style::DARK;
    let mut values = PanelValues::new();
    values.set(1, 0, modulated(0.5, ModulationMark::None));
    let plain = ControlGeometry::build(&scene, &values, crate::Steps::default(), &style);
    values.set(1, 0, modulated(0.5, ModulationMark::Range { low: 0.25, high: 0.75 }));
    let ranged = ControlGeometry::build(&scene, &values, crate::Steps::default(), &style);
    assert_eq!(ranged.arcs.len(), plain.arcs.len() + 1);
    let arc = ranged.arcs.last().unwrap();
    let expected = ArcShape::new(
        knob_centre(scene.modules()[0].widget_bounds(0).unwrap(), &loom_style::DARK),
        loom_style::DARK.canvas.knob.range_radius,
        loom_style::DARK.canvas.knob.range_arc,
        loom_style::DARK.canvas.knob.start + loom_style::DARK.canvas.knob.sweep * 0.25,
        loom_style::DARK.canvas.knob.sweep * 0.5,
        style.roles.assignment,
    );
    assert_eq!(bytemuck::bytes_of(arc), bytemuck::bytes_of(&expected));
    assert!(dot(&ranged, &scene, 0).is_none());
}

#[test]
fn dots_show_on_knobs_without_a_range_and_on_toggles_and_radios() {
    let colour = packed(loom_style::DARK.roles.assignment);
    let clear = packed(Color::TRANSPARENT);
    let scene = scene();
    let style = loom_style::DARK;
    let mut values = PanelValues::new();
    values.set(1, 0, modulated(0.5, ModulationMark::Dot));
    values.set(1, 1, modulated(0.0, ModulationMark::Dot));
    values.set(1, 2, modulated(1.0, ModulationMark::Dot));
    let lit = ControlGeometry::build(&scene, &values, crate::Steps::default(), &style);
    for index in 0..3 {
        let mark = dot(&lit, &scene, index).expect("a dot");
        assert_eq!((mark.fill(), mark.border_width()), (colour, 0.0), "widget {index}");
    }
    // No range arc on the knob: only its track and value arc.
    assert_eq!(lit.arcs.len(), 2);

    for index in 0..3 {
        values.set(1, index, modulated(0.0, ModulationMark::Ring));
    }
    // Every assignment off: a hollow ring in the full colour, the same
    // size, so it keeps its contrast and differs by shape.
    let off = ControlGeometry::build(&scene, &values, crate::Steps::default(), &style);
    for index in 0..3 {
        let ring = dot(&off, &scene, index).expect("a ring");
        assert_eq!(
            (ring.fill(), ring.border(), ring.border_width()),
            (clear, colour, loom_style::DARK.canvas.knob.ring),
            "widget {index}"
        );
    }
    // Nothing modulated, no dots.
    let plain = ControlGeometry::build(&scene, &PanelValues::new(), crate::Steps::default(), &style);
    assert!((0..3).all(|index| dot(&plain, &scene, index).is_none()));
}

/// A vertical fader's modulation dot stands beside its track, clear of its
/// handle at both ends of the travel and inside its cell, on a fader of 2
/// and of 3 units.
#[test]
fn a_faders_modulation_dot_is_clear_of_its_handle_at_both_ends() {
    let style = &loom_style::DARK;
    let kind = WidgetViewKind::Fader {
        vertical: true,
        steps: 0,
    };
    let reach = style.canvas.controls.modulation_dot;
    for units in [2.0, 3.0] {
        let rect = Rect::new(Point::ORIGIN, Size::new(units * GRID, 6.0 * GRID));
        let dot = modulation_dot_centre(&kind, rect, style);
        assert!(dot.x + reach <= rect.width, "{units} units: {dot:?}");
        for t in [0.0, 1.0] {
            let handle = fader_handle(rect, true, t, style);
            let near = Point::new(
                dot.x.clamp(handle.x, handle.x + handle.width),
                dot.y.clamp(handle.y, handle.y + handle.height),
            );
            let away = (near.x - dot.x).hypot(near.y - dot.y);
            assert!(away > reach, "{units} units at {t}: {away}");
        }
    }
}

#[test]
fn a_knob_focus_ring_clears_the_range_arc_and_the_caption() {
    let rect = Rect::new(Point::ORIGIN, Size::new(3.0 * GRID, 3.0 * GRID));
    let c = knob_centre(rect, &loom_style::DARK);
    let (ring, corner) = focus_ring(&WidgetViewKind::Knob { steps: 0 }, rect, &loom_style::DARK);
    // Signed distance from a point to the ring's outline: negative inside.
    let outline = |p: Point| {
        let qx = (p.x - ring.center_x()).abs() - (ring.width * 0.5 - corner);
        let qy = (p.y - ring.center_y()).abs() - (ring.height * 0.5 - corner);
        qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - corner
    };
    // The keyboard focus border (1.5) and the MIDI learn border (2.5)
    // are drawn inside the outline. Neither may reach the arc.
    let arc_outer = loom_style::DARK.canvas.knob.range_radius + 0.75;
    for step in 0..=270 {
        let angle = loom_style::DARK.canvas.knob.start + loom_style::DARK.canvas.knob.sweep * step as f32 / 270.0;
        let p = Point::new(c.x + arc_outer * angle.sin(), c.y - arc_outer * angle.cos());
        let gap = -outline(p);
        assert!(gap >= 2.5 - 1e-4, "learn border reaches the arc at {angle}: gap {gap}");
    }
    // `a_control_focused_by_keyboard_has_a_ring_clear_of_its_caption`
    // checks the caption.
    // Inside the cell's width.
    assert!(ring.x >= rect.x && ring.x + ring.width <= rect.x + rect.width);
}

#[test]
fn modulation_changes_only_the_control_geometry() {
    // Depth, polarity, and on/off reach the canvas as a new mark. Like a
    // value, it rebuilds only the controls (ADR-0010).
    let scene = scene();
    let style = loom_style::DARK;
    let scene_generation = scene.generation();
    let mut values = PanelValues::new();
    values.set(1, 0, modulated(0.5, ModulationMark::Range { low: 0.5, high: 0.75 }));
    let before = ControlGeometry::build(&scene, &values, crate::Steps::default(), &style);
    values.set(1, 0, modulated(0.5, ModulationMark::Ring));
    let after = ControlGeometry::build(&scene, &values, crate::Steps::default(), &style);
    assert_eq!(scene.generation(), scene_generation);
    assert_eq!(after.key.generations[0], before.key.generations[0]);
    assert_ne!(after.key.generations[1], before.key.generations[1]);
}

/// A knob with a live value gets one dot on its range arc, at the knob
/// angle of that value. Only the controls rebuild when it moves.
#[test]
fn the_live_value_is_a_dot_on_the_range_arc() {
    let scene = scene();
    let style = loom_style::DARK;
    let mut values = PanelValues::new();
    let range = ModulationMark::Range { low: 0.25, high: 0.75 };
    values.set(1, 0, modulated(0.5, range));
    let without = ControlGeometry::build(&scene, &values, crate::Steps::default(), &style);
    values.set(
        1,
        0,
        WidgetValue {
            live: Some(1.0),
            ..modulated(0.5, range)
        },
    );
    let with = ControlGeometry::build(&scene, &values, crate::Steps::default(), &style);
    assert_eq!(with.shapes.len(), without.shapes.len() + 1);
    assert_eq!(
        with.key.generations[0], without.key.generations[0],
        "the scene is not rebuilt"
    );
    // At 0 and 1 the dot sits at the ends of the sweep, down left and
    // down right, on the range radius; at 0.5 straight up.
    let c = Point::ORIGIN;
    let (low, mid, high) = (
        live_dot_centre(c, 0.0, &loom_style::DARK),
        live_dot_centre(c, 0.5, &loom_style::DARK),
        live_dot_centre(c, 1.0, &loom_style::DARK),
    );
    assert!(low.x < 0.0 && low.y > 0.0);
    assert!(high.x > 0.0 && high.y > 0.0);
    assert!(mid.x.abs() < 1e-4 && (mid.y + loom_style::DARK.canvas.knob.range_radius).abs() < 1e-4);
}

#[test]
fn setting_the_same_value_keeps_the_generation() {
    let mut values = PanelValues::new();
    let value = WidgetValue {
        position: 0.25,
        ..WidgetValue::default()
    };
    values.set(1, 0, value.clone());
    let generation = values.generation();
    values.set(1, 0, value);
    assert_eq!(values.generation(), generation);
}

#[test]
fn knob_drag_is_200_pixels_and_fine_with_shift() {
    let knob_drag = |position, dy: f32, fine| ValueDrag::KNOB.moved(position, -dy, fine);
    // Up is negative screen y.
    assert_eq!(knob_drag(0.0, -100.0, false), 0.5);
    assert!((knob_drag(0.0, -100.0, true) - 0.05).abs() < 1e-6);
    assert_eq!(knob_drag(0.9, -100.0, false), 1.0);
    assert_eq!(knob_drag(0.1, 100.0, false), 0.0);
}

#[test]
fn knob_steps() {
    assert!((knob_step(0.5, true, false, 0) - 0.51).abs() < 1e-6);
    assert!((knob_step(0.5, false, true, 0) - 0.499).abs() < 1e-6);
    // A whole-number parameter from 0 to 16 steps by 1/16.
    assert_eq!(knob_step(0.5, true, false, 16), 0.5625);
    assert_eq!(knob_step(1.0, true, false, 0), 1.0);
}

/// A meter's bar is light on below -12 dB, its middle zone's own colour
/// up to -3 dB, and the warning red above. The middle zone is a level, not
/// an edit, so it reads `canvas.meter_mid`, which a restyle can set apart
/// from the editable value's orange (visual-system.md, Status messages).
#[test]
fn meter_colours_follow_the_decibel_zones() {
    let style = loom_style::DARK;
    assert_eq!(meter_colour(level_of_db(-30.0), &style), style.roles.light_on);
    assert_eq!(meter_colour(level_of_db(-6.0), &style), style.canvas.meter_mid);
    assert_eq!(meter_colour(level_of_db(-1.0), &style), style.roles.warning);
    let mut apart = style.clone();
    apart.canvas.meter_mid = style.roles.light_on;
    assert_eq!(meter_colour(level_of_db(-6.0), &apart), style.roles.light_on);
    assert_eq!(apart.roles.value, style.roles.value, "the value's orange stays");
}

#[test]
fn the_peak_line_is_never_below_the_bar() {
    let meter = Scene::new(
        vec![ModuleView {
            size: None,
            unknown: false,
            voices: 1,
            id: 1,
            title: String::new(),
            hover: crate::scene::HoverText::default(),
            icon: None,
            position: Point::ORIGIN,
            inputs: Vec::new(),
            outputs: Vec::new(),
            panel: PanelView {
                width: 3,
                height: 6,
                widgets: vec![WidgetView {
                    kind: WidgetViewKind::Meter {
                        zero: 0.0,
                        clips: false,
                    },
                    x: 0,
                    y: 0,
                    label: String::new(),
                    hover: crate::scene::HoverText::default(),
                    hidden: false,
                    exposed: false,
                    inert: false,
                    given_size: None,
                    takes_modulation: false,
                }],
                ..PanelView::default()
            },
        }],
        Vec::new(),
    );
    let mut values = PanelValues::new();
    // A stale peak below the RMS level.
    values.set(
        1,
        0,
        WidgetValue {
            position: 0.8,
            peak: 0.2,
            ..WidgetValue::default()
        },
    );
    let geometry = ControlGeometry::build(&meter, &values, crate::Steps::default(), &loom_style::DARK);
    // Track, bar, peak line.
    assert_eq!(geometry.shapes.len(), 3);
    let bar = geometry.shapes[1].rect();
    let line = geometry.shapes[2].rect();
    assert!(
        line[1] + line[3] * 0.5 <= bar[1] + 0.01,
        "peak line {line:?} below bar {bar:?}"
    );
}

/// Stereo meters draw independent bars, including a silent right side.
#[test]
fn stereo_meter_draws_two_tracks() {
    let meter = Scene::new(
        vec![ModuleView {
            id: 1,
            title: String::new(),
            hover: crate::scene::HoverText::default(),
            icon: None,
            position: Point::ORIGIN,
            size: None,
            unknown: false,
            voices: 1,
            inputs: Vec::new(),
            outputs: Vec::new(),
            panel: PanelView {
                width: 3,
                height: 6,
                widgets: vec![WidgetView {
                    kind: WidgetViewKind::Meter {
                        zero: 0.0,
                        clips: false,
                    },
                    x: 0,
                    y: 0,
                    label: String::new(),
                    hover: crate::scene::HoverText::default(),
                    hidden: false,
                    exposed: false,
                    inert: false,
                    given_size: None,
                    takes_modulation: false,
                }],
                ..PanelView::default()
            },
        }],
        Vec::new(),
    );
    let mut values = PanelValues::new();
    values.set(
        1,
        0,
        WidgetValue {
            position: 0.8,
            peak: 0.9,
            right: Some((0.0, 0.0)),
            ..WidgetValue::default()
        },
    );
    let shapes = ControlGeometry::build(&meter, &values, crate::Steps::default(), &loom_style::DARK).shapes;
    assert_eq!(shapes.len(), 4, "two tracks and the left bar and peak");
    assert!(shapes[0].rect()[0] < shapes[3].rect()[0]);
}

/// Each option takes two grid rows under the label row, so each is a
/// 24 px target at 100% zoom (visual-system.md, Module anatomy).
#[test]
fn radio_rows() {
    let rect = Rect::new(Point::ORIGIN, Size::new(6.0 * GRID, 7.0 * GRID));
    assert_eq!(radio_option(rect, 3, Point::new(5.0, 5.0)), None);
    assert_eq!(radio_option(rect, 3, Point::new(5.0, GRID + 1.0)), Some(0));
    assert_eq!(radio_option(rect, 3, Point::new(5.0, 3.0 * GRID - 1.0)), Some(0));
    assert_eq!(radio_option(rect, 3, Point::new(5.0, 3.0 * GRID + 1.0)), Some(1));
    assert_eq!(radio_option(rect, 3, Point::new(5.0, 5.0 * GRID + 1.0)), Some(2));
    assert_eq!(radio_option(rect, 3, Point::new(5.0, 7.0 * GRID + 1.0)), None);
    const { assert!(2.0 * GRID >= crate::scene::TARGET) };
}

/// A result preview is one joined line of equal-width pieces inside its
/// frame, not a box per sample, so it stays smooth when zoomed and a
/// steep step is a line, not a stair (#455).
#[test]
fn a_result_preview_is_one_joined_line() {
    let mut module = scene().modules()[0].clone();
    module.panel = PanelView {
        width: 9,
        height: 6,
        widgets: vec![WidgetView {
            kind: WidgetViewKind::Shape {
                width: 9,
                signal: None,
                decorative: false,
            },
            x: 0,
            y: 0,
            label: "Shape".into(),
            hover: crate::scene::HoverText::default(),
            hidden: false,
            exposed: false,
            inert: false,
            given_size: None,
            takes_modulation: false,
        }],
        ..PanelView::default()
    };
    let scene = Scene::new(vec![module], Vec::new());
    let mut values = PanelValues::new();
    let samples = vec![0.0, 0.0, 1.0, 1.0, 0.5];
    values.set(
        1,
        0,
        WidgetValue {
            shape: samples.clone(),
            ..WidgetValue::default()
        },
    );
    let geometry = ControlGeometry::build(&scene, &values, crate::Steps::default(), &loom_style::DARK);

    // The frame is the only shape; the curve is all lines.
    assert_eq!(geometry.shapes.len(), 1);
    assert_eq!(geometry.lines.len(), samples.len() - 1);
    for pair in geometry.lines.windows(2) {
        assert_eq!(pair[0].ends().1, pair[1].ends().0, "the pieces join");
    }
    assert!(
        geometry
            .lines
            .iter()
            .all(|line| line.width() == loom_style::DARK.canvas.controls.preview_line)
    );
    // The step from 0 to 1 is one straight piece from the bottom of the
    // plot to its top.
    let (from, to) = geometry.lines[1].ends();
    assert!(from.y > to.y + 10.0, "the step rises");
    assert!((to.x - from.x) > 0.0, "the step moves right as it rises");
    // With no output bound, the line is in the dim text.
    let style = loom_style::DARK;
    assert_eq!(geometry.lines[0].colour(), packed(style.surfaces.text_dim));
}

/// A shape preview's line takes the signal colour of the output it
/// describes, as a face's curve does, not a family's: no family has a
/// colour (visual-system.md, What stays of the family colours).
#[test]
fn a_preview_line_takes_its_outputs_signal_colour() {
    let style = loom_style::DARK;
    let mut module = scene().modules()[0].clone();
    module.panel = PanelView {
        width: 9,
        height: 6,
        widgets: vec![WidgetView {
            kind: WidgetViewKind::Shape {
                width: 9,
                signal: Some(loom_style::SignalRole::Modulation),
                decorative: false,
            },
            x: 0,
            y: 0,
            label: "Shape".into(),
            hover: crate::scene::HoverText::default(),
            hidden: false,
            exposed: false,
            inert: false,
            given_size: None,
            takes_modulation: false,
        }],
        ..PanelView::default()
    };
    let scene = Scene::new(vec![module], Vec::new());
    let mut values = PanelValues::new();
    values.set(
        1,
        0,
        WidgetValue {
            shape: vec![0.0, 1.0, 0.5],
            ..WidgetValue::default()
        },
    );
    let geometry = ControlGeometry::build(&scene, &values, crate::Steps::default(), &style);
    assert!(!geometry.lines.is_empty());
    for line in &geometry.lines {
        assert_eq!(line.colour(), packed(style.roles.modulation));
    }
}

/// A meter on a display value that runs from zero draws its bar in an
/// ordinary meter bar's colour, so a meter has one look whatever its
/// family (visual-system.md, What stays of the family colours).
#[test]
fn a_meter_from_zero_takes_the_meter_colour() {
    let style = loom_style::DARK;
    let scene = scene_with(vec![(
        WidgetViewKind::Meter {
            zero: 0.5,
            clips: false,
        },
        3,
    )]);
    let mut values = PanelValues::new();
    values.set(
        1,
        0,
        WidgetValue {
            position: 0.9,
            ..WidgetValue::default()
        },
    );
    let geometry = ControlGeometry::build(&scene, &values, crate::Steps::default(), &style);
    let bar = geometry
        .shapes
        .iter()
        .find(|shape| shape.fill() != packed(style.roles.light_off))
        .expect("the bar from zero");
    assert_eq!(bar.fill(), packed(meter_colour(0.9, &style)));
}

/// A fader's drag is along its track. Up raises a vertical one and right raises
/// a horizontal one. The full range is at least 200 screen pixels, so a short
/// fader zoomed out is never coarse (panel-widgets.md, Fader).
#[test]
fn a_fader_drags_along_its_track_over_at_least_200_pixels() {
    let tall = Rect::new(Point::ORIGIN, Size::new(2.0 * GRID, 6.0 * GRID));
    let wide = Rect::new(Point::ORIGIN, Size::new(6.0 * GRID, 2.0 * GRID));
    let up = ValueDrag::fader(tall, true, 0.7, &loom_style::DARK);
    let right = ValueDrag::fader(wide, false, 0.7, &loom_style::DARK);
    assert_eq!(up.along(Point::new(9.0, 40.0)), -40.0);
    assert_eq!(right.along(Point::new(9.0, 40.0)), 9.0);
    assert_eq!(up.moved(0.0, 100.0, false), 0.5, "200 pixels zoomed out");
    assert_eq!(right.moved(0.0, 100.0, false), 0.5);
    assert!((up.moved(0.0, 100.0, true) - 0.05).abs() < 1e-6, "Shift is finer");

    // Zoomed far in, the track on screen is longer, and it is the full range.
    let close = ValueDrag::fader(wide, false, 5.0, &loom_style::DARK);
    let length = fader_track(wide, false, &loom_style::DARK).width * 5.0;
    assert!(length > 200.0);
    assert!((close.moved(0.0, length, false) - 1.0).abs() < 1e-6);
}

/// The handle follows the value, and stays within the cell. The modulation bar
/// lies clear of the handle, in the place a press on it is taken as a depth
/// drag.
#[test]
fn a_fader_handle_and_bar_are_where_they_should_be() {
    for (rect, vertical) in [
        (Rect::new(Point::ORIGIN, Size::new(2.0 * GRID, 6.0 * GRID)), true),
        (Rect::new(Point::ORIGIN, Size::new(6.0 * GRID, 2.0 * GRID)), false),
    ] {
        for t in [0.0, 0.5, 1.0] {
            let handle = fader_handle(rect, vertical, t, &loom_style::DARK);
            assert!(rect.expand(0.01).contains(handle.position()), "{handle:?}");
            let bar = fader_bar_point(rect, vertical, t, &loom_style::DARK);
            assert!(on_fader_bar(rect, vertical, bar, &loom_style::DARK), "{bar:?}");
            assert!(!handle.contains(bar), "the bar is clear of the handle");
            assert!(rect.contains(bar), "{bar:?} in {rect:?}");
        }
        assert!(!on_fader_bar(
            rect,
            vertical,
            fader_track(rect, vertical, &loom_style::DARK).center(),
            &loom_style::DARK
        ));
        let top = fader_handle(rect, vertical, 1.0, &loom_style::DARK).center();
        let bottom = fader_handle(rect, vertical, 0.0, &loom_style::DARK).center();
        if vertical {
            assert!(top.y < bottom.y, "up is higher");
        } else {
            assert!(top.x > bottom.x, "right is higher");
        }
    }
}

/// A fader shows its reach as a bar and its live value as a dot, and only the
/// dot when the reach has no length, as a knob does (rule 3).
#[test]
fn a_fader_shows_modulation_as_a_bar_with_a_live_dot() {
    let rect = Rect::new(Point::ORIGIN, Size::new(2.0 * GRID, 6.0 * GRID));
    let style = loom_style::DARK;
    let kind = WidgetViewKind::Fader {
        vertical: true,
        steps: 0,
    };
    let range = ModulationMark::Range { low: 0.2, high: 0.6 };
    assert!(modulation_dot(&kind, rect, range, &style).is_none(), "the bar shows it");
    assert!(modulation_dot(&kind, rect, ModulationMark::Dot, &style).is_some());
    assert!(modulation_dot(&kind, rect, ModulationMark::Ring, &style).is_some());
    let bar = fader_bar(rect, true, 0.2, 0.6, &loom_style::DARK);
    let track = fader_track(rect, true, &loom_style::DARK);
    assert!((bar.height - track.height * 0.4).abs() < 1e-3);
    let live = fader_bar_point(rect, true, 0.5, &loom_style::DARK);
    assert!(bar.expand(0.01).contains(live), "the live dot sits on the bar");
}

/// A whole-number drag takes 200 pixels over a small range, like a knob, and
/// never skips a value over a large one. Shift is 10 times finer
/// (panel-widgets.md, Number).
#[test]
fn a_number_drag_steps_by_one() {
    let small = ValueDrag::number(10);
    assert_eq!(small.moved(0.0, 20.0, false), 0.1, "20 pixels per value");
    assert_eq!(small, ValueDrag::KNOB, "a small range feels like a knob");

    let large = ValueDrag::number(1000);
    assert!(
        (large.moved(0.0, 4.0, false) - 0.001).abs() < 1e-6,
        "4 pixels per value"
    );
    assert!((large.moved(0.0, 40.0, true) - 0.001).abs() < 1e-6, "40 with Shift");
    assert_eq!(ValueDrag::number(0), ValueDrag::KNOB, "a smooth value is like a knob");
}

/// A handle stops at the other and cannot pass it, whichever way it comes
/// from, and after resting on it (panel-widgets.md, Range).
#[test]
fn a_range_handle_stops_at_the_other() {
    let low = RangeGrab::handle(ControlPart::Main, 0.2, 0.7);
    let (grab, a, b) = low.moved(0.2, 0.7, 0.9);
    assert_eq!((a, b), (0.7, 0.7), "low stops at high");
    let (_, a, b) = grab.moved(a, b, 0.1);
    assert_eq!((a, b), (0.7, 0.7), "resting on it, low still cannot pass");
    let (_, a, _) = grab.moved(0.7, 0.7, -0.2);
    assert!((a - 0.5).abs() < 1e-6, "and it can move away");

    let high = RangeGrab::handle(ControlPart::Second, 0.2, 0.7);
    let (_, a, b) = high.moved(0.2, 0.7, -0.9);
    assert_eq!((a, b), (0.2, 0.2), "high stops at low");
    let (_, _, b) = high.moved(0.2, 0.7, 0.9);
    assert_eq!(b, 1.0, "and at the end of the track");
}

/// A crossed handle moves freely away from the other, stops on reaching it,
/// and never jumps (panel-widgets.md, Range).
#[test]
fn a_crossed_range_handle_keeps_its_side() {
    let low = RangeGrab::handle(ControlPart::Main, 0.7, 0.2);
    let (_, a, _) = low.moved(0.7, 0.2, 0.1);
    assert!((a - 0.8).abs() < 1e-6, "away from the other");
    let (_, a, b) = low.moved(0.7, 0.2, -0.9);
    assert_eq!((a, b), (0.2, 0.2), "stops on reaching it");
}

/// The band keeps its width, and stops when either handle reaches an end,
/// crossed or not (panel-widgets.md, Range).
#[test]
fn a_range_band_keeps_its_width() {
    let (_, a, b) = RangeGrab::Band.moved(0.2, 0.7, 0.1);
    assert!((a - 0.3).abs() < 1e-6 && (b - 0.8).abs() < 1e-6);
    let (_, a, b) = RangeGrab::Band.moved(0.2, 0.7, 0.9);
    assert!((a - 0.5).abs() < 1e-6 && b == 1.0, "stops at the top");
    let (_, a, b) = RangeGrab::Band.moved(0.2, 0.7, -0.9);
    assert!(a == 0.0 && (b - 0.5).abs() < 1e-6, "stops at the bottom");
    let (_, a, b) = RangeGrab::Band.moved(0.7, 0.2, -0.9);
    assert!((a - 0.5).abs() < 1e-6 && b == 0.0, "crossed too");
}

/// Where handles overlap, the first movement takes the handle on that side,
/// at both ends of the track and when crossed. Before it moves, nothing is
/// taken (panel-widgets.md, Range).
#[test]
fn overlapping_range_handles_follow_the_first_movement() {
    let either = RangeGrab::Either;
    assert_eq!(either.moved(1.0, 1.0, 0.0), (either, 1.0, 1.0));

    let (_, a, b) = either.moved(1.0, 1.0, -0.1);
    assert!((a - 0.9).abs() < 1e-6 && b == 1.0, "at the top, down takes low");
    let (_, a, b) = either.moved(0.0, 0.0, 0.1);
    assert!(a == 0.0 && (b - 0.1).abs() < 1e-6, "at the bottom, up takes high");

    let (grab, a, b) = either.moved(0.5, 0.5, 0.1);
    assert!(a == 0.5 && (b - 0.6).abs() < 1e-6, "in the middle, up takes high");
    assert_eq!(
        grab,
        RangeGrab::Handle {
            part: ControlPart::Second,
            above: true
        },
        "and keeps it"
    );

    let (_, a, b) = either.moved(0.52, 0.5, 0.1);
    assert!(
        (a - 0.62).abs() < 1e-6 && b == 0.5,
        "crossed, up takes the one drawn higher"
    );
    let (_, a, b) = either.moved(0.52, 0.5, -0.1);
    assert!(
        a == 0.52 && (b - 0.4).abs() < 1e-6,
        "crossed, down takes the one drawn lower"
    );
}

/// What a press on a range takes: a handle, the band, both where they overlap,
/// and nothing on the track outside the band. A double-click resets the same
/// thing (panel-widgets.md, Range).
#[test]
fn a_press_on_a_range_takes_what_is_under_it() {
    let rect = Rect::new(Point::new(0.0, 0.0), Size::new(6.0 * GRID, 2.0 * GRID));
    let at = |t: f32| range_point(rect, false, t, &loom_style::DARK);
    let take = |low, high, t| RangeGrab::at(rect, false, low, high, at(t), &loom_style::DARK);
    assert!(matches!(
        take(0.2, 0.8, 0.2),
        Some(RangeGrab::Handle {
            part: ControlPart::Main,
            ..
        })
    ));
    assert!(matches!(
        take(0.2, 0.8, 0.8),
        Some(RangeGrab::Handle {
            part: ControlPart::Second,
            ..
        })
    ));
    assert_eq!(take(0.2, 0.8, 0.5), Some(RangeGrab::Band));
    assert_eq!(take(0.4, 0.8, 0.0), None, "outside the band");
    assert_eq!(take(0.5, 0.52, 0.5), Some(RangeGrab::Either));
    assert_eq!(RangeGrab::Band.reset(), ControlPart::Both);
    assert_eq!(RangeGrab::Either.reset(), ControlPart::Both);
    assert_eq!(
        RangeGrab::handle(ControlPart::Second, 0.2, 0.8).reset(),
        ControlPart::Second
    );
}

/// A range's bars sit on opposite sides of the track, clear of the handles, on
/// both directions (panel-widgets.md, Range).
#[test]
fn a_range_has_a_bar_on_each_side() {
    for (vertical, rect) in [
        (
            false,
            Rect::new(Point::new(0.0, 0.0), Size::new(6.0 * GRID, 2.0 * GRID)),
        ),
        (true, Rect::new(Point::new(0.0, 0.0), Size::new(2.0 * GRID, 6.0 * GRID))),
    ] {
        let low = range_bar_point(rect, vertical, ControlPart::Main, 0.5, &loom_style::DARK);
        let high = range_bar_point(rect, vertical, ControlPart::Second, 0.5, &loom_style::DARK);
        assert_ne!(low, high);
        assert_eq!(
            range_bar_at(rect, vertical, low, &loom_style::DARK),
            Some(ControlPart::Main)
        );
        assert_eq!(
            range_bar_at(rect, vertical, high, &loom_style::DARK),
            Some(ControlPart::Second)
        );
        let handle = range_handle(rect, vertical, 0.5, &loom_style::DARK);
        assert!(!handle.contains(low) && !handle.contains(high), "clear of the handle");
        assert!(rect.contains(low) && rect.contains(high), "inside the cell");
        assert_eq!(
            range_bar_at(
                rect,
                vertical,
                range_point(rect, vertical, 0.5, &loom_style::DARK),
                &loom_style::DARK
            ),
            None
        );
    }
}

/// A drag's change is the whole move, not capped by a position's 0 to 1, so a
/// range's band and a depth keep up with a fast pointer.
#[test]
fn a_drag_delta_is_not_capped() {
    assert!((ValueDrag::KNOB.delta(180.0, false) - 0.9).abs() < 1e-6);
    assert!((ValueDrag::KNOB.delta(-180.0, false) + 0.9).abs() < 1e-6);
    assert!((ValueDrag::KNOB.delta(180.0, true) - 0.09).abs() < 1e-6);
}

/// A waiting pickup's hardware shows as one more shape on a knob, and only
/// the control values change, so the scene is not rebuilt (midi-learn.md,
/// Mapping modes).
#[test]
fn a_ghost_adds_a_hollow_mark() {
    let scene = scene();
    let style = loom_style::DARK;
    let mut values = PanelValues::new();
    values.set(1, 0, modulated(0.5, ModulationMark::None));
    let without = ControlGeometry::build(&scene, &values, crate::Steps::default(), &style);
    values.set(
        1,
        0,
        WidgetValue {
            ghost: Some(0.75),
            ..modulated(0.5, ModulationMark::None)
        },
    );
    let with = ControlGeometry::build(&scene, &values, crate::Steps::default(), &style);
    assert_eq!(with.shapes.len(), without.shapes.len() + 1);
    assert_eq!(
        with.key.generations[0], without.key.generations[0],
        "the scene is not rebuilt"
    );
    assert_ne!(with.key, without.key, "the control values changed");
}

/// A clip light leaves the bar shorter than a meter without one, and a meter's
/// bar stays clear of the readout's row.
#[test]
fn a_clip_light_shortens_the_bar() {
    let rect = Rect::new(Point::ORIGIN, Size::new(36.0, 72.0));
    let plain = meter_track(rect, false, &loom_style::DARK);
    let with_light = meter_track(rect, true, &loom_style::DARK);
    assert!(with_light.height < plain.height);
    assert!(with_light.y > plain.y);
    assert!(with_light.y + with_light.height < meter_hold_centre(rect).y);
}

/// The text of an XY pad's or a range's two values, for a test.
fn two_parts() -> Box<[crate::scene::PartText; 2]> {
    Box::default()
}

/// One arrow key press moves a continuous knob by 1%, a stepped one by one
/// step, and a number with its own step by that step.
#[test]
fn an_arrow_step_follows_the_kind_of_value() {
    let main = |kind: &WidgetViewKind, at: f32, up: bool, fine: bool| {
        arrow_step(kind, ControlPart::Main, at, 0.0, up, fine).unwrap().0
    };
    let knob = WidgetViewKind::Knob { steps: 0 };
    assert!((main(&knob, 0.5, true, false) - 0.51).abs() < 1e-6);
    assert!((main(&knob, 0.5, false, true) - 0.499).abs() < 1e-6);
    assert_eq!(main(&knob, 1.0, true, false), 1.0);
    let stepped = WidgetViewKind::Fader {
        vertical: true,
        steps: 4,
    };
    assert_eq!(main(&stepped, 0.5, true, false), 0.75);
    let number = WidgetViewKind::Number {
        steps: 0,
        key_step: 0.125,
    };
    assert_eq!(main(&number, 0.5, false, false), 0.375);
    assert_eq!(main(&number, 0.5, true, true), 0.5125);
}

/// The step a slider declares is the step an arrow key takes.
#[test]
fn the_declared_share_is_the_step_taken() {
    let kinds = [
        WidgetViewKind::Knob { steps: 0 },
        WidgetViewKind::Knob { steps: 16 },
        WidgetViewKind::Fader {
            vertical: false,
            steps: 0,
        },
        WidgetViewKind::Number {
            steps: 0,
            key_step: 0.25,
        },
        WidgetViewKind::XyPad { parts: two_parts() },
    ];
    for kind in kinds {
        let share = arrow_share(&kind).unwrap();
        let (next, _) = arrow_step(&kind, ControlPart::Main, 0.25, 0.5, true, false).unwrap();
        assert!((next - 0.25 - share).abs() < 1e-6, "{kind:?}");
    }
    assert_eq!(arrow_share(&WidgetViewKind::Toggle), None);
    assert_eq!(arrow_share(&WidgetViewKind::Button), None);
}

/// A toggle goes on with Up and off with Down, and a choice moves one
/// option and stops at its ends.
#[test]
fn an_arrow_step_on_a_toggle_and_a_choice() {
    let step =
        |kind: &WidgetViewKind, at: f32, up: bool| arrow_step(kind, ControlPart::Main, at, 0.0, up, false).unwrap().0;
    assert_eq!(step(&WidgetViewKind::Toggle, 0.0, true), 1.0);
    assert_eq!(step(&WidgetViewKind::Toggle, 1.0, false), 0.0);
    let select = WidgetViewKind::Select {
        app: None,
        options: vec!["a".into(), "b".into(), "c".into()],
    };
    assert_eq!(step(&select, 1.0, true), 2.0);
    assert_eq!(step(&select, 2.0, true), 2.0);
    assert_eq!(step(&select, 0.0, false), 0.0);
}

/// An XY pad moves one value at a time, and a range's handle stops at the
/// other handle. Its band moves both and keeps the width.
#[test]
fn an_arrow_step_on_a_control_with_two_values() {
    let pad = WidgetViewKind::XyPad { parts: two_parts() };
    let (x, y) = arrow_step(&pad, ControlPart::Second, 0.2, 0.4, true, false).unwrap();
    assert_eq!(x, 0.2);
    assert!((y - 0.41).abs() < 1e-6);
    assert_eq!(arrow_step(&pad, ControlPart::Both, 0.2, 0.4, true, false), None);

    let range = WidgetViewKind::Range {
        vertical: false,
        parts: two_parts(),
    };
    let (low, high) = arrow_step(&range, ControlPart::Main, 0.395, 0.4, true, false).unwrap();
    assert_eq!((low, high), (0.4, 0.4));
    let (low, high) = arrow_step(&range, ControlPart::Both, 0.2, 0.4, false, false).unwrap();
    assert!((low - 0.19).abs() < 1e-6 && (high - 0.39).abs() < 1e-6);
}

/// A button and a widget that only shows a value have no arrow step.
#[test]
fn no_arrow_step_on_a_button_or_a_display() {
    for kind in [
        WidgetViewKind::Button,
        WidgetViewKind::Light,
        WidgetViewKind::Scope {
            signal: loom_style::SignalRole::Audio,
        },
    ] {
        assert_eq!(arrow_step(&kind, ControlPart::Main, 0.5, 0.0, true, false), None);
    }
}

/// An option's bounds hold the point a click on that option lands on.
#[test]
fn an_option_is_where_a_click_finds_it() {
    let rect = Rect::new(Point::new(10.0, 20.0), Size::new(6.0 * GRID, 7.0 * GRID));
    let options: Vec<String> = vec!["a".into(), "b".into(), "c".into()];
    let radio = WidgetViewKind::Radio {
        options: options.clone(),
    };
    for index in 0..3 {
        let bounds = option_bounds(&radio, rect, index, &loom_style::DARK).unwrap();
        assert_eq!(radio_option(rect, 3, bounds.center()), Some(index));
    }
    assert_eq!(option_bounds(&radio, rect, 3, &loom_style::DARK), None);
    let segmented = WidgetViewKind::Segmented { options, width: 6 };
    for index in 0..3 {
        let bounds = option_bounds(&segmented, rect, index, &loom_style::DARK).unwrap();
        assert_eq!(segment_at(rect, 3, bounds.center(), &loom_style::DARK), Some(index));
    }
    assert_eq!(option_bounds(&WidgetViewKind::Toggle, rect, 0, &loom_style::DARK), None);
}

/// A knob is a recessed body in the knob body colour, its range arc in the
/// control edge, its value arc and an orange pointer at the value's angle,
/// turned from the top; no part of it is white (visual-system.md, Knobs).
#[test]
fn a_knob_has_a_recessed_body_and_an_orange_pointer() {
    let scene = scene_with(vec![(WidgetViewKind::Knob { steps: 0 }, 0)]);
    let style = loom_style::DARK;
    let mut values = PanelValues::new();
    values.set(
        1,
        0,
        WidgetValue {
            position: 0.5,
            ..WidgetValue::default()
        },
    );
    let built = ControlGeometry::build(&scene, &values, crate::Steps::default(), &style);
    let knob = &style.canvas.knob;
    let body = built
        .shapes
        .iter()
        .find(|s| s.fill() == packed(style.surfaces.knob_body))
        .unwrap();
    assert_eq!(body.rect()[2], 2.0 * knob.body, "the body's size");
    let pointer = built
        .shapes
        .iter()
        .find(|s| s.fill() == packed(style.roles.value))
        .unwrap();
    assert_eq!(pointer.rect()[2], knob.pointer, "the pointer's width");
    assert!(
        (pointer.rect()[3] - (knob.body - knob.pointer_from)).abs() < 1e-4,
        "to the body's edge"
    );
    assert!(
        (pointer.angle() - (knob.start + knob.sweep * 0.5)).abs() < 1e-5,
        "at the value's angle"
    );
    assert!(
        built
            .arcs
            .iter()
            .any(|a| a.colour() == packed(style.surfaces.control_edge)),
        "the range"
    );
    assert!(
        built.arcs.iter().any(|a| a.colour() == packed(style.roles.value)),
        "the value"
    );
    for white in [style.roles.selection, style.surfaces.text] {
        assert!(
            built
                .shapes
                .iter()
                .all(|s| s.fill() != packed(white) && s.border() != packed(white))
        );
    }
}

/// No handle is white (visual-system.md, Marks on controls, rule 5): a
/// fader's handle, a range's two handles, and an XY pad's point each have
/// a `canvas.controls.handle_edge` edge, its token's width, at least the
/// mark width; no part of them is the selection white or the text colour;
/// and the handle shows where it sits at 3:1 or more (WCAG 2.2, SC 1.4.11):
/// its edge on the tile, its body on the track.
#[test]
fn no_handle_is_white_and_each_edge_reads() {
    use loom_style::measure::contrast_ratio;
    let style = loom_style::DARK;
    let scene = scene_with(vec![
        (
            WidgetViewKind::Fader {
                vertical: false,
                steps: 0,
            },
            0,
        ),
        (
            WidgetViewKind::Range {
                vertical: false,
                parts: two_parts(),
            },
            3,
        ),
        (WidgetViewKind::XyPad { parts: two_parts() }, 6),
    ]);
    let mut values = PanelValues::new();
    for index in 0..3 {
        values.set(
            1,
            index,
            WidgetValue {
                position: 0.5,
                ..WidgetValue::default()
            },
        );
    }
    let built = ControlGeometry::build(&scene, &values, crate::Steps::default(), &style);
    let edge = packed(style.canvas.controls.handle_edge);
    let handles: Vec<_> = built.shapes.iter().filter(|s| s.border() == edge).collect();
    assert_eq!(handles.len(), 4, "the fader's, the range's two, and the point");
    let width = style.canvas.controls.handle_edge_width;
    assert!(handles.iter().all(|s| s.border_width() == width));
    assert!(width >= loom_style::floors::MARK_WIDTH);
    for white in [style.roles.selection, style.surfaces.text] {
        let white = packed(white);
        assert!(
            built.shapes.iter().all(|s| s.border() != white && s.fill() != white),
            "no handle is white"
        );
    }
    // The edge reads on the tile, and the handle's dark body on the track
    // (drawn in the control edge colour): no one edge colour other than
    // near white could be 3:1 against both, so the handle's two parts
    // share the work.
    let on_tile = contrast_ratio(style.canvas.controls.handle_edge, style.surfaces.tile);
    assert!(on_tile >= 3.0, "the edge on the tile: {on_tile}");
    let body_on_track = contrast_ratio(style.surfaces.control_body, style.surfaces.control_edge);
    assert!(body_on_track >= 3.0, "the body on the track: {body_on_track}");
}

/// A face's band rebuilds the control buffer only when it changes: the
/// same band again, as an unchanged reading gives, moves no generation, so
/// nothing is rebuilt (module-faces.md, The band).
#[test]
fn an_unchanged_band_moves_no_generation() {
    let mut values = PanelValues::new();
    values.set_band(4, 0, "cutoff", Some([0.2, 0.4]));
    let (generation, live, steady) = (
        values.generation(),
        values.live_generation(),
        values.steady_generation(),
    );
    values.set_band(4, 0, "cutoff", Some([0.2, 0.4]));
    assert_eq!(values.generation(), generation, "the same band rebuilds nothing");
    values.set_band(4, 0, "cutoff", Some([0.2, 0.5]));
    assert_ne!(values.live_generation(), live, "a new band is a live change");
    assert_eq!(values.steady_generation(), steady);
    assert_eq!(values.band(4, 0, "cutoff"), Some([0.2, 0.5]));
    values.set_band(4, 0, "cutoff", None);
    assert_eq!(values.band(4, 0, "cutoff"), None);
}

/// A frame of a designed panel is a border drawn under its widgets, and is
/// not drawn at the step that shows only a tile's header and jacks.
#[test]
fn a_frame_is_drawn_under_its_widgets() {
    let plain = scene();
    let mut tile = plain.modules()[0].clone();
    tile.panel.frames.push(crate::scene::FrameView {
        x: 0,
        y: 0,
        width: 9,
        height: 4,
        title: "Filter".into(),
        widgets: 0..3,
    });
    let framed = Scene::new(vec![tile], Vec::new());
    let style = loom_style::DARK;
    let build = |scene: &Scene, zoom| {
        let steps = crate::Steps {
            zoom,
            ..crate::Steps::default()
        };
        ControlGeometry::build(scene, &PanelValues::new(), steps, &style)
    };
    let full = crate::Detail::Full;
    let (before, after) = (build(&plain, full), build(&framed, full));
    assert_eq!(after.shapes.len(), before.shapes.len() + 1);
    assert_eq!(build(&framed, crate::Detail::HeaderAndJacks).shapes.len(), 0);
    assert_eq!(after.shapes[0].fill(), packed(Color::TRANSPARENT), "only a border");
}

/// A control whose value is past an end of its travel has an arrow at that
/// end: three strokes that narrow as they point out (panels.md, Values on
/// the front panel). A toggle has no travel, so it has none. The focus ring
/// of a knob goes past its arrow, not through it.
#[test]
fn a_value_past_the_end_has_an_arrow_there() {
    let style = &loom_style::DARK;
    let scene = scene_with(vec![
        (WidgetViewKind::Knob { steps: 0 }, 0),
        (
            WidgetViewKind::Fader {
                vertical: true,
                steps: 0,
            },
            4,
        ),
        (
            WidgetViewKind::Number {
                steps: 0,
                key_step: 0.0,
            },
            8,
        ),
        (WidgetViewKind::Toggle, 12),
    ]);
    let module = &scene.modules()[0];
    let build = |beyond| {
        let mut values = PanelValues::default();
        for index in 0..4 {
            let value = WidgetValue {
                beyond,
                ..WidgetValue::default()
            };
            values.set(module.id, index, value);
        }
        let built = ControlGeometry::build(&scene, &values, crate::Steps::default(), style);
        let rect = |shape: &Shape| {
            let [x, y, width, height] = shape.rect();
            Rect::new(Point::new(x, y), Size::new(width, height))
        };
        built.shapes.iter().map(rect).collect::<Vec<_>>()
    };
    let plain = build(None);
    for beyond in [Beyond::Below, Beyond::Above] {
        let drawn = build(Some(beyond));
        let added: Vec<_> = drawn.iter().filter(|rect| !plain.contains(rect)).collect();
        assert_eq!(added.len(), 9, "three strokes on three controls");
        let out = if beyond == Beyond::Above { 1.0 } else { -1.0 };
        for (strokes, index) in added.chunks(3).zip(0..) {
            let centres: Vec<Point> = strokes.iter().map(|rect| rect.center()).collect();
            // Up and down on the upright fader, left and right elsewhere.
            let along = |p: &Point| if index == 1 { -p.y } else { p.x };
            let across = |r: &Rect| if index == 1 { r.width } else { r.height };
            for pair in [0, 1] {
                assert!((along(&centres[pair + 1]) - along(&centres[pair])) * out > 0.0);
                assert!(across(strokes[pair + 1]) < across(strokes[pair]));
            }
            let cell = module.widget_bounds(index).unwrap();
            assert!(centres.iter().all(|&at| cell.contains(at)), "in its own cell");
            if index == 0 {
                // A knob's lies whole in its cell and outside the focus
                // ring, whose outer edge is the ring's box and corners.
                let (ring, radius) = focus_ring(&WidgetViewKind::Knob { steps: 0 }, cell, style);
                let centre = ring.center();
                let distance = |at: Point| {
                    let x = ((at.x - centre.x).abs() - (ring.width / 2.0 - radius)).max(0.0);
                    let y = (at.y - centre.y).abs() - (ring.height / 2.0 - radius);
                    x.hypot(y.max(0.0)) - radius
                };
                for stroke in strokes {
                    for x in [stroke.x, stroke.x + stroke.width] {
                        for y in [stroke.y, stroke.y + stroke.height] {
                            let at = Point::new(x, y);
                            assert!(distance(at) >= 1.0, "{at:?} is clear of the ring");
                            assert!(cell.expand(0.01).contains(at), "{at:?} is in its cell");
                        }
                    }
                }
            }
        }
    }
    // Its colour reads on what it is drawn on (WCAG 2.2, SC 1.4.11): the
    // tile beside a knob, the body of a fader's handle and a number's box.
    for behind in [style.surfaces.tile, style.surfaces.control_body] {
        let contrast = loom_style::measure::contrast_ratio(style.surfaces.text_dim, behind);
        assert!(contrast >= 3.0, "{contrast}");
    }
}

/// A scene with one shape preview, and the values that draw `shape` and
/// `live_shape` in it.
fn one_preview(shape: Vec<f32>, live_shape: Vec<f32>) -> (Scene, PanelValues) {
    let mut module = scene().modules()[0].clone();
    module.panel = PanelView {
        width: 9,
        height: 6,
        widgets: vec![WidgetView {
            kind: WidgetViewKind::Shape {
                width: 9,
                signal: Some(loom_style::SignalRole::Modulation),
                decorative: false,
            },
            x: 0,
            y: 0,
            label: "Shape".into(),
            hover: crate::scene::HoverText::default(),
            hidden: false,
            exposed: false,
            inert: false,
            given_size: None,
            takes_modulation: false,
        }],
        ..PanelView::default()
    };
    let mut values = PanelValues::new();
    values.set(
        1,
        0,
        WidgetValue {
            shape,
            live_shape,
            ..WidgetValue::default()
        },
    );
    (Scene::new(vec![module], Vec::new()), values)
}

/// The live shape is dashed, as wide as a mark, in the assignment colour, and
/// drawn after it, and inside the plot. The solid line is the same
/// with it and without (panel-widgets.md, Read-only shape preview).
#[test]
fn a_live_shape_is_a_thin_dashed_line_over_the_solid_one() {
    let style = loom_style::DARK;
    let build = |live: Vec<f32>| {
        let (scene, values) = one_preview(vec![0.2, 0.8, 0.5], live);
        ControlGeometry::build(&scene, &values, crate::Steps::default(), &style)
    };
    let without = build(Vec::new());
    let with = build(vec![0.9, 0.9, 0.9]);
    assert_eq!(without.lines.len(), 2, "no live shape, no dashes");
    assert_eq!(with.shapes.len(), without.shapes.len());
    let (solid, dashed) = with.lines.split_at(2);
    for (a, b) in solid.iter().zip(&without.lines) {
        assert_eq!((a.ends(), a.colour(), a.width()), (b.ends(), b.colour(), b.width()));
    }
    assert!(dashed.len() > 5, "dashes: {}", dashed.len());
    let [x, y, width, height] = with.shapes[0].rect();
    let plot = Rect::new(Point::new(x, y), Size::new(width, height));
    let [on, off] = style.canvas.controls.live_shape_dash;
    for pair in dashed.windows(2) {
        assert!((pair[0].ends().1.x - pair[0].ends().0.x - on).abs() < 1e-2);
        assert!((pair[1].ends().0.x - pair[0].ends().1.x - off).abs() < 1e-2);
    }
    for dash in dashed {
        assert_eq!(dash.colour(), packed(style.roles.assignment));
        assert_eq!(dash.width(), style.canvas.controls.live_shape_line);
        let (from, to) = dash.ends();
        assert!(plot.contains(from) && plot.contains(to), "{from:?} to {to:?}");
    }
}

/// How far apart two shapes are is told in world units, from their farthest
/// two samples.
#[test]
fn a_preview_distance_is_in_world_units() {
    let style = loom_style::DARK;
    assert_eq!(preview_distance(&[0.5; 3], &[0.5; 3], &style), 0.0);
    let (scene, values) = one_preview(vec![0.0, 1.0], Vec::new());
    let geometry = ControlGeometry::build(&scene, &values, crate::Steps::default(), &style);
    let (from, to) = geometry.lines[0].ends();
    let whole = preview_distance(&[0.0, 0.3], &[0.0, 1.3], &style);
    assert!((whole - (from.y - to.y)).abs() < 1e-3, "{whole} against the drawn rise");
    assert!((preview_distance(&[0.0, 0.5], &[0.5, 0.5], &style) - whole * 0.5).abs() < 1e-3);
}

/// A refresh that moves only a live dot or a live shape is a live change:
/// the steady generation, which the accessibility nodes follow, stays. Any
/// other change moves it, and the same value moves nothing.
#[test]
fn a_refresh_of_live_marks_is_a_live_change() {
    let part = |live| {
        Some(PartValue {
            live,
            ..PartValue::default()
        })
    };
    let base = WidgetValue {
        position: 0.5,
        shape: vec![0.1, 0.2],
        second: part(None),
        ..WidgetValue::default()
    };
    let mut values = PanelValues::new();
    values.refresh(1, 0, base.clone());
    let moved = [
        WidgetValue {
            live: Some(0.3),
            ..base.clone()
        },
        WidgetValue {
            live_shape: vec![0.4, 0.5],
            ..base.clone()
        },
        WidgetValue {
            second: part(Some(0.7)),
            ..base.clone()
        },
        base.clone(),
    ];
    for value in moved {
        let (live, steady) = (values.live_generation(), values.steady_generation());
        values.refresh(1, 0, value.clone());
        assert_ne!(values.live_generation(), live, "{value:?}");
        assert_eq!(values.steady_generation(), steady, "{value:?}");
        assert_eq!(values.get(1, 0), Some(&value));
        let generation = values.generation();
        values.refresh(1, 0, value.clone());
        assert_eq!(values.generation(), generation, "the same value again");
    }
    let steady = values.steady_generation();
    values.refresh(
        1,
        0,
        WidgetValue {
            position: 0.6,
            live: Some(0.1),
            ..base
        },
    );
    assert_ne!(values.steady_generation(), steady);
}

/// A knob's range arc stays inside its cell, so a face or a list over it
/// covers none of it, and its focus ring ends over the letters of its
/// caption.
#[test]
fn a_knobs_range_arc_stays_in_its_cell() {
    let style = &loom_style::DARK;
    let cell = Rect::new(Point::ORIGIN, Size::new(3.0 * GRID, 3.0 * GRID));
    let centre = knob_centre(cell, style);
    let knob = &style.canvas.knob;
    let reach = knob.range_radius + knob.range_arc * 0.5;
    assert!(centre.y >= reach && centre.x >= reach, "{centre:?} {reach}");
    let drawn = knob_drawn(cell, style);
    assert!(drawn.y >= -1.0, "the live dot {drawn:?}");
    let letters = knob.caption - 0.33 * crate::tile_text::LABEL_SIZE;
    assert!(centre.y + knob.focus_bottom + 1.0 <= letters, "{letters}");
}

/// A toggle and a light beside knobs stand level with the dials, and in a
/// cell of their own height in its top row (panels.md, A given size).
#[test]
fn a_toggle_and_a_light_beside_knobs_are_level_with_them() {
    let style = &loom_style::DARK;
    let tall = Rect::new(Point::ORIGIN, Size::new(3.0 * GRID, 3.0 * GRID));
    let own = Rect::new(Point::ORIGIN, Size::new(3.0 * GRID, 2.0 * GRID));
    let dial = knob_centre(tall, style).y;
    assert!((toggle_track(tall, style).center_y() - dial).abs() < 0.01);
    assert_eq!(light_centre(tall, style).y, dial);
    assert!(toggle_track(own, style).center_y() < GRID);
    assert!(light_centre(own, style).y < GRID);
}

/// A line is cut in the same place at every zoom, for its pieces are built
/// in the tile's own units and the zoom reaches none of them
/// (module-faces.md, Past the axis).
#[test]
fn a_cut_does_not_move_with_the_zoom() {
    let face = crate::face::FaceView {
        archetype: crate::face::Archetype::ResponseCurve,
        width: 9,
        height: 6,
        handles: Vec::new(),
        readout_rows: 0,
        readout_widths: Vec::new(),
        legend: Vec::new(),
        measured: false,
        name: "Response curve".into(),
    };
    let scene = scene_with(vec![(WidgetViewKind::Face(Box::new(face.clone())), 0)]);
    let rect = scene.module(1).unwrap().widget_bounds(0).unwrap();
    let style = loom_style::DARK;
    let half = style.faces.curve.width * 0.5 / crate::face::FaceLayout::new(rect, &face).plot.height;
    let curve = crate::face::FaceCurve {
        points: crate::face::FaceCurve::even(&[
            0.5,
            1.0 + half * 0.9,
            1.0 + half * 1.1,
            0.5,
            -half * 0.9,
            -half * 1.1,
            0.5,
        ]),
        ..crate::face::FaceCurve::default()
    };
    let mut values = PanelValues::new();
    values.set(
        1,
        0,
        WidgetValue {
            face: Some(crate::FaceValue {
                curves: vec![curve],
                ..crate::FaceValue::default()
            }),
            ..WidgetValue::default()
        },
    );
    // The tile with the keyboard draws whole at any zoom.
    let lines = |zoom: f32| {
        let steps = crate::Steps::new(zoom, Some(1));
        let built = ControlGeometry::build(&scene, &values, steps, &style);
        built.lines.iter().map(crate::trace::Segment::ends).collect::<Vec<_>>()
    };
    assert!(!lines(1.0).is_empty());
    for zoom in [0.7, 2.0, 4.0] {
        assert_eq!(lines(zoom), lines(1.0), "{zoom}");
    }
}

/// A spoken line is a live value: a new line moves the live generation and
/// not the steady one, and the same line again moves nothing.
#[test]
fn a_spoken_line_is_a_live_value() {
    let mut values = PanelValues::new();
    let (live, steady) = (values.live_generation(), values.steady_generation());
    values.set_spoken(3, "Delay, Clean. 375 ms.".into());
    assert_ne!(values.live_generation(), live, "a new line is a live change");
    assert_eq!(values.steady_generation(), steady, "and no steady one");
    assert_eq!(values.spoken(3), Some("Delay, Clean. 375 ms."));
    let live = values.live_generation();
    values.set_spoken(3, "Delay, Clean. 375 ms.".into());
    assert_eq!(values.live_generation(), live, "the same line moves nothing");
    assert_eq!(values.spoken(4), None);
}

/// A length mark's words are built only when the mark changes: the same
/// mark on the next tick builds none and moves nothing, a new value
/// playing builds new words and moves the live generation, a mark whose
/// words read the same moves nothing, and clearing the mark moves it once.
#[test]
fn a_length_mark_builds_its_words_only_when_it_changes() {
    let mut values = PanelValues::new();
    let mark = crate::LengthMark {
        length: 12,
        now: None,
        most: 16,
        knob: Some("Length"),
    };
    values.set_grid_mark(3, 1, 0, Some(mark));
    assert_eq!(values.mark_words_built, 1);
    assert_eq!(
        values.grid_mark(3, 1, 0),
        Some("Length: 12 steps. The most is 16. Set it with the Length knob.")
    );
    let live = values.live_generation();
    values.set_grid_mark(3, 1, 0, Some(mark));
    assert_eq!(values.mark_words_built, 1, "the same mark builds no words");
    assert_eq!(values.live_generation(), live);
    let playing = crate::LengthMark { now: Some(10), ..mark };
    values.set_grid_mark(3, 1, 0, Some(playing));
    assert_eq!(values.mark_words_built, 2);
    assert_ne!(values.live_generation(), live, "new words are a live change");
    assert!(values.grid_mark(3, 1, 0).unwrap().contains(", now 10"));
    // The value playing back at the length says what no value says.
    let live = values.live_generation();
    values.set_grid_mark(3, 1, 0, Some(crate::LengthMark { now: None, ..mark }));
    let live_again = values.live_generation();
    assert_ne!(live_again, live);
    values.set_grid_mark(3, 1, 0, Some(crate::LengthMark { now: Some(12), ..mark }));
    assert_eq!(values.live_generation(), live_again, "the same words move nothing");
    values.set_grid_mark(3, 1, 0, None);
    assert_eq!(values.grid_mark(3, 1, 0), None);
    let cleared = values.live_generation();
    assert_ne!(cleared, live_again);
    values.set_grid_mark(3, 1, 0, None);
    assert_eq!(values.live_generation(), cleared, "nothing to clear moves nothing");
}

/// A read-only app list draws no down mark, and turning a list read-only
/// or back moves the control geometry's key, while new choices that keep
/// its state do not (panel-widgets.md, App list).
#[test]
fn a_read_only_list_draws_no_down_mark() {
    let list = WidgetViewKind::Select {
        app: Some(crate::scene::AppList::default()),
        options: vec!["a".into(), "b".into()],
    };
    let mut scene = scene_with(vec![(list, 0)]);
    let style = loom_style::DARK;
    let values = PanelValues::new();
    let build = |scene: &Scene| ControlGeometry::build(scene, &values, crate::Steps::default(), &style);
    let open = build(&scene);
    let options = ["a".to_owned(), "c".to_owned()];
    let live = crate::scene::AppList::default();
    assert!(scene.set_app_list(1, 0, &options, live));
    assert_eq!(build(&scene).key, open.key, "new choices, same state");
    let read_only = crate::scene::AppList {
        inert: Some("Nothing to choose"),
        ..live
    };
    assert!(scene.set_app_list(1, 0, &options, read_only));
    let closed = build(&scene);
    assert_ne!(closed.key, open.key);
    // The box is still drawn; only the mark's shapes are gone.
    assert!(!closed.shapes.is_empty());
    assert!(closed.shapes.len() < open.shapes.len());
    assert!(scene.set_app_list(1, 0, &options, live));
    let again = build(&scene);
    assert_ne!(again.key, closed.key);
    assert_eq!(again.shapes.len(), open.shapes.len());
}

/// A select list on an empty slot, a control with nothing behind it,
/// opens nothing either, so it draws no down mark (sub-patches.md, Empty
/// slots).
#[test]
fn a_select_on_an_empty_slot_draws_no_down_mark() {
    let list = || WidgetViewKind::Select {
        app: None,
        options: vec!["a".into(), "b".into()],
    };
    let style = loom_style::DARK;
    let values = PanelValues::new();
    let live = scene_with(vec![(list(), 0)]);
    let inert = scene_of(vec![(list(), 0)], true);
    let shapes = |scene: &Scene| {
        ControlGeometry::build(scene, &values, crate::Steps::default(), &style)
            .shapes
            .len()
    };
    assert!(shapes(&inert) < shapes(&live));
}
