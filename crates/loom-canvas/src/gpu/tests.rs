use super::*;
use crate::scene::{CableView, ModuleView, PortView};

/// Disabled modulation keeps its dash pattern and halves both width
/// limits, so it stays thinner at close and far zoom (#197).
#[test]
fn disabled_modulation_line_is_half_width() {
    let normal = Cable::new(Point::ORIGIN, Point::new(100.0, 0.0), Color::WHITE, Color::WHITE, true).thin();
    let off = normal.half_width();
    assert_eq!(off.params[0], normal.params[0] * 0.5);
    assert_eq!(off.params[2], normal.params[2] * 0.5);
    assert_eq!(off.params[1], normal.params[1]);
}

fn port() -> PortView {
    PortView {
        label: "p".into(),
        hover: crate::scene::HoverText::default(),
        signal: loom_style::SignalRole::Audio,
        shape: PortShape::Circle,
        badge: 0,
        follows_transport: None,
    }
}

/// The module the canvas builds: the UI layer's `paint.wgsl`, then
/// `canvas.wgsl`. Validating them together catches an edit to either half
/// that breaks the other, such as a renamed global or helper.
#[test]
fn shader_is_valid() {
    let source = shader();
    let module = naga::front::wgsl::parse_str(&source).expect("WGSL parses");
    let info = naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::empty())
        .validate(&module)
        .expect("WGSL validates");
    // Translate to Metal Shading Language, as wgpu does on macOS.
    let options = naga::back::msl::Options::default();
    let pipeline = naga::back::msl::PipelineOptions::default();
    naga::back::msl::write_string(&module, &info, &options, &pipeline).expect("translates to Metal");
}

/// wgpu passes some WGSL names straight through to Metal and HLSL, where
/// they are reserved. `half` (a Metal type) crashed the app on macOS.
#[test]
fn shader_names() {
    const RESERVED: &[&str] = &[
        "half", "half2", "half3", "half4", "in", "out", "inout", "vector", "matrix", "sample", "texture", "sampler",
        "kernel", "vertex", "fragment", "device", "constant", "thread", "packed",
    ];
    for (number, line) in include_str!("../canvas.wgsl").lines().enumerate() {
        let code = line.split("//").next().unwrap_or_default();
        // `@vertex` and `@fragment` are WGSL attributes, not names.
        let words = code
            .split(|c: char| !(c.is_alphanumeric() || c == '_' || c == '@'))
            .filter(|w| !w.starts_with('@'));
        for word in words {
            assert!(
                !RESERVED.contains(&word),
                "canvas.wgsl line {}: `{word}` is reserved in Metal or HLSL",
                number + 1
            );
        }
    }
}

#[test]
fn instance_sizes_match_the_shader() {
    // Four vec4 attributes each, and five for a shape, whose last is a
    // soft shadow's blur (ui-layer.md, section 5, rule 15).
    assert_eq!(std::mem::size_of::<Shape>(), 80);
    assert_eq!(std::mem::size_of::<Cable>(), 64);
    assert_eq!(std::mem::size_of::<Arc>(), 64);
    assert_eq!(std::mem::size_of::<Segment>(), 64);
    assert_eq!(std::mem::size_of::<Globals>(), 32);
}

#[test]
fn builds_one_instance_per_item() {
    let module = |id, x| ModuleView {
        size: None,
        unknown: false,
        id,
        title: String::new(),
        hover: crate::scene::HoverText::default(),
        icon: None,
        position: Point::new(x, 0.0),
        inputs: vec![port(), port()],
        outputs: vec![port()],
        panel: crate::scene::PanelView::default(),
    };
    let scene = Scene::new(
        vec![module(1, 0.0), module(2, 200.0)],
        vec![
            CableView {
                from: (1, 0),
                to: (2, 1),
                signal_from: loom_style::SignalRole::Audio,
                signal_to: loom_style::SignalRole::Audio,
                width: crate::CableWidth::Mono,
                delayed: false,
            },
            // Unknown port: skipped.
            CableView {
                from: (1, 5),
                to: (2, 0),
                signal_from: loom_style::SignalRole::Audio,
                signal_to: loom_style::SignalRole::Audio,
                width: crate::CableWidth::Mono,
                delayed: false,
            },
        ],
    );
    let geometry = Geometry::build(&scene, &loom_style::DARK);
    assert_eq!(geometry.cables.len(), 1);
    // Three shapes per tile, one bar per port label (the titles are
    // empty, so they have none), and one marker per port.
    assert_eq!(geometry.shapes.len(), 2 * 3 + 6 + 6);
    assert_eq!(geometry.tiles, 2 * 3);
    assert_eq!(
        (geometry.caption_bars, geometry.port_bars, geometry.title_bars),
        (0, 6, 0)
    );
    assert_eq!(geometry.markers(), 2 * 3 + 6);
    assert_eq!(geometry.key.generations[0], scene.generation());
}

