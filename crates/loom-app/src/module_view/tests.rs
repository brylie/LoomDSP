use super::*;
use crate::tests::app_args;
use crate::ui_test::Ui;
use crate::{FileAction, Message};
use loom_canvas::{Camera, CanvasInput, Moment, READABLE_ZOOM};
use loom_ui_core::{Event, Key, Modifiers, Point, Rect, Size};
use std::time::Instant;

/// The command line for one module, with no audio, MIDI, or recovery copies.
fn args(id: &str) -> Args {
    Args {
        module_view: Options {
            module: Some(id.to_owned()),
            ..Options::default()
        },
        test_modules: true,
        ..app_args()
    }
}

/// The app showing one module, as `--dump-ui` builds it.
fn view(id: &str) -> App {
    crate::snapshot::headless(&args(id)).unwrap_or_else(|e| panic!("{id}: {e}"))
}

/// Every module the player can add, the test modules included.
fn every_module() -> Vec<&'static ModuleDescriptor> {
    crate::registry(true).browsable().collect()
}

/// The camera a canvas of `size` opens with.
fn opening_camera(app: &App, size: Size) -> Camera {
    let bounds = Rect::new(Point::ORIGIN, size);
    let mut input = CanvasInput::default();
    let moment = Moment {
        pointer: None,
        bounds,
        now: Instant::now(),
    };
    input.handle(&app.canvas_model(), &Event::Redraw, moment);
    input.view(bounds).camera
}

/// Every module opens as number 1, with one Transport, hollow, unselected,
/// and saved.
#[test]
fn every_module_opens_as_number_one() {
    for descriptor in every_module() {
        let app = view(descriptor.id);
        let graph = app.session.controller.graph();
        let node = graph.node(loom_core::ModuleId(MODULE)).expect(descriptor.id);
        assert_eq!(node.descriptor.id, descriptor.id);
        let transports = graph.nodes().filter(|(_, n)| n.descriptor.id == TRANSPORT.id);
        assert_eq!(transports.count(), 1, "{}", descriptor.id);
        let others = usize::from(descriptor.id != TRANSPORT.id);
        assert_eq!(graph.nodes().count(), 1 + others, "{}", descriptor.id);
        assert!(app.session.selection.is_empty(), "{}", descriptor.id);
        assert!(!app.unsaved(), "{}", descriptor.id);
    }
}

/// An ID works with its version too.
#[test]
fn an_id_works_with_its_version() {
    assert_eq!(
        find("loom.filter.multimode@1", false).unwrap().id,
        "loom.filter.multimode"
    );
    assert!(find("loom.filter.multimode@900", false).unwrap_err().contains("900"));
}

/// An ID that cannot open says why: what is near it, that it is internal, or
/// which flag it needs.
#[test]
fn an_id_that_cannot_open_says_why() {
    let error = find("loom.filter.svff", false).unwrap_err();
    assert!(error.contains("loom.filter.ladder"), "the same category: {error}");
    let error = find("loom.nowhere.svf", false).unwrap_err();
    assert!(
        error.contains("loom.filter.multimode"),
        "the browser's matches: {error}"
    );
    let error = find("nothing-like-this", false).unwrap_err();
    assert!(error.contains("loom modules"), "{error}");
    for internal in loom_modules::INTERNAL {
        let error = find(internal.id, true).unwrap_err();
        assert!(error.contains("internal"), "{error}");
    }
    for test in loom_modules::test_modules::ALL {
        let error = find(test.id, false).unwrap_err();
        assert!(error.contains("--test-modules"), "{error}");
        assert!(find(test.id, true).is_ok(), "{}", test.id);
    }
}

/// The opening view holds the whole tile and no other one, at a zoom from
/// the default to 200%, driven or not, in an ordinary window and in a huge
/// one.
#[test]
fn the_opening_view_holds_the_tile_alone() {
    // The canvas of an ordinary window, with the panels round it.
    let canvas = Ui::with_app(view("loom.filter.multimode")).canvas().bounds.size();
    for descriptor in every_module() {
        for (size, drive) in [(canvas, false), (canvas, true), (Size::new(5120.0, 2880.0), true)] {
            let mut args = args(descriptor.id);
            args.module_view.drive = drive;
            let app = crate::snapshot::headless(&args).unwrap();
            let camera = opening_camera(&app, size);
            assert!((DEFAULT_ZOOM..=CLOSEST).contains(&camera.zoom), "{}", descriptor.id);
            let shown = camera.visible(size);
            for tile in app.session.scene.modules() {
                if tile.id == MODULE {
                    let b = tile.bounds();
                    assert!(
                        shown.contains(b.position()) && shown.contains(Point::new(b.x + b.width, b.y + b.height)),
                        "{} shows whole: {b:?} in {shown:?}",
                        descriptor.id
                    );
                } else {
                    assert!(
                        !shown.intersects(tile.bounds()),
                        "{} shows tile {} too",
                        descriptor.id,
                        tile.id
                    );
                }
            }
        }
    }
}

