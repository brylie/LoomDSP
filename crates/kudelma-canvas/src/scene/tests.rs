use super::*;
use kudelma_style::tile::PADDING;

fn port(label: &str) -> PortView {
    PortView {
        label: label.into(),
        hover: HoverText::default(),
        signal: kudelma_style::SignalRole::Audio,
        shape: PortShape::Circle,
        badge: 0,
        follows_transport: None,
        unused: false,
    }
}

fn module(id: u32, x: f32, y: f32) -> ModuleView {
    ModuleView {
        size: None,
        unknown: false,
        voices: 1,
        id,
        title: format!("m{id}"),
        hover: crate::scene::HoverText::default(),
        choice_icon: None,
        icon: None,
        position: Point::new(x, y),
        inputs: vec![port("a"), port("b")],
        outputs: vec![port("out")],
        panel: PanelView::default(),
    }
}

fn knob(x: u8, y: u8) -> WidgetView {
    WidgetView {
        kind: WidgetViewKind::Knob { steps: 0 },
        x,
        y,
        label: "k".into(),
        hover: HoverText::default(),
        hidden: false,
        exposed: false,
        inert: false,
        unused: None,
        given_size: None,
        takes_modulation: true,
        level: false,
        joined: None,
    }
}

/// A meter grows only where no widget is in its way: here, a toggle below it
/// stops it growing down, as on the Dynamics panel, but it still grows across.
/// With nothing in the way, it takes all the extra size.
#[test]
fn a_meter_does_not_grow_over_a_widget() {
    let widget = |kind, x, y| WidgetView {
        takes_modulation: crate::scene::tests::takes_modulation(&kind),
        level: false,
        joined: None,
        kind,
        x,
        y,
        label: String::new(),
        hover: HoverText::default(),
        hidden: false,
        exposed: false,
        inert: false,
        unused: None,
        given_size: None,
    };
    let mut m = module(1, 0.0, 0.0);
    m.panel = PanelView {
        width: 3,
        height: 8,
        widgets: vec![
            widget(
                WidgetViewKind::Meter {
                    zero: 0.0,
                    clips: false,
                    strip: false,
                },
                0,
                0,
            ),
            widget(WidgetViewKind::TOGGLE, 0, 6),
        ],
        ..PanelView::default()
    };
    let meter = m.widget_bounds(0).unwrap();
    let toggle = m.widget_bounds(1).unwrap();
    let initial = m.bounds();
    m.size = Some((40, 40));
    let grown = m.widget_bounds(0).unwrap();
    assert!(m.bounds().height > initial.height, "the tile grew");
    assert_eq!(grown.height, meter.height, "the toggle is below it");
    assert_eq!(grown.width - meter.width, m.bounds().width - initial.width);
    assert!(grown.y + grown.height <= toggle.y);

    // The same, with the toggle to the right of the meter.
    m.size = None;
    m.panel.width = 6;
    m.panel.height = 6;
    m.panel.widgets[1] = widget(WidgetViewKind::TOGGLE, 3, 0);
    let meter = m.widget_bounds(0).unwrap();
    let initial = m.bounds();
    m.size = Some((40, 40));
    let grown = m.widget_bounds(0).unwrap();
    assert_eq!(grown.width, meter.width, "the toggle is beside it");
    assert_eq!(grown.height - meter.height, m.bounds().height - initial.height);

    // Past the corner, growing both ways would reach the toggle: it grows down.
    m.size = None;
    m.panel.height = 8;
    m.panel.widgets[1] = widget(WidgetViewKind::TOGGLE, 3, 6);
    let meter = m.widget_bounds(0).unwrap();
    let toggle = m.widget_bounds(1).unwrap();
    let initial = m.bounds();
    m.size = Some((40, 40));
    let grown = m.widget_bounds(0).unwrap();
    assert_eq!(grown.width, meter.width, "the toggle is past the corner");
    assert_eq!(grown.height - meter.height, m.bounds().height - initial.height);
    assert!(grown.intersection(toggle).is_none());

    // Alone, it takes all of it.
    m.size = None;
    m.panel.width = 3;
    m.panel.height = 6;
    m.panel.widgets.truncate(1);
    let meter = m.widget_bounds(0).unwrap();
    let initial = m.bounds();
    m.size = Some((40, 40));
    let grown = m.widget_bounds(0).unwrap();
    assert_eq!(grown.height - meter.height, m.bounds().height - initial.height);
    assert_eq!(grown.width - meter.width, m.bounds().width - initial.width);
}

/// A control below a scope moves down as the scope grows, so it stays clear of
/// the scope and inside the tile. A control above the scope stays put.
#[test]
fn a_growing_scope_moves_the_controls_below_it_down() {
    let mut m = module(1, 0.0, 0.0);
    m.panel = PanelView {
        width: 9,
        height: 11,
        widgets: vec![
            knob(0, 0),
            WidgetView {
                kind: WidgetViewKind::Scope {
                    signal: kudelma_style::SignalRole::Audio,
                },
                x: 0,
                y: 3,
                label: String::new(),
                hover: HoverText::default(),
                hidden: false,
                exposed: false,
                inert: false,
                unused: None,
                given_size: None,
                takes_modulation: false,
                level: false,
                joined: None,
            },
            knob(0, 8),
        ],
        ..PanelView::default()
    };
    let above = m.widget_bounds(0).unwrap();
    let below = m.widget_bounds(2).unwrap();
    let initial = m.bounds();
    m.size = Some((40, 40));
    let grown = m.bounds().height - initial.height;
    assert!(grown > 0.0);

    assert_eq!(m.widget_bounds(0).unwrap(), above);
    let scope = m.widget_bounds(1).unwrap();
    let moved = m.widget_bounds(2).unwrap();
    assert_eq!(moved.y - below.y, grown);
    assert_eq!(moved.x, below.x);
    assert_eq!(moved.size(), below.size());
    assert!(scope.intersection(moved).is_none());
    assert!(moved.y + moved.height <= m.bounds().y + m.bounds().height);
}

