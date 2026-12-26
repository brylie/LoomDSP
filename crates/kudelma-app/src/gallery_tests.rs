//! The gallery (visual-system.md, Token export and gallery; NFR-OSS-10):
//! a set of views the app's own code draws, compared with stored
//! references in CI, so a change that moves a mark by accident shows.
//!
//! - **What a view gives the gate:** the panels' paint list, through the
//!   recording painter, and the canvas frame's instance data
//!   (`CanvasFrame::record`), as plain lines. No GPU, and the same on every
//!   system.
//! - **The same on every system:** each view lays out with the recording
//!   painter's fixed text measure, never the system's fonts. Text runs are
//!   compared by their text and style, with no position.
//! - **Pinned time:** the harness's clock moves only as a view moves it,
//!   the engine runs a fixed number of frames, and its readings are fed to
//!   the app straight from the monitor.
//! - **Repository files only:** every patch is under `examples/dev`, and
//!   the preferences file is written in a temporary folder, its "Your name"
//!   fixed to `Gallery`.
//! - **The gate:** numbers equal within 1/64 of a logical pixel, colours
//!   within one 8-bit step. `KUDELMA_UPDATE_GALLERY=1` writes the references
//!   on purpose, as reference renders are.
//! - **Pictures for people:** with `KUDELMA_GALLERY_CAPTURE=1`, each view is
//!   drawn with the real fonts and saved as a PNG in the normal vision and
//!   the three colour-vision simulations, under the workspace's
//!   `target/gallery` (`mise run gallery-pictures`). They are never compared,
//!   and CI does not draw them.

use crate::canvas::View as PatchView;
use crate::preferences::{Preferences, ReducedMotion};
use crate::ui_test::Ui;
use crate::{App, Args};
use kudelma_canvas::FrameRecord;
use kudelma_core::data_index;
use kudelma_modules::{note, test_modules};
use kudelma_style::DARK;
use kudelma_style::measure::Vision;
use kudelma_test::TempDir;
use kudelma_ui::paint::TextRun;
use kudelma_ui::paint::testing::Painted;
use kudelma_ui_core::{Color, Key, Modifiers, Point, UiId};
use std::path::PathBuf;

/// Where the references live, from the repository's root.
const REFERENCES: &str = "crates/kudelma-app/gallery";

/// Set to 1 to write the references on purpose.
const UPDATE: &str = "KUDELMA_UPDATE_GALLERY";

/// Set to 1 to save each view as PNG files for people.
const CAPTURE: &str = "KUDELMA_GALLERY_CAPTURE";

/// Where the PNG files go, from the repository's root: a fixed folder under the
/// build output, never a path from outside.
const CAPTURES: &str = "target/gallery";

/// How close two numbers must be: 1/64 of a logical pixel.
const PLACE: f64 = 1.0 / 64.0;

/// How far one colour channel may move: one 8-bit step.
const STEP: u8 = 1;

/// The repository's root.
fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The views also shown in each colour-vision simulation, as PNG files.
const VISIONS: [Vision; 4] = Vision::ALL;

/// One view of the gallery: its name, what it shows, and how it is built.
struct View {
    /// Its name, which is its reference's file name.
    name: &'static str,
    /// What it shows, for the list's own test.
    shows: &'static [&'static str],
    /// The patch it opens, under `examples/dev`, if any.
    patch: Option<&'static str>,
    /// True when it opens with the test modules, for the test widgets
    /// patch.
    test_modules: bool,
    /// True when it opens with motion reduced.
    reduced: bool,
    /// Builds the view and records it.
    build: fn(&mut Gallery) -> Recording,
}

/// A view's window, with its preferences folder kept for its life.
struct Gallery {
    /// The window.
    ui: Ui,
    /// The temporary folder that holds the view's preferences file.
    _prefs: TempDir,
}

/// What a view drew: its lines for the gate, and its text runs' colours
/// for the text-role check.
struct Recording {
    /// The lines.
    lines: Vec<String>,
    /// Each text run's colour, with its text.
    runs: Vec<(String, Color)>,
}

/// The app on `patch` from `examples/dev`, with test modules when
/// `test_modules`, and motion reduced when `reduced`, laid out with the
/// fixed text measure.
fn open(patch: Option<&str>, test_modules: bool, reduced: bool) -> Gallery {
    open_with(patch, test_modules, reduced, false)
}

/// [`open`], with the system's monospace family as the interface family
/// behind the window's typesetter and its text fields' editors when
/// `monospace`.
fn open_with(patch: Option<&str>, test_modules: bool, reduced: bool, monospace: bool) -> Gallery {
    let dir = TempDir::new("gallery");
    let preferences = Preferences {
        author: "Gallery".into(),
        reduced_motion: if reduced { ReducedMotion::On } else { ReducedMotion::Off },
        ..Preferences::default()
    };
    let path = dir.join("preferences.ron");
    std::fs::write(&path, crate::preferences::to_text(&preferences)).expect("the preferences written");
    let app = App::new(Args {
        patch: patch.map(|patch| root().join("examples/dev").join(patch)),
        test_modules,
        devices: crate::devices::Options {
            preferences: Some(path),
            ..crate::devices::Options::default()
        },
        ..crate::tests::app_args()
    });
    let mut ui = if monospace {
        Ui::with_fixed_text_in_monospace(app)
    } else {
        Ui::with_fixed_text(app)
    };
    ui.app_mut().follow_motion();
    let _ = ui.redraw();
    Gallery { ui, _prefs: dir }
}

/// Opens the Panel pane and turns Edit on, by its button with the keys.
fn edit_panel(g: &mut Gallery) {
    g.ui.send(crate::Message::TogglePane);
    let _ = g.ui.redraw();
    let toggle = crate::pane::edit::edit_id();
    g.ui.a11y_action(&toggle, accesskit::Action::Focus);
    let _ = g.ui.tap(Key::Space, Modifiers::NONE);
    let _ = g.ui.redraw();
    assert!(g.ui.app().panel_edited(), "Edit is on");
}

/// Goes by Tab to the panel's item `said`, which shows the ring.
fn tab_to_item(g: &mut Gallery, said: &str) {
    for _ in 0..20 {
        let _ = g.ui.tap(Key::Tab, Modifiers::NONE);
        let _ = g.ui.redraw();
        if g.ui.a11y_tree().focused().name() == Some(said) {
            return;
        }
    }
    panic!("Tab never reached {said}");
}

/// Starts a drag of the label of the selected module's first row that is
/// not exposed, and holds the pointer over the middle of the pane.
fn drag_row(g: &mut Gallery) {
    let crate::inspector::Inspector::Module(rows) = g.ui.app().inspector_model() else {
        panic!("a module's rows");
    };
    let row = (rows.params.iter())
        .find(|p| p.exposure.as_ref().is_some_and(|e| e.name.is_none() && e.off.is_none()))
        .expect("a row that is not exposed");
    let label = crate::inspector::ids::part(&row.ui, crate::inspector::ids::LABEL);
    g.ui.lay_out_panels();
    let from = g.ui.runtime().bounds(&label).expect("the label").center();
    let to = g.ui.pane().expect("the pane is open").bounds.center();
    g.ui.move_to(from);
    g.ui.press();
    g.ui.move_to(Point::new((from.x + to.x) / 2.0, (from.y + to.y) / 2.0));
    g.ui.move_to(to);
    let _ = g.ui.redraw();
}

/// Starts an expose drag of the canvas's exposed control `label` with the
/// shortcut key, and holds the pointer over the middle of its own widget in
/// the pane, so the ghost lies under the outline and its arrow.
fn drag_exposed(g: &mut Gallery, label: &str) {
    let snapshot = g.ui.app().ui_snapshot();
    let widget = (snapshot.tiles.iter())
        .flat_map(|tile| &tile.widgets)
        .find(|widget| widget.label == label && widget.exposed)
        .expect("the exposed control");
    let bounds = widget.bounds.expect("its bounds");
    let view = g.ui.canvas();
    let at = view.camera.to_screen(Point::new(
        bounds.x + bounds.width / 2.0,
        bounds.y + bounds.height / 2.0,
    ));
    let from = Point::new(view.bounds.x + at.x, view.bounds.y + at.y);
    let session = &g.ui.app().session;
    let arranging = (session.hierarchy)
        .arranging(session.controller.graph(), &session.level)
        .expect("an arranged panel");
    let part = kudelma_patch::arrange::PanelPart::Widget(label.to_string());
    let area = arranging.panel().area_of(&part, arranging.items()).expect("its widget");
    let origin = (session.pane.scene.modules().first())
        .expect("the panel's tile")
        .panel_origin();
    let middle = Point::new(
        origin.x + (area.x as f32 + area.w as f32 / 2.0) * kudelma_canvas::GRID,
        origin.y + (area.y as f32 + area.h as f32 / 2.0) * kudelma_canvas::GRID,
    );
    let pane = g.ui.pane().expect("the pane is open");
    let at = pane.camera.to_screen(middle);
    let to = Point::new(pane.bounds.x + at.x, pane.bounds.y + at.y);
    let _ = g.ui.hold(Modifiers::platform_shortcut());
    g.ui.move_to(from);
    g.ui.press();
    g.ui.move_to(to);
    let _ = g.ui.redraw();
}

/// Points the canvas at `origin` in world units with `zoom`, as a level's
/// kept camera does.
fn look(g: &mut Gallery, origin: Point, zoom: f32) {
    let app = g.ui.app_mut();
    let level = app.session.level.clone();
    app.session
        .cameras
        .insert(level, kudelma_canvas::Camera { origin, zoom });
    app.session.level_key += 1;
    let _ = g.ui.redraw();
}

/// Runs the engine for `seconds` of audio, hands the app the readings it
/// made, and refreshes what the faces show, all at the harness's own time.
fn run(g: &mut Gallery, seconds: f32) {
    let rate = g.ui.app().session.engine.stream.sample_rate();
    g.ui.app_mut().process((seconds * rate).round() as usize);
    let levels = g.ui.app().session.engine.monitor.read();
    g.ui.app_mut().session.meter_levels.extend(levels);
    g.ui.app_mut().refresh_values();
    g.ui.wait(kudelma_canvas::TICK * 2);
    let _ = g.ui.redraw();
}

