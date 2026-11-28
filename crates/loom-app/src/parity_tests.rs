//! The recorders for the parity gates of a change that moves who draws or
//! routes the window, such as plan step P4 of leaving Iced
//! (docs/dev/leaving-iced-plan.md, Parity gates). Each writes what the
//! window shows in one view, through the `Ui` harness, so the same code
//! records the tree before a change and after it, and the two can be
//! compared file by file.
//!
//! They are `#[ignore]`d and write files, so they run only by hand:
//!
//! ```sh
//! LOOM_PARITY_DIR=/tmp/before cargo test -p loom-app --lib parity_tests -- --ignored
//! ```
//!
//! For each view it writes `NN-name.png`, the window as the capture effect
//! draws it (the control channel's `screenshot`), when a GPU adapter is
//! found, and `NN-name.tree.txt`, the accessibility tree as text: one line
//! per node, indented by depth, with its role, name, value, description,
//! states (hidden and modal included), place in its set, relations by UI
//! ID, actions, bounds, and UI ID, and never its node ID, which a change
//! may renumber. The seven views the command line opens are recorded with
//! `--screenshot-window` instead (the P3 pull request lists them).
//!
//! The views use only messages, names, and core types, so a change to the
//! harness's own types does not change what they record.

use crate::ui_test::{A11yNode, Ui};
use crate::{FileAction, Message};
use loom_ui_core::{Key, Modifiers, Point, UiId};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Where the records go: `LOOM_PARITY_DIR`, which must be set.
fn out_dir() -> PathBuf {
    let dir = std::env::var_os("LOOM_PARITY_DIR").expect("set LOOM_PARITY_DIR to the folder for the records");
    let dir = PathBuf::from(dir);
    std::fs::create_dir_all(&dir).expect("the records folder can be made");
    dir
}

/// Writes the window's capture as `name.png`, if a GPU draws it.
fn write_capture(ui: &mut Ui, dir: &Path, name: &str) {
    use std::sync::{Arc, Mutex};
    if !ui.draws_the_canvas() {
        eprintln!("{name}: no GPU adapter, no capture");
        return;
    }
    let seen = Arc::new(Mutex::new(None));
    let got = seen.clone();
    ui.app_mut().effect(loom_ui::Effects::capture(move |image| {
        *got.lock().unwrap() = Some(image);
        Message::Tick
    }));
    let _ = ui.deliver(Message::Tick);
    let image = seen
        .lock()
        .unwrap()
        .take()
        .expect("the capture was answered")
        .expect("a GPU draws it");
    let file = std::fs::File::create(dir.join(format!("{name}.png"))).expect("the capture file can be made");
    let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), image.width(), image.height());
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .and_then(|mut writer| writer.write_image_data(image.rgba()))
        .expect("the capture is written");
}

/// The accessibility tree as text, one node a line, indented by depth.
fn tree_text(ui: &mut Ui) -> String {
    let tree = ui.a11y_tree();
    let mut text = String::new();
    write_node(&mut text, tree.root(), 0);
    text
}

/// The actions the record lists, for every node that offers them.
const ACTIONS: &[accesskit::Action] = &[
    accesskit::Action::Click,
    accesskit::Action::Focus,
    accesskit::Action::Increment,
    accesskit::Action::Decrement,
    accesskit::Action::SetValue,
    accesskit::Action::SetTextSelection,
    accesskit::Action::ReplaceSelectedText,
    accesskit::Action::ShowContextMenu,
    accesskit::Action::Expand,
    accesskit::Action::Collapse,
    accesskit::Action::ScrollUp,
    accesskit::Action::ScrollDown,
    accesskit::Action::SetScrollOffset,
    accesskit::Action::ScrollIntoView,
];