/// A saved size grows displays, ports, and hit bounds while controls stay put.
#[test]
fn growable_tiles_use_saved_dimensions() {
    let mut m = module(1, 0.0, 0.0);
    m.panel = PanelView {
        width: 12,
        height: 6,
        widgets: vec![
            knob(0, 0),
            WidgetView {
                kind: WidgetViewKind::Scope {
                    signal: kudelma_style::SignalRole::Audio,
                },
                x: 3,
                y: 0,
                label: String::new(),
                hover: HoverText::default(),
                hidden: false,
                exposed: false,
                inert: false,
                unused: None,
                given_size: None,
                takes_modulation: false,
                level: false,
                joined: None,
            },
        ],
        ..PanelView::default()
    };
    let initial = m.bounds();
    let knob = m.widget_bounds(0).unwrap();
    let scope = m.widget_bounds(1).unwrap();
    let first_port = m.input_position(0);
    let output = m.output_position(0);
    m.size = Some((40, 30));
    let bounds = m.bounds();
    assert_eq!(bounds.size(), Size::new(40.0 * GRID, 30.0 * GRID));
    assert_eq!(m.widget_bounds(0).unwrap(), knob);
    let enlarged = m.widget_bounds(1).unwrap();
    assert_eq!(enlarged.width - scope.width, bounds.width - initial.width);
    assert_eq!(enlarged.height - scope.height, bounds.height - initial.height);
    // Ports keep their rows: the extra height goes to the displays.
    assert_eq!(m.input_position(0).y, first_port.y);
    assert!(m.output_position(0).x > output.x);
    let scene = Scene::new(vec![m], Vec::new());
    assert!(scene.module(1).unwrap().bounds().contains(Point::new(
        bounds.x + bounds.width - 1.0,
        bounds.y + bounds.height - 1.0
    )));
}

#[test]
fn panels_widen_and_heighten_tiles() {
    let mut m = module(1, 0.0, 0.0);
    assert_eq!(m.width(), TILE_WIDTH);
    m.panel = PanelView {
        width: 14,
        height: 8,
        widgets: vec![knob(0, 0), knob(3, 0)],
        ..PanelView::default()
    };
    // The panel, and half a unit on each side of it.
    assert_eq!(m.width(), 15.0 * GRID);
    // Under the header and the two port rows.
    assert!(m.height() >= HEADER + 2.0 * ROW + 8.0 * GRID);
    assert_eq!(m.height() % GRID, 0.0);
    // Outputs move to the new right edge.
    assert_eq!(m.output_position(0).x, 15.0 * GRID);
    // The panel starts half a unit in, under the port rows.
    let first = m.widget_bounds(0).unwrap();
    assert_eq!(first.x, 0.5 * GRID);
    assert!(first.y > m.input_position(1).y + ROW * 0.5);
    assert_eq!(first.width, 3.0 * GRID);
    assert_eq!(m.widget_bounds(1).unwrap().x, 3.5 * GRID);
}

#[test]
fn narrow_panels_are_centred() {
    let mut m = module(1, 0.0, 0.0);
    m.panel = PanelView {
        width: 1,
        height: 1,
        widgets: Vec::new(),
        ..PanelView::default()
    };
    // 11 units wide, 1 for the panel, 5 spare on each side.
    assert_eq!(m.panel_origin().x, 5.0 * GRID);
}

#[test]
fn controls_take_the_press_and_lights_do_not() {
    let mut m = module(1, 0.0, 0.0);
    m.panel = PanelView {
        width: 6,
        height: 3,
        widgets: vec![
            knob(0, 0),
            WidgetView {
                kind: WidgetViewKind::LIGHT,
                x: 3,
                y: 0,
                label: "l".into(),
                hover: HoverText::default(),
                hidden: false,
                exposed: false,
                inert: false,
                unused: None,
                given_size: None,
                takes_modulation: false,
                level: false,
                joined: None,
            },
        ],
        ..PanelView::default()
    };
    let knob_centre = m.widget_bounds(0).unwrap().center();
    let light_centre = m.widget_bounds(1).unwrap().center();
    let scene = Scene::new(vec![m], Vec::new());
    assert_eq!(
        scene.hit(knob_centre, PORT_HIT_RADIUS),
        Hit::Widget { module: 1, widget: 0 }
    );
    assert_eq!(scene.hit(light_centre, PORT_HIT_RADIUS), Hit::Module(1));
}

#[test]
fn long_labels_are_cut() {
    assert_eq!(fit_label("in", 37.0, 9.0), "in");
    let cut = fit_label("a-very-long-label", 37.0, 9.0);
    assert!(cut.ends_with('…'), "{cut}");
    assert!(cut.chars().count() <= 8);
}

#[test]
fn narrow_letters_leave_room() {
    // A knob caption is 3 grid units wide (panels.md, Labels and hover
    // text): "Division" fits, "Bandpass" and "Resonance" are cut.
    let knob = 3.0 * GRID;
    let size = crate::tile_text::LABEL_SIZE;
    assert_eq!(fit_label("Division", knob, size), "Division");
    assert_eq!(fit_label("Bandpass", knob, size), "Bandp…");
    assert!(fit_label("Resonance", knob, size).ends_with('…'));
    assert_eq!(fit_label("", knob, size), "");
    // A port label on the narrowest tile has room for these.
    let column = module(1, 0.0, 0.0).label_width(false, 0);
    assert_eq!(fit_label("Lowpass", column, size), "Lowpass");
    assert_eq!(fit_label("Velocity", column, size), "Velocity");
}

#[test]
fn height_snaps_to_grid() {
    let m = module(1, 0.0, 0.0);
    assert_eq!(m.height() % GRID, 0.0);
    assert!(m.height() >= HEADER + 2.0 * ROW);
}

#[test]
fn hits_ports_before_tiles() {
    let scene = Scene::new(vec![module(1, 0.0, 0.0), module(2, 400.0, 0.0)], Vec::new());
    let m = scene.module(1).unwrap();
    let input = m.input_position(1);
    assert_eq!(
        scene.hit(input + Vector::new(2.0, 1.0), PORT_HIT_RADIUS),
        Hit::Port(PortRef {
            module: 1,
            output: false,
            index: 1
        })
    );
    let output = m.output_position(0);
    assert_eq!(
        scene.hit(output, PORT_HIT_RADIUS),
        Hit::Port(PortRef {
            module: 1,
            output: true,
            index: 0
        })
    );
    assert_eq!(scene.hit(Point::new(60.0, 10.0), PORT_HIT_RADIUS), Hit::Module(1));
    assert_eq!(scene.hit(Point::new(320.0, 10.0), PORT_HIT_RADIUS), Hit::Nothing);
}

#[test]
fn later_tiles_win() {
    let scene = Scene::new(vec![module(1, 0.0, 0.0), module(2, 40.0, 0.0)], Vec::new());
    assert_eq!(scene.hit(Point::new(60.0, 10.0), PORT_HIT_RADIUS), Hit::Module(2));
}

#[test]
fn moving_changes_generation() {
    let mut scene = Scene::new(vec![module(1, 0.0, 0.0)], Vec::new());
    let before = scene.generation();
    scene.move_modules(&[1], Vector::new(GRID, 0.0));
    assert_ne!(scene.generation(), before);
    assert_eq!(scene.module(1).unwrap().position, Point::new(GRID, 0.0));
}