/// A colour as eight hex digits, one 8-bit step per channel.
fn hex(colour: Color) -> String {
    let byte = |c: f32| (c.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!(
        "#{:02x}{:02x}{:02x}{:02x}",
        byte(colour.r),
        byte(colour.g),
        byte(colour.b),
        byte(colour.a)
    )
}

/// `text` with each `Color { r: .., g: .., b: .., a: .. }` written as its
/// hex, so the gate compares a colour by its 8-bit steps.
fn hexify(text: &str) -> String {
    const OPEN: &str = "Color { r: ";
    let mut out = String::new();
    let mut rest = text;
    while let Some(start) = rest.find(OPEN) {
        out.push_str(&rest[..start]);
        let after = &rest[start..];
        let Some(end) = after.find(" }") else {
            break;
        };
        let channels: Vec<f32> = after[OPEN.len() - 3..end]
            .split(", ")
            .filter_map(|part| part.split(": ").nth(1)?.parse().ok())
            .collect();
        match channels.as_slice() {
            [r, g, b, a] => out.push_str(&hex(Color {
                r: *r,
                g: *g,
                b: *b,
                a: *a,
            })),
            _ => out.push_str(&after[..end + 2]),
        }
        rest = &after[end + 2..];
    }
    out.push_str(rest);
    out
}

/// A text run's style, colour, alignment, and wrap: everything but its
/// place, which the system font moves.
fn run_style(run: &TextRun<'_>) -> String {
    hexify(&format!(
        "style={:?} colour={:?} align={:?} vertical={:?} wrap={}",
        run.style, run.colour, run.align, run.vertical, run.wrap
    ))
}

/// The words of a run, with a key as other systems than macOS call it, so
/// one reference serves them all.
fn on_any_system(text: &str) -> String {
    for (mac, other) in [("Option+", "Alt+"), ("Cmd+", "Ctrl+")] {
        if let Some(key) = text.strip_prefix(mac) {
            return format!("{other}{key}");
        }
    }
    text.to_string()
}

/// One painted item as a line.
fn painted_line(painted: &Painted) -> String {
    match painted {
        Painted::Text { text, run } => format!("text {:?} {}", on_any_system(text), run_style(run)),
        Painted::Spans { text, spans, run } => {
            format!("spans {text:?} {} {}", hexify(&format!("{spans:?}")), run_style(run))
        }
        other => hexify(&format!("{other:?}")),
    }
}

/// A frame's instance data as lines: its camera and background, then each
/// item of each list, its colour quads as hex and its other numbers as
/// they are. `view` names the view of the patch it is the frame of.
fn frame_lines(view: &str, record: &FrameRecord, lines: &mut Vec<String>) {
    let [x, y, zoom] = record.camera;
    lines.push(format!("{view}.camera {x} {y} {zoom}"));
    let [r, g, b, a] = record.background;
    lines.push(format!("{view}.background {}", hex(Color { r, g, b, a })));
    for list in &record.lists {
        for item in &list.items {
            let mut line = format!("{view}.{}", list.name);
            for (index, quad) in item.chunks(4).enumerate() {
                if list.colours.contains(&index) && quad.len() == 4 {
                    line.push(' ');
                    line.push_str(&hex(Color {
                        r: quad[0],
                        g: quad[1],
                        b: quad[2],
                        a: quad[3],
                    }));
                } else {
                    for number in quad {
                        line.push_str(&format!(" {number}"));
                    }
                }
            }
            lines.push(line);
        }
    }
}

/// Records the window now: every layer's paint list, then the canvas's
/// frame, with `cables` selected on the canvas's model.
fn record_selecting(g: &mut Gallery, cables: &[usize]) -> Recording {
    let mut lines = Vec::new();
    let mut runs = Vec::new();
    for layer in [
        kudelma_ui::Layer::Canvas,
        kudelma_ui::Layer::Panels,
        kudelma_ui::Layer::Overlays,
        kudelma_ui::Layer::Question,
    ] {
        let painted = g.ui.painted(layer);
        for painted in &painted {
            if let Painted::Text { text, run } | Painted::Spans { text, run, .. } = painted {
                runs.push((text.clone(), run.colour));
            }
        }
        lines.extend(painted.iter().map(|item| format!("{layer:?} {}", painted_line(item))));
    }
    // An expose drag's ghost and outline, which the window paints over every
    // panel. Nothing while no drag goes on.
    let mut drop = kudelma_ui::paint::testing::Recorder::default();
    crate::pane::edit::expose::paint_drop(&g.ui.app().drop_marks(), &mut drop);
    for painted in &drop.painted {
        if let Painted::Text { text, run } = painted {
            runs.push((text.clone(), run.colour));
        }
        lines.push(format!("Drop {}", painted_line(painted)));
    }
    // Each view of the patch: its own text, which the window paints over its
    // frame, then the frame.
    for (view, text_name, name) in [
        (PatchView::Canvas, "Canvas.text", "canvas"),
        (PatchView::Pane, "Pane.text", "pane"),
    ] {
        for painted in g.ui.view_text(view, cables).unwrap_or_default() {
            if let Painted::Text { text, run } | Painted::Spans { text, run, .. } = &painted {
                runs.push((text.clone(), run.colour));
            }
            lines.push(format!("{text_name} {}", painted_line(&painted)));
        }
        if let Some(frame) = g.ui.view_frame(view, cables) {
            frame_lines(name, &frame.record(), &mut lines);
        }
    }
    Recording { lines, runs }
}

/// True when `inner` lies inside `outer`, within half a pixel.
fn inside(inner: kudelma_ui_core::Rect, outer: kudelma_ui_core::Rect) -> bool {
    let slack = 0.5;
    inner.x >= outer.x - slack
        && inner.y >= outer.y - slack
        && inner.x + inner.width <= outer.x + outer.width + slack
        && inner.y + inner.height <= outer.y + outer.height + slack
}

/// Records the window now.
fn record(g: &mut Gallery) -> Recording {
    record_selecting(g, &[])
}

/// A part of a line: a number, a colour, or anything else.
#[derive(Debug, PartialEq)]
enum Part {
    /// A number.
    Number(f64),
    /// A colour's four 8-bit steps.
    Colour([u8; 4]),
    /// Any other text.
    Text(String),
}

/// `line` cut into numbers, colours, and the text between.
fn parts(line: &str) -> Vec<Part> {
    let chars: Vec<char> = line.chars().collect();
    let mut parts = Vec::new();
    let mut text = String::new();
    let mut i = 0;
    let flush = |text: &mut String, parts: &mut Vec<Part>| {
        if !text.is_empty() {
            parts.push(Part::Text(std::mem::take(text)));
        }
    };
    while i < chars.len() {
        let c = chars[i];
        if c == '#' && i + 9 <= chars.len() && chars[i + 1..i + 9].iter().all(char::is_ascii_hexdigit) {
            flush(&mut text, &mut parts);
            let digits: String = chars[i + 1..i + 9].iter().collect();
            let byte = |n: usize| u8::from_str_radix(&digits[n * 2..n * 2 + 2], 16).unwrap_or(0);
            parts.push(Part::Colour([byte(0), byte(1), byte(2), byte(3)]));
            i += 9;
            continue;
        }
        let starts_number = c.is_ascii_digit() || (c == '-' && chars.get(i + 1).is_some_and(char::is_ascii_digit));
        let in_word = i > 0 && (chars[i - 1].is_ascii_alphabetic() || chars[i - 1] == '_');
        if starts_number && !in_word {
            flush(&mut text, &mut parts);
            let start = i;
            i += 1;
            while i < chars.len()
                && (chars[i].is_ascii_digit()
                    || chars[i] == '.'
                    || ((chars[i] == 'e' || chars[i] == 'E') && i + 1 < chars.len())
                    || ((chars[i] == '-' || chars[i] == '+') && matches!(chars[i - 1], 'e' | 'E')))
            {
                i += 1;
            }
            let number: String = chars[start..i].iter().collect();
            match number.parse() {
                Ok(n) => parts.push(Part::Number(n)),
                Err(_) => text.push_str(&number),
            }
            continue;
        }
        text.push(c);
        i += 1;
    }
    flush(&mut text, &mut parts);
    parts
}

/// Why line `have` is not line `want`, if it is not: a number more than
/// [`PLACE`] apart, a colour channel more than [`STEP`] apart, or other
/// text that differs.
fn differs(have: &str, want: &str) -> Option<String> {
    let (a, b) = (parts(have), parts(want));
    if a.len() != b.len() {
        return Some("a different shape".into());
    }
    for (x, y) in a.iter().zip(&b) {
        match (x, y) {
            (Part::Number(x), Part::Number(y)) if (x - y).abs() > PLACE => {
                return Some(format!("{x} where the reference has {y}"));
            }
            (Part::Colour(x), Part::Colour(y)) if x.iter().zip(y).any(|(p, q)| p.abs_diff(*q) > STEP) => {
                return Some(format!("a colour {x:?} where the reference has {y:?}"));
            }
            (Part::Text(x), Part::Text(y)) if x != y => return Some(format!("{x:?} where the reference has {y:?}")),
            (Part::Number(_), Part::Number(_))
            | (Part::Colour(_), Part::Colour(_))
            | (Part::Text(_), Part::Text(_)) => {}
            _ => return Some("a different kind of part".into()),
        }
    }
    None
}

/// The gate: `have`, what a view drew now, against `want`, its reference.
/// The first line that differs, with why, or nothing.
fn compare(have: &[String], want: &[String]) -> Result<(), String> {
    for (n, (a, b)) in have.iter().zip(want).enumerate() {
        if let Some(why) = differs(a, b) {
            return Err(format!("line {}: {why}\n  drawn:     {a}\n  reference: {b}", n + 1));
        }
    }
    if have.len() != want.len() {
        return Err(format!("{} lines where the reference has {}", have.len(), want.len()));
    }
    Ok(())
}

/// A view's reference file.
fn reference(name: &str) -> PathBuf {
    root().join(REFERENCES).join(format!("{name}.txt"))
}

/// A view's lines as its reference file holds them: a heading, then one
/// line each, ending with one newline.
fn file_text(name: &str, lines: &[String]) -> String {
    let mut text = format!("# gallery view: {name}; written by `{UPDATE}=1 cargo test -p kudelma-app gallery_tests`\n");
    for line in lines {
        text.push_str(line);
        text.push('\n');
    }
    text
}

/// The tile ids of the faces patch, the jacks patch, and the three-tile
/// patch that views select, focus, or hover.
const FILTER: u32 = 2;

/// Each role, with the name its gallery button carries.
const ROLES: [(crate::style::Role, &str); 5] = [
    (crate::style::Role::Primary, "Primary"),
    (crate::style::Role::Lit, "Lit"),
    (crate::style::Role::Secondary, "Secondary"),
    (crate::style::Role::Danger, "Danger"),
    (crate::style::Role::Plain, "Plain"),
];

/// The gallery's button panel: one button of each role, and beside it the
/// same role turned off, built with the app's looks as the toolbar builds
/// its buttons.
fn buttons(view: &mut kudelma_ui::View) {
    use kudelma_ui::Element;
    use kudelma_ui::access::{Access, Action, Role, States};
    view.panel_with(UiId::panel("gallery-buttons"), kudelma_ui::Layer::Panels, (), |_| {
        let button = |role: crate::style::Role, key: &'static str, label: &'static str, on: bool| {
            let access = if on {
                Access::new(Role::Button, label).action(Action::Click)
            } else {
                Access::new(Role::Button, label).states(States {
                    disabled: true,
                    ..States::default()
                })
            };
            Element::text(label, crate::style::CONTROL_TEXT)
                .padding(crate::style::BUTTON_PADDING)
                .radius(role.tokens().radius)
                .looks(role.looks())
                .key(key)
                .focusable()
                .access(access)
        };
        // Over the canvas, clear of the toolbar.
        let room = kudelma_ui::Padding {
            top: 120.0,
            right: 0.0,
            bottom: 0.0,
            left: 40.0,
        };
        Element::column(ROLES.map(|(role, name)| {
            let off: &'static str = match name {
                "Primary" => "Primary off",
                "Lit" => "Lit off",
                "Secondary" => "Secondary off",
                "Danger" => "Danger off",
                _ => "Plain off",
            };
            Element::row([button(role, name, name, true), button(role, off, off, false)])
        }))
        .padding(room)
    });
}

