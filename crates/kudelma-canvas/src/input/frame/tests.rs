//! Tests for what the canvas hands the renderer for one frame.

use super::*;
use crate::Camera;
use crate::scene::{HoverText, ModuleView, PanelView, WidgetView};

/// One module with one knob.
fn scene() -> Scene {
    Scene::new(
        vec![ModuleView {
            size: None,
            unknown: false,
            voices: 1,
            id: 1,
            title: "Osc".into(),
            hover: HoverText::default(),
            choice_icon: None,
            icon: None,
            position: Point::ORIGIN,
            inputs: Vec::new(),
            outputs: Vec::new(),
            panel: PanelView {
                width: 3,
                height: 3,
                widgets: vec![WidgetView {
                    kind: WidgetViewKind::Knob { steps: 0 },
                    x: 0,
                    y: 0,
                    label: "gain".into(),
                    hover: HoverText::default(),
                    hidden: false,
                    exposed: false,
                    inert: false,
                    unused: None,
                    given_size: None,
                    takes_modulation: true,
                    level: false,
                    joined: None,
                }],
                ..PanelView::default()
            },
        }],
        Vec::new(),
    )
}

/// The canvas held still at `zoom`.
fn at_zoom(model: &CanvasModel<'_>, zoom: f32) -> CanvasInput {
    let still = Still {
        camera: Camera {
            origin: Point::new(3.0, 4.0),
            zoom,
        },
        ..Still::default()
    };
    CanvasInput::still(model, still, Instant::now())
}

/// A frame carries the camera and the cable opacity, and draws controls at
/// Full and Reduced but not at the header-and-jacks step.
#[test]
fn a_frame_carries_the_camera_and_the_detail_the_zoom_shows() {
    let scene = scene();
    let none = BTreeSet::new();
    let model = CanvasModel::new(&scene, &none);
    let size = Size::new(800.0, 600.0);

    let close = at_zoom(&model, 1.0).frame(&model, size, &FrameCache::default());
    assert_eq!(close.camera.origin, Point::new(3.0, 4.0));
    assert_eq!(close.camera.zoom, 1.0);
    assert!(close.controls.is_some());
    assert!(close.traces.is_none(), "the model has no traces");
    assert!(close.bars.is_empty(), "text is drawn, so no bars stand in for it");

    let reduced = at_zoom(&model, 0.7).frame(&model, size, &FrameCache::default());
    assert!(reduced.controls.is_some());
    assert!(reduced.bars.is_empty(), "labels are still drawn as text");

    let far = at_zoom(&model, 0.2).frame(&model, size, &FrameCache::default());
    assert!(far.controls.is_none());
    assert!(!far.bars.is_empty(), "a bar stands in for the title");
}

/// With the same cache, a second frame reuses the scene's shapes and the
/// controls: nothing is rebuilt while the scene and values are unchanged
/// (ADR-0010). A pan changes only the camera.
#[test]
fn a_second_frame_reuses_what_the_cache_holds() {
    let scene = scene();
    let none = BTreeSet::new();
    let model = CanvasModel::new(&scene, &none);
    let size = Size::new(800.0, 600.0);
    let cache = FrameCache::default();

    let first = at_zoom(&model, 1.0).frame(&model, size, &cache);
    let second = at_zoom(&model, 1.5).frame(&model, size, &cache);
    assert!(Arc::ptr_eq(&first.geometry, &second.geometry));
    assert!(Arc::ptr_eq(
        first.controls.as_ref().unwrap(),
        second.controls.as_ref().unwrap()
    ));
    assert_eq!(second.camera.zoom, 1.5);

    let other = FrameCache::default();
    let rebuilt = at_zoom(&model, 1.0).frame(&model, size, &other);
    assert!(
        !Arc::ptr_eq(&first.geometry, &rebuilt.geometry),
        "a new cache builds its own"
    );
}