#[test]
fn hits_cables_where_they_are_drawn() {
    let cable = CableView {
        from: (1, 0),
        to: (2, 0),
        signal: kudelma_style::SignalRole::Audio,
        width: crate::CableWidth::Mono,
        delayed: false,
    };
    let scene = Scene::new(vec![module(1, 0.0, 0.0), module(2, 400.0, 200.0)], vec![cable]);
    let from = scene.module(1).unwrap().output_position(0);
    let to = scene.module(2).unwrap().input_position(0);
    // The middle of a forward curve is the midpoint of its ends.
    let middle = Point::new((from.x + to.x) / 2.0, (from.y + to.y) / 2.0);
    assert_eq!(scene.hit(middle, PORT_HIT_RADIUS), Hit::Cable(0));
    assert_eq!(
        scene.hit(middle + Vector::new(0.0, 40.0), PORT_HIT_RADIUS),
        Hit::Nothing
    );
}

/// At a distant zoom the stroke's physical-pixel minimum still takes the pointer.
#[test]
fn distant_cable_hit_testing_includes_the_minimum_pixel_stroke() {
    let scene = Scene::new(
        vec![module(1, 0.0, 0.0), module(2, 400.0, 0.0)],
        vec![CableView {
            from: (1, 0),
            to: (2, 0),
            signal: kudelma_style::SignalRole::Audio,
            width: crate::CableWidth::StereoBundle,
            delayed: false,
        }],
    );
    let from = scene.module(1).unwrap().output_position(0);
    let to = scene.module(2).unwrap().input_position(0);
    let point = Point::new((from.x + to.x) / 2.0, (from.y + to.y) / 2.0 + 28.0);
    let radius = TILE_WIDTH * 0.25;
    assert_eq!(
        scene.hit_at_scale(point, radius, 0.05, crate::Steps::default(), &DARK.canvas.cable),
        Hit::Cable(0)
    );
    assert_eq!(
        scene.hit_at_scale(point, radius, 0.1, crate::Steps::default(), &DARK.canvas.cable),
        Hit::Nothing
    );
}

#[test]
fn box_selection() {
    let scene = Scene::new(vec![module(1, 0.0, 0.0), module(2, 300.0, 0.0)], Vec::new());
    let area = Rect::new(Point::new(-10.0, -10.0), Size::new(150.0, 20.0));
    assert_eq!(scene.modules_in(area), vec![1]);
}

#[test]
fn snapping() {
    assert_eq!(snap(Point::new(16.0, -8.0)), Point::new(20.0, 0.0));
}

/// A tile with two outputs, the second driving 12 assignments.
fn badged(id: u32, position: Point) -> ModuleView {
    let mut m = ModuleView {
        size: None,
        unknown: false,
        voices: 1,
        id,
        title: String::new(),
        hover: crate::scene::HoverText::default(),
        choice_icon: None,
        icon: None,
        position,
        inputs: vec![port("in")],
        outputs: vec![port("a"), port("b")],
        panel: PanelView::default(),
    };
    m.outputs[1].badge = 12;
    m
}

/// A badge sits above and right of its port: clear of the marker and of
/// the cable, which leaves the port to the right at the port's height.
#[test]
fn a_badge_clears_its_port_and_cable() {
    let scene = Scene::new(vec![badged(1, Point::ORIGIN)], Vec::new());
    let m = scene.module(1).unwrap();
    assert_eq!(scene.badge_bounds(1, 0), None);
    let badge = scene.badge_bounds(1, 1).unwrap();
    let port = m.output_position(1);
    assert!(badge.x > port.x + DARK.jack_reach(m.outputs[1].shape));
    assert!(badge.y + badge.height < port.y);
    // Wider than tall for two digits, and clear of the port above.
    assert!(badge.width > badge.height);
    assert!(badge.y > m.output_position(0).y);
}

/// #249: with another tile close to its right, a badge moves inside
/// its own tile, so it covers none of the other tile's ports or the
/// cables into them. It still clears its own port and cable. Moving the
/// other tile away puts it back outside.
#[test]
fn a_badge_moves_inside_its_tile_when_another_tile_is_close() {
    let left = badged(1, Point::ORIGIN);
    let edge = left.bounds().x + left.bounds().width;
    let right = badged(2, Point::new(edge + GRID, 0.0));
    let mut scene = Scene::new(vec![left, right], Vec::new());

    let tile = scene.module(1).unwrap().bounds();
    let badge = scene.badge_bounds(1, 1).unwrap();
    let port = scene.module(1).unwrap().output_position(1);
    assert!(
        badge.x >= tile.x && badge.x + badge.width < port.x - DARK.jack_reach(PortShape::Circle),
        "{badge:?}"
    );
    assert!(badge.y + badge.height < port.y);
    let neighbour = scene.module(2).unwrap();
    for index in 0..neighbour.inputs.len() {
        let input = neighbour.input_position(index);
        let r = DARK.jack_reach(neighbour.inputs[index].shape);
        let reach = Rect::new(Point::new(input.x - GRID, input.y - r), Size::new(GRID + r, 2.0 * r));
        assert!(!badge.intersects(reach), "badge {badge:?} covers input {index}");
    }
    assert!(!badge.intersects(neighbour.bounds()));
    // The click target moves with it.
    assert_eq!(
        scene.hit(badge.center(), PORT_HIT_RADIUS),
        Hit::Badge(PortRef {
            module: 1,
            output: true,
            index: 1
        })
    );
    // The rightmost tile has nothing beside it, so its badge stays out.
    let far = scene.badge_bounds(2, 1).unwrap();
    assert!(far.x > scene.module(2).unwrap().output_position(1).x);

    // Four grid units apart, as the auto layout leaves columns, the
    // badge goes back outside.
    scene.move_modules(&[2], Vector::new(3.0 * GRID, 0.0));
    let badge = scene.badge_bounds(1, 1).unwrap();
    assert!(badge.x > port.x + DARK.jack_reach(PortShape::Circle), "{badge:?}");
}

/// A tile moved on top of an inside badge keeps its input: a click
/// that reaches both the badge and that input hits the input, not the
/// badge (#249).
#[test]
fn a_neighbour_input_wins_over_a_badge_under_it() {
    let left = badged(1, Point::ORIGIN);
    let edge = left.bounds().x + left.bounds().width;
    let right = badged(2, Point::new(edge + GRID, 0.0));
    let mut scene = Scene::new(vec![left, right], Vec::new());
    let badge = scene.badge_bounds(1, 1).unwrap().center();

    // Move the neighbour so its first input sits on the badge.
    let input = scene.module(2).unwrap().input_position(0);
    scene.move_modules(&[2], badge - input);
    assert!(scene.badge_bounds(1, 1).unwrap().contains(badge));
    assert_eq!(
        scene.hit(badge, PORT_HIT_RADIUS),
        Hit::Port(PortRef {
            module: 2,
            output: false,
            index: 0
        })
    );
}