thread_local! {
    /// Set while the focus view moves the focus to the secondary button:
    /// the tick it sends then carries the focus there, and no other tick
    /// does.
    static FOCUSING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The button panel over an empty patch.
fn with_buttons(g: &mut Gallery) {
    g.ui.with_test_panels(crate::test_panels::TestPanels {
        view: buttons,
        clicked: |_| None,
        // The focus view's tick moves the focus to the secondary button, as
        // a view's focus effect does.
        focuses: |message| {
            (matches!(message, crate::Message::Tick) && FOCUSING.with(std::cell::Cell::get))
                .then(|| UiId::panel("gallery-buttons").with("Secondary"))
        },
        fields: |_, _| None,
    });
    let _ = g.ui.redraw();
}

/// The button panel, with the pointer on the button `name`, pressed when
/// `press` is true.
fn button_in(g: &mut Gallery, name: &str, press: bool) -> Recording {
    with_buttons(g);
    let at = g.ui.text(name).expect("the button").center();
    let _ = g.ui.move_to(at);
    if press {
        let _ = g.ui.press();
    }
    record(g)
}

/// The faces patch at the Full step's zoom, after the engine ran.
fn faces(g: &mut Gallery) -> Recording {
    look(g, Point::new(-20.0, -20.0), DARK.detail_zooms().full);
    run(g, 0.5);
    record(g)
}

/// The jacks patch at the Full step's zoom, after the engine ran, with
/// every patched output carrying a signal: the note's pitch and gate, the
/// phase, the sine, and the LFO, one of each type.
fn jacks(g: &mut Gallery) {
    look(g, Point::new(-20.0, -20.0), DARK.detail_zooms().full);
    run(g, 0.25);
    let carrying = [(1, 0), (1, 1), (2, 0), (3, 0), (5, 0)].map(|(module, port)| kudelma_core::OutputRef {
        module: kudelma_core::ModuleId(module),
        port,
    });
    g.ui.app_mut().session.carrying.extend(carrying);
    g.ui.app_mut().refresh_values();
    let _ = g.ui.redraw();
}

/// The three-tile patch at 100%.
fn three(g: &mut Gallery) {
    look(g, Point::new(-20.0, -20.0), 1.0);
    run(g, 0.25);
}

/// The three-tile patch's filter alone at `zoom`.
fn detail(g: &mut Gallery, zoom: f32) -> Recording {
    look(g, Point::new(300.0, -20.0), zoom);
    record(g)
}

/// `test.sequence` at `zoom`, its pattern holding every form a cell takes:
/// in the lane of gates and values, an on gate with a value, an off gate
/// with a value, an on gate at value 0, and an off gate at a low value; on
/// and off gates; values, one of them tiny; and a chord. Its one-lane grid
/// shows its default and its caption.
fn step_grid(g: &mut Gallery, zoom: f32) -> Recording {
    sequence_grid(g, zoom);
    record(g)
}

/// [`step_grid`] at `zoom`, with its first lane playing `step`, as the
/// light thread reads its display, counted from 1 (panel-widgets.md, Step
/// grid, Playing step). Step 4 is an off gate, step 1 an on gate, filled.
fn playing_step(g: &mut Gallery, step: f32, zoom: f32) -> Recording {
    let id = sequence_grid(g, zoom);
    let widgets = test_modules::SEQUENCE.panel.widgets;
    let grid = widgets
        .iter()
        .position(|w| w.data_slot() == Some("pattern"))
        .expect("the grid");
    let app = g.ui.app_mut();
    app.session.lights.insert((id, grid, 0), step);
    app.refresh_values();
    let _ = g.ui.redraw();
    record(g)
}

/// [`step_grid`] at `zoom`, with attributes on off gates and on gates, the
/// grid showing `shows` (panel-widgets.md, Step grid, Step attributes): in
/// the lane of gates and values, the off gate at 0.5 has a chance of 0.5
/// and the on gate at 0.75 a repeat of 3; in the gate lane, the second
/// step, off, is accented, and the first, on, has a chance of 0.25.
fn attribute_grid(g: &mut Gallery, shows: kudelma_canvas::GridAttribute, zoom: f32) -> Recording {
    use kudelma_core::{ModuleId, Pattern, SlotData, Step};
    let id = sequence_grid(g, zoom);
    let slot = data_index!(test_modules::SEQUENCE, "pattern");
    let app = g.ui.app_mut();
    let Some(SlotData::Pattern(pattern)) = app
        .session
        .controller
        .graph()
        .node(ModuleId(id))
        .and_then(|n| n.data(slot))
        .cloned()
    else {
        panic!("the pattern");
    };
    let mark = |p: Pattern, lane, at, change: fn(Step) -> Step| {
        let step = change(p.step(lane, at));
        p.with_step(lane, at, step)
    };
    let marked = mark((*pattern).clone(), 0, 1, |s| Step { chance: 0.5, ..s })
        .and_then(|p| mark(p, 0, 0, |s| Step { repeat: 3, ..s }))
        .and_then(|p| mark(p, 1, 1, |s| Step { accent: true, ..s }))
        .and_then(|p| mark(p, 1, 0, |s| Step { chance: 0.25, ..s }))
        .expect("a pattern that fits the slot");
    app.session
        .controller
        .set_data_all(vec![(
            ModuleId(id),
            slot,
            SlotData::Pattern(std::sync::Arc::new(marked)),
        )])
        .expect("the pattern");
    let widgets = test_modules::SEQUENCE.panel.widgets;
    let picker = widgets
        .iter()
        .position(|w| w.shows_grid() == Some("pattern"))
        .expect("the picker");
    app.pick_app_list(id, picker, shows.index(), 0);
    app.refresh_values();
    let _ = g.ui.redraw();
    record(g)
}

/// [`step_grid`] at `zoom`, with its one-lane Scale grid, 12 steps long,
/// holding gates on at steps 1, 2, 3, 13, and 15: the row ends at step 12,
/// and the two past it draw nothing and keep their data
/// (panel-widgets.md, Step grid, Cells).
fn short_grid(g: &mut Gallery, zoom: f32) -> Recording {
    use kudelma_core::{ModuleId, Pattern, SlotData, Step};
    let id = sequence_grid(g, zoom);
    let slot = data_index!(test_modules::SEQUENCE, "scale");
    let app = g.ui.app_mut();
    // A slot at its default holds nothing and plays its default.
    let SlotData::Pattern(pattern) = SlotData::played_default(&test_modules::SEQUENCE.data[slot]) else {
        panic!("the scale");
    };
    let on = |p: Pattern, at| {
        let step = Step {
            on: true,
            ..p.step(0, at)
        };
        p.with_step(0, at, step)
    };
    let kept = on((*pattern).clone(), 12)
        .and_then(|p| on(p, 14))
        .expect("a pattern that fits the slot");
    app.session
        .controller
        .set_data_all(vec![(ModuleId(id), slot, SlotData::Pattern(std::sync::Arc::new(kept)))])
        .expect("the pattern");
    app.refresh_values();
    let _ = g.ui.redraw();
    record(g)
}

/// [`step_grid`] at `zoom`, with the lane of gates and values pressed on
/// `step`, before the press is a click or a drag: the cell's pressed fill
/// over its bar (panel-widgets.md, Step grid, Pointer).
fn pressed_cell(g: &mut Gallery, step: usize, zoom: f32) -> Recording {
    let id = sequence_grid(g, zoom);
    let at = {
        let tile = g.ui.app().session.scene.module(id).expect("the tile");
        let rect = tile.widget_bounds(1).expect("the grid");
        let kudelma_canvas::WidgetViewKind::Grid(view) = &tile.panel.widgets[1].kind else {
            panic!("the pattern's grid");
        };
        view.cell_rect(kudelma_canvas::GridPlace::new(Point::new(rect.x, rect.y), 0), 0, step)
            .center()
    };
    let at = g.ui.canvas().to_window(at);
    g.ui.move_to(at);
    g.ui.press();
    let _ = g.ui.redraw();
    record(g)
}

/// [`step_grid`] at `zoom`, with its tile selected and the keyboard inside
/// its pattern's grid: Enter twice, then `keys`. The focused cell's ring,
/// and its band, show (panel-widgets.md, Step grid, Keyboard).
fn focused_cell(g: &mut Gallery, keys: &[kudelma_ui_core::Key], zoom: f32) -> Recording {
    use kudelma_ui_core::Key;
    let id = sequence_grid(g, zoom);
    g.ui.send(crate::Message::Canvas(crate::CanvasEvent::Select(vec![id])));
    for key in [Key::Enter, Key::Enter].iter().chain(keys) {
        let _ = g.ui.key_down(*key, false);
        let _ = g.ui.key_up(*key);
    }
    let _ = g.ui.redraw();
    record(g)
}

/// Adds `test.sequence` with [`step_grid`]'s pattern, and looks at it at
/// `zoom`. Its module ID.
fn sequence_grid(g: &mut Gallery, zoom: f32) -> u32 {
    use kudelma_core::{Chord, ChordRoot, ChordShape, NoteName, Pattern, SlotData, Step};
    let app = g.ui.app_mut();
    let id = app
        .session
        .controller
        .add_module(&test_modules::SEQUENCE)
        .expect("the test modules");
    // Clear of the patch's transport tile.
    app.session.positions.insert(id.0, (600.0, 0.0));
    app.commit();
    let step = |on, value| Step {
        on,
        value,
        ..Step::DEFAULT
    };
    let chord = Chord {
        root: ChordRoot::Name(NoteName::parse("C").expect("a note")),
        shape: ChordShape::Major,
        inversion: None,
        octave_spread: None,
    };
    let cells = [
        (0, 0, step(true, 0.75)),
        (0, 1, step(false, 0.5)),
        (0, 2, step(true, 0.0)),
        (0, 3, step(false, 0.15)),
        (0, 4, step(true, 0.3)),
        (1, 0, step(true, 0.0)),
        (1, 2, step(true, 0.0)),
        (2, 0, step(false, 0.25)),
        (2, 1, step(false, 1.0)),
        (2, 2, step(false, 0.01)),
    ];
    let pattern = cells
        .into_iter()
        .try_fold(Pattern::empty(), |p, (lane, at, s)| p.with_step(lane, at, s))
        .and_then(|p| p.with_chord(3, 1, Some(chord.into())))
        .expect("a pattern that fits the slot");
    let slot = data_index!(test_modules::SEQUENCE, "pattern");
    app.session
        .controller
        .set_data_all(vec![(id, slot, SlotData::Pattern(std::sync::Arc::new(pattern)))])
        .expect("the pattern");
    app.refresh_values();
    look(g, Point::new(580.0, -20.0), zoom);
    id.0
}

/// Adds a Chord module whose lane holds `entries` by step, and looks at
/// it at `zoom`. Its grid's current cell is step 1, so the selected-cell
/// mark rings it.
fn chord_grid(g: &mut Gallery, entries: &[(usize, kudelma_core::ChordEntry)], zoom: f32) -> Recording {
    use kudelma_core::{Pattern, SlotData};
    let app = g.ui.app_mut();
    let id = (app.session.controller.add_module(&note::CHORD_SEQUENCER)).expect("Chord Sequencer");
    // Clear of the patch's transport tile.
    app.session.positions.insert(id.0, (600.0, 0.0));
    app.commit();
    let pattern = (entries.iter())
        .try_fold(Pattern::empty(), |p, &(step, entry)| p.with_chord(0, step, Some(entry)))
        .expect("a pattern that fits the slot");
    let slot = data_index!(note::CHORD_SEQUENCER, "chords");
    app.session
        .controller
        .set_data_all(vec![(id, slot, SlotData::Pattern(std::sync::Arc::new(pattern)))])
        .expect("the pattern");
    app.refresh_values();
    look(g, Point::new(580.0, 280.0), zoom);
    record(g)
}

/// A chord of `root` and `shape`, as the picker writes it.
fn named_chord(root: &str, shape: kudelma_core::ChordShape) -> kudelma_core::ChordEntry {
    kudelma_core::Chord {
        root: kudelma_core::ChordRoot::Name(kudelma_core::NoteName::parse(root).expect("a note")),
        shape,
        inversion: None,
        octave_spread: None,
    }
    .into()
}

/// Focuses the tile `id` by key, as Tab and a screen reader's Focus do.
fn focus_tile(g: &mut Gallery, id: u32) {
    g.ui.a11y_action(&crate::a11y::tree::tile_id(id), accesskit::Action::Focus);
    g.ui.app_mut().focus_by_key = true;
    let _ = g.ui.redraw();
}

/// The test parts the checks over every view are spread over, so the test
/// runner runs them on several cores.
const GALLERY_PARTS: usize = 4;

/// The views of part `part`: those whose place in [`views`] leaves `part`
/// over when divided by [`GALLERY_PARTS`].
fn views_in_part(part: usize) -> Vec<View> {
    views()
        .into_iter()
        .enumerate()
        .filter(|(index, _)| index % GALLERY_PARTS == part)
        .map(|(_, view)| view)
        .collect()
}

/// Every view of the gallery (visual-system.md, Token export and gallery).
fn views() -> Vec<View> {
    let mut views = vec![
        View {
            name: "widgets",
            shows: &["every widget"],
            patch: Some("test-widgets.ron"),
            test_modules: true,
            reduced: false,
            build: |g| {
                look(g, Point::new(-20.0, -20.0), 1.0);
                run(g, 0.25);
                record(g)
            },
        },
        View {
            name: "buttons",
            shows: &["every button role", "button state: normal", "button state: off"],
            patch: None,
            test_modules: false,
            reduced: false,
            build: |g| {
                with_buttons(g);
                record(g)
            },
        },
        View {
            name: "buttons-focus",
            shows: &["the focus ring on a button"],
            patch: None,
            test_modules: false,
            reduced: false,
            build: |g| {
                with_buttons(g);
                // Focus by key, so the ring shows: the button takes the
                // focus, then a key that does nothing marks it as the
                // keyboard's, as any key press does.
                let secondary = UiId::panel("gallery-buttons").with("Secondary");
                FOCUSING.with(|focusing| focusing.set(true));
                let _ = g.ui.deliver(crate::Message::Tick);
                FOCUSING.with(|focusing| focusing.set(false));
                let _ = g.ui.tap(Key::Other, Modifiers::NONE);
                let ring = g.ui.runtime().focus_ring().map(|(id, _)| id);
                assert_eq!(ring, Some(secondary), "the ring on the secondary button");
                record(g)
            },
        },
        View {
            name: "faces",
            shows: &["face: response curve", "face: number line", "face: phase ring"],
            patch: Some("gallery-faces.ron"),
            test_modules: false,
            reduced: false,
            build: faces,
        },
        View {
            name: "faces-reduced",
            shows: &[
                "reduced motion: response curve",
                "reduced motion: number line",
                "reduced motion: phase ring",
            ],
            patch: Some("gallery-faces.ron"),
            test_modules: false,
            reduced: true,
            build: faces,
        },
        View {
            name: "live-shape",
            shows: &["a preview's live shape"],
            patch: Some("gallery-live-shape.ron"),
            test_modules: false,
            reduced: false,
            build: |g| {
                look(g, Point::new(-20.0, -20.0), 1.0);
                run(g, 0.25);
                record(g)
            },
        },
        View {
            name: "mute",
            shows: &["two-state buttons standing up and pressed in"],
            patch: Some("gallery-mute.ron"),
            test_modules: false,
            reduced: false,
            build: |g| {
                look(g, Point::new(-20.0, -20.0), 1.0);
                record(g)
            },
        },
        View {
            name: "detail-full",
            shows: &["detail: full"],
            patch: Some("gallery-three.ron"),
            test_modules: false,
            reduced: false,
            build: |g| detail(g, DARK.detail_zooms().full),
        },
        View {
            name: "detail-reduced",
            shows: &["detail: reduced"],
            patch: Some("gallery-three.ron"),
            test_modules: false,
            reduced: false,
            build: |g| {
                let zooms = DARK.detail_zooms();
                detail(g, (zooms.full + zooms.reduced) * 0.5)
            },
        },
        View {
            // Past the Reduced step the patch canvas shows icons view, which
            // takes the header-and-jacks step's place (zoom-to-icons.md).
            // Motion is reduced so the change is whole at once.
            name: "icons",
            shows: &["detail: icons view"],
            patch: Some("gallery-three.ron"),
            test_modules: false,
            reduced: true,
            build: |g| detail(g, DARK.detail_zooms().reduced * 0.8),
        },
        View {
            name: "jacks",
            shows: &["jacks: hollow and filled", "jacks: activity ring"],
            patch: Some("gallery-jacks.ron"),
            test_modules: false,
            reduced: false,
            build: |g| {
                jacks(g);
                record(g)
            },
        },
        View {
            name: "jacks-hover",
            shows: &["jacks: hovered row"],
            patch: Some("gallery-jacks.ron"),
            test_modules: false,
            reduced: false,
            build: |g| {
                jacks(g);
                let at = g.ui.output(3, "out");
                let _ = g.ui.move_to(at);
                record(g)
            },
        },
        View {
            name: "jacks-focus",
            shows: &["jacks: focused row", "the focus ring alone"],
            patch: Some("gallery-jacks.ron"),
            test_modules: false,
            reduced: false,
            build: |g| {
                jacks(g);
                g.ui.app_mut().session.selection = [3].into_iter().collect();
                let port = crate::a11y::tree::tile_id(3).with("output").with("out");
                g.ui.a11y_action(&port, accesskit::Action::Focus);
                g.ui.app_mut().focus_by_key = true;
                let _ = g.ui.redraw();
                record(g)
            },
        },
        View {
            name: "faces-focus",
            shows: &["a face's handle focused"],
            patch: Some("gallery-faces.ron"),
            test_modules: false,
            reduced: false,
            build: |g| {
                look(g, Point::new(-20.0, -20.0), DARK.detail_zooms().full);
                run(g, 0.5);
                // The Multimode Filter's face takes the focus by key. Its one handle has
                // no inside to step into, so the face's focus is the
                // handle's (module-faces.md, A face as a focus stop).
                g.ui.app_mut().a11y.request_control(Some((1, 0)));
                g.ui.app_mut().focus_by_key = true;
                let _ = g.ui.redraw();
                assert_eq!(g.ui.app().a11y.focus(), Some((1, 0)), "the face's handle has the focus");
                record(g)
            },
        },
        View {
            name: "inspector-focus",
            shows: &["an inspector field focused"],
            patch: Some("gallery-three.ron"),
            test_modules: false,
            reduced: false,
            build: |g| {
                three(g);
                g.ui.app_mut().session.selection = [FILTER].into_iter().collect();
                let _ = g.ui.redraw();
                let mut tabs = 0;
                // Tab to the first value box, then Enter opens its field,
                // holding the value, all of it selected.
                while !g.ui.text_field_focused() {
                    let on_box = g.ui.runtime().focused().is_some_and(|part| {
                        part.is_under(&kudelma_ui_core::UiId::panel("inspector"))
                            && part.to_string().ends_with("/value")
                    });
                    let key = if on_box { Key::Enter } else { Key::Tab };
                    let _ = g.ui.tap(key, Modifiers::NONE);
                    let _ = g.ui.redraw();
                    tabs += 1;
                    assert!(tabs < 100, "Tab reaches an inspector value box");
                }
                record(g)
            },
        },
        View {
            name: "three-tiles",
            shows: &["three tiles with cables and an assignment"],
            patch: Some("gallery-three.ron"),
            test_modules: false,
            reduced: false,
            build: |g| {
                three(g);
                record(g)
            },
        },
        View {
            name: "selection",
            shows: &["the selection edge alone"],
            patch: Some("gallery-three.ron"),
            test_modules: false,
            reduced: false,
            build: |g| {
                three(g);
                g.ui.app_mut().session.selection = [1, FILTER].into_iter().collect();
                let _ = g.ui.redraw();
                record(g)
            },
        },
        View {
            name: "selection-focus",
            shows: &["selection and focus together"],
            patch: Some("gallery-three.ron"),
            test_modules: false,
            reduced: false,
            build: |g| {
                three(g);
                g.ui.app_mut().session.selection = [FILTER].into_iter().collect();
                focus_tile(g, FILTER);
                record(g)
            },
        },
        View {
            name: "cable",
            shows: &["a selected cable"],
            patch: Some("gallery-three.ron"),
            test_modules: false,
            reduced: false,
            build: |g| {
                three(g);
                record_selecting(g, &[0])
            },
        },
        View {
            name: "inspector",
            shows: &["the inspector"],
            patch: Some("gallery-three.ron"),
            test_modules: false,
            reduced: false,
            build: |g| {
                three(g);
                g.ui.app_mut().session.selection = [FILTER].into_iter().collect();
                let _ = g.ui.redraw();
                record(g)
            },
        },
        View {
            name: "outline",
            shows: &["the Outline tab: 32 px rows, the current row raised with a line at its left"],
            patch: Some("gallery-three.ron"),
            test_modules: false,
            reduced: false,
            build: |g| {
                three(g);
                g.ui.app_mut().session.selection = [FILTER].into_iter().collect();
                g.ui.send(crate::Message::Matrix(crate::matrix::Event::Tab(
                    crate::matrix::Tab::Outline,
                )));
                let _ = g.ui.redraw();
                record(g)
            },
        },
        View {
            name: "matrix",
            shows: &["the Matrix tab: cards with no outline and sunk cells, the chosen one with a line at its left"],
            patch: Some("gallery-three.ron"),
            test_modules: false,
            reduced: false,
            build: |g| {
                three(g);
                let lfo = kudelma_core::OutputRef {
                    module: kudelma_core::ModuleId(1),
                    port: 0,
                };
                g.ui.app_mut().edit(|app| {
                    let controller = &mut app.session.controller;
                    let cutoff = kudelma_core::param_index!(kudelma_modules::filter::SVF, "cutoff");
                    let gain = kudelma_core::param_index!(kudelma_modules::level::AMP, "gain");
                    for (module, param, depth) in [(FILTER, cutoff, 0.4), (3, gain, -0.25)] {
                        let module = kudelma_core::ModuleId(module);
                        controller.add_assignment(lfo, module, param, depth).unwrap();
                    }
                    app.commit();
                });
                g.ui.send(crate::Message::Matrix(crate::matrix::Event::Tab(
                    crate::matrix::Tab::Matrix,
                )));
                let _ = g.ui.redraw();
                record(g)
            },
        },
        View {
            name: "panel",
            shows: &["the Panel pane", "a value past the range, on a focused knob"],
            patch: Some("gallery-panel.ron"),
            test_modules: false,
            reduced: false,
            build: |g| {
                g.ui.send(crate::Message::TogglePane);
                // A window draws before the next key, so the canvas frames
                // its patch beside the pane. Where Ctrl is the shortcut key,
                // Ctrl+Tab reaches the canvas, and then it keeps its view.
                let _ = g.ui.redraw();
                // By keys, so the ring shows.
                for _ in 0..4 {
                    if !g.ui.app().view_has_focus(PatchView::Pane) {
                        let _ = g.ui.tap(Key::Tab, Modifiers::CONTROL);
                    }
                }
                let _ = g.ui.redraw();
                let beyond = g.ui.app().ui_snapshot().pane.expect("the pane").tile.widgets[0].beyond;
                assert_eq!(beyond, Some("above the range"), "the patch is open");
                record(g)
            },
        },
        View {
            name: "panel-edit",
            shows: &["a panel that is arranged, with nothing selected"],
            patch: Some("gallery-edit.ron"),
            test_modules: false,
            reduced: false,
            build: |g| {
                edit_panel(g);
                record(g)
            },
        },
        View {
            name: "panel-edit-focus",
            shows: &["an item that is selected and focused at once"],
            patch: Some("gallery-edit.ron"),
            test_modules: false,
            reduced: false,
            build: |g| {
                edit_panel(g);
                tab_to_item(g, "Filter, frame");
                let _ = g.ui.tap(Key::Space, Modifiers::NONE);
                let _ = g.ui.redraw();
                record(g)
            },
        },
        View {
            name: "panel-edit-several",
            shows: &["several items selected"],
            patch: Some("gallery-edit.ron"),
            test_modules: false,
            reduced: false,
            build: |g| {
                edit_panel(g);
                for item in ["Cutoff, knob", "Level, meter", "Voice one, label"] {
                    tab_to_item(g, item);
                    let _ = g.ui.tap(Key::Space, Modifiers::NONE);
                }
                let _ = g.ui.redraw();
                record(g)
            },
        },
        View {
            name: "panel-edit-arrange",
            shows: &["a menu with items that are off"],
            patch: Some("gallery-edit.ron"),
            test_modules: false,
            reduced: false,
            build: |g| {
                edit_panel(g);
                let arrange = crate::pane::edit::arrange_id();
                g.ui.a11y_action(&arrange, accesskit::Action::Focus);
                let _ = g.ui.tap(Key::Enter, Modifiers::NONE);
                let _ = g.ui.redraw();
                assert!(g.ui.app().overlays.pane_menu().is_some(), "the menu is open");
                record(g)
            },
        },
        View {
            name: "panel-edit-menu",
            shows: &["a menu with a group of radio items"],
            patch: Some("gallery-edit.ron"),
            test_modules: false,
            reduced: false,
            build: |g| {
                edit_panel(g);
                tab_to_item(g, "Cutoff, knob");
                let alt = Modifiers {
                    alt: true,
                    ..Modifiers::NONE
                };
                let _ = g.ui.tap(Key::Enter, alt);
                let _ = g.ui.redraw();
                assert!(g.ui.app().overlays.pane_menu().is_some(), "the menu is open");
                record(g)
            },
        },
        View {
            name: "panel-edit-label",
            shows: &["the inspector of an item of a panel"],
            patch: Some("gallery-edit.ron"),
            test_modules: false,
            reduced: false,
            build: |g| {
                edit_panel(g);
                tab_to_item(g, "Voice one, label");
                let _ = g.ui.tap(Key::Enter, Modifiers::NONE);
                let _ = g.ui.redraw();
                assert!(g.ui.text_field_focused(), "its text has the keys");
                record(g)
            },
        },
        View {
            name: "panel-edit-drag",
            shows: &[
                "an expose drag over the pane: the ghost, and the outline with its arrow on a ring",
                "the outline 3 px outside an item that is exposed already",
            ],
            patch: Some("gallery-edit.ron"),
            test_modules: false,
            reduced: false,
            build: |g| {
                // The press on the canvas ends the pane's selection, so the
                // item is not selected during the drag.
                edit_panel(g);
                drag_exposed(g, "Cutoff");
                let marks = g.ui.app().drop_marks();
                assert!(
                    marks.ghost.is_some() && marks.place.is_some(),
                    "the drag shows: {marks:?}"
                );
                record(g)
            },
        },
        View {
            name: "step-grid",
            shows: &[
                "a step grid with every form of cell",
                "a step grid of one lane, with its caption",
            ],
            patch: None,
            test_modules: true,
            reduced: false,
            build: |g| step_grid(g, 1.0),
        },
        View {
            name: "step-grid-short",
            shows: &[
                "a one-lane grid 12 steps long draws 12 cells and nothing after them, in a tile as wide as at 16",
                "gates on at steps 13 and 15 are kept and not drawn",
            ],
            patch: None,
            test_modules: true,
            reduced: false,
            build: |g| short_grid(g, 1.0),
        },
        View {
            name: "chord-cells",
            shows: &[
                "a chord cell filled in the value colour, with its symbol in tile colour",
                "an empty cell after a chord, outlined with the tie line: it continues",
                "a Rest: an outline with a short bar",
                "a symbol too wide for the cell shows its root alone",
                "the selected cell's ring on step 1, inside the cell's edge on a band of tile colour",
            ],
            patch: None,
            test_modules: false,
            reduced: false,
            build: |g| {
                use kudelma_core::{ChordEntry, ChordShape};
                let entries = [
                    (0, named_chord("A", ChordShape::Minor)),
                    (2, ChordEntry::Rest),
                    (3, named_chord("Bb", ChordShape::Min7b5)),
                ];
                chord_grid(g, &entries, 1.0)
            },
        },
        View {
            name: "chord-cells-empty",
            shows: &["a new Chord's empty lane asks for a chord in its caption row"],
            patch: None,
            test_modules: false,
            reduced: false,
            build: |g| chord_grid(g, &[], 1.0),
        },
        View {
            name: "step-grid-reduced",
            shows: &["a step grid at the Reduced step's edge: the strip, the hollow bar, and a tiny value"],
            patch: None,
            test_modules: true,
            reduced: false,
            build: |g| step_grid(g, DARK.detail_zooms().reduced),
        },
        View {
            name: "step-grid-playing",
            shows: &["a step grid's first lane playing step 4: an outline on the cell and a marker above it"],
            patch: None,
            test_modules: true,
            reduced: false,
            build: |g| playing_step(g, 4.0, 1.0),
        },
        View {
            name: "step-grid-playing-filled",
            shows: &[
                "the playing step on a filled cell, an on gate: the outline and its band of tile colour stand out on the fill",
            ],
            patch: None,
            test_modules: true,
            reduced: false,
            build: |g| playing_step(g, 1.0, 1.0),
        },
        View {
            name: "step-grid-playing-reduced",
            shows: &["the playing step at the Reduced step"],
            patch: None,
            test_modules: true,
            reduced: false,
            build: |g| playing_step(g, 4.0, DARK.detail_zooms().reduced),
        },
        View {
            name: "step-grid-ticks",
            shows: &["off gates that hold a chance or an accent show a tick in the Value view; an on gate shows none"],
            patch: None,
            test_modules: true,
            reduced: false,
            build: |g| attribute_grid(g, kudelma_canvas::GridAttribute::Value, 1.0),
        },
        View {
            name: "step-grid-chance",
            shows: &[
                "the attribute picker on Chance",
                "each cell's chance as a bar: an on gate's filled in the value colour, an off gate's outlined when it is not the default, with a tick where another attribute hides",
                "an off gate at its defaults is the plain empty cell",
                "the chord lane keeps its chords",
            ],
            patch: None,
            test_modules: true,
            reduced: false,
            build: |g| attribute_grid(g, kudelma_canvas::GridAttribute::Chance, 1.0),
        },
        View {
            name: "step-grid-accent",
            shows: &["the Accent view: an accented off gate outlined, with a tick for the chance it hides"],
            patch: None,
            test_modules: true,
            reduced: false,
            build: |g| attribute_grid(g, kudelma_canvas::GridAttribute::Accent, 1.0),
        },
        View {
            name: "step-grid-repeat",
            shows: &["the Repeat view: an on gate's repeat of 3 as three filled segments side by side"],
            patch: None,
            test_modules: true,
            reduced: false,
            build: |g| attribute_grid(g, kudelma_canvas::GridAttribute::Repeat, 1.0),
        },
        View {
            name: "step-grid-pressed",
            shows: &["a pressed cell of gates and values on at 0.75: the fill and its band clear of the bar"],
            patch: None,
            test_modules: true,
            reduced: false,
            build: |g| pressed_cell(g, 0, 1.0),
        },
        View {
            name: "step-grid-pressed-low",
            shows: &["a pressed cell of gates and values on at 0.3"],
            patch: None,
            test_modules: true,
            reduced: false,
            build: |g| pressed_cell(g, 4, 1.0),
        },
        View {
            name: "step-grid-pressed-reduced",
            shows: &["a pressed cell of gates and values on at 0.75, at the Reduced step's edge"],
            patch: None,
            test_modules: true,
            reduced: false,
            build: |g| pressed_cell(g, 0, DARK.detail_zooms().reduced),
        },
        View {
            name: "step-grid-pressed-low-reduced",
            shows: &["a pressed cell of gates and values on at 0.3, at the Reduced step's edge"],
            patch: None,
            test_modules: true,
            reduced: false,
            build: |g| pressed_cell(g, 4, DARK.detail_zooms().reduced),
        },
        View {
            name: "step-grid-focus",
            shows: &["the keyboard on a cell of gates and values, on at 0.75: the ring and its tile band"],
            patch: None,
            test_modules: true,
            reduced: false,
            build: |g| focused_cell(g, &[], 1.0),
        },
        View {
            name: "step-grid-focus-gate",
            shows: &["the keyboard on an on gate cell"],
            patch: None,
            test_modules: true,
            reduced: false,
            build: |g| {
                use kudelma_ui_core::Key;
                focused_cell(g, &[Key::Down], 1.0)
            },
        },
        View {
            name: "step-grid-focus-grab",
            shows: &["a grabbed value cell at 1.0: the ring twice as wide, its band over the bar's edge"],
            patch: None,
            test_modules: true,
            reduced: false,
            build: |g| {
                use kudelma_ui_core::Key;
                focused_cell(g, &[Key::Down, Key::Down, Key::Right, Key::Space], 1.0)
            },
        },
        View {
            name: "step-grid-focus-reduced",
            shows: &["the keyboard on a cell of gates and values, on at 0.75, at the Reduced step's edge"],
            patch: None,
            test_modules: true,
            reduced: false,
            build: |g| focused_cell(g, &[], DARK.detail_zooms().reduced),
        },
        View {
            name: "step-grid-focus-gate-reduced",
            shows: &["the keyboard on an on gate cell, at the Reduced step's edge"],
            patch: None,
            test_modules: true,
            reduced: false,
            build: |g| {
                use kudelma_ui_core::Key;
                focused_cell(g, &[Key::Down], DARK.detail_zooms().reduced)
            },
        },
        View {
            name: "step-grid-focus-grab-reduced",
            shows: &["a grabbed value cell at 1.0, at the Reduced step's edge"],
            patch: None,
            test_modules: true,
            reduced: false,
            build: |g| {
                use kudelma_ui_core::Key;
                focused_cell(
                    g,
                    &[Key::Down, Key::Down, Key::Right, Key::Space],
                    DARK.detail_zooms().reduced,
                )
            },
        },
        View {
            name: "panel-row-drag",
            shows: &["a drag from an inspector row's label over the pane: the ghost and the outline"],
            patch: Some("gallery-edit.ron"),
            test_modules: false,
            reduced: false,
            build: |g| {
                g.ui.send(crate::Message::TogglePane);
                // The sine: nothing of it is exposed.
                g.ui.send(crate::Message::Canvas(crate::CanvasEvent::Select(vec![1])));
                let _ = g.ui.redraw();
                drag_row(g);
                let marks = g.ui.app().drop_marks();
                assert!(
                    marks.ghost.is_some() && marks.place.is_some(),
                    "the drag shows: {marks:?}"
                );
                record(g)
            },
        },
        View {
            name: "panel-edit-rows",
            shows: &["the rows of a widget, with a range that is refused"],
            patch: Some("gallery-edit.ron"),
            test_modules: false,
            reduced: false,
            build: |g| {
                use crate::pane::edit::inspect::Row;
                edit_panel(g);
                tab_to_item(g, "Cutoff, knob");
                let _ = g.ui.tap(Key::Space, Modifiers::NONE);
                let _ = g.ui.redraw();
                for (row, text) in [(Row::Low, "200 Hz"), (Row::High, "2 kHz"), (Row::Low, "3 kHz")] {
                    let crate::inspector::Inspector::PanelItem(rows) = g.ui.app().inspector_model() else {
                        panic!("the widget's rows");
                    };
                    g.ui.a11y_set_value(&rows.row_id(row), text);
                    let _ = g.ui.redraw();
                }
                record(g)
            },
        },
        View {
            name: "file-menu",
            shows: &["the File menu"],
            patch: Some("gallery-edit.ron"),
            test_modules: false,
            reduced: false,
            build: |g| {
                let _ = g.ui.click_at(&crate::toolbar::toolbar_id().with("file"));
                let _ = g.ui.redraw();
                assert!(g.ui.app().overlays.bar_menu().is_some(), "the File menu is open");
                record(g)
            },
        },
        View {
            name: "file-recent",
            shows: &[
                "File with its Open recent submenu beside it, from the pointer",
                "folders from \"~\", one cut in its middle, and a missing patch dimmed",
            ],
            patch: Some("gallery-edit.ron"),
            test_modules: false,
            reduced: false,
            build: |g| {
                // The repository stands for the home folder, so the rows read
                // the same on every machine.
                let home = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("../..")
                    .canonicalize()
                    .expect("the repository");
                let patches = home.join("patch-library/patches");
                let deep = home.join("sketches/two-thousand-twenty-six/winter/long-evening-drones/second-takes");
                let recent = &mut g.ui.app_mut().rig.recent;
                recent.set_home(Some(home.clone()));
                recent.remember(&deep.join("Lost tape.ron")).expect("in memory");
                for name in ["chaos-groove.ron", "auto-pan.ron", "analog-taps.ron"] {
                    recent.remember(&patches.join(name)).expect("in memory");
                }
                let _ = g.ui.click_at(&crate::toolbar::toolbar_id().with("file"));
                let _ = g.ui.redraw();
                let _ = g.ui.click_at(&crate::menus::open_recent_id());
                let _ = g.ui.redraw();
                assert!(g.ui.app().overlays.submenu().is_some(), "the submenu is open");
                record(g)
            },
        },
        // The whole window as the app starts: the first thing a player sees
        // (designer, 2026-12-19). The sidebar is closed, as it is at every
        // start, and the new patch shows its hint (visual-system.md, The
        // empty patch).
        View {
            name: "start",
            shows: &["the window as the app starts"],
            patch: None,
            test_modules: false,
            reduced: false,
            build: |g| {
                // The harness opens the sidebar for the other views; the app
                // starts with it closed.
                if g.ui.app().sidebar_open {
                    g.ui.send(crate::Message::ToggleSidebar);
                    let _ = g.ui.redraw();
                }
                assert!(!g.ui.app().sidebar_open, "the sidebar is closed");
                assert!(g.ui.app().level_is_new(), "a new patch");
                record(g)
            },
        },
        View {
            name: "view-menu",
            shows: &["the View menu"],
            patch: Some("gallery-edit.ron"),
            test_modules: false,
            reduced: false,
            build: |g| {
                let _ = g.ui.click_at(&crate::toolbar::toolbar_id().with("view"));
                let _ = g.ui.redraw();
                assert!(g.ui.app().overlays.bar_menu().is_some(), "the View menu is open");
                record(g)
            },
        },
        View {
            name: "panel-meter",
            shows: &["the meter that a highlighted menu item names"],
            patch: Some("gallery-edit.ron"),
            test_modules: false,
            reduced: false,
            build: |g| {
                g.ui.send(crate::Message::TogglePane);
                let _ = g.ui.redraw();
                g.ui.a11y_action(&crate::pane::menu::more_id(), accesskit::Action::Focus);
                let _ = g.ui.tap(Key::Enter, Modifiers::NONE);
                let _ = g.ui.redraw();
                assert!(g.ui.app().session.pane.edit.marks().is_some(), "the meter is marked");
                record(g)
            },
        },
    ];
    for (role, name) in ROLES {
        let _ = role;
        let hovered: (&'static str, fn(&mut Gallery) -> Recording) = match name {
            "Primary" => ("buttons-primary-hovered", |g| button_in(g, "Primary", false)),
            "Lit" => ("buttons-lit-hovered", |g| button_in(g, "Lit", false)),
            "Secondary" => ("buttons-secondary-hovered", |g| button_in(g, "Secondary", false)),
            "Danger" => ("buttons-danger-hovered", |g| button_in(g, "Danger", false)),
            _ => ("buttons-plain-hovered", |g| button_in(g, "Plain", false)),
        };
        let pressed: (&'static str, fn(&mut Gallery) -> Recording) = match name {
            "Primary" => ("buttons-primary-pressed", |g| button_in(g, "Primary", true)),
            "Lit" => ("buttons-lit-pressed", |g| button_in(g, "Lit", true)),
            "Secondary" => ("buttons-secondary-pressed", |g| button_in(g, "Secondary", true)),
            "Danger" => ("buttons-danger-pressed", |g| button_in(g, "Danger", true)),
            _ => ("buttons-plain-pressed", |g| button_in(g, "Plain", true)),
        };
        views.push(View {
            name: hovered.0,
            shows: &["button state: hovered"],
            patch: None,
            test_modules: false,
            reduced: false,
            build: hovered.1,
        });
        views.push(View {
            name: pressed.0,
            shows: &["button state: pressed"],
            patch: None,
            test_modules: false,
            reduced: false,
            build: pressed.1,
        });
    }
    views.push(View {
        name: "question-restore-smallest",
        shows: &["a question in the smallest window"],
        patch: None,
        test_modules: false,
        reduced: false,
        build: |g| restore_question(g, crate::style::WINDOW_MIN),
    });
    views.push(View {
        name: "question-focus",
        shows: &["the focus ring on a question's safe answer"],
        patch: None,
        test_modules: false,
        reduced: false,
        build: question_focus,
    });
    views
}

/// Asks the question about unsaved changes before a recovery copy is restored, in a
/// window of `size` (module-data.md, Words when opening).
fn restore_question(g: &mut Gallery, size: kudelma_ui_core::Size) -> Recording {
    let next = crate::question::AfterDiscard::Open {
        id: 1,
        name: "Untitled".to_string(),
        what: crate::question::Opened::Copy,
    };
    g.ui.resize(size.width, size.height);
    g.ui.app_mut()
        .overlays
        .ask(crate::question::Question::discard("Song.ron".to_string(), next));
    let _ = g.ui.redraw();
    record(g)
}

/// Closes an untitled patch with a change, so the app asks whether to save
/// it, by its own route: the question takes the focus to its safe answer,
/// with a ring (ui-layer.md, section 6, rule 4). A question put up by hand,
/// as [`restore_question`] does, is dropped by the next update, so that view
/// shows no focus.
fn question_focus(g: &mut Gallery) -> Recording {
    g.ui.app_mut().edit(|app| {
        app.session
            .controller
            .add_module(&kudelma_modules::osc::OSCILLATOR)
            .expect("a sine added");
        app.commit();
    });
    g.ui.send(crate::Message::File(crate::FileAction::Close));
    let _ = g.ui.redraw();
    let save =
        g.ui.app()
            .overlays
            .question
            .as_ref()
            .map(crate::question::Question::highlighted_id);
    let save = save.expect("the save question is open");
    let ring = g.ui.runtime().focus_ring().map(|(id, _)| id);
    assert_eq!(ring, Some(save), "the ring on the safe answer");
    record(g)
}

/// Builds and records `view`.
fn draw(view: &View) -> Recording {
    let mut g = open(view.patch, view.test_modules, view.reduced);
    (view.build)(&mut g)
}

/// Every view records the same lines with the interface font swapped for
/// the system's monospace one: no recorded box, such as a text field's
/// selection or caret, is placed by a font's measure, so a run on one
/// machine catches what would move on another (visual-system.md, How CI
/// compares the gallery; #949, the Windows and Linux runs of #968).
///
/// The two draws in one process also show that each view records the same
/// twice: a view that hangs on the wall clock, a thread's timing, or a
/// map's order differs between them. When they differ, a third draw with
/// the interface font tells the two faults apart.
fn no_view_reads_a_font(part: usize) {
    let mut failed = Vec::new();
    for view in views_in_part(part) {
        let interface = draw(&view).lines;
        let mut g = open_with(view.patch, view.test_modules, view.reduced, true);
        let monospace = (view.build)(&mut g).lines;
        if interface != monospace && draw(&view).lines != interface {
            failed.push(format!("{}: records differently each time", view.name));
        } else if interface != monospace {
            let at = interface.iter().zip(&monospace).position(|(a, b)| a != b);
            let line = at.map_or_else(
                || format!("{} lines, {} in monospace", interface.len(), monospace.len()),
                |at| format!("line {}:\n  {}\n  {}", at + 1, interface[at], monospace[at]),
            );
            failed.push(format!("{}: {line}", view.name));
        }
    }
    assert!(
        failed.is_empty(),
        "a recorded line reads a font:\n{}",
        failed.join("\n")
    );
}

/// [`no_view_reads_a_font`] in parts.
mod no_gallery_view_reads_a_font {
    use super::*;

    const _: () = assert!(GALLERY_PARTS == 4, "one test per part");

    /// The first part of the views.
    #[test]
    fn part_1() {
        no_view_reads_a_font(0);
    }

    /// The second part of the views.
    #[test]
    fn part_2() {
        no_view_reads_a_font(1);
    }

    /// The third part of the views.
    #[test]
    fn part_3() {
        no_view_reads_a_font(2);
    }

    /// The fourth part of the views.
    #[test]
    fn part_4() {
        no_view_reads_a_font(3);
    }
}

/// Every view draws what its reference says, within 1/64 px and one
/// 8-bit colour step, its text by text and style (visual-system.md, How
/// CI compares the gallery). `KUDELMA_UPDATE_GALLERY=1` writes them.
fn views_match_their_references(part: usize) {
    let update = std::env::var_os(UPDATE).is_some_and(|v| v == "1");
    let mut failed = Vec::new();
    for view in views_in_part(part) {
        let drawn = draw(&view).lines;
        let path = reference(view.name);
        if update {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, file_text(view.name, &drawn)).unwrap();
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&path) else {
            failed.push(format!(
                "{}: no reference; run `{UPDATE}=1 cargo test -p kudelma-app gallery_tests`",
                view.name
            ));
            continue;
        };
        let want: Vec<String> = text.lines().skip(1).map(str::to_string).collect();
        if let Err(why) = compare(&drawn, &want) {
            failed.push(format!("{}: {why}", view.name));
        }
    }
    check_failed(&failed);
}