/// An output that drives assignments gets one badge pill, drawn with
/// the markers over the cables. Its count is text.
#[test]
fn a_badge_is_one_shape_with_the_markers() {
    let plain = ModuleView {
        size: None,
        unknown: false,
        id: 1,
        title: String::new(),
        hover: crate::scene::HoverText::default(),
        icon: None,
        position: Point::ORIGIN,
        inputs: vec![],
        outputs: vec![port(), port()],
        panel: Default::default(),
    };
    let mut badged = plain.clone();
    badged.outputs[1].badge = 3;
    let shapes = |m: ModuleView| Geometry::build(&Scene::new(vec![m], vec![]), &loom_style::DARK);
    let (before, after) = (shapes(plain), shapes(badged));
    assert_eq!(after.shapes.len(), before.shapes.len() + 1);
    assert_eq!(after.markers(), before.markers());
}

#[test]
fn each_zoom_draws_the_bars_for_the_text_it_hides() {
    let module = ModuleView {
        size: None,
        unknown: false,
        id: 1,
        title: "Saw".into(),
        hover: crate::scene::HoverText::default(),
        icon: None,
        position: Point::ORIGIN,
        inputs: vec![port()],
        outputs: vec![port()],
        panel: crate::scene::PanelView {
            width: 3,
            height: 3,
            widgets: vec![crate::scene::WidgetView {
                kind: crate::scene::WidgetViewKind::Knob { steps: 0 },
                x: 0,
                y: 0,
                label: "Gain".into(),
                hover: crate::scene::HoverText::default(),
                hidden: false,
                exposed: false,
                inert: false,
            }],
        },
    };
    let style = loom_style::DARK;
    let geometry = Geometry::build(&Scene::new(vec![module], Vec::new()), &style);
    assert_eq!(
        (geometry.caption_bars, geometry.port_bars, geometry.title_bars),
        (1, 2, 1)
    );
    let colours = |range: std::ops::Range<u32>| -> Vec<[f32; 4]> {
        geometry.shapes[range.start as usize..range.end as usize]
            .iter()
            .map(|s| s.fill())
            .collect()
    };
    let label = packed(style.canvas.text_bar);
    let title = packed(style.canvas.title_bar);
    // Close up: all text is drawn, so no bars.
    assert!(geometry.bars(false, false).is_empty());
    // Middle: the caption and both port labels, not the title.
    assert_eq!(colours(geometry.bars(true, false)), vec![label; 3]);
    // Far: both port labels and the title. Controls are not drawn, so
    // neither is the caption's bar.
    assert_eq!(colours(geometry.bars(true, true)), vec![label, label, title]);
}