/// A tile that holds one widget in a panel of this size.
fn tile_with(kind: WidgetViewKind, width: u8, height: u8) -> ModuleView {
    let mut tile = module(1, 0.0, 0.0);
    tile.panel = PanelView {
        width,
        height,
        widgets: vec![WidgetView {
            takes_modulation: crate::scene::tests::takes_modulation(&kind),
            level: false,
            joined: None,
            kind,
            x: 0,
            y: 0,
            label: String::new(),
            hover: HoverText::default(),
            hidden: false,
            exposed: false,
            inert: false,
            unused: None,
            given_size: None,
        }],
        ..PanelView::default()
    };
    tile
}

/// A tile with one meter, with or without a clip light.
fn meter_module(clips: bool) -> ModuleView {
    tile_with(
        WidgetViewKind::Meter {
            zero: 0.0,
            clips,
            strip: false,
        },
        3,
        6,
    )
}

/// A press in a meter's top row finds its clip light, and a press lower down
/// finds only the meter. A meter with no light finds neither.
#[test]
fn a_clip_light_takes_the_top_row_of_its_meter() {
    let module = meter_module(true);
    let rect = module.widget_bounds(0).unwrap();
    let top = Point::new(rect.center_x(), rect.y + 2.0);
    let middle = rect.center();
    assert_eq!(module.clip_light_at(top), Some(0));
    assert_eq!(module.clip_meter_at(top), Some(0));
    assert_eq!(module.clip_light_at(middle), None);
    assert_eq!(module.clip_meter_at(middle), Some(0));
    let plain = meter_module(false);
    assert_eq!(plain.clip_meter_at(top), None);
    assert_eq!(plain.clip_light_at(top), None);
}

/// Each kind that grows takes a resized tile's extra size, and its tile has a
/// handle. A new kind that compiles but is left out would not grow.
#[test]
fn every_growing_display_takes_the_room() {
    for kind in [
        WidgetViewKind::Scope {
            signal: kudelma_style::SignalRole::Audio,
        },
        WidgetViewKind::LevelHistory,
        WidgetViewKind::Spectrum,
        WidgetViewKind::XyScope {
            signal: kudelma_style::SignalRole::Audio,
        },
    ] {
        let mut tile = tile_with(kind.clone(), 9, 6);
        assert!(tile.is_growable(), "{kind:?}");
        let before = tile.widget_bounds(0).unwrap();
        tile.size = Some((40, 40));
        let after = tile.widget_bounds(0).unwrap();
        assert!(after.width > before.width && after.height > before.height, "{kind:?}");
    }
}

/// A widget below a level history or a spectrum moves down on a resize, so
/// the display does not cover it.
#[test]
fn a_widget_below_any_trace_display_moves_down() {
    for kind in [
        WidgetViewKind::Scope {
            signal: kudelma_style::SignalRole::Audio,
        },
        WidgetViewKind::LevelHistory,
        WidgetViewKind::Spectrum,
        WidgetViewKind::XyScope {
            signal: kudelma_style::SignalRole::Audio,
        },
    ] {
        let mut tile = tile_with(kind.clone(), 9, 9);
        tile.panel.widgets.push(WidgetView {
            kind: WidgetViewKind::TOGGLE,
            x: 0,
            y: 6,
            label: String::new(),
            hover: HoverText::default(),
            hidden: false,
            exposed: false,
            inert: false,
            unused: None,
            given_size: None,
            takes_modulation: true,
            level: false,
            joined: None,
        });
        tile.size = Some((40, 40));
        let display = tile.widget_bounds(0).unwrap();
        let below = tile.widget_bounds(1).unwrap();
        assert!(below.y >= display.y + display.height, "{kind:?}");
    }
}

/// With two trace displays in one column, the lower takes the extra height,
/// and the upper keeps its own, so neither covers the other.
#[test]
fn stacked_displays_never_cover_each_other() {
    let mut tile = tile_with(WidgetViewKind::LevelHistory, 9, 12);
    tile.panel.widgets.push(WidgetView {
        kind: WidgetViewKind::Spectrum,
        x: 0,
        y: 7,
        label: String::new(),
        hover: HoverText::default(),
        hidden: false,
        exposed: false,
        inert: false,
        unused: None,
        given_size: None,
        takes_modulation: false,
        level: false,
        joined: None,
    });
    tile.size = Some((40, 60));
    let upper = tile.widget_bounds(0).unwrap();
    let lower = tile.widget_bounds(1).unwrap();
    assert_eq!(upper.height, 6.0 * GRID, "the upper keeps its height");
    assert!(lower.height > 5.0 * GRID, "the lower grows");
    assert!(upper.y + upper.height <= lower.y);
    assert!(lower.y + lower.height <= tile.bounds().y + tile.bounds().height);
}

/// A shown widget of `kind` at (`x`, `y`) in grid units.
fn placed(kind: WidgetViewKind, x: u8, y: u8) -> WidgetView {
    WidgetView {
        takes_modulation: crate::scene::tests::takes_modulation(&kind),
        level: false,
        joined: None,
        kind,
        x,
        y,
        label: String::new(),
        hover: HoverText::default(),
        hidden: false,
        exposed: false,
        inert: false,
        unused: None,
        given_size: None,
    }
}

/// A tile whose panel, `width` × `height` grid units, holds `widgets`.
fn tile_of(width: u8, height: u8, widgets: Vec<WidgetView>) -> ModuleView {
    let mut tile = module(1, 0.0, 0.0);
    tile.panel = PanelView {
        width,
        height,
        widgets,
        ..PanelView::default()
    };
    tile
}

/// The tile's extra width and height in world units.
fn extra(tile: &ModuleView) -> Size {
    tile.size() - tile.minimum_size()
}

/// Panics if two shown widgets overlap, or one leaves the tile.
fn assert_laid_out(tile: &ModuleView) {
    let tile_bounds = tile.bounds();
    let rects: Vec<(usize, Rect)> = (0..tile.panel.widgets.len())
        .filter_map(|i| tile.widget_bounds(i).map(|r| (i, r)))
        .collect();
    for &(i, a) in &rects {
        assert!(
            a.x >= tile_bounds.x
                && a.y >= tile_bounds.y
                && a.x + a.width <= tile_bounds.x + tile_bounds.width + 0.01
                && a.y + a.height <= tile_bounds.y + tile_bounds.height + 0.01,
            "widget {i} at {a:?} leaves the tile {tile_bounds:?}"
        );
        for &(j, b) in rects.iter().filter(|(j, _)| *j > i) {
            let apart = a.x + a.width <= b.x + 0.01
                || b.x + b.width <= a.x + 0.01
                || a.y + a.height <= b.y + 0.01
                || b.y + b.height <= a.y + 0.01;
            assert!(apart, "widgets {i} at {a:?} and {j} at {b:?} overlap");
        }
    }
}