/// A reference with no view is left over from a view that went.
fn no_reference_is_left_over() {
    let mut failed = Vec::new();
    let names: Vec<String> = views().iter().map(|v| format!("{}.txt", v.name)).collect();
    for entry in std::fs::read_dir(root().join(REFERENCES))
        .expect("the references folder")
        .flatten()
    {
        let file = entry.file_name().to_string_lossy().to_string();
        if !names.contains(&file) {
            failed.push(format!("{file}: a reference with no view; remove it"));
        }
    }
    check_failed(&failed);
}

/// Panics with every failure in `failed`, if any, and says how to update
/// the references when the change is meant.
fn check_failed(failed: &[String]) {
    assert!(
        failed.is_empty(),
        "{}\nIf the change is meant, run `{UPDATE}=1 cargo test -p kudelma-app gallery_tests` and commit the references. To look at the views, draw them with `mise run gallery-pictures`.",
        failed.join("\n")
    );
}

/// [`views_match_their_references`] in parts, and no reference left over.
mod every_gallery_view_matches_its_reference {
    use super::*;

    const _: () = assert!(GALLERY_PARTS == 4, "one test per part");

    /// The first part of the views.
    #[test]
    fn part_1() {
        views_match_their_references(0);
    }

    /// The second part of the views.
    #[test]
    fn part_2() {
        views_match_their_references(1);
    }