/// A transport input gets a clock mark (a ring and two hands) close up,
/// a plain dot at middle zoom, and nothing far out. Ports keep their
/// markers, and the text bars their ranges.
#[test]
fn a_clock_mark_shows_close_up_and_as_a_dot_at_middle_zoom() {
    let mut followed = port();
    followed.follows_transport = Some(crate::scene::TransportSignal::BarPhase);
    let module = |inputs: Vec<PortView>| ModuleView {
        size: None,
        unknown: false,
        id: 1,
        title: "LFO".into(),
        hover: crate::scene::HoverText::default(),
        icon: Some("modulation"),
        position: Point::ORIGIN,
        inputs,
        outputs: vec![port()],
        panel: Default::default(),
    };
    let style = loom_style::DARK;
    let build = |m: ModuleView| Geometry::build(&Scene::new(vec![m], Vec::new()), &style);
    let plain = build(module(vec![port(), port()]));
    let marked = build(module(vec![port(), followed]));
    assert_eq!((plain.clock_marks, plain.clock_dots), (0, 0));
    assert_eq!((marked.clock_marks, marked.clock_dots), (2, 1));
    assert_eq!(marked.shapes.len(), plain.shapes.len() + 3);
    // Close up: only the mark's two hands, filled in the dim text, with
    // no ring, since the ring with a hand is the Phase jack (criterion
    // 942), and at least a mark wide.
    let close = marked.bars(false, false);
    assert_eq!(close.len(), 2);
    for hand in &marked.shapes[close.start as usize..close.end as usize] {
        assert_eq!(hand.fill(), packed(style.surfaces.text_dim));
        assert_eq!(hand.border_width(), 0.0, "no ring");
        let [_, _, w, h] = hand.rect();
        assert!(
            w.min(h) >= loom_style::floors::MARK_WIDTH - 0.01,
            "a hand is a mark: {w} by {h}"
        );
    }
    let ring = &marked.shapes[close.start as usize];
    // Middle: the dot, then the same bars as without the mark.
    let middle = marked.bars(true, false);
    assert_eq!(middle.len(), plain.bars(true, false).len() + 1);
    // Far: no mark, just the bars.
    assert_eq!(marked.bars(true, true).len(), plain.bars(true, true).len());
    assert!(marked.bars(true, true).start > middle.start);
    // The mark sits between the jack and the label, clear of how far the
    // widest jack reaches to its right: half its width, the diamond's tip.
    // (A square's corner reaches farther, but on the diagonal, away from
    // the mark.)
    let [x, _, w, _] = ring.rect();
    let reach = PortShape::ALL
        .into_iter()
        .map(|shape| style.jack_size(shape).0 * 0.5)
        .fold(0.0, f32::max);
    assert!(x > reach, "clear of the jack: {x} against {reach}");
    assert!(x + w < 9.0 + crate::scene::CLOCK_MARK_SPACE);
}

/// A number's text bar shows only at middle zoom, and sits in its own range,
/// drawn after the controls, so the number's box does not hide it. It is not
/// among the caption bars, which draw under the controls (panel-widgets.md,
/// Number, Middle zoom).
#[test]
fn a_box_text_bar_has_its_own_range() {
    let mut view = crate::scene::ModuleView {
        size: None,
        unknown: false,
        id: 1,
        title: "M".into(),
        hover: crate::scene::HoverText::default(),
        icon: None,
        position: Point::ORIGIN,
        inputs: Vec::new(),
        outputs: Vec::new(),
        panel: crate::scene::PanelView::default(),
    };
    let widget = |kind| crate::scene::WidgetView {
        kind,
        x: 0,
        y: 0,
        label: "n".into(),
        hover: crate::scene::HoverText::default(),
        hidden: false,
        exposed: false,
        inert: false,
    };
    view.panel = crate::scene::PanelView {
        width: 5,
        height: 2,
        widgets: vec![widget(crate::scene::WidgetViewKind::Number {
            key_step: 0.0,
            steps: 0,
        })],
    };
    let scene = Scene::new(vec![view], Vec::new());
    let geometry = Geometry::build(&scene, &loom_style::DARK);
    assert_eq!(geometry.value_bars, 1);
    assert_eq!(geometry.caption_bars, 1, "the caption has its own");
    let middle = geometry.value_bars(true);
    assert_eq!(middle.len(), 1);
    assert_eq!(middle.end, geometry.markers());
    assert!(geometry.value_bars(false).is_empty());
    assert!(
        geometry.bars(true, false).end <= middle.start,
        "the other bars come first"
    );
}
/// Stereo and bundle cables keep their stroke widths and delay mark when focused.
#[test]
fn installed_cable_widths_and_delay_dash_share_the_gpu_instance() {
    use crate::{CableView, CableWidth};
    for (width, scale) in [
        (CableWidth::Mono, 1.0),
        (CableWidth::Stereo, 1.5),
        (CableWidth::Bundle, 2.0),
        (CableWidth::StereoBundle, 2.5),
    ] {
        let cable = CableView {
            from: (1, 0),
            to: (2, 0),
            signal_from: loom_style::SignalRole::Audio,
            signal_to: loom_style::SignalRole::Audio,
            width,
            delayed: true,
        };
        let installed = Cable::installed(Point::ORIGIN, Point::new(100.0, 0.0), &cable, &loom_style::DARK);
        assert_eq!(installed.params, [CABLE_WIDTH * scale, 1.0, CABLE_MIN_PX * scale, 0.0]);
        assert_eq!(installed.focused().params[..3], installed.params[..3]);
    }
}