/// Each kind of drawing data is rebuilt when what it was built from
/// changes, and only then: new control values rebuild the controls alone,
/// and a new scene rebuilds the shapes and the controls.
#[test]
fn new_values_rebuild_only_the_controls_and_a_new_scene_rebuilds_both() {
    let scene = scene();
    let none = BTreeSet::new();
    let size = Size::new(800.0, 600.0);
    let cache = FrameCache::default();
    let mut values = PanelValues::default();

    let first = {
        let model = CanvasModel::new(&scene, &none).values(&values);
        at_zoom(&model, 1.0).frame(&model, size, &cache)
    };
    values.set(
        1,
        0,
        crate::WidgetValue {
            position: 0.75,
            ..crate::WidgetValue::default()
        },
    );
    let turned = {
        let model = CanvasModel::new(&scene, &none).values(&values);
        at_zoom(&model, 1.0).frame(&model, size, &cache)
    };
    assert!(
        Arc::ptr_eq(&first.geometry, &turned.geometry),
        "a knob turn keeps the shapes"
    );
    assert!(!Arc::ptr_eq(
        first.controls.as_ref().unwrap(),
        turned.controls.as_ref().unwrap()
    ));

    let edited = self::scene();
    let model = CanvasModel::new(&edited, &none).values(&values);
    let rebuilt = at_zoom(&model, 1.0).frame(&model, size, &cache);
    assert!(!Arc::ptr_eq(&turned.geometry, &rebuilt.geometry));
    assert!(!Arc::ptr_eq(
        turned.controls.as_ref().unwrap(),
        rebuilt.controls.as_ref().unwrap()
    ));
}

/// Scope traces are rebuilt when a trace changes and when the zoom crosses
/// between the full trace and the flat line, kept otherwise, and not built
/// far out.
#[test]
fn traces_rebuild_on_a_new_trace_and_on_a_change_of_detail() {
    let scene = scene();
    let none = BTreeSet::new();
    let size = Size::new(800.0, 600.0);
    let cache = FrameCache::default();
    let mut traces = crate::ScopeTraces::new();
    let frame = |traces: &crate::ScopeTraces, zoom: f32| {
        let model = CanvasModel::new(&scene, &none).traces(traces);
        at_zoom(&model, zoom).frame(&model, size, &cache)
    };

    let close = frame(&traces, 1.0).traces.expect("drawn close up");
    let closer = frame(&traces, 1.5).traces.expect("drawn close up");
    assert!(
        Arc::ptr_eq(&close, &closer),
        "a zoom at the same detail keeps the traces"
    );

    let middle = frame(&traces, 0.6).traces.expect("a flat line at the Reduced step");
    assert!(!Arc::ptr_eq(&close, &middle), "the flat line is other data");
    assert!(frame(&traces, 0.2).traces.is_none(), "not drawn far out");

    traces.set(
        1,
        0,
        crate::Trace {
            points: vec![[0.0, 0.0], [1.0, 0.5]],
            second: Vec::new(),
            level: 0.5,
            ..Default::default()
        },
    );
    let moved = frame(&traces, 0.6).traces.expect("still drawn");
    assert!(!Arc::ptr_eq(&middle, &moved), "a new trace rebuilds");
}

/// Two tiles joined by an audio cable: an oscillator with a knob whose
/// output modulates the second tile, and a scope on the second.
fn restyle_scene() -> Scene {
    use crate::scene::{PortShape, PortView};
    let port = || PortView {
        label: "p".into(),
        hover: HoverText::default(),
        signal: kudelma_style::SignalRole::Audio,
        shape: PortShape::Circle,
        badge: 0,
        follows_transport: None,
        unused: false,
    };
    let widget = |kind| WidgetView {
        takes_modulation: crate::scene::tests::takes_modulation(&kind),
        level: false,
        joined: None,
        kind,
        x: 0,
        y: 0,
        label: "w".into(),
        hover: HoverText::default(),
        hidden: false,
        exposed: false,
        inert: false,
        unused: None,
        given_size: None,
    };
    let tile = |id: u32, x: f32, kind| ModuleView {
        size: None,
        unknown: false,
        voices: 1,
        id,
        title: "Tile".into(),
        hover: HoverText::default(),
        choice_icon: None,
        icon: None,
        position: Point::new(x, 0.0),
        inputs: vec![port()],
        outputs: vec![port()],
        panel: PanelView {
            width: 9,
            height: 5,
            widgets: vec![widget(kind)],
            ..PanelView::default()
        },
    };
    let cable = crate::scene::CableView {
        from: (1, 0),
        to: (2, 0),
        signal: kudelma_style::SignalRole::Audio,
        width: crate::scene::CableWidth::default(),
        delayed: false,
    };
    Scene::new(
        vec![
            tile(1, 0.0, WidgetViewKind::Knob { steps: 0 }),
            tile(
                2,
                400.0,
                WidgetViewKind::Scope {
                    signal: kudelma_style::SignalRole::Audio,
                },
            ),
        ],
        vec![cable],
    )
    .with_modulations(vec![crate::scene::ModulationView {
        id: 1,
        from: (1, 0),
        to: 2,
        widget: None,
        cell: None,
        enabled: true,
    }])
}