/// One node and, below it, every node inside it.
fn write_node(text: &mut String, node: A11yNode<'_>, depth: usize) {
    let _ = write!(text, "{:indent$}{:?}", "", node.role(), indent = depth * 2);
    if let Some(name) = node.name() {
        let _ = write!(text, " name={name:?}");
    }
    if let Some(value) = node.value() {
        let _ = write!(text, " value={value:?}");
    }
    if let Some(number) = node.number() {
        let _ = write!(text, " number={number}");
    }
    if let Some(description) = node.description() {
        let _ = write!(text, " description={description:?}");
    }
    if let Some(toggled) = node.toggled() {
        let _ = write!(text, " toggled={toggled:?}");
    }
    for (flag, on) in [
        ("focused", node.is_focused()),
        ("selected", node.is_selected()),
        ("disabled", node.is_disabled()),
        ("current", node.is_current()),
        ("hidden", node.is_hidden()),
        ("modal", node.is_modal()),
        ("clips", node.clips_children()),
    ] {
        if on {
            let _ = write!(text, " {flag}");
        }
    }
    if let Some(expanded) = node.expanded() {
        let _ = write!(text, " expanded={expanded}");
    }
    if let Some(position) = node.position_in_set() {
        let _ = write!(text, " position={position}");
    }
    if let Some(size) = node.size_of_set() {
        let _ = write!(text, " size={size}");
    }
    if let Some(level) = node.level() {
        let _ = write!(text, " level={level}");
    }
    if let Some(orientation) = node.orientation() {
        let _ = write!(text, " orientation={orientation:?}");
    }
    if let Some(active) = node.active_descendant() {
        let _ = write!(text, " active={active}");
    }
    let controls = node.controls();
    if !controls.is_empty() {
        let list: Vec<String> = controls.iter().map(ToString::to_string).collect();
        let _ = write!(text, " controls=[{}]", list.join(","));
    }
    // Every action it offers, in AccessKit's order, so a change in what a
    // screen reader can do shows as a change in the record.
    let actions: Vec<String> = ACTIONS
        .iter()
        .filter(|action| node.offers(**action))
        .map(|action| format!("{action:?}"))
        .collect();
    if !actions.is_empty() {
        let _ = write!(text, " actions=[{}]", actions.join(","));
    }
    if let Some(bounds) = node.bounds() {
        let _ = write!(
            text,
            " bounds=({:.1},{:.1})-({:.1},{:.1})",
            bounds.x0, bounds.y0, bounds.x1, bounds.y1
        );
    }
    if let Some(id) = node.ui_id() {
        let _ = write!(text, " id={id}");
    }
    text.push('\n');
    for child in node.all_children() {
        write_node(text, child, depth + 1);
    }
}

/// Writes both records of the view `ui` shows now.
fn record(ui: &mut Ui, dir: &Path, name: &str) {
    ui.redraw();
    let tree = tree_text(ui);
    std::fs::write(dir.join(format!("{name}.tree.txt")), tree).expect("the tree file is written");
    write_capture(ui, dir, name);
}

/// How many Tab presses a walk records: enough to go round the window's
/// stops and back into the canvas.
const WALK: usize = 30;

/// Where the focus goes over [`WALK`] presses of Tab, or of Shift+Tab with
/// `back`, from the view as `ui` shows it: the UI ID the tree reports
/// focus on after each press, one a line, as `NN-name.tab.txt` or
/// `NN-name.shift-tab.txt`. The focus order is what a keyboard user
/// meets, and the tree dumps cannot show it (ui-layer.md, section 6).
fn record_walk(mut ui: Ui, dir: &Path, name: &str, back: bool) {
    let modifiers = if back { Modifiers::SHIFT } else { Modifiers::NONE };
    let mut text = String::new();
    for step in 1..=WALK {
        ui.tap(Key::Tab, modifiers);
        ui.redraw();
        let tree = ui.a11y_tree();
        let focused = tree.focused();
        let id = focused.ui_id().map_or_else(|| "-".to_string(), ToString::to_string);
        // The canvas's own focus is a selected tile, which the tree does
        // not report as focus, so the selection and the runtime's focus go
        // on the line too.
        let selection = ui.app().session.selection.clone();
        let runtime = ui
            .runtime()
            .focused()
            .map_or_else(|| "-".to_string(), ToString::to_string);
        let _ = writeln!(
            text,
            "{step:2} {:?} {id} selection={selection:?} runtime={runtime}",
            focused.role()
        );
    }
    let file = if back { "shift-tab" } else { "tab" };
    std::fs::write(dir.join(format!("{name}.{file}.txt")), text).expect("the walk file is written");
}