    /// The third part of the views.
    #[test]
    fn part_3() {
        views_match_their_references(2);
    }

    /// The fourth part of the views.
    #[test]
    fn part_4() {
        views_match_their_references(3);
    }

    /// No reference is left over from a view that went.
    #[test]
    fn no_reference_is_left_over() {
        super::no_reference_is_left_over();
    }
}

/// A focused text field's selection is placed by the fixed measure, as
/// its text is: in the `inspector-focus` view, the selected tempo's box
/// starts at the text's start and is as wide as the recorder measures the
/// text (ui-layer.md, section 8, rule 9; #949, the Windows and Linux runs
/// of #968).
#[test]
fn a_fields_selection_takes_the_fixed_measure() {
    use kudelma_ui::paint::TextMeasure;
    let view = views().into_iter().find(|v| v.name == "inspector-focus").unwrap();
    let mut g = open(view.patch, view.test_modules, view.reduced);
    let _ = (view.build)(&mut g);
    let id = g.ui.runtime().focused_field().expect("a field has the keys").clone();
    let field = g.ui.runtime().bounds(&id).expect("the field's box");
    let painted = g.ui.painted(kudelma_ui::Layer::Panels);
    let start = painted
        .iter()
        .position(|p| matches!(p, Painted::Begin(clip) if inside(*clip, field)))
        .expect("the field's layer");
    let Some(Painted::Quad(selection)) = painted.get(start + 1) else {
        panic!("the selection's box first in the field's layer");
    };
    let Some(Painted::Text { text, run } | Painted::Spans { text, run, .. }) = painted.get(start + 2) else {
        panic!("the field's text after its selection");
    };
    assert_eq!(selection.fill, crate::style::SELECTION);
    assert_eq!(selection.rect.x, run.anchor.x, "it starts where the text does");
    let measured = kudelma_ui::paint::testing::Recorder::default().measure(text, run.style, None);
    assert_eq!(
        selection.rect.size(),
        measured,
        "it covers the text, by the fixed measure"
    );
}