/// Two trace displays side by side with level bottoms: on a wide tile the
/// right one grows wider and the left one keeps its width, both grow taller,
/// and they do not overlap (`docs/design/panels.md`, Resizable tiles).
#[test]
fn displays_side_by_side_share_a_wide_tile() {
    let mut tile = tile_of(
        19,
        5,
        vec![
            placed(
                WidgetViewKind::Scope {
                    signal: kudelma_style::SignalRole::Audio,
                },
                0,
                0,
            ),
            placed(WidgetViewKind::Spectrum, 10, 0),
        ],
    );
    tile.size = Some((50, 40));
    let (left, right) = (tile.widget_bounds(0).unwrap(), tile.widget_bounds(1).unwrap());
    assert_eq!(left.width, 9.0 * GRID, "the left one keeps its width");
    assert_eq!(
        right.width,
        9.0 * GRID + extra(&tile).width,
        "the right one grows wider"
    );
    assert_eq!(left.height, 5.0 * GRID + extra(&tile).height, "both grow taller");
    assert_eq!(right.height, left.height);
    assert_laid_out(&tile);
}

/// Two stacked displays of equal width both grow wider, and only the lower
/// grows taller.
#[test]
fn stacked_displays_of_equal_width_both_widen() {
    let mut tile = tile_of(
        9,
        12,
        vec![
            placed(WidgetViewKind::LevelHistory, 0, 0),
            placed(WidgetViewKind::Spectrum, 0, 7),
        ],
    );
    tile.size = Some((40, 40));
    let (upper, lower) = (tile.widget_bounds(0).unwrap(), tile.widget_bounds(1).unwrap());
    let extra = extra(&tile);
    assert_eq!(upper.width, 9.0 * GRID + extra.width);
    assert_eq!(lower.width, upper.width);
    assert_eq!(upper.height, 6.0 * GRID, "the upper keeps its height");
    assert_eq!(lower.height, 5.0 * GRID + extra.height);
    assert_laid_out(&tile);
}

/// A widget whose left edge is at or past the far right edge moves right by
/// the extra width, whatever its rows: one beside the display, one that
/// shares only some of its rows, and one past its lower right corner, which
/// also moves down.
#[test]
fn a_widget_past_the_far_right_edge_moves_right() {
    let mut tile = tile_of(
        15,
        11,
        vec![
            placed(
                WidgetViewKind::Scope {
                    signal: kudelma_style::SignalRole::Audio,
                },
                0,
                0,
            ),
            knob(9, 0),
            knob(9, 4),
            knob(12, 8),
        ],
    );
    let before: Vec<Rect> = (1..4).map(|i| tile.widget_bounds(i).unwrap()).collect();
    tile.size = Some((50, 40));
    let extra = extra(&tile);
    let after: Vec<Rect> = (1..4).map(|i| tile.widget_bounds(i).unwrap()).collect();
    for (b, a) in before.iter().zip(&after) {
        assert_eq!(a.x, b.x + extra.width, "moved right");
        assert_eq!(a.size(), b.size(), "a knob does not grow");
    }
    assert_eq!(after[0].y, before[0].y, "beside the display: not moved down");
    assert_eq!(after[1].y, before[1].y, "some of its rows: not moved down");
    assert_eq!(after[2].y, before[2].y + extra.height, "below the display too");
    assert_laid_out(&tile);
}

/// On a wide tile, a row of controls below a narrower display splits at the
/// display's right edge: the controls past it move right, and the others
/// stay. All of them move down, with no overlap.
#[test]
fn a_row_below_a_narrower_display_splits_at_its_edge() {
    let mut widgets = vec![placed(
        WidgetViewKind::Scope {
            signal: kudelma_style::SignalRole::Audio,
        },
        0,
        0,
    )];
    widgets.extend((0..5).map(|i| knob(3 * i, 5)));
    let mut tile = tile_of(15, 8, widgets);
    let before: Vec<Rect> = (1..6).map(|i| tile.widget_bounds(i).unwrap()).collect();
    tile.size = Some((50, 40));
    let extra = extra(&tile);
    for (i, b) in before.iter().enumerate() {
        let a = tile.widget_bounds(i + 1).unwrap();
        let right = if 3 * i >= 9 { extra.width } else { 0.0 };
        assert_eq!(
            a.position(),
            b.position() + Vector::new(right, extra.height),
            "knob {i}"
        );
    }
    assert_laid_out(&tile);
}

/// A meter moved right by a display's edge keeps its declared width, and one
/// moved down keeps its declared height, so neither leaves the tile. Each
/// still grows the other way when nothing stops it.
#[test]
fn a_meter_moved_by_a_display_keeps_that_size() {
    let meter = || WidgetViewKind::Meter {
        zero: 0.0,
        clips: false,
        strip: false,
    };
    let mut right = tile_of(
        12,
        6,
        vec![
            placed(
                WidgetViewKind::Scope {
                    signal: kudelma_style::SignalRole::Audio,
                },
                0,
                0,
            ),
            placed(meter(), 9, 0),
        ],
    );
    right.size = Some((50, 40));
    let moved = right.widget_bounds(1).unwrap();
    assert_eq!(moved.width, 3.0 * GRID, "keeps its width");
    assert_eq!(moved.height, 6.0 * GRID + extra(&right).height, "still grows taller");
    assert_laid_out(&right);

    let mut down = tile_of(
        9,
        11,
        vec![
            placed(
                WidgetViewKind::Scope {
                    signal: kudelma_style::SignalRole::Audio,
                },
                0,
                0,
            ),
            placed(meter(), 0, 5),
        ],
    );
    down.size = Some((50, 40));
    let moved = down.widget_bounds(1).unwrap();
    assert_eq!(moved.height, 6.0 * GRID, "keeps its height");
    assert_eq!(moved.width, 3.0 * GRID + extra(&down).width, "still grows wider");
    assert_laid_out(&down);
}