/// Module 4 of `subtractive.ron`, the filter, selected, so the inspector
/// shows its rows.
fn with_filter_selected() -> Ui {
    let mut ui = Ui::open("subtractive.ron");
    ui.send(Message::Canvas(loom_canvas::CanvasEvent::Select(vec![4])));
    ui
}

/// One view the recorder opens, by its record's name.
type View = (&'static str, fn() -> Ui);

/// The views the command line cannot open: the sixteen views the P3 pull
/// request captured by hand (08 to 23), and, from plan step P6, every
/// overlay and the cases the accessibility tree's move puts at risk (24
/// on). Each builder opens its view afresh, so the tree, the capture, and
/// each walk start from the same state.
const VIEWS: &[View] = &[
    ("08-window", || Ui::open("subtractive.ron")),
    ("09-browser", || {
        let mut ui = Ui::open("subtractive.ron");
        ui.send(Message::OpenBrowser);
        ui
    }),
    ("10-preferences", || {
        let mut ui = Ui::open("subtractive.ron");
        ui.send(Message::Preferences(crate::settings::Message::Open));
        ui
    }),
    ("11-matrix", || {
        let mut ui = with_filter_selected();
        ui.send(Message::Matrix(crate::MatrixEvent::Tab(crate::RightTab::Matrix)));
        ui
    }),
    ("12-outline", || {
        let mut ui = with_filter_selected();
        ui.send(Message::Matrix(crate::MatrixEvent::Tab(crate::RightTab::Outline)));
        ui
    }),
    ("13-tile-menu", || {
        let mut ui = with_filter_selected();
        ui.send(Message::Canvas(loom_canvas::CanvasEvent::TileMenu {
            module: 4,
            at: Point::new(100.0, 100.0),
            area: loom_ui_core::Rect::new(Point::ORIGIN, loom_ui_core::Size::new(800.0, 600.0)),
            by_key: false,
        }));
        ui
    }),
    ("14-inspector", with_filter_selected),
    ("15-question", || {
        let mut ui = Ui::open("subtractive.ron");
        ui.app_mut().edit(|app| {
            app.session.controller.add_module("loom.osc.sine").unwrap();
            app.commit();
        });
        ui.send(Message::File(FileAction::Close));
        ui
    }),
    ("16-modulation-inspector", modulation_inspector),
    ("17-modulation-matrix", || {
        let mut ui = modulation_inspector();
        ui.send(Message::Matrix(crate::MatrixEvent::Tab(crate::RightTab::Matrix)));
        ui
    }),
    ("18-inside-a-sub-patch", || {
        let mut ui = Ui::open("nested-subtractive.ron");
        ui.send(Message::OpenLevel(loom_patch::ModulePath::top(2)));
        ui
    }),
    ("19-licence-chooser", || {
        let mut ui = Ui::open("subtractive.ron");
        ui.send(Message::Preferences(crate::settings::Message::Open));
        open_chooser(&mut ui);
        ui
    }),
    ("20-your-patches", || {
        let mut ui = Ui::open("subtractive.ron");
        ui.send(Message::File(FileAction::Browse));
        ui
    }),
    ("21-value-field-selected", value_field_selected),
    ("22-value-field-refused", || {
        let mut ui = value_field_selected();
        ui.typewrite("zzz");
        ui.tap(Key::Enter, Modifiers::NONE);
        ui.wake_after(Duration::from_secs(1));
        ui
    }),
    ("23-toolbar-hover", || {
        let mut ui = Ui::open("subtractive.ron");
        ui.lay_out_panels();
        let open: UiId = "toolbar/open".parse().unwrap();
        let bounds = ui.runtime().bounds(&open).expect("the toolbar shows Open");
        ui.move_to(Point::new(
            bounds.x + bounds.width / 2.0,
            bounds.y + bounds.height / 2.0,
        ));
        ui.wake_after(Duration::from_secs(2));
        ui
    }),
    ("24-help", || {
        let mut ui = Ui::open("subtractive.ron");
        ui.send(Message::ShowHelp);
        ui
    }),
    ("25-probe-menu", || {
        let mut ui = Ui::open("subtractive.ron");
        ui.send(Message::Canvas(loom_canvas::CanvasEvent::ProbeMenu {
            output: loom_canvas::PortRef {
                module: 4,
                output: true,
                index: 0,
            },
            world: Point::new(900.0, 300.0),
            at: Point::new(100.0, 100.0),
            area: loom_ui_core::Rect::new(Point::ORIGIN, loom_ui_core::Size::new(800.0, 600.0)),
        }));
        ui
    }),
    ("26-recent", || {
        let mut ui = Ui::open("subtractive.ron");
        // One patch opened, so Recent has a name to list.
        assert!(ui.app_mut().open_path(&crate::ui_test::example_copy("modulation.ron")));
        ui.redraw();
        ui.send(Message::OpenRecent);
        ui
    }),
    ("27-cable-picker", || {
        let mut ui = with_filter_selected();
        ui.tap(Key::Character('c'), Modifiers::NONE);
        ui
    }),
    ("28-jump-list", || {
        let mut ui = with_filter_selected();
        ui.step(&[loom_ui_core::Event::Key(loom_ui_core::KeyEvent::Pressed {
            key: Key::Character(']'),
            code: loom_ui_core::Code::BracketRight,
            modifiers: Modifiers::NONE,
            repeat: false,
            text: Some("]".to_string()),
        })]);
        ui
    }),
    ("29-help-over-browser", || {
        let mut ui = Ui::open("subtractive.ron");
        ui.send(Message::OpenBrowser);
        ui.redraw();
        ui.send(Message::ShowHelp);
        ui
    }),
    ("30-chooser-under-help", || {
        let mut ui = Ui::open("subtractive.ron");
        ui.send(Message::Preferences(crate::settings::Message::Open));
        open_chooser(&mut ui);
        ui.redraw();
        ui.send(Message::ShowHelp);
        ui
    }),
    ("31-library-row-menu", || {
        let mut ui = Ui::open("subtractive.ron");
        ui.send(Message::OpenBrowser);
        ui.redraw();
        let library = (0..2)
            .map(|i| crate::browser::LibraryItem {
                path: PathBuf::from(format!("zz-lib {i:02}.ron")),
                library: format!("zz-lib {i:02}.ron"),
                name: format!("zz-lib {i:02}"),
                roles: Vec::new(),
            })
            .collect();
        ui.send(Message::Browser(crate::browser::Message::Library(library)));
        ui.send(Message::Browser(crate::browser::Message::Query("zz-lib".into())));
        ui.redraw();
        ui.tap(Key::Enter, Modifiers::ALT);
        ui
    }),
    ("32-tile-past-the-edge", || {
        let mut ui = with_filter_selected();
        // The canvas narrows, so the filter's tile crosses its right edge.
        ui.resize(1000.0, 800.0);
        ui
    }),
    ("33-live-values", || {
        // Its modulators run with no note, so lights and meters move.
        let mut ui = modulation_inspector();
        ui.app_mut().run_engine(4800);
        ui.wake_after(Duration::from_secs(1));
        ui
    }),
];

/// `modulation.ron` with module 4 selected.
fn modulation_inspector() -> Ui {
    let mut ui = Ui::open("modulation.ron");
    ui.send(Message::Canvas(loom_canvas::CanvasEvent::Select(vec![4])));
    ui
}

/// Opens the licence chooser over what is open.
fn open_chooser(ui: &mut Ui) {
    ui.app_mut().overlays.chooser = Some(crate::licence_chooser::Chooser::open(
        crate::licence_chooser::Target::Default,
        None,
    ));
}

/// The filter's first value field open, its text all selected.
fn value_field_selected() -> Ui {
    let mut ui = with_filter_selected();
    let at = ui.value_field(4, 0);
    ui.move_to(at);
    ui.press();
    ui.release();
    ui.tap(Key::Character('a'), Modifiers::platform_shortcut());
    ui
}

/// Records every view in [`VIEWS`]: its tree, its capture, and its walks
/// forward and back.
#[test]
#[ignore = "writes the parity records to LOOM_PARITY_DIR; run by hand"]
fn record_the_views() {
    let dir = out_dir();
    for (name, open) in VIEWS {
        let mut ui = open();
        record(&mut ui, &dir, name);
        record_walk(open(), &dir, name, false);
        record_walk(open(), &dir, name, true);
    }
}