/// A picture has the opening view. `--zoom` alone keeps its centre, and
/// `--center` alone its zoom.
#[test]
fn a_picture_has_the_opening_view() {
    let size = Size::new(1280.0, 800.0);
    let opening = opening_camera(&view("loom.filter.multimode"), size);
    let middle = |camera: Camera| camera.to_world(Point::new(size.width / 2.0, size.height / 2.0));
    let picture = |zoom, center: Option<&str>| {
        let mut args = args("loom.filter.multimode");
        args.view.zoom = zoom;
        args.view.center = center.map(|text| text.parse().expect("a point"));
        crate::screenshot::picture_camera(&args, size)
    };
    assert_eq!(picture(None, None), opening);
    let zoomed = picture(Some(3.0), None);
    assert_eq!(zoomed.zoom, 3.0);
    assert!((middle(zoomed) - middle(opening)).x.abs() < 0.01);
    assert!((middle(zoomed) - middle(opening)).y.abs() < 0.01);
    let moved = picture(None, Some("1:cutoff"));
    assert_eq!(moved.zoom, opening.zoom);
    assert!((middle(moved) - middle(opening)).y.abs() > 1.0);
}

/// A measured run looks at the module, at the zoom asked for or the default
/// one, not at the empty middle of the patch.
#[test]
fn a_measured_run_shows_the_module() {
    for (zoom, center) in [(None, None), (Some(2.0), None), (None, Some("1:cutoff"))] {
        let mut args = args("loom.filter.multimode");
        args.bench.measure = true;
        args.view.zoom = zoom;
        args.view.center = center.map(|text: &str| text.parse().expect("a point"));
        let app = App::new(args);
        let size = Size::new(1280.0, 800.0);
        let camera = opening_camera(&app, size);
        assert_eq!(camera.zoom, zoom.unwrap_or(DEFAULT_ZOOM));
        let tile = app.session.scene.module(MODULE).expect("the module").bounds();
        assert!(camera.visible(size).contains(tile.center()), "{zoom:?} {center:?}");
        let middle = camera.to_world(Point::new(size.width / 2.0, size.height / 2.0));
        assert_eq!(
            center.is_none(),
            (middle - tile.center()).x.abs() < 0.01 && (middle - tile.center()).y.abs() < 0.01
        );
    }
}

/// `--drive` plays the note or the control change a module reads, in a
/// headless run and in the app's window.
#[test]
fn drive_plays_the_midi_a_module_reads() {
    for drive in [false, true] {
        let mut note = args("loom.io.midi-note");
        note.module_view.drive = drive;
        let gate = |app: &App| {
            let widgets = midi_note_gate(app);
            widgets.is_some_and(|gate| gate > 0.5)
        };
        let mut headless = note.clone();
        headless.frames = Some(4_800);
        assert_eq!(gate(&crate::snapshot::headless(&headless).unwrap()), drive, "headless");
        let mut window = App::new(note);
        window.process(4_800);
        assert_eq!(gate(&window), drive, "in the window");

        let mut controller = args("loom.io.midi-controller");
        controller.module_view.drive = drive;
        controller.frames = Some(4_800);
        let app = crate::snapshot::headless(&controller).unwrap();
        let tiles = app.ui_snapshot().tiles;
        let tile = tiles.iter().find(|tile| tile.id == MODULE).expect("the module");
        assert_eq!(tile.outputs[0].carrying, drive, "a control change");
    }
}

/// The gate light of a MIDI Note.
fn midi_note_gate(app: &App) -> Option<f32> {
    let module = loom_core::ModuleId(MODULE);
    let descriptor = app.session.controller.graph().node(module)?.descriptor;
    let index = descriptor.displays.iter().position(|display| display.name == "gate")?;
    app.session.controller.display(module, index)
}