/// On a panel with displays both stacked and side by side, a meter, and
/// controls, no two widgets overlap after a resize, and none leaves the
/// tile, at several sizes.
#[test]
fn mixed_displays_never_overlap_after_a_resize() {
    let mut tile = tile_of(
        22,
        15,
        vec![
            placed(WidgetViewKind::LevelHistory, 0, 0),
            placed(WidgetViewKind::Spectrum, 0, 7),
            placed(
                WidgetViewKind::Scope {
                    signal: kudelma_style::SignalRole::Audio,
                },
                10,
                0,
            ),
            placed(
                WidgetViewKind::XyScope {
                    signal: kudelma_style::SignalRole::Audio,
                },
                10,
                7,
            ),
            placed(
                WidgetViewKind::Meter {
                    zero: 0.0,
                    clips: true,
                    strip: false,
                },
                16,
                7,
            ),
            knob(19, 0),
            knob(0, 12),
            placed(WidgetViewKind::TOGGLE, 3, 12),
        ],
    );
    assert_laid_out(&tile);
    for size in [(30, 20), (40, 30), (64, 64), (64, 20), (30, 64)] {
        tile.size = Some(size);
        assert_laid_out(&tile);
    }
}

/// A growing XY scope moves the controls below it down, so it does not cover
/// them (`docs/design/panels.md`, Resizable tiles).
#[test]
fn a_growing_xy_scope_moves_what_is_below_it() {
    let mut tile = tile_with(
        WidgetViewKind::XyScope {
            signal: kudelma_style::SignalRole::Audio,
        },
        6,
        11,
    );
    tile.panel.widgets.push(WidgetView {
        kind: WidgetViewKind::TOGGLE,
        x: 0,
        y: 8,
        label: String::new(),
        hover: HoverText::default(),
        hidden: false,
        exposed: false,
        inert: false,
        unused: None,
        given_size: None,
        takes_modulation: true,
        level: false,
        joined: None,
    });
    let before = tile.widget_bounds(1).unwrap().y;
    tile.size = Some((40, 40));
    let scope = tile.widget_bounds(0).unwrap();
    let below = tile.widget_bounds(1).unwrap();
    assert!(below.y > before);
    assert!(below.y >= scope.y + scope.height);
}

/// The tile's geometry is read from the one definition when the canvas
/// builds: each constant is its token, so the tokens and the tiles cannot
/// drift (visual-system.md, How the definition is built).
#[test]
fn the_geometry_constants_are_the_tokens() {
    let tile = &DARK.canvas.tile;
    assert_eq!(GRID, tile.grid);
    assert_eq!(HEADER, tile.header);
    assert_eq!(ROW, tile.row);
    assert_eq!(PADDING, tile.padding);
    assert_eq!(PANEL_TOP, tile.panel_top);
    assert_eq!(TILE_WIDTH, f32::from(MIN_COLUMNS) * tile.grid);
    assert_eq!(crate::tile_text::TITLE_SIZE, DARK.canvas.text.title);
    assert_eq!(crate::tile_text::LABEL_SIZE, DARK.canvas.text.label);
    assert_eq!(crate::tile_text::BADGE_SIZE, DARK.canvas.text.badge);
    assert_eq!(crate::input::DEFAULT_ZOOM, DARK.default_zoom());
    assert_eq!(crate::input::READABLE_ZOOM, DARK.detail_zooms().reduced);
}

/// A port's row is its target at every zoom: its side's half of the tile,
/// 26 high at 100%, from the tile's edge to its middle (visual-system.md,
/// Jacks; criterion 919).
#[test]
fn a_ports_row_is_its_target() {
    let scene = Scene::new(vec![module(1, 0.0, 0.0)], Vec::new());
    let m = scene.module(1).unwrap();
    for (output, index) in [(false, 0), (false, 1), (true, 0)] {
        let row = m.port_row(output, index);
        assert_eq!(row.height, ROW);
        assert_eq!(row.width, m.width() * 0.5);
        let port = PortRef {
            module: 1,
            output,
            index,
        };
        for point in [
            Point::new(row.x + 1.0, row.y + 1.0),
            row.center(),
            Point::new(row.x + row.width - 1.0, row.y + row.height - 1.0),
        ] {
            assert_eq!(scene.hit(point, PORT_HIT_RADIUS), Hit::Port(port), "{point:?}");
        }
    }
    // The header is the handle.
    assert_eq!(
        scene.hit(Point::new(m.width() * 0.5, HEADER * 0.5), PORT_HIT_RADIUS),
        Hit::Module(1)
    );
}

/// A tile drawn later covers the port rows of a tile under it: a press on
/// the upper tile's header there takes that tile, not the row below. The
/// part of a jack's disc outside its own tile stays a target.
#[test]
fn a_covered_port_row_takes_no_press() {
    let scene = Scene::new(vec![module(1, 0.0, 0.0), module(2, 40.0, 30.0)], Vec::new());
    assert_eq!(scene.hit(Point::new(60.0, 50.0), PORT_HIT_RADIUS), Hit::Module(2));
    let input = PortRef {
        module: 1,
        output: false,
        index: 0,
    };
    // Where nothing covers it, the row is the port's.
    assert_eq!(
        scene.hit(Point::new(20.0, HEADER + 5.0), PORT_HIT_RADIUS),
        Hit::Port(input)
    );
    // Its jack's disc outside the tile, left of its edge.
    assert_eq!(
        scene.hit(Point::new(-5.0, HEADER + 13.0), PORT_HIT_RADIUS),
        Hit::Port(input)
    );
    // Jacks are drawn above every tile: tile 1's output jack, under tile 2,
    // still takes a press on the jack as drawn, inside both tiles.
    let output = PortRef {
        module: 1,
        output: true,
        index: 0,
    };
    let jack = scene.module(1).unwrap().output_position(0);
    let on_jack = Point::new(jack.x - 2.0, jack.y);
    assert!(scene.module(2).unwrap().bounds().contains(on_jack));
    assert_eq!(scene.hit(on_jack, PORT_HIT_RADIUS), Hit::Port(output));
    // The rest of the grown radius, far out, inside both tiles, is tile 2's.
    let on_radius = Point::new(jack.x - 15.0, jack.y);
    assert!(on_radius.distance(jack) > DARK.jack_reach(PortShape::Circle));
    assert_eq!(scene.hit(on_radius, 20.0), Hit::Module(2));
}