/// The jacks view, with the filter's tile, and so its jacks, moved by `by`
/// world units in the patch before it is drawn.
fn jacks_moved(by: f32) -> Vec<String> {
    let mut g = open(Some("gallery-jacks.ron"), false, false);
    jacks(&mut g);
    if by != 0.0 {
        let app = g.ui.app_mut();
        let (x, y) = app.session.positions[&4];
        app.session.positions.insert(4, (x + by, y));
        app.refresh();
        let _ = g.ui.redraw();
    }
    record(&mut g).lines
}

/// The gate itself, on a fixture: the jacks patch with the filter's tile,
/// and so its jacks, moved by 1 px fails against the jacks view's
/// reference, the same patch unmoved passes, and a move of a hundredth
/// of a pixel passes; a colour one 8-bit step off passes, and two steps
/// off fails (visual-system.md, How CI compares the gallery).
#[test]
fn a_jack_moved_one_pixel_fails_the_gate() {
    let text = std::fs::read_to_string(reference("jacks")).expect("the jacks reference");
    let want: Vec<String> = text.lines().skip(1).map(str::to_string).collect();
    assert_eq!(compare(&jacks_moved(0.0), &want), Ok(()), "the fixture unmoved");
    let px = 1.0 / DARK.detail_zooms().full;
    assert!(compare(&jacks_moved(px), &want).is_err(), "a jack 1 px off fails");
    assert_eq!(compare(&jacks_moved(px / 100.0), &want), Ok(()), "1/100 px is the same");
    let jack = want
        .iter()
        .rposition(|line| line.starts_with("canvas.scene.shapes "))
        .expect("a jack among the scene's shapes");
    let recoloured = |steps: u8| {
        let mut lines = want.clone();
        let line = &lines[jack];
        let at = line.find('#').expect("a colour") + 1;
        let byte = u8::from_str_radix(&line[at..at + 2], 16).unwrap();
        // Up by `steps`, or down when that would pass 255.
        let moved = format!("{:02x}", byte.checked_add(steps).unwrap_or_else(|| byte - steps));
        lines[jack] = format!("{}{moved}{}", &line[..at], &line[at + 2..]);
        lines
    };
    assert_eq!(compare(&recoloured(STEP), &want), Ok(()), "one 8-bit step is the same");
    assert!(compare(&recoloured(2), &want).is_err(), "two steps off fails");
}