/// `--drive` plays MIDI Note its note, so a second held note is refused.
#[test]
fn a_second_note_is_refused() {
    let mut args = args("loom.io.midi-note");
    args.hold_note = true;
    assert!(args.module_view.check(&args).is_ok());
    args.module_view.drive = true;
    let error = args.module_view.check(&args).unwrap_err();
    assert!(error.contains("--hold-note"), "{error}");
    args.module_view.module = Some("loom.filter.multimode".to_owned());
    assert!(
        args.module_view.check(&args).is_ok(),
        "another module hears no note of its own"
    );
}

/// The module view changes the first view only: Home and F show everything,
/// as in any patch, and New frames its patch as usual.
#[test]
fn only_the_first_view_is_the_modules() {
    let mut ui = Ui::with_app(view("loom.filter.multimode"));
    let opened = ui.canvas();
    let mut fitted = Camera::default();
    let Some(Opening::Fit { tile, least, most }) = ui.app().opening else {
        panic!("a fit");
    };
    fitted.fit_between(tile, opened.bounds.size(), least, most);
    assert_eq!(opened.camera, fitted);

    for key in [Key::Home, Key::Character('f')] {
        let mut ui = Ui::with_app(view("loom.filter.multimode"));
        let view = ui.canvas();
        ui.move_to(view.bounds.center());
        ui.tap(key, Modifiers::default());
        let mut framed = Camera::default();
        framed.frame(ui.app().session.scene.bounds().unwrap(), view.bounds.size());
        assert_eq!(ui.canvas().camera, framed, "{key:?} shows everything");
    }

    ui.send(Message::File(FileAction::New));
    ui.redraw();
    assert_eq!(ui.app().opening, None);
    let view = ui.canvas();
    let mut framed = Camera::default();
    framed.frame_readable(
        ui.app().session.scene.bounds().unwrap(),
        view.bounds.size(),
        READABLE_ZOOM,
    );
    assert_eq!(view.camera, framed, "New frames its own patch");
}

/// Inside a sub-patch the canvas frames as usual: the tile is at the root.
#[test]
fn the_opening_is_for_the_root() {
    let fit = fit(&view("loom.filter.multimode").session.scene);
    assert_eq!(opening_at(fit, &ModulePath::root()), fit);
    let inside = ModulePath::root().child(4);
    assert_eq!(opening_at(fit, &inside), None);
    let measured = Some(Opening::At {
        zoom: None,
        centre: None,
    });
    assert_eq!(opening_at(measured, &inside), measured, "a measured run keeps its own");
}

/// A module view keeps no recovery copies, and still asks to save an edit.
#[test]
fn it_keeps_no_copies_and_asks_to_save() {
    let args = args("loom.filter.multimode");
    assert!(args.recovery_root().is_none());

    let mut ui = Ui::with_app(view("loom.filter.multimode"));
    ui.app_mut().edit(|app| {
        app.session.controller.add_module("loom.osc.sine").unwrap();
        app.commit();
    });
    ui.send(Message::File(FileAction::Close));
    ui.redraw();
    assert!(ui.app().overlays.question.is_some(), "an edit asks to be saved");
}

/// Without `--module`, a recovery folder is used as before.
#[test]
fn a_patch_file_still_keeps_copies() {
    let args = Args {
        recovery_dir: Some(std::path::PathBuf::from("copies")),
        ..app_args()
    };
    assert!(args.recovery_root().is_some());
}

/// The module view is a patch of its own, so it takes no other source.
#[test]
fn flags_that_do_not_go_together_are_refused() {
    use clap::Parser;
    let parse = |flags: &[&str]| Args::try_parse_from([&["loom-app"], flags].concat());
    let module = ["--module", "loom.filter.multimode"];
    assert!(parse(&module).is_ok());
    assert!(parse(&[&module[..], &["--drive", "--fake-audio"]].concat()).is_ok());
    assert!(parse(&[&module[..], &["--screenshot", "a.png", "--zoom", "2"]].concat()).is_ok());
    for refused in [
        &["p.ron"][..],
        &["--generate", "9"],
        &["--recovery-dir", "copies"],
        &["--bench-autosave-copy"],
    ] {
        assert!(parse(&[&module[..], refused].concat()).is_err(), "{refused:?}");
    }
    assert!(parse(&["--drive"]).is_err(), "--drive needs --module");
}