/// Whether a build uploads is a pure function of the key the renderer holds
/// and the key it is given: the same key uploads nothing, a new generation
/// uploads, and a new style with the same generations uploads, for the
/// scene's geometry, the controls, and the traces alike (visual-system.md,
/// A new style reaches the GPU).
#[test]
fn a_build_uploads_when_its_key_differs() {
    let style = loom_style::DARK.fingerprint();
    let mut other = loom_style::DARK;
    other.roles.audio = Color::WHITE;
    let other = other.fingerprint();
    for (name, held) in [
        ("geometry", BuildKey::new(4, 0, false, style)),
        ("controls", BuildKey::new(4, 9, false, style)),
        ("traces", BuildKey::new(4, 9, true, style)),
    ] {
        assert!(needs_upload(None, held), "{name}: the first build uploads");
        assert!(!needs_upload(Some(held), held), "{name}: the same key uploads nothing");
        let newer = BuildKey {
            generations: [held.generations[0] + 1, held.generations[1]],
            ..held
        };
        assert!(needs_upload(Some(held), newer), "{name}: a new scene uploads");
        let values = BuildKey {
            generations: [held.generations[0], held.generations[1] + 1],
            ..held
        };
        assert!(needs_upload(Some(held), values), "{name}: new values or traces upload");
        let restyled = BuildKey { style: other, ..held };
        assert!(needs_upload(Some(held), restyled), "{name}: a new style uploads");
    }
    let flat = BuildKey::new(4, 9, false, style);
    assert!(
        needs_upload(Some(flat), BuildKey { full: true, ..flat }),
        "a full trace uploads over a flat one"
    );
}

/// The grid's one instance comes from the style: its dots' colour, spacing,
/// radius, and fade, so no number of style is left in the shader.
#[test]
fn the_grid_takes_its_dots_from_the_style() {
    let style = loom_style::DARK;
    let grid = GridDots::of(&style);
    assert_eq!(grid.colour, packed(style.surfaces.canvas_dot));
    assert_eq!(grid.dots[..3], [24.0, 0.9, 8.0], "today's grid, so no dot moves");
    let mut other = style.clone();
    other.canvas.grid_dot_spacing = 32.0;
    assert_ne!(GridDots::of(&other), grid);
}

/// A build's key carries the style's fingerprint as the model took it, so
/// the build and the cache that compares it read one number; a plain
/// `&Style` takes its own fingerprint.
#[test]
fn a_build_keys_on_the_fingerprint_it_is_given() {
    let scene = Scene::new(Vec::new(), Vec::new());
    let style = loom_style::DARK;
    let given = Geometry::build(&scene, Styled::with_key(&style, 42));
    assert_eq!(given.key.style, 42);
    let taken = Geometry::build(&scene, &style);
    assert_eq!(taken.key.style, style.fingerprint());
}

