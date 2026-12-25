//! The recorders for the parity gates of a change that moves who draws or
//! routes the window. Each writes what the window shows in one view,
//! through the `Ui` harness, so the same code records the tree before a
//! change and after it, and the two can be compared file by file.
//!
//! They are `#[ignore]`d and write files, so they run only by hand:
//!
//! ```sh
//! KUDELMA_PARITY_DIR=/tmp/before cargo test -p kudelma-app --lib parity_tests -- --ignored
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
use kudelma_modules::osc;
use kudelma_ui_core::{Key, Modifiers, Point, UiId};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Where the records go: `KUDELMA_PARITY_DIR`, which must be set.
fn out_dir() -> PathBuf {
    let dir = std::env::var_os("KUDELMA_PARITY_DIR").expect("set KUDELMA_PARITY_DIR to the folder for the records");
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
    ui.app_mut().effect(kudelma_ui::Effects::capture(move |image| {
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
    // Drawn first, as a window draws the view before the next key: a focus
    // that waits for its layout lands before the first press.
    ui.redraw();
    let mut text = String::new();
    for step in 1..=WALK {
        ui.tap(Key::Tab, modifiers);
        let _ = writeln!(text, "{step:2} {}", focus_line(&mut ui));
    }
    let file = if back { "shift-tab" } else { "tab" };
    std::fs::write(dir.join(format!("{name}.{file}.txt")), text).expect("the walk file is written");
}

/// Where the focus is now, as one line: the role and UI ID the tree
/// reports focus on, then the selection and the runtime's own focus.
fn focus_line(ui: &mut Ui) -> String {
    ui.redraw();
    let tree = ui.a11y_tree();
    let focused = tree.focused();
    let id = focused.ui_id().map_or_else(|| "-".to_string(), ToString::to_string);
    // The canvas's own focus is a selected tile, which the tree does not
    // report as focus, so the selection and the runtime's focus go on the
    // line too.
    let selection = ui.app().session.selection.clone();
    let runtime = ui
        .runtime()
        .focused()
        .map_or_else(|| "-".to_string(), ToString::to_string);
    format!("{:?} {id} selection={selection:?} runtime={runtime}", focused.role())
}

/// One step of a recorded key sequence: its label and what it does.
type Step = (&'static str, fn(&mut Ui));

/// Where the focus goes over `steps`, from the view `open` gives: one line
/// a step, its label then [`focus_line`], as `NN-name.FILE.txt`. For the
/// keys a Tab walk does not press: the regions, and the outline's jumps.
fn record_steps(mut ui: Ui, dir: &Path, name: &str, file: &str, steps: &[Step]) {
    // Drawn first, as [`record_walk`] is.
    ui.redraw();
    let mut text = String::new();
    for (index, (label, step)) in steps.iter().enumerate() {
        step(&mut ui);
        let _ = writeln!(text, "{:2} {label}: {}", index + 1, focus_line(&mut ui));
    }
    std::fs::write(dir.join(format!("{name}.{file}.txt")), text).expect("the steps file is written");
}

/// A key press with the code a physical key gives, for the bracket keys,
/// which bind by position (canvas-accessibility.md, section 7).
fn bracket(ui: &mut Ui, right: bool, modifiers: Modifiers) {
    let (key, code) = if right {
        (']', kudelma_ui_core::Code::BracketRight)
    } else {
        ('[', kudelma_ui_core::Code::BracketLeft)
    };
    ui.step(&[kudelma_ui_core::Event::Key(kudelma_ui_core::KeyEvent::Pressed {
        key: Key::Character(key),
        code,
        modifiers,
        repeat: false,
        text: Some(key.to_string()),
    })]);
}

/// Ctrl+Tab, the next region.
fn next_region(ui: &mut Ui) {
    let _ = ui.tap(Key::Tab, Modifiers::CONTROL);
}

/// Ctrl+Shift+Tab, the previous region.
fn previous_region(ui: &mut Ui) {
    ui.tap(
        Key::Tab,
        Modifiers {
            shift: true,
            ..Modifiers::CONTROL
        },
    );
}

/// Six region moves forward: twice round the canvas, the right column,
/// and the toolbar, so the canvas's last focus is restored twice.
const REGIONS: &[Step] = &[
    ("ctrl-tab", next_region),
    ("ctrl-tab", next_region),
    ("ctrl-tab", next_region),
    ("ctrl-tab", next_region),
    ("ctrl-tab", next_region),
    ("ctrl-tab", next_region),
];

/// Six region moves back.
const REGIONS_BACK: &[Step] = &[
    ("ctrl-shift-tab", previous_region),
    ("ctrl-shift-tab", previous_region),
    ("ctrl-shift-tab", previous_region),
    ("ctrl-shift-tab", previous_region),
    ("ctrl-shift-tab", previous_region),
    ("ctrl-shift-tab", previous_region),
];

/// The jumps along cables from the selected filter, then back, then the
/// regions, so the canvas focus a jump left is what Ctrl+Tab restores.
const JUMPS: &[Step] = &[
    ("]", |ui| bracket(ui, true, Modifiers::NONE)),
    ("enter", |ui| drop(ui.tap(Key::Enter, Modifiers::NONE))),
    ("[", |ui| bracket(ui, false, Modifiers::NONE)),
    ("enter", |ui| drop(ui.tap(Key::Enter, Modifiers::NONE))),
    ("shortcut+[", |ui| bracket(ui, false, Modifiers::platform_shortcut())),
    ("tab", |ui| drop(ui.tap(Key::Tab, Modifiers::NONE))),
    ("ctrl-tab", next_region),
    ("ctrl-tab", next_region),
    ("ctrl-tab", next_region),
];

/// The key sequences recorded on top of the walks, from plan step P6,
/// commit 4b: which view, the file, and the steps.
/// One recorded key sequence: the view's record name, how it opens, the
/// file, and the steps.
type Sequence = (&'static str, fn() -> Ui, &'static str, &'static [Step]);

const SEQUENCES: &[Sequence] = &[
    ("08-window", || Ui::open("subtractive.ron"), "regions", REGIONS),
    (
        "08-window",
        || Ui::open("subtractive.ron"),
        "regions-back",
        REGIONS_BACK,
    ),
    ("14-inspector", with_filter_selected, "regions", REGIONS),
    ("14-inspector", with_filter_selected, "regions-back", REGIONS_BACK),
    ("14-inspector", with_filter_selected, "jumps", JUMPS),
    ("12-outline", outline_open, "jumps", JUMPS),
    ("34-reader-focus-knob", reader_focus_knob, "regions", REGIONS),
    ("35-empty-patch", empty_patch, "regions", REGIONS),
];

/// The filter selected with the Outline tab open.
fn outline_open() -> Ui {
    let mut ui = with_filter_selected();
    ui.send(Message::Matrix(crate::MatrixEvent::Tab(crate::RightTab::Outline)));
    ui
}

/// A screen reader's Focus on the filter's Cutoff knob.
fn reader_focus_knob() -> Ui {
    let mut ui = with_filter_selected();
    let cutoff = crate::a11y::tree::tile_id(4).with("param").with("cutoff");
    ui.a11y_action(&cutoff, accesskit::Action::Focus);
    ui
}

/// A new, empty patch: a canvas with no part to focus.
fn empty_patch() -> Ui {
    let mut ui = Ui::open("subtractive.ron");
    ui.send(Message::File(FileAction::New));
    ui
}

/// Module 4 of `subtractive.ron`, the filter, selected, so the inspector
/// shows its rows.
fn with_filter_selected() -> Ui {
    let mut ui = Ui::open("subtractive.ron");
    ui.send(Message::Canvas(kudelma_canvas::CanvasEvent::Select(vec![4])));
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
        ui.send(Message::Canvas(kudelma_canvas::CanvasEvent::TileMenu {
            widget: None,
            module: 4,
            at: Point::new(100.0, 100.0),
            area: kudelma_ui_core::Rect::new(Point::ORIGIN, kudelma_ui_core::Size::new(800.0, 600.0)),
            cell: None,
            point: None,
            by_key: false,
        }));
        ui
    }),
    ("14-inspector", with_filter_selected),
    ("15-question", || {
        let mut ui = Ui::open("subtractive.ron");
        ui.app_mut().edit(|app| {
            app.session.controller.add_module(&osc::OSCILLATOR).unwrap();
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
        ui.send(Message::OpenLevel(kudelma_patch::ModulePath::top(2)));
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
        ui.send(Message::Canvas(kudelma_canvas::CanvasEvent::ProbeMenu {
            output: kudelma_canvas::PortRef {
                module: 4,
                output: true,
                index: 0,
            },
            world: Point::new(900.0, 300.0),
            at: Point::new(100.0, 100.0),
            area: kudelma_ui_core::Rect::new(Point::ORIGIN, kudelma_ui_core::Size::new(800.0, 600.0)),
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
        ui.step(&[kudelma_ui_core::Event::Key(kudelma_ui_core::KeyEvent::Pressed {
            key: Key::Character(']'),
            code: kudelma_ui_core::Code::BracketRight,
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
                group: false,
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
    ("34-reader-focus-knob", reader_focus_knob),
    ("35-empty-patch", empty_patch),
];

/// `modulation.ron` with module 4 selected.
fn modulation_inspector() -> Ui {
    let mut ui = Ui::open("modulation.ron");
    ui.send(Message::Canvas(kudelma_canvas::CanvasEvent::Select(vec![4])));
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
    ui.open_value_field(4, 0);
    ui.tap(Key::Character('a'), Modifiers::platform_shortcut());
    ui
}

/// Records every view in [`VIEWS`]: its tree, its capture, and its walks
/// forward and back.
#[test]
#[ignore = "writes the parity records to KUDELMA_PARITY_DIR; run by hand"]
fn record_the_views() {
    let dir = out_dir();
    for (name, open) in VIEWS {
        let mut ui = open();
        record(&mut ui, &dir, name);
        record_walk(open(), &dir, name, false);
        record_walk(open(), &dir, name, true);
    }
    for (name, open, file, steps) in SEQUENCES {
        record_steps(open(), &dir, name, file, steps);
    }
}
