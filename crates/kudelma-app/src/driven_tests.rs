//! A toggle that a cable decides over, on a module's tile and on a
//! sub-patch's (panel-widgets.md, A toggle a cable drives).

use crate::App;
use crate::Message;
use crate::tests::{app, app_with_text, tile_widget};
use kudelma_canvas::CanvasEvent;
use kudelma_core::{ModuleId, input, input_index, output, param};
use kudelma_modules::{math, route};

/// True when the canvas reports the tile `id` as one that moves, and the app
/// then watches the state its first widget shows.
fn watched(app: &mut App, id: u32) -> bool {
    let scene = &app.session.scene;
    let live = scene
        .modules()
        .iter()
        .any(|tile| tile.id == id && scene.reads_live(tile));
    let _ = app.send(Message::Canvas(CanvasEvent::VisibleDisplays(vec![id])));
    live && app
        .watched_lights()
        .is_some_and(|on| on.lights.iter().any(|entry| entry.light == (id, 0, 0)))
}

/// While a cable is in Mute's gate, the button on the tile shows what the
/// gate sets and takes no press, and the parameter keeps the player's own
/// choice for when the cable is pulled (panel-widgets.md, A toggle a cable
/// drives).
#[test]
fn mutes_button_follows_a_cable_in_its_gate() {
    let mut app = app();
    let mute = app.session.controller.add_module(&route::MUTE).unwrap();
    let constant = app.session.controller.add_module(&math::CONSTANT).unwrap();
    app.commit();
    let button = |app: &App| tile_widget(app, mute, 0);
    let read_only = |app: &App| button(app).driven;
    app.process(1024);
    app.refresh_values();
    assert_eq!((button(&app).position, read_only(&app)), (0.0, None), "no cable");

    app.session
        .controller
        .connect_ports(
            constant,
            output!(math::CONSTANT, "out"),
            mute,
            input!(route::MUTE, "gate"),
        )
        .unwrap();
    app.commit();
    for (gate, want) in [(1.0, 1.0), (0.0, 0.0), (1.0, 1.0)] {
        app.session
            .controller
            .set(constant, param!(math::CONSTANT, "value"), gate)
            .unwrap();
        app.process(4096);
        app.refresh_values();
        assert_eq!(button(&app).position, want, "a gate at {gate}");
        assert_eq!(read_only(&app).as_deref(), Some("Set by the cable in Mute gate"));
    }
    assert!(
        watched(&mut app, mute.0),
        "its state is watched, so the button moves while nothing else does"
    );

    let _ = app.send(Message::Canvas(CanvasEvent::Disconnect(kudelma_canvas::PortRef {
        module: mute.0,
        output: false,
        index: input_index!(route::MUTE, "gate"),
    })));
    app.process(4096);
    app.refresh_values();
    assert_eq!(
        (button(&app).position, read_only(&app)),
        (0.0, None),
        "pulled, the button decides again"
    );
}

/// A screen reader hears a driven Mute button as read-only, with the state
/// the gate sets and the cable that sets it, and its press does nothing. It
/// stays a focus stop (panel-widgets.md, A toggle a cable drives).
#[test]
fn a_driven_button_is_read_only_to_a_screen_reader() {
    let app = app_with_text(
        r#"Patch(version: 1, modules: [
                PatchModule(id: 1, kind: "core.route.mute@1"),
                PatchModule(id: 2, kind: "core.math.constant@1", params: {"value": 1.0}),
            ], cables: [PatchCable(from: (2, "out"), to: (1, "gate"))])"#,
    );
    let mut ui = crate::ui_test::Ui::with_app(app);
    ui.app_mut().process(4096);
    ui.app_mut().refresh_values();
    ui.centre_on(1);
    ui.zoom_canvas(1.0);
    let _ = ui.redraw();
    let id = crate::a11y::tree::tile_id(1).with("param").with("mute");
    ui.a11y_action(&id, accesskit::Action::Focus);
    let _ = ui.redraw();
    let tree = ui.a11y_tree();
    let node = tree.node_by_id(&id);
    assert!(node.is_focused() && node.is_read_only() && !node.is_disabled());
    assert_eq!(node.toggled(), Some(accesskit::Toggled::True));
    assert_eq!(node.description(), Some("Set by the cable in Mute gate"));
    ui.a11y_action(&id, accesskit::Action::Click);
    let node = ui.app().session.controller.graph().node(ModuleId(1)).unwrap();
    assert_eq!(node.params[kudelma_core::param_index!(route::MUTE, "mute")], 0.0);
}

/// A Mute button on a sub-patch's panel follows the gate inside it as the
/// inner one does, and is watched as it is (panel-widgets.md, A toggle a
/// cable drives).
#[test]
fn an_exposed_mute_follows_its_gate() {
    let mut app = app_with_text(
        r#"Patch(version: 1, subpatches: {
                "quiet": SubPatch(
                    metadata: Metadata(name: "Quiet"),
                    modules: [
                        PatchModule(id: 1, kind: "core.route.mute@1"),
                        PatchModule(id: 2, kind: "core.math.constant@1", params: {"value": 1.0}),
                    ],
                    cables: [PatchCable(from: (2, "out"), to: (1, "gate"))],
                    exposed: [Exposed(name: "Mute", module: 1, param: "mute")],
                ),
            }, modules: [PatchModule(id: 1, kind: "core.struct.subpatch@1", subpatch: Some("quiet"))])"#,
    );
    app.process(4096);
    app.refresh_values();
    let button = tile_widget(&app, ModuleId(1), 0);
    assert_eq!(button.position, 1.0, "the gate mutes");
    assert_eq!(button.driven.as_deref(), Some("Set by the cable in Mute gate"));
    assert!(watched(&mut app, 1));
}