/// Each jack is drawn at its shape's outside size, stroke included, as the
/// visual system's table gives it: the circle 12 across with a half-size
/// radius; the diamond a 9.8 px square with 1 px corners turned 45°, so its
/// tips are 13 apart; the pill 8 by 14; the square 11 with 1 px corners;
/// and Phase the circle with a 2 px hand from just below the centre to the
/// outline's inner edge. Every outline is the jack stroke, 2 px, in the
/// jack's colour, and each size is at least its floor.
#[test]
fn each_jack_is_its_shape_at_its_size() {
    let style = loom_style::DARK;
    let centre = Point::new(50.0, 50.0);
    let colour = style.roles.audio;
    let size = |shape: &Shape| (shape.rect()[2], shape.rect()[3]);
    let near = |a: f32, b: f32| (a - b).abs() < 0.05;

    let circle = jack(centre, PortShape::Circle, colour, false, &style);
    assert_eq!(circle.len(), 1);
    assert_eq!(size(&circle[0]), (12.0, 12.0));
    assert_eq!(circle[0].radius(), 6.0);

    let diamond = jack(centre, PortShape::Diamond, colour, false, &style);
    let (side, _) = size(&diamond[0]);
    assert!(near(side, 9.8), "{side}");
    assert_eq!(diamond[0].radius(), 1.0);
    assert!(near(diamond[0].angle(), std::f32::consts::FRAC_PI_4));
    // A rounded square turned 45°: its tips are its diagonal less what the
    // round corners cut off.
    let tips = side * std::f32::consts::SQRT_2 - 2.0 * (std::f32::consts::SQRT_2 - 1.0);
    assert!(near(tips, 13.0), "{tips}");

    let pill = jack(centre, PortShape::Pill, colour, false, &style);
    assert_eq!(size(&pill[0]), (8.0, 14.0));
    assert_eq!(pill[0].radius(), 4.0);

    let square = jack(centre, PortShape::Square, colour, false, &style);
    assert_eq!(size(&square[0]), (11.0, 11.0));
    assert_eq!(square[0].radius(), 1.0);

    let phase = jack(centre, PortShape::PhaseRing, colour, false, &style);
    assert_eq!(phase.len(), 2, "the ring and its hand");
    assert_eq!(size(&phase[0]), (12.0, 12.0));
    let [x, y, w, h] = phase[1].rect();
    assert_eq!(w, 2.0, "the hand is 2 px wide");
    assert!(near(x + w * 0.5, centre.x), "on the centre line");
    assert!(near(y, centre.y - 4.0), "up to the outline's inner edge, 4 above");
    assert!(near(y + h, centre.y + 1.0), "from 1 below the centre");

    for shape in PortShape::ALL {
        let boxes = jack(centre, shape, colour, false, &style);
        assert_eq!(boxes[0].border(), packed(colour), "{shape:?}");
        assert_eq!(boxes[0].border_width(), style.canvas.jack.stroke, "{shape:?}");
    }
    assert!(
        loom_style::floors::jacks(&style).is_empty(),
        "every size at least its floor"
    );
}

/// An unpatched jack is hollow, a patched one filled in its colour; a
/// filled Phase jack's hand is the tile's colour, a hollow one's the jack's
/// (ADR-0052, rule 3).
#[test]
fn patched_is_filled_and_unpatched_hollow() {
    let style = loom_style::DARK;
    let colour = style.roles.phase;
    for shape in PortShape::ALL {
        let hollow = jack(Point::ORIGIN, shape, colour, false, &style);
        let filled = jack(Point::ORIGIN, shape, colour, true, &style);
        assert_eq!(hollow[0].fill()[3], 0.0, "{shape:?} hollow");
        assert_eq!(filled[0].fill(), packed(colour), "{shape:?} filled");
    }
    let hollow = jack(Point::ORIGIN, PortShape::PhaseRing, colour, false, &style);
    let filled = jack(Point::ORIGIN, PortShape::PhaseRing, colour, true, &style);
    assert_eq!(hollow[1].fill(), packed(colour));
    assert_eq!(filled[1].fill(), packed(style.surfaces.tile));
}

