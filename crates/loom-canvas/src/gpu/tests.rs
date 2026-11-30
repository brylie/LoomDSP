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
        shape: PortShape::Round,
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
        accent: Color::BLACK,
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
        accent: Color::BLACK,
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
        accent: Color::BLACK,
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
        accent: Color::rgb8(0x5A, 0x4A, 0x82),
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
    assert_eq!((marked.clock_marks, marked.clock_dots), (3, 1));
    assert_eq!(marked.shapes.len(), plain.shapes.len() + 4);
    // Close up: only the mark's three shapes, a ring first.
    let close = marked.bars(false, false);
    assert_eq!(close.len(), 3);
    let ring = &marked.shapes[close.start as usize];
    assert_eq!(ring.fill(), packed(Color::TRANSPARENT));
    assert!(ring.border_width() > 0.0);
    // Middle: the dot, then the same bars as without the mark.
    let middle = marked.bars(true, false);
    assert_eq!(middle.len(), plain.bars(true, false).len() + 1);
    // Far: no mark, just the bars.
    assert_eq!(marked.bars(true, true).len(), plain.bars(true, true).len());
    assert!(marked.bars(true, true).start > middle.start);
    // The mark sits between the port marker and the label.
    let [x, _, w, _] = ring.rect();
    assert!(x > PORT_RADIUS && x + w < 9.0 + crate::scene::CLOCK_MARK_SPACE);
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
        accent: Color::BLACK,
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