/// A badge's grown target, round its pill, gives way to every port but its
/// own: a press there on the output above it takes that output, on its row
/// and on its jack's disc, and a press on the badge's own output's disc
/// takes the badge. The pill as drawn takes its own presses.
#[test]
fn a_badge_gives_way_to_the_output_above_it() {
    let above = PortRef {
        module: 1,
        output: true,
        index: 0,
    };
    let own = PortRef { index: 1, ..above };
    // Outside the tile, the badge's target meets the disc of the output
    // above: there the output takes the press.
    let scene = Scene::new(vec![badged(1, Point::ORIGIN)], Vec::new());
    let m = scene.module(1).unwrap();
    let target = scene.badge_target(1, 1).unwrap();
    let jack = m.output_position(0);
    let on_disc = Point::new(target.x + 1.0, target.y + 1.0);
    assert!(on_disc.distance(jack) < PORT_HIT_RADIUS, "{on_disc:?} {jack:?}");
    assert_eq!(scene.hit(on_disc, PORT_HIT_RADIUS), Hit::Port(above));
    assert_eq!(
        scene.hit(scene.badge_bounds(1, 1).unwrap().center(), PORT_HIT_RADIUS),
        Hit::Badge(own)
    );
    // Its own output's disc gives way to the badge.
    let own_jack = m.output_position(1);
    let near_own = Point::new(target.x + 1.0, target.y + target.height - 1.0);
    assert!(near_own.distance(own_jack) < PORT_HIT_RADIUS && near_own.distance(jack) > PORT_HIT_RADIUS);
    assert_eq!(scene.hit(near_own, PORT_HIT_RADIUS), Hit::Badge(own));
    // Inside the tile, beside a close neighbour, the target meets the row
    // of the output above: the row takes the press.
    let left = badged(1, Point::ORIGIN);
    let edge = left.bounds().x + left.bounds().width;
    let scene = Scene::new(vec![left, badged(2, Point::new(edge + GRID, 0.0))], Vec::new());
    let m = scene.module(1).unwrap();
    let target = scene.badge_target(1, 1).unwrap();
    let row = m.port_row(true, 0);
    let pill = scene.badge_bounds(1, 1).unwrap();
    let on_row = Point::new(target.x + 1.0, target.y + 1.0);
    assert!(target.contains(on_row) && row.contains(on_row) && !pill.contains(on_row));
    assert_eq!(scene.hit(on_row, PORT_HIT_RADIUS), Hit::Port(above));
    assert_eq!(scene.hit(pill.center(), PORT_HIT_RADIUS), Hit::Badge(own));
}

/// How far a badge's own presses reach through its pill's centre, across
/// and down, in world units: where a press there takes the badge.
fn badge_reach(scene: &Scene) -> (f32, f32) {
    let c = scene.badge_bounds(1, 1).unwrap().center();
    let own = |p: Point| matches!(scene.hit(p, PORT_HIT_RADIUS), Hit::Badge(_));
    let run = |dx: f32, dy: f32| {
        [-1.0f32, 1.0]
            .into_iter()
            .map(|s| {
                let mut k = 0.0;
                while own(Point::new(c.x + s * k * dx, c.y + s * k * dy)) && k < 40.0 {
                    k += 0.25;
                }
                k
            })
            .sum::<f32>()
    };
    (run(1.0, 0.0), run(0.0, 1.0))
}

/// The badge is Module anatomy's one listed exception to the 24 px target:
/// its target is 24 px each way about its pill, but its margin gives way to
/// the output above, so what stays the badge's is at least 23 × 24 px
/// outside its tile and 21 × 19 px inside it beside a close neighbour. This
/// test fails if either shrinks below what the spec lists.
#[test]
fn a_badges_own_target_is_its_listed_exception() {
    let outside = Scene::new(vec![badged(1, Point::ORIGIN)], Vec::new());
    let (across, down) = badge_reach(&outside);
    assert!(across >= 23.0 && down >= 24.0, "outside: {across} × {down}");
    let left = badged(1, Point::ORIGIN);
    let edge = left.bounds().x + left.bounds().width;
    let inside = Scene::new(vec![left, badged(2, Point::new(edge + GRID, 0.0))], Vec::new());
    let (across, down) = badge_reach(&inside);
    assert!(across >= 21.0 && down >= 19.0, "inside: {across} × {down}");
}

/// A designed panel sets the tile's size: its display does not grow, and a
/// display it made larger has that size. Frames and labels are placed from
/// the panel's corner, on the grid.
#[test]
fn a_designed_panel_does_not_grow() {
    let mut m = module(1, 0.0, 0.0);
    m.panel = PanelView {
        width: 14,
        height: 10,
        widgets: vec![WidgetView {
            kind: WidgetViewKind::Scope {
                signal: kudelma_style::SignalRole::Audio,
            },
            x: 0,
            y: 0,
            label: String::new(),
            hover: HoverText::default(),
            hidden: false,
            exposed: false,
            inert: false,
            unused: None,
            given_size: Some((14, 7)),
            takes_modulation: false,
            level: false,
            joined: None,
        }],
        labels: vec![LabelView {
            x: 2,
            y: 8,
            width: 3,
            centred: false,
            text: "Mix".into(),
            before: 1,
            frames_before: 1,
            frame: None,
        }],
        frames: vec![FrameView {
            x: 0,
            y: 7,
            width: 6,
            height: 3,
            title: String::new(),
            widgets: 1..1,
        }],
        designed: true,
        ..PanelView::default()
    };
    let initial = m.bounds();
    m.size = Some((60, 60));
    assert!(!m.is_growable());
    assert_eq!(m.bounds(), initial, "a saved size changes nothing");
    let scope = m.widget_bounds(0).unwrap();
    assert_eq!(scope.size(), Size::new(14.0 * GRID, 7.0 * GRID));
    assert_eq!(
        m.label_bounds(0).unwrap(),
        Rect::new(
            Point::new(scope.x + 2.0 * GRID, scope.y + 8.0 * GRID),
            Size::new(3.0 * GRID, GRID)
        )
    );
    assert_eq!(
        m.frame_bounds(0).unwrap(),
        Rect::new(
            Point::new(scope.x, scope.y + 7.0 * GRID),
            Size::new(6.0 * GRID, 3.0 * GRID)
        )
    );
    assert_eq!(m.frame_bounds(1), None);
}

/// Every tile ends its padding under its panel, however many port rows it
/// has: the room that rounding its height to the grid leaves is between the
/// port rows and the panel (visual-system.md, The layout).
#[test]
fn every_tile_ends_its_padding_under_its_panel() {
    let mut seen = std::collections::BTreeSet::new();
    for inputs in 0..8 {
        let tile = ModuleView {
            inputs: vec![port("in"); inputs],
            panel: PanelView {
                width: 11,
                height: 3,
                ..Default::default()
            },
            ..module(1, 0.0, 0.0)
        };
        let origin = tile.panel_origin();
        let above = origin.y - (tile.position.y + HEADER + tile.rows() as f32 * ROW);
        assert!((PANEL_TOP..PANEL_TOP + GRID).contains(&above), "{inputs} rows: {above}");
        let under = tile.bounds().y + tile.height() - (origin.y + 3.0 * GRID);
        assert_eq!(under, PADDING, "{inputs} rows");
        seen.insert((above * 10.0) as i32);
    }
    assert!(seen.len() > 1, "the room varies with the rows");
}