/// The scene draws each port's jack in its shape, filled when a cable
/// reaches it and hollow when none does; a port of an unknown module is a
/// hollow circle in dim text, whatever its scene says.
#[test]
fn the_scene_draws_patched_jacks_filled() {
    let style = loom_style::DARK;
    let shaped = |shape, role| PortView {
        shape,
        signal: role,
        ..port()
    };
    let module = |id, x, unknown| ModuleView {
        size: None,
        unknown,
        id,
        title: String::new(),
        hover: crate::scene::HoverText::default(),
        icon: None,
        position: Point::new(x, 0.0),
        inputs: vec![shaped(PortShape::Diamond, loom_style::SignalRole::Modulation)],
        outputs: vec![shaped(PortShape::Pill, loom_style::SignalRole::Pitch)],
        panel: crate::scene::PanelView::default(),
    };
    let cable = CableView {
        from: (1, 0),
        to: (2, 0),
        signal_from: loom_style::SignalRole::Pitch,
        signal_to: loom_style::SignalRole::Pitch,
        width: crate::CableWidth::Mono,
        delayed: false,
    };
    let scene = Scene::new(
        vec![module(1, 0.0, false), module(2, 300.0, false), module(3, 600.0, true)],
        vec![cable],
    );
    let geometry = Geometry::build(&scene, &style);
    let jacks = &geometry.shapes[geometry.markers() as usize..];
    let at = |module: u32, output: bool| {
        let centre = scene
            .port_position(crate::scene::PortRef {
                module,
                output,
                index: 0,
            })
            .unwrap();
        *jacks
            .iter()
            .find(|s| {
                let [x, y, w, h] = s.rect();
                (x + w * 0.5 - centre.x).abs() < 1e-3 && (y + h * 0.5 - centre.y).abs() < 1e-3
            })
            .unwrap()
    };
    let pitch = packed(style.roles.pitch);
    assert_eq!(at(1, true).fill(), pitch, "the patched output is filled");
    assert_eq!(
        at(2, false).fill(),
        packed(style.roles.modulation),
        "the patched input is filled in its own type's colour"
    );
    assert_eq!(at(2, false).angle(), std::f32::consts::FRAC_PI_4, "a diamond");
    assert_eq!(at(1, false).fill()[3], 0.0, "an unpatched input is hollow");
    assert_eq!(at(2, true).fill()[3], 0.0, "an unpatched output is hollow");
    let unknown = at(3, false);
    assert_eq!(
        unknown.border(),
        packed(style.surfaces.text_dim),
        "an unknown port has no type"
    );
    assert_eq!(unknown.fill()[3], 0.0);
    assert_eq!(unknown.rect()[2], style.canvas.jack.circle);
    assert_eq!(unknown.angle(), 0.0, "a circle");
}

/// Every header has the same neutral fill, whatever its family: the
/// header's two shapes take `surfaces.header` for a Sources tile and an
/// Interface tile alike (rule 6 of Signal colours and shapes; criterion
/// "A tile's header is neutral").
#[test]
fn every_header_is_neutral() {
    let style = loom_style::DARK;
    let module = |id, icon| ModuleView {
        size: None,
        unknown: false,
        id,
        title: "Tile".into(),
        hover: crate::scene::HoverText::default(),
        icon,
        position: Point::new(id as f32 * 300.0, 0.0),
        inputs: vec![port()],
        outputs: vec![port()],
        panel: Default::default(),
    };
    let geometry = |icon| Geometry::build(&Scene::new(vec![module(1, icon)], Vec::new()), &style);
    let fills = |g: &Geometry| -> Vec<[f32; 4]> {
        g.shapes
            .iter()
            .filter(|shape| shape.rect()[1] == 0.0 && shape.rect()[3] <= crate::scene::HEADER)
            .map(Shape::fill)
            .collect()
    };
    let sources = fills(&geometry(Some("sources")));
    let interface = fills(&geometry(Some("interface")));
    assert!(!sources.is_empty(), "the header is drawn");
    assert_eq!(sources, interface, "the same for every family");
    assert!(sources.iter().all(|fill| *fill == packed(style.surfaces.header)));
}

/// Every icon's coverage at `side` physical pixels, with a margin of four
/// pixels on each side, and the stroke at its width.
fn icon_cover(icon: loom_style::Icon, side: u32, margin: u32) -> Vec<u8> {
    let (stroke, fill) = icon;
    loom_ui::paint::icon_coverage(
        loom_ui::paint::VectorIcon { stroke, fill },
        loom_style::Icons::GRID,
        side,
        loom_style::DARK.icons.stroke,
        margin,
    )
}

/// The nine family icons, the sub-patch's among them.
fn family_icons() -> Vec<(&'static str, loom_style::Icon)> {
    let icons = &loom_style::DARK.icons;
    vec![
        ("sources", icons.sources),
        ("filters_and_effects", icons.filters_and_effects),
        ("modulation", icons.modulation),
        ("time_and_rhythm", icons.time_and_rhythm),
        ("notes_and_pitch", icons.notes_and_pitch),
        ("logic_and_math", icons.logic_and_math),
        ("level_and_routing", icons.level_and_routing),
        ("interface", icons.interface),
        ("sub_patch", icons.sub_patch),
    ]
}