/// One scene drawn with the dark theme, then with a copy whose role, knob,
/// and trace colours differ: the ports, cables, knobs, traces, and
/// assignment lines take the copy's colours, though the scene did not
/// change, and each build's key says to upload it again. The scene holds
/// roles, never colours, so it needs no rebuild of its own (visual-system.md,
/// The scene carries roles, not colours; A new style reaches the GPU).
#[test]
fn a_new_style_reaches_every_build() {
    use crate::gpu::needs_upload;
    use crate::trace::{ScopeTraces, Trace};
    use kudelma_ui::paint::packed;

    let scene = restyle_scene();
    let selection = BTreeSet::from([1]);
    let mut traces = ScopeTraces::new();
    traces.set(
        2,
        0,
        Trace {
            points: vec![[0.0, 0.0], [0.5, 0.5], [1.0, 0.0]],
            second: Vec::new(),
            level: 0.5,
            ..Default::default()
        },
    );
    let values = PanelValues::new();
    let dark = kudelma_style::DARK;
    let mut other = dark.clone();
    other.roles.audio = Color::rgb8(0x20, 0x90, 0x20);
    other.roles.value = Color::rgb8(0x90, 0x20, 0x90);
    other.roles.assignment = Color::rgb8(0x20, 0x20, 0x90);
    other.roles.light_on = Color::rgb8(0x90, 0x90, 0x20);
    other.surfaces.text = Color::rgb8(0xA0, 0xB0, 0xC0);

    let cache = FrameCache::default();
    let frame_with = |style: &kudelma_style::Style| {
        let model = CanvasModel::new(&scene, &selection)
            .values(&values)
            .traces(&traces)
            .style(style);
        at_zoom(&model, 1.0).frame(&model, Size::new(1200.0, 800.0), &cache)
    };
    let first = frame_with(&dark);
    let second = frame_with(&other);

    // Every build has a new key, so the renderer uploads each again.
    assert!(
        needs_upload(Some(first.geometry.key), second.geometry.key),
        "the scene's geometry"
    );
    let (c1, c2) = (first.controls.as_ref().unwrap(), second.controls.as_ref().unwrap());
    assert!(needs_upload(Some(c1.key), c2.key), "the controls");
    let (t1, t2) = (first.traces.as_ref().unwrap(), second.traces.as_ref().unwrap());
    assert!(needs_upload(Some(t1.key), t2.key), "the traces");
    assert_eq!(
        first.geometry.key.generations, second.geometry.key.generations,
        "the scene is the same"
    );

    // The ports and the cable take the copy's audio colour.
    let audio = packed(other.roles.audio);
    assert!(second.geometry.shapes.iter().any(|s| s.border() == audio), "a port");
    assert!(!first.geometry.shapes.iter().any(|s| s.border() == audio));
    assert!(second.geometry.cables.iter().any(|c| c.colour() == audio), "the cable");
    // The knob's value arc takes the copy's value colour.
    let value = packed(other.roles.value);
    assert!(c2.arcs.iter().any(|a| a.colour() == value), "the knob");
    assert!(!c1.arcs.iter().any(|a| a.colour() == value));
    // The scope's trace takes the copy's colour of the signal it shows.
    let trace = packed(other.roles.audio);
    assert!(t2.segments.iter().any(|s| s.colour() == trace), "the trace");
    assert!(!t1.segments.iter().any(|s| s.colour() == trace));
    // The assignment line, over the selected source, takes the copy's
    // assignment colour.
    let assignment = packed(other.roles.assignment);
    assert!(
        second.overlay.cables.iter().any(|c| c.colour() == assignment),
        "the assignment line"
    );
    assert!(!first.overlay.cables.iter().any(|c| c.colour() == assignment));
}

/// The scene's ports and cables hold a signal role, never a colour: the
/// same scene drawn with two styles gives two colours for one port.
#[test]
fn the_scene_holds_roles_not_colours() {
    let scene = restyle_scene();
    let port = &scene.modules()[0].outputs[0];
    assert_eq!(port.signal, kudelma_style::SignalRole::Audio);
    let cable = &scene.cables()[0];
    assert_eq!(cable.signal, kudelma_style::SignalRole::Audio);
}