/// What a widget of `kind` built by hand in a test says about a dropped
/// output. It mirrors `kudelma_core::WidgetKind::takes_modulation` and is not
/// the rule: the app sets the field from the descriptor, and tests here have
/// none.
pub(crate) fn takes_modulation(kind: &WidgetViewKind) -> bool {
    matches!(
        kind,
        WidgetViewKind::Knob { .. }
            | WidgetViewKind::Fader { .. }
            | WidgetViewKind::XyPad { .. }
            | WidgetViewKind::Range { .. }
            | WidgetViewKind::Number { .. }
            | WidgetViewKind::Toggle { .. }
            | WidgetViewKind::Select { .. }
    )
}

/// The canvas keeps no list of its own: a widget takes a drop exactly when the
/// app said so, whatever its kind (#431).
#[test]
fn a_drop_follows_what_the_app_set() {
    let widget = |kind| WidgetView {
        takes_modulation: takes_modulation(&kind),
        level: false,
        joined: None,
        kind,
        x: 0,
        y: 0,
        label: String::new(),
        hover: HoverText::default(),
        hidden: false,
        exposed: false,
        inert: false,
        unused: None,
        given_size: None,
    };
    let mut knob = widget(WidgetViewKind::Knob { steps: 0 });
    assert!(knob.accepts_modulation());
    knob.takes_modulation = false;
    assert!(!knob.accepts_modulation(), "a schedule edit's knob, say");
    let mut light = widget(WidgetViewKind::LIGHT);
    assert!(!light.accepts_modulation());
    light.takes_modulation = true;
    assert!(light.accepts_modulation());
}

/// A module of one input and six outputs whose 10 × 4 panel stands beside
/// the ports, with a knob at its right edge.
fn beside_ports() -> ModuleView {
    let mut m = module(1, 0.0, 0.0);
    m.inputs = vec![port("in")];
    m.outputs = (1..=6).map(|n| port(&format!("{n} gate"))).collect();
    m.panel = PanelView {
        width: 10,
        height: 4,
        widgets: vec![knob(0, 0), knob(7, 0)],
        beside_ports: true,
        bands: None,
        ..PanelView::default()
    };
    m
}

/// Beside the ports, the panel starts under the inputs alone, and the tile
/// is the panel and one label column wide (panels.md, Beside the ports).
#[test]
fn a_panel_beside_the_ports_starts_under_the_inputs() {
    let m = beside_ports();
    assert_eq!(m.width(), f32::from(10 + BESIDE_COLUMNS) * GRID + GRID);
    assert_eq!(m.panel_origin(), Point::new(0.5 * GRID, HEADER + ROW + PANEL_TOP));
    // As tall as the taller of the output column and the inputs and panel.
    let least = HEADER + (6.0 * ROW).max(ROW + PANEL_TOP + 4.0 * GRID) + PADDING;
    assert_eq!(m.height(), (least / GRID).ceil() * GRID);
    // The outputs keep their rows down the right edge.
    assert_eq!(m.output_position(0).x, m.width());
    assert_eq!(m.output_position(5).y, m.output_position(0).y + 5.0 * ROW);
}

/// No widget meets the output column, so every output row and its label
/// stay whole, and a press finds the port on its row and the knob on the
/// knob (panels.md, Beside the ports).
#[test]
fn no_widget_meets_the_output_column() {
    let m = beside_ports();
    let column = m.width() - m.output_column();
    for index in 0..m.panel.widgets.len() {
        let bounds = m.widget_bounds(index).unwrap();
        assert!(bounds.x + bounds.width <= column, "widget {index} at {bounds:?}");
        for output in 0..m.outputs.len() {
            let row = m.port_row(true, output);
            assert!(!row.intersects(bounds), "widget {index} meets output {output}");
        }
    }
    let knob = m.widget_bounds(1).unwrap().center();
    let output = m.output_position(2);
    let scene = Scene::new(vec![m], Vec::new());
    assert_eq!(scene.hit(knob, PORT_HIT_RADIUS), Hit::Widget { module: 1, widget: 1 });
    assert_eq!(
        scene.hit(output, PORT_HIT_RADIUS),
        Hit::Port(PortRef {
            module: 1,
            output: true,
            index: 2
        })
    );
}

mod half_growth;

/// The distance between two points.
fn dist(a: Point, b: Point) -> f32 {
    let d = a - b;
    (d.x * d.x + d.y * d.y).sqrt()
}

/// A tile with a lamp beside its output's jack.
fn lamped(id: u32) -> ModuleView {
    let mut m = module(id, 0.0, 0.0);
    m.panel.widgets.push(WidgetView {
        kind: WidgetViewKind::Light {
            name: NameSide::Above,
            beside: Some(0),
        },
        given_size: Some((0, 0)),
        takes_modulation: false,
        ..knob(0, 0)
    });
    m
}

/// Where a jack's hit disc and its lamp's pointer target overlap, the
/// press goes to the jack, as the lamp does nothing when pressed. Off the
/// disc, a press on the lamp belongs to the tile, not to its port's row
/// (module-faces.md, A lamp beside one jack, Hover and click).
#[test]
fn the_jack_wins_over_its_lamp() {
    use PortShape::{Circle, Diamond, PhaseRing, Pill, Square};
    let mut overlaps = 0;
    for shape in [Circle, Diamond, Pill, Square, PhaseRing] {
        let mut tile = lamped(1);
        tile.outputs[0].shape = shape;
        let scene = Scene::new(vec![tile], Vec::new());
        let m = scene.module(1).unwrap();
        let jack = m.output_position(0);
        let lamp = m.port_lamp_bounds(0);
        let out = Hit::Port(PortRef {
            module: 1,
            output: true,
            index: 0,
        });
        // A point on both the lamp and the jack's disc takes the jack. They
        // meet by a sliver, and only for some shapes, as each shape's label
        // starts at its own distance from the jack.
        let overlap = Point::new(jack.x - PORT_HIT_RADIUS + 0.1, jack.y);
        if lamp.contains(overlap) {
            overlaps += 1;
            assert!(dist(overlap, jack) <= PORT_HIT_RADIUS);
            assert_eq!(scene.hit(overlap, PORT_HIT_RADIUS), out, "{shape:?}");
        }
        // The rest of the lamp is the tile's.
        assert!(dist(lamp.center(), jack) > PORT_HIT_RADIUS);
        assert_eq!(scene.hit(lamp.center(), PORT_HIT_RADIUS), Hit::Module(1), "{shape:?}");
    }
    assert!(overlaps > 0, "no shape's disc meets its lamp");
}