/// Every icon, the triangles included, covers part of its box and nothing
/// outside it, at 12 and 16 px (visual-system.md, How an icon is drawn).
#[test]
fn every_icon_covers_its_box_and_nothing_outside() {
    let icons = &loom_style::DARK.icons;
    let mut all = family_icons();
    all.extend([("warning", icons.warning), ("error", icons.error)]);
    let margin = 4;
    for (name, icon) in all {
        for side in [12, 16] {
            let across = side + 2 * margin;
            let cover = icon_cover(icon, side, margin);
            let mut inside = 0u32;
            for y in 0..across {
                for x in 0..across {
                    let value = cover[(y * across + x) as usize];
                    let within = (margin..margin + side).contains(&x) && (margin..margin + side).contains(&y);
                    if within {
                        inside += u32::from(value > 0);
                    } else {
                        assert_eq!(value, 0, "{name} at {side} px reaches ({x}, {y})");
                    }
                }
            }
            assert!(inside > side, "{name} at {side} px covers part of its box: {inside}");
        }
    }
}

/// The nine family icons are told apart by shape alone: all take the one
/// icon colour, and at 12 and 16 px no two have the same coverage, and each
/// pair differs in at least 15% of the pixels either covers (intersection
/// over union under 0.85; criterion 954).
#[test]
fn the_nine_family_icons_differ_by_shape() {
    for side in [12, 16] {
        let covers: Vec<_> = family_icons()
            .into_iter()
            .map(|(name, icon)| (name, icon_cover(icon, side, 0)))
            .collect();
        for (i, (a, first)) in covers.iter().enumerate() {
            for (b, second) in &covers[i + 1..] {
                assert_ne!(first, second, "{a} and {b} at {side} px");
                let (mut both, mut either) = (0u32, 0u32);
                for (p, q) in first.iter().zip(second) {
                    both += u32::from(*p > 127 && *q > 127);
                    either += u32::from(*p > 127 || *q > 127);
                }
                let iou = both as f32 / either.max(1) as f32;
                assert!(iou < 0.85, "{a} and {b} at {side} px: {iou:.2}");
            }
        }
    }
}

/// The warning's outline triangle and the error's filled one rasterise to
/// different coverage at 12 and 16 px, and the error's mark is a hole in
/// its fill (criterion 955; the fill is by the even-odd rule). At 1× (12
/// and 16 px) the 1.5-unit bar is about a pixel wide and falls across two
/// pixels, so both have under half the fill's coverage. At 2× (24 and 32
/// px) it covers whole pixels, and its centre is empty.
#[test]
fn the_triangles_differ_and_the_errors_mark_is_a_hole() {
    let icons = &loom_style::DARK.icons;
    for side in [12u32, 16, 24, 32] {
        let warning = icon_cover(icons.warning, side, 0);
        let error = icon_cover(icons.error, side, 0);
        assert_ne!(warning, error, "{side} px");
        let filled = |cover: &[u8]| cover.iter().filter(|v| **v > 127).count();
        assert!(filled(&error) > filled(&warning), "the error is filled at {side} px");
        // The bar runs from y 6 to 9.5 on the 16 grid, 1.5 wide about x 8.
        let scale = side as f32 / loom_style::Icons::GRID;
        let at = |x: f32, y: f32| error[((y * scale) as u32 * side + (x * scale) as u32) as usize];
        // Beside the mark, clear of the bar and the dot, inside the edge.
        let fill = at(5.5, 11.0);
        assert!(fill > 191, "the triangle is filled beside the mark at {side} px");
        if side <= 16 {
            // Both pixels the bar falls across, the fuller of the two.
            let bar = at(7.6, 7.75).max(at(8.4, 7.75));
            assert!(
                u32::from(bar) * 2 < u32::from(fill),
                "under half the fill at {side} px: {bar} of {fill}"
            );
        } else {
            assert_eq!(at(8.0, 7.75), 0, "the mark's centre is empty at {side} px");
        }
    }
}