/// Whether two frames hold the same built data.
fn same<T>(a: &Option<Arc<T>>, b: &Option<Arc<T>>) -> bool {
    Arc::ptr_eq(a.as_ref().unwrap(), b.as_ref().unwrap())
}

/// Two tiles, each with one knob, side by side.
fn two_tiles() -> Scene {
    let one = scene().modules()[0].clone();
    let two = ModuleView {
        id: 2,
        position: Point::new(400.0, 0.0),
        ..one.clone()
    };
    Scene::new(vec![one, two], Vec::new())
}

/// Every cache whose content depends on the step keys on the step and on
/// the focused tile (visual-system.md, Level of detail): a focus move at
/// Reduced rebuilds the traces, where the newly focused tile draws in
/// full, and not the controls, which draw the same at Full and Reduced. At
/// the header-and-jacks step it rebuilds the controls, which only the
/// focused tile draws, and the title bars, which it leaves out. A second
/// frame with nothing changed rebuilds nothing.
#[test]
fn a_focus_move_rebuilds_only_what_its_step_draws() {
    let scene = two_tiles();
    let none = BTreeSet::new();
    let traces = crate::ScopeTraces::default();
    let size = Size::new(800.0, 600.0);
    let frame = |focused: u32, zoom: f32, cache: &FrameCache| {
        let model = CanvasModel::new(&scene, &none)
            .traces(&traces)
            .focused_tile(Some(focused));
        at_zoom(&model, zoom).frame(&model, size, cache)
    };

    let cache = FrameCache::default();
    let first = frame(1, 0.6, &cache);
    let moved = frame(2, 0.6, &cache);
    assert!(same(&first.controls, &moved.controls), "Reduced: the controls stay");
    assert!(!same(&first.traces, &moved.traces), "Reduced: the traces rebuild");
    let again = frame(2, 0.6, &cache);
    assert!(same(&moved.controls, &again.controls) && same(&moved.traces, &again.traces));

    let cache = FrameCache::default();
    let first = frame(1, 0.3, &cache);
    let moved = frame(2, 0.3, &cache);
    assert!(!same(&first.controls, &moved.controls), "far out: the controls rebuild");
    assert_ne!(
        first.bars, moved.bars,
        "far out: the title bars leave the focused tile out"
    );
    let again = frame(2, 0.3, &cache);
    assert!(same(&moved.controls, &again.controls) && same(&moved.traces, &again.traces));
    assert!(Arc::ptr_eq(&moved.geometry, &again.geometry));
    // Only the focused tile draws its knob far out.
    // An arc's first number is its centre's x.
    let knob_at = |frame: &CanvasFrame| {
        let arcs = &frame.controls.as_ref().unwrap().arcs;
        arcs.first()
            .map(|arc| bytemuck::cast_slice::<_, f32>(std::slice::from_ref(arc))[0])
    };
    assert!(knob_at(&moved).is_some_and(|x| x > 400.0), "tile 2's knob");
    assert!(knob_at(&first).is_some_and(|x| x < 400.0), "tile 1's knob");
}

/// Reduced motion turned on or off changes the next frame's pictures: the
/// scope's wave and its zero line take the smaller area and give it back,
/// though neither the scene nor the trace changed (module-faces.md, The age
/// row).
#[test]
fn a_change_of_reduced_motion_reaches_the_next_frame() {
    use crate::trace::{ScopeTraces, Trace};
    let scene = restyle_scene();
    let selection = BTreeSet::new();
    let values = PanelValues::new();
    let mut traces = ScopeTraces::new();
    traces.set(
        2,
        0,
        Trace {
            points: vec![[0.0, -1.0], [1.0, 1.0]],
            ..Trace::default()
        },
    );
    let cache = FrameCache::default();
    let drawn = |reduced: bool| {
        let model = CanvasModel::new(&scene, &selection)
            .values(&values)
            .traces(&traces)
            .reduced_motion(reduced);
        let frame = CanvasInput::default().frame(&model, Size::new(800.0, 600.0), &cache);
        let (from, _) = frame.traces.as_ref().unwrap().segments[0].ends();
        (from.y, frame.controls.unwrap().key, frame.traces.unwrap().key)
    };
    let (full, reduced, again) = (drawn(false), drawn(true), drawn(false));
    assert!(reduced.0 < full.0, "the wave ends higher: {reduced:?} {full:?}");
    assert_ne!(reduced.1, full.1, "the zero line is uploaded again");
    assert_ne!(reduced.2, full.2);
    assert_eq!(again, full);
}