/// A shape line's centre, fill, and border: its rect's first four numbers,
/// then its two colours.
fn shape(line: &str) -> Option<(f32, f32, String, String)> {
    let f: Vec<&str> = line.split(' ').collect();
    let n = |i: usize| f.get(i)?.parse::<f32>().ok();
    let (x, y, w, h) = (n(1)?, n(2)?, n(3)?, n(4)?);
    Some((x + w * 0.5, y + h * 0.5, f.get(5)?.to_string(), f.get(6)?.to_string()))
}

/// The jacks view holds each signal type's jack hollow and filled, and an
/// activity ring round a jack of each type, counted in its recording
/// (visual-system.md, Token export and gallery: the jack states).
#[test]
fn the_jacks_view_shows_every_type_hollow_filled_and_ringed() {
    let view = views().into_iter().find(|v| v.name == "jacks").unwrap();
    let lines = draw(&view).lines;
    let jacks: Vec<_> = lines
        .iter()
        .filter(|l| l.starts_with("canvas.scene.shapes "))
        .filter_map(|l| shape(l))
        .collect();
    let light = hex(DARK.roles.light_on);
    let rings: Vec<_> = lines
        .iter()
        .filter(|l| l.starts_with("canvas.overlay.shapes "))
        .filter_map(|l| shape(l))
        .filter(|(_, _, _, border)| *border == light)
        .collect();
    for role in kudelma_style::SignalRole::ALL {
        let colour = hex(DARK.signal(role));
        let filled = jacks.iter().filter(|(_, _, fill, _)| *fill == colour).count();
        let hollow = jacks
            .iter()
            .filter(|(_, _, fill, border)| *border == colour && *fill != colour)
            .count();
        let ringed = rings
            .iter()
            .filter(|(x, y, _, _)| {
                jacks.iter().any(|(jx, jy, fill, border)| {
                    (*fill == colour || *border == colour) && (x - jx).abs() < 1.0 && (y - jy).abs() < 1.0
                })
            })
            .count();
        assert!(filled > 0, "{role:?}: a filled jack");
        assert!(hollow > 0, "{role:?}: a hollow jack");
        assert!(ringed > 0, "{role:?}: an activity ring");
    }
}

/// The canvas's own text is in the gate: the three-tile view holds a
/// tile's title, and the faces view a face's own words, Divide's counts.
#[test]
fn the_canvas_text_is_recorded() {
    let three = views().into_iter().find(|v| v.name == "three-tiles").unwrap();
    let recording = draw(&three);
    assert!(
        recording
            .lines
            .iter()
            .any(|l| l.starts_with("Canvas.text text \"Multimode Filter\"")),
        "the filter's title"
    );
    let faces = views().into_iter().find(|v| v.name == "faces").unwrap();
    assert!(
        draw(&faces)
            .lines
            .iter()
            .any(|l| l.starts_with("Canvas.text text \"Guards")),
        "a face's own words: Divide's counts"
    );
}

/// The runs in `runs` drawn in a role colour whose token is not on the
/// floors' list of text roles, each named with `view`.
fn role_text_problems(view: &str, runs: &[(String, Color)]) -> Vec<String> {
    let roles: Vec<(&str, String)> = kudelma_style::floors::role_colours(&DARK)
        .into_iter()
        .map(|(name, colour)| (name, hex(colour)))
        .collect();
    let text_roles: Vec<String> = kudelma_style::floors::TEXT_ROLES
        .iter()
        .map(|t| hex((t.colour)(&DARK)))
        .collect();
    runs.iter()
        .filter_map(|(text, colour)| {
            let colour = hex(*colour);
            let (role, _) = roles.iter().find(|(_, c)| *c == colour)?;
            (!text_roles.contains(&colour))
                .then(|| format!("{view}: {text:?} in roles.{role}, which is not a text role"))
        })
        .collect()
}

/// A text run drawn in a role colour takes a token on the floors' list of
/// text roles, in every view's panels and canvas text, so light off, or a
/// role under 4.5:1 with no tint, never becomes text unseen
/// (visual-system.md, How the definition is built). The check itself
/// refuses a run in light off and passes one in the Phase tint.
fn role_text_in_views(part: usize) {
    if part == 0 {
        check_role_text_fixture();
    }
    for view in views_in_part(part) {
        let problems = role_text_problems(view.name, &draw(&view).runs);
        assert!(problems.is_empty(), "{}", problems.join("\n"));
    }
}

/// [`role_text_in_views`] in parts.
mod role_coloured_text_takes_a_text_role {
    use super::*;

    const _: () = assert!(GALLERY_PARTS == 4, "one test per part");

    /// The first part of the views.
    #[test]
    fn part_1() {
        role_text_in_views(0);
    }

    /// The second part of the views.
    #[test]
    fn part_2() {
        role_text_in_views(1);
    }

    /// The third part of the views.
    #[test]
    fn part_3() {
        role_text_in_views(2);
    }

    /// The fourth part of the views.
    #[test]
    fn part_4() {
        role_text_in_views(3);
    }
}

/// The role check itself refuses a run in light off and passes one in the
/// Phase tint.
fn check_role_text_fixture() {
    let unseen = [("Off".to_string(), DARK.roles.light_off)];
    assert_eq!(
        role_text_problems("fixture", &unseen).len(),
        1,
        "light off is never text"
    );
    let tint = [("0.37".to_string(), DARK.roles.phase_text)];
    assert!(
        role_text_problems("fixture", &tint).is_empty(),
        "the Phase tint is a text role"
    );
}

/// The gallery holds every view the spec lists, each also in the three
/// colour-vision simulations; every view reads only repository files and
/// has a unique name (visual-system.md, Token export and gallery).
#[test]
fn the_gallery_holds_every_view_in_every_vision() {
    let required = [
        "every widget",
        "every button role",
        "button state: normal",
        "button state: hovered",
        "button state: pressed",
        "button state: off",
        "the focus ring on a button",
        "face: response curve",
        "face: number line",
        "face: phase ring",
        "reduced motion: response curve",
        "reduced motion: number line",
        "reduced motion: phase ring",
        "a preview's live shape",
        "the File menu",
        "the View menu",
        "two-state buttons standing up and pressed in",
        "detail: full",
        "detail: reduced",
        "detail: icons view",
        "jacks: hollow and filled",
        "jacks: activity ring",
        "jacks: hovered row",
        "jacks: focused row",
        "the focus ring alone",
        "the selection edge alone",
        "selection and focus together",
        "a selected cable",
        "three tiles with cables and an assignment",
        "the inspector",
        "a face's handle focused",
        "an inspector field focused",
        "the Panel pane",
        "a value past the range, on a focused knob",
        "a panel that is arranged, with nothing selected",
        "an item that is selected and focused at once",
        "several items selected",
        "a menu with items that are off",
        "a menu with a group of radio items",
        "the inspector of an item of a panel",
        "the rows of a widget, with a range that is refused",
        "the meter that a highlighted menu item names",
        "a step grid with every form of cell",
        "a step grid of one lane, with its caption",
        "the window as the app starts",
        "the focus ring on a question's safe answer",
    ];
    let views = views();
    for need in required {
        assert!(views.iter().any(|v| v.shows.contains(&need)), "no view shows {need}");
    }
    let mut names: Vec<&str> = views.iter().map(|v| v.name).collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), views.len(), "unique names");
    for view in &views {
        if let Some(patch) = view.patch {
            let path = root().join("examples/dev").join(patch);
            assert!(path.is_file(), "{}: {} is in the repository", view.name, path.display());
        }
    }
}

/// A view's preferences come from a temporary folder of its own, with
/// "Your name" fixed, and it lays out with the fixed text measure, so no
/// user's name, path, or font reaches a reference.
#[test]
fn a_gallery_view_reads_no_machine_settings() {
    let g = open(Some("gallery-three.ron"), false, false);
    let path = g.ui.app().rig.store.path().expect("a preferences file").to_path_buf();
    assert!(path.starts_with(std::env::temp_dir()) || path.starts_with(g._prefs.path()));
    assert_eq!(g.ui.app().rig.store.saved().author, "Gallery");
}

/// With `KUDELMA_GALLERY_CAPTURE=1`, saves each view drawn with the real
/// fonts as a PNG in each vision under `target/gallery`, for people
/// (`mise run gallery-pictures`). Never compared. Without the variable it does
/// nothing.
#[test]
fn capture() {
    if std::env::var_os(CAPTURE).is_none_or(|v| v != "1") {
        return;
    }
    let folder = root().join(CAPTURES);
    std::fs::create_dir_all(&folder).expect("the captures folder");
    for view in views() {
        let mut g = open(view.patch, view.test_modules, view.reduced);
        let _ = (view.build)(&mut g);
        let Some(((width, height), rgba)) = g.ui.capture_window() else {
            panic!("no GPU adapter: on Linux, install lavapipe (mesa-vulkan-drivers)");
        };
        for vision in VISIONS {
            let pixels = vision.simulate_rgba(&rgba);
            let name = format!("{}-{}.png", view.name, format!("{vision:?}").to_lowercase());
            crate::screenshot::write_png(
                &folder.join(name),
                crate::screenshot::Physical { width, height },
                &pixels,
            )
            .expect("the PNG written");
        }
    }
}
